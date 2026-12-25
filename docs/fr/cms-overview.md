# Qu'est-ce que Rustango-CMS ?

**Objectif :** comprendre ce qu'est Rustango-CMS, les trois façons de créer des pages qu'il vous propose — des pages fixes écrites en code jusqu'aux pages libres que les éditeurs construisent eux-mêmes — et les deux façons de les afficher : par le CMS, ou par votre propre frontend.

**Pour qui :** tout le monde — éditeurs, responsables de site et développeurs. Commencez par cette page.

**Durée :** environ 10 minutes.

## Un CMS en quelques mots

Un **CMS** (système de gestion de contenu) est l'administration qui se trouve derrière un site web. Les éditeurs se connectent, écrivent des pages, téléversent des photos et publient — sans code et sans développeur.

Rustango-CMS est un CMS écrit en Rust, construit sur le framework web [rustango](https://github.com/ujeenet/rustango). Le site est une **arborescence de pages**, et chaque page a un **type de page**.

| Mot | Ce qu'il veut dire |
|---|---|
| **Page** | Une page du site, avec sa propre adresse, par exemple `/shop/moon-jar`. |
| **Arborescence de pages** | Des pages à l'intérieur d'autres pages. La page de la boutique est dans la page d'accueil ; les produits sont dans la page de la boutique. |
| **Type de page** | La sorte de page : quels champs l'éditeur remplit, et à quoi la page ressemble. « Home page », « Product » et « Article » sont des types de page. |
| **Modèle** | Le fichier qui transforme le contenu d'une page en HTML — le design. |
| **Bloc** | Un morceau de contenu qu'un éditeur ajoute à une page : un titre, un paragraphe, une photo, une citation, un formulaire… |

En plus des pages, l'administration contient aussi les médias (photos et documents), les menus, les catégories, les contenus réutilisables (la Bibliothèque), les formulaires, les traductions, les flux de travail et bien d'autres choses. Le [tutoriel de la boutique de céramique](shop-overview.md) en montre une grande partie.

## Trois façons de créer des pages

Chaque page est créée à partir d'un type de page. La question est donc : **qui décide de la forme de la page, et quelle liberté laisse-t-on aux éditeurs ?** Rustango-CMS vous donne trois réponses. Vous pouvez les utiliser toutes les trois sur un même site — et même sur une même page.

![Une ligne qui va de « fixe, écrit en code » à « libre, fait par les éditeurs », avec trois cartes : types de page basés sur un modèle de données (développeur), types de page construits dans l'administration (responsable de site) et constructeurs de contenu (éditeur)](../img/overview/three-flavours.svg)

### 1. Types de page basés sur un modèle de données — écrits en code

Un développeur écrit le type de page en Rust. Ce type a sa propre table dans la base de données, avec une colonne pour chaque champ. Les éditeurs remplissent exactement ces champs — ni plus, ni moins.

Le type **Workshop** de la boutique (un cours de poterie) est fait de cette façon (version raccourcie) :

```rust
#[derive(rustango::Model, rustango_cms::PageType, Default, Debug, Clone, Serialize, Deserialize)]
#[rustango(table = "shop_workshop", app = "shop")]
#[page_type(type_name = "Workshop", verbose_name = "Workshop", template = "workshop.html", icon = "event")]
pub struct Workshop {
    #[rustango(primary_key)]
    pub id: Auto<i64>,
    #[rustango(fk = "cms_page", on = "id", unique)]
    pub page_id: i64,
    #[field(widget = Date, label = "Date")]
    pub date: Option<String>,
    #[field(widget = Integer, label = "Seats", help = "How many people can join.")]
    pub seats: Option<i64>,
}
```

- **Idéal pour :** les pages dont votre code dépend — la page d'accueil, une page de liste avec sa propre logique, les pages que vous recherchez, triez ou filtrez selon un champ. Les données sont typées et vérifiées, rapides à interroger et faciles à utiliser depuis Rust.
- **Pouvoirs supplémentaires :** seuls les types écrits en code peuvent changer leur comportement — par exemple quelles pages enfants la page affiche, ou des données en plus pour le modèle (voir [Les traits d'aide](shop-dev-helper-traits.md)).
- **Le prix à payer :** chaque modification est une modification du code : un nouveau champ demande un développeur, une migration et un nouveau déploiement.

### 2. Types de page construits dans l'administration — le Page Builder

Un responsable de site (ou un développeur) conçoit le type de page dans l'administration : **Utilitaires → Types de page → + Nouveau type de page**, puis **Construire les champs**. Il n'y a pas de code ni de nouvelle table dans la base de données — les valeurs de toutes les pages de ce type sont enregistrées ensemble, en JSON.

Le Page Builder propose plus que de simples champs :

| Élément | À quoi il sert |
|---|---|
| **Field** (champ) | Une case à remplir : texte, nombre, date, liste de choix, photo, texte enrichi et une vingtaine d'autres. |
| **Row** (ligne) | Deux champs ou plus, côte à côte. |
| **Group** (groupe) | Des champs qui vont ensemble, avec un titre — par exemple « Dimensions ». |
| **Repeater** (répéteur) | Un groupe que les éditeurs peuvent ajouter plusieurs fois — par exemple « Questions et réponses ». |
| **Flexible zone** (zone flexible) | Un endroit où les éditeurs ajoutent des blocs librement (voir la façon n° 3). |
| **Component** (composant) | Un groupe que vous concevez une seule fois (**Utilitaires → Composants**) et que vous réutilisez dans plusieurs types de page. |

![Le Page Builder avec quatre champs : Price (number), Glaze (select), Photo (mediapicker) et Description (richtext)](../img/shop/product-type-06.png)

Les modifications restent un **brouillon** jusqu'à ce que vous cliquiez sur **Publier**, et chaque version publiée est conservée. Le type **Product** de la boutique est fait de cette façon — voir [Créer un type de page « Product »](shop-product-type.md).

- **Idéal pour :** de nombreuses pages de même forme, qui peuvent évoluer avec le temps — produits, événements, membres de l'équipe, offres d'emploi. La forme peut grandir sans développeur.
- **Le prix à payer :** pas de logique Rust propre à ce type, et les valeurs sont du JSON, pas des colonnes de table. Une page parente écrite en code peut tout de même les lire — c'est ainsi que la page de la boutique affiche le prix et la photo de chaque produit.

### 3. Constructeurs de contenu — les éditeurs construisent la page

Ici, le type de page décide seulement **quels blocs sont autorisés**. Chaque éditeur construit ensuite chaque page avec des blocs, dans l'ordre qu'il veut : cliquez sur **+ Ajouter un bloc**, choisissez un bloc, remplissez-le, déplacez-le vers le haut ou vers le bas.

![La fenêtre « Choose a block » avec Paragraph, Quote, Image et Heading](../img/shop/home-04.png)

Les éléments de construction :

| Élément | Ce que c'est |
|---|---|
| **Stream field** | Un champ d'un type de page qui contient une liste de blocs. Un développeur indique quels blocs il autorise. |
| **Blocs intégrés** | Titre, paragraphe, texte enrichi, image, citation, contenu intégré (vidéo), tableau, code, lien vers une page, document, extrait, formulaire et d'autres encore. |
| **Zone flexible** | La même idée, à l'intérieur d'un type de page construit dans l'administration : le responsable de site indique quels blocs et quels composants sont autorisés. |
| **Composants et blocs personnalisés** | Des blocs que vous concevez vous-même — dans l'administration (composants) ou en code (`register_block!`). |
| **Éléments de la Bibliothèque** | Un contenu écrit une seule fois et affiché sur plusieurs pages, par exemple « Informations de livraison ». Les éditeurs le placent avec le bloc **Snippet**. |

- **Idéal pour :** les pages toutes différentes — pages d'atterrissage, « À propos », articles, pages de campagne.
- **Le prix à payer :** moins de structure. Deux pages du même type peuvent être très différentes, et les données sont plus difficiles à utiliser ailleurs (filtres de recherche, listes, API).

## Comparaison

| | 1. Basé sur un modèle de données | 2. Construit dans l'administration | 3. Constructeurs de contenu |
|---|---|---|---|
| **Qui décide de la forme** | un développeur | un responsable de site | chaque éditeur, page par page |
| **Comment la modifier** | code, migration, déploiement | le Page Builder, puis **Publier** | ajouter, déplacer ou supprimer des blocs |
| **Où sont les données** | dans sa propre table | dans un espace JSON commun à tous les types | dans une liste de blocs (JSON), dans la page |
| **Idéal pour** | les pages dont le code dépend | de nombreuses pages semblables | les pages toutes différentes |
| **Dans la boutique** | Home page, Shop page, Workshop | Product | l'introduction de la page d'accueil |

## Les combiner

Vous n'avez pas à choisir une seule façon pour tout le site. Les trois fonctionnent ensemble :

- un type **basé sur un modèle de données** peut avoir un **Stream field** — le type Home page de la boutique a des champs fixes pour la grande photo et le titre, et une « Introduction » libre faite de blocs ;
- un type **construit dans l'administration** peut avoir une **zone flexible** — des champs fixes pour le prix, une zone libre en dessous ;
- toute page peut afficher des **éléments de la Bibliothèque** : un texte partagé n'est donc écrit qu'une seule fois.

## Deux façons d'afficher les pages

Les trois façons ci-dessus décident **comment une page est créée**. Une autre question est de savoir **qui l'affiche** aux visiteurs :

| | Le CMS l'affiche | Votre propre frontend l'affiche (« headless ») |
|---|---|---|
| **Le HTML vient** | des modèles du projet Rust | d'un site ou d'une application à part — en JavaScript, une application mobile, tout ce qui sait lire du JSON |
| **Le contenu vient** | de la même base de données | de l'API JSON du CMS (`/api/v2/`) |
| **Les éditeurs travaillent dans** | l'administration | la même administration |
| **Aperçu d'un brouillon** | l'aperçu en direct de l'éditeur | l'éditeur montre le vrai frontend, avec un lien d'aperçu de courte durée |

Chaque type de page fonctionne des deux façons — écrit en code, construit dans l'administration ou rempli de blocs. L'API est toujours disponible à côté des pages normales : un même site peut donc laisser le CMS afficher la plupart des pages et envoyer une partie du contenu à une application.

- **Développeurs :** [Une vitrine headless](shop-dev-headless.md) montre la boutique de céramique sur un deuxième site en JavaScript simple, et [Prévisualiser les brouillons sur votre propre frontend](shop-dev-headless-preview.md) ajoute l'aperçu des brouillons.
- **Éditeurs :** rien ne change, à part quelques boutons d'aperçu en plus — voir [Quand votre site a son propre frontend](admin-live-preview.md#quand-votre-site-a-son-propre-frontend).

## Comment choisir

1. **Du code a-t-il besoin des données** (recherche, tri, logique particulière) ? → un type basé sur un modèle de données.
2. **Y aura-t-il beaucoup de pages de même forme**, et des personnes qui ne sont pas développeurs doivent-elles pouvoir changer cette forme ? → construisez le type dans l'administration.
3. **Chaque page est-elle différente** ? → donnez au type un Stream field ou une zone flexible, et laissez les éditeurs construire.
4. **Le site est-il affiché par un autre programme** — une application, ou un site écrit dans un autre langage ? → gardez n'importe laquelle des trois façons, et lisez le contenu depuis l'API.

Si vous hésitez, commencez par un type construit dans l'administration. Vous pourrez le passer en code plus tard, quand vous aurez besoin des pouvoirs supplémentaires.

## Suite

- **Éditeurs :** [Se repérer dans l'administration](admin-find-your-way.md).
- **Tout le monde :** construisez une boutique entière avec les trois façons — [Construire une boutique de céramique, étape par étape](shop-overview.md).
- **Développeurs :** [Bien démarrer](getting-started.md) — un nouveau projet Rustango-CMS à partir d'un dossier vide.
