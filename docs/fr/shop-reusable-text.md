# Du texte réutilisable : écrivez-le une fois, affichez-le partout

**Objectif :** écrire une seule fois les informations de livraison, les afficher sur la page « About us » (à propos) et sur la page de chaque produit, et les modifier à un seul endroit.

**Pour qui :** les propriétaires de boutique et les éditeurs. Aucune connaissance technique n'est nécessaire. Un court conseil, à la fin, s'adresse aux développeurs.

**Durée :** environ 10 minutes.

Voici le chapitre 9 de [Construire une boutique de céramique, étape par étape](shop-overview.md).

![La page « About us » : une photo de mains sur un tour de potier, une courte histoire et les informations de livraison dans un encadré blanc](../img/shop/reuse-07.jpg)

## Avant de commencer

- Vous avez fait les chapitres [1](shop-brand.md) à [8](shop-menu.md).
- Vous voyez **Bibliothèque** dans le menu de gauche. Si ce n'est pas le cas, adressez-vous à la personne qui gère votre site.

## Pourquoi du texte réutilisable ?

Certains textes sont les mêmes sur beaucoup de pages : la livraison, les conseils d'entretien, les horaires d'ouverture. Si vous les copiez dans chaque page, vous devez aussi modifier chaque page au moindre changement, et il est facile d'en oublier une.

Dans la **Bibliothèque**, vous écrivez le texte une seule fois. Les pages vont le chercher là. Quand vous le modifiez dans la Bibliothèque, toutes les pages changent en même temps.

## Les mots que vous allez rencontrer

| Mot | Ce qu'il veut dire |
|---|---|
| **Bibliothèque** | L'endroit de l'administration réservé aux contenus qui ne sont pas des pages et qui peuvent servir sur plusieurs pages. |
| **Extrait** (ou **élément de bibliothèque**) | Un contenu réutilisable de la Bibliothèque, par exemple « Shipping » (livraison). |
| **Type** | La sorte d'extrait. La boutique a le type **Information** : un titre et un texte. |
| **Slug** | Le nom interne d'un extrait, par exemple `shipping`. Uniquement des lettres minuscules et `-`. |
| **Bloc Snippet** | Le bloc que vous ajoutez à une page pour afficher un extrait. |

## Étapes

### 1. Ouvrir la Bibliothèque

Dans le menu de gauche, cliquez sur **Bibliothèque**. Vous voyez les types d'extraits de votre site. La boutique en a un : **Information**, avec **0** extrait.

