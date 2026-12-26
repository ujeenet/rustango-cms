# What you can change in the admin, and what needs code

**Goal:** know, before you start, whether you can change something yourself in the admin or need a developer.

**Who this is for:** shop owners, editors and site managers. You do not need any technical knowledge.

**Time:** about 5 minutes to read.

## Before you start

You need a site and an account to sign in to its admin. If you do not have them yet, follow [Getting started](getting-started.md) or [Starter themes](themes.md#starter-themes) first.

## Words you will see

| Word | What it means |
|---|---|
| **Admin** | The screens at `/cms-admin/` where you edit the site. |
| **Code** | Files in the site's project, changed by a developer and deployed again. |
| **Superuser** | An account that can open every admin screen, including **Admin settings**. |

## The site's look

| You want to change… | Where | How |
|---|---|---|
| The site name, the logo and the browser icon | Admin | **Site settings → Branding** |
| Colours, fonts and corner radius | Admin | The Rustango admin at `/admin` → **Themes** ([Starter themes](themes.md#what-to-edit-where)) |
| The whole look, from a theme package | Admin (superuser) | **Design → Site theme** ([Theme packages](themes.md#theme-packages)) |
| The HTML of one template, for this site only | Admin (superuser) | **Design → Templates** ([Per-tenant templates](tenant-templates.md#editing-from-the-admin)) |
| The HTML of a template, for every site of the install | Code | `templates/` in the project |

## Pages and their content

| You want to change… | Where | How |
|---|---|---|
| Text, photos and the order of pages | Admin | **Pages** ([Your first page](admin-first-page.md)) |
| Blocks on a page: rich text, image, hero image, cards, gallery… | Admin | The page's **Content** field ([Content blocks](themes.md#content-blocks)) |
| The fields of a page type, and which blocks it offers | Admin | **Design → Page types** ([Make a "Product" page type](shop-product-type.md)) |
| A new page type with simple fields | Admin | **Design → Page types → New page type** |
| A page type with its own table or its own logic | Code | `#[derive(PageType)]` ([The helper traits](shop-dev-helper-traits.md)) |
| A new kind of block | Admin and a template | Add it to the page type under **Design → Page types**, then give it a template under **Design → Templates** |
| The page visitors see on a missing page or an error | Admin | **Pages**: the **Error page** pages under the home page ([Error pages](themes.md#error-pages)) |

## Menus, settings and reusable content

| You want to change… | Where | How |
|---|---|---|
| The header and footer menus | Admin | **Navigation** ([The main menu](shop-menu.md)) |
| The values of a settings group, such as `brand` | Admin | **Site settings** ([Your shop's name and colours](shop-brand.md)) |
| A new settings group, with its values written as JSON | Admin | **Site settings → + New settings group** |
| A new settings group with its own boxes | Code | `register_site_setting!` ([The helper traits](shop-dev-helper-traits.md#register_site_setting--a-settings-group)) |
| Text you show on many pages | Admin | **Library** ([Reusable text](shop-reusable-text.md)) |
| Categories and other ways to sort pages | Admin | **Taxonomies** ([Categories](shop-categories.md)) |
| A form that visitors fill in | Admin | **Forms** ([The order form](shop-order-form.md)) |

## Visitors, languages and the team

| You want to change… | Where | How |
|---|---|---|
| Titles and descriptions for Google, redirects | Admin | The page's **Promote** tab, and **Redirects** ([Be found on Google](shop-seo.md)) |
| A second language | Admin | **Site → Languages** ([A second language](shop-second-language.md)) |
| Pages only members can see | Admin | A role under **Users & roles → Roles**, then the page's privacy ([A members area](shop-members-area.md)) |
| Who can edit what | Admin | **Users & roles → Users** and **Roles** ([Work as a team](shop-team.md)) |
| Another site on the same install | Command line | `create-tenant` ([Add a second site](second-site.md)) |

## Only in code

These need a developer, because they add new behaviour to the program:

| You need… | How |
|---|---|
| Your own table, edited in the admin | `#[derive(CmsAdmin)]` ([Your own data in the admin](shop-dev-admin-screens.md)) |
| An admin screen that does one job, such as an import | `AdminPageHandler` (same chapter) |
| A new taxonomy next to **Categories** | `TaxonomyHandler` ([The helper traits](shop-dev-helper-traits.md)) |
| A new kind of Library content | `LibraryTypeHandler` (same chapter) |
| A frontend in another language or framework | The [Headless API](api.md) |

## If something goes wrong

| Problem | What to do |
|---|---|
| You do not see **Admin settings**, **Templates** or **Site theme** in the menu. | These screens are for superusers. Ask the person who runs the site to give you the role. |
| A settings group opens one big box with text in curly brackets `{ }`. | The group has no boxes of its own. A developer adds them with `register_site_setting!`. Until then, edit the text carefully and keep the brackets and quotes. |

## Next

Start with [How to find your way around the admin](admin-find-your-way.md), or build a whole site in [Build a ceramics shop, step by step](shop-overview.md).
