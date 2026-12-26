# Vos propres données dans l'administration

**Objectif :** tenir une liste des boutiques qui vendent les pièces de Clay & Kiln (les revendeurs, *stockists* en anglais), la modifier dans l'administration et l'afficher sur le site à l'adresse `/shop/stockists`.

**Pour qui :** les développeurs Rust qui construisent un site avec Rustango-CMS.

**Durée :** environ 25 minutes.

Voici un chapitre pour les développeurs de [Construire une boutique de céramique, étape par étape](shop-overview.md). Tout le code se trouve dans `examples/ceramics_shop/stockists.rs` et `examples/ceramics_shop/models.rs`.

## Des pages ou votre propre table ?

Les produits sont des pages : chacun a une URL, un brouillon et une version en ligne, des traductions. Un revendeur, c'est différent. C'est une ligne de données — un nom, une ville, un site web — que d'autres pages affichent. Pour ce genre de données, utilisez votre propre table et donnez aux éditeurs un écran pour elle dans l'administration.

| Il vous faut… | Utilisez |
|---|---|
| Une liste d'enregistrements avec un formulaire pour les ajouter, les modifier et les supprimer | `#[derive(CmsAdmin)]` sur votre modèle de données |
| Un écran qui fait une seule tâche : une importation, un rapport, un bouton qui lance un traitement | `AdminPageHandler` + `register_admin_page!` |
| Des URL supplémentaires sous une page, remplies depuis votre table | `routes`, `route_context` et `route_outcome` sur le type de page |

## Le modèle de données et son éditeur

