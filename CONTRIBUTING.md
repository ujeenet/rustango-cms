# Contributing

Thanks for helping. This file covers what you need to build, test and send
a change. Security problems go through [SECURITY.md](SECURITY.md), not an
issue.

## Build

rustango-cms builds against the published `rustango` crate. To work on
both at once, check `rustango` out next to this repository and follow
[`.cargo/config.toml.example`](.cargo/config.toml.example) to patch it in.

```sh
cargo build                          # PostgreSQL (the default feature)
cargo build --no-default-features --features sqlite
```

Every feature must build on SQLite, PostgreSQL **and** MySQL: use the
dialect-neutral ORM and `_pool` helpers, not backend-only SQL.

## Test

Tests run under [cargo-nextest](https://nexte.st), which runs every test
as its own process across all cores (`cargo install cargo-nextest
--locked`; settings in `.config/nextest.toml`). Run both suites — most
database-backed tests are SQLite-gated, so the default run alone skips
them — and the doctests, which nextest can't run:

```sh
cargo nextest run --workspace
cargo nextest run --workspace --features sqlite
cargo test --workspace --doc
```

The end-to-end suite boots the `cms_demo` example on SQLite (Node ≥ 22.13):

```sh
cd e2e && npm ci && npx playwright test
```

Tests that need a live MySQL or PostgreSQL are `#[ignore]`d and document
their environment variable at the top of the file (for example
`RCMS_TEST_MYSQL_URL`). They share one database, so run them one at a
time: `cargo nextest run --profile live --run-ignored only`.

On Windows, set `__COMPAT_LAYER` first. Without it Windows takes a test
program with "update" in its name for an installer, and refuses to start
it without administrator rights (`os error 740`):

```powershell
$env:__COMPAT_LAYER = "RunAsInvoker"
```

## Migrations

After changing a CMS model, write the migration for both of Rustango's
engines. Engine v2, from the repository root:

```sh
DATABASE_URL=sqlite::memory: cargo run --example gen_migration_v2 \
    --no-default-features --features sqlite -- \
    dbmigrate make <name> --app cms --backends pg,mysql,sqlite
```

This adds a file to `migrations_v2/cms/migrations/`. Sites on engine v1 need
the same change: `cargo run --example gen_migration -- <name>` adds it to
`migrations/`. Never edit a released file in either folder; a change is
always a new file. `tests/migrations_engine.rs` checks both chains.

## Before a pull request

Run what CI runs:

```sh
cargo clippy --workspace --all-targets -- -D clippy::correctness -D clippy::suspicious
cargo audit
```

## Pull requests

- One logical change per commit, with a message that says why.
- Reference the issue (`Closes #123`).
- A change that breaks host applications — a public signature, a CSS class,
  a template, a config variable — gets an entry in
  [CHANGELOG.md](CHANGELOG.md) and [UPGRADING.md](UPGRADING.md).

## Licensing

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in the work by you, as defined in the Apache-2.0
license, shall be dual licensed under the MIT and Apache-2.0 licenses, without
any additional terms or conditions.

Everyone taking part is expected to follow the
[code of conduct](CODE_OF_CONDUCT.md).

Everyone who has contributed is listed in [CONTRIBUTORS.md](CONTRIBUTORS.md).
