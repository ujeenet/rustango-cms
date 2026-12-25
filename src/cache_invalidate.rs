//! Targeted page-cache invalidation hook.
//!
//! The public router (see [`crate::router()`]) layers
//! [`rustango::cache::page::CachePageLayer`] in front of CMS page
//! responses; that layer is TTL-based and emits the response under
//! a key derived from `(method, path, host, vary-on)`. After an
//! admin save the public response is stale until the TTL elapses.
//!
//! This module defines a [`PageCacheInvalidator`] trait that the
//! host app can register on the admin state (`crate::admin::AdminState`). When
//! present, every admin handler that mutates a page URL fires the
//! invalidator on the affected URLs. Hosts that don't register one
//! keep the old TTL-only behavior — the trait is purely opt-in.
//!
//! Two built-in invalidators ship:
//!
//! - [`BoxedCacheInvalidator`] — purges through
//!   [`CachePageLayer::invalidate`](rustango::cache::page::CachePageLayer::invalidate).
//!   Use when the admin handler holds an `Arc<BoxedCache>` to the same
//!   cache the public layer is using.
//! - [`Noop`] — does nothing. Returned from `default()` so the
//!   trait object can be unconditionally invoked from handler code
//!   without `Option` plumbing.

use std::sync::Arc;

use async_trait::async_trait;
use rustango::cache::BoxedCache;
use rustango::cache::page::{CachePageLayer, PageKey};
use rustango::core::tenant::TenantSlug;

/// Hook called by admin handlers after a page-content mutation.
/// Implementations should fan out to whatever cache backend the
/// public router uses (in-memory `CachePageLayer`, Cloudflare,
/// Varnish, …) and drop the keys identified by the URL list.
///
/// Failures are intentionally swallowed by the handler (cache
/// invalidation is best-effort; a stale render is worse than a
/// failed save). Implementations should log internally.
#[async_trait]
pub trait PageCacheInvalidator: Send + Sync + 'static {
    /// There is no cache behind this one: callers may skip finding out what
    /// to purge.
    fn keeps_nothing(&self) -> bool {
        false
    }

    /// Drop the cache entry for the public render of `url_path` on
    /// the given tenant (slug and org id, as the page cache keys it).
    /// Hosts pass the unprefixed page URL — the implementation appends
    /// the configured URL prefix + host(s) before computing the cache key.
    async fn invalidate_url(&self, tenant: &TenantSlug, url_path: &str);

    /// Drop every cache entry whose URL starts with `url_path` /
    /// (the page itself + every descendant). Called after a slug
    /// rename, a move, or a subtree delete.
    async fn invalidate_subtree(&self, tenant: &TenantSlug, url_path: &str) {
        // Default: fan out by enumerating the explicit URL list at
        // the call site. Implementations that can do efficient
        // prefix purges (Cloudflare wildcard purge, Redis SCAN +
        // DEL on the key pattern) should override.
        self.invalidate_url(tenant, url_path).await;
    }

    /// Drop the cache entries for many page URLs at once. The
    /// default loops over [`Self::invalidate_url`] — preserving the
    /// per-URL behavior — but backends with a bulk-purge API
    /// (Cloudflare `files`, Azure CDN `contentPaths`) should override
    /// this to issue a single request instead of N. The purge fan-out
    /// in [`crate::task_queue::purge_urls`] calls this so a batch
    /// backend collapses a multi-URL save into one round-trip.
    async fn invalidate_urls(&self, tenant: &TenantSlug, url_paths: &[String]) {
        for url in url_paths {
            self.invalidate_url(tenant, url).await;
        }
    }
}

/// Supplies the OAuth2 bearer token for the cloud-CDN backends that
/// authenticate against a Google / Azure management API.
///
/// Both APIs take a short-lived (~1h) access token. Production
/// deployments should implement this against their environment's
/// token endpoint — the GCE/GKE metadata server, a workload-identity
/// exchange, or a refreshing `gcloud auth` / `az account` helper — so
/// the token is renewed before it expires. `None` means "no token
/// available right now"; the purge is then skipped (best-effort, per
/// the [`PageCacheInvalidator`] contract).
#[async_trait]
pub trait AccessTokenSource: Send + Sync + 'static {
    /// Return a fresh bearer token, or `None` to skip the purge.
    async fn token(&self) -> Option<String>;
}