![L'écran Bibliothèque avec le type « Information » et 0 extrait](../img/shop/reuse-01.png)

Cliquez sur **Gérer** sur la ligne **Information**, puis sur **+ New Information** en haut à droite.

### 2. Écrire le texte sur la livraison

Remplissez le formulaire :

| Champ | Ce qu'il faut taper |
|---|---|
| **Type** | gardez **Information** |
| **Slug** | `shipping` |
| **Titre** | `Shipping` — vous seul le voyez, dans l'administration |
| **Dossier** | laissez vide |
| **Corps** | le texte que les visiteurs verront (exemple ci-dessous) |

Pour la boutique d'exemple, le corps est :

```text
**Free shipping** in the EU on orders over €80.

We wrap every piece by hand in recycled paper. Orders leave the studio within one week, and you get a tracking link by email.
```

![Le formulaire du nouvel extrait : type Information, slug « shipping », titre « Shipping » et le texte sur la livraison](../img/shop/reuse-02.png)

> **Astuce :** le corps utilise Markdown. Deux étoiles donnent du **texte en gras** : `**Free shipping**`. Une ligne vide commence un nouveau paragraphe.

Cliquez sur **Créer un extrait**. Un message vert indique **Extrait « Shipping » créé.**

![La Bibliothèque avec le message vert qui confirme la création de l'extrait Shipping, et 1 extrait Information](../img/shop/reuse-03.png)

### 3. Ajouter un deuxième extrait

Cliquez de nouveau sur **+ New Information** et ajoutez les conseils d'entretien :

- **Slug :** `care`
- **Titre :** `Care for your pieces`
- **Corps :** `All our pieces are safe for food and for the dishwasher. Glazed stoneware can go in the microwave, too.` puis, dans un deuxième paragraphe, `To keep the glaze bright for many years, wash by hand with a soft cloth.`

**Bibliothèque → Information** montre maintenant les deux extraits.

![La liste Information avec deux extraits : Shipping (shipping) et Care for your pieces (care)](../img/shop/reuse-04.png)

### 4. Créer la page « About us »

1. Dans le menu de gauche, cliquez sur **Pages**. Sur la ligne de **Home**, cliquez sur **⋮**, puis sur **+ Page enfant**.
2. Repérez **Content page** et cliquez sur **Utiliser ce type**.
3. Dans **Titre**, tapez `About us`. Le slug se remplit tout seul : `about-us`.
4. Dans **Statut**, choisissez **Publié**, puis cliquez sur **Créer et continuer la modification**.
5. Sous **Photo**, cliquez sur **Choisir une image…**, choisissez **potter-hands** et cliquez sur **Choose**.

### 5. Écrire l'histoire

Sous **Corps**, cliquez sur **+ Ajouter un bloc** :

1. Choisissez **Heading** (titre). Texte : `Two potters, one kiln`. Niveau : **H2**.
2. Cliquez de nouveau sur **+ Ajouter un bloc** et choisissez **Paragraph** (paragraphe). Écrivez quelques phrases sur l'atelier, par exemple : `We are Mia and Tom. We met at a pottery class ten years ago, and we have made pots together ever since. Our studio is an old boathouse by the river, with one wheel, one kiln and a big table for glazing.`

L'aperçu, à droite, montre la photo, le titre et le texte.

![L'éditeur de About us avec un bloc Heading, un bloc Paragraph et un nouveau bloc Snippet. L'aperçu montre la photo, le titre et le paragraphe](../img/shop/reuse-05.png)

### 6. Ajouter l'extrait sur la livraison

1. Cliquez sur **+ Ajouter un bloc** et choisissez **Snippet** (« Pick a reusable snippet from the library »).
2. Dans le nouveau bloc, cliquez sur **Choisir un extrait…**. Une fenêtre liste vos extraits.
3. Cliquez sur **Shipping**.

![La fenêtre de choix d'un extrait, avec Care for your pieces et Shipping](../img/shop/reuse-06.png)

> **Astuce :** si vous avez beaucoup d'extraits, tapez quelques lettres dans **Filter…** pour en trouver un rapidement.

Cliquez sur **Enregistrer**, en haut.

## Vérifier le résultat

Ouvrez la page `/about-us` de votre site. Sous l'histoire, le texte sur la livraison est dans un encadré blanc.

![La page About us avec la photo, l'histoire et l'encadré de livraison](../img/shop/reuse-07.jpg)

Regardez aussi le pied de page : **About us** y figure à côté de **Shop**. Le pied de page liste tout seul toutes les pages publiées sous la page d'accueil (voir [Afficher les menus et les paramètres dans les modèles](shop-dev-templates.md)).

## Modifiez une fois, toutes les pages suivent

Le seuil de la livraison gratuite passe de 80 € à 60 €. Vous le changez à **un seul** endroit :

1. Allez dans **Bibliothèque → Information** et cliquez sur **Modifier** sur la ligne **Shipping**.
2. Dans **Corps**, remplacez `€80` par `€60`.
3. Cliquez sur **Enregistrer les modifications**.

![Le formulaire de modification de l'extrait Shipping, avec « orders over €60 » dans le corps](../img/shop/reuse-08.png)

Ouvrez maintenant la page About us, puis la page d'un produit. Les deux affichent **€60**. Dans la boutique d'exemple, la page de chaque produit montre le même encadré de livraison sous la description.

![La page du produit Moon jar avec l'encadré de livraison : « Free shipping in the EU on orders over €60 »](../img/shop/reuse-09.jpg)

## En cas de problème

| Problème | Que faire |
|---|---|
| Il n'y a pas de bloc **Snippet** dans la liste. | Le type de page ne l'autorise pas. Le type **Content page** l'autorise ; d'autres peut-être pas. Demandez à un développeur d'autoriser `snippet_chooser` dans le type. |
| **Choisir un extrait…** affiche une liste vide. | Vous n'avez pas encore d'extrait. Créez-en d'abord un dans la **Bibliothèque** (étapes 1 et 2). |
| La page affiche l'ancien texte. | Vérifiez que vous avez cliqué sur **Enregistrer les modifications** dans la Bibliothèque. Puis rechargez la page. |
| Vous avez supprimé un extrait par erreur. | Ses blocs Snippet n'ont plus rien à afficher. Recréez-le avec le même slug, puis choisissez-le de nouveau dans chaque bloc Snippet. |

## Pour les développeurs : afficher un extrait depuis un modèle

Les pages des produits affichent l'encadré de livraison sans bloc Snippet : leur modèle demande l'extrait par son slug :

```jinja
{% set shipping = cms_snippet(slug="shipping", body=true) %}
{% if shipping %}
<aside class="shipping">
    <p>Shipping</p>
    {{ shipping | safe }}
</aside>
{% endif %}
```

- `cms_snippet(slug="…")` renvoie le texte de l'extrait en HTML, dans un élément englobant ; ajoutez `body=true` pour obtenir le texte seul.
- Un slug inconnu donne une chaîne vide. Le `{% if %}` garde donc la page propre tant que l'extrait n'existe pas encore.

Le type **Information** lui-même est défini dans le code : voir [LibraryTypeHandler](shop-dev-helper-traits.md) dans « Les traits d'aide ».

## Suite

[Chapitre 10 — Le formulaire de commande](shop-order-form.md)
