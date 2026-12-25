# Upgrading

What to change in a host application when upgrading rustango-cms. Find
your symptom below; each entry names the change and the fix. The full list
is in [CHANGELOG.md](CHANGELOG.md).

## 0.6.0

This release moves from Rustango 0.69 to 0.99, from Tera 1 to Tera 2 and to
Rustango's migrations engine v2. Do it in this order:

1. Change `Cargo.toml` and your Rust code.
2. Port your templates.
3. If you have migrations of your own, join them with the CMS ones: see
   "Your own migrations beside the CMS ones" below.
4. Deploy, and run `migrate`. Your site stays on migrations engine v1.
5. Switch to engine v2 later, in a deploy of its own.

### Rustango 0.99, Tera 2.4 and Rust 1.94

Set `rustango` to 0.99 and `tera` to 2.4. `load_from_glob` needs Tera's `glob_fs` feature:

```toml
tera = { version = "2.4", default-features = false, features = ["preserve_order", "glob_fs"] }
```

Build with Rust 1.94 or later. Follow Rustango's own UPGRADING notes from
0.70.0 on. What a CMS site usually hits:

- **`Tera::new(glob)` comes too early.** Tera 2 checks filter and function
  names when a template loads. Register the helpers first, then the admin
  templates, then load yours:

  ```rust
  // before
  let mut tera = tera::Tera::new("templates/**/*.html")?;
  rustango_cms::admin::register_templates(&mut tera)?;
  // after
  let mut tera = tera::Tera::default();
  // … your own functions and filters, and the CMS ones you register …
  rustango_cms::admin::register_templates(&mut tera)?;
  tera.load_from_glob("templates/**/*.html")?;
  ```

- **Your own template functions and filters** get Tera 2 arguments:

  ```rust
  // before
  tera.register_function("css_version", move |_: &HashMap<String, tera::Value>| {
      Ok(tera::Value::String(version.clone()))
  });
  // after
  tera.register_function("css_version", move |_: tera::Kwargs, _: &tera::State| {
      Ok::<_, tera::Error>(tera::Value::from(version.as_str()))
  });
  ```

- **`TenantScope` replaces `Tenant`** in the CMS functions that take a tenant
  (`resolver::*`, `tree_ops`, `Page::create_root`, the render helpers) and in
  `AdminPageCtx::tenant`. Extract
  `rustango::tenancy::extractors::TenantScope` in your handlers. `pool()`
  works as before. `rendition_route::TenantLite` is gone; use `TenantScope`.
- **Some Rustango modules moved**, for example
  `rustango::tenancy::permissions` to `rustango::auth::permissions`.
- **Settings structs are built from their defaults:**

  ```rust
  // before
  let members = MemberAuthConfig { landing_url: "/".to_owned(), ..Default::default() };
  // after
  let mut members = MemberAuthConfig::default();
  members.landing_url = "/".to_owned();
  ```

- **Load `.env` with `rustango::env::load_dotenv()`** in place of
  `dotenvy::dotenv()`. If you set both `DATABASE_URL` and a complete set of
  `DB_*` variables, `DB_*` now wins. `check --deploy` names the one in use.

### The login does not stick on plain HTTP

Cookies are `Secure` unless `RUSTANGO_ENV` is `dev` or `test`. Before, only
`prod` had secure cookies. A browser drops a `Secure` cookie on plain HTTP,
so the login page comes back, or answers 403.

- **On your computer:** add `RUSTANGO_ENV=dev` to `.env`. New projects have
  it; a project made with an older `rcms new` does not.
- **On a server:** set `RUSTANGO_ENV=prod` and serve the site over HTTPS.
- Some cookies get a new name, so people may have to sign in once more.
- If your `main.rs` calls `allow_insecure_for_dev()` on the CSRF settings, call
  it only on the `dev` and `test` tiers, as a new project's `main.rs` does.

### The site does not start with `RUSTANGO_ENV=prod`

