# Thèmes

Un thème, c'est l'apparence d'un site Rustango-CMS : ses modèles, ses couleurs et ses polices, et, en option, les types de page, les pages d'exemple, les menus et les paramètres du site qui vont avec. Ce guide présente :

1. [Les thèmes de démarrage](#thèmes-de-démarrage) : un nouveau site à l'aspect fini en deux commandes.
2. [Les paquets de thème](#paquets-de-thème) : emporter l'apparence d'un site vers un autre, depuis l'administration ou la ligne de commande.
3. [Les types de page en données et les types de page en code](#types-de-page-en-données-et-types-de-page-en-code) : ce qu'un thème peut et ne peut pas changer, selon la façon dont un site définit ses pages.
4. [La référence des modèles](#référence-des-modèles) et [l'écriture de votre propre thème](#écrire-votre-propre-thème).
5. [La résolution des problèmes](#en-cas-de-problème).

## Thèmes de démarrage

Un thème de démarrage donne à un nouveau site un aspect fini dès son premier lancement : types de page, pages d'exemple, menus d'en-tête et de pied de page, nom du site, couleurs et polices. Tout ce qu'il crée est du contenu ordinaire, que vous modifiez dans l'administration. Il n'y a aucun modèle Rust à écrire.

| Thème | Ce que vous obtenez |
|---|---|
| `blog` | Une page d'accueil, un blog avec des articles datés, À propos et Contact |
| `news` | Des rubriques (World, Technology, Culture) avec des articles, un article à la une par rubrique, À propos et Contact |
| `portfolio` | Une page d'accueil, des projets avec client, année et services, À propos et Contact |
| `blog-portfolio` | Des projets et un blog côte à côte, pour un site personnel |

### Démarrer un site à partir d'un thème

```sh
cargo install rcms-scaffold   # une seule fois
rcms new mysite --dir ~/projects --theme portfolio
cd ~/projects/mysite
cargo run -- quickstart
```

Les commandes sont les mêmes dans bash, zsh et Windows PowerShell. Sous Windows, utilisez `--dir $HOME\projects`.

`quickstart` crée la base de données, un site nommé `demo` et un utilisateur `admin`, puis démarre le serveur. À ce premier lancement, le thème remplit le site vide. Ouvrez <http://demo.localhost:8080/> pour le voir, et <http://demo.localhost:8080/cms-admin/> pour le modifier.

Le thème est appliqué une seule fois par site, et seulement à un site sans pages. Il n'écrase jamais ce qu'un éditeur a fait.

### Quoi modifier, et où

| Pour changer | Allez dans |
|---|---|
| Les textes, les images, les pages d'exemple | **Pages**, dans l'administration du CMS |
| Les champs d'un type de page, et les blocs que propose le champ **Content** | **Types de page**, dans l'administration du CMS |
| Les menus d'en-tête et de pied de page | **Navigation**, dans l'administration du CMS |
| Ce que voient les visiteurs quand une page manque ou en cas d'erreur | **Pages**, dans l'administration du CMS : les pages **Error page**, sous la page d'accueil |
| Le nom du site, le logo et l'icône du navigateur | **Paramètres du site → Identité visuelle**, dans l'administration du CMS (ce sont aussi ceux que montre l'administration) |
| Le slogan, le texte et le badge du pied de page | **Paramètres du site → Site**, dans l'administration du CMS |
| Les couleurs, les polices, l'arrondi des coins | L'administration de Rustango, sur `/admin` → **Themes**, le thème nommé « Starter: … » |
| Un modèle, pour ce site seulement | **Modèles**, dans l'administration du CMS |
| La mise en page de tous les sites du projet | Les fichiers de `templates/` |

### Images d'exemple

Un thème de démarrage remplit ses pages d'exemple d'images : couvertures des projets et des articles, grande image de la page À propos, blocs média et texte, cartes, un diaporama ou une galerie. Ce sont des illustrations originales faites pour Rustango-CMS, que vous êtes libre de garder ou de remplacer. Au premier lancement, elles vont dans la médiathèque du site (**Médias**, dans l'administration du CMS) comme n'importe quel fichier téléversé ; remplacez-en une en choisissant une autre image dans la page, ou supprimez-la dans **Médias** quand plus rien ne l'utilise.

Le logo du site, l'icône du navigateur et le badge du pied de page sont au départ le logo de Rustango-CMS, lui aussi dans la médiathèque. Choisissez votre logo et votre icône sous **Paramètres du site → Identité visuelle**, et le badge du pied de page sous **Paramètres du site → Site**.

Le projet garde ces images dans `theme-media/` et les intègre à son binaire : un site déployé n'a donc besoin d'aucun dossier supplémentaire.

### Pages d'erreur

Chaque thème de démarrage vient avec quatre pages d'erreur, avec sa propre mise en page et ses propres textes :

| Statut | Quand les visiteurs la voient | Adresse de la page elle-même |
|---|---|---|
| 404 | L'adresse ne correspond à aucune page | `/page-not-found` |
| 403 | La page existe, mais ils n'ont pas le droit de la voir | `/access-denied` |
| 500 | Le serveur n'a pas réussi à afficher la page | `/server-error` |
| 503 | Le site est fermé pour maintenance | `/maintenance` |

Ce sont des pages ordinaires du type **Error page**, sous la page d'accueil : vous changez donc leur titre et leur texte dans **Pages**, comme pour toute autre page. Le visiteur reçoit quand même le vrai statut d'erreur, et non `200`. Les pages d'erreur n'apparaissent ni dans les menus ni dans le plan du site, et demandent aux moteurs de recherche de ne pas les indexer. Le modèle `error_page.html` affiche le statut, le titre, le contenu de la page et un lien vers la page d'accueil, à l'intérieur de l'en-tête et du pied de page du site.

Si vous en supprimez une, ce statut revient à une page simple intégrée au CMS.

### Blocs de contenu

Chaque type de page qui a un corps a un champ **Content**. Les éditeurs y ajoutent des blocs, dans l'ordre de leur choix :

| Bloc | Ce qu'il affiche | Options |
|---|---|---|
| **Rich text** | Des paragraphes, des titres, des listes et des liens | |
| **Image** | Une image avec une légende | |
| **Citation** | Une citation avec son auteur | |
| **Embed** | Une vidéo ou un autre média, par son URL | |
| **Hero image** | Une image sur toute la largeur, avec un titre et un texte par-dessus | Un bouton ; hauteur moyenne ou grande. Sans image, la couleur du thème remplit le bloc |
| **Jumbo box** | Un seul grand message sur un fond coloré | Un bouton ; couleur d'accent, douce ou sombre |
| **Media and text** | Une image à côté d'un titre et d'un texte | Image à gauche ou à droite ; un bouton ; une description de l'image |
| **Cards** | Une grille de cartes, chacune avec une image, un titre, un texte et un lien | 2, 3 ou 4 par ligne ; jusqu'à 12 cartes |
| **Slider** | Des diapositives qui défilent sur le côté, chacune avec une image, un titre, un texte et un bouton | Une grande diapositive à la fois, ou plusieurs en ligne ; jusqu'à 20 diapositives |
| **Gallery** | Des images en grille, chacune s'ouvrant en taille réelle | 2, 3 ou 4 par ligne ; une légende par image et une pour la galerie |
| **Appel à l'action** | Un titre, un texte et un bouton | |

**Cards**, **Slider** et **Gallery** contiennent une liste : ajoutez des éléments avec **Add card**, **Add slide** ou **Add picture**, et changez leur ordre ou retirez-les avec les boutons de chaque élément. Une carte sans texte de lien fait de son titre le lien.

Un bouton ou un lien n'apparaît que s'il a à la fois un libellé et un lien. Un lien est une page du site (`/contact`) ou une adresse complète (`https://…`, `mailto:…`, `tel:…`) ; tout le reste est laissé de côté. **Hero image** occupe toute la largeur de la fenêtre ; **Jumbo box**, **Media and text**, **Cards**, **Slider** et **Gallery**, toute la largeur de la page ; les autres blocs, la colonne de lecture. Sur un téléphone, les cartes et les images se rangent en moins de colonnes, et **Media and text** place l'image au-dessus du texte.

Un diaporama défile au doigt, au pavé tactile ou au clavier, et le thème ajoute dessous des boutons précédent et suivant.

**Cards**, **Slider** et **Gallery** font partie de Rustango-CMS : tous les sites peuvent donc les utiliser. Leur HTML porte des classes `rcms-block-*` et n'a aucun style à lui ; c'est `templates/_style.html`, dans le thème, qui les met en forme. **Hero image**, **Jumbo box**, **Media and text** et **Appel à l'action** appartiennent au thème : ils sont définis une seule fois, dans le `themes/_shared/blocks.json` du générateur de projets, et ajoutés à chaque type de page qui a un champ **Content** ; leur HTML est dans `templates/blocks/<key>.html`. Pour offrir un autre bloc aux éditeurs, ajoutez-le au type de page sous **Types de page**, puis ajoutez un `templates/blocks/<key>.html` pour son HTML.

### Les fichiers du projet

| Fichier | Ce que c'est |
|---|---|
| `theme.json` | Ce que le thème crée au premier lancement : types de page, pages, menus, paramètres du site, couleurs |
| `src/theme.rs` | Applique `theme.json` et enregistre le formulaire de paramètres **Site** |
| `templates/` | Les modèles du projet, communs à tous les sites |
| `templates/_base.html` | L'en-tête, les menus et le pied de page, communs à toutes les pages |
| `templates/_style.html` | Les styles communs ; chaque couleur, police et arrondi est une variable du thème |
| `templates/_theme.css.html` | Les styles propres au thème |
| `templates/<type>.html` | Un modèle par type de page, comme `post.html` ou `project.html` |
| `templates/blocks/` | Le HTML des blocs de contenu propres au thème |
| `templates_tenants/<site>/` | Les modèles propres à un site, qui l'emportent sur `templates/` pour ce site. L'éditeur **Modèles** et l'écran **Thème du site** de l'administration écrivent ici. |

## Paquets de thème

Un paquet de thème est un seul fichier `.zip`. Il contient les modèles d'un site et un `theme.json` avec ses types de page, ses couleurs et ses paramètres, et, en option, ses pages et ses menus. Faites-en un à partir d'un site, puis installez-le sur un autre pour lui donner la même apparence.

### Ce que contient un paquet

| | Dans le paquet ? |
|---|---|
| Les modèles | **Oui**, tous les modèles avec lesquels le site s'affiche |
| Les couleurs et les polices | **Oui**, la ligne du thème par défaut du site |
| Les paramètres du site (nom, slogan, pied de page) | **Oui** |
| Les types de page créés dans l'administration, ou par un thème de démarrage | **Oui**, avec leurs champs et leurs blocs de contenu |
| Les types de page définis en code Rust | **Non** : seulement leurs modèles. Ces types existent partout où ce code tourne. |
| Les pages et les menus | **Seulement si vous le demandez** (« Inclure les pages et les menus », ou `theme pack` sans `--no-pages`), et seulement les pages des types ci-dessus |
| Les pages des types de page en code, et les liens de menu vers elles | **Non** |
| Les images et les documents | **Non**. Le texte voyage ; les champs image arrivent vides. |
| Les utilisateurs, les rôles, les envois de formulaire, les statistiques | **Non**. Un paquet est une apparence, pas une sauvegarde. |

### Depuis l'administration : Conception → Thème du site

**Thème du site** se trouve dans la barre latérale de l'administration du CMS, sous **Conception**, pour les superutilisateurs.

- **Apparence actuelle** montre le thème installé, les couleurs du site, et combien de modèles sont propres à ce site.
- **Télécharger comme thème** télécharge le paquet. Cochez **Inclure les pages et les menus** pour ajouter le contenu.
- **Installer un thème** : téléversez un `.zip`, vérifiez l'aperçu, puis cliquez sur **Installer le thème**. L'aperçu indique :
  - si le thème va créer des pages (site vide) ou seulement changer l'apparence (site avec du contenu) ;
  - chaque type de page qu'il apporte : **Nouveau**, **Utilise le modèle du thème** ou **Conservé tel que défini dans le code** ;
  - chaque modèle qu'il apporte : **Nouveau** ou **Remplace** ;
  - tout type de page utilisé dont le modèle manquerait ensuite.
- **Restaurer l’apparence précédente** remet les modèles et les couleurs d'avant la dernière installation, et rend à chaque type de page le modèle qu'il utilisait. Cliquez de nouveau pour revenir à la nouvelle apparence.

L'administration installe les modèles dans le dossier de modèles **propre à ce site** (`templates_tenants/<site>/`). Ils prennent effet immédiatement, sans redémarrage, et les autres sites du même serveur gardent leur apparence.

### Depuis la ligne de commande

```sh
cargo run -- theme pack mysite.zip               # l'apparence, plus les pages, les menus et les paramètres
cargo run -- theme pack mylook.zip --no-pages    # l'apparence seule
cargo run -- theme check mysite.zip              # est-ce un paquet valide ?
cargo run -- theme install mysite.zip            # l'installer
```

Ajoutez `--site <name>` quand le projet sert plus d'un site.

La ligne de commande travaille sur le dossier `templates/` du **projet**, pas sur les modèles propres à un site :

- `theme pack` empaquette `templates/`. Les modèles qu'un site a personnalisés dans l'administration n'y sont pas ; pour ceux-là, utilisez le téléchargement de l'administration.
- `theme install` écrit dans `templates/` : la nouvelle apparence s'applique donc à **tous les sites** du projet. La commande copie d'abord le dossier dans `templates.bak-<date>`. Redémarrez ensuite le serveur pour charger les nouveaux modèles.

Utilisez l'administration pour changer un seul site ; utilisez la ligne de commande pour changer un projet, par exemple dans un script de déploiement.

### Ce que fait l'installation

| Le site où vous installez | Ce qui se passe |
|---|---|
| **Vide** (encore aucune page) | Tout le contenu du paquet est créé : types de page, pages, menus, paramètres du site et couleurs, exactement comme avec un thème de démarrage. |
| **A du contenu** | Seule l'apparence change. Les types de page qui manquent au site sont ajoutés. Les types de page créés dans l'administration, ou par un thème, s'affichent avec les modèles du paquet ; leurs champs et leur contenu ne sont pas touchés. Les types de page définis en code gardent le modèle que leur code nomme. Les couleurs du paquet deviennent celles du site par défaut. Les pages d'erreur du paquet sont ajoutées pour chaque statut où le site n'en a pas ; les pages d'erreur du site restent. Les autres pages, les menus et les paramètres du site restent tels quels. |

Les modèles sont fusionnés, jamais supprimés. Les fichiers du paquet remplacent ceux du même nom, et tous les autres restent : les pages d'un type que le paquet ne connaît pas gardent donc leur modèle.

## Types de page en données et types de page en code

Un site Rustango-CMS définit ses types de page de l'une de ces deux façons, et les thèmes les traitent différemment.

| | Types de page en données | Types de page en code |
|---|---|---|
| Définis | Dans l'administration, sous **Types de page**, ou par un thème de démarrage | En Rust, avec `#[derive(PageType)]` ou un handler de type de page |
| Leurs champs arrivent dans les modèles sous | `builder.<field>` | `extension.<field>` |
| Un paquet de thème emporte | Le type, ses champs, son modèle et, en option, ses pages | Seulement son modèle |
| Installation sur un site qui n'a pas le type | Crée le type | Impossible : le type a besoin du code Rust |

### Sites construits sur des types de page en données

Les thèmes de démarrage et les sites construits dans l'administration utilisent des types de page en données. Chaque thème fonctionne sur chacun de ces sites : les quatre thèmes de démarrage partagent les mêmes types de page (Home, Page, Blog, Post, Section, Article, Projects, Project), et passer de l'un à l'autre conserve donc tout le contenu.

### Sites construits sur des types de page en code

Les sites dont les types de page sont des modèles Rust (par exemple un projet créé avec `rcms new --template blog`) peuvent partager une apparence **entre sites d'un même projet**, qui font tourner le même code :

1. Sur le site source, personnalisez des modèles dans **Modèles**, puis **Thème du site → Télécharger comme thème**.
2. Sur le site cible, **Thème du site → Installer un thème**.
3. Les pages de la cible s'affichent maintenant avec les modèles de la source, et gardent leur propre contenu. Un type de page en code utilise le modèle que son code nomme, comme `article_page.html`, et c'est le fichier de ce nom dans le paquet qui est installé.

Les pages des types de page en code ne voyagent pas dans un paquet : créez-les sur le site cible, ou copiez le site avec une sauvegarde.

Un thème fait pour des types de page en données, comme un thème de démarrage, ne change un site à types en code que là où ses modèles sont utilisés. Un modèle lu par `extension.<field>` ne va pas avec un modèle de thème qui lit `builder.<field>`, et une page dont le modèle n'étend pas le `_base.html` du thème garde son ancienne apparence.

### Modèles qui dépendent des données du site

Un modèle qui nomme quelque chose d'enregistré sur le site source ne l'affiche que sur une cible qui a la même chose :

- un extrait : `cms_snippet(slug="promo")` ;
- un menu : `menu(slug="header")` ;
- un groupe de paramètres du site : `site_setting(scope="site")` ;
- un id d'image fixe : `rcms_image_url(media_id=12, …)`.

Les thèmes de démarrage utilisent les menus `header` et `footer` et le groupe de paramètres `site`, que leur installation crée.

### Voir quel modèle affiche quoi

Un administrateur peut activer **Préférences → Modèles sur le site → Afficher les modèles sur le site** dans l'administration du CMS. Tant que l'option est active et que vous parcourez le site public (en étant connecté), le bouton **Modèles** de la barre d'administration (en bas à droite) ouvre un panneau qui liste le modèle de la page, la mise en page qu'il étend et le modèle de chaque bloc de la page, chacun avec sa provenance :

| Source | Signification | Pour le changer |
|---|---|---|
| This site's copy | Un modèle personnalisé pour ce site | **Modèles**, dans l'administration du CMS (le lien **Modifier**) |
| Project templates/ folder | Le fichier du projet lui-même, dans `templates/` | **Modèles** (personnalisez-le pour ce site) ou le fichier lui-même |
| Built into Rustango-CMS | Un modèle fourni avec le CMS, comme **Cards**, **Slider** ou **Gallery** | Mettez-le en forme depuis `templates/_style.html` |

Passer la souris sur un bloc de la page l'entoure et affiche le nom de son modèle. Vous seul le voyez ; les visiteurs jamais, et les pages affichées ainsi ne sont pas mises en cache.

## Référence des modèles

Ce que reçoit le modèle d'une page :

| Nom | Ce que c'est |
|---|---|
| `page` | La page : `title`, `url_path`, `seo_title`, `seo_description`, `depth`, … |
| `builder` | Les champs d'un type de page en données, par exemple `builder.excerpt` |
| `extension` | Les champs d'un type de page en code, par exemple `extension.body_markdown` |
| `children` | Les pages enfants en ligne, chacune avec ses propres valeurs `builder` |
| `ancestors` | Les pages au-dessus de celle-ci, en partant de la racine |
| `theme_css` | Les couleurs et les polices du site sous forme de variables CSS : `{{ theme_css \| safe }}` |
| `theme_font_url` | L'URL de la feuille de style des polices web du thème, s'il y en a |
| `theme_default_mode` | `light`, `dark` ou `system` |
| `LANG`, `DIR` | La langue de la page et le sens du texte |

Et les fonctions qu'il peut appeler :

| Fonction | Ce qu'elle renvoie |
|---|---|
| `stream_render(name="body")` | Un champ **Content** converti en HTML |
| `menu(slug="header")` | Un menu de **Navigation** : `items`, chacun avec `label`, `url`, `is_active`, `children` |
| `auto_menu(parent_id=…, depth=1)` | Les enfants d'une page qui sont affichés dans les menus |
| `site_setting(scope="site")` | Un groupe de paramètres, par exemple `.name` |
| `language_switcher()` | La page dans chaque langue : `code`, `url`, `is_current` |
| `rcms_image_url(media_id=…, filter="width-800")` | L'URL d'une image à une taille donnée |

Les variables de couleur du thème sont `--color-bg`, `--color-surface`, `--color-text-primary`, `--color-text-secondary`, `--color-text-muted`, `--color-border`, `--color-link`, `--font-heading`, `--font-body`, `--radius-sm`, `--radius-md`, `--radius-lg`, `--shadow-sm`, `--shadow-md` et `--shadow-lg`.

## Écrire votre propre thème

N'importe quel site peut devenir un thème : téléchargez-le depuis **Thème du site**, et vous avez un paquet. Pour en écrire un à la main, un thème est un `theme.json` et des modèles :

```json
{
  "name": "My theme",
  "site": { "tagline": "…", "footer": "…" },
  "branding": { "site_name": "My site" },
  "theme": { "base": "paper", "slug": "my-theme", "name": "My theme",
             "tokens": { "color_link": "#2f6fdd", "font_heading": "Georgia, serif" } },
  "page_types": [ { "type_name": "Page", "verbose_name": "Page", "template": "page.html",
                    "parents": [], "children": ["Page"], "schema": { "nodes": [] } } ],
  "pages": [ { "key": "home", "type": "Page", "title": "Home", "slug": "" } ],
  "menus": [ { "slug": "header", "name": "Header", "items": [ { "page": "home" } ] } ],
  "error_pages": [ { "status": 404, "title": "Page not found", "slug": "page-not-found",
                     "body": [ { "type": "paragraph", "value": { "body": "Nothing here. Try the home page." } } ] } ]
}
```

| Champ | Ce qu'il contient |
|---|---|
| `name` | Le nom du thème, affiché dans **Thème du site** |
| `site` | Les paramètres `site` : `tagline`, `footer`, `footer_logo` |
| `branding` | Paramètres du site → Identité visuelle, là où le site n'a encore rien : `site_name`, `logo`, `favicon` (images sous la forme `"@media:<key>"`) |
| `theme.base` | Une palette intégrée comme point de départ : `paper`, `ink`, `slate`, `forest`, `sunset`, `lumina`, `aurora-violet` ou `editor-classic` |
| `theme.tokens` | Toute couleur, police, tout arrondi ou toute ombre de la palette à remplacer, par son nom (`color_link`, `font_heading`, `font_url`, `radius_md`, …) |
| `page_types[].schema` | Un schéma du constructeur de pages, le même document que celui que modifie le constructeur de **Types de page** |
| `page_types[].parents`, `children` | Les types de page sous lesquels celui-ci peut se trouver, et ceux qu'il peut contenir |
| `pages` | Une page racine, la page d'accueil (`"slug": ""`), avec toutes les autres pages imbriquées dans `children` |
| `pages[].key` | Un nom que les menus utilisent pour désigner la page |
| `pages[].data` | Les valeurs des champs de la page. Un champ **Content** est une liste de blocs : `{ "type": "rich_text", "value": { "body": "<p>…</p>" } }` |
| `pages[].in_menu` | Affiche la page dans les menus automatiques |
| `menus[].items` | Des liens : `{ "page": "<key>" }`, `{ "label": "…", "url": "https://…" }`, ou un titre `{ "label": "…", "children": [ … ] }` |
| `media` | Les images que le contenu utilise : `key`, `file` (un simple nom de fichier), `title` et `alt`. Les données des pages et les valeurs des blocs en désignent une par `"@media:<key>"` ; [`starter::apply_with_media`](https://docs.rs/rustango-cms/latest/rustango_cms/starter/fn.apply_with_media.html) enregistre les fichiers fournis dans la médiathèque et met leurs ids à la place. Une image qui n'est pas fournie laisse le champ vide |
| `error_pages` | Les pages affichées en cas d'erreur : `status` (404, 403, 500 ou 503, une seule fois chacun), `title`, `slug` (par défaut `error-<status>`) et `body`, une liste de blocs `heading`, `paragraph`, `image`, `quote`, `embed`, `code` ou `raw_html`. Elles sont créées sous la page d'accueil et s'affichent avec `error_page.html` |

Pour vérifier un paquet ou un `theme.json` sans base de données, lancez `cargo run -- theme check <file>`, ou appelez `rustango_cms::starter::parse` sur son contenu.

Pour faire un paquet à la main, compressez en zip le `theme.json`, placé au premier niveau, avec les modèles dans un dossier `templates/`.

## Limites et sécurité

- **Seuls les superutilisateurs** peuvent télécharger ou installer dans l'administration. Les modèles d'un thème s'exécutent sur le serveur et peuvent appeler toutes les fonctions de modèle du site : n'installez donc que des paquets venant de personnes en qui vous avez confiance.
- Un paquet peut contenir au plus 500 fichiers et 8 Mo une fois décompressé, et seulement des fichiers texte. La limite de téléversement est de 10 Mo.
- Les chemins d'un paquet ne peuvent pas sortir du dossier des modèles : les noms contenant `..` et les chemins absolus sont refusés.
- Tous les modèles d'un paquet sont vérifiés avant que le premier ne soit écrit. Si l'un d'eux a une erreur, rien n'est installé.

## En cas de problème

| Ce que vous voyez | Pourquoi, et que faire |
|---|---|
| **Thème du site** indique que les modèles par site ne sont pas configurés | Le projet ne met pas en place les modèles par site dans `src/main.rs`. Les projets créés avec `rcms new` 0.4 ou plus récent le font. Dans un projet plus ancien, construisez un `TenantTemplates`, faites-en l'`install` et passez-le à `PublicRouter::tenant_templates_shared` ; voir le `main.rs` d'un projet généré récemment. |
| Une page répond par une erreur après une installation | Son type de page utilise un modèle que le site n'a pas. L'aperçu (et `theme install`) liste ces types de page ; restaurez l'apparence précédente, ou ajoutez le modèle manquant dans **Modèles**. |
| Certaines pages ne changent pas d'apparence | Leurs modèles n'étendent pas le `_base.html` du thème, ou elles appartiennent à un type de page en code dont le paquet ne remplace pas le modèle. Voir [Sites construits sur des types de page en code](#sites-construits-sur-des-types-de-page-en-code). |
| Des images manquent après une installation | Les images ne font pas partie d'un paquet. Choisissez-les de nouveau dans les champs image des pages. |
| `theme install` a fonctionné, mais rien n'a changé | La ligne de commande écrit dans le `templates/` du projet. Redémarrez le serveur. Un site qui a ses propres modèles dans `templates_tenants/<site>/` les garde, car les modèles propres à un site l'emportent. |
| Le téléversement indique que le paquet ne peut pas être installé | L'aperçu nomme le problème : un `theme.json` manquant, un fichier hors de `templates/`, un schéma de type de page non valide, ou une archive trop grosse. |
