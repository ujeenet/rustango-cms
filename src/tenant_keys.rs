//! The registry pool and member session key of the request's tenant
//! context, whatever backend the host mounted it for.
//!
//! `TenantScope` is backend-free but does not expose either; the full
//! `TenantContext<DB>` names its backend, so each compiled one is tried.

use std::sync::Arc;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use rustango::sql::sqlx;
use rustango::sql::Pool;
use rustango::tenancy::extractors::{TenantContext, TenantRejection};
use rustango::auth::signed_cookie::SessionSecret;

/// What cms handlers need from the mounted `TenantContext`.
#[derive(Clone)]
pub struct TenantKeys {
    /// The tenant registry.
    pub registry: Pool,
    /// Signs member session cookies and bearer tokens.
    pub session_secret: SessionSecret,
}

impl TenantKeys {
    /// The keys of the context mounted on `parts`, if any.
    #[must_use]
    pub fn of(parts: &Parts) -> Option<Self> {
        fn keys<DB: rustango::tenancy::TenantDb>(ctx: &Arc<TenantContext<DB>>) -> TenantKeys {
            TenantKeys {
                registry: ctx.pools.registry().clone(),
                session_secret: ctx.session_secret.clone(),
            }
        }
        #[cfg(feature = "postgres")]
        if let Some(c) = parts.extensions.get::<Arc<TenantContext<sqlx::Postgres>>>() {
            return Some(keys(c));
        }
        #[cfg(feature = "sqlite")]
        if let Some(c) = parts.extensions.get::<Arc<TenantContext<sqlx::Sqlite>>>() {
            return Some(keys(c));
        }
        #[cfg(feature = "mysql")]
        if let Some(c) = parts.extensions.get::<Arc<TenantContext<sqlx::MySql>>>() {
            return Some(keys(c));
        }
        None
    }
}

impl<S: Send + Sync> FromRequestParts<S> for TenantKeys {
    type Rejection = TenantRejection;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Self::of(parts).ok_or(TenantRejection::MissingContext)
    }
}

/// The tenant pool of `org`, from the registry it was read from.
///
/// # Errors
/// The tenant's pool cannot be opened, or the registry's backend is not compiled in.
pub async fn scoped_pool(
    registry: &Pool,
    org: &rustango::core::tenant::Org,
) -> Result<Pool, rustango::tenancy::TenancyError> {
    use rustango::tenancy::TenantPools;
    match registry {
        #[cfg(feature = "postgres")]
        Pool::Postgres(pg) => TenantPools::<sqlx::Postgres>::new(pg.clone()).scoped_pool(org).await,
        #[cfg(feature = "sqlite")]
        Pool::Sqlite(sq) => TenantPools::<sqlx::Sqlite>::new(sq.clone()).scoped_pool(org).await,
        #[cfg(feature = "mysql")]
        Pool::Mysql(my) => TenantPools::<sqlx::MySql>::new(my.clone()).scoped_pool(org).await,
        #[allow(unreachable_patterns)]
        _ => Err(rustango::tenancy::TenancyError::Validation(
            "the registry's backend is not enabled in rustango-cms".into(),
        )),
    }
}

/// [`scoped_pool`] for [`crate::seed::seed_tenant`], which creates tables
/// and indexes. A schema-mode tenant on Postgres logs in as a role of its
/// own that may only read and write rows, so its set-up runs as the
/// registry's login, on the tenant's schema.
///
/// # Errors
/// As [`scoped_pool`].
pub(crate) async fn setup_pool(
    registry: &Pool,
    org: &rustango::core::tenant::Org,
) -> Result<Pool, rustango::tenancy::TenancyError> {
    #[cfg(feature = "postgres")]
    if let Pool::Postgres(pg) = registry {
        if org.storage_mode == rustango::core::tenant::StorageMode::Schema {
            return rustango::tenancy::TenantPools::<sqlx::Postgres>::new(pg.clone()).ddl_pool(org).await;
        }
    }
    scoped_pool(registry, org).await
}
