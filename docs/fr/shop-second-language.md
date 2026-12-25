# Une deuxième langue

**Objectif :** afficher la boutique en français aussi : les pages, le menu, le texte sur la livraison et le formulaire de commande.

**Pour qui :** les propriétaires de boutique et les éditeurs. Aucune connaissance technique n'est nécessaire.

**Durée :** environ 30 minutes, plus le temps d'écrire les traductions.

Voici le chapitre 12 de [Construire une boutique de céramique, étape par étape](shop-overview.md).

## Avant de commencer

- Vous avez fait les chapitres [1](shop-brand.md) à [11](shop-seo.md).
- Vous avez les textes en français, ou vous pouvez les écrire. Le CMS ne traduit pas à votre place.

## Les mots que vous allez rencontrer

| Mot | Ce qu'il veut dire |
|---|---|
| **Langue** (locale) | Une langue de votre site, par exemple `en` (anglais) ou `fr` (français). |
| **Langue par défaut** | La langue dans laquelle vous écrivez les pages. Pour Clay & Kiln, c'est l'anglais. |
| **Original** (ou **canonique**) | Le texte dans la langue par défaut. |
| **Traduction** | Le même texte dans une autre langue. Si un champ n'a pas de traduction, les visiteurs voient l'original. |

## Comment ça marche

Vous écrivez chaque page une seule fois, en anglais. Pour le français, vous ne créez **pas** de nouvelles pages. Vous ouvrez la même page en **mode traduction** et vous tapez le texte français à côté du texte anglais.

- La boutique française se trouve aux adresses qui commencent par `/fr/` : `/fr/`, `/fr/shop/moon-jar`, …
- L'en-tête affiche des boutons **EN** et **FR**. Les visiteurs cliquent dessus pour changer de langue.
- Les photos, les prix et l'arborescence des pages sont les mêmes dans toutes les langues. Vous ne traduisez que les mots.

## Étapes

### 1. Ajouter le français

1. Dans le menu de gauche, ouvrez **Utilitaires → Langues**.
2. Cliquez sur **+ Ajouter une langue**.
3. **Code :** `fr`. **Nom affiché :** `Français` — écrivez-le comme l'écrivent les francophones, car les visiteurs le voient.
4. Laissez **Actif** coché. Ne cochez pas **Langue par défaut** : l'anglais reste la langue par défaut.
5. Cliquez sur **Créer une langue**.

![Le formulaire d'ajout d'une langue : code fr, nom affiché Français, Actif coché](../img/shop/lang-02.png)

La liste contient maintenant deux langues. Les boutons **EN / FR** apparaissent tout seuls dans l'en-tête de la boutique.

![La liste des langues : English (par défaut) et Français](../img/shop/lang-03.png)

### 2. Traduire la page d'accueil

1. Ouvrez **Pages** et cliquez sur **Home**.
2. En haut de l'éditeur, cliquez sur le bouton de langue (le globe, **en**) et choisissez **Français (fr)**.

