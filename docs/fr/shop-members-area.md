# Un espace membres

**Objectif :** montrer une page **Trade prices** (tarifs professionnels) uniquement aux cafés et aux magasins qui achètent chez vous, et leur permettre de s'inscrire sur le site.

**Pour qui :** les propriétaires de boutique et les éditeurs. Aucune connaissance technique n'est nécessaire.

**Durée :** environ 25 minutes.

Voici le chapitre 13 de [Construire une boutique de céramique, étape par étape](shop-overview.md).

## Avant de commencer

- Vous avez fait les chapitres [1](shop-brand.md) à [8](shop-menu.md).
- Vous voyez **Utilisateurs et rôles → Utilisateurs** et **Utilisateurs et rôles → Rôles** dans le menu de gauche. Si ce n'est pas le cas, adressez-vous à la personne qui gère votre site.

## Les mots que vous allez rencontrer

| Mot | Ce qu'il veut dire |
|---|---|
| **Membre** | Un visiteur qui a un compte sur votre site. Les membres se connectent sur le site, pas dans l'administration. |
| **Rôle** | Un nom pour un groupe de personnes, par exemple **Trade customer** (client professionnel). Vous donnez des rôles aux personnes. |
| **Confidentialité** | Qui peut voir une page : tout le monde, les personnes connectées, certains rôles, ou les personnes qui ont un mot de passe. |
| **Page d'erreur** | La page que voient les visiteurs quand quelque chose ne va pas, par exemple quand ils n'ont pas le droit d'ouvrir une page (erreur 403). |

## Comment ça marche

1. Vous créez un rôle, **Trade customer**.
2. Vous créez la page **Trade prices** et vous réglez sa confidentialité sur **Membres de rôles spécifiques → Trade customer**.
3. Le propriétaire d'un café ouvre la page. Le site lui demande de se connecter ou de créer un compte.
4. Vous vérifiez le nouveau compte et vous lui donnez le rôle. À partir de là, cette personne voit la page.

Les personnes qui s'inscrivent n'ont **aucun** accès à l'administration. Un rôle leur ouvre seulement des pages.

## Étapes

### 1. Créer le rôle

1. Dans le menu de gauche, ouvrez **Utilisateurs et rôles → Rôles** et cliquez sur **+ Nouveau rôle**.
2. **Nom :** `Trade customer`.
3. **Description :** `Cafés and shops that buy for resale. Can see the trade prices page. No access to the admin.`
4. Laissez toutes les permissions **décochées**. Les clients professionnels ne font que lire une page ; ils ne travaillent pas dans l'administration.
5. Cliquez sur **Créer un rôle**, en bas.

![Le formulaire Nouveau rôle : nom Trade customer, une description, et le tableau des permissions sans aucune case cochée](../img/shop/mem-01.png)

### 2. Créer la page Trade prices

1. Dans le menu de gauche, cliquez sur **Pages**. Sur la ligne de **Home**, cliquez sur **⋮**, puis sur **+ Page enfant**.
2. Repérez **Content page** et cliquez sur **Utiliser ce type**. **Titre :** `Trade prices`. Cliquez sur **Créer et continuer la modification**.
3. Sous **Corps**, ajoutez un bloc **Heading** (`Prices for cafés and shops`) et un bloc **Paragraph** avec vos conditions, par exemple :

```text
Trade customers pay **30% less** than the prices in the shop.

- Minimum order: **6 pieces** (any mix).
- Tea bowls and cups from **€28**, vases and jars from **€63**.
- Delivery in **2–3 weeks**; we pack for restaurants and shop shelves.

To order, use the form on any product page and write **TRADE** in the message. We send an invoice with the trade price.
```

4. Réglez **Statut** sur **Publié** et cliquez sur **Enregistrer et continuer la modification**.

![L'éditeur de Trade prices : le bloc Paragraph avec les conditions professionnelles, et l'aperçu à droite](../img/shop/mem-02.png)

### 3. Rendre la page privée

