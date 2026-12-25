//! The cache that counts failed sign-ins, shared by every server.
//!
//! The framework locks an account after too many wrong passwords. Counted in
//! one process, each server would allow its own tries, so with
//! `RUSTANGO_ENV=prod` the framework refuses to start without a shared cache.
//! [`install`] gives it one that needs no extra server: a table in the
//! registry database.

use std::sync::Arc;

use rustango::cache::DatabaseCache;
use rustango::sql::Pool;

/// The table, in the registry database.
const TABLE: &str = "rustango_cache";

/// Before `Cli::run`: count failed sign-ins in the registry database.
///
/// Does nothing on the `dev` and `test` tiers, for commands other than
/// `runserver`, and when the application installed a cache of its own
/// (`rustango::cache::configure_shared`, for Redis).
///
/// # Errors
/// The registry database can't be reached, or the table can't be made.
pub async fn install() -> Result<(), Box<dyn std::error::Error>> {
    let serves = std::env::args().nth(1).as_deref() == Some("runserver");
    let tier = std::env::var("RUSTANGO_ENV").unwrap_or_default();
    if !serves || matches!(tier.trim(), "dev" | "test") || rustango::cache::shared().is_some() {
        return Ok(());
    }
    let pool = Pool::connect(&rustango::env::database_url_from_env()?).await?;
    install_on(pool).await
}

async fn install_on(pool: Pool) -> Result<(), Box<dyn std::error::Error>> {
    let cache = DatabaseCache::new(pool, TABLE);
    cache.ensure_table().await?;
    rustango::cache::configure_shared(Arc::new(cache));
    Ok(())
}

/// The reverse proxies in front of the site, from `RCMS_TRUSTED_PROXIES`
/// (addresses or networks, separated by commas), for
/// `Cli::with_trusted_proxies`. Their `X-Forwarded-For` names the visitor;
/// without it every visitor has the proxy's address, and one person's wrong
/// passwords lock everybody out.
#[must_use]
pub fn trusted_proxies() -> Vec<String> {
    list(&crate::config::var("TRUSTED_PROXIES").unwrap_or_default())
}

fn list(raw: &str) -> Vec<String> {
    raw.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn proxies_are_a_comma_list() {
        assert_eq!(super::list(" 127.0.0.1, 10.0.0.0/8 ,"), ["127.0.0.1", "10.0.0.0/8"]);
        assert!(super::list("").is_empty());
    }
}
