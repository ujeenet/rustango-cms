# Ajouter vos photos

**Objectif :** téléverser toutes vos photos dans la médiathèque en une seule fois, pour pouvoir les utiliser sur n'importe quelle page.

**Pour qui :** les propriétaires de boutique et les éditeurs. Aucune connaissance technique n'est nécessaire.

**Durée :** environ 5 minutes.

Voici le chapitre 2 de [Construire une boutique de céramique, étape par étape](shop-overview.md).

## Avant de commencer

- Vous avez fait le [chapitre 1](shop-brand.md).
- Vous avez les photos sur votre ordinateur. Pour la boutique d'exemple, téléchargez les 14 photos depuis le [dossier de la boutique d'exemple](https://github.com/ujeenet/rustango-cms/tree/main/examples/ceramics_shop/photos).

## Les mots que vous allez rencontrer

| Mot | Ce qu'il veut dire |
|---|---|
| **Médiathèque** | L'endroit de l'administration où se trouvent toutes vos photos. Vous téléversez une photo une seule fois et l'utilisez sur plusieurs pages. |
| **Texte alternatif** | Un court texte qui dit ce que montre la photo, par exemple « Un bol à thé brun ». Les personnes qui ne peuvent pas voir la photo entendent ce texte. |
| **Collection** | Un dossier dans la médiathèque. C'est facultatif. |

## Étapes

### 1. Ouvrir la médiathèque

Dans le menu de gauche, cliquez sur **Médias**, puis sur **Tous les médias**. Sur un nouveau site, la médiathèque est vide.

![L'écran Media avec le message « No items yet » et le bouton « Upload the first item »](../img/shop/photos-01.png)

Cliquez sur **+ Téléverser** en haut à droite (ou sur **Téléverser le premier élément**).

### 2. Choisir les photos

Faites glisser les photos de votre ordinateur dans le cadre en pointillés. Ou cliquez sur le cadre et choisissez les photos. Vous pouvez choisir plusieurs photos en même temps.

Chaque photo a une ligne dans la **File d'attente**, avec :

- un **titre** — au départ, le nom du fichier. Vous pouvez le changer.
- un champ **Alt text** (le texte alternatif) — décrivez la photo en quelques mots.
- une **collection** — gardez **Root collection**.

![L'écran de téléversement avec 14 photos dans la file d'attente. Chaque ligne a une petite image, le titre, un champ Alt text et « Staged — ready to commit »](../img/shop/photos-02.png)

> **Astuce :** écrivez un bon texte alternatif, par exemple `Brown tea bowl with a dark glaze`. Il aide les personnes qui utilisent un lecteur d'écran, et il aide aussi Google.
>
> **Mauvaise photo ?** Cliquez sur le bouton rond **×** au bout de sa ligne. La photo quitte la file d'attente.

### 3. Téléverser tout

Faites défiler vers le bas et cliquez sur **Tout téléverser**.

Vous revenez à la médiathèque. Vous voyez maintenant toutes vos photos sous forme de cartes, avec le titre, le nom du fichier et la taille.

![La médiathèque avec des cartes de photos : un bol blanc, un pot, un bol à thé, une table dressée, un four, un vase, un pot de conservation, et des mains sur un tour de potier](../img/shop/photos-03.png)

## Vérifier le résultat

- La médiathèque affiche toutes vos photos.
- À gauche, **Non classé** indique le nombre de photos, par exemple **14**.

Pour changer un titre ou un texte alternatif plus tard, cliquez sur **Modifier** sur la carte de la photo.

## À propos des photos d'exemple

Les photos d'exemple viennent de Wikimedia Commons. Leurs licences vous permettent de les utiliser. Certaines licences (CC BY et CC BY-SA) vous demandent de citer l'auteur quand vous utilisez la photo. La liste des auteurs et des licences se trouve dans [CREDITS.md](https://github.com/ujeenet/rustango-cms/blob/main/examples/ceramics_shop/photos/CREDITS.md).

Quand vous utilisez vos propres photos, assurez-vous d'avoir le droit de les utiliser.

## En cas de problème

| Problème | Que faire |
|---|---|
| Une photo ne se téléverse pas. | Vérifiez le type du fichier : PNG, JPEG, GIF, WebP, AVIF ou SVG. Vérifiez que le fichier n'est pas trop lourd (la limite est de 50 Mo). |
| Vous avez téléversé une photo deux fois. | Cliquez sur le bouton **⋮** de l'une des cartes et supprimez-la. |
| Vous ne voyez pas **+ Téléverser**. | Votre compte ne peut pas téléverser de photos. Demandez à la personne qui gère votre site. |

## Suite

[Chapitre 3 — La page d'accueil](shop-home-page.md)