Rustango 0.99 stops with `WeakStore { store: AccountLockout, … }` when failed
sign-ins are counted in the memory of one process. Let the CMS count them in
the registry database, and tell the site which proxy is in front of it:

```rust
// before `Cli::new()` in main.rs
rustango_cms::shared_cache::install().await?;

rustango::manage::Cli::new()
    .tenancy()
    .with_trusted_proxies(rustango_cms::shared_cache::trusted_proxies())?
    // …
```

Set `RCMS_TRUSTED_PROXIES` to the address of the proxy, such as
`127.0.0.1`. `install` makes a table `rustango_cache`, so the site's database
user must be allowed to create one, or make it beforehand. To use Redis, call
`rustango::cache::configure_shared` before it.

`RUSTANGO_SECRET_KEY` must be set as well, to 32 random bytes or more
(`openssl rand -base64 48`): it encrypts the secrets in the database, and with
`RUSTANGO_ENV=prod` the site stops without it. On PostgreSQL with one schema
per site, set `RUSTANGO_TENANT_ROLE_SECRET` too (`openssl rand -base64 32`).

### Browsers get HTML error pages

An error that had no page of its own answered with JSON or plain text. A
browser now gets a styled page with the same status; API clients see no
change. Your `templates/errors/404.html` is used if you have one. To turn the
pages off, set `enabled = false` under `[errors]`, or call
`.error_pages(None)` on `Cli`.

### Scripts: exit code 65 for wrong arguments

A `manage` command with an unknown flag or a missing argument exits with 65,
no longer 1.

### Single sign-on is refused for a role

Rustango marks roles as *managed*, and single sign-on gives people only
managed roles. Roles made before the upgrade are not marked, because any admin
user could have made them. If the role map, default role or invitations of a
sign-in provider name `Viewer`, `Editor`, `Developer`, `Administrator` or a
role of your own, check that the role is the one you mean. Then, after
`migrate`, mark it on each site:

```sh
./yoursite adopt-role <tenant> Editor
```

People who already have a role keep it.

### `Snippet { … }` or a `match` on a CMS enum no longer compiles

Deleting a form now hides it and keeps its submissions, so `Snippet` has a new
field: add `deleted_at: None` to a `Snippet { … }` literal. Your own queries on
`Snippet` skip deleted forms; add `.with_trashed()` to include them.

Two enums have a new variant. Add an arm to a `match` that lists them all:

- `TreeError::SlugTaken`: a sibling page already uses that slug.
- `media_usage::Use::Category`: a category uses the image.

### Port your templates to Tera 2

This includes the templates in `templates_tenants/` and in theme packages you
made. What the CMS templates needed:

| Tera 1 | Tera 2 |
|---|---|
| `{% import "rcms_admin/_widget.html" as widget %}` and `{{ widget::render(w=w) }}` | `{{ <widget.render w={w} /> }}`, with no import. The others are `breadcrumbs.render`, `inline_panel.render`, and `ui.card`, `ui.date`, `ui.button` in the starter themes |
| `x \| date(format="%Y")` | `x \| format_date(format="%Y")` |
| `list \| slice(end=5)` | `list[:5]` |
| `list \| concat(with=x)` | `[...list, x]` |
| `x is starting_with("a")` | `x is starting_with(pat="a")` |
| `pair.0` | `pair[0]` |
| `(secs / 60) \| int` | `secs // 60`. `int` refuses a number with a fraction |
| `{{ now() }}` | register your own `now`; see `examples/ceramics_shop/main.rs` |

Some templates load and then fail, or look different:

- **A field of something that does not exist is an error.** In
  `{{ a.b.c | default(value="") }}`, `default` helps only when `c` is missing.
  Write `{{ a?.b?.c | default(value="") }}` when `a` or `b` can be missing.
- **A number no longer finds a text key.** `m[page.id]` finds nothing in a map
  whose keys are strings, and with `| default(...)` nobody notices. Give the
  map number keys.
- Whole numbers stored as floats print with their fraction: `100.0`.
- `/` is no longer escaped in HTML.

