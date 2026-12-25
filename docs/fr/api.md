# API JSON headless

L'API de lecture qu'utilise un frontend découplé : les pages, la **structure**
du site et les **menus de navigation** — localisés, et filtrés selon ce que
l'appelant a le droit de voir.

Tout ici est en `GET`, anonyme et en lecture seule. Montez-la à côté du
routeur public :

```rust
let app = cms_admin
    .merge(rustango_cms::rendition_route::router())
    .merge(rustango_cms::api::router_with(&rustango_cms::api::Cors::from_env()))
    .merge(public_pages);
```

`api::router()` est la même chose, sans CORS.

Déclarez-la **explicitement**, et avant le routeur public dans votre propre
ordre de lecture : le routeur public se termine par une route attrape-tout qui
affiche la page 404 du CMS. Un hôte qui oublie ce `merge` répond donc à chaque
requête `/api/v2/…` par du HTML.

## Authentifier un membre

La session d'un membre est un cookie `HttpOnly; SameSite=Lax`, et les cookies
Lax ne sont **pas envoyés avec les requêtes fetch intersites** — une SPA sur une
autre origine ne peut donc pas lire le contenu protégé avec le seul cookie,
quelle que soit la configuration CORS. Échangez plutôt des identifiants contre
un jeton :

```console
$ curl -X POST https://example.com/api/v2/auth/login \
       -H 'Content-Type: application/json' \
       -d '{"identifier":"reader@example.com","password":"…"}'
{ "token": "…", "token_type": "Bearer", "expires_in": 604800,
  "member": { "id": 7, "username": "reader", "email": "reader@example.com" } }
```

Envoyez ensuite `Authorization: Bearer <token>` à n'importe quel point d'accès
de lecture.

Le jeton n'est **pas un nouveau format d'identifiant** : c'est la même valeur
signée que celle du cookie. Il a donc la même expiration, le même rattachement
au locataire, et les mêmes règles qui mettent fin aux sessions : un mot de passe
changé, une déconnexion de tous les appareils, un compte désactivé. Seul le
transport diffère.

Un jeton invalide ou absent veut dire *anonyme*, jamais une erreur — ces points
d'accès servent les appelants anonymes par conception, et un jeton périmé ne
doit pas transformer une page publique en 401. Un mauvais mot de passe et un
compte inconnu renvoient exactement le même 401, car une différence permettrait
de découvrir quels comptes existent.

Les échecs de connexion comptent pour le même verrouillage par compte que les
formulaires de connexion de l'administration et des membres (par défaut, 5
échecs en une heure verrouillent le compte pendant 15 minutes). Tant qu'un
compte ou votre adresse est verrouillé, la connexion répond **429**
`rate_limited` avec un en-tête `Retry-After`, sans vérifier le mot de passe.

Ordre de priorité, quand il y en a plusieurs : le cookie de membre, puis le
jeton Bearer, puis la session d'administration.

## Entre origines différentes

**CORS est désactivé tant que vous ne l'activez pas.** L'activer rend chaque
point d'accès lisible par n'importe quelle page qu'un navigateur charge : cela
reste donc un geste explicite.

```sh
RCMS_API_CORS_ORIGINS=https://app.example.com,https://admin.example.com
```

