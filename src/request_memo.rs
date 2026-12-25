//! What one page view has already read.
//!
//! A page view needs the same small tables in several places: the access
//! guard, the renderer, the menus and the listings each look up page types,
//! restrictions, schemas and locales. Inside [`scope`] each is read once.
//!
//! Nothing outlives the request, so an edit shows on the next one and an
//! access rule is never stale. Outside a scope (the admin, commands, spawned
//! tasks), or for another tenant's pool, every call queries. Errors are not
//! kept: the next caller asks again.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};

use rustango::core::Column as _;
use rustango::sql::{ExecError, FetcherPool as _, Pool};
use tokio::sync::OnceCell;

use crate::locale::Locale;
use crate::page::Page;
use crate::page_builder::model::{PageTypeSchema, STATUS_PUBLISHED};
use crate::page_builder::ComponentEntry;
use crate::page_type_model::PageType;
use crate::view_restriction::{AccessContext, PageViewRestriction};

struct Memo {
    pool: Pool,
    page_types: OnceCell<Vec<PageType>>,
    locales: OnceCell<Vec<Locale>>,
    restrictions: OnceCell<Vec<PageViewRestriction>>,
    aliases: OnceCell<Vec<(String, Page)>>,
    components: OnceCell<HashMap<String, ComponentEntry>>,
    /// By page type id; `None` = the type has no published schema.
    schemas: Mutex<HashMap<i64, Option<PageTypeSchema>>>,
    /// By the page's own tree path.
    ancestors: Mutex<HashMap<String, Vec<Page>>>,
    viewer: Mutex<Option<Arc<Viewer>>>,
}

/// Who looks at the page, and where its site is served.
pub(crate) struct Viewer {
    pub(crate) access: AccessContext,
    /// Where the public router is mounted.
    pub(crate) url_prefix: String,
    /// The page the hostname serves as its root.
    pub(crate) site_prefix: String,
}

tokio::task_local! {
    static MEMO: Arc<Memo>;
}

/// Run `view`, a page view of the tenant behind `pool`, with a memo.
pub(crate) async fn scope<F: Future>(pool: &Pool, view: F) -> F::Output {
    let memo = Memo {
        pool: pool.clone(),
        page_types: OnceCell::new(),
        locales: OnceCell::new(),
        restrictions: OnceCell::new(),
        aliases: OnceCell::new(),
        components: OnceCell::new(),
        schemas: Mutex::default(),
        ancestors: Mutex::default(),
        viewer: Mutex::default(),
    };
    MEMO.scope(Arc::new(memo), view).await
}

fn memo(pool: &Pool) -> Option<Arc<Memo>> {
    MEMO.try_with(Arc::clone).ok().filter(|m| same_pool(&m.pool, pool))
}

