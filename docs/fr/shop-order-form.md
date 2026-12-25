# Le formulaire de commande : laissez vos clients commander une pièce

**Objectif :** construire un formulaire de commande, le placer sur la page d'un produit, recevoir une commande par e-mail et la lire dans l'administration.

**Pour qui :** les propriétaires de boutique et les responsables de site. Aucune connaissance technique n'est nécessaire.

**Durée :** environ 20 minutes.

Voici le chapitre 10 de [Construire une boutique de céramique, étape par étape](shop-overview.md).

![La page du produit Moon jar avec le formulaire de commande : nom, e-mail, téléphone, adresse de livraison, message et un bouton « Send my order »](../img/shop/order-09.jpg)

## Avant de commencer

- Vous avez fait les chapitres [1](shop-brand.md) à [9](shop-reusable-text.md). Il vous faut le type de page **Product** (chapitre 4) et quelques produits (chapitre 7).
- Vous voyez **Formulaires** dans le menu de gauche.

## Comment se passe une commande

Clay & Kiln vend des pièces uniques : il n'y a donc pas de panier. Le client remplit un court formulaire sur la page du produit. La boutique reçoit un e-mail, vérifie que la pièce est toujours là, puis répond avec le prix de la livraison et le moyen de payer.

Vous allez :

1. construire le formulaire une seule fois, dans le **Form Builder** (constructeur de formulaires) ;
2. lui faire une place dans le type Product : une zone **Order** ;
3. placer le formulaire sur un produit ;
4. le tester, puis lire la commande dans l'administration.

## Les mots que vous allez rencontrer

| Mot | Ce qu'il veut dire |
|---|---|
| **Form Builder** | L'écran où vous créez un formulaire : vous ajoutez des champs et vous décidez de ce qui se passe après l'envoi. |
| **Champ** | Une case du formulaire, par exemple **Email**. |
| **Required** (obligatoire) | Le client doit remplir ce champ avant de pouvoir envoyer le formulaire. |
| **Soumission** | Un formulaire rempli et envoyé par un client. |
| **Flexible zone** (zone flexible) | Une partie d'un type de page où les éditeurs ajoutent des blocs — ici, le formulaire. |

## Étapes

### 1. Créer le formulaire

Dans le menu de gauche, cliquez sur **Formulaires**. Sur un nouveau site, la liste est vide.

![L'écran Formulaires avec le message « Aucun formulaire pour l'instant — créez votre premier formulaire » et un bouton Nouveau formulaire](../img/shop/order-01.png)

Cliquez sur **+ Nouveau formulaire**, puis remplissez :

- **Slug :** `order`
- **Titre :** `Order a piece`

