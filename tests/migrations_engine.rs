//! The CMS migrations on both of rustango's engines: a new project gets the
//! engine v2 chain, a v1 project keeps its v1 files and can switch with
//! `dbmigrate adopt`, and a project whose own chain holds the CMS tables is
//! left alone. SQLite with its feature; Postgres with `DATABASE_URL`, MySQL
//! with `MYSQL_TEST_URL`.

use std::path::{Path, PathBuf};

use rustango::migrate::ProjectEngine;
use rustango::sql::Pool;
use rustango_cms::migrations::{materialize, materialize_v1, prepare_switch, MIGRATIONS, MIGRATIONS_V2};
use rustango_cms::tenant_templates::database_birth;

/// A fresh project folder with an empty `migrations/`.
fn project(name: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("rcms_engine_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("migrations");
    std::fs::create_dir_all(&dir).expect("migrations dir");
    (root, dir)
}

async fn manage(pool: &Pool, dir: &Path, args: &[&str]) -> Result<String, String> {
    let mut out = Vec::new();
    rustango::manage::migrate::run_with_writer(pool, dir, args.iter().map(|a| (*a).to_owned()), &mut out)
        .await
        .map(|()| String::from_utf8_lossy(&out).into_owned())
        .map_err(|e| format!("{e} | output: {}", String::from_utf8_lossy(&out)))
}

fn engine(dir: &Path) -> ProjectEngine {
    ProjectEngine::of_project(dir).expect("read migrations")
}

fn json_files(dir: &Path) -> usize {
    std::fs::read_dir(dir).map_or(0, |d| {
        d.filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|x| x == "json")).count()
    })
}

fn is_v2(dir: &Path) -> bool {
    matches!(engine(dir), ProjectEngine::V2 { .. })
}

#[test]
fn a_new_project_gets_the_v2_chain_only() {
    let (root, dir) = project("new");
    materialize(&dir).expect("materialize");
    assert!(is_v2(&dir), "{:?}", engine(&dir));
    assert_eq!(json_files(&dir), 0, "no v1 file");
    assert_eq!(json_files(&root.join("cms/migrations")), MIGRATIONS_V2.len());
    // Every boot calls it again.
    materialize(&dir).expect("second boot");
    let _ = std::fs::remove_dir_all(root);
}

