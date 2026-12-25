# Le menu principal

**Objectif :** construire le menu en haut de chaque page. Vous ajoutez des pages et vos propres liens, vous changez l'ordre et vous placez des éléments à l'intérieur d'autres éléments.

**Pour qui :** les propriétaires de boutique et les éditeurs. Aucune connaissance technique n'est nécessaire.

**Durée :** environ 10 minutes.

Voici le chapitre 8 de [Construire une boutique de céramique, étape par étape](shop-overview.md).

![Le haut de la page d'accueil avec le menu : Shop, Tea bowls et Vases à côté du nom de la boutique](../img/shop/menu-05.jpg)

## Avant de commencer

- Vous avez fait les chapitres [1](shop-brand.md) à [7](shop-products.md). Il vous faut la page de la boutique et les slugs des catégories.

## Les mots que vous allez rencontrer

| Mot | Ce qu'il veut dire |
|---|---|
| **Menu** | Une liste de liens. Un site peut avoir plusieurs menus, par exemple un en haut et un dans le pied de page. |
| **Slug du menu** | Le nom interne d'un menu, par exemple `main`. Le design du site cherche le menu qui porte ce nom. |
| **Élément de page** | Un élément du menu qui mène à une page de votre site. Quand vous changez l'adresse de la page, le lien change aussi. |
| **Lien personnalisé** | Un élément du menu dont vous tapez vous-même l'adresse, par exemple un lien vers un groupe de la page de la boutique, ou vers un autre site. |
| **Imbriquer** | Placer un élément à l'intérieur d'un autre. Les visiteurs le voient comme un sous-élément. |

## Étapes

### 1. Créer un menu

Dans le menu de gauche, cliquez sur **Navigation**.

1. Dans **Slug**, tapez `main`.
2. Dans **Nom affiché**, tapez `Main menu`.
3. Cliquez sur **+ Nouveau menu**.

![L'écran Menus de navigation avec le slug « main » et le nom affiché « Main menu »](../img/shop/menu-01.png)

> **Important :** le slug doit être `main`. Le design de la boutique affiche le menu qui porte ce slug en haut de chaque page. Si vous ne savez pas quel slug votre design utilise, demandez à un développeur.

L'outil de construction du menu s'ouvre. À gauche, dans **Ajouter des éléments**, vous choisissez ce que vous ajoutez. À droite, vous voyez la **Structure du menu**.

### 2. Ajouter une page

À gauche, l'onglet **Pages** liste toutes les pages de votre site. Tapez dans **Rechercher des pages…** pour trouver vite une page.

Passez la souris sur **Shop** et cliquez sur le bouton **+**. **Shop** est maintenant à droite, avec l'étiquette **PAGE** et son adresse `/shop`.

![L'outil de construction du menu. À gauche, la liste des pages avec un bouton + sur « Shop ». À droite, la structure du menu avec « Shop — PAGE /shop »](../img/shop/menu-02.png)

> **Astuce :** l'onglet **Récent** montre les 20 dernières pages que vous avez modifiées. C'est pratique quand vous venez de publier une page.

### 3. Ajouter des liens vers un seul groupe

Les visiteurs aiment aller droit aux bols à thé. Chaque groupe de la page de la boutique a sa propre adresse : `/shop#cat-`, suivi du slug de la catégorie, vu au chapitre 5.

1. Cliquez sur l'onglet **Lien personnalisé**.
2. Dans **URL**, tapez `/shop#cat-tea-bowls`.
3. Dans **Libellé**, tapez `Tea bowls`.
4. Cliquez sur **Ajouter au menu**.

![L'onglet Lien personnalisé avec l'URL « /shop#cat-tea-bowls » et le libellé « Tea bowls »](../img/shop/menu-03.png)

Faites de même pour les vases : URL `/shop#cat-vases`, libellé `Vases`.

> Les liens personnalisés portent l'étiquette orange **LIEN**. Vous pouvez aussi les utiliser pour d'autres sites, par exemple `https://instagram.com/your-studio`.

### 4. Changer l'ordre ou imbriquer des éléments

À droite, chaque élément a cinq boutons ronds :

| Bouton | Ce qu'il fait |
|---|---|
| flèches **Monter** / **Descendre** | Déplacent l'élément vers le haut ou vers le bas. |
| **Désindenter** (des lignes avec une flèche vers la gauche) | Sort l'élément de son parent. |
| **Indenter** (des lignes avec une flèche vers la droite) | Place l'élément à l'intérieur de celui du dessus. |
| **×** rouge | Retire l'élément du menu. La page elle-même reste. |

Vous pouvez aussi faire glisser un élément par les points à sa gauche. Glissez-le vers la droite pour le placer dans l'élément du dessus ; glissez-le vers la gauche pour l'en sortir.

Par exemple, pour afficher **Tea bowls** et **Vases** comme sous-éléments de **Shop**, cliquez sur le bouton **Indenter** de chacun des deux.

> La boutique d'exemple garde les trois éléments au même niveau. Son design simple n'affiche que le premier niveau. Les sous-éléments demandent un design capable de les afficher : parlez-en à un développeur.

### 5. Enregistrer le menu

La mention **Modifications non enregistrées** vous signale que le menu n'est pas encore enregistré. Cliquez sur **Enregistrer le menu**, en haut.

Un message vert confirme l'enregistrement : **Menu saved — 3 items.**

![La structure du menu avec Shop (PAGE), Tea bowls et Vases (LIEN), et le message vert « Menu saved — 3 items. »](../img/shop/menu-04.png)

## Vérifier le résultat

Ouvrez n'importe quelle page de votre site. Le menu est en haut, à côté du nom de la boutique. Cliquez sur **Tea bowls** : la page de la boutique s'ouvre au niveau des bols à thé.

![La page d'accueil avec le menu Shop, Tea bowls et Vases en haut](../img/shop/menu-05.jpg)

Sur la page de la boutique et sur les pages des produits, **Shop** s'affiche en gras et dans la couleur d'accent. Les visiteurs savent ainsi où ils sont.

## Pour aller plus loin

### Créer un menu à partir de vos pages en un clic

Chaque page a une case **Afficher dans les menus** dans son onglet **Référencement**. Cliquez sur **Générer à partir des pages du menu**, en haut de l'outil de construction du menu. Le menu se remplit avec toutes les pages publiées dont cette case est cochée, dans le même ordre et avec la même imbrication que dans **Pages**. Les éléments affichent les titres des pages : ils changent quand vous renommez ou traduisez une page.

> **Attention :** cela retire les éléments qui sont actuellement dans le menu. Utilisez ce bouton pour un nouveau menu, ou quand vous voulez repartir de zéro.

### Traduire un menu

Quand votre site a plusieurs langues, l'outil de construction du menu affiche en haut un bouton par langue, par exemple **en** et **fr**. Cliquez sur une langue pour taper les libellés dans cette langue. Si vous laissez un libellé vide, le site utilise le libellé habituel ou, pour un élément de page, le titre traduit de la page.

Le chapitre [Une deuxième langue](shop-second-language.md) montre tout cela étape par étape.

### D'autres menus

Revenez à **Navigation** (cliquez sur **Tous les menus**) et créez un autre menu, par exemple avec le slug `footer`. Un développeur l'ajoute au design : voir [Afficher les menus et les paramètres dans les modèles](shop-dev-templates.md).

## En cas de problème

| Problème | Que faire |
|---|---|
| Le menu n'apparaît pas sur le site. | Vérifiez le slug : il doit être `main`. Vérifiez que vous avez cliqué sur **Enregistrer le menu**. |
| Un lien vers un groupe ne mène pas à ce groupe. | Vérifiez le slug de la catégorie dans **Taxonomies → Catégories**. L'URL est `/shop#cat-` + le slug, par exemple `/shop#cat-tea-bowls`. |
| Vous avez fermé l'outil alors qu'il affichait **Modifications non enregistrées**. | Vos dernières modifications sont perdues. Rouvrez le menu et refaites-les. |
| Une page manque dans l'onglet **Pages**. | Tapez son nom dans **Rechercher des pages…**. |

## Suite

[Chapitre 9 — Du texte réutilisable](shop-reusable-text.md)

**Développeurs :** voir aussi [Afficher les menus et les paramètres dans les modèles](shop-dev-templates.md).