/// Whether both handles are one pool. A hook may query another tenant.
fn same_pool(a: &Pool, b: &Pool) -> bool {
    match (a, b) {
        #[cfg(feature = "postgres")]
        (Pool::Postgres(a), Pool::Postgres(b)) => Arc::ptr_eq(&a.connect_options(), &b.connect_options()),
        #[cfg(feature = "mysql")]
        (Pool::Mysql(a), Pool::Mysql(b)) => Arc::ptr_eq(&a.connect_options(), &b.connect_options()),
        #[cfg(feature = "sqlite")]
        (Pool::Sqlite(a), Pool::Sqlite(b)) => Arc::ptr_eq(&a.connect_options(), &b.connect_options()),
        #[allow(unreachable_patterns)]
        _ => false,
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Remember who looks, for links made deep inside the render.
pub(crate) fn set_viewer(pool: &Pool, viewer: Viewer) {
    if let Some(m) = memo(pool) {
        *lock(&m.viewer) = Some(Arc::new(viewer));
    }
}

/// The viewer [`set_viewer`] named; outside a page view, an anonymous one.
pub(crate) async fn viewer(pool: &Pool) -> Arc<Viewer> {
    if let Some(known) = memo(pool).and_then(|m| lock(&m.viewer).clone()) {
        return known;
    }
    Arc::new(Viewer {
        access: crate::view_restriction::access_context(pool, None).await,
        url_prefix: String::new(),
        site_prefix: String::new(),
    })
}

/// The page type with this id.
pub(crate) async fn page_type(pool: &Pool, id: i64) -> Result<Option<PageType>, ExecError> {
    match memo(pool) {
        Some(m) => {
            let all = m.page_types.get_or_try_init(|| PageType::objects().fetch(pool)).await?;
            Ok(all.iter().find(|t| t.id.get().copied() == Some(id)).cloned())
        }
        None => PageType::objects().where_(PageType::id.eq(id)).first(pool).await,
    }
}

/// Every page type.
pub(crate) async fn page_types(pool: &Pool) -> Result<Vec<PageType>, ExecError> {
    match memo(pool) {
        Some(m) => m.page_types.get_or_try_init(|| PageType::objects().fetch(pool)).await.cloned(),
        None => PageType::objects().fetch(pool).await,
    }
}

/// Every locale, active or not.
pub(crate) async fn locales(pool: &Pool) -> Result<Vec<Locale>, ExecError> {
    match memo(pool) {
        Some(m) => m.locales.get_or_try_init(|| Locale::objects().fetch(pool)).await.cloned(),
        None => Locale::objects().fetch(pool).await,
    }
}

/// Every page restriction of the tenant.
pub(crate) async fn restrictions(pool: &Pool) -> Result<Vec<PageViewRestriction>, ExecError> {
    match memo(pool) {
        Some(m) => m
            .restrictions
            .get_or_try_init(|| PageViewRestriction::objects().fetch(pool))
            .await
            .cloned(),
        None => PageViewRestriction::objects().fetch(pool).await,
    }
}

/// Every alias a visitor could open: its tree path and its source page.
pub(crate) async fn aliases(pool: &Pool) -> Result<Vec<(String, Page)>, ExecError> {
    async fn read(pool: &Pool) -> Result<Vec<(String, Page)>, ExecError> {
        let aliases = Page::objects()
            .where_(Page::alias_of.is_not_null())
            .where_(Page::status.is_in(crate::resolver::served_statuses()))
            .fetch(pool)
            .await?;
        let ids: std::collections::BTreeSet<i64> = aliases.iter().filter_map(|a| a.alias_of).collect();
        let mut sources: HashMap<i64, Page> = HashMap::new();
        for chunk in ids.into_iter().collect::<Vec<_>>().chunks(500) {
            let found = Page::objects().where_(Page::id.is_in(chunk.iter().copied())).fetch(pool).await?;
            sources.extend(found.into_iter().filter_map(|p| Some((p.id.get().copied()?, p))));
        }
        Ok(aliases
            .into_iter()
            .filter_map(|a| Some((a.path, sources.get(&a.alias_of?)?.clone())))
            .collect())
    }
    match memo(pool) {
        Some(m) => m.aliases.get_or_try_init(|| read(pool)).await.cloned(),
        None => read(pool).await,
    }
}

/// The reusable page-builder components, by slug.
pub(crate) async fn components(pool: &Pool) -> Result<HashMap<String, ComponentEntry>, ExecError> {
    use crate::page_builder::model::component_map;
    match memo(pool) {
        Some(m) => m.components.get_or_try_init(|| component_map(pool)).await.cloned(),
        None => component_map(pool).await,
    }
}

/// The published schema of each of these page types that has one, read with
/// one query.
pub(crate) async fn published_schemas(
    pool: &Pool,
    type_ids: &[i64],
) -> Result<HashMap<i64, PageTypeSchema>, ExecError> {
    let memo = memo(pool);
    let mut found: HashMap<i64, Option<PageTypeSchema>> = HashMap::new();
    if let Some(m) = &memo {
        let known = lock(&m.schemas);
        found.extend(type_ids.iter().filter_map(|id| Some((*id, known.get(id)?.clone()))));
    }
    let mut missing: Vec<i64> = type_ids.iter().copied().filter(|id| !found.contains_key(id)).collect();
    missing.sort_unstable();
    missing.dedup();
    if !missing.is_empty() {
        let rows = PageTypeSchema::objects()
            .where_(PageTypeSchema::page_type_id.is_in(missing.iter().copied()))
            .where_(PageTypeSchema::status.eq(STATUS_PUBLISHED.to_owned()))
            .fetch(pool)
            .await?;
        let mut read: HashMap<i64, Option<PageTypeSchema>> = missing.into_iter().map(|id| (id, None)).collect();
        for row in rows {
            read.entry(row.page_type_id).and_modify(|slot| {
                slot.get_or_insert(row);
            });
        }
        if let Some(m) = &memo {
            lock(&m.schemas).extend(read.clone());
        }
        found.extend(read);
    }
    Ok(found.into_iter().filter_map(|(id, row)| Some((id, row?))).collect())
}

/// The pages above the page at tree path `path`, root first.
pub(crate) async fn ancestors(pool: &Pool, path: &str) -> Result<Vec<Page>, ExecError> {
    let paths = crate::tree::MaterializedPath::ancestors_of(path);
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let memo = memo(pool);
    if let Some(known) = memo.as_ref().and_then(|m| lock(&m.ancestors).get(path).cloned()) {
        return Ok(known);
    }
    let mut rows = Page::objects().where_(Page::path.is_in(paths)).fetch(pool).await?;
    rows.sort_by(|a, b| a.path.cmp(&b.path));
    if let Some(m) = memo {
        lock(&m.ancestors).insert(path.to_owned(), rows.clone());
    }
    Ok(rows)
}

#[cfg(all(test, feature = "sqlite"))]
mod tests {
    use rustango::core::Model as _;
    use rustango::sql::query_counter::QueryCounter;
    use rustango::sql::Auto;

    use super::*;

    async fn pool_with_type(name: &str) -> Pool {
        let pool = Pool::connect("sqlite::memory:").await.expect("pool");
        for schema in [PageType::SCHEMA, PageTypeSchema::SCHEMA] {
            let sql = rustango::migrate::ddl::create_table_if_not_exists_sql_with_dialect(pool.dialect(), schema);
            for stmt in sql.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                rustango::sql::raw_execute_pool(stmt, Vec::new(), &pool).await.expect("ddl");
            }
        }
        let mut page_type = PageType {
            id: Auto::Unset,
            app_label: "cms".to_owned(),
            type_name: name.to_owned(),
            verbose_name: name.to_owned(),
            default_template: "page.html".to_owned(),
            view_mode: "auto".to_owned(),
            is_creatable: true,
            allowed_parent_types: serde_json::json!([]),
            allowed_child_types: serde_json::json!([]),
            workflow: String::new(),
            created_at: Auto::Unset,
            updated_at: Auto::Unset,
        };
        page_type.save(&pool).await.expect("page type");
        pool
    }

    async fn first_type(pool: &Pool) -> String {
        page_types(pool).await.expect("types")[0].type_name.clone()
    }

    #[tokio::test]
    async fn a_view_reads_each_table_once() {
        let pool = pool_with_type("A").await;
        QueryCounter::scope(scope(&pool, async {
            assert_eq!(first_type(&pool).await, "A");
            assert!(page_type(&pool, 1).await.expect("type").is_some());
            assert!(page_type(&pool, 99).await.expect("type").is_none());
            assert_eq!(QueryCounter::current(), 1);
            // A type without a schema is remembered too; only new ids are read.
            for ids in [&[1][..], &[1], &[1, 2], &[2, 1]] {
                assert!(published_schemas(&pool, ids).await.expect("schemas").is_empty());
            }
            assert_eq!(QueryCounter::current(), 3);
        }))
        .await;
    }

    #[tokio::test]
    async fn another_tenants_pool_never_gets_this_ones_rows() {
        let (a, b) = (pool_with_type("A").await, pool_with_type("B").await);
        scope(&a, async {
            assert_eq!(first_type(&a).await, "A");
            assert_eq!(first_type(&b).await, "B");
            assert_eq!(first_type(&a.clone()).await, "A");
        })
        .await;
    }

    #[tokio::test]
    async fn nothing_outlives_the_view() {
        let pool = pool_with_type("A").await;
        assert_eq!(scope(&pool, first_type(&pool)).await, "A");
        rustango::sql::raw_execute_pool("UPDATE cms_page_type SET type_name = 'New'", Vec::new(), &pool)
            .await
            .expect("rename");
        assert_eq!(scope(&pool, first_type(&pool)).await, "New");
        QueryCounter::scope(async {
            first_type(&pool).await;
            first_type(&pool).await;
            assert_eq!(QueryCounter::current(), 2, "no memo outside a view");
        })
        .await;
    }

    #[tokio::test]
    async fn an_error_is_not_kept() {
        let pool = Pool::connect("sqlite::memory:").await.expect("pool");
        scope(&pool, async {
            assert!(page_types(&pool).await.is_err());
            assert!(page_types(&pool).await.is_err());
        })
        .await;
    }
}
