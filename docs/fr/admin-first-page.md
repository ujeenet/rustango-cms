# Créer et publier votre première page

**Objectif :** créer une page d'accueil et la montrer aux visiteurs.

**Pour qui :** les éditeurs. Aucune connaissance technique n'est nécessaire.

**Durée :** environ 5 minutes.

## Avant de commencer

- Vous savez vous connecter à l'administration. Voir [Se repérer dans l'administration](admin-find-your-way.md).
- Votre compte peut créer des pages. Si vous ne voyez pas **Pages** dans le menu, demandez à la personne qui gère votre site.

## Les mots que vous allez rencontrer

| Mot | Ce qu'il veut dire |
|---|---|
| **Type de page** | La sorte de page, par exemple « Home page » ou « Article ». Chaque type a ses propres champs à remplir. |
| **Titre** | Le nom de la page. Les visiteurs le voient en haut de la page. |
| **Slug** | La dernière partie de l'adresse de la page. Pour la page `www.example.com/about-us`, le slug est `about-us`. |
| **Page racine** | Une page tout en haut de votre site, qui n'est pas à l'intérieur d'une autre page. |
| **Statut** | Indique si les visiteurs peuvent voir la page. **Brouillon** = seules les personnes qui ont accès à l'administration peuvent la voir. **Publié** = tout le monde peut la voir. |

## Étapes

### 1. Ouvrir la liste des pages

Dans le menu de gauche, cliquez sur **Pages**. Sur un nouveau site, la liste est vide.

![L'écran des pages avec le message « No pages yet »](../img/admin-ui/first-page-01.png)

Cliquez sur **+ Nouvelle page racine** en haut à droite.

### 2. Choisir le type de page

Vous voyez une liste de types de page. Pour votre première page, cherchez **Home page** et cliquez sur **Utiliser ce type**.

![La liste des types de page : Error page, Product feed, Sectioned page et Home page](../img/admin-ui/first-page-02.png)

> **Important :** vous ne pourrez pas changer le type de page plus tard. Si vous choisissez le mauvais type, supprimez la page et créez-en une nouvelle.

Les types de votre site peuvent être différents. Choisissez celui qui convient le mieux à votre page. Si vous hésitez, demandez à la personne qui gère votre site.

### 3. Taper le titre

Cliquez dans le champ **Titre** et tapez le nom de la page, par exemple `Welcome to our site`.

Le champ **Slug** se remplit tout seul pendant que vous tapez.

![Le formulaire de nouvelle page avec le titre « Welcome to our site » et le slug « welcome-to-our-site »](../img/admin-ui/first-page-03.png)

### 4. En faire la page d'accueil et la publier

Cette page est votre page d'accueil : elle doit donc s'ouvrir à l'adresse principale de votre site (par exemple `www.example.com`, sans rien après).

1. Cliquez dans le champ **Slug** et effacez tout le texte qu'il contient. Le champ doit être vide.
2. Ouvrez la liste **Statut** et choisissez **Publié**.

![Le même formulaire avec un champ slug vide et le statut « Published »](../img/admin-ui/first-page-04.png)

> **Astuce :** pour toutes les autres pages, gardez le slug. Seule la page d'accueil a un slug vide.
>
> **La page n'est pas prête ?** Gardez le statut **Brouillon**. Vous pourrez publier la page plus tard.

### 5. Enregistrer la page

Cliquez sur **Créer la page** en haut de l'écran.

Vous revenez à la liste des pages. Un message vert en bas indique **Created page "Welcome to our site"**. Votre page est dans la liste, avec **(racine)** et une étiquette verte **PUBLIÉ**.

![La liste des pages avec « Welcome to our site », l'adresse « (root) » et une étiquette verte PUBLISHED](../img/admin-ui/first-page-05.png)

### 6. Regarder votre page

Sur la ligne de votre page, cliquez sur le petit bouton carré avec une flèche (à côté de **Modifier**). Votre page s'ouvre dans un nouvel onglet, telle que les visiteurs la voient.

Ce bouton n'existe que pour les pages publiées.

![La page publique avec le titre « Welcome to our site »](../img/admin-ui/first-page-06.png)

## Vérifier le résultat

- La page est dans la liste **Pages** avec une étiquette verte **PUBLIÉ**.
- Quand vous ouvrez l'adresse principale de votre site, vous voyez votre page.

## En cas de problème

- **L'adresse de la page est `/welcome-to-our-site`, et non l'adresse principale.** Le champ slug n'était pas vide quand vous avez enregistré. Cliquez sur **Modifier**, effacez tout le texte du champ **Slug**, puis cliquez sur **Enregistrer**. L'ancienne adresse fonctionne toujours : elle envoie les visiteurs vers la nouvelle.
- **Vous avez déjà une page d'accueil.** Une seule page racine peut avoir un slug vide. Si vous en créez une deuxième, elle reçoit un slug tiré de son titre.
- **Les visiteurs voient « Page not found ».** Vérifiez le statut. Une page au statut **Brouillon** n'est pas visible pour les visiteurs. Cliquez sur **Modifier**, choisissez **Publié**, puis cliquez sur **Enregistrer**.
- **Vous ne trouvez pas Home page dans la liste des types.** Votre site utilise peut-être d'autres noms. Demandez à la personne qui gère votre site quel type utiliser.

## Suite

[Utiliser l'aperçu en direct](admin-live-preview.md)
