# Créer un type de page « Product »

**Objectif :** décider quels champs a chaque produit — un prix, un émail, une photo et une description. Vous le faites dans l'administration, sans code.

**Pour qui :** les propriétaires de boutique et les responsables de site. Aucune connaissance technique n'est nécessaire.

**Durée :** environ 15 minutes.

Voici le chapitre 4 de [Construire une boutique de céramique, étape par étape](shop-overview.md).

## Avant de commencer

- Vous avez fait les chapitres [1](shop-brand.md) à [3](shop-home-page.md).
- Vous voyez **Utilitaires → Types de page** dans le menu. Si vous ne le voyez pas, demandez à la personne qui gère votre site.

## Pourquoi un nouveau type de page ?

Un type de page est comme un formulaire papier. Le formulaire décide quelles cases un éditeur remplit. La boutique a déjà des types de page pour la page d'accueil et la page de la boutique. Pour les produits, vous créez votre propre type, avec exactement les champs dont un produit a besoin. Ensuite, toutes les pages de produit ont les mêmes champs, et tous les produits ont la même présentation sur le site.

## Les mots que vous allez rencontrer

| Mot | Ce qu'il veut dire |
|---|---|
| **Type de page** | La sorte de page et ses champs. |
| **Field** (champ) | Une case du formulaire, par exemple **Price**. |
| **Widget** | La sorte de case : un nombre, une liste de choix, une photo, un texte avec mise en forme… |
| **Key** (clé) | Le nom interne d'un champ, par exemple `price`. Les visiteurs ne le voient jamais. Seulement des lettres minuscules, des chiffres et `_`. |
| **Types parents autorisés** | L'endroit où les pages de ce type peuvent aller. Les produits ne peuvent aller que sous la page de la boutique. |
| **Publier** (un type de page) | Met les nouveaux champs à la disposition des éditeurs. Avant cela, vos modifications ne sont qu'un brouillon. |

## Étapes

### 1. Ouvrir les types de page

Dans le menu de gauche, cliquez sur **Utilitaires**, puis sur **Types de page**. Vous voyez les types que votre site a déjà.

![La liste Page types : Home page, Content page, Error page, Shop page et Workshop, avec un bouton « Build fields » sur chaque ligne](../img/shop/product-type-01.png)

Cliquez sur **+ Nouveau type de page** en haut à droite.

### 2. Nommer le nouveau type

Remplissez le formulaire :

| Champ | Ce qu'il faut taper |
|---|---|
| **Nom** | `Product` |
| **Identifiant** | `product` (seulement des lettres, des chiffres et `_`, sans espaces) |
| **Types parents autorisés** | `ShopPage` |
| **Types enfants autorisés** | laissez vide |
| **Flux de travail** | gardez **Aucun — publier directement** |

![Le formulaire New page type : nom « Product », identifiant « product », types parents autorisés « ShopPage » et flux de travail « None — publish directly »](../img/shop/product-type-02.png)

> **Important :** vous ne pourrez pas changer l'**Identifiant** plus tard.
>
> **Qu'est-ce que `ShopPage` ?** C'est l'identifiant du type **Shop page**. Vous pouvez voir tous les identifiants dans la liste des types de page, sous chaque nom (par exemple `shop.ShopPage` — utilisez la partie après le point).

Cliquez sur **+ Créer + concevoir les champs**. L'outil de construction des champs s'ouvre.

### 3. Ajouter le prix

Cliquez sur **+ Field**. Une liste de widgets s'ouvre. Cliquez sur **number**.

![L'outil de construction des champs avec la liste des widgets ouverte : text, textarea, markdown, richtext, email, url, number, date, select et d'autres](../img/shop/product-type-03.png)

Un nouveau champ est dans la liste. À droite, remplissez **Edit field** :

- **Label** : `Price`
- **Key** : `price`
- **Help text** : `The price in euros, for example 45.`

