# Construire une boutique de céramique, étape par étape

**Objectif :** voir ce que vous allez construire dans ce guide, et dans quel ordre.

**Pour qui :** les propriétaires de boutique et les éditeurs. Aucune connaissance technique n'est nécessaire. Une courte partie, à la fin, est réservée aux développeurs.

**Durée :** environ 5 minutes de lecture.

> **Les captures d'écran montrent l'administration en anglais.** Pour l'afficher en français, cliquez sur **Preferences** (**Préférences**) en bas du menu, choisissez **Français** dans **Interface language** (**Langue de l'interface**), puis cliquez sur **Save language** (**Enregistrer la langue**).

![La page de la boutique terminée : les produits en groupes — Tea bowls, Vases, Jars et Bowls — chacun avec une photo, un nom, un émail et un prix](../img/shop/products-04.jpg)

## L'histoire

**Clay & Kiln** est un petit atelier de poterie. Deux potiers y fabriquent à la main des bols à thé, des vases, des pots et des bols. Ils veulent un site web où l'on peut :

- voir chaque pièce avec une photo, un prix et un court texte,
- trouver les pièces par groupe (bols à thé, vases…),
- commander une pièce avec un formulaire simple.

Dans ce guide, vous construisez ce site vous-même, dans l'administration, une étape à la fois. Chaque étape a une image, pour que vous puissiez vérifier que votre écran est pareil.

## Ce qu'il vous faut

- Un compte d'administration sur un site rustango-cms, avec le droit de créer des pages, des types de page, des menus et des paramètres. En cas de doute, demandez à la personne qui gère votre site.
- Les 14 photos d'exemple. Vous pouvez les télécharger depuis le [dossier de la boutique d'exemple](https://github.com/ujeenet/rustango-cms/tree/main/examples/ceramics_shop/photos). Vous pouvez aussi utiliser vos propres photos.

> **Pour les développeurs :** le site d'exemple se trouve dans `examples/ceramics_shop`. La façon de le démarrer est expliquée en haut de son fichier `main.rs`.

## Les chapitres

Suivez les chapitres dans cet ordre. Chacun utilise ce que vous avez fait dans le chapitre précédent.

### Partie 1 — La vitrine

| N° | Chapitre | Ce que vous faites |
|---|---|---|
| 1 | [Le nom et les couleurs de votre boutique](shop-brand.md) | Taper une seule fois le nom de la boutique, le slogan, les couleurs et le texte du pied de page. Toutes les pages les utilisent. |
| 2 | [Ajouter vos photos](shop-photos.md) | Téléverser toutes les photos dans la médiathèque en une seule fois. |
| 3 | [La page d'accueil](shop-home-page.md) | Créer la page d'accueil avec une grande photo, un titre et un texte de bienvenue. |

### Partie 2 — Les produits

| N° | Chapitre | Ce que vous faites |
|---|---|---|
| 4 | [Créer un type de page « Product »](shop-product-type.md) | Décider quels champs a chaque produit : prix, émail, photo, description. Sans code. |
| 5 | [Des groupes de produits : les catégories](shop-categories.md) | Créer les groupes Tea bowls, Vases, Jars et Bowls. |
| 6 | [La page de la boutique](shop-shop-page.md) | Créer la page qui affiche tous les produits. |
| 7 | [Ajouter vos produits](shop-products.md) | Ajouter dix produits et ranger chacun dans un groupe. |

### Partie 3 — Aider les visiteurs à trouver

| N° | Chapitre | Ce que vous faites |
|---|---|---|
| 8 | [Le menu principal](shop-menu.md) | Construire le menu en haut de chaque page : ajouter des pages et vos propres liens, changer l'ordre, placer des éléments à l'intérieur d'autres éléments. |

### Partie 4 — Du contenu partout, et des commandes

| N° | Chapitre | Ce que vous faites |
|---|---|---|
| 9 | [Du texte réutilisable](shop-reusable-text.md) | Écrire une seule fois les informations de livraison dans la Bibliothèque, les afficher sur une page « À propos » et sur chaque produit, et les modifier à un seul endroit. |
| 10 | [Le formulaire de commande](shop-order-form.md) | Construire un formulaire de commande, le placer sur les pages des produits, recevoir chaque commande par e-mail et lire les commandes dans l'administration. |

### Partie 5 — Grandir

| N° | Chapitre | Ce que vous faites |
|---|---|---|
| 11 | [Être trouvé sur Google](shop-seo.md) | Écrire des titres et des descriptions SEO, vérifier le plan du site, renommer une page sans casser les liens et ajouter vos propres redirections. |
| 12 | [Une deuxième langue](shop-second-language.md) | Ajouter le français, puis traduire les pages, le menu, le texte de livraison et le formulaire de commande. |
| 13 | [Un espace membres](shop-members-area.md) | Montrer les prix professionnels aux cafés et aux boutiques seulement : un rôle, une page privée, l'inscription, une page aimable « pas encore » et un élément de menu que seuls les membres voient. |
| 14 | [Travailler en équipe](shop-team.md) | Ajouter un assistant, vérifier chaque nouveau produit avant sa mise en ligne, le renvoyer avec une note et relire les modifications des produits déjà en ligne. |
| 15 | [Une promotion](shop-sale.md) | Préparer dès maintenant une page de promotion ; le site la publie à l'heure prévue et la retire une semaine plus tard. |
| 16 | [Se faire aider par un agent IA](shop-ai-agent.md) | Donner à un assistant IA une clé qui permet seulement d'écrire des brouillons, le laisser ajouter un produit, puis vérifier et publier ce produit vous-même. |

### Pour les développeurs

| Chapitre | Ce que vous apprenez |
|---|---|
| [Afficher les menus et les paramètres dans les modèles](shop-dev-templates.md) | Les fonctions d'aide des modèles `menu()`, `auto_menu()` et `site_setting()`, telles que la boutique les utilise. |
| [Les traits d'aide](shop-dev-helper-traits.md) | Comment fonctionnent les parties de la boutique écrites en code : `#[derive(PageType)]`, `PageTypeOverrides`, `LibraryTypeHandler`, `TaxonomyHandler` et `register_site_setting!`. |
| [Vos propres données dans l'administration](shop-dev-admin-screens.md) | Une table de revendeurs avec un éditeur dans l'administration grâce à `#[derive(CmsAdmin)]`, votre propre écran d'importation, et des URL supplémentaires sous la page de la boutique avec une vraie erreur 404. |
| [Une vitrine headless](shop-dev-headless.md) | Afficher la boutique sur un deuxième site en JavaScript simple : pages, photos, blocs et menu à partir de l'API JSON. |
| [Prévisualiser les brouillons sur votre propre frontend](shop-dev-headless-preview.md) | Permettre aux éditeurs de voir un brouillon dans ce site, à l'intérieur de l'éditeur et dans un nouvel onglet, avec un jeton d'aperçu. |

## Suite

Commencez par le chapitre 1 : [Le nom et les couleurs de votre boutique](shop-brand.md).
