# Des groupes de produits : les catégories

**Objectif :** créer quatre groupes — Tea bowls (bols à thé), Vases, Jars (pots) et Bowls (bols) — pour que les visiteurs trouvent les produits par groupe.

**Pour qui :** les propriétaires de boutique et les éditeurs. Aucune connaissance technique n'est nécessaire.

**Durée :** environ 5 minutes.

Voici le chapitre 5 de [Construire une boutique de céramique, étape par étape](shop-overview.md).

## Avant de commencer

- Vous avez fait les chapitres [1](shop-brand.md) à [4](shop-product-type.md).

## Les mots que vous allez rencontrer

| Mot | Ce qu'il veut dire |
|---|---|
| **Taxonomie** | Une liste de mots pour classer vos pages. Le site a toujours une taxonomie appelée **Categories**. |
| **Catégorie** | Un mot de cette liste, par exemple **Vases**. Une page peut être dans une ou plusieurs catégories. |
| **Parent** | Une catégorie peut être à l'intérieur d'une autre catégorie, par exemple **Small vases** dans **Vases**. |

## Étapes

### 1. Ouvrir les catégories

Dans le menu de gauche, cliquez sur **Taxonomies**. Vous voyez la ligne **Categories** avec **0** terme.

![L'écran Taxonomies avec une seule ligne : Categories, slug « category », 0 terme, NESTED](../img/shop/categories-01.png)

Sur la ligne **Categories**, cliquez sur **Gérer**. Cliquez ensuite sur **+ Ajouter une catégorie** en haut à droite.

### 2. Ajouter la première catégorie

Remplissez le formulaire :

| Champ | Ce qu'il faut taper |
|---|---|
| **Name** | `Tea bowls` |
| **Slug** | laissez vide — il est créé à partir du nom (`tea-bowls`) |
| **Description** | `Bowls and cups for tea.` |
| **Featured image** et **Thumbnail** | facultatif, vous pouvez les laisser vides |
| **Parent** | gardez **— none (top level) —** |

![Le formulaire Add category avec le nom « Tea bowls » et la description « Bowls and cups for tea. »](../img/shop/categories-02.png)

Cliquez sur **Créer la catégorie**.

### 3. Ajouter les autres catégories

Cliquez de nouveau sur **+ Ajouter une catégorie** et ajoutez :

| Name | Description |
|---|---|
| `Vases` | `Vases for flowers and for the shelf.` |
| `Jars` | `Jars with and without lids.` |
| `Bowls` | `Bowls for the table and the kitchen.` |

## Vérifier le résultat

La liste **Categories** affiche quatre lignes, chacune avec son slug.

![La liste Categories avec Tea bowls, Vases, Jars et Bowls, chacune avec son slug et les boutons Edit et Delete](../img/shop/categories-03.png)

> **Retenez les slugs.** Au chapitre 8, vous les utiliserez pour créer dans le menu un lien vers un seul groupe, par exemple `tea-bowls`.

Au [chapitre 7](shop-products.md), vous placerez chaque produit dans une catégorie. La page de la boutique affichera alors les produits en groupes.

## En cas de problème

| Problème | Que faire |
|---|---|
| Vous avez fait une faute d'orthographe. | Cliquez sur **Modifier** sur la ligne, corrigez le nom et enregistrez. Vérifiez aussi le slug. |
| Vous avez créé une catégorie deux fois. | Cliquez sur **Supprimer** sur l'une des lignes. |

## Suite

[Chapitre 6 — La page de la boutique](shop-shop-page.md)