![La liste Stockists dans l'administration](../img/shop/stockists-01-list.png)

Un seul derive donne tout l'écran ci-dessus — la liste, le champ de recherche, le bouton **Ajouter stockist** et le formulaire :

```rust
#[derive(rustango::Model, rustango_cms::CmsAdmin, Debug, Clone, Serialize, Deserialize)]
#[rustango(table = "shop_stockist", app = "shop", display = "name")]
#[cms_admin(
    label = "Stockists",
    singular = "stockist",
    slug = "stockists",
    icon = "store",
    section = "Shop",
    list = "name, city, website, is_active",
    search = "name, city",
    ordering = "city, name"
)]
pub struct Stockist {
    #[rustango(primary_key)]
    pub id: Auto<i64>,
    #[rustango(max_length = 120)]
    #[field(widget = Text, label = "Shop name", required, max_length = 120)]
    pub name: String,
    #[rustango(max_length = 80)]
    #[field(widget = Text, label = "City", required, max_length = 80)]
    pub city: String,
    #[rustango(max_length = 200, default = "''")]
    #[field(widget = Url, label = "Website", placeholder = "https://")]
    pub website: String,
    #[field(widget = MediaPicker, label = "Photo")]
    pub photo: Option<i64>,
    #[rustango(default = "true")]
    #[field(widget = Boolean, label = "Show on the site")]
    pub is_active: bool,
}
```

Les attributs `#[field(...)]` sont les mêmes que ceux des types de page, donc tous les widgets marchent ici aussi : texte, nombres, dates, choix, sélecteur d'images, sélecteur de pages. Un champ sans `#[field]` (ici `id`) n'est pas dans le formulaire.

Le modèle a aussi besoin de `Default` — un nouvel enregistrement part de là — et d'un `impl CmsAdminOverrides`. Le `Default` du revendeur met `is_active: true` : la case **Show on the site** est donc cochée au départ.

### Les options de `#[cms_admin(...)]`

| Option | Défaut | Ce qu'elle fait |
|---|---|---|
| `label` | obligatoire | Le nom au pluriel : le lien du menu latéral et le titre de la liste. |
| `singular` | le nom de la struct, en mots | Utilisé dans « Ajouter stockist » et dans les messages. |
| `slug` | le nom de la table | L'adresse de l'écran : `/cms-admin/x/stockists`. |
| `icon` | aucune | Un nom [Material Symbols](https://fonts.google.com/icons) pour le menu latéral. |
| `section` | `Tools` | Le groupe du menu latéral. `content`, `site` et `settings` sont les groupes intégrés ; tout autre nom crée un nouveau groupe. |
| `sort_order` | `100` | L'ordre à l'intérieur du groupe. |
| `list` | `admin(list_display)`, sinon les trois premiers champs | Les colonnes de la liste. La première colonne mène au formulaire. |
| `search` | `admin(search_fields)` | Les champs de texte dans lesquels cherche le champ de recherche. Sans champs de recherche, il n'y a pas de champ de recherche. |
| `ordering` | `admin(ordering)`, sinon la clé primaire | L'ordre de la liste. `-name` trie à l'envers. |
| `form` | l'ordre des champs | L'ordre des champs dans le formulaire, par exemple `form = "name, city, website"`. |
| `per_page` | `25` | Le nombre de lignes par page de la liste. Les éditeurs peuvent le changer sous la liste. |
| `permission` | le nom de la table | Le nom de la ligne de l'écran dans **Rôles** (voir plus bas). |
| `title` | `display`, sinon `#<id>` | Le champ qui nomme un enregistrement dans les titres et les messages. |

### Qui peut l'utiliser

L'écran ajoute une ligne à la matrice des rôles dans **Utilisateurs et rôles → Rôles**, nommée d'après `permission` (ici `shop_stockist`), avec quatre cases :

| Case | Autorise |
|---|---|
| Afficher | Ouvrir la liste et les formulaires. Sans **Modifier**, le formulaire est en lecture seule et n'a pas de bouton **Enregistrer**. |
| Ajouter | **Ajouter stockist**. |
| Modifier | **Enregistrer** sur un revendeur existant. |
| Supprimer | Le bouton **Supprimer**. |

Les superutilisateurs peuvent tout faire. Le contrôle a lieu sur le serveur à chaque requête : cacher un bouton n'est donc pas la seule protection.

### Créer la table

Comme pour tout modèle de données, générez la migration et lancez-la :

```sh
cargo run --example ceramics_shop -- dbmigrate make
cargo run --example ceramics_shop -- dbmigrate apply
```

## Les règles : `CmsAdminOverrides`

![Le formulaire d'un revendeur](../img/shop/stockists-03-edit.png)

Chaque méthode a une valeur par défaut : `impl CmsAdminOverrides for Stockist {}` suffit donc pour commencer. Le revendeur ne vérifie que le site web :

```rust
#[async_trait]
impl CmsAdminOverrides for Stockist {
    async fn validate(&self, _pool: &Pool) -> Vec<FieldError> {
        if bad_website(&self.website) {
            return vec![FieldError::new("website", "Start the address with https://")];
        }
        Vec::new()
    }
}
```

Quand `validate` renvoie des erreurs, rien n'est enregistré : le formulaire revient avec le texte de l'éditeur et le message sous le champ. Une valeur illisible (des lettres dans un champ de nombre) et un champ obligatoire vide sont contrôlés avant `validate`, sans code.

| Méthode | Défaut | Utilisez-la pour… |
|---|---|---|
| `validate(&self, pool)` | aucune erreur | Contrôler les valeurs : un format, un nom unique, un lien entre deux champs. Utilisez `FieldError::new("_form", …)` pour un message sur tout le formulaire. |
| `read_only_fields(&self, pool)` | aucun | Montrer certains champs sans laisser les éditeurs les changer, par exemple ceux qu'un autre système remplit. |
| `can_create(pool)` | `true` | Cacher **Ajouter** et refuser les nouveaux enregistrements. |
| `can_delete(&self, pool)` | `true` | Cacher **Supprimer** pour certains enregistrements. |
| `field_options(pool, field)` | les options déclarées | Remplir un champ `Select`, `Radio`, `Checkboxes` ou `MultiSelect` depuis la base de données — par exemple une liste des lignes d'une autre table pour une clé étrangère. |
| `extra_widgets(&self, pool)` et `save_extra(&self, pool, form)` | aucun | Des champs pour des données qui ne sont pas une colonne de la table, comme une liste plusieurs-à-plusieurs, et le stockage de ce qu'ils envoient. |
| `after_save(&self, pool, created)` | rien | Faire quelque chose après un enregistrement : vider un cache, envoyer un message. |
| `before_delete(&self, pool)` | rien | Supprimer ou mettre à jour les lignes dépendantes. Une erreur annule la suppression. |
| `list_column(pool, rows, column)` | la valeur du champ | Remplir une colonne de la liste avec une valeur calculée, pour toutes les lignes de la page à la fois. Le nom de la colonne n'a pas besoin d'être un champ. |

### Une liste plusieurs-à-plusieurs

Supposons que chaque revendeur vende certains des types d'argile du [vocabulaire Clay](shop-dev-helper-traits.md). Il n'y a pas de colonne pour cela — les liens vivent dans leur propre table. Le formulaire reçoit donc un champ de plus, et `save_extra` le stocke :

```rust
async fn extra_widgets(&self, pool: &Pool) -> Vec<Widget> {
    let chosen: Vec<String> = clay_ids_for(pool, self.id.get().copied()).await
        .iter().map(ToString::to_string).collect();
    vec![Widget::new(WidgetKind::Checkboxes, "clays", "Clay types")
        .with_options(all_clays(pool).await)            // paires (id, nom)
        .with_value(serde_json::to_string(&chosen).unwrap_or_default())]
}

async fn save_extra(&self, pool: &Pool, form: &AdminForm) -> Result<(), ExecError> {
    // Une liste de cases à cocher envoie un tableau JSON des valeurs cochées.
    let Some(raw) = form.get("clays") else { return Ok(()) };
    let ids: Vec<String> = serde_json::from_str(raw).unwrap_or_default();
    replace_clay_links(pool, self.id.get().copied(), &ids).await
}
```

`save_extra` s'exécute après l'enregistrement : `self` a donc déjà son id. `clay_ids_for`, `all_clays` et `replace_clay_links` sont de petites requêtes que vous écrivez.

### Une colonne calculée

`list_column` reçoit les lignes de la page de liste affichée : une seule requête suffit donc pour toutes. Pour montrer combien de produits vend chaque revendeur, à partir d'une table de liens :

```rust
async fn list_column(pool: &Pool, rows: &[Self], column: &str) -> Option<Vec<String>> {
    if column != "products" {
        return None; // les autres colonnes gardent leurs valeurs
    }
    let counts = product_counts(pool).await; // une seule requête : id du revendeur → nombre
    Some(rows.iter().map(|r| {
        let id = r.id.get().copied().unwrap_or_default();
        counts.get(&id).copied().unwrap_or(0).to_string()
    }).collect())
}
```

puis ajoutez `products` à `list = "…"`.

> **Évitez les requêtes N+1.** Ne lancez jamais une requête par ligne dans `list_column`.

## Un écran à vous : Import stockists

![Des erreurs sur l'écran d'importation](../img/shop/stockists-02-import-errors.png)

Certaines tâches ne sont pas « une liste et un formulaire ». Le propriétaire de la boutique reçoit une liste de nouveaux revendeurs par e-mail et veut la coller en une fois. C'est une page d'administration personnalisée : une struct qui implémente `AdminPageHandler`, enregistrée avec `register_admin_page!`. Elle se trouve à l'adresse `/cms-admin/x/<slug>` et reçoit le menu latéral, l'en-tête, les couleurs et les messages de l'administration.

```rust
#[derive(Default)]
pub struct StockistImport;

#[async_trait]
impl AdminPageHandler for StockistImport {
    fn slug(&self) -> &'static str { "stockist-import" }
    fn label(&self) -> &'static str { "Import stockists" }
    fn icon(&self) -> Option<&'static str> { Some("upload") }
    fn section(&self) -> SidebarSection { SidebarSection::Custom("Shop") }
    fn sort_order(&self) -> i32 { 110 }
    fn permission_resource(&self) -> Option<&'static str> { Some("shop_stockist_import") }

    async fn render(&self, ctx: AdminPageCtx<'_>) -> Response {
        let mut tctx = tera::Context::new();
        tctx.insert("lines", "");
        tctx.insert("errors", &Vec::<String>::new());
        ctx.render("stockist_import.html", &mut tctx).await
    }

    async fn post(&self, ctx: AdminPageCtx<'_>, form: AdminForm) -> Response {
        let lines = form.text("lines");
        // … lire chaque ligne comme un Stockist ; en cas d'erreur, réafficher le formulaire
        //   avec `lines` et les messages …
        let pool = ctx.tenant.pool();
        let mut added = 0;
        for mut stockist in parsed {
            if let Err(e) = stockist.save(pool).await {
                return ctx.redirect(&ctx.page_url(), MessageLevel::Error, &format!("Stopped after {added}: {e}"));
            }
            added += 1;
        }
        let noun = if added == 1 { "stockist" } else { "stockists" };
        ctx.redirect("/cms-admin/x/stockists", MessageLevel::Success, &format!("Imported {added} {noun}."))
    }
}

rustango_cms::register_admin_page!(StockistImport);
```

`render` répond à un `GET`, `post` répond à un formulaire envoyé à la page. Avant l'exécution de `post`, le CMS a vérifié que l'éditeur est connecté, que le jeton de sécurité du formulaire est bon et que le rôle de l'éditeur l'autorise. Vous n'écrivez que la tâche.

### Ce que vous donne `AdminPageCtx`

| Partie | Ce que c'est |
|---|---|
| `ctx.render(template, &mut context)` | Affiche votre modèle dans l'administration. Ajoute le menu latéral (avec votre page marquée), l'utilisateur connecté, les couleurs et la langue de l'administration, `csrf_token` et les messages en attente d'affichage. |
| `ctx.redirect(url, level, message)` | Va à `url` et y affiche `message`. `level` est `MessageLevel::Success`, `Info`, `Warning` ou `Error`. |
| `ctx.query()`, `ctx.query_param("q")` | Les paramètres de l'URL : `?q=lyon` → `Some("lyon")`. |
| `ctx.action` | La partie de l'adresse après le slug : `/cms-admin/x/stockist-import/preview` → `Some("preview")`. Une même page peut ainsi répondre à plusieurs adresses. |
| `ctx.has_perm("shop_stockist.add")` | Dit si le rôle de l'éditeur a une permission. |
| `ctx.tenant.pool()` | La base de données du site. |
| `ctx.user` | L'utilisateur connecté. |
| `ctx.page_url()` | `/cms-admin/x/<slug>`. |

### Lire le formulaire : `AdminForm`

| Méthode | Donne |
|---|---|
| `form.get("name")` | La valeur telle qu'elle a été envoyée, ou `None`. |
| `form.text("name")` | La valeur sans les espaces aux extrémités ; vide si elle manque. |
| `form.opt_text("name")` | La même chose, mais `None` si elle est vide. |
| `form.int("qty")`, `form.float("price")` | Un nombre, ou `None`. |
| `form.checked("agree")` | `true` pour une case cochée. |
| `form.all("tag")`, `form.ints("id")` | Toutes les valeurs d'un nom qui apparaît plusieurs fois. |

### Qui peut utiliser la page

`permission_resource()` ajoute une ligne dans **Utilisateurs et rôles → Rôles** avec **Afficher** et **Modifier** : **Afficher** ouvre la page, **Modifier** permet d'envoyer son formulaire. Pour demander plutôt **Ajouter** ou **Supprimer**, renvoyez `add` ou `delete` depuis `permission_actions()` et envoyez le formulaire à `/cms-admin/x/<slug>/new` ou à `/cms-admin/x/<slug>/delete`.

Sans `permission_resource()`, tout éditeur qui a accès à l'administration peut utiliser la page.

### Le modèle de page

Le modèle étend la base de l'administration et utilise ses classes : il ressemble donc à tous les autres écrans. Une partie de `templates_admin/stockist_import.html` :

```jinja
{% extends "rcms_admin/_base.html" %}
{% block heading %}Import stockists{% endblock %}
{% block content %}
<form method="post" action="/cms-admin/x/stockist-import" class="rcms-card">
    {{ csrf_token | csrf_input | safe }}
    <div class="rcms-field">
        <label for="lines">Stockists</label>
        <textarea id="lines" name="lines" rows="10">{{ lines }}</textarea>
    </div>
    <div class="rcms-form-actions">
        <button type="submit" class="rcms-btn">Import</button>
    </div>
</form>
{% endblock %}
```

Un modèle qui étend `rcms_admin/_base.html` ne peut être ajouté qu'après les modèles de l'administration. Gardez-le hors de votre dossier public `templates/` et ajoutez-le dans `main` :

```rust
rustango_cms::admin::register_templates(&mut tera)?;
// Après la ligne ci-dessus : le modèle étend un modèle de l'administration.
tera.add_raw_template("stockist_import.html", include_str!("templates_admin/stockist_import.html"))?;
```

## Afficher les revendeurs sur le site

![Les revendeurs à Lyon](../img/shop/stockists-04-city.png)

La page de la boutique répond à deux adresses de plus : `/shop/stockists` et `/shop/stockists/<city>`. Trois méthodes de son `PageTypeOverrides` s'en chargent :

```rust
fn routes(&self) -> Vec<RouteSpec> {
    vec![
        RouteSpec::new(r"stockists", "stockists"),
        RouteSpec::new(r"stockists/(?P<city>[a-z0-9-]+)", "stockists_in_city"),
    ]
}

async fn route_context(&self, pool: &Pool, _page: &Page, matched: &RouteMatch)
    -> Result<Map<String, Value>, ExecError>
{
    let mut stockists = crate::stockists::active(pool).await;
    let mut ctx = Map::new();
    if let Some(city) = matched.captures.get("city") {
        stockists.retain(|s| &s.city_slug() == city);
        if let Some(first) = stockists.first() {
            ctx.insert("city".to_owned(), json!(first.city));
        }
    }
    // Chaque ligne porte aussi sa ville telle qu'elle apparaît dans les URL (`le-mans`).
    let rows: Vec<Value> = stockists.iter().map(|s| {
        let mut row = json!(s);
        row["city_slug"] = json!(s.city_slug());
        row
    }).collect();
    ctx.insert("stockists".to_owned(), Value::Array(rows));
    Ok(ctx)
}

fn route_outcome(&self, matched: &RouteMatch, route_ctx: &Map<String, Value>) -> RouteOutcome {
    if matched.name == "stockists_in_city" && !route_ctx.contains_key("city") {
        return RouteOutcome::NotFound;
    }
    RouteOutcome::Template("stockists.html".to_owned())
}
```

| Méthode | Ce qu'elle fait |
|---|---|
| `routes()` | Les adresses supplémentaires, sous forme de motifs sous l'adresse de la page elle-même. Les groupes nommés comme `(?P<city>…)` arrivent dans `matched.captures`. |
| `route_context(…)` | Les données pour le modèle, pour l'adresse reconnue. |
| `route_outcome(matched, route_ctx)` | Ce qu'il faut répondre, après `route_context` : `RouteOutcome::Render` (le modèle de la page elle-même, par défaut), `RouteOutcome::Template("…")` (un autre modèle) ou `RouteOutcome::NotFound`. |

`NotFound` donne au visiteur la page **404** normale du site, avec le code de statut 404 : les moteurs de recherche ne gardent donc pas `/shop/stockists/paris` quand Paris n'a pas de revendeur.

### Ajouter à `page`

La page de la boutique a un lien vers la liste : « Find us in 4 shops ». Le nombre vient de `public_context` :

```rust
async fn public_context(&self, pool: &Pool, _page: &Page) -> Result<Map<String, Value>, ExecError> {
    let mut ctx = Map::new();
    let count = crate::stockists::active(pool).await.len();
    ctx.insert("page".to_owned(), json!({ "stockist_count": count }));
    Ok(ctx)
}
```

Les clés placées sous `"page"` rejoignent celles de la page : le modèle écrit donc `{{ page.stockist_count }}` à côté de `{{ page.title }}`. Elles ne font qu'ajouter : une clé que la page a déjà (`title`, `url_path`…) garde la valeur de la page.

## Vérifier le résultat

Démarrez la boutique et connectez-vous :

- Le menu latéral a un groupe **Shop** avec **Stockists** et **Import stockists**.
- Collez `Atelier Gris` dans l'écran d'importation : l'écran affiche une erreur et garde votre texte.
- Collez `Café Lune, Le Mans, https://cafe-lune.example` : la liste s'ouvre avec « Imported 1 stockist. »
- Ouvrez `/shop/stockists` et `/shop/stockists/le-mans` sur le site ; `/shop/stockists/paris` est la page 404.
- Dans **Utilisateurs et rôles → Rôles**, la ligne **Stockists** a les cases Afficher, Ajouter, Modifier et Supprimer.

## En cas de problème

| Problème | Que faire |
|---|---|
| L'écran n'est pas dans le menu latéral. | Nommez le type une fois dans `main` : `let _ = std::any::type_name::<rustango_cms::CmsAdminPage<stockists::Stockist>>();` (et de même pour un `AdminPageHandler`), recompilez et redémarrez. |
| `no such table: shop_stockist` | Lancez `dbmigrate make` puis `dbmigrate apply`. |
| Le compilateur dit que `CmsAdminOverrides` n'est pas implémenté. | Ajoutez `impl rustango_cms::CmsAdminOverrides for Stockist {}`. |
| Le compilateur dit que `Default` n'est pas implémenté. | Dérivez ou écrivez `Default` pour le modèle de données. |
| `Template 'rcms_admin/_base.html' not found` au démarrage. | Le modèle d'administration est dans le dossier public `templates/`. Sortez-le de là et ajoutez-le après `register_templates` (voir « Le modèle de page »). |
| Une adresse supplémentaire affiche la page elle-même, pas votre modèle. | `route_outcome` a renvoyé `Render`. Renvoyez `RouteOutcome::Template("…")`. |

## Suite

Retour à [la liste des chapitres](shop-overview.md).
