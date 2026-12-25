//! Dev tool: writes the engine v2 migrations the crate ships, from its
//! models. Run it in this folder after changing a CMS model:
//!
//! ```sh
//! DATABASE_URL=sqlite::memory: cargo run --example gen_migration_v2 \
//!     --no-default-features --features sqlite -- \
//!     dbmigrate make <name> --app cms --backends pg,mysql,sqlite
//! ```
//!
//! The chain is append-only: a released file is never edited, a change is
//! always a new file. Projects still on engine v1 need the same change as a
//! v1 file, from `gen_migration`.

#[rustango::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Names the crate, so the linker keeps its models.
    let _ = std::any::type_name::<rustango_cms::Page>();
    rustango::manage::Cli::new()
        .migrations_dir("migrations_v2/migrations")
        .run()
        .await?;
    Ok(())
}