/// Fixed bearer token. Fine for one-shot scripts, short-lived jobs,
/// and tests; **not** for a long-running server, where the token will
/// expire (~1h) — implement [`AccessTokenSource`] against your token
/// endpoint instead so it refreshes.
#[derive(Debug, Clone)]
pub struct StaticToken(pub String);

#[async_trait]
impl AccessTokenSource for StaticToken {
    async fn token(&self) -> Option<String> {
        Some(self.0.clone())
    }
}

/// No-op invalidator returned from [`Arc<dyn PageCacheInvalidator>::default`].
/// Lets handler code call `invalidator.invalidate_url(...).await`
/// without `if let Some(...) = ...` plumbing when the host hasn't
/// registered a real one.
#[derive(Default, Debug, Clone, Copy)]
pub struct Noop;

#[async_trait]
impl PageCacheInvalidator for Noop {
    fn keeps_nothing(&self) -> bool {
        true
    }

    async fn invalidate_url(&self, _tenant: &TenantSlug, _url_path: &str) {}
}

/// Convenience constructor — returns an `Arc<dyn PageCacheInvalidator>`
/// pointing at [`Noop`].
#[must_use]
pub fn noop() -> Arc<dyn PageCacheInvalidator> {
    Arc::new(Noop)
}

/// Register an after-commit purge of `url_paths` for the enclosing
/// [`rustango::sql::atomic`] block. The purge fires **only if
/// the transaction commits** — on rollback the queued callback is
/// dropped and nothing is evicted, so a failed save can never knock a
/// still-valid entry out of the public cache.
///
/// `on_commit` callbacks are synchronous; the (async) purge is
/// therefore driven on a detached `tokio::spawn` task, so the admin
/// response isn't blocked on the purge round-trips.
///
/// Inside that task the purge goes through
/// [`crate::task_queue::purge_urls`]: when a background queue is
/// configured it dispatches a **retriable** `CachePurgeJob`; otherwise
/// it purges **inline** in list order (the original behavior).
///
/// No-op (registers nothing) when `url_paths` is empty.
///
/// # Panics
/// Panics if called outside an `atomic` scope — the callback would
/// never fire. See [`rustango::sql::on_commit`].
pub fn invalidate_urls_on_commit(
    invalidator: Arc<dyn PageCacheInvalidator>,
    tenant: TenantSlug,
    url_paths: Vec<String>,
) {
    if url_paths.is_empty() {
        return;
    }
    rustango::sql::on_commit(move || {
        tokio::spawn(async move {
            crate::task_queue::purge_urls(invalidator, tenant, url_paths).await;
        });
    });
}

/// `url_paths`, tree paths of pages, with every other address the same
/// content is served at: aliases of those pages, the shorter path on a
/// hostname that serves one page as its root, and the form with a slash at
/// the end. A failed lookup leaves those to their TTL.
async fn every_address(pool: &rustango::sql::Pool, url_paths: Vec<String>) -> Vec<String> {
    use crate::page::Page;
    use rustango::core::Column as _;
    use rustango::sql::FetcherPool as _;
    async fn aliases(pool: &rustango::sql::Pool, urls: &[String]) -> Result<Vec<String>, rustango::sql::ExecError> {
        let mut found = Vec::new();
        for chunk in urls.chunks(500) {
            let pages = Page::objects().where_(Page::url_path.is_in(chunk.to_vec())).fetch(pool).await?;
            let ids: Vec<i64> = pages.iter().filter_map(|p| p.id.get().copied()).collect();
            if !ids.is_empty() {
                let rows = Page::objects().where_(Page::alias_of.is_in(ids)).fetch(pool).await?;
                found.extend(rows.into_iter().map(|a| a.url_path));
            }
        }
        Ok(found)
    }
    async fn site_roots(pool: &rustango::sql::Pool) -> Result<Vec<String>, rustango::sql::ExecError> {
        let ids: Vec<i64> = crate::site::all(pool).await?.into_iter().map(|s| s.root_page_id).collect();
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let roots = Page::objects().where_(Page::id.is_in(ids)).fetch(pool).await?;
        Ok(roots.into_iter().map(|p| p.url_path).filter(|u| u != "/").collect())
    }
    let warn = |e: &rustango::sql::ExecError| {
        tracing::warn!(target: "rustango_cms::cache_invalidate", error = %e, "some addresses not purged");
    };
    let mut all: std::collections::BTreeSet<String> = url_paths.iter().cloned().collect();
    match aliases(pool, &url_paths).await {
        Ok(found) => all.extend(found),
        Err(e) => warn(&e),
    }
    match site_roots(pool).await {
        Ok(roots) => {
            let short: Vec<String> =
                roots.iter().flat_map(|root| all.iter().map(move |u| crate::site::to_public_path(root, u))).collect();
            all.extend(short);
        }
        Err(e) => warn(&e),
    }
    let slashed: Vec<String> = all.iter().filter(|u| !u.ends_with('/')).map(|u| format!("{u}/")).collect();
    all.extend(slashed);
    all.into_iter().collect()
}

