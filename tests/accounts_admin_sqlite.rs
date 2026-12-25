//! What the account and privacy screens do that no browser can see: the
//! mail they send, the columns they set and the cache entries they purge.
#![cfg(feature = "sqlite")]

use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use rustango::auth::signed_cookie::{PasswordFingerprint, SessionSecret};
use rustango::core::tenant::{BackendKind, Org, StorageMode, TenantSlug};
use rustango::core::{Column as _, UserId};
use rustango::email::{Email, MailError, Mailer};
use rustango::sql::{sqlx, Auto, Pool};
use rustango::tenancy::auth::User;
use rustango::tenancy::extractors::TenantContext;
use rustango::tenancy::tenant_console::{encode, TenantSessionPayload, COOKIE_NAME};
use rustango::tenancy::{ChainResolver, OrgResolver, TenancyError, TenantPools};
use rustango_cms::cache_invalidate::PageCacheInvalidator;
use rustango_cms::page::Page;
use rustango_cms::page_type_model::PageType;
use rustango_cms::tree_ops::NewPage;
use tower::ServiceExt as _;

const HOST: &str = "acme.example.test";

/// Keeps the text of every mail instead of sending it.
#[derive(Clone, Default)]
struct Outbox(Arc<Mutex<Vec<String>>>);

#[async_trait::async_trait]
impl Mailer for Outbox {
    async fn send(&self, email: &Email) -> Result<(), MailError> {
        self.0.lock().unwrap().push(email.body.clone());
        Ok(())
    }
}

/// The addresses purged from the page cache.
#[derive(Clone, Default)]
struct Purged(Arc<Mutex<Vec<String>>>);

#[async_trait::async_trait]
impl PageCacheInvalidator for Purged {
    async fn invalidate_url(&self, _: &TenantSlug, url_path: &str) {
        self.0.lock().unwrap().push(url_path.to_owned());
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

struct Site {
    app: axum::Router,
    pool: Pool,
    org: Org,
    secret: SessionSecret,
    outbox: Outbox,
    purged: Purged,
}

async fn site(name: &str) -> Site {
    let dir = std::env::temp_dir().join(format!("rcms-accounts-{name}-{}", std::process::id()));
    // A process number comes back: an earlier run may have left its databases.
    let _ = std::fs::remove_dir_all(&dir);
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
    let secret = SessionSecret::from_env_or_random();
    let ctx = Arc::new(TenantContext::<sqlx::Sqlite>::new(
        Arc::new(TenantPools::new(sqlite)),
        ChainResolver::new().push(Only(org.clone())),
        secret.clone(),
        secret.clone(),
    ));
    let mut tera = tera::Tera::default();
    rustango_cms::admin::register_templates(&mut tera).expect("templates");
    let (tera, outbox, purged) = (Arc::new(tera), Outbox::default(), Purged::default());
    let app = rustango_cms::admin::router_with_mailer(
        Arc::clone(&tera),
        Arc::new(purged.clone()),
        Arc::new(outbox.clone()),
        "cms@example.test",
    )
    .merge(rustango_cms::admin::public_router_with_mailer(tera, Arc::new(outbox.clone()), "cms@example.test"))
    .layer(axum::Extension(ctx));
    Site { app, pool, org, secret, outbox, purged }
}

impl Site {
    async fn user(&self, name: &str) -> User {
        let mut user = User::new(name, "not-a-real-hash");
        user.email = Some(format!("{name}@example.test"));
        user.is_superuser = true;
        user.insert(&self.pool).await.expect("user");
        user
    }

    /// The session cookie of `user`.
    fn session(&self, user: &User) -> String {
        let id = UserId::new(user.id.get().copied().expect("id"));
        let tenant = TenantSlug::of(&self.org).expect("tenant");
        let bound = PasswordFingerprint::of(&self.secret, &user.password_hash);
        let payload = TenantSessionPayload::new(id, &tenant, 3600, bound);
        format!("{COOKIE_NAME}={}", encode(&self.secret, &payload))
    }

    async fn post(&self, uri: &str, cookie: &str, form: &[(&str, &str)]) -> (StatusCode, String) {
        let body = form
            .iter()
            .map(|(k, v)| format!("{k}={}", rustango::http::url_codec::url_encode(v)))
            .collect::<Vec<_>>()
            .join("&");
        let req = Request::post(uri)
            .header("host", HOST)
            .header("cookie", cookie)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(body))
            .unwrap();
        let res = self.app.clone().oneshot(req).await.expect("response");
        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX).await.expect("body");
        (status, String::from_utf8_lossy(&bytes).into_owned())
    }

