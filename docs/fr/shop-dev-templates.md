# Afficher les menus et les paramètres dans les modèles

**Objectif :** afficher sur le site les menus et les paramètres des éditeurs, comme le fait la boutique Clay & Kiln.

**Pour qui :** les développeurs qui écrivent les modèles Tera du site.

**Durée :** environ 15 minutes.

Voici un chapitre pour développeurs de [Construire une boutique de céramique, étape par étape](shop-overview.md). Tout le code vient de la boutique d'exemple, dans `examples/ceramics_shop/templates/_base.html`.

## Avant de commencer

- Vous connaissez les bases des modèles [Tera](https://keats.github.io/tera/docs/).
- Les éditeurs ont fait les chapitres sur l'administration, ou la boutique d'exemple tourne chez vous. La façon de la démarrer est écrite en haut de `examples/ceramics_shop/main.rs`.

## Les trois fonctions d'aide

Les éditeurs changent les menus et les paramètres dans l'administration. Les modèles les lisent avec trois fonctions. Elles marchent dans tous les modèles d'une page publique, y compris la mise en page qu'ils étendent.

| Fonction | Renvoie | Se crée dans l'administration sous |
|---|---|---|
| `site_setting(scope="…")` | Les valeurs d'un groupe de paramètres, sous forme d'objet. | **Paramètres du site** |
| `menu(slug="…")` | Un menu, avec ses éléments imbriqués. `null` s'il n'y a pas de menu avec ce slug. | **Navigation** |
| `auto_menu(parent_id=…, depth=…)` | Les pages publiées dont la case **Afficher dans les menus** est cochée, sous forme d'arbre. Aucun menu à tenir à jour. | **Pages** (l'onglet **Référencement**) |

Ces fonctions lisent des données chargées une seule fois, avant l'affichage de la page. Un menu de dix éléments ne fait pas dix requêtes à la base de données.

## `site_setting` — le nom et les couleurs de la boutique

Les éditeurs ont tapé le nom, les couleurs et le texte du pied de page au [chapitre 1](shop-brand.md). La mise en page les lit une fois, en haut :

```jinja
{% set brand = site_setting(scope="brand") %}
{% set shop_name = brand.shop_name | default(value="Clay & Kiln") %}
```

Elle les utilise ensuite partout :

```jinja
<style>
    :root {
        --accent: {{ brand.accent | default(value="#9c5431") }};
        --bg: {{ brand.background | default(value="#faf6f0") }};
    }
</style>
...
<a href="/">{{ shop_name }}</a>
...
{% if brand.footer %}<p>{{ brand.footer }}</p>{% endif %}
```

> **Donnez toujours une valeur par défaut.** Tant qu'aucun éditeur n'a enregistré le groupe, `site_setting` renvoie `null`. Avec `default(value=…)`, la page reste correcte.
>
> **Attention aux textes vides.** `default` n'agit que si la valeur manque. Un éditeur peut enregistrer un champ vide, et la valeur est alors `""`. Pour un texte que vous affichez, testez-le avec `{% if brand.footer %}`.