Les origines listées peuvent appeler `POST /api/v2/auth/login` et envoyer un
jeton `Authorization: Bearer` ; c'est ainsi qu'une SPA sur une autre origine lit
le contenu protégé (voir [Authentifier un membre](#authentifier-un-membre) — le
cookie de session ne voyage pas avec les requêtes intersites). Elles reçoivent
aussi `Access-Control-Allow-Credentials`, pour un frontend sur un sous-domaine
voisin du même site, où le cookie voyage bien. La valeur littérale `*` accepte
n'importe quelle origine, **sans** identifiants — pour le développement
seulement. Non définie, ou vide, la variable ne produit ni en-têtes CORS ni
traitement des requêtes de contrôle préalable (preflight), ce que tous les
déploiements existants avaient déjà.

`ETag` et `Allow` sont nommés dans `Access-Control-Expose-Headers`. Les
navigateurs cachent à JavaScript tous les en-têtes de réponse, sauf une courte
liste autorisée. Sans cela, une SPA sur une autre origine ne pourrait donc pas
lire l'`ETag` qu'elle est censée renvoyer dans `If-None-Match` — les requêtes
conditionnelles seraient mort-nées, précisément pour les clients navigateur.

## Barre oblique finale

Les deux formes marchent : `/api/v2/pages` et `/api/v2/pages/` sont la même
route.

## Ce qui est public

| | Servi |
| --- | --- |
| Statut de la page | `published` **et** `archived`, selon les dates de la page : une page expirée disparaît à cet instant, une page dont l'heure de mise en ligne est passée est là, que le balayage de la planification ait déjà tourné ou non |
| Pages d'erreur | exclues de `children`, de l'arborescence, des menus et du plan du site ; listées par `pages/` comme toute page |
| Alias | listés sous leur propre URL, avec le titre actuel de la page source et ses traductions |
| Anciennes variantes de langue | exclues (sauf avec `?translation_of=`) |
| Pages à accès restreint | exclues, sauf si l'appelant a le droit de les voir |

Toutes les surfaces sont d'accord, et c'est voulu. `archived` est public
(`PageStatus::is_public`) : la page répond à son URL, apparaît dans le plan du
site et peut être liée depuis un menu — la cacher d'une liste décrirait donc un
site qui n'existe pas.

### Contrôle d'accès

**Chaque** point d'accès identifie l'appelant — une session de membre l'emporte
sur une session d'administration, comme dans le rendu public — et retire tout ce
qui est protégé par une restriction de connexion, de groupe ou de permission. Le
filtrage **tient compte des sous-arborescences** : protéger une page protège ses
descendantes, si bien qu'une section réservée aux membres ne révèle jamais les
titres ni les URL de ses pages enfants à un appelant anonyme.

Cela vaut aussi pour la liste à plat et ses filtres `?child_of=` /
`?descendant_of=` / `?ancestor_of=`, dont les points de départ sont cherchés
dans l'ensemble *visible* — un appelant ne peut pas s'appuyer sur une page qu'il
ne voit pas. `find/` répond de la même façon pour une page protégée et pour une
page qui n'existe pas, et la suggestion de recherche `did_you_mean` n'est
proposée que si le titre suggéré est celui d'une page que l'appelant a le droit
de voir.

Les images et les documents suivent la restriction de leur **collection**, comme
`/__media__/`, qui refuse de servir les octets. Lister un fichier dont la
collection est fermée publierait son titre, son nom de fichier et ses
dimensions, alors que le fichier lui-même est protégé.

---

## Paramètres de liste

Chaque liste de collection — pages, images, documents, extraits — accepte ces
paramètres, en plus de ses propres filtres décrits plus bas :

| Paramètre | Défaut | Notes |
| --- | --- | --- |
| `limit` | `20` | Ramené dans `1..=100`. Voir [Pagination](#pagination). |
| `offset` | `0` | Lignes à sauter. |
| `fields` | tous | Clés de premier niveau à garder, séparées par des virgules ; `id` et `meta` restent toujours. Un nom inconnu donne un `400`. Voir [Champs partiels](#champs-partiels). |
| `order` | selon le point d'accès | `title`, `-title`, `a,-b` ou `random`. Voir [Tri](#tri). |
| `search` | aucun | Recherche d'une sous-chaîne, sans tenir compte de la casse ; les champs lus sont indiqués pour chaque point d'accès. |
| `updated_since` | aucun | RFC 3339 ; voir [Interroger les changements](#interroger-les-changements). |

Une liste répond `{ "meta": { … }, "items": [ … ] }`, où `meta` est le bloc de
pagination décrit dans [Pagination](#pagination). Un détail répond un seul objet
de la même forme qu'un élément de liste (plus les ajouts notés ci-dessous) et
accepte aussi `?fields=`. Chaque liste est filtrée *avant* la pagination :
`total_count` ne compte donc que ce que cet appelant a le droit de voir.

## `GET /api/v2/pages/`

Les pages publiques (voir [Ce qui est public](#ce-qui-est-public)), moins tout
ce que cet appelant n'a pas le droit de voir.

| Paramètre | Notes |
| --- | --- |
| `type` | Nom du type de page, seul (`BlogPage`) ou avec le nom de son application (`blog.BlogPage`). Un type inconnu renvoie une liste vide. |
| `child_of` | Les enfants directs de la page N. |
| `descendant_of` | Toutes les descendantes de la page N, sans N. |
| `ancestor_of` | Toutes les ancêtres de la page N, sans N. |
| `translation_of` | Les anciennes copies par langue de la page N (les lignes `locale_variant_of`, exclues autrement). |
| `tag` | Les pages qui portent cette étiquette. |
| `id_in` | `3,9,14` — voir [Récupérer plusieurs pages à la fois](#récupérer-plusieurs-pages-à-la-fois). |
| `locale` | Un ancien filtre de lignes, **pas** un sélecteur de contenu — voir [Une remarque sur `?locale=`](#une-remarque-sur-locale). Utilisez `translation_of`, ou le `?locale=` du point d'accès de détail. |
| `search` | Titre, slug et chemin d'URL, plus les résultats du moteur de recherche configuré (Postgres FTS ou Elasticsearch). Les résultats du moteur viennent en premier, par pertinence, sauf si `order` est donné ; les promotions de recherche choisies par les éditeurs sont épinglées en tête. Une recherche sans résultat peut remplir `meta.did_you_mean`. |

Les filtres se combinent (ET). Les points de départ de `child_of` /
`descendant_of` / `ancestor_of` sont cherchés dans l'ensemble visible : un point
de départ protégé renvoie donc une liste vide, comme s'il n'existait pas. Ordre
par défaut : le `published_at` le plus récent d'abord, puis le titre. Champs de
tri : `title`, `slug`, `url_path`, `depth`, `sort_order`, `published_at`,
`updated_at`, `created_at`.

```json
{
  "meta": { "total_count": 1, "limit": 20, "offset": 0, "has_more": false },
  "items": [
    {
      "id": 3,
      "meta": { "type": "BlogPage", "detail_url": "/api/v2/pages/3/",
                "html_url": "/blog/hello", "slug": "hello", "depth": 3,
                "parent_id": 2, "alias_of": null,
                "first_published_at": "2026-01-02T15:04:05Z",
                "updated_at": "2026-01-03T09:00:00Z" },
      "title": "Hello", "url": "/blog/hello",
      "seo_title": "", "seo_description": "",
      "robots_index": true, "sitemap_priority": 0.5, "show_in_menus": true
    }
  ]
}
```

## `GET /api/v2/pages/{id}/`

L'élément de liste, plus :

| Clé | Présente quand |
| --- | --- |
| `extension` | Le `load_extension` du type de page renvoie des données. Une colonne StreamField est le tableau de blocs (`[{ "type", "id", "value" }, …]`), pas du texte JSON. |
| `builder` | Le type de page a un schéma de contenu défini dans l'interface. Valeurs seulement ; c'est le client qui affiche. |
| `routes` | Le type de page déclare des sous-URL : `[{ "name", "pattern" }]`. |
| `children` | Toujours — voir [`children` dans le détail d'une page](#children-dans-le-détail-dune-page). |
| `meta.locale` | Toujours — la langue dans laquelle le contenu a été construit. |

| Paramètre | Notes |
| --- | --- |
| `locale` | Sélecteur de contenu : applique les traductions de cette langue champ par champ, et revient au contenu canonique là où rien n'est traduit. |
| `fields` | Sélection partielle. |
| `preview_token` | Un jeton signé pour cet id déverrouille un brouillon — voir [Prévisualiser un brouillon](#prévisualiser-un-brouillon). |

Un brouillon et un id qui n'existe pas répondent tous deux `404`. Une page à
accès restreint répond `401`, `403` ou `password_required` — voir
[Erreurs](#erreurs). Un alias sert le contenu de sa page source sous son propre
id et sa propre URL. Les restrictions des deux pages s'appliquent, et tant que
la source n'est pas publique, l'alias répond `404`.

## `GET /api/v2/images/`

Les images de la médiathèque. Les fichiers d'une collection que l'appelant n'a
pas le droit de voir sont retirés.

| Paramètre | Notes |
| --- | --- |
| `collection` | Seulement les images de la collection N. |
| `search` | Titre, nom de fichier et texte alternatif. |

Ordre par défaut : le dernier fichier téléversé d'abord. Champs de tri :
`title`, `filename`, `size`, `uploaded_at`. `updated_since` se compare à
`uploaded_at`.

```json
{
  "id": 7,
  "meta": { "type": "cms.Image", "detail_url": "/api/v2/images/7/",
            "download_url_template": "/__media__/{filter_spec}/7?v=3f1a9c0e2b7d" },
  "renditions": { "thumbnail": "…", "medium": "…", "large": "…" },
  "title": "Docs diagram", "filename": "diagram.png", "alt_text": "…",
  "description": "", "mime": "image/png", "size": 48213,
  "width": 1600, "height": 900, "focal_point_x": null, "focal_point_y": null,
  "collection_id": null, "uploaded_at": "2026-01-01T09:00:00Z"
}
```

Les `renditions` sont des URL prêtes à l'emploi (`fill-100x100`, `width-800`,
`width-1600`), signées côté serveur quand la signature des rendus est activée.
`download_url_template` permet à un client de construire d'autres tailles en
remplaçant la spécification de filtre, mais il ne peut pas les signer.

## `GET /api/v2/images/{id}/`

Une image, de la même forme. L'id d'un fichier qui n'est pas une image et une
image d'une collection protégée répondent tous deux `404`.

## `GET /api/v2/documents/`

Toutes les lignes de médias qui ne sont pas des images. Même protection par
collection que pour les images.

| Paramètre | Notes |
| --- | --- |
| `collection` | Seulement les documents de la collection N. |
| `search` | Titre et nom de fichier. |

L'ordre et `updated_since` se comportent comme pour les images.

```json
{
  "id": 12,
  "meta": { "type": "cms.Document", "detail_url": "/api/v2/documents/12/",
            "storage_key": "…", "content_hash": "…" },
  "title": "Price list", "filename": "prices.pdf", "mime": "application/pdf",
  "size": 90112, "kind": "document", "collection_id": null,
  "uploaded_at": "2026-01-01T09:00:00Z"
}
```

## `GET /api/v2/documents/{id}/`

Un document, de la même forme. L'id d'une image et une collection protégée
répondent tous deux `404`.

## `GET /api/v2/snippets/`

Les extraits de la Bibliothèque. Les extraits n'ont ni état de publication ni
restriction d'accès : chaque extrait du locataire est donc listé, pour tous les
appelants.

| Paramètre | Notes |
| --- | --- |
| `type` | Seulement les extraits de ce nom de type de Bibliothèque. |
| `search` | Titre, slug, nom de type et contenu markdown. |

Ordre par défaut : la modification la plus récente d'abord. Champs de tri :
`title`, `slug`, `type_name` (ou `type`), `updated_at`, `created_at`.

```json
{
  "id": 4,
  "meta": { "type": "cms.Snippet", "type_name": "faq",
            "detail_url": "/api/v2/snippets/4/",
            "updated_at": "2026-01-01T09:00:00Z" },
  "type_name": "faq", "slug": "shipping", "title": "Shipping",
  "folder_path": "", "body_markdown": "…", "data": {}
}
```

## `GET /api/v2/snippets/{id}/`

Un extrait, de la même forme.

---

## `GET /api/v2/pages/tree/`

La hiérarchie des pages du site, déjà imbriquée.

| Paramètre | Défaut | Notes |
| --- | --- | --- |
| `root` | tout le site | Renvoie la sous-arborescence de cet id de page. La page elle-même est exclue ; ses enfants deviennent le premier niveau. |
| `depth` | `3` | Niveaux à parcourir. Limité à `10`. |
| `locale` | celle du locataire | Localise les titres avec `cms_translation`. |

```console
$ curl 'https://example.com/api/v2/pages/tree/?depth=2'
```

```json
{
  "meta": { "depth": 2, "root": null, "locale": "en", "total_count": 4, "truncated": false },
  "items": [
    {
      "id": 1,
      "title": "Home",
      "slug": "home",
      "url": "/",
      "depth": 1,
      "has_children": true,
      "detail_url": "/api/v2/pages/1/",
      "children": [
        { "id": 2, "title": "About", "slug": "about", "url": "/about",
          "depth": 2, "has_children": false,
          "detail_url": "/api/v2/pages/2/", "children": [] }
      ]
    }
  ]
}
```

Une page **alias** apparaît comme un nœud à part — c'est réellement une deuxième
URL — et porte en plus `"alias_of": <source id>`. Son titre vient de la page
source, car la ligne de l'alias garde une copie périmée, prise à la création, et
le moteur de rendu la remplace de la même façon.

`has_children` décrit la page, pas la réponse : un nœud coupé par `depth`
indique quand même `true`, et le client sait qu'il reste des choses à récupérer.

`?root=` renvoie **404** pour une page qui n'existe pas, qui n'est pas publique
ou qui est protégée pour cet appelant — vus de l'extérieur, les trois cas sont
volontairement impossibles à distinguer, pour que le paramètre ne serve pas à
chercher des pages cachées.

### Limites

Le `limit` des listes est un plafond de *lignes* et n'a pas de sens pour une
arborescence. Ce point d'accès a donc ses propres limites : `depth` vaut 3 par
défaut et ne dépasse pas 10, et la réponse est plafonnée à **5000 nœuds**.
Au-delà, l'arborescence est tronquée en profondeur d'abord, `meta.truncated`
vaut `true` et `meta.dropped_count` dit combien de nœuds le plafond a retirés —
la forme reste valide.

### Coût

Une seule requête `ORDER BY path` (déjà l'ordre préfixe de l'arborescence, et
`path` est indexé), répartie par parent en mémoire. Le nombre de requêtes
n'augmente pas avec le nombre de nœuds. L'API ne cherche volontairement **pas**
par `parent_id` : `cms_page` n'a pas d'index sur cette colonne, donc une
recherche par parent serait un N+1 *et* un parcours complet par nœud.

---

## `children` dans le détail d'une page

`GET /api/v2/pages/{id}/` inclut maintenant les enfants **directs** de la page :
un client peut donc descendre depuis n'importe quelle page sans récupérer
d'abord l'arborescence.

```json
"children": [
  { "id": 3, "title": "Docs", "slug": "docs", "url": "/docs",
    "has_children": true, "detail_url": "/api/v2/pages/3/" }
]
```

Un niveau, une requête — les enfants et les petits-enfants sont récupérés
ensemble et découpés par `depth`, donc `has_children` ne coûte rien de plus. Une
page sans enfants renvoie `"children": []` au lieu d'omettre la clé. Plafonné à
**100** ; utilisez `/api/v2/pages/?child_of=`, qui est paginé, quand il vous
faut l'ensemble complet.

---

## `GET /api/v2/menus/`

```json
{
  "meta": { "total_count": 1, "limit": 20, "offset": 0,
            "has_more": false, "locale": "en" },
  "items": [
    { "slug": "main", "name": "Main navigation", "detail_url": "/api/v2/menus/main/" }
  ]
}
```

Paginé comme toutes les autres listes (`?limit=`, `?offset=`). `detail_url` est
encodé en pourcentage : un slug qui contient un `/` donne donc quand même une
URL que la route reconnaît.

## `GET /api/v2/menus/{slug}/`

| Paramètre | Notes |
| --- | --- |
| `locale` | Libellés localisés (voir plus bas). |
| `current` | Id de la page affichée — marque l'élément actif et le chemin qui y mène. |

```console
$ curl 'https://example.com/api/v2/menus/main/?locale=fr&current=4'
```

```json
{
  "meta": { "slug": "main", "name": "Main navigation", "locale": "fr",
            "current": 4, "total_count": 3 },
  "items": [
    {
      "id": 2, "label": "Documentation", "url": "/docs", "is_page": true,
      "page_id": 3, "open_in_new_tab": false,
      "is_active": false, "in_active_trail": true,
      "children": [
        { "id": 3, "label": "Introduction", "url": "/docs/intro", "is_page": true,
          "page_id": 4, "open_in_new_tab": false,
          "is_active": true, "in_active_trail": false, "children": [] }
      ]
    }
  ]
}
```

`meta.total_count` couvre toute l'imbrication, pas seulement le premier niveau.

Un élément dont la page cible est dépubliée ou protégée est **retiré**, avec tout
sous-menu dont il est le parent — pas de liens morts, et aucun titre révélé.

### Marquer l'élément actif

- `is_active` — cet élément pointe vers `?current=`.
- `in_active_trail` — cet élément pointe vers une **ancêtre** de la page courante
  (un test de préfixe sur `path`, qui ne coûte donc aucune requête), *ou* il est
  le parent d'une sous-arborescence qui contient l'élément actif. C'est ce second
  cas qui met en évidence une section de premier niveau dont l'entrée est un
  simple libellé de groupe ou un lien externe.

Un `?current=` introuvable est traité comme un indice, pas comme une erreur :
rien n'est marqué et le menu renvoie quand même 200. Un lien périmé ne doit pas
faire tomber une barre de navigation.

### Libellés localisés

Deux choses différentes avaient besoin d'une traduction, et les deux en ont une
maintenant :

1. **Un libellé saisi** — stocké dans `cms_menu_item_translation`, avec la clé
   `(item_id, locale_id, field_path)`, exactement comme `cms_translation` pour
   les pages et `cms_snippet_translation` pour les extraits. Il se modifie dans
   **Navigation → *menu* → *langue*** dans l'administration. Les champs
   traduisibles sont `label` et `external_url` (un lien sortant par langue est un
   vrai besoin éditorial — un site par pays, un PDF traduit).
2. **Un libellé vide**, qui revient au titre de la page cible. Ce repli lit
   maintenant le titre de la page dans `cms_translation` : un élément sans
   libellé dans un menu français n'affiche donc plus un titre de page anglais.

Ordre de résolution pour un élément qui pointe vers une page :

```text
traduction du libellé  →  libellé saisi  →  traduction du titre de la page  →  titre de la page
```

Un libellé saisi sans traduction reste canonique ; il ne passe **pas** au titre
de la page, car cela changerait sans prévenir ce que dit l'élément.

Laissez une traduction vide pour la supprimer et revenir au repli. Un menu
traduit en partie se dégrade élément par élément au lieu de devenir vide.

Les id des éléments de menu sont **stables quand on enregistre le menu** — le
constructeur modifie les lignes sur place au lieu de les supprimer et de les
réinsérer. C'est ce qui permet aux traductions de survivre à un changement
d'ordre.

---

## Prévisualiser un brouillon

Un brouillon est invisible pour l'API — `/api/v2/pages/{id}/` répond 404 — sauf
si la requête porte un `?preview_token=` signé. Les jetons sont limités à une
page et expirent au bout d'une heure. Ils sont signés avec `RCMS_SECRET_KEY`
ou — si elle n'est pas définie — avec une clé que le CMS génère une seule fois
dans `./var/.rustango_cms_signing.key`. Plusieurs serveurs doivent partager l'une
des deux.

Pour un site affiché par le CMS, le volet d'aperçu de l'administration s'en
charge. Pour un **frontend découplé**, indiquez son adresse au locataire dans
**Paramètres du site → Aperçu découplé** (**Headless preview** ; un exemple pas
à pas avec la boutique :
[Prévisualiser les brouillons sur votre propre frontend](shop-dev-headless-preview.md)) :

```text
https://app.example.com/api/preview?token={token}&path={path}
```

`{token}`, `{path}` et `{id}` sont remplacés et encodés en pourcentage —
`{path}` garde ses séparateurs `/`, et marche donc aussi bien dans le chemin que
dans une valeur de paramètre. Une URL simple, sans variables, les reçoit à la
fin comme paramètres de requête : `https://app.example.com/preview` marche donc
aussi.

### Quand une page ne suit pas le modèle

`{path}` est le `url_path` du CMS lui-même, ce qui suppose que votre frontend
reproduit la structure d'URL du CMS. Beaucoup ne le font pas. Chaque page a un
champ **Route du frontend** (onglet Référencement) qui le remplace :

| Valeur | Effet |
| --- | --- |
| *vide* | utilise le chemin CMS de la page — le cas courant |
| `/product/ai-engine` | remplace `{path}` ; l'hôte et le jeton viennent toujours du modèle global du site |
| `https://other.example.com/x?t={token}` | remplace entièrement le modèle, pour une page affichée par une autre application — marche même si aucun frontend n'est configuré pour le site |

Une valeur sans schéma (`//host/x`) compte comme un *chemin*, pas comme une URL :
c'est bien plus souvent une faute de frappe qu'une URL relative au protocole
voulue, et la traiter comme absolue ferait disparaître sans prévenir l'hôte
configuré.

Cette valeur n'est pas copiée quand une page est clonée ou reçoit un alias — une
copie a son propre chemin CMS, et hériter de la route du frontend de l'original
ferait pointer deux pages vers un même endroit.

L'éditeur de page gagne alors deux choses : une action **Aperçu sur le site**,
qui ouvre votre frontend dans un nouvel onglet, et une troisième surface dans le
volet d'aperçu (à côté de *HTML rendu* et de *Réponse de l'API (JSON)*), qui
l'intègre juste à côté des champs. Les boutons de taille d'écran le pilotent :
un site découplé peut donc être vérifié à 375/768/1280 comme n'importe quel
autre.

Ce volet ne peut pas se mettre à jour en direct pendant que vous tapez — c'est
une autre origine, et le CMS ne peut pas exécuter de script dans le cadre.
Enregistrez, puis rechargez-le. Un frontend qui refuse d'être affiché dans un
cadre (`X-Frame-Options`, CSP `frame-ancestors`) reste blanc ; la barre a un
bouton d'ouverture dans un nouvel onglet pour ce cas.

Dans les deux cas, votre frontend lit le jeton et appelle :

```
GET /api/v2/pages/{id}/?preview_token=<token>
```

Aucune session, aucun cookie, aucun identifiant CORS n'est nécessaire — le jeton
est toute l'autorisation, et c'est pourquoi il a une vie courte et se limite à
une page. Un jeton créé pour une page n'en déverrouille pas une autre, et une
signature modifiée ne se distingue pas de l'absence de jeton.

Les restrictions d'accès s'appliquent toujours par-dessus : un jeton vous permet
de lire un *brouillon*, pas une page qui vous serait interdite autrement.

## Résoudre une URL

`GET /api/v2/pages/find/?html_path=/features` répond **302** avec l'URL de détail
de la page dans `Location`. Un client qui laisse `fetch` suivre les redirections
transforme donc une route du navigateur en page complète en une seule étape.

Tous les autres paramètres que vous envoyez sont transmis à ce `Location` :
`find/?html_path=/features&locale=fr` arrive sur `/api/v2/pages/2/?locale=fr`, et
vous recevez le français dans la même étape. `html_path` lui-même est consommé
et n'est pas transmis.

Un chemin sans page publique — et un chemin dont vous n'avez pas le droit de voir
la page — répondent tous deux `404 page not found`. Les deux cas sont
volontairement impossibles à distinguer : un 404 ne prouve donc pas qu'une page
n'existe pas.

## Erreurs

Chaque échec est en JSON, avec un code stable :

```json
{ "error": { "code": "not_found", "message": "page not found" } }
```

Décidez d'après `code` et le statut HTTP ; `message` est destiné aux humains et
peut être reformulé. Les codes sont `not_found`, `bad_request`,
`unauthenticated`, `forbidden`, `password_required`, `method_not_allowed`,
`rate_limited`, `unavailable` et `internal_error`.

*Chaque* échec veut vraiment dire tous — y compris le **405** que vous recevez
pour un verbe d'écriture, puisque l'API est en lecture seule. Son en-tête `Allow`
nomme les méthodes que ce chemin accepte, et le corps a la même enveloppe que
toute autre erreur : un client qui lit les échecs en JSON n'a donc pas besoin
d'un cas particulier.

Une page protégée répond **401** (connectez-vous et réessayez) ou **403**
(connecté, mais toujours pas autorisé) au lieu de rediriger vers la connexion des
membres. Les routes des pages HTML redirigent toujours — seuls les chemins
`/api/v2/` renvoient un statut, car un `fetch()` suit une redirection et
donnerait sinon au client une page de connexion avec le statut 200.

## Mise en cache

Chaque réponse porte un `ETag` faible calculé sur le corps et
`Cache-Control: private, no-cache`, plus `Vary: Cookie` — le corps dépend de la
session de l'appelant, donc un cache partagé ne doit pas le réutiliser d'un
visiteur à l'autre.

Renvoyez l'étiquette pour éviter le transfert :

```console
$ curl -H 'If-None-Match: W/"3f1a…-812"' https://example.com/api/v2/menus/main/
HTTP/1.1 304 Not Modified
```

Le gestionnaire s'exécute quand même ; cela économise de la bande passante, pas
du travail de base de données. Les réponses d'erreur ne portent pas d'`ETag`.

## Pagination

Le `meta` d'une liste porte des curseurs, pour que le client n'ait pas à les
calculer :

```json
"meta": { "total_count": 213, "limit": 20, "offset": 20,
          "has_more": true, "next_offset": 40, "previous_offset": 0 }
```

Des décalages plutôt que des URL, car le serveur est souvent derrière un proxy et
ne peut pas reconstruire de façon fiable sa propre adresse publique — un mauvais
lien est pire que pas de lien. `next_offset` et `previous_offset` sont omis aux
extrémités de la plage.

## Récupérer plusieurs pages à la fois

`?id_in=3,9,14` sur `/api/v2/pages/`. Un menu résolu vous donne `page_id` pour
chaque nœud et rien d'autre : sans ce paramètre, compléter une barre de
navigation demande donc une requête par élément. Les id inconnus ou non publics
sont simplement absents du résultat, sans erreur : un id périmé coûte une ligne
manquante, pas tout le lot. Limité par `?limit=` comme toute liste.

En revanche, un segment qui n'est pas un entier *donne* bien un `400` —
`?id_in=3,abc` signale un bug du client, pas une ligne périmée, et renvoyer sans
rien dire deux des trois pages demandées se lirait comme « cette page a été
supprimée ».

## `GET /api/v2/openapi.json`

L'API se décrit elle-même. Générez un client typé au lieu d'en écrire un à la
main :

```sh
npx openapi-typescript https://example.com/api/v2/openapi.json -o api.d.ts
```

La **liste des routes ne peut pas dériver** : elle vient de la même constante que
celle qui sert à construire le routeur, et un test échoue si un chemin est servi
mais non documenté, ou documenté mais disparu. Les *schémas* de réponse sont
tenus à la main — les gestionnaires construisent leurs corps à partir de JSON
écrit sur place, il n'y a donc aucune struct dont les dériver. Considérez-les
comme exacts, mais pas garantis par le compilateur.

## `GET /api/v2/search/`

Un seul champ de recherche, tous les types de contenu. Avec quatre points d'accès
`?search=` séparés, un client lançait quatre requêtes et les fusionnait à la main
— sans aucun score dans les réponses pour les classer.

| Paramètre | Notes |
| --- | --- |
| `q` | Le texte cherché. Obligatoire ; vide, il donne un `400`, car répondre « tout » serait la pire supposition possible. |
| `type` | `page,image,document,snippet` — n'importe quel sous-ensemble. Un nom inconnu donne un `400`, pour qu'une faute de frappe ne ressemble pas à « aucun résultat ». |
| `limit` / `offset` | Paginé comme toutes les autres listes. |

```json
{
  "meta": { "q": "docs", "types": ["page","image","document","snippet"],
            "total_count": 4, "limit": 20, "offset": 0, "has_more": false },
  "items": [
    { "type": "page", "id": 3, "title": "Docs", "url": "/docs",
      "detail_url": "/api/v2/pages/3/", "score": 1.0 },
    { "type": "image", "id": 7, "title": "Docs diagram", "url": null,
      "detail_url": "/api/v2/images/7/", "score": 0.8 }
  ]
}
```

`score` vaut `0.0..=1.0` et veut dire la même chose pour chaque type — titre
exact, puis préfixe, puis sous-chaîne, puis un champ secondaire (slug, nom de
fichier, contenu). Il est volontairement simple, car le but est que les résultats
soient *comparables d'un type à l'autre* ; une pertinence propre à chaque type,
que personne ne peut rapprocher des autres, c'est ce que le client avait déjà.

Les pages passent par le moteur de recherche configuré : Postgres FTS ou
Elasticsearch s'applique donc quand un locataire en a un — de même que les
promotions de recherche des éditeurs, qu'aucun client de l'API ne pouvait voir
avant.

Tient compte du visiteur, comme tout le reste : les pages protégées et les
fichiers des collections fermées sont retirés avant le classement. La recherche
ne peut donc pas servir à énumérer ce que l'appelant n'a pas le droit de lire.

## Interroger les changements

`?updated_since=2026-01-02T15:04:05Z` sur n'importe quelle liste ne renvoie que
les lignes modifiées à cet instant ou après ; enregistrer la traduction d'une page
modifie la page. RFC 3339 ; une valeur illisible donne
un `400` plutôt qu'un résultat complet silencieux, car l'ignorer ferait croire au
client que rien n'a changé depuis une date que le serveur n'a jamais appliquée.

Combinez-le avec l'`ETag` ci-dessus : revalidez à peu de frais et, quand quelque
chose a changé, demandez seulement la différence.

### `GET /api/v2/changes/`

`?updated_since=` réduit une collection, mais un client devait encore interroger
les cinq pour savoir si l'une d'elles avait bougé. Voici la vérification à bas
coût :

```json
{
  "meta": { "checked_at": "2026-01-02T15:04:05+00:00", "usage": "..." },
  "collections": {
    "pages":     { "count": 213, "latest": "2026-01-02T14:00:00+00:00" },
    "images":    { "count": 2,   "latest": "2026-01-01T09:00:00+00:00" },
    "documents": { "count": 2,   "latest": "2026-01-01T09:00:00+00:00" },
    "snippets":  { "count": 2,   "latest": "2026-01-01T09:00:00+00:00" },
    "menus":     { "count": 12,  "latest": null }
  }
}
```

Gardez la réponse ; ne récupérez de nouveau que les collections dont l'entrée a
bougé, en passant le `latest` que vous aviez comme `?updated_since=`.

**Pourquoi `count` en plus de `latest` :** une suppression ne fait avancer aucune
date. Sans le nombre, un client qui a mis une page en cache la servirait pour
toujours après sa suppression par un éditeur. À deux, ils détectent les ajouts,
les modifications et les suppressions.

Ce n'est **pas** un flux poussé — il n'y a ni SSE ni WebSocket, et le client
choisit toujours son rythme. Et ce n'est pas gratuit : les nombres reflètent ce
que *cet* appelant a le droit de voir, avec les mêmes filtres de visibilité que
les listes. À peu près le coût d'une requête de liste, qui en remplace cinq.

## Champs partiels

`?fields=title,seo_title` marche sur chaque liste **et** sur chaque point d'accès
de détail — pages, images, documents et extraits. `id` et `meta` sont toujours
gardés. Dans le détail d'une page, c'est le moyen de ne pas charger `extension`,
`builder` et tout le tableau `children` quand vous vouliez seulement un titre.

Sur une liste, un nom qu'elle ne sert pas donne un `400` qui énumère ceux qu'elle
sert, plutôt que des éléments réduits sans prévenir à `{"id": …, "meta": …}`. Un
point d'accès de détail ignore les noms qu'il ne sert pas.

## Tri

`?order=title`, `?order=-updated_at`, `?order=title,-created_at` ou
`?order=random`. Les champs acceptés varient selon la collection — les pages se
trient par `title`, `slug`, `url_path`, `depth`, `sort_order`, `published_at`,
`updated_at` et `created_at` ; les médias par `title`, `filename`, `size` et
`uploaded_at`.

Un champ non reconnu donne un `400` qui le nomme, pour la même raison que
`/search/?type=bogus` : une faute de frappe qui renvoie sans prévenir des lignes
dans un autre ordre ne se distingue pas d'un tri que le serveur a respecté.

`random` ne peut pas être combiné avec `?offset=` — un nouveau mélange dont on
saute des lignes n'est pas une deuxième page, la combinaison est donc refusée.

## `GET /api/v2/locales/`

```json
{ "meta": { "total_count": 2, "default": "en" },
  "items": [ { "code": "en", "name": "English", "is_default": true },
             { "code": "fr", "name": "Français", "is_default": false } ] }
```

Les langues inactives sont omises. Ce point d'accès existe parce que `?locale=`
revient *sans prévenir* à la langue par défaut du locataire pour un code non
reconnu — sans moyen d'énumérer les vraies langues, un client ne peut pas
distinguer une faute de frappe d'une langue. `/api/v2/pages/{id}/` renvoie dans
`meta.locale` la langue réellement utilisée : le repli est donc aussi détectable
après coup.

## Paramètres vides

Une **valeur vide veut dire « non précisé »** pour chaque paramètre facultatif,
sur tous les points d'accès : `?root=&depth=&locale=` revient exactement à n'en
envoyer aucun. C'est ce que produit un client qui construit une URL à partir d'un
modèle quand les valeurs ne sont pas définies : c'est donc une requête ordinaire,
pas une erreur.

Une valeur non vide illisible reste un `400` — `?depth=abc` est un vrai bug du
client, et revenir discrètement à la valeur par défaut le cacherait.

## Une remarque sur `?locale=`

`?locale=` veut dire « donne-moi le contenu de cette langue » partout dans ce
document, et revient à la langue par défaut du locataire pour un code inconnu ou
inactif. `meta.locale` renvoie ce qui a réellement été utilisé : un client peut
donc savoir si son code a été respecté.

La seule exception est **`?locale=` sur la liste à plat `GET /api/v2/pages/`** :
c'est un ancien *filtre de lignes* sur la colonne obsolète `locale_variant_of`,
avec un sens entièrement différent. Ce n'est pas le même paramètre.