![Le champ « Price » dans la liste. À droite : le label « Price », la clé « price », le widget « number » et le texte d'aide](../img/shop/product-type-04.png)

> **Astuce :** le texte d'aide s'affiche sous le champ quand un éditeur ajoute un produit. Une aide courte évite beaucoup de questions.

### 4. Ajouter l'émail

Cliquez sur **+ Field** et choisissez **select** (une liste de choix).

- **Label** : `Glaze`
- **Key** : `glaze`

Sous **Options**, cliquez sur **+ Option** pour chaque émail. Chaque option a deux cases : la valeur (enregistrée en interne) et le libellé (ce que les gens voient). Pour la boutique d'exemple, tapez les mêmes mots dans les deux cases :

- `Celadon green`
- `Tenmoku brown`
- `Moon blue`
- `Satin white`

![Le champ « Glaze » avec le widget « select » et quatre options : Celadon green, Tenmoku brown, Moon blue et Satin white](../img/shop/product-type-05.png)

### 5. Ajouter la photo et la description

1. Cliquez sur **+ Field** et choisissez **mediapicker** (il est dans le groupe **Media / references**, en bas de la liste). Label : `Photo`, clé : `photo`.
2. Cliquez sur **+ Field** et choisissez **richtext** (un texte avec du gras, des listes et des liens). Label : `Description`, clé : `description`.

![Les quatre champs dans l'ordre : Price (number), Glaze (select), Photo (mediapicker) et Description (richtext)](../img/shop/product-type-06.png)

> **Mauvais ordre ?** Utilisez les flèches vers le haut et vers le bas sur chaque ligne. Le bouton avec la corbeille supprime un champ.

### 6. Publier le type

Cliquez sur **Publier** en haut à droite.

Un message vert indique **Schema published — the page editor now uses this structure.** L'étiquette orange **Modifications non publiées** a disparu.

![L'outil de construction des champs après la publication, avec le message vert « Schema published »](../img/shop/product-type-07.png)

> **Enregistrer le brouillon ou Publier ?** **Enregistrer le brouillon** garde votre travail, mais les éditeurs ne le voient pas encore. **Publier** donne les nouveaux champs aux éditeurs. Vous pouvez modifier les champs plus tard et publier de nouveau. Sous **Historique des versions**, vous pouvez voir les anciennes versions.

### 7. Choisir l'apparence des pages de produit

Un modèle décide à quoi ressemble une page sur le site. Revenez à **Types de page**. Sur la ligne **Product**, cliquez sur le nom dans la colonne **Modèle**.

Choisissez le modèle des produits et cliquez sur **Enregistrer**. Dans la boutique d'exemple, c'est **product_page.html**.

![L'écran du modèle pour le type Product, avec « product_page.html » sélectionné](../img/shop/product-type-08.png)

> **Pas de modèle spécial ?** Gardez celui qui est sélectionné. Il affiche tous les champs du produit dans une mise en page simple. Un développeur pourra faire un plus beau modèle plus tard — voir [Afficher les menus et les paramètres dans les modèles](shop-dev-templates.md).

## Vérifier le résultat

- Dans **Types de page**, il y a une nouvelle ligne **Product**, avec `parents : ShopPage`.
- Dans les prochains chapitres, quand vous ajouterez une page sous la page de la boutique, **Product** sera dans la liste des types.

## En cas de problème

| Problème | Que faire |
|---|---|
| **Product** n'est pas dans la liste des types quand vous ajoutez une page. | Le type n'est pas publié, ou la page n'est pas sous la page de la boutique. Ouvrez **Construire les champs** pour Product et cliquez sur **Publier**. |
| La clé d'un champ affiche une erreur. | Utilisez seulement des lettres minuscules, des chiffres et `_`, et commencez par une lettre. Chaque clé doit être différente. |
| Vous voulez supprimer le type. | Ouvrez **Construire les champs** et cliquez sur **Supprimer le type de page** en bas. Cette action est irréversible. |

## Suite

[Chapitre 5 — Des groupes de produits : les catégories](shop-categories.md)
