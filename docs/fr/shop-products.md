# Ajouter vos produits

**Objectif :** ajouter vos produits sous la page de la boutique, chacun avec un prix, un émail, une photo, une description et une catégorie.

**Pour qui :** les propriétaires de boutique et les éditeurs. Aucune connaissance technique n'est nécessaire.

**Durée :** environ 3 minutes par produit.

Voici le chapitre 7 de [Construire une boutique de céramique, étape par étape](shop-overview.md).

![La page de la boutique avec dix produits répartis en quatre groupes](../img/shop/products-04.jpg)

## Avant de commencer

- Vous avez fait les chapitres [1](shop-brand.md) à [6](shop-shop-page.md). Il vous faut le type de page **Product** (chapitre 4), les catégories (chapitre 5) et la page de la boutique (chapitre 6).

## Les mots que vous allez rencontrer

| Mot | Ce qu'il veut dire |
|---|---|
| **Product** (produit) | Le type de page que vous avez créé au chapitre 4. Chaque produit est une page. |
| **Catégorie** | Le groupe du produit, par exemple **Tea bowls**. Vous avez créé les catégories au chapitre 5. |

## Étapes

### 1. Ajouter une page sous la page de la boutique

Dans le menu de gauche, cliquez sur **Pages**. Sur la ligne de **Shop**, cliquez sur le bouton **⋮**, puis sur **+ Page enfant**.

**Product** est maintenant dans la liste des types. Cliquez sur **Utiliser ce type** sur sa ligne.

![L'écran d'ajout d'une page enfant sous « Shop ». La dernière ligne est Product](../img/shop/products-01.png)

> **Pourquoi Product n'apparaît-il qu'ici ?** Au chapitre 4, vous avez autorisé les produits uniquement sous la page de la boutique.

### 2. Le titre et le statut

1. Dans **Titre**, tapez le nom du produit, par exemple `Tenmoku tea bowl`. Le slug se remplit tout seul.
2. Dans **Statut**, choisissez **Publié**.
3. Cliquez sur **Créer et continuer la modification**.

### 3. Remplir les champs du produit

Vous voyez maintenant les champs du chapitre 4, sous **Corps** :

1. **Price** (prix) — tapez seulement le nombre, par exemple `48`. Pas de signe €.
2. **Glaze** (émail) — choisissez dans la liste, par exemple **Tenmoku brown**.
3. **Photo** — cliquez sur **Choisir une image…**, cliquez sur la photo, puis sur **Choose**.
4. **Description** — écrivez deux ou trois phrases. La barre d'outils permet de mettre du texte en gras ou de faire des listes.

L'aperçu, à droite, montre la page du produit avec la photo et le titre.

![L'éditeur de « Tenmoku tea bowl » : prix 48, émail Tenmoku brown, la photo « tenmoku-tea-bowl » et la description. L'aperçu montre la photo et le titre](../img/shop/products-02.png)

### 4. Choisir la catégorie

Cliquez sur l'onglet **Référencement** (l'icône de partage, à côté de **Contenu**). Sous **Catégories**, cochez le groupe du produit, par exemple **Tea bowls**.

![L'onglet Référencement. Sous Catégories, « Tea bowls » est coché. L'aperçu montre le prix €48](../img/shop/products-03.png)

> **Un seul groupe par produit, c'est l'idéal.** La page de la boutique montre chaque produit dans le premier groupe coché.

### 5. Enregistrer et ajouter le produit suivant

Cliquez sur **Enregistrer et en ajouter une autre**, en haut. Le produit est enregistré, et vous pouvez choisir le type du produit suivant, toujours sous la page de la boutique.

Ajoutez tous les produits de la même façon. Pour la boutique d'exemple :

| Titre | Prix | Émail | Photo | Catégorie |
|---|---|---|---|---|
| Tenmoku tea bowl | 48 | Tenmoku brown | tenmoku-tea-bowl | Tea bowls |
| Carved tea bowl | 52 | Satin white | carved-tea-bowl | Tea bowls |
| Celadon cup and saucer | 58 | Celadon green | celadon-cup-and-saucer | Tea bowls |
| Celadon bud vase | 65 | Celadon green | celadon-bud-vase | Vases |
| Gourd vase | 72 | Celadon green | gourd-vase | Vases |
| Sky blue vase | 45 | Moon blue | sky-blue-vase | Vases |
| Moon jar | 120 | Moon blue | moon-jar | Jars |
| Two-handled jar | 95 | Moon blue | two-handled-jar | Jars |
| Ribbed storage jar | 85 | Tenmoku brown | ribbed-storage-jar | Jars |
| White serving bowl | 55 | Satin white | white-serving-bowl | Bowls |

Pour le dernier produit, cliquez sur **Enregistrer**.

## Vérifier le résultat

Ouvrez la page de la boutique de votre site (`/shop`). Vous voyez :

- de petits boutons avec vos catégories, sous l'introduction — cliquez sur l'un d'eux pour aller directement à ce groupe,
- une partie par catégorie, avec ses produits,
- une carte par produit, avec la photo, le nom, l'émail et le prix.

![La page de la boutique : les boutons de catégorie Tea bowls, Vases, Jars et Bowls, et les produits en quatre groupes](../img/shop/products-04.jpg)

Cliquez sur un produit. Sa page montre la photo, la catégorie, le nom, le prix, l'émail et la description.

![La page du produit « Moon jar » : une grande photo, la catégorie JARS, le prix €120, l'émail Moon blue et la description](../img/shop/products-05.jpg)

## En cas de problème

| Problème | Que faire |
|---|---|
| **Product** n'est pas dans la liste des types. | Ajoutez la page sous **Shop**, pas sous **Home**. Si le type manque toujours, ouvrez le type Product et cliquez sur **Publier** (chapitre 4, étape 6). |
| Un produit n'est pas sur la page de la boutique. | Son statut est **Brouillon**. Modifiez-le, choisissez **Publié** et enregistrez. |
| Un produit est tout à la fin, sans groupe. | Aucune catégorie n'est cochée. Cochez-en une dans l'onglet **Référencement** et enregistrez. |
| Le prix n'affiche aucun nombre. | Tapez seulement le nombre, par exemple `48` ou `12.50`. |

## Suite

[Chapitre 8 — Le menu principal](shop-menu.md)
