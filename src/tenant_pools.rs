//! How many database connections each site may use, from the environment.

use rustango::tenancy::TenantPoolsConfig;

/// Most connections one site's pages use at a time.
const VAR: &str = "RCMS_DB_CONNECTIONS_PER_SITE";

/// The framework's pool settings, with [`RCMS_DB_CONNECTIONS_PER_SITE`](VAR)
/// applied when it is set. For `Cli::with_tenant_pools`.
///
/// Unset, a site in a schema of its own gets 3 connections and one in a
/// database of its own 16. With 3, a busy PostgreSQL site waits for
/// connections while most of the CPU is idle.
#[must_use]
pub fn from_env() -> TenantPoolsConfig {
    let config = TenantPoolsConfig::default();
    let Ok(raw) = std::env::var(VAR) else {
        return config;
    };
    match parse(&raw) {
        Some(n) => config.with_scoped_pool_max_connections(n).with_database_pool_max_connections(n),
        None => {
            tracing::warn!(value = %raw, "{VAR} is not a number above 0; the default applies");
            config
        }
    }
}

fn parse(raw: &str) -> Option<u32> {
    raw.trim().parse().ok().filter(|n| *n > 0)
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn only_a_positive_number_counts() {
        assert_eq!(parse(" 16 "), Some(16));
        for bad in ["", "0", "-1", "many"] {
            assert_eq!(parse(bad), None, "{bad:?}");
        }
    }
}