`register_templates` keeps `urlencode`, `json_encode` and `filesizeformat`,
which Tera 2 dropped.

### Your own migrations beside the CMS ones

This is for a site on engine v1 with files of its own in `migrations/`, for
example from `rcms new --template blog`. This release adds the CMS files 0019
to 0021. They follow the CMS file 0018, and so may yours, for example
`0019_create_cms_article_page`. `migrate` runs both, but `makemigrations` and
`dbmigrate adopt` stop with `the chain has branched`. Join the two ends once,
on your computer:

```sh
cargo run -- makemigrations --merge   # writes one file that changes nothing
cargo run -- migrate
```

Commit the new files and deploy them like any other migration.
If `makemigrations --merge` finds only one end, you have nothing to join.

### Migrations engine v2

The CMS now ships its migrations for both of Rustango's engines.
`migrations::materialize`, which your `main.rs` already calls, writes the
files your project needs:

| Your project | What `materialize` writes | You run |
|---|---|---|
| New | the CMS migrations, in `cms/migrations/` | `dbmigrate make`, `dbmigrate apply` |
| On engine v1 | missing v1 files in `migrations/`, and a `library.marker` in `cms/migrations/` | `makemigrations`, `migrate`, as before |
| Switched to engine v2 with the steps below | the CMS migrations, in `cms/migrations/` | `dbmigrate make`, `dbmigrate apply` |
| Switched to engine v2 before this release | nothing, and it logs a warning: your own migrations hold the CMS tables | `dbmigrate make` after each CMS upgrade, then `dbmigrate apply` |
| New, on MariaDB | call `materialize_v1` instead: v1 files in `migrations/` | `makemigrations`, `migrate` |

`cms/migrations/` belongs to the CMS. Commit it, deploy it, and never edit
it: a changed file stops the start. `manage cms sync` writes the same files by
hand.

**You do not have to switch now.** Engine v1 still works, but it gets no new
features. The switch is one way. It needs PostgreSQL 11, MySQL 8.0.16 or
SQLite; MariaDB stays on engine v1. To switch:

1. Upgrade to this release, with your migrations joined as above, and deploy
   it. Run `migrate` until **every** database is up to date: the registry and
   all tenants, inactive ones too. One tenant that is behind stops the whole
   run later. Start the site once.
2. Commit your work, then run `dbmigrate adopt` once on your computer, against
   the same kind of database as in production. It replaces your v1 files with
   one checkpoint and lists the data steps it did not keep. The CMS has none.
3. Run `cms sync`. It writes `cms/migrations/`. On PostgreSQL it also drops
   the search index of every tenant, `cms_page_fts_idx`: engine v2 refuses to
   take over a table with an index it cannot describe. The next start of the
   site makes the index again.
4. Run `dbmigrate check`, then `dbmigrate apply`. The CMS chain takes over the
   tables you have. It also adds nine indexes on foreign keys, for example on
   `cms_page.parent_id`, which sites on engine v1 do not have.
5. Commit `migrations/` and `cms/`. Replace `migrate`, `migrate-registry` and
   `migrate-tenants` with one `dbmigrate apply` in your scripts; the old
   commands refuse a project on engine v2. Copy `cms/` to the server with
   `migrations/`, without the old v1 files.
6. On the server, run `cms sync` and then `dbmigrate apply` before you start
   the new version. Later deploys need only `dbmigrate apply`.

On PostgreSQL, `dbmigrate check --drift` always names `cms_page_fts_idx`. That
is expected. Do not drop it: without it a search reads every page.

