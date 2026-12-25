//! The admin's bulk actions and a revert keep an external search index
//! (Elasticsearch) in step with the pages. No browser can see the index.
#![cfg(feature = "sqlite")]

use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use rustango::auth::signed_cookie::SessionSecret;
use rustango::core::tenant::{BackendKind, Org, StorageMode};
use rustango::core::Column as _;
use rustango::sql::{sqlx, Auto, FetcherPool as _, Pool};
use rustango::tenancy::extractors::TenantContext;
use rustango::tenancy::{ChainResolver, OrgResolver, TenancyError, TenantPools};
use rustango_cms::page::Page;
use rustango_cms::page_type_model::PageType;
use rustango_cms::revision::{capture, Revision};
use rustango_cms::search::{set_backend, SearchBackend, SearchDoc};
use rustango_cms::tree_ops::NewPage;
use tower::ServiceExt as _;

/// The page ids indexed now.
#[derive(Clone, Default)]
struct Index(Arc<Mutex<std::collections::BTreeSet<i64>>>);

#[async_trait::async_trait]
impl SearchBackend for Index {
    async fn search(&self, _: &str, _: &str, _: i64) -> Vec<i64> {
        Vec::new()
    }
    async fn index(&self, _: &str, doc: &SearchDoc) {
        self.0.lock().unwrap().insert(doc.page_id);
    }
    async fn delete(&self, _: &str, page_id: i64) {
        self.0.lock().unwrap().remove(&page_id);
    }
}

/// Every request is for this tenant.
struct Only(Org);

#[async_trait::async_trait]
impl OrgResolver for Only {
    async fn resolve(&self, _: &axum::http::request::Parts, _: &Pool) -> Result<Option<Org>, TenancyError> {
        Ok(Some(self.0.clone()))
    }
}

async fn create_tables(pool: &Pool) {
    for entry in inventory::iter::<rustango::core::ModelEntry> {
        if !entry.schema.managed {
            continue;
        }
        let sql = rustango::migrate::ddl::create_table_if_not_exists_sql_with_dialect(pool.dialect(), entry.schema);
        for stmt in sql.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            rustango::sql::raw_execute_pool(stmt, Vec::new(), pool).await.expect("ddl");
        }
    }
}

async fn post(app: &axum::Router, uri: &str, form: &str) {
    let req = Request::post(uri)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(form.to_owned()))
        .unwrap();
    let status = app.clone().oneshot(req).await.expect("response").status();
    assert!(matches!(status, StatusCode::SEE_OTHER | StatusCode::FOUND), "{uri} {form}: {status}");
}

#[tokio::test]
async fn bulk_actions_and_reverts_update_the_search_index() {
    let dir = std::env::temp_dir().join(format!("rcms-search-index-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let url = |name: &str| format!("sqlite:{}?mode=rwc", dir.join(name).display()).replace('\\', "/");
    let registry = Pool::connect(&url("registry.db")).await.expect("registry");
    create_tables(&registry).await;
    let pool = Pool::connect(&url("tenant.db")).await.expect("tenant");
    create_tables(&pool).await;

    let mut org = Org::new("acme");
    org.id = Auto::Set(1);
    org.backend_kind = BackendKind::Sqlite;
    org.storage_mode = StorageMode::Database;
    org.database_url = Some(url("tenant.db"));
    let Pool::Sqlite(sqlite) = registry.clone() else { panic!("sqlite") };
    let secret = || SessionSecret::from_env_or_random();
    let ctx = Arc::new(TenantContext::<sqlx::Sqlite>::new(
        Arc::new(TenantPools::new(sqlite)),
        ChainResolver::new().push(Only(org)),
        secret(),
        secret(),
    ));
    let mut tera = tera::Tera::default();
    rustango_cms::admin::register_templates(&mut tera).expect("templates");
    let app = rustango_cms::admin::router(Arc::new(tera)).layer(axum::Extension(ctx));

    let mut pt = PageType {
        id: Auto::Unset,
        app_label: "cms".to_owned(),
        type_name: "TestPage".to_owned(),
        verbose_name: "Test page".to_owned(),
        default_template: "page.html".to_owned(),
        view_mode: "auto".to_owned(),
        is_creatable: true,
        allowed_parent_types: serde_json::json!([]),
        allowed_child_types: serde_json::json!([]),
        workflow: String::new(),
        created_at: Auto::Unset,
        updated_at: Auto::Unset,
    };
    pt.save(&pool).await.expect("page type");
    let type_id = pt.id.get().copied().expect("type id");
    let page = Page::create_root_pool(&pool, NewPage::new(type_id, "Shoes", "shoes")).await.expect("page");
    let id = page.id.get().copied().expect("id");
    capture(&pool, &page, None).await.expect("draft revision");

    let index = Index::default();
    set_backend(Arc::new(index.clone()));
    let indexed = || index.0.lock().unwrap().contains(&id);

    post(&app, "/cms-admin/pages/bulk", &format!("action=publish&ids={id}")).await;
    assert!(indexed(), "bulk publish indexes the page");
    post(&app, "/cms-admin/pages/bulk", &format!("action=unpublish&ids={id}")).await;
    assert!(!indexed(), "bulk unpublish drops it");

    let revisions = Revision::objects()
        .where_(Revision::page_id.eq(id))
        .order_by(&[("sequence", false)])
        .fetch(&pool)
        .await
        .expect("revisions");
    let rev = |n: usize| revisions[n].id.get().copied().expect("revision id");
    post(&app, &format!("/cms-admin/pages/{id}/revert/{}", rev(1)), "").await;
    assert!(indexed(), "a revert to published indexes it");
    post(&app, &format!("/cms-admin/pages/{id}/revert/{}", rev(0)), "").await;
    assert!(!indexed(), "a revert to the draft drops it");

    post(&app, "/cms-admin/pages/bulk", &format!("action=publish&ids={id}")).await;
    assert!(indexed());
    post(&app, "/cms-admin/pages/bulk", &format!("action=delete&ids={id}")).await;
    assert!(!indexed(), "bulk delete drops it");
}
