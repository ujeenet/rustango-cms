# Les traits d'aide

**Objectif :** comprendre les parties de la boutique Clay & Kiln écrites en Rust, et créer les vôtres.

**Pour qui :** les développeurs Rust qui construisent un site avec Rustango-CMS.

**Durée :** environ 20 minutes.

Voici un chapitre pour les développeurs de [Construire une boutique de céramique, étape par étape](shop-overview.md). Tout le code vient de `examples/ceramics_shop/models.rs`.

## Code ou administration ?

La plus grande partie de la boutique se fait dans l'administration : le type Product, les catégories, les menus, les valeurs des paramètres. Le code n'est nécessaire que lorsque l'administration ne suffit pas :

| Il vous faut… | Dans l'administration | En code |
|---|---|---|
| Un type de page avec des champs simples | **Types de page → Nouveau type de page** ([chapitre 4](shop-product-type.md)) | |
| Un type de page avec sa propre table, ou sa propre logique (une liste d'enfants particulière, des données en plus pour le modèle) | | `#[derive(PageType)]` + `PageTypeOverrides` |
| Une sorte de contenu réutilisable pour la Bibliothèque | | `LibraryTypeHandler` + `register_library_type!` |
| Un nouveau vocabulaire à côté de **Categories** | | `TaxonomyHandler` + `register_taxonomy!` |
| Un groupe de paramètres avec des champs fixes | | `register_site_setting!` |
| Les valeurs des paramètres, les menus, les catégories | l'administration | |
| Votre propre table, modifiée dans l'administration | | `#[derive(CmsAdmin)]` — voir [Vos propres données dans l'administration](shop-dev-admin-screens.md) |
| Un écran d'administration qui fait une seule tâche (une importation, un rapport) | | `AdminPageHandler` + `register_admin_page!` — même chapitre |
| Votre propre version d'un bloc intégré | | un bloc du même nom (voir « Remplacer un bloc intégré ») |

## `#[derive(PageType)]` — un type de page en code

Le type **Workshop** de la boutique (un cours de poterie) a une date, un nombre de places, une photo et une description :

```rust
#[derive(rustango::Model, rustango_cms::PageType, Default, Debug, Clone, Serialize, Deserialize)]
#[rustango(table = "shop_workshop", app = "shop")]
#[page_type(type_name = "Workshop", verbose_name = "Workshop", template = "workshop.html", icon = "event")]
pub struct Workshop {
    #[rustango(primary_key)]
    pub id: Auto<i64>,
    #[rustango(fk = "cms_page", on = "id", unique)]
    pub page_id: i64,
    #[field(widget = Date, label = "Date")]
    pub date: Option<String>,
    #[field(widget = Integer, label = "Seats", help = "How many people can join.")]
    pub seats: Option<i64>,
    #[field(widget = MediaPicker, label = "Photo")]
    pub photo: Option<i64>,
    #[field(widget = Markdown, label = "Description")]
    pub description: Option<String>,
}

impl rustango_cms::PageTypeOverrides for Workshop {}
```

Ce que fait chaque partie :