/// A site made from a starter theme has no models, so no `migrations/`.
#[cfg(feature = "sqlite")]
#[tokio::test]
async fn a_project_without_its_own_migrations_migrates() {
    let (root, dir) = project("bare");
    std::fs::remove_dir(&dir).expect("no migrations folder");
    materialize(&dir).expect("materialize");
    let pool = Pool::connect("sqlite::memory:").await.expect("connect");
    manage(&pool, &dir, &["dbmigrate", "apply"]).await.expect("apply");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_v1_project_keeps_getting_v1_files() {
    let (root, dir) = project("v1");
    // As an older release left it: one CMS file short of the current set.
    materialize_v1(&dir).expect("v1 files");
    let last = MIGRATIONS.last().expect("files").0;
    std::fs::remove_file(dir.join(format!("{last}.json"))).expect("remove");
    materialize(&dir).expect("materialize");
    assert_eq!(engine(&dir), ProjectEngine::V1);
    assert_eq!(json_files(&dir), MIGRATIONS.len());
    // The marker alone: `adopt` then leaves the CMS tables to the CMS chain.
    assert!(root.join("cms/migrations/library.marker").is_file());
    assert_eq!(json_files(&root.join("cms/migrations")), 0);
    let _ = std::fs::remove_dir_all(root);
}

/// The chain on an empty database, then no drift and nothing left to make.
async fn new_project_migrates(name: &str, url: &str) {
    let (root, dir) = project(name);
    let pool = Pool::connect(url).await.expect("connect");
    materialize(&dir).expect("materialize");
    manage(&pool, &dir, &["dbmigrate", "apply"]).await.expect("apply");
    manage(&pool, &dir, &["dbmigrate", "check", "--drift"]).await.expect("no drift");
    manage(&pool, &dir, &["dbmigrate", "make", "--check"]).await.expect("nothing to make");
    manage(&pool, &dir, &["dbmigrate", "check"]).await.expect("the models match the files");
    start(&pool).await;
    no_drift_after_a_start(&pool, &dir).await;
    // What binds a tenant's template files to its database.
    let birth = database_birth(&pool).await.expect("birth");
    assert!(birth.is_some(), "a v2 database has an identity");
    manage(&pool, &dir, &["dbmigrate", "apply"]).await.expect("apply again");
    assert_eq!(database_birth(&pool).await.expect("birth"), birth, "and keeps it");
    pool.close().await;
    let _ = std::fs::remove_dir_all(root);
}

/// The site's own v1 migration, made when the CMS shipped 18 files. The files
/// of the next CMS release follow the same one, so the chain has two ends.
fn write_own_v1_migration(dir: &Path) {
    let (parent, json) = MIGRATIONS.iter().find(|(n, _)| n.starts_with("0018_")).expect("0018");
    let mut file: serde_json::Value = serde_json::from_str(json).expect("json");
    file["name"] = "0019_site".into();
    file["prev"] = (*parent).into();
    file["forward"] = serde_json::json!([]);
    std::fs::write(dir.join("0019_site.json"), file.to_string()).expect("write");
}

/// What the start of a site does to a tenant: tables, columns and indexes too.
async fn start(pool: &Pool) {
    let mut org = rustango::core::tenant::Org::new("acme");
    org.backend_kind = match pool.dialect().name() {
        "postgres" => rustango::core::tenant::BackendKind::Postgres,
        "mysql" => rustango::core::tenant::BackendKind::MySql,
        _ => rustango::core::tenant::BackendKind::Sqlite,
    };
    rustango_cms::seed::seed_tenant(pool, &org).await.expect("start");
}

/// A start makes no table or index the files don't have, but for the search
/// index on PostgreSQL: engine v2 cannot name one on an expression.
async fn no_drift_after_a_start(pool: &Pool, dir: &Path) {
    let found = manage(pool, dir, &["dbmigrate", "check", "--drift"]).await;
    if pool.dialect().name() == "postgres" {
        let found = found.expect_err("the search index");
        assert!(found.contains("cms_page_fts_idx"), "{found}");
        assert_eq!(found.matches("state does not hold").count(), 1, "{found}");
    } else {
        found.expect("no drift");
    }
}

/// An engine v1 site switches: v1 migrate, start, `dbmigrate adopt`, next boot, apply.
async fn v1_project_switches(name: &str, url: &str) {
    let (root, dir) = project(name);
    let pool = Pool::connect(url).await.expect("connect");
    materialize_v1(&dir).expect("v1 files");
    materialize(&dir).expect("boot on v1");
    write_own_v1_migration(&dir);
    manage(&pool, &dir, &["makemigrations", "--merge"]).await.expect("merge");
    manage(&pool, &dir, &["migrate"]).await.expect("v1 migrate");
    start(&pool).await;
    let birth = database_birth(&pool).await.expect("birth");
    assert!(birth.is_some());

    manage(&pool, &dir, &["dbmigrate", "adopt"]).await.expect("adopt");
    materialize(&dir).expect("boot on v2");
    assert!(is_v2(&dir), "{:?}", engine(&dir));
    assert_eq!(json_files(&root.join("cms/migrations")), MIGRATIONS_V2.len());
    let postgres = usize::from(pool.dialect().name() == "postgres");
    assert_eq!(prepare_switch(&pool).await.expect("prepare"), postgres, "the search index is in the way");
    manage(&pool, &dir, &["dbmigrate", "apply"]).await.expect("v2 apply");
    manage(&pool, &dir, &["dbmigrate", "check"]).await.expect("the models match the files");
    start(&pool).await;
    assert_eq!(prepare_switch(&pool).await.expect("prepare"), 0, "after the switch the index stays");
    no_drift_after_a_start(&pool, &dir).await;
    assert_eq!(database_birth(&pool).await.expect("birth"), birth, "the switch keeps the identity");
    pool.close().await;
    let _ = std::fs::remove_dir_all(root);
}

/// A project that ran `adopt` before the CMS had a v2 chain holds the CMS
/// tables in its own checkpoint. It boots, and gets no second copy.
async fn project_owning_the_tables_boots(name: &str, url: &str) {
    let (root, dir) = project(name);
    let pool = Pool::connect(url).await.expect("connect");
    materialize_v1(&dir).expect("v1 files");
    manage(&pool, &dir, &["migrate"]).await.expect("v1 migrate");
    start(&pool).await;
    prepare_switch(&pool).await.expect("prepare");
    manage(&pool, &dir, &["dbmigrate", "adopt"]).await.expect("adopt");
    materialize(&dir).expect("boot");
    assert_eq!(json_files(&root.join("cms/migrations")), 0, "no second copy");
    manage(&pool, &dir, &["dbmigrate", "apply"]).await.expect("apply");
    pool.close().await;
    let _ = std::fs::remove_dir_all(root);
}

/// A changed CMS model needs a new file, made with `examples/gen_migration_v2.rs`.
#[cfg(feature = "sqlite")]
#[tokio::test]
async fn the_shipped_chain_matches_the_models() {
    let _ = std::any::type_name::<rustango_cms::Page>();
    let pool = Pool::connect("sqlite::memory:").await.expect("connect");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations_v2/migrations");
    let args = ["dbmigrate", "make", "--check", "--app", "cms", "--backends", "pg,mysql,sqlite"];
    manage(&pool, &dir, &args).await.expect("in step");
}

/// A fresh database named `db` on the server of `admin_url`, as a URL.
#[cfg(any(feature = "postgres", feature = "mysql"))]
async fn fresh_database(admin_url: &str, db: &str) -> String {
    use rustango::sql::sqlx::{self, AssertSqlSafe};
    let (base, _) = admin_url.rsplit_once('/').expect("URL with a database");
    if admin_url.starts_with("postgres") {
        #[cfg(feature = "postgres")]
        {
            let admin = sqlx::PgPool::connect(admin_url).await.expect("pg admin");
            sqlx::query(AssertSqlSafe(format!("DROP DATABASE IF EXISTS {db}"))).execute(&admin).await.expect("drop");
            sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {db}"))).execute(&admin).await.expect("create");
        }
    } else {
        #[cfg(feature = "mysql")]
        {
            let admin = sqlx::MySqlPool::connect(admin_url).await.expect("mysql admin");
            sqlx::query(AssertSqlSafe(format!("DROP DATABASE IF EXISTS {db}"))).execute(&admin).await.expect("drop");
            sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {db}"))).execute(&admin).await.expect("create");
        }
    }
    format!("{base}/{db}")
}

#[cfg(feature = "sqlite")]
#[tokio::test]
async fn both_engines_on_sqlite() {
    let root = std::env::temp_dir().join(format!("rcms_engine_db_{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("db dir");
    let url = |db: &str| format!("sqlite://{}?mode=rwc", root.join(db).display());
    new_project_migrates("lite_new", &url("new.db")).await;
    v1_project_switches("lite_switch", &url("switch.db")).await;
    project_owning_the_tables_boots("lite_own", &url("own.db")).await;
    let _ = std::fs::remove_dir_all(root);
}

#[cfg(feature = "postgres")]
#[tokio::test]
async fn both_engines_on_postgres() {
    let Ok(admin) = std::env::var("DATABASE_URL") else { return };
    if !admin.starts_with("postgres") {
        return;
    }
    new_project_migrates("pg_new", &fresh_database(&admin, "rcms_v2_new").await).await;
    v1_project_switches("pg_switch", &fresh_database(&admin, "rcms_v2_switch").await).await;
    project_owning_the_tables_boots("pg_own", &fresh_database(&admin, "rcms_v2_own").await).await;
}

/// A schema-mode tenant's `search_path` goes on to `public`, which holds the
/// registry's ledger. Its identity must not come from there: two tenants
/// would share it, and a reused slug would get the old one's templates.
#[cfg(feature = "postgres")]
#[tokio::test]
async fn a_schema_tenant_does_not_take_the_registrys_identity() {
    let Ok(admin) = std::env::var("DATABASE_URL") else { return };
    if !admin.starts_with("postgres") {
        return;
    }
    let url = fresh_database(&admin, "rcms_v2_schema").await;
    let (root, dir) = project("pg_schema");
    let registry = Pool::connect(&url).await.expect("connect");
    materialize(&dir).expect("materialize");
    manage(&registry, &dir, &["dbmigrate", "apply"]).await.expect("apply");
    assert!(database_birth(&registry).await.expect("birth").is_some());
    rustango::sql::raw_execute_pool("CREATE SCHEMA acme", Vec::new(), &registry).await.expect("schema");
    let tenant = Pool::connect(&format!("{url}?options=-csearch_path%3Dacme,public")).await.expect("connect");
    assert_eq!(database_birth(&tenant).await.expect("birth"), None);
    tenant.close().await;
    registry.close().await;
    let _ = std::fs::remove_dir_all(root);
}

#[cfg(feature = "mysql")]
#[tokio::test]
async fn both_engines_on_mysql() {
    let Ok(admin) = std::env::var("MYSQL_TEST_URL") else { return };
    new_project_migrates("my_new", &fresh_database(&admin, "rcms_v2_new").await).await;
    v1_project_switches("my_switch", &fresh_database(&admin, "rcms_v2_switch").await).await;
    project_owning_the_tables_boots("my_own", &fresh_database(&admin, "rcms_v2_own").await).await;
}
