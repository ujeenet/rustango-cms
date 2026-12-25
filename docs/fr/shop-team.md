# Travailler en équipe

**Objectif :** laisser Mia, qui vous aide, ajouter des produits à la boutique, et vérifier vous-même chaque produit avant que les visiteurs ne le voient.

**Pour qui :** les propriétaires de boutique et les éditeurs. Aucune connaissance technique n'est nécessaire.

**Durée :** environ 30 minutes.

Voici le chapitre 14 de [Construire une boutique de céramique, étape par étape](shop-overview.md).

## Avant de commencer

- Vous avez fait les chapitres [1](shop-brand.md) à [8](shop-menu.md). Le type de page **Product** vient du [chapitre 4](shop-product-type.md).
- Vous voyez **Utilisateurs et rôles → Utilisateurs** et **Administration → Flux de travail** dans le menu de gauche. Si ce n'est pas le cas, adressez-vous à la personne qui gère votre site.

## Les mots que vous allez rencontrer

| Mot | Ce qu'il veut dire |
|---|---|
| **Flux de travail** | Les étapes par lesquelles passe une page avant d'être publiée. Ici, il y a une seule étape : le propriétaire la vérifie. |
| **Étape** | Une vérification dans un flux de travail. Les personnes qui ont le **rôle** de l'étape peuvent approuver ou rejeter la page. |
| **Soumettre à relecture** | L'auteur dit : « la page est prête, merci de la vérifier ». |
| **Rejeter** | Le relecteur renvoie la page à l'auteur, avec une note qui dit ce qu'il faut changer. |
| **Approuver** | Le relecteur dit « oui ». Après la dernière étape, la page est publiée. |

## Comment ça marche

1. Vous créez un flux de travail, **Owner review** (relecture par le propriétaire), avec une étape.
2. Vous le reliez au type de page **Product**. À partir de là, un produit n'est mis en ligne qu'après votre approbation.
3. Mia rédige un produit et clique sur **Soumettre à relecture**.
4. Vous l'approuvez, ou vous le rejetez avec une note. Mia le corrige et le soumet de nouveau.
5. Plus tard, quand Mia modifie un produit déjà en ligne, les visiteurs continuent de voir l'ancienne version jusqu'à ce que vous approuviez la modification.

## Étapes

### 1. Créer le flux de travail

1. Dans le menu de gauche, ouvrez **Administration → Flux de travail** et cliquez sur **+ Nouveau flux de travail**.
2. **Nom :** `Owner review`.
3. **Description :** `The owner checks every new product before it goes live.`
4. Laissez **Actif** coché. Laissez **Nouvelle approbation après modification** décoché pour l'instant : vous l'activerez à l'étape 7.
5. Cliquez sur **Créer un flux de travail**.

![Le formulaire Nouveau flux de travail : nom Owner review, une description, Actif coché](../img/shop/team-01.png)

### 2. Ajouter l'étape de relecture

Le flux de travail s'ouvre de nouveau, avec **Étapes de relecture** en dessous.

1. Sous **Ajouter une étape**, **Nom de l'étape :** `Owner checks the product`.
2. **Rôle assigné :** choisissez **Administrator**. Les personnes qui ont ce rôle peuvent approuver. Vous, en tant que propriétaire, pouvez toujours approuver.
3. Laissez **Type** sur **Group approval** (approbation de groupe) : une personne clique sur **Approuver**.
4. Cliquez sur **+ Ajouter une étape**.

![Le flux de travail avec une étape de relecture, Owner checks the product, assignée à Administrator, et le formulaire Ajouter une étape en dessous](../img/shop/team-02.png)

> **D'autres étapes ?** Ajoutez-les dans l'ordre où elles se déroulent, par exemple `Text check`, puis `Owner checks the product`. Une page les traverse l'une après l'autre.

### 3. Le relier au type de page Product

1. Ouvrez **Conception → Types de page**. Sur la ligne de **Product**, cliquez sur **Paramètres**.
2. **Flux de travail :** choisissez **Owner review**.
3. Cliquez sur **Enregistrer**.