    /// The link in the last mail sent.
    fn mailed_link(&self) -> String {
        let outbox = self.outbox.0.lock().unwrap();
        let mail = outbox.last().expect("a mail");
        mail.split_whitespace().find(|w| w.contains("/confirm?")).expect("a link").to_owned()
    }
}

#[tokio::test]
async fn the_mail_about_a_new_address_has_a_whole_link() {
    let site = site("email").await;
    let ann = site.user("ann").await;
    let (status, body) = site.post("/cms-admin/me/email", &site.session(&ann), &[("new_email", "New@Example.test")]).await;
    assert_eq!(status, StatusCode::FOUND, "{body}");
    let link = site.mailed_link();
    assert!(link.contains(&format!("//{HOST}/cms-admin/me/email/confirm?")), "{link}");
}

#[tokio::test]
async fn a_password_reset_records_when_the_password_changed() {
    let site = site("reset").await;
    let bea = site.user("bea").await;
    let (status, _) = site.post("/cms-admin/password-reset", "", &[("username", "bea")]).await;
    assert_eq!(status, StatusCode::OK);
    let link = site.mailed_link();
    let token = &link[link.find("/cms-admin/").expect("path")..];

    let short = [("token", token), ("password", "short"), ("password_confirm", "short")];
    let (_, page) = site.post("/cms-admin/password-reset/confirm", "", &short).await;
    assert!(page.contains("at least 12 characters"), "{page}");
    let title = page.split("<title>").nth(1).and_then(|t| t.split("</title>").next()).unwrap_or_default();
    assert!(title.contains("acme"), "the page keeps the site's name: {title}");

    let good = [("token", token), ("password", "A-new-pass-123"), ("password_confirm", "A-new-pass-123")];
    let (status, _) = site.post("/cms-admin/password-reset/confirm", "", &good).await;
    assert_eq!(status, StatusCode::OK);
    let after = User::objects().where_(User::username.eq("bea".to_owned())).first(&site.pool).await.unwrap().unwrap();
    assert_ne!(after.password_hash, bea.password_hash, "control: the password changed");
    assert!(after.password_changed_at.is_some());
}

#[tokio::test]
async fn changing_who_sees_a_page_purges_it_the_pages_under_it_and_their_aliases() {
    let site = site("privacy").await;
    let admin = site.session(&site.user("ann").await);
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
    pt.save(&site.pool).await.expect("page type");
    let type_id = pt.id.get().copied().expect("type id");
    let top = Page::create_root_pool(&site.pool, NewPage::new(type_id, "Trade", "trade")).await.expect("page");
    let child = Page::create_child_pool(&site.pool, &top, NewPage::new(type_id, "Prices", "prices")).await.expect("child");
    let mut alias = Page::create_root_pool(&site.pool, NewPage::new(type_id, "Rates", "rates")).await.expect("alias");
    alias.alias_of = child.id.get().copied();
    alias.save(&site.pool).await.expect("alias");
    Page::create_root_pool(&site.pool, NewPage::new(type_id, "Shop", "shop")).await.expect("other");
    let uri = format!("/cms-admin/pages/{}/privacy", top.id.get().copied().expect("id"));
    let purged = || std::mem::take(&mut *site.purged.0.lock().unwrap());

    for kind in ["login", "none"] {
        let (status, body) = site.post(&uri, &admin, &[("kind", kind)]).await;
        assert_eq!(status, StatusCode::FOUND, "{body}");
        assert_eq!(
            purged(),
            ["/rates", "/rates/", "/trade", "/trade/", "/trade/prices", "/trade/prices/"],
            "{kind}"
        );
    }
    site.post(&uri, &admin, &[("kind", "none")]).await;
    assert!(purged().is_empty(), "nothing changed, nothing to purge");
}
