# Mettre Rustango-CMS en production

**Objectif :** installer un site Rustango-CMS sur un serveur : secrets, base de données, domaines, médias, cache, recherche, planificateur et emails — et savoir quoi sauvegarder.

**Pour qui :** les développeurs et les opérateurs qui déploient un site construit avec Rustango-CMS (par exemple créé avec `rcms new`).

**Durée :** environ 30 minutes de lecture ; l'installation dépend de votre serveur.

## Avant de commencer

- Le site fonctionne sur votre ordinateur. Sinon, commencez par [Bien démarrer](getting-started.md).
- Vous avez un serveur avec un proxy inverse capable de faire du HTTPS (nginx, Caddy, un répartiteur de charge dans le cloud…).
- Vous avez choisi une base de données. **PostgreSQL** est le choix par défaut, et celui à utiliser en production : la recherche plein texte et le mode un schéma par locataire n'existent que sur PostgreSQL. MySQL 8.0.16+ et SQLite fonctionnent aussi.

## 1. Compiler et copier

Compilez une fois, sur votre ordinateur ou en CI :

```sh
cargo build --release                                              # la base de données par défaut
cargo build --release --no-default-features --features sqlite     # SQLite
cargo build --release --no-default-features --features postgres   # PostgreSQL
```

Un projet créé avec `rcms new` 0.3 ou plus récent se compile pour SQLite par défaut ; les plus anciens se compilent pour PostgreSQL par défaut.

Sur le serveur, mettez ceci dans un même dossier :

| À copier | Pourquoi |
|---|---|
| le binaire de `target/release/` | le site |
| `templates/` | vos modèles publics (lus au démarrage) |
| `cms/` | les migrations du CMS que `dbmigrate apply` exécute |
| `migrations/` | vos propres migrations, si vous en avez |

Un projet créé avec `rcms new` trouve les trois derniers grâce à `RCMS_SITE_DIR`. Donnez-lui ce dossier comme valeur ; sans cela, le binaire cherche dans le dossier où il a été **compilé**.

## 2. Les secrets

Définissez-les sur le serveur, jamais dans le dépôt. Chacun doit rester le même d'un redémarrage à l'autre et être **le même sur tous les serveurs** du site.

| Variable | Ce qu'elle protège | Sans elle |
|---|---|---|
| `RUSTANGO_ENV=prod` | empêche le démarrage quand le secret de session manque, et choisit les fichiers de réglages `prod`. Les cookies sont `Secure` pour toutes les valeurs sauf `dev` et `test` | le site démarre sans secret de session, et lit `config/dev_settings.toml` si vous en avez un. N'utilisez jamais `dev` sur un serveur : ses cookies fonctionnent en HTTP simple |
| `RUSTANGO_SESSION_SECRET` | les sessions de connexion des éditeurs et des membres. 32 octets ou plus en Base64 : `openssl rand -base64 32` | avec `RUSTANGO_ENV=prod`, le site ne démarre pas ; sinon, un fichier de clé dans `./var/` est utilisé |
| `RUSTANGO_SECRET_KEY` | chiffre les secrets enregistrés dans la base de données (destinataires des emails de formulaire, secrets client de l'authentification unique) | avec `RUSTANGO_ENV=prod`, le site ne démarre pas ; sinon, les notifications par e-mail ne peuvent pas être enregistrées, et l'administration le signale. 32 octets aléatoires ou plus : `openssl rand -base64 48` |
| `RUSTANGO_TENANT_ROLE_SECRET` | PostgreSQL seulement : l'accès de chaque site à la base de données. 32 octets en Base64 : `openssl rand -base64 32` | avec `RUSTANGO_ENV=prod`, les sites qui ont leur propre schéma ne peuvent être ni créés ni ouverts |
| `RCMS_SECRET_KEY` | les liens d'aperçu, les liens de réinitialisation du mot de passe, les accès aux pages privées, les messages de l'administration | le CMS génère une clé, une seule fois, dans `./var/.rustango_cms_signing.key` |
| `RCMS_RENDITION_SIGNING_KEY` | exige une signature (`?s=…`) sur chaque URL d'image, pour que personne ne puisse demander au serveur des tailles que le site n'a pas affichées | les URL d'image que le site affiche sont quand même signées (avec une clé dérivée de `RCMS_SECRET_KEY`) et toujours servies ; celles qui ne sont pas signées — celles que construisent les clients de l'API — sont servies, mais un visiteur qui n'est pas connecté peut créer ainsi au plus 128 tailles d'une même image (`RCMS_RENDITION_MAX_UNSIGNED`) |

> **Changer un secret** déconnecte tout le monde (`RUSTANGO_SESSION_SECRET`), casse les liens d'aperçu et de réinitialisation déjà envoyés (`RCMS_SECRET_KEY`), transforme en erreurs les URL d'image signées des pages en cache jusqu'à ce que ces pages soient affichées de nouveau (`RCMS_RENDITION_SIGNING_KEY`), ou rend illisibles les secrets enregistrés (`RUSTANGO_SECRET_KEY` — il n'y a pas de rechiffrement). Choisissez-les une fois pour toutes.

