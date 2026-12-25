# Prévisualiser les brouillons sur votre propre frontend

**Objectif :** permettre aux éditeurs de voir un brouillon dans la vitrine headless — dans l'éditeur de page et dans un nouvel onglet — avant tout le monde.

**Pour qui :** les développeurs qui ont suivi [Une vitrine headless](shop-dev-headless.md). La dernière partie s'adresse aussi aux éditeurs.

**Durée :** environ 15 minutes.

Voici un chapitre pour les développeurs de [Construire une boutique de céramique, étape par étape](shop-overview.md). Le code se trouve dans `examples/ceramics_shop/headless/app.js`.

![L'éditeur de page avec un produit en brouillon à gauche et, à droite, la vitrine headless qui montre ce brouillon sous une barre jaune « Preview of a draft »](../img/shop/headless-preview-04.png)

## Le problème

La vitrine demande les pages à l'API, et l'API ne montre que ce qu'un visiteur a le droit de voir. Un brouillon n'y est pas : `/api/v2/pages/22/` répond `404`. C'est normal pour les visiteurs, mais un éditeur veut vérifier un nouveau produit **dans le vrai design** avant de le publier.

La réponse est un **jeton d'aperçu** : un court texte signé qui déverrouille une seule page en brouillon pendant une heure. L'administration crée le jeton ; la vitrine le renvoie à l'API.

Le CMS signe les jetons avec `RCMS_SECRET_KEY`. Sans elle, il crée une clé une seule fois et la garde dans `./var/.rustango_cms_signing.key` : l'aperçu marche donc sans configuration. En production, définissez `RCMS_SECRET_KEY` (ou partagez ce fichier entre les serveurs), pour que tous les serveurs signent de la même façon.

## Avant de commencer

- La vitrine du chapitre précédent tourne sur <http://localhost:8250>.
- Il y a un brouillon à regarder. Ce chapitre utilise un nouveau produit, **Dinner set for two**, enregistré comme **Brouillon** sous **Shop** avec un prix, un émail et une photo — comme vous avez ajouté des produits au [chapitre 7](shop-products.md).

## 1. Dire au CMS où se trouve votre frontend

Dans le menu de gauche, cliquez sur **Paramètres du site**. Trouvez la ligne **Aperçu découplé** (**Headless preview**) et cliquez sur **Configurer** (ou sur **Modifier**, si quelqu'un l'a déjà rempli).

![Paramètres du site : les lignes Brand, Headless preview et branding](../img/shop/headless-preview-01.png)

Dans **Frontend preview URL**, tapez l'adresse d'une page de votre frontend, avec trois variables :

```text
http://localhost:8250/?path={path}&id={id}&token={token}
```

| Variable | Devient |
|---|---|
| `{path}` | l'adresse de la page, par exemple `/shop/dinner-set-for-two` |
| `{id}` | le numéro de la page, par exemple `22` |
| `{token}` | le jeton d'aperçu |

Cliquez sur **Enregistrer**.

![Le réglage Headless preview avec l'adresse de la vitrine dans « Frontend preview URL »](../img/shop/headless-preview-02.png)

Le CMS encode en pourcentage ce qu'il insère. `{path}` garde ses `/` : il marche donc aussi dans la partie chemin d'une URL : `https://shop.example.com/preview{path}?token={token}`. Une adresse simple, sans variables, marche aussi — le CMS ajoute les trois comme paramètres de requête.

## 2. Lire le jeton dans la vitrine

Quand l'adresse contient `id` et `token`, la vitrine demande directement cette page et envoie le jeton :

```js
const previewId = params.get("id");
const previewToken = params.get("token");

function loadPage() {
  if (previewId && previewToken) {
    const token = encodeURIComponent(previewToken);
    return api(`/api/v2/pages/${previewId}/?preview_token=${token}`);
  }
  return api(`/api/v2/pages/find/?html_path=${encodeURIComponent(path)}`);
}
```

Elle affiche aussi une barre jaune, pour que personne ne prenne un brouillon pour la page en ligne :

```js
document.getElementById("preview-bar").hidden = !previewToken;
```

C'est tout. Le jeton est toute la permission : pas de connexion, pas de cookie, pas de réglage CORS supplémentaire.

## 3. Prévisualiser un brouillon

Ouvrez le brouillon dans l'éditeur. Deux nouveautés s'y trouvent maintenant.

**Aperçu sur le site.** Cliquez sur le bouton **⋮** en haut à droite, puis sur **Aperçu sur le site**. La vitrine s'ouvre dans un nouvel onglet, avec le brouillon.

![Le menu ⋮ de l'éditeur de page, avec « Ouvrir l'aperçu dans un nouvel onglet » et « Aperçu sur le site »](../img/shop/headless-preview-03.png)

**Votre frontend, à côté du formulaire.** Au-dessus de l'aperçu, il y a trois boutons : l'aperçu du CMS lui-même, le JSON de l'API, et un globe — **Votre frontend**. Cliquez sur le globe. L'aperçu montre maintenant la vitrine, avec le brouillon — l'image en haut de ce chapitre. Les boutons téléphone, tablette et ordinateur marchent ici aussi.

> **Enregistrez, puis rechargez.** Le CMS peut changer son propre aperçu pendant que vous tapez, mais pas une page qui vient d'une autre adresse. Cliquez sur **Enregistrer et continuer la modification**, puis sur le bouton avec la flèche ronde au-dessus de l'aperçu.

## 4. Quand une page se trouve à une autre adresse

`{path}` est l'adresse de la page **dans le CMS**. Votre frontend utilise peut-être d'autres adresses — par exemple `/products/dinner-set` au lieu de `/shop/dinner-set-for-two`. Ouvrez alors l'onglet **Référencement** de la page et remplissez **Route du frontend** sous **Aperçu découplé** :

![L'onglet Référencement : le champ Route du frontend avec /products/dinner-set](../img/shop/headless-preview-05.png)

| Route du frontend | Ce qui se passe |
|---|---|
| vide | `{path}` est l'adresse du CMS — le cas courant |
| `/products/dinner-set` | remplace `{path}` ; l'adresse et le jeton viennent toujours du réglage du site |
| `https://other.example.com/x?t={token}` | remplace l'adresse entière, pour une page affichée par une autre application — marche même sans réglage du site |

Une copie de la page ne reçoit pas la route du frontend : elle a sa propre adresse.

## Le jeton est-il sûr ?

- Il déverrouille **une seule** page. Un jeton créé pour la page 22 n'ouvre pas la page 20.
- Il cesse de fonctionner au bout d'**une heure**. L'éditeur en crée un nouveau à chaque chargement.
- Si une seule lettre est changée, l'API répond `404`, comme pour une page qui n'existe pas.
- Les pages privées restent privées : un jeton vous permet de lire un **brouillon**, pas une page que vous n'avez pas le droit de voir.

## Vérifier le résultat

- `/api/v2/pages/22/` sans jeton répond `404`.
- **⋮ → Aperçu sur le site** ouvre la vitrine avec le brouillon et la barre jaune.
- Le bouton du globe montre le brouillon à l'intérieur de l'éditeur.
- Changez le prix, cliquez sur **Enregistrer et continuer la modification**, puis sur la flèche ronde : le nouveau prix est dans la vitrine.

## En cas de problème

| Problème | Que faire |
|---|---|
| Il n'y a ni **Aperçu sur le site** ni bouton du globe. | Le réglage **Aperçu découplé** est vide et la page n'a pas de **Route du frontend** — faites l'étape 1. |
| La vitrine dit « Page not found » dans l'aperçu. | Le jeton a plus d'une heure — rouvrez l'éditeur pour en avoir un neuf. Ou la vitrine ne lit pas `id` et `token` (étape 2). Ou vous avez plusieurs serveurs avec des clés différentes — définissez la même `RCMS_SECRET_KEY` partout. |
| L'aperçu du globe reste blanc. | Votre frontend refuse d'être affiché dans un cadre (`X-Frame-Options` ou CSP `frame-ancestors`). Autorisez l'adresse de l'administration, ou utilisez **Aperçu sur le site**. |
| L'aperçu montre l'ancienne version. | Enregistrez d'abord, puis cliquez sur la flèche ronde au-dessus de l'aperçu. |

## Suite

- Retour à [la liste des chapitres](shop-overview.md).
- Tous les détails de l'API : [API JSON headless](api.md).
