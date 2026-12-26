# Une promotion

**Objectif :** préparer maintenant une page **Winter sale** (promotion d'hiver), et laisser le site la publier le 1er décembre à 9 h 00 puis la retirer le 8 décembre à 18 h 00, sans que vous soyez là.

**Pour qui :** les propriétaires de boutique et les éditeurs. Aucune connaissance technique n'est nécessaire.

**Durée :** environ 15 minutes.

Voici le chapitre 15 de [Construire une boutique de céramique, étape par étape](shop-overview.md).

## Avant de commencer

- Vous avez fait les chapitres [1](shop-brand.md) à [8](shop-menu.md).

## Les mots que vous allez rencontrer

| Mot | Ce qu'il veut dire |
|---|---|
| **Mise en ligne le** | Le moment où la page apparaît sur le site. |
| **Expire le** | Le moment où la page disparaît du site. |
| **Planifié** | La page est prête et attend l'heure indiquée dans **Mise en ligne le**. Les visiteurs ne la voient pas encore. |
| **Expiré** | La page a été retirée à l'heure indiquée dans **Expire le**. Vous pouvez toujours la modifier et la réutiliser. |
| **Fuseau horaire** | L'horloge à laquelle se rapportent les heures. L'administration indique laquelle elle utilise. |

## Comment ça marche

1. Vous rédigez la page de la promotion et vous l'enregistrez comme brouillon.
2. Vous remplissez **Mise en ligne le** et **Expire le**. La page devient **Planifié**.
3. À l'heure de **Mise en ligne le**, la page apparaît sur le site : à sa propre adresse, sous forme de carte sur la page d'accueil et dans le menu du pied de page.
4. À l'heure de **Expire le**, elle disparaît. La page reste dans l'administration, prête pour la prochaine promotion.

Vous n'avez pas besoin d'être connecté à ces moments-là. Le site surveille l'heure tout seul.

## Étapes

### 1. Rédiger la page de la promotion

1. Dans le menu de gauche, cliquez sur **Pages**. Sur la ligne de **Home**, cliquez sur **⋮**, puis sur **+ Page enfant**.
2. Repérez **Content page** et cliquez sur **Utiliser ce type**. **Titre :** `Winter sale`. Cliquez sur **Créer et continuer la modification**.
3. **Photo :** cliquez sur **Choisir une image…** et choisissez une photo pour la promotion (nous utilisons le bol blanc White serving bowl).
4. Sous **Corps**, ajoutez un bloc **Heading** (`20% off every bowl, 1–8 December`) et un bloc **Paragraph** avec les détails, par exemple :

```text
Our winter sale is on for one week only: every tea bowl, salad bowl and serving bowl is **20% cheaper**.

Order with the form on any product page and write **SALE** in the message. We take 20% off the price on your invoice. The sale ends on 8 December at 18:00.
```

5. Cliquez sur l'onglet **Référencement** et tapez une courte **Description SEO** : `20% off every bowl until 8 December.` La page d'accueil l'affiche sur la carte de la promotion.
6. Laissez **Statut** sur **Brouillon** et cliquez sur **Enregistrer et continuer la modification**.

![L'éditeur de Winter sale : la photo, le bloc Heading et l'aperçu à droite](../img/shop/sale-01.png)

### 2. Régler les heures

1. Cliquez sur l'onglet **Référencement** et descendez jusqu'à **Planifier**.
2. **Mise en ligne le :** `1er décembre 2026, 09:00`.
3. **Expire le :** `8 décembre 2026, 18:00`.
4. Cliquez sur **Enregistrer et continuer la modification**.

![La partie Planifier : Mise en ligne le 1er décembre à 09:00, Expire le 8 décembre à 18:00, et la note « Heures dans votre fuseau horaire »](../img/shop/sale-02.png)

En haut, le statut devient **Planifié**.

> **Quelle horloge ?** Sous le titre **Planifier**, l'administration indique le fuseau horaire qu'elle utilise, normalement celui de votre ordinateur. S'il n'est pas bon (par exemple, si vous planifiez depuis l'étranger pendant vos vacances), demandez à la personne qui gère votre site de régler **Fuseau horaire** dans votre fiche d'utilisateur (**Utilisateurs et rôles → Utilisateurs → Modifier**).

### 3. Vérifier le programme

Ouvrez **Rapports → Pages planifiées**. Toutes les pages qui seront mises en ligne ou retirées à une heure donnée y figurent, avec l'heure et un compte à rebours :

![Pages planifiées : Publier Winter sale le 1er décembre à 9:00 AM, et Retrait de Winter sale le 8 décembre à 6:00 PM](../img/shop/sale-03.png)

La liste des pages le montre aussi : **Planifié**, avec « in 1 month · Dec 1, 2026, 9:00 AM » :

![Les pages sous Home : Winter sale avec l'étiquette Planifié et son heure de mise en ligne](../img/shop/sale-04.png)

Avant le 1er décembre, un visiteur qui tape `/winter-sale` obtient « introuvable », et la promotion n'apparaît dans aucun menu ni aucune liste.

### 4. Le 1er décembre

À 9 h 00, la promotion apparaît toute seule. La page d'accueil montre sa carte, avec votre description SEO, et le menu du pied de page a un lien **Winter sale** :

![La page d'accueil avec une carte Winter sale : 20% off every bowl until 8 December](../img/shop/sale-05.jpg)

![La page Winter sale telle que les visiteurs la voient](../img/shop/sale-06.jpg)

### 5. Après la promotion

Le 8 décembre à 18 h 00, la page disparaît du site : son adresse répond « introuvable », et la carte et le lien du menu ne sont plus là. Dans l'administration, elle est **Expiré** :

![Les pages sous Home : Winter sale avec l'étiquette Expiré](../img/shop/sale-07.png)

**L'année prochaine :** ouvrez la page, changez le texte et les deux heures, réglez **Statut** sur **Brouillon** et enregistrez. Elle est de nouveau **Planifié**.

## Vérifier le résultat

- Après l'étape 2, la page indique **Planifié**, et **Rapports → Pages planifiées** contient une ligne **Publier** et une ligne **Retrait** avec les heures que vous avez tapées.
- Avant l'heure de mise en ligne, `/winter-sale` répond « introuvable ».

## En cas de problème

| Problème | Que faire |
|---|---|
| Les heures du rapport ne sont pas celles que vous avez tapées. | Regardez le fuseau horaire sous **Planifier**. Si ce n'est pas le vôtre, demandez que **Fuseau horaire** soit réglé dans votre fiche d'utilisateur. |
| La page a été mise en ligne tout de suite. | **Mise en ligne le** était vide ou déjà passé. Indiquez une heure à venir et enregistrez : la page devient **Planifié**, quel que soit le statut que vous avez choisi. |
| La page n'est pas apparue à l'heure prévue. | Rechargez la page : votre navigateur montre peut-être une ancienne copie. Dans l'administration, vérifiez qu'elle indique **Planifié** avec la bonne heure, et non **Brouillon**. |
| Vous voulez arrêter la promotion plus tôt. | Réglez **Expire le** sur l'heure actuelle, ou **Statut** sur **Brouillon**, et enregistrez. |

## Pour les développeurs

- **L'horloge.** Une page est publique ou non selon ses dates dès que l'heure est passée, avant tout traitement en arrière-plan : le routeur évalue lui-même `go_live_at` / `expire_at`. Un balayage met ensuite à jour le statut stocké (`scheduled` → `published` → `expired`) ; lancez-le avec `rustango_cms::spawn_schedule_sweeper(&registry_pool, interval, invalidator)`. La boutique d'exemple vérifie toutes les 60 secondes.
- **Les pages en cache.** Passez votre invalidateur de cache de pages au balayage, pour qu'une page mise en ligne ou expirée soit retirée du cache à ce moment-là.
- **Les heures** sont stockées en UTC. L'administration les convertit depuis et vers le fuseau horaire de l'éditeur (le **Fuseau horaire** de l'utilisateur, sinon `RCMS_DEFAULT_TIMEZONE`, sinon celui du navigateur).

## Suite

Chapitre suivant : [Se faire aider par un agent IA](shop-ai-agent.md) — un assistant IA rédige de nouvelles pages de produits comme brouillons, et vous les publiez.
