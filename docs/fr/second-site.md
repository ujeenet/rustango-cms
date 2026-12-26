# Ajouter un deuxième site à la même installation

**Objectif :** faire tourner un deuxième site web, avec sa propre adresse, ses pages et ses utilisateurs, à partir du projet que vous avez déjà. Vous n'avez pas besoin d'un autre `rcms new`.

**Pour qui :** la personne qui fait tourner le programme du site, avec un terminal ouvert dans le dossier du projet.

**Durée :** environ 5 minutes.

## Avant de commencer

- Vous avez fait [Bien démarrer](getting-started.md), ou vous avez créé un projet à partir d'un [thème de démarrage](themes.md#thèmes-de-démarrage). Votre premier site, `demo`, répond sur <http://demo.localhost:8080/>.
- Le serveur est arrêté, ou vous utilisez un deuxième terminal pour les commandes ci-dessous.

## Les mots que vous allez rencontrer

| Mot | Ce qu'il veut dire |
|---|---|
| **Installation** | Un projet : un programme, une base de données de registre, un serveur. |
| **Site** (ou **locataire**) | Un site web de l'installation, avec sa propre adresse, son contenu et ses utilisateurs. |
| **Registre** | La base de données qui liste les sites et l'endroit où chacun garde son contenu (`var/registry.db` avec SQLite). |
| **Nom d'hôte** | L'adresse sur laquelle répond un site, par exemple `shop.localhost` ou `shop.example.com`. |

## Un deuxième site ou une deuxième installation ?

Une installation sert plusieurs sites. Chaque site a ses propres pages, médias, menus, paramètres, utilisateurs et sa propre apparence. Ils partagent le programme, donc aussi ses types de page écrits en code, ses modèles du dossier `templates/` et sa version.

| Vous voulez… | Utilisez |
|---|---|
| Un autre site web, avec un autre contenu et les mêmes fonctions | Un deuxième site (cette page) |
| D'autres types de page écrits en code, ou un autre programme Rust | Une deuxième installation (`rcms new`) |
| Mettre à jour un site sans toucher à l'autre | Une deuxième installation |

## Étapes

### 1. Créer le site

Lancez cette commande dans le dossier du projet :

```bash
cargo run -- create-tenant shop --display-name "Clay & Kiln" --mode database --database-url "sqlite:./var/shop.db?mode=rwc" --host-pattern shop.localhost
```

- `shop` est le nom court du site. Les commandes l'utilisent.
- `--database-url` est le fichier où le site garde son contenu. Chaque site a le sien.
- `--host-pattern` est l'adresse. Tout nom qui se termine par `.localhost` mène à votre propre machine.

La commande crée le fichier de base de données et applique toutes les migrations. Elle se termine par `signs in with: username`.

Avec PostgreSQL, le site reçoit son propre schéma dans la même base de données : le nom et l'adresse suffisent.

```bash
cargo run -- create-tenant shop --host-pattern shop.example.com
```

### 2. Créer son premier utilisateur

```bash
cargo run -- create-superuser shop owner
```

La commande demande un mot de passe (au moins 12 caractères). Cet utilisateur n'existe que sur le site `shop` : l'utilisateur `admin` de `demo` ne peut pas s'y connecter, et `owner` ne peut pas se connecter à `demo`.

### 3. Démarrer le serveur et ouvrir le site

```bash
cargo run -- runserver
```

Ouvrez <http://shop.localhost:8080/login> et connectez-vous en tant que `owner`.

Si le projet utilise un thème de démarrage, le thème remplit le nouveau site avec ses pages d'exemple à ce premier démarrage, comme pour `demo`. Modifiez-les dans l'administration comme n'importe quel contenu. Le nom indiqué dans **Paramètres du site → Identité visuelle** n'appartient qu'à ce site :

![La page d'accueil du nouveau site : le contenu d'exemple du thème de démarrage Blog, avec « Clay & Kiln » comme nom du site dans l'en-tête](../img/second-site-01.png)

## Vérifier que ça a marché

1. Ouvrez <http://demo.localhost:8080/>. Le premier site n'a pas changé.
2. Listez les sites :

   ```bash
   cargo run -- list-tenants
   ```

   Vous voyez `demo` et `shop`, chacun avec son nom d'hôte.

La console d'exploitation, sur <http://localhost:8080/>, les liste aussi. Créez-y un compte d'opérateur avec `cargo run -- create-operator <nom>` :

![L'écran Organizations de la console d'exploitation, avec deux lignes, demo et shop, chacune avec son nom d'hôte](../img/second-site-02.png)

## Ce qui est séparé, et ce qui est partagé

| Séparé pour chaque site | Partagé par tous les sites |
|---|---|
| Les pages, les médias, les menus, les paramètres du site, les formulaires | Le programme et sa version |
| Les utilisateurs, les rôles et les mots de passe | Les types de page écrits en code |
| Le nom du site, le logo, les couleurs et le thème installé | Les modèles du dossier `templates/` |
| Les modèles modifiés dans **Conception → Modèles** (ils vont dans `templates_tenants/<site>/`) | Le serveur et ses réglages dans `.env` |

## En production

- Faites pointer le nouveau nom d'hôte vers votre serveur (un enregistrement DNS), et ajoutez-le à votre proxy inverse s'il liste les noms. Voir [Mettre Rustango-CMS en production](production.md).
- Un site peut répondre sur d'autres noms : `cargo run -- add-host shop www.shop.example.com`.
- Un site peut vivre sous un chemin de votre domaine principal au lieu d'avoir son propre nom : `create-tenant shop --path-prefix /shop`.

## En cas de problème

| Problème | Que faire |
|---|---|
| `owner` reçoit **Invalid credentials**. | Vérifiez l'adresse. Les utilisateurs appartiennent à un seul site : connectez-vous sur `shop.localhost`, pas sur `demo.localhost` ni sur `localhost`. |
| La console d'exploitation dit qu'on ne peut pas y ajouter de locataires. | C'est le réglage par défaut : créer un site connecte le serveur à une base de données, donc la console se contente de lister et de modifier les sites. Utilisez `create-tenant`. Un développeur peut activer la création depuis la console dans `main.rs`, avec `.with_tenant_provisioning(…)` et le même dossier que `.migrations_dir(…)` ; tous les opérateurs peuvent alors créer des sites. |
| La page affiche `unknown tenant`. | Le nom d'hôte ne correspond pas. Lancez `cargo run -- list-tenants` et utilisez le nom exact de la colonne **host_pattern**. |

## Et ensuite

Construisez le contenu du nouveau site avec [Construire une boutique de céramique, étape par étape](shop-overview.md), ou consultez [Ce que vous pouvez changer dans l'administration, et ce qui demande du code](admin-or-code.md).
