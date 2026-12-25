# Utiliser l'aperçu en direct

**Objectif :** voir à quoi ressemble votre page pendant que vous l'écrivez — sur un ordinateur, une tablette et un téléphone.

**Pour qui :** les éditeurs. Aucune connaissance technique n'est nécessaire.

**Durée :** environ 5 minutes.

## Avant de commencer

- Vous avez une page à modifier. Voir [Créer et publier votre première page](admin-first-page.md).

## Les mots que vous allez rencontrer

| Mot | Ce qu'il veut dire |
|---|---|
| **Aperçu** | Une image de votre page, telle que les visiteurs la verront. Elle n'est pas publique. |
| **Enregistrer** | Garder vos modifications. L'aperçu n'enregistre rien. |

## Étapes

### 1. Ouvrir une page dans l'éditeur

Dans le menu de gauche, cliquez sur **Pages**. Trouvez votre page et cliquez sur **Modifier**.

L'éditeur s'ouvre. À gauche, vous écrivez. À droite, vous voyez l'**aperçu**.

![L'éditeur de page : le formulaire à gauche et l'aperçu de la page à droite](../img/admin-ui/live-preview-01.png)

### 2. Modifier quelque chose et regarder l'aperçu

Tapez dans un champ, par exemple **Titre** ou **Corps**. Au bout d'une seconde, l'aperçu à droite change aussi. Vous n'avez pas besoin d'enregistrer pour le voir.

> **Important :** l'aperçu n'enregistre **pas** votre travail. Quand le résultat vous plaît, cliquez sur **Enregistrer**.

### 3. Voir la page sur un téléphone

En haut à droite, il y a quatre petits boutons avec des dessins d'écrans. Cliquez sur le premier, le **téléphone**. L'aperçu montre maintenant votre page comme sur un téléphone.

![L'éditeur avec le bouton du téléphone sélectionné ; l'aperçu montre une page étroite](../img/admin-ui/live-preview-02.png)

### 4. Voir la page sur une tablette

Cliquez sur le deuxième bouton, la **tablette**. L'aperçu montre votre page à la taille d'une tablette. La page paraît petite, car elle doit tenir dans la place disponible sur votre écran.

![L'éditeur avec le bouton de la tablette sélectionné ; l'aperçu montre une page plus petite et plus large](../img/admin-ui/live-preview-03.png)

Le troisième bouton montre un écran d'**ordinateur**. Avec le quatrième bouton, l'aperçu utilise de nouveau toute la place libre.

### 5. Masquer l'aperçu

Vous avez besoin de plus de place pour écrire ? Cliquez sur **Hide preview** en haut. Le formulaire utilise maintenant tout l'écran.

![L'éditeur sans l'aperçu ; le bouton en haut indique maintenant « Preview »](../img/admin-ui/live-preview-04.png)

Pour revoir l'aperçu, cliquez sur **Preview**.

### 6. Enregistrer vos modifications

Cliquez sur **Enregistrer** en haut de l'écran. Vous revenez à la liste des pages, et un message vert indique **Saved "…"** avec le nom de votre page. Les visiteurs peuvent maintenant voir vos modifications (si la page est publiée).

> **Astuce :** cliquez sur **Enregistrer et continuer la modification** si vous voulez rester dans l'éditeur.

## Quand votre site a son propre frontend

Certains sites ne sont pas affichés par le CMS, mais par un site ou une application à part qui lit le contenu du CMS (un site « headless »). Si votre développeur a mis cela en place, vous voyez deux choses de plus dans l'éditeur :

- **Votre frontend** — au-dessus de l'aperçu, à côté des boutons d'écran, il y a un bouton avec un **globe**. Cliquez dessus : l'aperçu montre votre page dans le vrai site, même si la page est encore un **Brouillon**.
- **Aperçu sur le site** — cliquez sur le bouton **⋮** en haut à droite, puis sur **Aperçu sur le site**. Le vrai site s'ouvre dans un nouvel onglet avec votre page. Seules les personnes qui ont ce lien peuvent voir le brouillon, et le lien cesse de fonctionner au bout d'une heure.

![L'éditeur avec le bouton du globe sélectionné : le vrai site montre le brouillon sous une barre jaune « Preview of a draft »](../img/shop/headless-preview-04.png)

> **Important :** cet aperçu ne peut pas changer pendant que vous tapez. Cliquez sur **Enregistrer et continuer la modification**, puis sur le bouton avec la flèche ronde au-dessus de l'aperçu.

Le vrai site utilise une autre adresse pour une page ? Votre développeur vous demandera peut-être de remplir **Route du frontend** dans l'onglet **Référencement**. Si personne ne vous l'a demandé, laissez ce champ vide.

Comment un développeur met cela en place : [Prévisualiser les brouillons sur votre propre frontend](shop-dev-headless-preview.md).

## Vérifier le résultat

- Quand vous tapez dans le formulaire, l'aperçu change au bout d'une seconde.
- Le bouton du téléphone rend la page étroite.
- Quand vous cliquez sur **Enregistrer**, un message vert **Saved "…"** apparaît.

## En cas de problème

- **L'aperçu ne change pas.** Cliquez sur le bouton avec la flèche ronde en haut à droite pour le recharger.
- **L'aperçu du globe montre l'ancienne version.** Enregistrez d'abord, puis cliquez sur la flèche ronde.
- **Les visiteurs ne voient pas vos modifications.** Vous n'avez pas enregistré, ou la page est un **Brouillon**. Cliquez sur **Enregistrer** et vérifiez que le statut est **Publié**.

## Suite

Retour à [Se repérer dans l'administration](admin-find-your-way.md).