![L'écran Nouveau formulaire avec le type « Forms », le slug « order » et le titre « Order a piece »](../img/shop/order-02.png)

Cliquez sur **Créer un extrait**. Le Form Builder s'ouvre.

> Le formulaire est maintenant aussi dans la liste **Formulaires**, avec les boutons **Construire** et **Soumissions**. Utilisez **Construire** pour revenir plus tard dans le Form Builder.
>
> ![La liste Formulaires avec « Order a piece », 0 champ, et les boutons Construire, Soumissions et Supprimer](../img/shop/order-03.png)

### 2. Ajouter les champs

Dans le Form Builder, cliquez sur **+ Add field** (ajouter un champ) et choisissez le type de champ. À droite, remplissez son **Label** (le libellé que voit le client) et sa **Key** (la clé, un court nom interne). Cochez **Required** pour les champs que le client doit remplir.

Ajoutez ces cinq champs, l'un après l'autre :

| Type | Label | Key | Required |
|---|---|---|---|
| Text | `Your name` | `name` | oui |
| Email | `Email` | `email` | oui — texte d'aide : `We send the order confirmation here.` |
| Phone | `Phone (optional)` | `phone` | non |
| Paragraph text | `Delivery address` | `address` | oui |
| Paragraph text | `Message (optional)` | `message` | non |

Cliquez sur **Enregistrer le brouillon**. L'aperçu, à droite, montre le formulaire tel que les clients le verront.

![Le Form Builder avec les cinq champs à gauche, les réglages du champ Email au milieu et l'aperçu du formulaire à droite](../img/shop/order-04.png)

> **Astuce :** les flèches déplacent un champ vers le haut ou vers le bas ; le bouton corbeille le supprime. **+ Add row** et **+ Add section** servent à faire de plus grands formulaires, et le **+** à côté de **Page 1** découpe un long formulaire en étapes.

### 3. Les réglages du formulaire

Cliquez sur **Paramètres**, en haut du Form Builder :

| Champ | Ce qu'il faut taper |
|---|---|
| **Submit button label** (texte du bouton) | `Send my order` |
| **Success message (default)** (message de réussite) | `Thank you! We got your order. We will email you within one day to confirm the price with shipping and how to pay.` |
| **Success redirect URL (default)** | laissez vide — le message s'affiche sur la même page |
| **Notification emails** | l'adresse qui reçoit chaque commande, par exemple `orders@clayandkiln.test` |
| **Use built-in form styles** | décochez — le design de la boutique a son propre style de formulaire |

![Les réglages du formulaire : le libellé du bouton « Send my order », le message de réussite, l'e-mail de notification et « Use built-in form styles » décoché](../img/shop/order-05.png)

> **Styles intégrés ou non ?** Laissez la case cochée si votre site n'a pas de design particulier pour les formulaires : le formulaire sera soigné partout. La boutique d'exemple met elle-même ses formulaires en forme, pour que le bouton soit aux couleurs de la boutique.

### 4. Publier le formulaire

Cliquez sur **Publier**. Un message vert indique **Formulaire publié — le formulaire en ligne est désormais à jour.**

![Le Form Builder avec le message vert « Formulaire publié — le formulaire en ligne est désormais à jour. »](../img/shop/order-06.png)

> **Enregistrer le brouillon ou Publier ?** Comme un type de page, un formulaire a un brouillon. Les clients voient toujours le formulaire publié : vous pouvez donc modifier le brouillon sans casser celui qui est en ligne.

### 5. Faire une place au formulaire dans les produits

Le type Product a des champs fixes (prix, émail, photo, description). Il reçoit maintenant une partie libre pour le formulaire.

1. Allez dans **Utilitaires → Types de page**. Sur la ligne **Product**, cliquez sur **Construire les champs**.
2. Cliquez sur **Flexible zone**. À droite, réglez **Label** sur `Order` et **Key** sur `order`.
3. Dans **Allowed blocks**, tapez `form` et appuyez sur **Entrée**. La zone affiche maintenant **Allowed: form**.
4. Cliquez sur **Publier**.

![Le constructeur du type Product avec une nouvelle zone « Order (flexible zone) » qui autorise « form »](../img/shop/order-07.png)

> **Pourquoi une zone flexible ?** C'est un petit **constructeur de contenu** à l'intérieur d'un type de page fixe : voir [Qu'est-ce que Rustango-CMS ?](cms-overview.md). Les éditeurs décident, produit par produit, s'il faut un formulaire.

### 6. Placer le formulaire sur un produit

1. Ouvrez un produit, par exemple **Moon jar** (**Pages → Home → Shop**, puis **Modifier**).
2. Descendez jusqu'à **Order**. La zone n'autorise qu'une seule sorte de bloc : un bloc **Formulaire** est donc déjà prêt. Sinon, cliquez sur **+ Ajouter un bloc**.
3. Sous **Formulaire**, cliquez sur **Choisir un extrait…** et choisissez **Order a piece**.
4. Laissez vides les deux champs **override** : ils servent à définir un autre message ou une autre redirection pour cette seule page.
5. Cliquez sur **Enregistrer**.

![La zone Order dans l'éditeur de Moon jar, avec un bloc Formulaire. Le formulaire choisi est « Order a piece »](../img/shop/order-08.png)

Faites de même pour chaque produit que vous voulez vendre en ligne.

## Vérifier le résultat

### Passer une commande de test

Ouvrez la page du produit sur votre site, par exemple `/shop/moon-jar`. Le formulaire est sous la description, avec le titre **Order this piece**.

Remplissez-le avec des données de test et cliquez sur **Send my order**. Le formulaire disparaît et votre message de réussite s'affiche.

![La page du produit après l'envoi : « Thank you! We got your order… »](../img/shop/order-10.jpg)

Essayez aussi une fois sans adresse e-mail : le formulaire ne part pas, et le navigateur montre quel champ manque.

### L'e-mail

L'adresse de notification reçoit un e-mail comme celui-ci :

```text
Subject: New form submission: Order a piece

A visitor submitted "Order a piece".

Your name: Anna Weber
Email: anna@example.com
Delivery address: Lindenstraße 12
10969 Berlin
Germany
Message (optional): It is a present for my mother. Could you add a small card?

http://shop.localhost:8080/shop/moon-jar
```

La dernière ligne est la page depuis laquelle le client a commandé. Vous savez ainsi **quelle pièce** il veut, sans champ supplémentaire.

### Les commandes dans l'administration

Allez dans **Formulaires** et cliquez sur **Soumissions** sur la ligne **Order a piece**. Chaque commande est une ligne : la date d'envoi, la **page source** (le produit) et toutes les réponses.

![L'écran Soumissions : une commande d'Anna Weber, envoyée depuis /shop/moon-jar, avec l'adresse et le message](../img/shop/order-11.png)

Cliquez sur **Exporter en CSV** pour ouvrir toutes les commandes dans un tableur.

## En cas de problème

| Problème | Que faire |
|---|---|
| La page du produit n'a pas de formulaire. | Vérifiez que le type Product a la zone **Order** et qu'il est publié (étape 5), et que le produit a un bloc Formulaire avec un formulaire choisi (étape 6). |
| La page affiche « Form … not found ». | Le formulaire choisi a été supprimé. Cliquez sur **Restaurer** à côté de son nom, sous **Formulaires supprimés** dans l'écran **Formulaires**, ou choisissez un autre formulaire dans le bloc Formulaire du produit. Les réponses reçues par un formulaire supprimé y restent consultables. |
| Aucun e-mail n'arrive. | Vérifiez **Notification emails** dans les réglages du formulaire. Le site a aussi besoin d'un envoi d'e-mails qui fonctionne et d'une `RUSTANGO_SECRET_KEY` ; si la clé manque, **Enregistrer le brouillon** affiche l'avertissement « Email notifications are off ». Demandez à votre développeur. |
| Le formulaire s'affiche sans mise en forme. | Cochez **Use built-in form styles** dans les réglages et publiez de nouveau. |
| Vous avez modifié le formulaire, mais le site montre l'ancien. | Vous avez cliqué sur **Enregistrer le brouillon**, pas sur **Publier**. |

## Suite

[Chapitre 11 — Être trouvé sur Google](shop-seo.md)