/// Purge pages by their tree paths, at [`every_address`] they answer.
pub(crate) async fn purge_everywhere(
    pool: &rustango::sql::Pool,
    invalidator: Arc<dyn PageCacheInvalidator>,
    tenant: TenantSlug,
    url_paths: Vec<String>,
) {
    if url_paths.is_empty() || invalidator.keeps_nothing() {
        return;
    }
    let urls = every_address(pool, url_paths).await;
    crate::task_queue::purge_urls(invalidator, tenant, urls).await;
}

/// [`purge_everywhere`] once the enclosing atomic block commits, like
/// [`invalidate_urls_on_commit`]. A page the block deletes no longer names
/// its aliases by then: list their paths too.
pub(crate) fn purge_everywhere_on_commit(
    pool: &rustango::sql::Pool,
    invalidator: Arc<dyn PageCacheInvalidator>,
    tenant: TenantSlug,
    url_paths: Vec<String>,
) {
    if url_paths.is_empty() {
        return;
    }
    let pool = pool.clone();
    rustango::sql::on_commit(move || {
        tokio::spawn(async move { purge_everywhere(&pool, invalidator, tenant, url_paths).await });
    });
}

/// Purge a page, every page under it and the aliases of them all, after a change that applies to
/// the whole subtree: who may see it. Without this a page made private
/// would still be served to everybody from the cache. Best-effort.
pub(crate) async fn purge_page_and_below(
    pool: &rustango::sql::Pool,
    invalidator: Arc<dyn PageCacheInvalidator>,
    tenant: TenantSlug,
    page_id: i64,
) {
    use crate::page::Page;
    use rustango::core::Column as _;
    let page = match Page::objects().where_(Page::id.eq(page_id)).first(pool).await {
        Ok(Some(page)) => page,
        Ok(None) => return,
        Err(e) => {
            tracing::warn!(target: "rustango_cms::cache_invalidate", page_id, error = %e, "page cache not purged");
            return;
        }
    };
    let mut pages = vec![page];
    match pages[0].descendants(pool).await {
        Ok(below) => pages.extend(below),
        Err(e) => {
            tracing::warn!(target: "rustango_cms::cache_invalidate", page_id, error = %e, "pages below not purged");
        }
    }
    let urls = pages.into_iter().map(|p| p.url_path).collect();
    purge_everywhere(pool, invalidator, tenant, urls).await;
}

/// Built-in invalidator over the same [`BoxedCache`] the public
/// [`CachePageLayer`] uses. Keys come from the framework's own
/// [`CachePageLayer::invalidate`], which purges every cached variant of
/// a path (any query, any vary value), under the tenant it is given.
pub struct BoxedCacheInvalidator {
    /// Keyed like the public layer: same cache and `key_prefix`.
    layer: CachePageLayer,
    /// Tenant slug → public Host header values that should be
    /// invalidated. Most apps map each tenant to one host; some
    /// (apex + subdomain) supply multiple. If a tenant slug isn't
    /// in the map, the invalidator falls back to `default_hosts`.
    hosts_by_tenant: std::collections::HashMap<String, Vec<String>>,
    /// Fallback host list (used when a tenant isn't named in the
    /// map). Useful for single-tenant deployments where every URL
    /// lives under the same Host.
    default_hosts: Vec<String>,
    /// Vary-on header values for the exact entry deleted with each path.
    vary_values: Vec<(String, String)>,
}

impl BoxedCacheInvalidator {
    /// Build a new invalidator targeting `cache` with the public
    /// router's `key_prefix`.
    #[must_use]
    pub fn new(cache: BoxedCache, key_prefix: impl Into<String>) -> Self {
        Self {
            layer: CachePageLayer::new(cache).key_prefix(key_prefix),
            hosts_by_tenant: std::collections::HashMap::new(),
            default_hosts: Vec::new(),
            vary_values: Vec::new(),
        }
    }