| Partie | Ce qu'elle fait |
|---|---|
| `rustango::Model` + `#[rustango(table = …)]` | La table propre au type de page, `shop_workshop`. Une ligne pour chaque page Workshop. |
| `page_id` avec `fk = "cms_page", unique` | Relie la ligne à sa page. Chaque table de type de page a ce champ. |
| `#[page_type(…)]` | Le nom dans l'administration, le modèle et l'icône (un nom [Material Symbols](https://fonts.google.com/icons)). `type_name` est l'identifiant — les autres types l'utilisent dans leurs règles de parents et d'enfants. |
| `#[field(widget = …)]` | Un champ dans l'éditeur de page. Le libellé et le texte d'aide sont ce que voient les éditeurs. |
| `impl PageTypeOverrides for Workshop {}` | Obligatoire. Un impl vide garde tout le comportement par défaut. Voir la partie suivante. |

Un champ qui contient des blocs utilise `widget = Stream` et liste les blocs que les éditeurs peuvent utiliser. L'introduction de la page d'accueil :

```rust
#[field(
    widget = Stream,
    label = "Introduction",
    help = "Welcome text, a photo, a quote from a customer.",
    allowed(heading, paragraph, image, quote)
)]
pub body: Option<String>,
```

Dans le modèle, un champ Stream est déjà du HTML : `{{ _stream_html['body'] | safe }}`.

### Créer la table

La table est créée par une migration. Générez-la :

```sh
cargo run --example ceramics_shop -- dbmigrate make
cargo run --example ceramics_shop -- dbmigrate apply
```

### Garder le type dans le binaire

Les types de page s'enregistrent eux-mêmes au démarrage du programme. Dans un exemple ou un petit binaire, l'éditeur de liens peut retirer un type qu'aucun code n'utilise. Le `main.rs` de la boutique nomme chaque type une fois pour éviter cela :

```rust
let _ = std::any::type_name::<models::Workshop>();
```

## `PageTypeOverrides` — changer le comportement d'un type de page

Chaque méthode a une valeur par défaut : vous n'écrivez que celles dont vous avez besoin.

| Méthode | Défaut | Utilisez-la pour… |
|---|---|---|
| `allowed_parent_types()` | tous | N'autoriser ce type que sous certains types, par exemple `&["ShopPage"]`. |
| `allowed_child_types()` | tous | N'autoriser que certains types sous celui-ci. |
| `is_creatable()` | `true` | Cacher le type de la liste **New page** (par exemple un type utilisé une seule fois). |
| `workflow_slug()` | aucun | Faire passer les pages de ce type par un flux de relecture. |
| `view_restriction()` | aucune | Ne montrer les pages de ce type qu'aux membres connectés ou à certains groupes. |
| `children_query(pool, page)` | tous les enfants en ligne | Choisir les enfants que le modèle reçoit dans `children`. |
| `public_context(pool, page)` | rien | Donner au modèle des données en plus, qui ne sont ni une page ni ses champs. |
| `routes`, `route_context`, `route_outcome` | aucun | Des URL supplémentaires sous une page, leurs données, et le modèle (ou un 404) avec lequel elles répondent. Voir [Vos propres données dans l'administration](shop-dev-admin-screens.md). |
| `display_fields`, `extra_tabs` | — | Des pastilles dans la liste de l'administration, des onglets en plus dans l'éditeur. |

Dans les méthodes qui reçoivent une page (`public_context`, `route_context`), `self` est la ligne de cette page dans votre table : `self.seats` est donc le nombre que l'éditeur a enregistré pour ce cours. (Quand une page n'a pas encore de ligne, `self` est `Default::default()`.)

### `children_query` — seulement les enfants publiés

Par défaut, le modèle d'une page reçoit tous ses enfants en ligne dans `children`, dans l'ordre choisi par les éditeurs. La page de la boutique le dit elle-même :

```rust
#[async_trait]
impl rustango_cms::PageTypeOverrides for ShopPage {
    async fn children_query(
        &self,
        pool: &Pool,
        page: &rustango_cms::Page,
    ) -> Result<Option<Vec<rustango_cms::Page>>, ExecError> {
        Ok(Some(rustango_cms::published_children(pool, page).await?))
    }
    // …
}
```

Renvoyez `Ok(None)` pour garder le comportement par défaut. La page d'accueil utilise le même code : ses cartes ne montrent donc que des pages publiées.

Une page qui a des centaines d'enfants ne devrait pas tous les lister. `published_children_page` renvoie une seule tranche, dans l'ordre de votre choix, et le total :

```rust
let first = rustango_cms::published_children_page(
    pool, page, rustango_cms::ChildOrder::NewestFirst, 20, 0,
).await?;
Ok(Some(first.pages))
```

`first.total` est le nombre d'enfants en ligne, pour des liens « page 1 sur 7 ». Servez les tranches suivantes depuis une route comme `page/(?P<n>\d+)` (voir `routes` ci-dessus), en appelant la même fonction avec un `offset`.

### Lister des pages : `child.builder`

Une page de liste montre des champs de chaque enfant sur ses cartes : la page de la boutique affiche la photo, l'émail et le prix de chaque produit. Chaque enfant dont le type a été construit dans l'administration apporte ses champs, aucun code n'est donc nécessaire :

| Variable | Ce que c'est |
|---|---|
| `child.builder.<key>` | La valeur saisie par l'éditeur, telle qu'elle est stockée (`Moon blue`, `120`, l'id d'un média). Dans une autre langue, le texte traduit. |
| `child.builder_labels.<key>` | Pour un champ **select**, **radio** ou **checkboxes** : le libellé de l'option dans la langue du visiteur (`Bleu lune`). Une liste pour les cases à cocher. |

La carte de produit (`_product_card.html`, raccourcie ici) :

```jinja
{% set d = child.builder | default(value=false) %}
<a href="{{ child | page_href }}">
    {% if d and d.photo %}
    <img src="{{ rcms_image_url(media_id=d.photo, filter="fill-800x800") }}" alt="{{ child.title }}" loading="lazy">
    {% endif %}
    <h3>{{ child.title }}</h3>
    {% if d and d.glaze %}<p>{{ child.builder_labels.glaze | default(value=d.glaze) }}</p>{% endif %}
    {% if d and d.price %}<p>€{{ d.price }}</p>{% endif %}
</a>
```

La page elle-même a la même paire : `builder.<key>` et `builder_labels.<key>`. Le CMS charge les champs de tous les enfants en une fois — une requête par type de page, pas une par enfant.

### `public_context` — des données en plus pour le modèle

Pour des données qui ne sont ni une page ni ses champs — des lignes de votre propre table, un nombre, un flux — renvoyez-les depuis `public_context`. Chaque clé devient une variable du modèle :

```rust
async fn public_context(
    &self,
    pool: &Pool,
    page: &rustango_cms::Page,
) -> Result<serde_json::Map<String, serde_json::Value>, ExecError> {
    let mut ctx = serde_json::Map::new();
    ctx.insert("reviews".to_owned(), load_reviews(pool, page).await?);
    Ok(ctx)
}
```

> **Évitez les requêtes N+1.** Chargez les données de tous les éléments en une seule requête — pas une requête par élément dans une boucle.

Une clé nommée `page` est spéciale : ses clés sont ajoutées à celles de la page, et le modèle les lit comme `page.<key>`. Elles ne remplacent jamais une clé que la page a déjà (`title`, `url_path`…). La page de la boutique s'en sert pour `page.stockist_count`.

## Panneaux intégrés : des lignes qui appartiennent à une page

Certaines données appartiennent à une page mais ont plusieurs lignes : les intervenants d'un cours, les causes d'une campagne. Un panneau intégré (inline panel) les montre dans l'éditeur de page comme une liste de cartes, chacune avec ses propres champs, que les éditeurs ajoutent, retirent et réordonnent. Les lignes vivent dans votre propre table.

Trois méthodes de `PageTypeOverrides` font un panneau :

```rust
#[async_trait]
impl rustango_cms::PageTypeOverrides for Workshop {
    async fn inline_panels(&self, pool: &Pool, page_id: i64) -> Result<Vec<InlinePanelSpec>, ExecError> {
        Ok(vec![InlinePanelSpec::with_widgets(
            "speakers",
            "Speakers",
            vec![
                Widget::new(WidgetKind::Select, "potter_id", "Potter").with_options(potters(pool).await?).required(),
                Widget::new(WidgetKind::Text, "topic", "Topic"),
                Widget::new(WidgetKind::Boolean, "is_host", "Hosts the class").with_variant("switch"),
            ],
        )
        .in_tab("Speakers")
        .with_row_label("Speaker")
        .with_icon("record_voice_over")])
    }

    async fn load_inline_panel(&self, pool: &Pool, page_id: i64, panel: &str) -> Result<Vec<Map<String, Value>>, ExecError> {
        // Une map par ligne ; les clés sont les noms des widgets. Ajoutez `id`
        // pour distinguer les lignes existantes des nouvelles, et `__title` pour le titre de la carte.
        load_speakers(pool, page_id).await
    }

    async fn save_inline_panel(&self, pool: &Pool, page_id: i64, panel: &str, rows: &[Map<String, Value>]) -> Result<(), ExecError> {
        // `rows` contient les lignes gardées par l'éditeur, dans l'ordre : mettez à jour
        // celles qui ont un `id`, insérez les autres, supprimez les lignes absentes de la liste.
        save_speakers(pool, page_id, rows).await
    }
}
```

| Partie | Ce qu'elle fait |
|---|---|
| `with_widgets(name, label, widgets)` | Les champs d'une ligne. Toutes les sortes de widgets marchent : listes déroulantes, interrupteurs, sélecteurs d'images et de documents, listes de cases à cocher. |
| `in_tab("Speakers")` | Montre le panneau dans son propre onglet de l'éditeur. Les panneaux qui ont le même libellé d'onglet le partagent. Sans cela, le panneau est dans l'onglet Contenu. |
| `with_row_label("Speaker")` | Le bouton d'ajout affiche « Ajouter speaker » ; une nouvelle carte s'appelle « Speaker » jusqu'à ce qu'un choix fait dedans lui donne un nom. |
| `allow(add, delete, order)` | Désactive des opérations sur les lignes, pour celles qui appartiennent à un autre système. À combiner avec `Widget::read_only()` sur les champs que les éditeurs ne doivent pas changer. |

Les valeurs d'une ligne arrivent sous forme de texte, comme le navigateur les envoie. Un interrupteur non coché n'envoie rien : une clé absente veut donc dire « désactivé ». Une liste de cases à cocher envoie un tableau JSON des valeurs choisies.

### Beaucoup de lignes : les panneaux ligne par ligne

Quand un panneau peut contenir des centaines de lignes (toutes les causes d'une grande organisation), appelez `.per_row()`. L'onglet ne liste alors que le titre de chaque ligne ; les champs d'une carte se chargent quand l'éditeur l'ouvre, la carte a son propre bouton **Enregistrer**, et l'ajout, la suppression et le changement d'ordre prennent effet tout de suite. Le bouton Enregistrer de la page elle-même n'envoie rien pour le panneau.

Un panneau ligne par ligne utilise cinq méthodes plus petites au lieu de `load_inline_panel` / `save_inline_panel` :

| Méthode | Renvoie |
|---|---|
| `inline_rows(pool, page_id, panel)` | L'id et le titre de chaque ligne, dans l'ordre (`InlineRowSummary`). Gardez-la légère : elle s'exécute à chaque chargement de l'éditeur. |
| `inline_row(pool, page_id, panel, row_id)` | Les valeurs d'une ligne par nom de widget ; `row_id = None` donne les valeurs de départ d'une nouvelle ligne. `Ok(None)` si l'id n'est pas celui d'une ligne de cette page. |
| `save_inline_row(pool, page_id, panel, row_id, values)` | `InlineRowSaved::Saved { id, title }`, ou `InlineRowSaved::Invalid(errors)` — chaque `FieldError` s'affiche sous son champ (`"_form"` pour la carte). `row_id = None` ajoute la ligne. |
| `delete_inline_row(pool, page_id, panel, row_id)` | `true` quand la ligne est supprimée ; `false` refuse. |
| `reorder_inline_rows(pool, page_id, panel, ids)` | Enregistre l'ordre, du premier au dernier. Ignorez les id qui n'appartiennent pas à cette page. |

Chacune d'elles vérifie que la ligne appartient à `page_id` : les URL contiennent des id qu'un éditeur peut changer.

> **Choisissez bien les noms de vos champs.** Les champs propres à un type de page partagent le formulaire avec ceux de l'éditeur de page. `#[derive(PageType)]` refuse un `#[field]` qui porte le nom de l'un d'eux (`status`, `title`, `slug`, `tags`…). Renommez le champ Rust et gardez la colonne avec `#[rustango(column = "status")]`.

## Remplacer un bloc intégré

Le CMS a des blocs intégrés (`heading`, `paragraph`, `image`, `quote`, `rich_text`, `gallery`…). Pour changer le fonctionnement de l'un d'eux sur votre site, enregistrez votre propre bloc avec le même `type_name` :

```rust
#[derive(Default)]
pub struct ShopQuote;

impl rustango_cms::Block for ShopQuote {
    fn type_name(&self) -> &'static str { "quote" }          // le nom du bloc intégré
    fn verbose_name(&self) -> &'static str { "Customer quote" }
    fn fields(&self) -> Vec<BlockField> {
        vec![
            BlockField::widget("text", "Quote", WidgetKind::Textarea),
            BlockField::widget("customer", "Customer", WidgetKind::Text),
        ]
    }
}
rustango_cms::register_block!(ShopQuote);
```

Votre bloc l'emporte : les éditeurs le voient dans le menu des blocs, les pages s'affichent avec lui, et le bloc intégré n'est plus listé. Le contenu enregistré avec l'ancien bloc garde ses valeurs ; donnez les mêmes noms à vos champs quand vous le pouvez. Au démarrage du site, le journal du serveur dit quel bloc a été remplacé.

Avoir deux de vos propres blocs avec le même nom est une erreur : le CMS garde le premier et écrit une erreur dans le journal.

## `LibraryTypeHandler` — du contenu réutilisable

La **Bibliothèque** contient ce que les éditeurs écrivent une seule fois et placent sur plusieurs pages. La boutique ajoute un type **Information** pour des textes comme « Shipping » ou « Care instructions » :

```rust
#[derive(Default)]
pub struct Information;

#[async_trait]
impl rustango_cms::library::LibraryTypeHandler for Information {
    fn app_label(&self) -> &'static str {
        "shop"
    }
    fn type_name(&self) -> &'static str {
        "Information"
    }
    fn verbose_name(&self) -> &'static str {
        "Information"
    }
    fn extension_table(&self) -> Option<&'static str> {
        None
    }
}

rustango_cms::register_library_type!(Information);
```

`extension_table()` renvoie `None` parce qu'un titre et un contenu suffisent — ils sont dans la table de la Bibliothèque elle-même. Renvoyez un nom de table quand le type a besoin de ses propres champs typés.

Des méthodes facultatives changent la liste et les droits dans l'administration, par exemple `list_display()`, `search_fields()`, `list_filter()`, `default_ordering()`, `bulk_actions()`, `revisions_enabled()`, `preview_enabled()`, `can_edit()` et `can_delete()`. `render_template()` définit le modèle utilisé quand un élément est placé sur une page.

Les éditeurs placent un élément de la Bibliothèque sur une page avec le bloc **Snippet** (son nom dans le code est `snippet_chooser`). Le type **Content page** de la boutique l'autorise dans son contenu.

## `TaxonomyHandler` — un nouveau vocabulaire

L'administration a toujours **Categories**. La boutique ajoute un deuxième vocabulaire, **Clay** (l'argile : grès, porcelaine…) :

```rust
#[derive(Default)]
pub struct Clay;

impl rustango_cms::category::TaxonomyHandler for Clay {
    fn slug(&self) -> &'static str {
        "clay"
    }
    fn verbose_name(&self) -> &'static str {
        "Clay"
    }
    fn hierarchical(&self) -> bool {
        false
    }
    fn icon(&self) -> Option<&'static str> {
        Some("texture")
    }
    fn description(&self) -> Option<&'static str> {
        Some("The clay a piece is made from.")
    }
}

rustango_cms::register_taxonomy!(Clay);
```

Au démarrage du site, le vocabulaire est enregistré dans la base de données. Il apparaît dans **Taxonomies**, à côté de **Categories**, et les éditeurs y ajoutent ses termes.

| Méthode | Défaut | Ce qu'elle fait |
|---|---|---|
| `slug()`, `verbose_name()` | obligatoires | L'identifiant et le nom dans l'administration. |
| `hierarchical()` | `true` | `false` = une liste à plat, sans termes parents. |
| `max_depth()` | `10` | La profondeur d'imbrication possible des termes. |
| `icon()`, `description()` | aucune | Affichées dans l'administration. |
| `ext_table()`, `ext_widgets()`, `save_ext()` | aucun | Des champs typés en plus pour chaque terme, dans une table à vous (par exemple un drapeau et un code pour un vocabulaire « Country »). |

## `register_site_setting!` — un groupe de paramètres

Le groupe **brand** du [chapitre 1](shop-brand.md) est défini par un seul appel de macro :

```rust
rustango_cms::register_site_setting!("brand", "Brand", || vec![
    Widget::new(WidgetKind::Text, "shop_name", "Shop name").required(),
    Widget::new(WidgetKind::Text, "tagline", "Tagline"),
    Widget::new(WidgetKind::Color, "accent", "Accent colour"),
    Widget::new(WidgetKind::Color, "background", "Background colour"),
    Widget::new(WidgetKind::Textarea, "footer", "Footer text"),
]);
```

- Le premier argument est la portée (scope). Les modèles la lisent avec `site_setting(scope="brand")`.
- Le deuxième est le nom dans l'administration.
- La liste de widgets donne les champs. `.required()` rend un champ obligatoire.

Le groupe est marqué **TYPED** dans **Paramètres du site**, et les éditeurs ont un formulaire normal au lieu de JSON brut. La façon dont la boutique lit les valeurs est décrite dans [Afficher les menus et les paramètres dans les modèles](shop-dev-templates.md).

## Vérifier le résultat

Démarrez la boutique et connectez-vous à l'administration :

- **Types de page** liste **Workshop**, **Home page**, **Shop page** et **Content page**.
- **Bibliothèque** a le type **Information**.
- **Taxonomies** liste **Categories** et **Clay**.
- **Paramètres du site** a la ligne **brand** avec **TYPED**.

## En cas de problème

| Problème | Que faire |
|---|---|
| Un type manque dans l'administration. | Nommez le type une fois dans `main` (voir « Garder le type dans le binaire »), recompilez et redémarrez. |
| `no such table: shop_workshop` | Lancez `dbmigrate make` puis `dbmigrate apply`. |
| Le compilateur dit que `PageTypeOverrides` n'est pas implémenté pour votre type. | Ajoutez `impl rustango_cms::PageTypeOverrides for YourType {}`. |

## Suite

Retour à [la liste des chapitres](shop-overview.md).