Vérifiez vos réglages avec :

```sh
./yoursite check --deploy
```

## 3. Base de données et migrations

Faites pointer `DATABASE_URL` vers la base de données du **registre**, celle qui liste vos locataires. La base ou le schéma propre à chaque locataire y est enregistré.

À **chaque** déploiement, avant que le nouveau binaire ne reçoive du trafic :

```sh
./yoursite dbmigrate apply   # d'abord le registre, puis chaque locataire
```

Le CMS écrit ses propres fichiers de migration dans `cms/migrations/` au démarrage. Ajoutez-les à votre dépôt git et ne les modifiez pas. Lancez `dbmigrate make` sur votre ordinateur quand vous changez un type de page fait en code, et ajoutez au dépôt les fichiers qu'elle écrit dans `migrations/`.

Un site créé avant Rustango-CMS 0.6 utilise encore le moteur de migrations v1 : servez-vous-y de `migrate` et de `makemigrations` jusqu'à ce que vous le fassiez passer au nouveau moteur, comme l'explique [UPGRADING](https://github.com/ujeenet/rustango-cms/blob/main/UPGRADING.md). Les sites MariaDB restent sur le moteur v1.

**Connexions.** Sur PostgreSQL avec un schéma par site, chaque site a 3 connexions par défaut. Un site très visité attend alors la base de données pendant que l'essentiel du processeur est inoccupé. Réglez `RCMS_DB_CONNECTIONS_PER_SITE=16` pour y remédier ; dans notre test sur 12 cœurs, les pages qui ne sont pas en cache ont été servies environ deux fois plus vite.

Le serveur garde des connexions ouvertes pour 16 sites au plus à la fois, chacun avec une connexion de plus que votre réglage, plus une dizaine pour le registre. Gardez ce total sous le `max_connections` de PostgreSQL (100 par défaut) : avec 16 connexions, cela laisse la place à 5 sites très visités par serveur. Le serveur avertit au démarrage quand le total risque de dépasser cette limite. Un site qui a sa propre base de données a 16 connexions par défaut, et la même variable les change.

Dans un projet qui n'a pas été créé avec `rcms new`, ou qui l'a été avant cette version, ajoutez `.with_tenant_pools(rustango_cms::tenant_pools::from_env())` à `Cli::new()` dans `main.rs` ; sans cela, la variable ne fait rien.

**Sauvegardes.** Il n'y a pas de commande de sauvegarde. Sauvegardez :

- la ou les bases de données, avec l'outil de votre base (`pg_dump` pour PostgreSQL, une copie des fichiers pour SQLite),
- `./var/` — les médias téléversés (avec le stockage local par défaut) et les fichiers de clé générés.

## 4. Les domaines et le proxy inverse

| Variable | Signification | Par défaut |
|---|---|---|
| `RUSTANGO_BIND` | l'adresse où le site écoute | `0.0.0.0:8080` |
| `RUSTANGO_APEX_DOMAIN` | votre domaine principal. Il n'affiche jamais un locataire : il est réservé à la console de l'opérateur | `localhost` |

Chaque locataire répond sur son **motif d'hôte** (`create-tenant … --host-pattern shop.example.com`). Ajoutez d'autres noms avec `add-host` :

```sh
./yoursite add-host shop www.shop.example.com
```

Les éditeurs peuvent ajouter des noms eux-mêmes dans **Sites**. Les noms situés sous les domaines de `RCMS_SITE_HOST_SUFFIXES` (séparés par des virgules) fonctionnent tout de suite ; les autres attendent qu'un opérateur les active.

Un locataire peut aussi vivre sous un chemin du domaine principal, sans hôte à lui :

```sh
./yoursite create-tenant acme --path-prefix /acme
```

Tout le site répond alors sous `example.com/acme/` : ses pages, `/acme/cms-admin/`, la connexion sur `/acme/login`, les médias, le plan du site et les flux. Le préfixe est ajouté à la sortie aux liens, aux redirections et aux requêtes de l'administration elle-même. Un projet créé avec `rcms new` est prêt pour cela. Un projet plus ancien a besoin de ces deux lignes dans `main.rs` :

```rust
rustango::manage::Cli::new()
    .tenancy()
    .tenant_header(rustango_cms::path_prefix::tenant_header())
    .api(rustango_cms::path_prefix::serve(api))
```

Sous un préfixe, un site n'a pas de `robots.txt` à lui : les robots ne lisent que celui de la racine du domaine.

Le proxy doit servir le site en HTTPS : les navigateurs rejettent les cookies de connexion en HTTP simple. Laissez le site écouter sur `127.0.0.1` et mettez le proxy devant. Un site nginx minimal :

```nginx
server {
    listen 443 ssl;
    server_name shop.example.com;
    # ssl_certificate / ssl_certificate_key …

    client_max_body_size 64m;          # téléversement de médias
    add_header Strict-Transport-Security "max-age=31536000" always;
    add_header X-Content-Type-Options nosniff always;

    location / {
        proxy_pass http://127.0.0.1:8080;
        proxy_set_header Host $host;   # le CMS en déduit le locataire
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_http_version 1.1;        # MCP garde un flux d'événements ouvert
        proxy_buffering off;
        proxy_read_timeout 1h;
    }
}
```

`Host` doit arriver inchangé jusqu'au site : c'est par lui qu'une requête trouve son locataire.

Indiquez aussi votre proxy au site :

```sh
RCMS_TRUSTED_PROXIES=127.0.0.1     # adresses ou réseaux, séparés par des virgules
```

Le site lit alors l'adresse du visiteur dans l'en-tête `X-Forwarded-For` du proxy. Sans ce réglage, tous les visiteurs semblent avoir l'adresse du proxy, et les mauvais mots de passe d'une seule personne empêchent tout le monde de se connecter.
 N'ajoutez pas `X-Frame-Options: DENY` dans le proxy : l'éditeur affiche son aperçu dans un cadre du même site, et le CMS envoie déjà `SAMEORIGIN` sur ces pages.

## 5. Les médias

Par défaut, les fichiers téléversés vont dans `./var/media`, sur le disque du serveur. Pour plusieurs serveurs, ou pour garder un petit disque, utilisez un stockage compatible S3 (AWS S3, Cloudflare R2, MinIO…). Compilez avec la fonctionnalité `storage_s3`, appelez `rustango_cms::media_storage::install_from_env()?` au démarrage (les projets créés avec `rcms new` et les exemples le font), et définissez :

```sh
RCMS_MEDIA_BACKEND=s3
RCMS_S3_BUCKET=media
RCMS_S3_REGION=eu-central-1
RCMS_S3_ACCESS_KEY_ID=…
RCMS_S3_SECRET_ACCESS_KEY=…
RCMS_S3_ENDPOINT=https://…          # à omettre pour AWS
RCMS_S3_PATH_STYLE=false            # le style « path » est actif sauf si la valeur est "false"
```

Un seul bucket sert tous les locataires : les fichiers de chacun sont sous son propre préfixe. `RCMS_MEDIA_TENANT_BUCKETS=shop=shop-media,blog=blog-media` donne plutôt aux locataires leurs propres buckets (qui doivent exister).

Les pages servent toujours les médias par le site (`/__media__/…`) : les photos des pages privées restent donc privées. Les fichiers publics sont envoyés avec un en-tête de cache `immutable` d'un an, et un CDN placé devant le site les garde.

## 6. Le cache des pages et la purge du CDN

Le routeur public peut mettre des pages entières en cache :

```rust
let cache: rustango::cache::BoxedCache = /* un cache partagé, p. ex. le RedisCache de rustango (fonctionnalité `cache-redis`) */;
let public = rustango_cms::PublicRouter::new(tera).cached(cache.clone(), std::time::Duration::from_secs(300));
```

Les visiteurs connectés ne reçoivent jamais une page du cache. Quand un éditeur publie, ou change qui peut voir une page, le CMS retire la page du cache — donnez le **même** cache à l'administration et au planificateur :

```rust
let purge = std::sync::Arc::new(
    rustango_cms::cache_invalidate::BoxedCacheInvalidator::new(cache, "rcms:page")
        .with_tenant_hosts("shop", ["shop.example.com".to_owned()]),
);
let admin = rustango_cms::admin::router_with_invalidator(tera.clone(), purge.clone());
rustango_cms::spawn_schedule_sweeper(&pool, std::time::Duration::from_secs(60), purge);
```

Un CDN placé devant le site se purge de la même façon, avec l'un des modules facultatifs (chacun est une fonctionnalité cargo) :

| Fonctionnalité | Constructeur | Ce qu'il lui faut |
|---|---|---|
| `cache_cloudflare` | `CloudflareInvalidator::new(zone_id, api_token)` | un jeton avec *Zone · Cache Purge · Edit* |
| `cache_varnish` | `VarnishInvalidator::new(vec![urls])` | un VCL qui accepte `BAN` venant du site |
| `cache_cloudfront` | `CloudFrontInvalidator::from_env_distribution(id).await` | des identifiants AWS avec `cloudfront:CreateInvalidation` |
| `cache_gcp` | `GoogleCloudCdnInvalidator::new(project, url_map, tokens)` | une source de jetons d'accès OAuth2 |
| `cache_azure` | `AzureCdnInvalidator::new(subscription, group, profile, endpoint, tokens)` | une source de jetons d'accès OAuth2 |

Une purge qui échoue est notée dans les journaux et n'empêche jamais un enregistrement.

## 7. La recherche

Sur PostgreSQL, le site et l'API utilisent la recherche plein texte avec classement ; le CMS crée l'index lui-même. Sur SQLite et MySQL, la recherche trouve les mots dans les titres, les slugs et les descriptions, sans classement.

Pour Elasticsearch, compilez avec `search_elasticsearch` et installez-le au démarrage :

```rust
use rustango_cms::search_elasticsearch::{boxed, ElasticsearchBackend};

let es = ElasticsearchBackend::new("http://es:9200", "rcms-")?;   // un index par locataire : rcms-<slug>
// La première fois seulement, remplissez l'index de chaque locataire, avec le pool de ce locataire :
// es.reindex_all(&tenant_pool, "shop").await?;
rustango_cms::search::set_backend(boxed(es));
```

Après ce premier remplissage, chaque enregistrement met l'index à jour. La recherche de l'administration reste sur la base de données, car elle doit aussi trouver les brouillons.

## 8. Le planificateur

La publication planifiée et le retrait planifié des pages ont besoin de `spawn_schedule_sweeper` (voir la section 6 ; les projets créés avec `rcms new` l'appellent toutes les 60 secondes). Sans lui, les visiteurs voient quand même les bonnes pages, mais les listes, le cache et l'index de recherche ne se mettent à jour que lorsqu'un éditeur ouvre la liste des pages. Vous pouvez le lancer sans risque sur chaque serveur : chaque changement n'est fait qu'une fois.

## 9. Les emails

Le CMS envoie des emails pour les notifications de formulaire, les étapes des flux de travail et la réinitialisation des mots de passe, au moyen du mailer que vous lui donnez (`admin::router_with_mailer`, `admin::public_router_with_mailer`, `PublicRouter::with_form_mailer`). Les exemples affichent les emails dans la console. Pour de vrais emails, activez la fonctionnalité `email-smtp` de rustango et construisez un mailer à partir de vos réglages avec `rustango::email::from_settings`, configuré dans `config/prod_settings.toml` ou par des variables comme `RUSTANGO__MAIL__SMTP_HOST`, `RUSTANGO__MAIL__SMTP_USERNAME` et `RUSTANGO__MAIL__SMTP_PASSWORD`.

## 10. Journaux et contrôles de santé

- `RUST_LOG` définit le niveau des journaux, par exemple `info,sqlx=warn`. [Logging](../logging.md) (en anglais) liste toutes les cibles de journal et montre la sortie JSON.
- `RCMS_PERF_LOG=1` écrit une ligne par page avec la durée de chaque étape.
- `Cli::new()….with_health()` ajoute `/health` (le processus tourne) et `/ready` (la base de données répond) pour votre répartiteur de charge.

## Plusieurs serveurs

Tout ce qui précède fonctionne avec plus d'un serveur si :

- chaque serveur a les **mêmes** secrets (section 2) — ou partage `./var/.rustango_cms_signing.key`,
- les médias sont sur S3 (section 5), et non sur le disque d'un serveur,
- le cache des pages est partagé (Redis…), et non en mémoire,
- `dbmigrate apply` est lancé une fois par déploiement, et non une fois par serveur,
- les connexions refusées sont comptées dans la base de registre : chaque serveur les connaît. C'est l'appel `rustango_cms::shared_cache::install()` de `main.rs` qui s'en charge ; pour les compter dans Redis, appelez `rustango::cache::configure_shared` avant lui.

## Tous les réglages

| Variable | Section |
|---|---|
| `DATABASE_URL`, `RCMS_DB_CONNECTIONS_PER_SITE` | 3 |
| `RUSTANGO_ENV`, `RUSTANGO_SESSION_SECRET`, `RUSTANGO_SECRET_KEY`, `RUSTANGO_TENANT_ROLE_SECRET`, `RCMS_SECRET_KEY`, `RCMS_RENDITION_SIGNING_KEY` | 2 |
| `RUSTANGO_BIND`, `RUSTANGO_APEX_DOMAIN`, `RCMS_SITE_HOST_SUFFIXES`, `RCMS_TRUSTED_PROXIES` | 4 |
| `RCMS_MEDIA_BACKEND`, `RCMS_S3_*`, `RCMS_MEDIA_TENANT_BUCKETS`, `RCMS_MEDIA_TENANT_CDNS`, `RCMS_MEDIA_CDN_BASE` | 5 |
| `RCMS_API_CORS_ORIGINS` | [API JSON headless](api.md) |
| `RCMS_DEFAULT_TIMEZONE`, `RCMS_DEFAULT_ADMIN_LOCALE` | le fuseau horaire et la langue de l'administration pour les utilisateurs qui n'en ont pas choisi |
| `RCMS_NOTIFY_ALLOW_PRIVATE` | `1` permet aux webhooks de notification d'atteindre des adresses de réseau privé |
| `RUST_LOG`, `RCMS_PERF_LOG` | 10 |
| `RCMS_SITE_DIR` | 1 (projets créés avec `rcms new`) |

## Vérifier le résultat

- `./yoursite check --deploy` ne liste aucune erreur. Son avertissement sur `RUSTANGO_BIND` à `127.0.0.1` est normal derrière un proxy inverse.
- La page de connexion répond en HTTPS, et ses cookies portent `Secure`.
- Après un redémarrage, vous êtes toujours connecté.
- Une page que vous publiez apparaît tout de suite, même avec le cache des pages activé.
- Une page planifiée est mise en ligne dans la minute qui suit l'heure prévue.

## Suite

- [API JSON headless](api.md) — si un autre programme affiche votre contenu.
- [Logging](../logging.md) (en anglais) — cibles de journal, journaux JSON et OpenTelemetry.