    /// Map a tenant slug to one or more Host header values. Both
    /// `acme.localhost` and `acme.localhost:8090` should be added
    /// when the same site is reachable via both.
    #[must_use]
    pub fn with_tenant_hosts(
        mut self,
        tenant_slug: impl Into<String>,
        hosts: impl IntoIterator<Item = String>,
    ) -> Self {
        self.hosts_by_tenant
            .insert(tenant_slug.into(), hosts.into_iter().collect());
        self
    }

    /// Fallback host list — used when a tenant slug isn't in the
    /// per-tenant map. Set this in single-tenant deployments where
    /// every CMS URL lives under the same Host.
    #[must_use]
    pub fn with_default_hosts(mut self, hosts: impl IntoIterator<Item = String>) -> Self {
        self.default_hosts = hosts.into_iter().collect();
        self
    }

    /// Mirror the public layer's `vary_on(...)` declarations. The path's
    /// every variant is purged anyway; these pick the exact entry that is
    /// also deleted at once.
    #[must_use]
    pub fn with_vary_values(mut self, pairs: impl IntoIterator<Item = (String, String)>) -> Self {
        self.vary_values = pairs.into_iter().collect();
        let names: Vec<String> = self.vary_values.iter().map(|(n, _)| n.clone()).collect();
        self.layer = self.layer.vary_on(&names);
        self
    }

    /// The page keys to purge for `url_path` on `tenant`.
    fn pages_for(&self, tenant: &TenantSlug, url_path: &str) -> Vec<PageKey> {
        self.hosts_by_tenant
            .get(&tenant.slug)
            .unwrap_or(&self.default_hosts)
            .iter()
            .map(|host| {
                let mut page = PageKey::new(url_path, host.as_str()).tenant(tenant);
                for (name, value) in &self.vary_values {
                    page = page.vary(name, value.as_str());
                }
                page
            })
            .collect()
    }
}

#[async_trait]
impl PageCacheInvalidator for BoxedCacheInvalidator {
    async fn invalidate_url(&self, tenant: &TenantSlug, url_path: &str) {
        let pages = self.pages_for(tenant, url_path);
        if pages.is_empty() {
            tracing::debug!(
                target: "rustango_cms::cache_invalidate",
                tenant = %tenant.slug,
                "no hosts configured — skipping cache invalidation"
            );
            return;
        }
        match self.layer.invalidate(&pages).await {
            Ok(()) => tracing::debug!(
                target: "rustango_cms::cache_invalidate",
                tenant = %tenant.slug,
                path = %url_path,
                "purged"
            ),
            Err(e) => tracing::warn!(
                target: "rustango_cms::cache_invalidate",
                tenant = %tenant.slug,
                path = %url_path,
                error = %e,
                "cache purge failed (continuing — TTL will catch up)"
            ),
        }
    }
}

#[cfg(test)]
mod on_commit_tests {
    use super::*;

    #[test]
    fn empty_url_list_is_a_noop_outside_atomic() {
        // No URLs → returns before touching `on_commit`, so it must not
        // panic even though we're not inside an `atomic` scope.
        invalidate_urls_on_commit(noop(), TenantSlug::new(1, "acme"), vec![]);
    }

    #[test]
    #[should_panic(expected = "on_commit")]
    fn non_empty_outside_atomic_panics() {
        // A non-empty list registers an `on_commit` callback, which the
        // framework rejects outside an `atomic` scope — proof the helper
        // is wired to the commit hook (and won't silently drop a purge).
        invalidate_urls_on_commit(noop(), TenantSlug::new(1, "acme"), vec!["/about".to_owned()]);
    }
}

// Behavioral commit/rollback coverage runs against a serverless
// SQLite-in-memory pool, so it's gated on the `sqlite` feature:
//   cargo test --lib --no-default-features --features sqlite on_commit_db
#[cfg(all(test, feature = "sqlite"))]
mod on_commit_db_tests {
    use super::*;
    use rustango::sql::Pool;
    use std::sync::Mutex;

    /// Records every purged URL so the test can assert the after-commit
    /// fan-out (and its absence on rollback).
    struct Recorder(Arc<Mutex<Vec<String>>>);

    #[async_trait]
    impl PageCacheInvalidator for Recorder {
        async fn invalidate_url(&self, _tenant: &rustango::core::tenant::TenantSlug, url_path: &str) {
            self.0
                .lock()
                .expect("recorder mutex")
                .push(url_path.to_owned());
        }
    }

    async fn mem_pool() -> Pool {
        Pool::connect("sqlite::memory:")
            .await
            .expect("sqlite in-memory pool")
    }