![Les paramètres du type de page Product : le champ Flux de travail réglé sur Owner review](../img/shop/team-03.png)

Un produit ne peut plus être publié directement : il doit passer par la relecture. (Vous, en tant que propriétaire, pouvez toujours le faire. La règle vaut pour votre équipe.)

### 4. Ajouter Mia

1. Ouvrez **Utilisateurs et rôles → Utilisateurs** et cliquez sur **+ Nouvel utilisateur**.
2. **Nom d'utilisateur :** `mia`. **E-mail :** son adresse e-mail. **Mot de passe initial :** inventez-en un et donnez-le-lui.
3. Sous **Rôles**, cochez **Editor**. Les personnes qui ont ce rôle peuvent écrire des pages, mais pas gérer les utilisateurs. Ne cochez pas **Superutilisateur du locataire**.
4. Cliquez sur **Créer un utilisateur**.

![Le formulaire Nouvel utilisateur pour mia, avec le rôle Editor coché](../img/shop/team-04.png)

Mia se connecte à `/login` avec son nom d'utilisateur et son mot de passe.

### 5. Ce que fait Mia : rédiger un produit et le soumettre

Mia ajoute un produit comme au [chapitre 7](shop-products.md) : **Pages**, **⋮** à côté de **Shop**, **+ Page enfant**, **Product**. Elle remplit **Breakfast set**, le prix `85`, l'émail, une photo et une description, puis enregistre.

En haut de l'éditeur, elle voit la barre **Owner review**. La liste **Statut** ne propose pas **Publié** : sous le champ, un texte explique que les pages de ce type sont publiées après relecture.

![L'éditeur de Mia : la barre Owner review avec Soumettre à relecture, les champs du produit et l'aperçu](../img/shop/team-05.png)

Elle clique sur **Soumettre à relecture**, puis sur **Confirmer** :

![La question : Soumettre cette page à relecture ? Elle entrera dans la première tâche de Owner review](../img/shop/team-06.png)

La page est maintenant **En relecture**. Mia ne peut pas la modifier pendant que vous la vérifiez : les boutons d'enregistrement sont gris, et un bandeau explique pourquoi.

