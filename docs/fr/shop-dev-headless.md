# Une vitrine headless

**Objectif :** afficher la boutique Clay & Kiln sur un deuxième site web que vous écrivez vous-même. Le CMS garde le contenu ; votre site se contente de le demander et décide de son apparence.

**Pour qui :** les développeurs qui construisent un site en JavaScript (ou dans tout langage capable de lire du JSON) au lieu de modèles Tera.

**Durée :** environ 20 minutes.

Voici un chapitre pour les développeurs de [Construire une boutique de céramique, étape par étape](shop-overview.md). Tout le code vient de la vitrine d'exemple, dans `examples/ceramics_shop/headless/` : un fichier HTML, un fichier JavaScript et un fichier CSS. Pas d'étape de build, pas de bibliothèques.

![La vitrine headless : la page d'accueil de Clay & Kiln avec la grande photo, le titre et le texte de bienvenue, affichés à partir de l'API du CMS](../img/shop/headless-01.png)

## Headless — ce que cela veut dire

Jusqu'ici, le CMS faisait deux choses : il gardait le contenu, et il **affichait** les pages avec ses modèles. « Headless » veut dire que vous ne gardez que la première. Le CMS donne le contenu en JSON, et un autre programme — une application web monopage, une application mobile, un générateur de site statique — l'affiche.

| | Le CMS affiche les pages | Headless |
|---|---|---|
| Qui produit le HTML | les modèles Tera de votre projet Rust | votre propre frontend |
| Comment le frontend obtient le contenu | — | l'API JSON sous `/api/v2/` |
| Ce qu'utilisent les éditeurs | l'administration | la même administration |
| Aperçu en direct dans l'éditeur | l'aperçu du CMS lui-même | votre frontend, avec un jeton d'aperçu — voir [Prévisualiser les brouillons sur votre propre frontend](shop-dev-headless-preview.md) |

Vous n'avez pas à choisir pour tout le site. L'API est toujours là, à côté des pages normales : un site peut donc afficher lui-même la plupart des pages et en envoyer quelques-unes à une application. Les types de page ne changent pas : un type écrit en code, un type construit dans l'administration et les champs Stream sortent tous de l'API.

## Avant de commencer

- La boutique d'exemple tourne sur <http://shop.localhost:8080>. La façon de la démarrer est écrite en haut de `examples/ceramics_shop/main.rs`.
- Python 3, seulement pour servir trois fichiers statiques. N'importe quel serveur de fichiers statiques convient.

## 1. Autoriser l'adresse de votre frontend

La vitrine tourne à une autre adresse (`http://localhost:8250`) : le navigateur demande donc d'abord au CMS si cette adresse a le droit de lire l'API. Cela s'appelle CORS, et c'est **désactivé** tant que vous ne l'activez pas. Démarrez la boutique avec :

```sh
RCMS_API_CORS_ORIGINS=http://localhost:8250
```

Séparez plusieurs adresses par une virgule. Sans cette ligne, toutes les requêtes de la vitrine échouent, et la console du navigateur dit que la requête a été « blocked by CORS policy ».

> **Seule l'API en a besoin.** Les photos sont de simples balises `<img>`, et un navigateur affiche une image d'une autre adresse sans rien demander.

## 2. Démarrer la vitrine

```sh
cd examples/ceramics_shop/headless
python3 -m http.server 8250
```

Ouvrez <http://localhost:8250>. Vous voyez la page d'accueil de l'image du début. Chaque mot et chaque photo viennent du CMS.

En haut de `app.js` se trouve la seule ligne qui relie les deux :

```js
const CMS = "http://shop.localhost:8080";
```

Si votre boutique tourne sur un autre port, changez-le ici.

## 3. Trouver la page d'une adresse

La vitrine garde l'adresse de la page dans sa propre URL : `?path=/shop/moon-jar`. L'API transforme une adresse du CMS en JSON de la page en une seule étape :

```js
function loadPage() {
  // …le cas de l'aperçu arrive au chapitre suivant…
  return api(`/api/v2/pages/find/?html_path=${encodeURIComponent(path)}`);
}
```

`find/` répond par une redirection vers le JSON de la page elle-même, comme `/api/v2/pages/9/`, et `fetch` la suit. Un brouillon, une page privée et une adresse sans page donnent tous `404`.

Un produit revient sous cette forme (raccourcie) :

```json
{
  "id": 9,
  "title": "Moon jar",
  "url": "/shop/moon-jar",
  "seo_title": "Moon jar — handmade blue stoneware jar",
  "meta": { "type": "product", "html_url": "/shop/moon-jar", "parent_id": 2 },
  "builder": {
    "price": 120.0,
    "glaze": "Moon blue",
    "photo": 5,
    "description": "<p>A round jar with a milky blue glaze…</p>"
  },
  "children": []
}
```

## 4. Une fonction pour chaque type de page

`meta.type` dit de quel type est la page. C'est l'identifiant du type — le **nom de type** dans l'administration. La vitrine a une fonction pour chaque type, et une solution de repli pour les autres :