Rustango's guide has the details:
[Switching from engine v1 to v2](https://github.com/ujeenet/rustango/blob/main/docs/migrations-v2-switch.md).

## 0.5.0

### rustango 0.69

Bump `rustango` to `0.69` and `rustango-cms` to `0.5`, then follow
rustango's own 0.66.0 to 0.69.0 UPGRADING notes. What hosts usually hit:

- `org.backend_kind = "sqlite".to_owned()` no longer compiles:
  `Org.backend_kind` is a `BackendKind` and `Org.storage_mode` a
  `StorageMode`. Write `org.backend_kind = BackendKind::Sqlite`.
- `rustango::sql::atomic_immediate` is gone. Call `atomic`; on SQLite it
  begins with `BEGIN IMMEDIATE` now.
- `CompiledStatement::params` is private. Read it with `params()`.
- Postgres schema-mode tenants log in as a role of their own. The registry
  login needs `CREATEROLE`, and the role passwords derive from
  `RUSTANGO_TENANT_ROLE_SECRET`. Run `manage ensure-tenant-roles` after the
  upgrade. Database-per-tenant setups (every SQLite and MySQL one) are not
  affected.
- Admin, ViewSet and template-view writes that would leave a queryset
  scope or be hidden by the "view" hook are refused with 403.

### A required `choice` block is now optional

The built-in `choice` block no longer marks its select required. A block
registered with its own options that needs a value should set
`required: true` on its field.

## 0.4.0

### `inline_panels` no longer compiles

`PageTypeHandler::inline_panels(&self)` is now
`async fn inline_panels(&self, pool: &Pool, page_id: i64) -> Result<Vec<InlinePanelSpec>, ExecError>`.
Wrap the old list in `Ok(…)`. With `#[derive(PageType)]`, implement it on
`PageTypeOverrides` instead. An `InlinePanelSpec { … }` literal needs the new
fields; use `InlinePanelSpec::new` or `with_widgets`.

### "clashes with the page editor's own field"

A `#[field]` named `status`, `title`, `slug`, `tags`, `categories` or another
page-editor field is now refused. Rename the Rust field and keep the column:
`#[rustango(column = "status")] pub campaign_status: String`. Add
`#[serde(rename = "status")]` if templates read the old name.

### rustango 0.65

Bump `rustango` to `0.65` and `rustango-cms` to `0.4`, then follow
rustango's own 0.62.0 to 0.65.0 UPGRADING notes. The one most hosts hit: `Org` is `#[non_exhaustive]`, so an
`Org { … }` literal (usually in tests) becomes
`let mut org = Org::new(slug); org.field = …;`.

### Your page-type hooks loaded their own row

`public_context` and `route_context` now run on the page's stored row:
`self.<field>` is the page's value. Code that loaded the row by `page_id`
inside these hooks can use `self` instead. A hook that relied on `self`
being `Default::default()` now sees the real values.

### A `ModelAdmin { … }` literal no longer compiles

`ModelAdmin::list_rows` is now `fn(Pool, i64, i64)` (limit, offset) and
returns `(rows, total)`, so the generic model admin can page. Register
models with `register_model_admin!`, which builds it for you.

### A `BlockRegistration { … }` literal no longer compiles

`BlockRegistration` gained `origin`. Use `register_block!` (it fills it in),
or add `origin: module_path!()`.

### A block with the name of a built-in block now replaces it

Before, which of two same-named blocks won depended on link order. If your
block was meant to sit next to the built-in one, give it another name; the
log line "a site block replaces the built-in block" names the block.

### Editors lost a custom admin page

`/cms-admin/x/<slug>` now checks `<permission_resource>.view` (and `.edit`
for a form sent to it). Tick the page's row in **Management → Roles** for
the roles that use it. Pages without `permission_resource` are unchanged.

### `AdminPageCtx { … }` in a test no longer compiles

It gained `uri` and `action`. Pass the request URI and `None`.

### `verify_rendition_sig` no longer compiles

Use `rendition::check_rendition_sig(spec, id, sig)` and refuse only
`RenditionSig::Rejected`. Image URLs the CMS renders now end in `?s=…`
even without `RCMS_RENDITION_SIGNING_KEY`; a test comparing whole URLs
should drop that parameter.

### Your publish, serve, search or dashboard hook no longer compiles

The four behavioural hooks are async and take a `HookCtx` first:

```rust
use rustango_cms::hooks::{HookCtx, HookFuture};
use rustango_cms::page::Page;

fn purge_cdn<'a>(ctx: HookCtx<'a>, page: &'a Page) -> HookFuture<'a, ()> {
    Box::pin(async move {
        // ctx.tenant, ctx.pool, ctx.user_id; await freely
    })
}
rustango_cms::register_after_publish_page!(purge_cdn);
```

`BeforeServePage` takes `(ctx, page, headers)` and returns
`HookFuture<Option<Response>>`; `AdminSearchArea::search` takes
`(ctx, query)`; a `DashboardWidget` gives a `render: fn(HookCtx) ->
HookFuture<String>` instead of a static `html`.

### Everyone signs in again

From rustango 0.63 on, member cookies, member API tokens,
open password-reset links and preview tokens end once: users sign in again.

### A custom `PageCacheInvalidator` no longer compiles

Its methods take `tenant: &rustango::tenancy::TenantSlug` instead of a slug;
read `tenant.slug`. Callers of `purge_urls`, `invalidate_urls_on_commit` and
`run_schedule_sweep_and_purge` pass `TenantSlug::of(&org)`. A `CachePurgeJob`
literal needs `org_id`; jobs queued before the upgrade purge nothing.

### `issue_password_reset_link` expects an `Org`

Load the tenant's `rustango::tenancy::Org` from the registry and pass `&org`
instead of its slug.

### `authenticate_member` and `security_log` expect a `TenantSlug`

`admin::members::authenticate_member`, `security_log::is_locked` and
`security_log::unlock` take the site's `rustango::tenancy::TenantSlug`
(`TenantSlug::of(&org)`) instead of its slug, so a locked-out name stays
bound to that site even if a new site later reuses the slug.

### New in 0.4.0, nothing to change

Starter themes, theme packages, Branding as the one place for the site's
name, logo and icon (uploaded logos move into the media library on their
own), the admin bar and the template inspector need no changes in an
existing project. A project made with an older `rcms new` keeps working; to
get the new blocks' styles and the admin bar's links, compare its
`templates/` with a newly generated project.

### Sites under a path (optional)

To serve a tenant under a path on the main domain (`create-tenant acme
--path-prefix /acme`), wrap the router in `main.rs`:

```rust
rustango::manage::Cli::new()
    .tenancy()
    .tenant_header(rustango_cms::path_prefix::tenant_header())
    .api(rustango_cms::path_prefix::serve(api))
```

Sites on their own host are not affected either way.

## 0.3.0

### Nothing to change in an existing site

0.3.0 changes only what `rcms new` generates. Bump `rustango-cms` to
`0.3` and keep `rustango` at `0.61.14` or later.

To give a project made earlier the one-command start, copy
`crates/rcms-scaffold/assets/quickstart.rs` to `src/quickstart.rs`, add
`dotenvy = "0.15"` to its dependencies, and add at the top of `main`:

```rust
let _ = dotenvy::dotenv();
if std::env::args().nth(1).as_deref() == Some(quickstart::COMMAND) {
    return quickstart::run();
}
```

with `mod quickstart;` next to `mod models;`. Put
`DATABASE_URL=sqlite:./var/registry.db?mode=rwc` in `.env`.

## 0.2.0

### rustango 0.61

Bump your `rustango` requirement to `0.61` (0.61.6 or later) and
`rustango-cms` to `0.2`, then run `migrate`. Follow rustango's own
UPGRADING notes from 0.60.12 on.

### `no such table: cms_security_event`

Run `migrate` (or `migrate-tenants`): migration 0016 adds the security log.

### An API client parses `extension.<stream field>` with `JSON.parse`

Page detail now returns StreamField extension columns as arrays. Drop the
parse step — read `extension.body` as the list of blocks. A client that
must work against both versions can parse only when the value is a string.

## 0.1.0

### rustango 0.60

Bump your `rustango` requirement to `0.60` and run `migrate`. Follow
rustango's own UPGRADING notes from 0.58 on (`atomic!` hands out an `AtomicTx`).

### Admin overrides lost their styling

Every admin CSS class now carries the `rcms-` prefix (#314): `.btn` is
`.rcms-btn`, `.field` is `.rcms-field`, and so on. State classes (`active`,
`open`, `is-*`) and the public-site classes are unchanged. Rename the
classes in any admin template you override (`rcms_admin/*.html`) and in any
host CSS that targets the admin.

### A tenant's own media bucket is no longer used

Tenant disks are registered as `tenant:<slug>` so a slug can't select one
of the host's own disks (#740). If you register a per-tenant disk in code,
name it `media_storage::tenant_disk_name(slug)`. `CMS_MEDIA_TENANT_BUCKETS`
needs no change.

### A new hostname stays "awaiting operator approval"

A hostname added on the Sites screen is held until an operator enables it,
unless it is under one of your own domains (#712). Set
`CMS_SITE_HOST_SUFFIXES` to them, comma-separated (for example
`sites.example.com`), to keep those self-service.

### `render_stream_editor` / `render_body` no longer compile

`block::admin::render_stream_editor`, `render_stream_editor_with` and
`page_builder::values::render_body` lost their `media_options` argument
(#717). Image pickers use the shared chooser; drop the argument.

### Editors can no longer publish a page type that has a workflow

A page type bound to a review workflow goes live only through its approval
(or a superuser's save). Code matching on `PageEditRefusal` needs an arm for
`ReviewRequired`; code building `PageEditOutcome` sets `held_for_review`.
Run the migrations: `0014_page_pending_change` keeps the changes to a live
page that wait for review.

### Code reading `?form_submitted=1` stopped matching

The flags now name the form: `?form_submitted=<form id>` and
`?form_error=<form id>:<field key>`. The bundled runtime handles both;
host scripts or templates that test for `=1` should test for the
parameter instead. `forms::schema::is_visible` takes
`HashMap<String, Vec<String>>` (every answer per field); build
`FormSettings` with `..Default::default()`.

### A language switcher link stopped working

`/cms-admin/set-language` is POST-only, so it goes through CSRF (#738).
Submit a form with the CSRF token instead of linking to it.

### Uploading an `.html` / `.js` / `.xml` file fails

Page-like files are refused at upload (#724). Serve them from a static
directory instead of the media library.

### A struct literal of `ScheduleSweepResult` no longer compiles

It gained `went_live` and `taken_down` (#692). Construct it with
`..Default::default()`.

### A `{:?}` of a form, or `gc_older_than`, no longer compiles

Forms that carry a password or secret dropped `Debug` so they can't leak it
to logs (#734); log the fields you need instead. `gc_older_than` now takes
`(&pool, tenant_slug, cutoff)` (#770).

### A struct literal of `EnrichCtx` no longer compiles

`block::enrich::EnrichCtx` is `#[non_exhaustive]`, so a new field breaks no
one later (#665). A host that drives the enrich walker itself builds it with
`EnrichCtx::new(pool, tenant, page_id)`. Enrichers that only read its fields
need no change.

### A struct literal of `PageType` no longer compiles

`page_type_model::PageType` has a new `workflow` field, the workflow a page
type made in the admin goes through (#843). Add `workflow: String::new()`
to any `PageType { … }` you build, for example in tests. Run the tenant
migrations: `0012_page_type_workflow` adds the column.

### `site_setting::prefetch_for_render` / `children_builder` no longer compile

`site_setting::prefetch_for_render` takes the visitor's locale code (`None`
for the default language) and returns each setting already translated.
`page_builder::values::children_builder` returns `(values, labels,
first_photo)` per child.

### `prefetch_for_pages` / `public_render` no longer compile

`category::assign::prefetch_for_pages` takes a third argument, the locale
id whose category names to use (#862), and
`page_builder::values::public_render` a last one, the locale code for choice
labels (#863). Pass `None` for the default language. Run the tenant
migrations: `0013_category_translation` adds the table.

### Queued purge jobs fail on a worker-only process

A worker that never builds the admin router has no cache invalidator.
Call `task_queue::set_default_invalidator` at startup (#732).