1. Dans l'éditeur, cliquez sur l'onglet **Confidentialité** (l'icône de cadenas).
2. **Qui peut voir cette page :** choisissez **Membres de rôles spécifiques**.
3. Sous **Rôles autorisés**, cochez **Trade customer**.
4. Cliquez sur **Enregistrer la confidentialité**, puis sur **Confirmer**.

![L'onglet Confidentialité : Membres de rôles spécifiques, avec Trade customer coché](../img/shop/mem-03.png)

Un message indique **Seuls les rôles choisis peuvent désormais voir cette page.** L'étiquette avec un cadenas, à côté de **Confidentialité**, montre la règle.

Une fois la page privée, seules les personnes qui peuvent la publier peuvent changer qui la voit, ou la déplacer hors d'une page privée.

> **Les pages en dessous suivent.** Si vous ajoutez plus tard des pages sous **Trade prices** (une liste de prix par produit, par exemple), elles sont privées elles aussi.

### 4. Afficher le nom de votre boutique sur la page de connexion

Les visiteurs qui ouvrent la page sont envoyés vers une page de connexion. Elle affiche le nom de votre site :

1. Ouvrez **Paramètres du site** (sous **Site**).
2. Sous **Identité visuelle**, tapez le **Nom du site** : `Clay & Kiln`.
3. Cliquez sur **Enregistrer l'identité visuelle**. Vous pouvez aussi téléverser votre logo ici.

![Paramètres du site → Identité visuelle avec le nom du site Clay & Kiln](../img/shop/mem-10.png)

### 5. Ce que voit le propriétaire d'un café

Ouvrez la boutique dans une fenêtre de navigation privée (pour ne pas être connecté) et allez à `/trade-prices`. Le site vous demande de vous connecter :

![La page de connexion des membres : Clay & Kiln, Bon retour, e-mail et mot de passe, Créer un compte, et un lien Retour à Clay & Kiln](../img/shop/mem-04.png)

Un nouveau client professionnel clique sur **Créer un compte**, tape son nom, son e-mail et un mot de passe (au moins 8 caractères), le retape sous **Confirmer le mot de passe**, puis clique sur **Créer un compte** :

![Le formulaire Créez votre compte, rempli pour Café Lune](../img/shop/mem-05.png)

Ce client est connecté aussitôt, mais il n'a pas encore le rôle **Trade customer** : la page lui reste donc fermée.

### 6. Écrire une page « pas encore » accueillante

Sans page de votre part, ces clients voient un simple message **403 — Access denied**. Dites-leur plutôt ce qui va se passer :

1. Ajoutez une autre page enfant à **Home** (**⋮ → + Page enfant**) et choisissez **Error page**. **Titre :** `Trade customers only`. Cliquez sur **Créer et continuer la modification**.
2. **Status code :** choisissez **403 — Forbidden**.
3. Sous **Corps**, ajoutez un bloc **Heading** (`This page is for trade customers`) et un bloc **Paragraph**, par exemple : `Thank you for signing up! We check new trade accounts by hand, usually within one working day. You get an email when your account is ready.`
4. Réglez **Statut** sur **Publié** et enregistrez.

![L'éditeur de la page d'erreur : code de statut 403 — Forbidden, les blocs du corps et l'aperçu](../img/shop/mem-11.png)

Un visiteur connecté qui n'a pas le rôle voit maintenant votre page, avec le design de votre boutique :

![La page 403 de la boutique : Trade customers only, This page is for trade customers, et le texte](../img/shop/mem-06.jpg)

> **Une page par code de statut.** La plus ancienne page d'erreur publiée pour le code 403 sert pour toutes les pages privées que le visiteur n'a pas le droit d'ouvrir. Les pages d'erreur n'apparaissent ni dans les menus ni dans le plan du site.

### 7. Donner le rôle au café

1. Ouvrez **Utilisateurs et rôles → Utilisateurs**. Les nouveaux membres sont dans la liste, avec leur e-mail et sans rôle.

![La liste des utilisateurs : bonjour@bistro-soleil.example sans rôle, hello@cafe-lune.example avec Trade customer, et owner](../img/shop/mem-07.png)

2. Cliquez sur **Modifier** à côté du café.
3. Sous **Rôles**, cochez **Trade customer**. Ne cochez pas **Superutilisateur du locataire**.
4. Cliquez sur **Enregistrer**.

![Le formulaire Modifier l'utilisateur : e-mail hello@cafe-lune.example et le rôle Trade customer coché](../img/shop/mem-08.png)

### 8. Ajouter la page au menu

1. Ouvrez **Navigation → Main menu**.
2. Dans l'onglet **Pages**, cliquez sur le **+** à côté de **Trade prices**.
3. Cliquez sur **Enregistrer le menu**.

![Le menu principal avec Shop, Tea bowls, Vases et Trade prices](../img/shop/mem-09.png)

Les visiteurs ne voient pas cet élément : un menu laisse de côté les pages que le visiteur n'a pas le droit d'ouvrir. Les clients professionnels, eux, le voient.

## Vérifier le résultat

- Dans une fenêtre privée, `/trade-prices` vous demande de vous connecter, et le menu montre seulement **Shop**, **Tea bowls** et **Vases**.
- Connecté en tant que membre **sans** le rôle, vous voyez votre page **Trade customers only**.
- Connecté en tant que café, vous voyez les prix et l'élément de menu **Trade prices** :

![La page Trade prices telle que le café la voit, avec Trade prices dans le menu](../img/shop/mem-12.jpg)

## En cas de problème

| Problème | Que faire |
|---|---|
| Le café voit encore **Trade customers only**. | Vérifiez que **Trade customer** est coché sous **Rôles** dans la fiche de cet utilisateur, et que vous avez cliqué sur **Enregistrer**. Il faut peut-être aussi que le café recharge la page. |
| Tout le monde peut voir la page. | Ouvrez l'onglet **Confidentialité** : il doit indiquer **Membres de rôles spécifiques**, avec **Trade customer** coché. Cliquez de nouveau sur **Enregistrer la confidentialité**. |
| La page de connexion affiche un mauvais nom. | Réglez **Nom du site** sous **Paramètres du site → Identité visuelle**. |
| Un membre peut ouvrir l'administration. | Seules le peuvent les personnes dont un rôle a la permission **Accéder à l'administration CMS**, ou qui sont **Superutilisateur du locataire**. Retirez ce rôle ou décochez **Superutilisateur du locataire**. |
| Vous voulez bloquer l'accès de quelqu'un. | Ouvrez la fiche de cet utilisateur et cliquez sur **Désactiver**. Cette personne est déconnectée partout, et devra se reconnecter si vous réactivez son compte plus tard. Ses clés MCP sont supprimées définitivement. |

## Pour les développeurs

- **La connexion et l'inscription** se trouvent à `/members/login` et `/members/signup`. Une page privée envoie les visiteurs vers `/members/login?next=<page>`, et ils y reviennent une fois connectés. Montez les routes des membres comme le fait la boutique d'exemple dans `main.rs` (`member_sso_router`).
- **Les pages privées dans les listes.** `menu()` et `auto_menu()` laissent de côté les pages que le visiteur n'a pas le droit d'ouvrir, et le plan du site aussi. Dans vos propres listes de `children`, filtrez avec `| visible` (c'est ce que fait la page de la boutique : `{% set shown = children | visible %}`).
- **Votre propre modèle d'erreur.** Les pages d'erreur sont rendues avec `error_page.html`. Le CMS en a un, tout simple, intégré ; la boutique d'exemple ajoute le sien (`templates/error_page.html`, qui étend `_base.html`) pour que les pages d'erreur ressemblent à la boutique. Le statut est `extension.status_code` et le corps `_stream_html['body']`.

## Suite

[Travailler en équipe](shop-team.md) : ajoutez une personne pour vous aider, et vérifiez chaque nouveau produit avant sa mise en ligne.
