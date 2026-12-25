//! The bundled CMS migrations, and how they get into a project.
//!
//! `rustango-cms` ships its per-tenant schema (cms_page, cms_page_type,
//! cms_locale, cms_media, …) for both of rustango's migration engines.
//! [`materialize`] writes the set the project needs at start-up:
//!
//! - **Engine v2** (new projects, and those switched with
//!   `manage dbmigrate adopt`): the crate is a rustango *library chain*, app
//!   `cms`. Its files go into `<project>/cms/migrations/` with a
//!   `library.marker`; the folder is the CMS's, so never edit it. Commit it,
//!   and apply with `manage dbmigrate apply`. `manage cms sync` writes the
//!   same files by hand, and gets PostgreSQL tenants ready for the switch
//!   ([`prepare_switch`]).
//! - **Engine v1** (a project that has v1 files): missing files are added to
//!   the project's `migrations/`. Only the marker goes into
//!   `cms/migrations/`, so that a later `dbmigrate adopt` leaves the CMS
//!   tables to the CMS's own chain.
//!
//! MariaDB runs engine v1 only: call [`materialize_v1`] there.
//!
//! ## Wiring
//!
//! ```ignore
//! use rustango::manage::Cli;
//!
//! #[rustango::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let migrations_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
//!         .join("migrations");
//!     // Before the runner reads the folders. Safe to call on every boot.
//!     rustango_cms::migrations::materialize(&migrations_dir)?;
//!
//!     Cli::new()
//!         .tenancy()
//!         .migrations_dir(migrations_dir)
//!         /* … */
//!         .run().await
//! }
//! ```

use std::path::Path;

use rustango::manage::{ArgSpec, CommandContext, CommandError};
use rustango::migrate::library::{Library, LibraryError, SyncReport};
use rustango::migrate::ProjectEngine;
use rustango::sql::Pool;

/// The engine v1 migrations, one entry per JSON file in
/// `rustango-cms/migrations/`, sorted by file stem as on disk. The macro
/// checks the chain, so a broken `prev` fails the build.
pub const MIGRATIONS: &[(&str, &str)] = rustango::embed_migrations!("migrations");

/// The engine v2 chain, app `cms`. Append-only: a released file never changes.
pub const MIGRATIONS_V2: &[(&str, &str)] =
    rustango::embed_migrations!("migrations_v2/cms/migrations");

rustango::register_library!(MIGRATIONS_V2);