Les champs du groupe **brand** sont définis en code. Voir [Les traits d'aide](shop-dev-helper-traits.md).

## `menu` — le menu construit par les éditeurs

Les éditeurs ont construit le menu `main` au [chapitre 8](shop-menu.md). La boutique l'affiche dans l'en-tête :

```jinja
{% set nav = menu(slug="main") %}
{% if nav %}
<nav aria-label="Main">
    {% for item in nav.items %}{% if item.url %}
    <a href="{{ item.url }}"
       class="{% if item.in_active_trail %}font-semibold text-[color:var(--accent)]{% endif %}">
        {{ item.label }}
    </a>
    {% endif %}{% endfor %}
</nav>
{% endif %}
```

`menu()` renvoie un objet avec `slug`, `name` et `items`. Chaque élément a :

| Champ | Ce que c'est |
|---|---|
| `label` | Le texte à afficher. Pour un élément de page sans libellé, le titre de la page. Dans une autre langue, le libellé traduit. |
| `url` | L'adresse où mène le lien. `null` pour un élément sans page et sans URL — le titre d'un groupe de sous-éléments. |
| `is_page`, `page_id` | `true` et l'id de la page quand l'élément mène à une page. |
| `is_active` | L'élément mène à la page ouverte en ce moment. |
| `in_active_trail` | L'élément mène à la page ouverte ou à l'un de ses parents, ou l'un de ses sous-éléments est actif. La boutique s'en sert pour mettre **Shop** en évidence sur les pages des produits. |
| `open_in_new_tab` | Ajoutez `target="_blank"` quand la valeur est `true`. |
| `children` | Les sous-éléments, avec les mêmes champs. |

La boutique d'exemple n'affiche que le premier niveau. Pour afficher aussi les sous-éléments, parcourez `children` :

```jinja
{% for item in nav.items %}
<li>
    {% if item.url %}<a href="{{ item.url }}">{{ item.label }}</a>{% else %}<span>{{ item.label }}</span>{% endif %}
    {% if item.children | length > 0 %}
    <ul>
        {% for child in item.children %}
        <li><a href="{{ child.url }}"{% if child.is_active %} aria-current="page"{% endif %}>{{ child.label }}</a></li>
        {% endfor %}
    </ul>
    {% endif %}
</li>
{% endfor %}
```

> **Testez `null`.** Quand il n'y a pas de menu avec ce slug, `menu()` renvoie `null`, pas une erreur. Entourez le HTML de `{% if nav %}` pour qu'un nouveau site sans menus s'affiche quand même.
>
> **Les pages privées restent privées.** Les éléments qui mènent à des pages que le visiteur n'a pas le droit de voir sont laissés de côté.

### Un deuxième menu

Les éditeurs peuvent créer d'autres menus, par exemple `footer`. Affichez-le de la même façon avec `menu(slug="footer")`. Dites aux éditeurs quels slugs votre design utilise : ils doivent taper le même slug.

## `auto_menu` — l'arborescence des pages comme menu

Parfois, personne ne veut tenir un menu à jour. `auto_menu()` en construit un à partir des pages : toutes les pages publiées dont la case **Afficher dans les menus** est cochée dans l'onglet **Référencement**.

Le pied de page de la boutique liste les pages situées sous Home :

```jinja
{% for root in auto_menu(depth=2) %}{% if root.children | length > 0 %}
<nav aria-label="Explore">
    {% for item in root.children %}
    <a href="{{ item.url_path }}">{{ item.title }}</a>
    {% endfor %}
</nav>
{% endif %}{% endfor %}
```

Arguments :

| Argument | Ce qu'il fait |
|---|---|
| `parent_id` | Commence sous cette page. Omettez-le pour obtenir les pages du haut (dans la boutique : seulement **Home**). |
| `depth` | Le nombre de niveaux. `1` = seulement les pages du départ ; `2` = aussi leurs enfants. La valeur par défaut est `1`. |

Chaque élément a `page_id`, `title`, `url_path` et `children`.

Dans la boutique, `auto_menu(depth=2)` renvoie **Home**, et les `children` de Home sont les pages situées dessous — aujourd'hui, seulement **Shop**. Quand les éditeurs ajoutent une page **About us**, elle apparaît toute seule dans le pied de page.

## Laquelle utiliser ?

| Vous voulez… | Utilisez |
|---|---|
| Que les éditeurs décident des éléments, de l'ordre et des libellés, et ajoutent des liens vers d'autres sites. | `menu(slug=…)` |
| Que le menu suive toujours l'arborescence des pages. | `auto_menu(…)` |
| Un menu qui part de l'arborescence des pages, et que les éditeurs modifient ensuite. | `menu(slug=…)` — les éditeurs cliquent une fois sur **Générer à partir des pages du menu**. |

## `rcms_meta_tags` — titres et images de partage pour Google

Un seul appel dans le `<head>` produit la description, le lien canonique et les balises Open Graph et Twitter, à partir de l'onglet **Référencement** de la page :

```jinja
{{ rcms_meta_tags(page=page, canonical=canonical_url, origin=site_origin) | safe }}
```

- `canonical_url` et `site_origin` sont fournis par le moteur de rendu. Avec `origin`, l'URL canonique et celles des images sont absolues (`https://your-shop/...`) — les réseaux sociaux ignorent une `og:image` relative.
- Quand l'éditeur n'a pas choisi d'image de partage, le moteur de rendu met la première photo de la page (un champ de sélection de média, ou le premier bloc image). Chaque enfant de `children` reçoit la même image de repli dans `child.og_image_media_id` : les cartes d'une liste ont donc toujours une image quand la page en a une.
- Le `<title>`, c'est à vous de l'écrire ; la boutique utilise le titre SEO quand il y en a un :

```jinja
<title>{% if page.seo_title %}{{ page.seo_title }}{% else %}{{ page.title }}{% endif %} · {{ shop_name }}</title>
```

Pour le côté éditeur, voir [Être trouvé sur Google](shop-seo.md).

## En cas de problème

| Problème | Que faire |
|---|---|
| `menu()` ne renvoie rien. | Vérifiez que le slug est le même dans le modèle et dans **Navigation**, et que le menu a été enregistré. |
| Il manque une page dans `auto_menu()`. | La page est un brouillon, ou **Afficher dans les menus** n'est pas coché. |
| Une nouvelle valeur de paramètre n'apparaît pas. | Vérifiez le nom du groupe dans `site_setting(scope=…)`. Les majuscules et les minuscules comptent. |
| Le démarrage s'arrête avec ``Unknown function `menu` ``. | Les fonctions d'aide ne sont pas encore enregistrées dans votre `Tera`. Appelez `rustango_cms::admin::register_templates(&mut tera)` avant `load_from_glob`, comme le fait le `main.rs` de la boutique. |
| Une fonction d'aide ne renvoie rien dans un modèle qui n'est pas une page. | Ces fonctions lisent des données que le moteur de rendu charge pour chaque page. Elles sont faites pour les modèles des pages publiques. |

## Suite

[Les traits d'aide](shop-dev-helper-traits.md) — comment fonctionnent les types de page, le type de bibliothèque, le vocabulaire et les paramètres que la boutique définit en code.