```js
const templates = {
  async HomePage(page) { … },
  async ShopPage(page) { … },
  async product(page) { … },
};

const draw = templates[page.meta.type] || fallback;
box.innerHTML = await draw(page);
```

L'endroit où se trouvent les champs dépend de la façon dont le type a été créé :

| Type créé… | Ses champs sont dans | Dans la boutique |
|---|---|---|
| en code, avec `#[derive(PageType)]` | `extension` | `HomePage`, `ShopPage`, `ContentPage` |
| dans l'administration, avec le Page Builder | `builder` | `product` |

La fonction du produit lit donc `page.builder.price`, et la page d'accueil lit `page.extension.hero_heading`.

## 5. Les photos

Un champ photo contient l'**id** de la photo, par exemple `"photo": 5`. Demandez la photo une fois pour obtenir ses copies redimensionnées (les « renditions ») :

```js
async function photo(id, size = "medium") {
  const img = await api(`/api/v2/images/${id}/`);
  return `<img src="${CMS}${img.renditions[size]}" alt="${escape(img.alt_text || "")}" …>`;
}
```

`renditions` contient `thumbnail` (100 × 100), `medium` (800 de large) et `large` (1600 de large). Pour toute autre taille, `meta.download_url_template` a un `{filter_spec}` que vous pouvez remplir, par exemple `fill-400x400`.

## 6. Les blocs

Un champ Stream — l'**Introduction** de la page d'accueil, le contenu de **About us** — est une liste de blocs. Chaque bloc a un `type`, un `id` et une `value` :

```json
"body": [
  { "type": "heading", "id": "1e5e…", "value": { "text": "A small studio by the river", "level": "2" } },
  { "type": "paragraph", "id": "4a5c…", "value": { "body": "We are two potters with one wheel…" } }
]
```

La vitrine affiche les types que la boutique utilise et saute les autres :

```js
switch (block.type) {
  case "heading":   return `<h2>${escape(v.text)}</h2>`;
  case "paragraph": return markdown(v.body);
  case "image":     return `<figure>${await photo(v.media_id, "large")}</figure>`;
  case "snippet_chooser": {
    const snippet = await api(`/api/v2/snippets/${v.snippet_id}/`);
    return `<aside class="note">…${markdown(snippet.body_markdown)}</aside>`;
  }
  default: return "";
}
```

Le texte des paragraphes est en Markdown. La vitrine a une toute petite fonction Markdown ; un vrai site utiliserait une bibliothèque Markdown. La page **About us** affiche le texte de livraison de la Bibliothèque (chapitre 9) grâce au bloc `snippet_chooser`.

> **Le texte enrichi est du HTML.** La **Description** d'un produit arrive en HTML déjà nettoyé par le CMS : la vitrine le met donc tel quel dans la page.

## 7. La page de la boutique et le menu

La liste `children` de la page de la boutique a le titre, l'URL et le `detail_url` de chaque produit — mais pas sa photo ni son prix. La vitrine demande chaque produit, tous en même temps :

```js
const products = await Promise.all(page.children.map((c) => api(c.detail_url)));
```

![La page de la boutique dans la vitrine headless : treize produits dans une grille, chacun avec une photo, un nom et un prix](../img/shop/headless-02.png)

Le menu du haut est le **Main menu** des éditeurs, créé au chapitre 8 :

```js
const data = await api("/api/v2/menus/main/");
```

Chaque élément a un `label` et une `url`. `is_page` vous dit s'il pointe vers une page de l'arborescence (la vitrine garde celles-ci à l'intérieur de l'application) ou vers votre propre lien.

Cliquez sur **Moon jar** : la page du produit utilise la fonction `product`.

![La page d'un produit dans la vitrine headless : la photo de Moon jar, son prix, son émail et sa description](../img/shop/headless-03.png)

## Vérifier le résultat

- <http://localhost:8250> affiche la page d'accueil avec la grande photo.
- **Shop** affiche tous les produits avec leurs photos et leurs prix.
- La page d'un produit affiche son prix et son émail.
- La console du navigateur n'a aucun message rouge.
- Changez le prix d'un produit dans l'administration et enregistrez. Rechargez la vitrine : le nouveau prix est là.

## En cas de problème

| Problème | Que faire |
|---|---|
| « Loading… » reste affiché, et la console dit « blocked by CORS policy ». | Démarrez la boutique avec `RCMS_API_CORS_ORIGINS=http://localhost:8250`. L'adresse doit être exactement la même — `http://127.0.0.1:8250` est une adresse différente. |
| « Page not found » pour une page que vous voyez dans l'administration. | C'est un brouillon, une page privée ou une page programmée. L'API ne montre que ce qu'un visiteur a le droit de voir. |
| Chaque requête répond par une page HTML. | L'application hôte n'a pas monté l'API. Voir [API JSON headless](api.md). |
| Un type de page n'affiche que son titre. | Ajoutez une fonction pour son `meta.type` dans `templates`. |

## Suite

- [Prévisualiser les brouillons sur votre propre frontend](shop-dev-headless-preview.md) — permettez aux éditeurs de voir un brouillon dans la vitrine avant sa mise en ligne.
- La liste complète des points d'accès et des paramètres : [API JSON headless](api.md).
