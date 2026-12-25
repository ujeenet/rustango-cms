# Être trouvé sur Google

**Objectif :** aider Google et les réseaux sociaux à bien présenter votre boutique : de bons titres et de bonnes descriptions, des images de partage, un plan du site, et aucun lien cassé quand vous renommez une page.

**Pour qui :** les propriétaires de boutique et les éditeurs. Aucune connaissance technique n'est nécessaire.

**Durée :** environ 15 minutes.

Voici le chapitre 11 de [Construire une boutique de céramique, étape par étape](shop-overview.md).

## Avant de commencer

- Vous avez fait les chapitres [1](shop-brand.md) à [10](shop-order-form.md).

## Les mots que vous allez rencontrer

| Mot | Ce qu'il veut dire |
|---|---|
| **SEO** | « Search engine optimisation », l'optimisation pour les moteurs de recherche : de petites choses qui aident Google à comprendre et à montrer vos pages. |
| **Titre SEO** | Le titre que Google affiche dans ses résultats. Il peut être plus long que le titre de la page. |
| **Description SEO** | Une ou deux phrases que Google affiche sous le titre. |
| **Image de partage** | La photo qui s'affiche quand quelqu'un partage la page sur les réseaux sociaux ou dans une messagerie. |
| **Plan du site** (sitemap) | Une liste de toutes vos pages, que Google lit. Le CMS la crée pour vous. |
| **Redirection** | Une règle qui envoie les visiteurs d'une ancienne adresse vers une nouvelle. |

## Ce que le CMS fait déjà pour vous

Vous n'avez rien à faire pour ceci :

- **Plan du site** — chaque page publiée est listée dans `/sitemap.xml`, avec son adresse complète et la date de sa dernière modification.
- **robots.txt** — à l'adresse `/robots.txt`, il indique aux moteurs de recherche où se trouve le plan du site et les tient à l'écart de l'administration.
- **Images de partage** — si vous ne choisissez pas d'image de partage, la page utilise sa première photo (pour un produit : sa photo ; pour la page d'accueil : la grande photo).
- **Titres des pages** — chaque page a un `<title>`, composé du titre de la page et du nom de la boutique.

![Le plan du site : une liste des adresses des pages de la boutique, avec des dates](../img/shop/seo-04.png)

## Étapes

### 1. Regarder les contrôles SEO

Ouvrez un produit, par exemple **Moon jar**, et cliquez sur l'onglet **SEO** (l'icône avec une petite liste, en haut de l'éditeur). Le CMS contrôle la page et liste ce qu'il faut améliorer.

![L'onglet SEO de Moon jar : un avertissement — aucune méta-description](../img/shop/seo-01.png)

Ici, il y a un avertissement : la page n'a pas de description, Google en inventerait donc une à partir du texte de la page.

### 2. Écrire le titre et la description SEO

Cliquez sur l'onglet **Référencement** (l'icône de partage) et remplissez :

| Champ | Exemple | Conseil |
|---|---|---|
| **Titre SEO** | `Moon jar — handmade blue stoneware jar` | Dites ce que c'est. Restez sous 60 caractères environ. |
| **Description SEO** | `A round stoneware jar with a milky blue glaze and purple splashes from the kiln. Made by hand at Clay & Kiln. One of a kind.` | Une ou deux phrases complètes. Jusqu'à 200 caractères ; Google en affiche environ 155. |