![Le menu des langues dans l'éditeur de page : Français (fr) et English (en), canonique](../img/shop/lang-04.png)

L'éditeur passe en **mode traduction**. Chaque texte a deux colonnes : l'original anglais à gauche, un champ pour le français à droite.

3. Remplissez les **Champs principaux** :

| Champ | Français |
|---|---|
| **Titre** | `Accueil` |
| **Description SEO** | `Bols, vases et tasses faits main dans notre petit atelier. Chaque pièce est unique.` |

![Le mode traduction : l'avis en haut, puis le titre, le titre SEO et la description SEO, avec l'anglais à gauche et le français à droite](../img/shop/lang-05.png)

> **Titre SEO :** le texte gris dans un champ vide est ce que verront les visiteurs. Home n'a pas de titre SEO, la page utilise donc son titre, et le titre français est `Accueil`. Vous pouvez laisser ce champ vide.

4. Descendez jusqu'à **Contenu du corps** et traduisez les textes de la page :

| Champ | Français |
|---|---|
| **Big heading** | `Fait main, cuit avec soin` |
| **Text under the heading** | `Des bols, des vases et des tasses de notre petit atelier. Chaque pièce est unique.` |
| **Introduction → Heading** | `Un petit atelier au bord de la rivière` |
| **Introduction → Paragraph** | Votre paragraphe en français. |

L'aperçu, à droite, montre la page française pendant que vous tapez.

![Contenu du corps : les textes de la page d'accueil avec leur traduction française, et l'aperçu français à droite](../img/shop/lang-06.png)

5. Cliquez sur **Enregistrer les traductions**.

### 3. Traduire les produits

Faites de même pour chaque produit. Ouvrez **Moon jar**, choisissez **Français (fr)** et remplissez :

| Champ | Français |
|---|---|
| **Titre** | `Jarre lune` |
| **Titre SEO** | `Jarre lune — jarre en grès bleu faite main` |
| **Description** (sous **Champs → Corps**) | `Une jarre ronde à l’émail bleu laiteux, avec des taches violettes qui apparaissent dans le four. Chacune est différente.` |

La description est un texte mis en forme : son champ français a donc la même barre d'outils que le champ anglais.

![Moon jar en mode traduction : la description anglaise à gauche, la française à droite, et la page française du produit dans l'aperçu](../img/shop/lang-08.png)

> **Traduisez aussi le titre SEO.** C'est un champ à part. S'il reste vide, la page française utilise le titre SEO anglais, et l'onglet du navigateur affiche *Moon jar — handmade blue stoneware jar*.

Traduisez aussi la page **Shop** (titre `Boutique`). Son titre apparaît dans le fil d'Ariane de chaque produit.

### 4. Traduire le menu

1. Ouvrez **Navigation** et cliquez sur **Main menu**.
2. En haut à droite, cliquez sur **fr**.
3. Une carte **Traduire vers Français (fr)** apparaît sous le menu. Tapez un libellé français pour chaque élément :

| Original | Libellé (fr) |
|---|---|
| Shop | `Boutique` |
| Tea bowls | `Bols à thé` |
| Vases | `Vases` |

4. Cliquez sur **Enregistrer les traductions**.

![La carte de traduction du menu : Shop → Boutique, Tea bowls → Bols à thé, Vases → Vases](../img/shop/lang-07.png)

> **Les éléments sans libellé** utilisent le titre de la page. Si vous avez traduit le titre de la page, l'élément du menu est déjà en français.

### 5. Traduire le texte réutilisable

Le texte sur la livraison du [chapitre 9](shop-reusable-text.md) s'affiche sur chaque produit. Traduisez-le une seule fois :

1. Ouvrez **Bibliothèque** et cliquez sur **Shipping**.
2. En haut à droite, cliquez sur **fr**.
3. **Titre (fr) :** `Livraison`. **Corps (fr) :** le texte français. Gardez les marques `**…**` pour le texte en gras.
4. Cliquez sur **Enregistrer les traductions**.

![L'extrait Shipping en mode traduction : le titre et le corps anglais à gauche, les français à droite](../img/shop/lang-11.png)

Chaque page de produit en français affiche maintenant le texte français sur la livraison.

### 6. Traduire le formulaire de commande

1. Ouvrez **Formulaires** et cliquez sur **Order a piece**.
2. Dans le Form Builder, cliquez sur **Traduire** et choisissez **Français**.
3. Les textes sont regroupés : d'abord le **Formulaire** (le bouton et le message de remerciement), puis un groupe par champ. Remplissez le français :

| Texte | Français |
|---|---|
| Libellé du bouton d’envoi | `Envoyer ma commande` |
| Message de réussite | `Merci ! Nous avons bien reçu votre commande. …` |
| Your name | `Votre nom` |
| Email | `E-mail` — texte d'aide : `Nous y envoyons la confirmation de commande.` |
| Phone (optional) | `Téléphone (facultatif)` |
| Delivery address | `Adresse de livraison` |
| Message (optional) | `Message (facultatif)` |

4. Cliquez sur **Enregistrer les traductions**.

![L'écran de traduction du formulaire : le groupe Formulaire avec le libellé du bouton et le message de réussite, puis les champs Your name et Email](../img/shop/lang-12.png)

Vous ne traduisez que les mots. Les champs, leur ordre et les règles (par exemple, **obligatoire**) sont les mêmes dans toutes les langues. Les commandes des visiteurs francophones arrivent dans la même liste **Soumissions**.

### 7. Traduire les noms des catégories

Les noms des catégories (**Tea bowls**, **Jars**, …) apparaissent sur la page de la boutique et au-dessus du titre de chaque produit.

1. Ouvrez **Taxonomies → Catégories** et cliquez sur **Modifier** à côté de **Jars**.
2. En haut à droite, cliquez sur **fr**.
3. **Nom (fr) :** `Jarres`. Cliquez sur **Enregistrer les traductions**.

![La catégorie Jars en mode traduction : le nom anglais à gauche, Jarres à droite](../img/shop/lang-14.png)

Faites de même pour les autres : `Bols à thé`, `Vases`, `Bols`.

> **Les liens du menu marchent toujours.** Les sections de la page de la boutique ont des adresses formées à partir du **slug** de la catégorie (`/shop#cat-tea-bowls`), et le slug est le même dans toutes les langues.

### 8. Traduire les choix d'émail

L'émail est un champ de **sélection** du type de page **Product** ([chapitre 4](shop-product-type.md)). Ses options se traduisent donc sur le type de page, une seule fois pour tous les produits :

1. Ouvrez **Utilitaires → Types de page** et cliquez sur **Construire les champs** pour **Product**.
2. Cliquez sur **Traduire** et choisissez **Français**.

![Le constructeur de champs de Product avec le menu Traduire ouvert : Français](../img/shop/lang-17.png)

3. Tapez le libellé français de chaque émail :

| Option | Français |
|---|---|
| Celadon green | `Vert céladon` |
| Tenmoku brown | `Brun tenmoku` |
| Moon blue | `Bleu lune` |
| Satin white | `Blanc satiné` |

4. Cliquez sur **Enregistrer les traductions**.

![Les options d'émail du type Product : les libellés anglais à gauche, les français à droite](../img/shop/lang-15.png)

Les produits gardent l'émail que vous avez choisi ; seuls changent les mots que voient les visiteurs.

### 9. Traduire les textes propres à la boutique

Le slogan et le texte du pied de page viennent des paramètres **Brand** ([chapitre 1](shop-brand.md)). C'est là que vous les traduisez :

1. Ouvrez **Paramètres du site**. Sur la ligne **brand**, cliquez sur **Modifier** (le bouton s'appelait **Configurer** avant que vous ne remplissiez ces paramètres).
2. En haut à droite, cliquez sur **fr**.
3. Tapez en français **Tagline** (le slogan) et **Footer text** (le texte du pied de page). Laissez **Shop name** (le nom de la boutique) vide : le nom reste **Clay & Kiln** dans toutes les langues.
4. Cliquez sur **Enregistrer les traductions**.

![Les paramètres Brand en mode traduction : Shop name, Tagline et Footer text, l'anglais à gauche et le français à droite](../img/shop/lang-18.png)

## Vérifier le résultat

Ouvrez la boutique et cliquez sur **FR** dans l'en-tête.

- La page d'accueil est en français : le menu, le grand titre et l'introduction.

![La page d'accueil en français : Boutique, Bols à thé et Vases dans le menu, et le titre français sur la photo](../img/shop/lang-09.jpg)

- Ouvrez **Boutique**. Les noms des catégories, les noms des produits et les émaux sont en français.

![La page de la boutique en français : les catégories Bols à thé, Vases, Jarres et Bols, et des produits comme Bol à thé tenmoku — Brun tenmoku](../img/shop/lang-16.jpg)

- Ouvrez un produit. La catégorie, le titre, l'émail, la description et le texte sur la livraison sont en français.

![La page Moon jar en français : Jarres, Jarre lune, Émail : Bleu lune, la description française et l'encadré Livraison](../img/shop/lang-10.jpg)

- Descendez dans la page : le formulaire de commande est en français aussi.

![Le formulaire de commande en français : Votre nom, E-mail, Adresse de livraison et le bouton Envoyer ma commande](../img/shop/lang-13.jpg)

- Descendez tout en bas de la page d'accueil : les cartes et le pied de page sont en français aussi.

![Le bas de la page d'accueil en français : les cartes Boutique, À propos et Prix professionnels, et le texte français du pied de page](../img/shop/lang-19.jpg)

- Cliquez sur **EN** : tout est de nouveau en anglais.

## Les mots écrits dans les modèles

Quelques mots sont écrits dans les modèles de la boutique, et non tapés dans l'administration : **Émail / Glaze**, **Livraison / Shipping**, **Commander cette pièce / Order this piece**. La boutique d'exemple les a déjà en français. Sur votre propre site, demandez à votre développeur de les traduire (voir plus bas).

## En cas de problème

| Problème | Que faire |
|---|---|
| Il n'y a pas de boutons **EN / FR** dans l'en-tête. | Vérifiez que la langue est **Actif** dans **Langues**. Le modèle doit aussi afficher les boutons (voir plus bas). |
| Une page française affiche un texte en anglais. | Ce champ n'a pas de traduction. Ouvrez la page en mode traduction et remplissez-le. Un champ vide affiche toujours l'original. |
| J'ai cliqué sur **FR**, et maintenant les liens sans `/fr/` sont en français aussi. | C'est voulu : la boutique retient la langue du visiteur. Cliquez sur **EN** pour revenir à l'anglais. |
| J'ai modifié le texte anglais. Le texte français change-t-il aussi ? | Non. Les traductions ne changent jamais toutes seules. Mettez le texte français à jour quand vous modifiez l'anglais. |
| Je veux retirer une traduction. | Videz le champ et cliquez sur **Enregistrer les traductions**. La page affiche de nouveau l'original. |

## Pour les développeurs : la langue dans les modèles

**Les boutons EN / FR.** `language_switcher()` renvoie un élément par langue active, chacun avec `code`, `url` (cette page dans cette langue) et `is_current` :

```jinja
{% set langs = language_switcher() %}
{% if langs | length > 1 %}
<nav aria-label="Language">
    {% for l in langs %}
    <a href="{{ l.url }}" hreflang="{{ l.code }}"{% if l.is_current %} aria-current="true"{% endif %}>{{ l.code | upper }}</a>
    {% endfor %}
</nav>
{% endif %}
```

**Le contenu traduit ne demande aucun changement dans les modèles.** `page.title`, les champs du builder, les blocs de flux, `page.categories`, `menu()`, `cms_snippet()`, `site_setting()` et les formulaires renvoient déjà tous la langue du visiteur.

**Les champs à choix.** `builder.glaze` est la valeur stockée (`Moon blue`), identique dans toutes les langues. Affichez plutôt `builder_labels.glaze` : le libellé de l'option dans la langue du visiteur (`Bleu lune`). Dans une page de liste, chaque enfant a la même paire : `child.builder` et `child.builder_labels` (voir [Les traits d'aide](shop-dev-helper-traits.md)).

```jinja
<dd>{{ builder_labels.glaze | default(value=builder.glaze) }}</dd>
```

**Les mots de vos modèles.** `LANG` contient le code de la langue courante. La boutique n'a que quelques mots de ce genre, elle teste donc `LANG` directement (`examples/ceramics_shop/templates/product_page.html`) :

```jinja
<h2>{% if LANG == "fr" %}Commander cette pièce{% else %}Order this piece{% endif %}</h2>
```

Si vous avez plus de langues ou plus de mots, gardez-les dans un [paramètre du site](shop-dev-helper-traits.md) ou dans des éléments de la Bibliothèque, que les éditeurs peuvent traduire dans l'administration.

**`<html lang>`.** Utilisez `LANG` là aussi, pour que les navigateurs et les lecteurs d'écran connaissent la langue : `<html lang="{{ LANG | default(value="en") }}">`.

## Suite

[Chapitre 13 — Un espace membres](shop-members-area.md)