fn library() -> Result<Library, LibraryError> {
    Library::new(env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"), MIGRATIONS_V2)
}

/// Write the CMS migrations the project around `target_dir` needs and does
/// not have yet: see the module docs for which engine gets what.
/// Idempotent, so safe on every boot.
///
/// A v2 project whose own chain already holds the CMS tables (it ran
/// `dbmigrate adopt` before the CMS had a v2 chain) is left alone, with a
/// warning: it keeps those tables and gets CMS schema changes from
/// `dbmigrate make`.
///
/// # Errors
/// I/O errors reading or writing the folders, a project that mixes engine v1
/// and v2 files, and an edited or foreign file in `cms/migrations/`.
///
/// # Example
///
/// ```no_run
/// let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
/// rustango_cms::migrations::materialize(&dir).expect("materialize CMS migrations");
/// ```
pub fn materialize(target_dir: &Path) -> std::io::Result<()> {
    let library = library().map_err(std::io::Error::other)?;
    if has_v1_files(target_dir)? {
        materialize_v1(target_dir)?;
        // Only `adopt` needs the marker, so a read-only folder is no reason
        // to refuse the boot.
        if let Err(e) = library.sync(target_dir) {
            tracing::warn!(
                target: "rustango_cms::migrations",
                error = %e,
                "CMS library marker not written; run `manage cms sync` before `dbmigrate adopt`",
            );
        }
        return Ok(());
    }
    // The runner refuses a v2 project without this folder, and a site with no
    // models of its own (a starter theme) never puts a file in it.
    std::fs::create_dir_all(target_dir)?;
    match library.sync(target_dir) {
        Ok(report) => {
            if !report.written.is_empty() {
                tracing::info!(
                    target: "rustango_cms::migrations",
                    dir = %report.folder.display(),
                    count = report.written.len(),
                    "wrote the CMS engine v2 migrations",
                );
            }
            Ok(())
        }
        Err(e @ LibraryError::Owned { .. }) => {
            tracing::warn!(
                target: "rustango_cms::migrations",
                error = %e,
                "the project's own migrations hold the CMS tables; run `dbmigrate make` after a CMS upgrade",
            );
            Ok(())
        }
        Err(e) => Err(std::io::Error::other(e)),
    }
}

/// Write every embedded engine v1 migration into `target_dir` unless a file
/// of that name exists. [`materialize`] calls it for a project on engine v1.
/// Call it yourself for a new project on MariaDB, which engine v2 refuses.
///
/// # Errors
/// I/O errors creating the directory or writing files.
pub fn materialize_v1(target_dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(target_dir)?;
    let mut wrote = 0usize;
    for (name, json) in MIGRATIONS {
        let path = target_dir.join(format!("{name}.json"));
        if path.exists() {
            continue;
        }
        std::fs::write(&path, json)?;
        wrote += 1;
    }
    if wrote > 0 {
        tracing::info!(
            target: "rustango_cms::migrations",
            dir = %target_dir.display(),
            count = wrote,
            "materialized bundled CMS migrations",
        );
    }
    Ok(())
}

/// Write the engine v2 chain into the project around `dir`, after asking the
/// server behind `pool` whether it runs engine v2. `manage cms sync` calls it.
///
/// # Errors
/// As [`Library::sync_on`].
pub async fn sync(dir: &Path, pool: &Pool) -> Result<SyncReport, LibraryError> {
    library()?.sync_on(dir, pool).await
}

/// Get every tenant of `registry` ready for the first `dbmigrate apply` after
/// `dbmigrate adopt`; a database without tenants counts as the only one.
/// Returns how many were changed. `manage cms sync` calls it.
///
/// On PostgreSQL it drops the full-text search index of each tenant engine v2
/// has not taken over yet, because the switch is refused while it is there.
/// The next start of the site makes it again; until then a search is slower,
/// not wrong. Nothing to do on other databases, or for a tenant that switched.
///
/// # Errors
/// The first tenant that cannot be reached or changed.
pub async fn prepare_switch(registry: &Pool) -> Result<usize, crate::seed::SeedError> {
    #[cfg(feature = "postgres")]
    if registry.as_postgres().is_some() {
        use rustango::sql::FetcherPool as _;
        let mut changed = usize::from(crate::search::release_pg_fts_index(registry).await?);
        if crate::tenant_templates::has_own_table(registry, "rustango_orgs").await? {
            // Inactive ones too: `apply` takes every tenant or none.
            for org in rustango::core::tenant::Org::objects().fetch(registry).await? {
                let pool = crate::tenant_keys::setup_pool(registry, &org).await?;
                changed += usize::from(crate::search::release_pg_fts_index(&pool).await?);
            }
        }
        return Ok(changed);
    }
    let _ = registry;
    Ok(0)
}

/// Whether the project around `dir` is on engine v1 with files to show for
/// it; a project with no migration yet is not.
fn has_v1_files(dir: &Path) -> std::io::Result<bool> {
    let engine = ProjectEngine::of_project(dir).map_err(std::io::Error::other)?;
    if engine != ProjectEngine::V1 {
        return Ok(false);
    }
    let mut folders = rustango::migrate::discover_migration_dirs(rustango::migrate::project_root_of(dir));
    folders.push(dir.to_path_buf());
    for folder in folders {
        // The framework's own chain never decides the engine.
        let system = folder
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|n| n == "system");
        if system || !folder.is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(&folder)? {
            if entry?.path().extension().is_some_and(|e| e == "json") {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

const USAGE: &str = "cms sync [<migrations dir>]";

async fn command(mut ctx: CommandContext, args: Vec<String>) -> Result<(), CommandError> {
    let args = ArgSpec::new(USAGE).positionals(2).parse(&args)?;
    if args.required(0)? != "sync" {
        return Err(format!("usage: {USAGE}").into());
    }
    let dir = args.positional(1).unwrap_or("migrations");
    let report = sync(Path::new(dir), ctx.pool()).await?;
    let released = if report.server_v1_only || report.marker_only {
        0
    } else {
        prepare_switch(ctx.pool()).await?
    };
    let out = ctx.stdout();
    if released > 0 {
        writeln!(
            out,
            "Dropped the search index of {released} tenant(s) for the switch to engine v2. Run `dbmigrate apply` now; the next start of the site makes the index again."
        )?;
    }
    for path in &report.written {
        writeln!(out, "Wrote {}", path.display())?;
    }
    if report.server_v1_only {
        writeln!(out, "This server runs engine v1 only: the CMS tables come from the files in `migrations/`.")?;
    } else if report.marker_only {
        writeln!(out, "This project is on engine v1. Run `dbmigrate adopt`, then `cms sync` again.")?;
    } else if report.written.is_empty() {
        writeln!(out, "{} is up to date.", report.folder.display())?;
    } else {
        writeln!(out, "Commit the files, then run `dbmigrate apply`.")?;
    }
    Ok(())
}

rustango::register_command!(
    "cms",
    "Write the CMS migrations into the project: `cms sync`",
    command
);
