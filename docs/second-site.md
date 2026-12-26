# Add a second site to the same install

**Goal:** run a second website, with its own address, pages and users, from the project you already have. You do not need another `rcms new`.

**Who this is for:** the person who runs the site's program, with a terminal open in the project folder.

**Time:** about 5 minutes.

## Before you start

- You have done [Getting started](getting-started.md), or you started a project from a [starter theme](themes.md#starter-themes). Your first site, `demo`, answers at <http://demo.localhost:8080/>.
- The server is stopped, or you use a second terminal for the commands below.

## Words you will see

| Word | What it means |
|---|---|
| **Install** | One project: one program, one registry database, one server. |
| **Site** (or **tenant**) | One website in the install, with its own address, content and users. |
| **Registry** | The database that lists the sites and where each one keeps its content (`var/registry.db` on SQLite). |
| **Host name** | The address a site answers on, such as `shop.localhost` or `shop.example.com`. |

## A second site or a second install?

One install serves many sites. Each site has its own pages, media, menus, settings, users and look. They share the program, so they share its page types made in code, its templates in `templates/` and its version.

| You want… | Use |
|---|---|
| Another website with different content, the same features | A second site (this page) |
| Different page types made in code, or a different Rust program | A second install (`rcms new`) |
| To update one website without the other | A second install |

## Steps

### 1. Create the site

Run this in the project folder:

```bash
cargo run -- create-tenant shop --display-name "Clay & Kiln" --mode database --database-url "sqlite:./var/shop.db?mode=rwc" --host-pattern shop.localhost
```

- `shop` is the site's short name. Commands use it.
- `--database-url` is the file the site keeps its content in. Every site has its own.
- `--host-pattern` is the address. Any name that ends in `.localhost` reaches your own machine.

The command creates the database file and applies every migration. It ends with `signs in with: username`.

On PostgreSQL, the site gets its own schema in the same database, so you only need the name and the address:

```bash
cargo run -- create-tenant shop --host-pattern shop.example.com
```

### 2. Create its first user

```bash
cargo run -- create-superuser shop owner
```

It asks for a password (at least 12 characters). This user exists only on the `shop` site: the `admin` user of `demo` cannot sign in to it, and `owner` cannot sign in to `demo`.

### 3. Start the server and open the site

```bash
cargo run -- runserver
```

Open <http://shop.localhost:8080/login> and sign in as `owner`.

If the project uses a starter theme, the theme fills the new site with its sample pages on this first start, as it did for `demo`. Change them in the admin like any other content. The name in **Site settings → Branding** belongs to this site only:

![The new site's home page: the Blog starter theme's sample content, with "Clay & Kiln" as the site name in the header](img/second-site-01.png)

## Check it worked

1. Open <http://demo.localhost:8080/>. The first site has not changed.
2. List the sites:

   ```bash
   cargo run -- list-tenants
   ```

   You see `demo` and `shop`, each with its host name.

The operator console at <http://localhost:8080/> lists them too. Create an operator account for it with `cargo run -- create-operator <name>`:

![The operator console's Organizations screen with two rows, demo and shop, each with its host name](img/second-site-02.png)

## What is separate, and what is shared

| Separate for each site | Shared by all sites |
|---|---|
| Pages, media, menus, site settings, forms | The program and its version |
| Users, roles and passwords | Page types made in code |
| Site name, logo, colours and installed theme | The templates in `templates/` |
| Templates edited under **Design → Templates** (they go to `templates_tenants/<site>/`) | The server and its settings in `.env` |

## In production

- Point the new host name at your server (a DNS record), and add it to your reverse proxy if it lists names. See [Run Rustango-CMS in production](production.md).
- A site can answer on more names: `cargo run -- add-host shop www.shop.example.com`.
- A site can live under a path of your main domain instead of its own name: `create-tenant shop --path-prefix /shop`.

## If something goes wrong

| Problem | What to do |
|---|---|
| `owner` gets **Invalid credentials**. | Check the address. Users belong to one site: sign in at `shop.localhost`, not `demo.localhost` or `localhost`. |
| The operator console says new tenants cannot be added here. | That is the default: creating a site connects the server to a database, so the console only lists and edits sites. Use `create-tenant`. A developer can turn console creation on in `main.rs` with `.with_tenant_provisioning(…)`, given the same folder as `.migrations_dir(…)`; then every operator can create sites. |
| The page says `unknown tenant`. | The host name does not match. Run `cargo run -- list-tenants` and use the exact name in the **host_pattern** column. |

## Next

Build the new site's content with [Build a ceramics shop, step by step](shop-overview.md), or see [What you can change in the admin, and what needs code](admin-or-code.md).
