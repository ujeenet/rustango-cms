# Stability and upgrades

**Goal:** know how Rustango-CMS is tested, what stays the same between versions, and how to upgrade a site.

**Who this is for:** everybody who chooses a CMS for a real site.

## How it is tested

| Check | When it runs |
|---|---|
| More than **1,200 automated tests**; the ones that need a database use a real one | on every pull request |
| More than **270 browser tests** that use the admin and the public site like a person does | on every pull request |
| A build with every database and every optional feature | on every pull request |
| Known security problems, licenses and sources of all dependencies | on every pull request |
| A **new project from the published package**, built for SQLite, PostgreSQL and MySQL | every day |
| A new user's whole first session **on Windows**: install, create a site, sign in | every day |

The code of all these checks is [public](https://github.com/ujeenet/rustango-cms/tree/main/.github/workflows), and so are [their results](https://github.com/ujeenet/rustango-cms/actions).

## What you can rely on

- **Your content.** Pages, media, menus and forms live in your own database: PostgreSQL, MySQL 8+ or SQLite. Changes to its tables come as migrations with the release.
- **Your addresses.** When an editor renames a page, the old address sends visitors to the new one.
- **The JSON API.** Its version is in the address (`/api/v2/`), and errors have fixed codes that your frontend can check.
- **Your design.** Templates are files in your project.
- **Your version.** `Cargo.lock` pins every package, so a site changes only when you upgrade it.

## How versions work

Version numbers follow the rules of Cargo, Rust's package manager:

| Release | Example | What to expect |
|---|---|---|
| **Patch** | 0.5.0 → 0.5.1 | Fixes. Run `cargo update` and deploy. |
| **Minor** | 0.4 → 0.5 | New features. Rust code may need a change; each one is listed with its fix. |

Every change that needs work from you is in [UPGRADING.md](https://github.com/ujeenet/rustango-cms/blob/main/UPGRADING.md): what you see, and what to write instead. The full list of changes is in the [changelog](https://github.com/ujeenet/rustango-cms/blob/main/CHANGELOG.md).

## How to upgrade a site

1. **Back up** the database and the media folder ([what to back up](production.md)).
2. Change the version of `rustango-cms` in `Cargo.toml`. Use the `rustango` version that [its README](https://github.com/ujeenet/rustango-cms#install) names.
3. Read the entry for your new version in UPGRADING.md.
4. Build, run the migrations, and check the site on your computer or a test server.
5. Deploy.

## Security

- Report a problem [in private on GitHub](https://github.com/ujeenet/rustango-cms/security). We aim to answer within 3 working days.
- Fixes go into the next release, so stay on the latest version.
- Dependencies are checked for known problems on every pull request.

## Next

- [Sites running Rustango-CMS](sites.md)
- [Run Rustango-CMS in production](production.md)