![L'onglet Référencement avec le titre SEO et la description SEO remplis](../img/shop/seo-02.png)

En dessous :

- **Autoriser les moteurs de recherche à indexer cette page** — laissez la case cochée. Décochez-la seulement pour les pages que Google ne doit pas montrer (une page de remerciement, par exemple).
- **Priorité du plan du site** — gardez `0.5`. Ce n'est qu'une indication.

Cliquez sur **Enregistrer et continuer la modification**.

### 3. Contrôler de nouveau

Cliquez encore sur l'onglet **SEO**. Il indique **Aucun problème de contenu ou de SEO détecté.**

![L'onglet SEO : « Aucun problème de contenu ou de SEO détecté. »](../img/shop/seo-03.png)

L'onglet du navigateur affiche maintenant votre titre SEO, et Google utilisera le titre et la description lors de sa prochaine visite.

> **Image de partage :** aucune image de partage n'est choisie pour ce produit, c'est donc sa photo qui sert. Pour utiliser une autre photo, choisissez-la sous **Partage social → Image OG** dans l'onglet **Référencement** (voir [La page de la boutique](shop-shop-page.md), étape 3).

### 4. Renommer une page sans casser les liens

La boutique veut vendre le bol blanc comme saladier. Changer son adresse est sans danger : le CMS fait en sorte que l'ancienne adresse fonctionne toujours.

1. Ouvrez **White serving bowl**.
2. Remplacez le **Titre** par `White salad bowl` et le **Slug** par `white-salad-bowl`.
3. Cliquez sur **Enregistrer**.

![L'éditeur avec le titre « White salad bowl » et le slug « white-salad-bowl »](../img/shop/seo-05.png)

Ouvrez maintenant l'ancienne adresse, `/shop/white-serving-bowl`. Le navigateur va tout seul à `/shop/white-salad-bowl`.

Allez dans **Redirections**, dans le menu de gauche. Le CMS a ajouté une règle : de l'ancienne adresse vers la page, **301 PERMANENTE**, avec la note *Automatic: the page was renamed or moved.* (automatique : la page a été renommée). L'icône de chaîne signifie que la règle suit la page : si vous la renommez encore, la règle mène toujours au bon endroit. Déplacer une page sous une autre ajoute le même type de règle, pour la page et pour chaque page publique placée dessous.

![La liste des redirections avec la règle automatique de /shop/white-serving-bowl vers /shop/white-salad-bowl](../img/shop/seo-06.png)

> **301 ou 302 ?** Une redirection **301 (permanente)** dit à Google que la page a déménagé pour de bon : Google met alors ses résultats à jour. N'utilisez une **302 (temporaire)** que si l'ancienne adresse doit revenir.

### 5. Ajouter vous-même une redirection

Vos prospectus portent l'adresse `clayandkiln.example/pottery`, mais la boutique est à `/shop`. Envoyez ces visiteurs vers la bonne page :

1. Dans **Redirections**, cliquez sur **+ Ajouter une redirection**.
2. **Chemin source :** `/pottery`
3. **Vers la page :** cliquez sur **Choisir une page…** et choisissez **Shop**. Le **Chemin de destination** se remplit tout seul.
4. Laissez **Permanente (301)** coché. **Note :** `Old address on our flyers`.
5. Cliquez sur **Créer une redirection**.

![Le formulaire d'ajout d'une redirection : de /pottery vers la page Shop, permanente, avec une note](../img/shop/seo-07.png)

> **Vers la page ou Chemin de destination ?** Choisissez une page quand c'est possible : la redirection suit alors la page, même si elle est renommée. Tapez un **Chemin de destination** seulement pour les adresses qui ne sont pas des pages, ou pour d'autres sites (`https://…`).

## Vérifier le résultat

- Sur la page Moon jar, l'onglet du navigateur affiche **Moon jar — handmade blue stoneware jar · Clay & Kiln**.
- `/shop/white-serving-bowl` et `/pottery` mènent tous deux aux bonnes pages.
- `/sitemap.xml` contient **white-salad-bowl**, et non l'ancienne adresse.

## En cas de problème

| Problème | Que faire |
|---|---|
| Google affiche encore l'ancien titre. | Google visite les pages tous les quelques jours ou toutes les quelques semaines. Votre modification apparaîtra après sa prochaine visite. |
| Une redirection ne fait rien. | Une page en ligne au **Chemin source** l'emporte sur la redirection. Modifiez ou dépubliez cette page, ou cochez **Appliquer même lorsqu'une page publiée existe à ce chemin**. |
| Deux règles pour la même ancienne adresse. | C'est impossible : chaque **Chemin source** ne peut avoir qu'une seule règle. Modifiez celle qui existe. |
| L'aperçu d'un partage n'affiche pas d'image. | Choisissez une **Image OG** dans l'onglet **Référencement**, ou donnez une photo à la page. |

## Suite

[Chapitre 12 — Une deuxième langue](shop-second-language.md)