![L'éditeur de Mia pendant la relecture : le bandeau « La page est en relecture à l'étape Owner checks the product » et les boutons d'enregistrement gris](../img/shop/team-07.png)

### 6. Ce que vous faites : vérifier

Votre **Tableau de bord** montre les pages qui attendent votre relecture :

![Le tableau de bord : En attente de votre relecture, Breakfast set, et les modifications récentes de mia](../img/shop/team-10.png)

Cliquez sur **Breakfast set**. La barre propose **Approuver**, **Rejeter** et **Annuler la relecture**. L'aperçu, à droite, montre la page telle que les visiteurs la verront.

![L'éditeur du propriétaire : Approuver, Rejeter et Annuler la relecture dans la barre Owner review](../img/shop/team-08.png)

**Il manque quelque chose ?** Cliquez sur **Rejeter**, écrivez ce qui doit changer, puis cliquez sur **Renvoyer pour corrections** :

![Le cadre de rejet : une note qui demande d'ajouter la taille des tasses et de l'assiette, et le bouton Renvoyer pour corrections](../img/shop/team-11.png)

Mia voit **Corrections demandées** et votre note sous **Historique de relecture**. Elle corrige la page, l'enregistre et clique sur **Soumettre à nouveau à relecture** :

![L'éditeur de Mia : statut Corrections demandées, la note dans l'historique de relecture, et Soumettre à nouveau à relecture](../img/shop/team-12.png)

**Tout est bon ?** Cliquez sur **Approuver**, puis sur **Confirmer**. La page est publiée aussitôt, et l'historique montre chaque aller-retour :

![Le produit approuvé : statut Approuvé, Publié, et l'historique de relecture avec Corrections demandées et Approuvé](../img/shop/team-09.png)

### 7. Vérifier aussi les modifications des produits en ligne

Un produit est en ligne. Mia veut changer le prix. Le nouveau prix doit-il être mis en ligne tout de suite ? Si vous voulez vérifier aussi les modifications :

1. Ouvrez **Administration → Flux de travail → Owner review**.
2. Cochez **Nouvelle approbation après modification** et cliquez sur **Enregistrer le flux de travail**.

Désormais, quand Mia enregistre un produit en ligne, la modification **attend**. Les visiteurs voient encore l'ancienne version. La relecture démarre toute seule :

![L'éditeur de Mia après l'enregistrement : Vos modifications de « Breakfast set » attendent la relecture. Les visiteurs voient la page en ligne jusqu'à leur approbation.](../img/shop/team-13.png)

Quand vous ouvrez le produit, un bandeau indique de qui viennent les modifications en attente. Le formulaire montre la **nouvelle** version (ici, le prix 79) ; l'aperçu montre encore la page en ligne (€85) :

![L'éditeur du propriétaire : Les modifications de mia attendent la relecture, le prix 79 dans le formulaire et €85 dans l'aperçu](../img/shop/team-14.png)

- **Approuver** met la modification en ligne.
- **Rejeter** la renvoie à Mia, avec votre note. La page en ligne ne change pas.
- **Annuler la relecture** abandonne la modification. La page en ligne ne change pas.

## Vérifier le résultat

- Connecté avec le compte de Mia, un nouveau produit n'a pas **Publié** dans la liste **Statut**, et il n'est mis en ligne qu'après votre approbation.
- Votre tableau de bord liste les pages qui attendent votre relecture.
- Quand **Nouvelle approbation après modification** est activé, une modification de Mia sur un produit en ligne n'apparaît pas sur le site tant que vous ne l'avez pas approuvée.

## En cas de problème

| Problème | Que faire |
|---|---|
| Mia peut encore publier directement. | Ouvrez **Conception → Types de page → Product → Paramètres** : **Flux de travail** doit être **Owner review**. Vérifiez que le flux de travail est **Actif** et qu'il a une étape. Vérifiez aussi que Mia n'est pas **Superutilisateur du locataire**. |
| « Couldn't save — page is under review ». | La page attend un relecteur. Attendez la décision, ou demandez au relecteur de cliquer sur **Rejeter** ou **Annuler la relecture**. |
| Personne ne voit **Approuver**. | Seules les personnes qui ont le rôle de l'étape (ici **Administrator**) et les superutilisateurs peuvent approuver. Donnez ce rôle au relecteur sous **Utilisateurs et rôles → Utilisateurs**. |
| **Rejeter** ne fait rien. | Écrivez d'abord une note : le relecteur doit dire ce qu'il faut changer. |
| Vous ne pouvez pas supprimer un flux de travail. | Un type de page l'utilise encore. Choisissez d'abord un autre flux de travail (ou aucun) dans les **Paramètres** du type de page. |
| Vous ne pouvez pas supprimer un rôle. | Une étape d'un flux de travail l'utilise encore. Retirez d'abord cette étape du flux de travail ; le message donne son nom. |

## Pour les développeurs

- **Les types de page définis dans le code** nomment leur flux de travail avec `#[page_type(workflow = "Owner review")]` sur le struct (ou `workflow_slug()` dans `PageTypeOverrides`). Pour les types de page créés dans l'administration, on le choisit sur l'écran **Paramètres**, comme à l'étape 3.
- **Un seul chemin d'écriture.** L'administration, l'enregistrement automatique et les outils MCP passent tous par le même code pour enregistrer : aucun ne peut donc publier en contournant la relecture. Un `update_page` MCP sur une page en ligne soumise à une nouvelle approbation renvoie `"held_for_review": true`.
- **Les modifications en attente** sont stockées dans `cms_page_pending_change` (une ligne par page) jusqu'à la fin de la relecture. Les modèles affichent toujours la page en ligne.

## Suite

[Une promotion](shop-sale.md) : publiez une page de promotion à une heure donnée et retirez-la, sans être présent.