    /// The purge runs on a detached task; yield until it records at
    /// least `n` URLs (bounded so a regression fails instead of hangs).
    async fn wait_until(urls: &Arc<Mutex<Vec<String>>>, n: usize) -> Vec<String> {
        for _ in 0..5000 {
            {
                let g = urls.lock().expect("recorder mutex");
                if g.len() >= n {
                    return g.clone();
                }
            }
            tokio::task::yield_now().await;
        }
        urls.lock().expect("recorder mutex").clone()
    }

    #[tokio::test]
    async fn commit_fires_the_purge_in_order() {
        let pool = mem_pool().await;
        let urls = Arc::new(Mutex::new(Vec::new()));
        let inv: Arc<dyn PageCacheInvalidator> = Arc::new(Recorder(urls.clone()));

        rustango::atomic!(&pool, |_tx| {
            invalidate_urls_on_commit(
                inv.clone(),
                TenantSlug::new(1, "acme"),
                vec!["/about".to_owned(), "/news".to_owned()],
            );
            assert_eq!(rustango::sql::on_commit_pending(), 1, "one callback queued");
            Ok::<(), rustango::sql::ExecError>(())
        })
        .await
        .expect("atomic commit");

        assert_eq!(
            wait_until(&urls, 2).await,
            vec!["/about".to_owned(), "/news".to_owned()]
        );
    }

    #[tokio::test]
    async fn rollback_drops_the_purge() {
        let pool = mem_pool().await;
        let urls = Arc::new(Mutex::new(Vec::new()));
        let inv: Arc<dyn PageCacheInvalidator> = Arc::new(Recorder(urls.clone()));

        let res = rustango::atomic!(&pool, |_tx| {
            invalidate_urls_on_commit(inv.clone(), TenantSlug::new(1, "acme"), vec!["/about".to_owned()]);
            assert_eq!(
                rustango::sql::on_commit_pending(),
                1,
                "callback queued pre-rollback"
            );
            Err::<(), rustango::sql::ExecError>(rustango::sql::ExecError::EmptyReturning)
        })
        .await;
        assert!(res.is_err(), "atomic should roll back");

        // Give any (erroneously) spawned task room to run, then assert
        // nothing was purged — the callback must have been dropped.
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
        assert!(
            urls.lock().expect("recorder mutex").is_empty(),
            "rollback must not purge"
        );
    }
}

#[cfg(all(test, feature = "sqlite"))]
mod address_tests {
    use super::every_address;
    use crate::page::Page;
    use crate::page_type_model::PageType;
    use crate::tree_ops::NewPage;
    use rustango::sql::{Auto, Pool};

    /// A purge reaches the copies kept under a page's other addresses.
    #[tokio::test]
    async fn a_page_is_purged_at_its_alias_its_hostname_and_with_a_slash() {
        let pool = Pool::connect("sqlite::memory:").await.expect("pool");
        for entry in inventory::iter::<rustango::core::ModelEntry> {
            let sql = rustango::migrate::ddl::create_table_if_not_exists_sql_with_dialect(pool.dialect(), entry.schema);
            for stmt in sql.split(';').map(str::trim).filter(|s| entry.schema.managed && !s.is_empty()) {
                rustango::sql::raw_execute_pool(stmt, Vec::new(), &pool).await.expect("ddl");
            }
        }
        let mut kind = PageType {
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
        kind.save(&pool).await.expect("page type");
        let kind = kind.id.get().copied().expect("id");
        let page = Page::create_root_pool(&pool, NewPage::new(kind, "Shop", "shop")).await.expect("page");
        let id = page.id.get().copied().expect("id");
        let mut alias = Page::create_root_pool(&pool, NewPage::new(kind, "Shop", "store")).await.expect("alias");
        alias.alias_of = Some(id);
        alias.save(&pool).await.expect("alias");
        let mut site = crate::site::Site {
            id: Auto::Unset,
            hostname: "shop.example".to_owned(),
            root_page_id: id,
            created_at: Auto::Unset,
        };
        site.save(&pool).await.expect("site");

        let all = every_address(&pool, vec!["/shop".to_owned(), "/shop/tea".to_owned()]).await;
        for url in ["/", "/shop", "/shop/", "/shop/tea", "/shop/tea/", "/store", "/store/", "/tea", "/tea/"] {
            assert!(all.iter().any(|a| a == url), "{url} is missing from {all:?}");
        }
    }
}
