# Ce que vous pouvez changer dans l'administration, et ce qui demande du code

**Objectif :** savoir, avant de commencer, si vous pouvez changer quelque chose vous-même dans l'administration ou s'il vous faut un développeur.

**Pour qui :** les propriétaires de boutique, les éditeurs et les personnes qui gèrent un site. Aucune connaissance technique n'est nécessaire.

**Durée :** environ 5 minutes de lecture.

## Avant de commencer

Il vous faut un site et un compte pour vous connecter à son administration. Si ce n'est pas encore le cas, suivez d'abord [Bien démarrer](getting-started.md) ou [Thèmes de démarrage](themes.md#thèmes-de-démarrage).

## Les mots que vous allez rencontrer

| Mot | Ce qu'il veut dire |
|---|---|
| **Administration** | Les écrans à l'adresse `/cms-admin/`, où vous modifiez le site. |
| **Code** | Les fichiers du projet du site. Un développeur les modifie, puis déploie le site de nouveau. |
| **Superutilisateur** | Un compte qui peut ouvrir tous les écrans de l'administration, y compris **Paramètres de l'administration**. |

## L'apparence du site

| Vous voulez changer… | Où | Comment |
|---|---|---|
| Le nom du site, le logo et l'icône du navigateur | Administration | **Paramètres du site → Identité visuelle** |
| Les couleurs, les polices et l'arrondi des coins | Administration | L'administration de Rustango, sur `/admin` → **Themes** ([Quoi modifier, et où](themes.md#quoi-modifier-et-où)) |
| Toute l'apparence, à partir d'un paquet de thème | Administration (superutilisateur) | **Conception → Thème du site** ([Paquets de thème](themes.md#paquets-de-thème)) |
| Le HTML d'un modèle, pour ce site seulement | Administration (superutilisateur) | **Conception → Modèles** ([Modèles par locataire](tenant-templates.md#modifier-depuis-ladministration)) |
| Le HTML d'un modèle, pour tous les sites de l'installation | Code | `templates/` dans le projet |

## Les pages et leur contenu

| Vous voulez changer… | Où | Comment |
|---|---|---|
| Le texte, les photos et l'ordre des pages | Administration | **Pages** ([Créer et publier votre première page](admin-first-page.md)) |
| Les blocs d'une page : texte enrichi, image, image d'en-tête, cartes, galerie… | Administration | Le champ **Contenu** de la page ([Blocs de contenu](themes.md#blocs-de-contenu)) |
| Les champs d'un type de page, et les blocs qu'il propose | Administration | **Conception → Types de page** ([Créer un type de page « Product »](shop-product-type.md)) |
| Un nouveau type de page avec des champs simples | Administration | **Conception → Types de page → Nouveau type de page** |
| Un type de page avec sa propre table ou sa propre logique | Code | `#[derive(PageType)]` ([Les traits d'aide](shop-dev-helper-traits.md)) |
| Une nouvelle sorte de bloc | Administration et un modèle | Ajoutez-la au type de page dans **Conception → Types de page**, puis donnez-lui un modèle dans **Conception → Modèles** |
| La page que voient les visiteurs quand une page manque ou en cas d'erreur | Administration | **Pages** : les pages **Error page**, sous la page d'accueil ([Pages d'erreur](themes.md#pages-derreur)) |

## Les menus, les paramètres et le contenu réutilisable

| Vous voulez changer… | Où | Comment |
|---|---|---|
| Les menus de l'en-tête et du pied de page | Administration | **Navigation** ([Le menu principal](shop-menu.md)) |
| Les valeurs d'un groupe de paramètres, par exemple `brand` | Administration | **Paramètres du site** ([Le nom et les couleurs de votre boutique](shop-brand.md)) |
| Un nouveau groupe de paramètres, dont les valeurs s'écrivent en JSON | Administration | **Paramètres du site → + Nouveau groupe de paramètres** |
| Un nouveau groupe de paramètres avec ses propres cases | Code | `register_site_setting!` ([Les traits d'aide](shop-dev-helper-traits.md#register_site_setting--un-groupe-de-paramètres)) |
| Un texte que vous montrez sur plusieurs pages | Administration | **Bibliothèque** ([Du texte réutilisable](shop-reusable-text.md)) |
| Les catégories, et d'autres façons de trier les pages | Administration | **Taxonomies** ([Des groupes de produits : les catégories](shop-categories.md)) |
| Un formulaire que les visiteurs remplissent | Administration | **Formulaires** ([Le formulaire de commande](shop-order-form.md)) |

## Les visiteurs, les langues et l'équipe

| Vous voulez changer… | Où | Comment |
|---|---|---|
| Les titres et les descriptions pour Google, les redirections | Administration | L'onglet **Référencement** de la page, et **Redirections** ([Être trouvé sur Google](shop-seo.md)) |
| Une deuxième langue | Administration | **Site → Langues** ([Une deuxième langue](shop-second-language.md)) |
| Des pages que seuls les membres peuvent voir | Administration | Un rôle dans **Utilisateurs et rôles → Rôles**, puis la confidentialité de la page ([Un espace membres](shop-members-area.md)) |
| Qui peut modifier quoi | Administration | **Utilisateurs et rôles → Utilisateurs** et **Rôles** ([Travailler en équipe](shop-team.md)) |
| Un autre site sur la même installation | Ligne de commande | `create-tenant` ([Ajouter un deuxième site](second-site.md)) |

## Seulement dans le code

Ces changements demandent un développeur, parce qu'ils ajoutent un nouveau comportement au programme :

| Il vous faut… | Comment |
|---|---|
| Votre propre table, modifiée dans l'administration | `#[derive(CmsAdmin)]` ([Vos propres données dans l'administration](shop-dev-admin-screens.md)) |
| Un écran d'administration qui fait une seule tâche, par exemple un import | `AdminPageHandler` (même chapitre) |
| Une nouvelle taxonomie à côté de **Categories** | `TaxonomyHandler` ([Les traits d'aide](shop-dev-helper-traits.md)) |
| Une nouvelle sorte de contenu pour la Bibliothèque | `LibraryTypeHandler` (même chapitre) |
| Une interface écrite dans un autre langage ou un autre framework | L'[API JSON headless](api.md) |

## En cas de problème

| Problème | Que faire |
|---|---|
| Vous ne voyez pas **Paramètres de l'administration**, **Modèles** ou **Thème du site** dans le menu. | Ces écrans sont réservés aux superutilisateurs. Demandez ce rôle à la personne qui gère le site. |
| Un groupe de paramètres s'ouvre sur une seule grande case, avec du texte entre accolades `{ }`. | Le groupe n'a pas encore ses propres cases. Un développeur les ajoute avec `register_site_setting!`. En attendant, modifiez le texte avec soin et gardez les accolades et les guillemets. |

## Et ensuite

Commencez par [Se repérer dans l'administration](admin-find-your-way.md), ou construisez tout un site avec [Construire une boutique de céramique, étape par étape](shop-overview.md).
