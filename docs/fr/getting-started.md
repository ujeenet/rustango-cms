# Premiers pas : créer un blog avec Rustango-CMS

Ce guide pas à pas vous accompagne depuis un répertoire vide jusqu'à un blog fonctionnel doté d'une interface d'administration éditoriale : une arborescence de pages, deux types de pages, un corps en Markdown stocké dans sa propre table de base de données, et des pages publiques servies à partir de modèles (templates) que vous contrôlez. Aucun serveur de base de données n'est à installer — tout fonctionne ici avec SQLite.

> **Durée :** environ 20 minutes, dont la majeure partie est consacrée à l'attente de la première compilation.
> **Version exécutable :** chaque étape ci-dessous génère le projet disponible dans [`examples/cms_demo`](../examples/cms_demo). Si quelque chose vous semble anormal, comparez votre code avec cet exemple.

---

## Prérequis

| Outil | Rôle | Installation |
| --- | --- | --- |
| Rust 1.88+ | Compilateur | [https://rustup.rs](https://rustup.rs) |
| Le générateur de structure, `rcms` | Génère un nouveau projet de site | `cargo install rcms-scaffold` |

`cargo install` télécharge uniquement le générateur de structure (*scaffolder*), un petit programme qui se compile en quelques secondes ; vous n'avez à l'installer qu'une seule fois. Le projet généré récupère ensuite `rustango-cms` et le framework `rustango` depuis crates.io.

Vérifiez votre environnement :

```bash
rustc --version    # doit afficher 1.88 ou une version plus récente
rcms --version     # le générateur ; sa version correspond à la version de Rustango-CMS qu'il crée

```

---

## Étape 1 : Générer le projet

Le générateur est `rcms` : il crée la structure d'un nouveau projet de site.

```bash
rcms new myblog --dir ~/projects --template blog

```

L'option `--template blog` fournit une page d'accueil ainsi qu'un type d'article doté d'un véritable corps en Markdown. (L'autre option, `--template minimal`, crée les mêmes deux types de pages sans champs typés — pratique lorsque vous souhaitez concevoir vos propres modèles de zéro.)

> **Vous préférez un site prêt à l'emploi ?** Les options `--theme blog`, `--theme news`, `--theme portfolio` ou `--theme blog-portfolio` créent un site complet avec des pages, des menus et des couleurs, sans modèles Rust à écrire. Consultez [Thèmes de démarrage](themes.md). Ce guide construit un site manuellement afin de vous montrer comment chaque élément fonctionne.

La commande affiche exactement les instructions suivantes à exécuter :

```
Created Rustango-CMS project `myblog` (blog template) at /Users/you/projects/myblog

Next:
  cd /Users/you/projects/myblog
  cargo run -- makemigrations   # emits cms_article_page
  cargo run -- quickstart

```

Toutes les commandes de ce guide sont identiques sous bash, zsh et Windows PowerShell. Le projet conserve l'emplacement de sa base de données dans un fichier `.env` et compile pour SQLite par défaut ; il n'y a donc aucune variable à exporter ni aucun drapeau (*flag*) à passer.

> **Sous Windows**, utilisez `$HOME` au lieu de `~` dans les chemins : `--dir $HOME\projects`. PowerShell ne développe pas toujours `~`, ce qui créerait un dossier littéralement nommé `~`.

Voici l'arborescence générée :

```
myblog/
├── Cargo.toml              # dépend de rustango-cms + rustango
├── .env                    # DATABASE_URL pour la base SQLite locale
├── .env.example            # chaque paramètre, documenté
├── .gitignore
├── README.md               # les mêmes commandes, conservées pour plus tard
├── migrations/             # écrites au premier lancement : les migrations du CMS, puis les vôtres
├── src/
│   ├── main.rs             # relie l'administration et le routeur public
│   ├── models.rs           # vos types de pages
│   └── quickstart.rs       # la configuration locale en une seule commande
└── templates/
    ├── _site.css.html      # styles de départ, inclus par les deux templates
    ├── home_page.html
    └── article_page.html

```

Deux éléments sont destinés à être modifiés par vos soins ; vous pouvez ignorer le reste dans un premier temps. `src/models.rs` définit les types de pages existants, et `templates/` détermine leur apparence.

---

## Étape 2 : Générer votre propre migration

À partir d'ici, toutes les commandes s'exécutent à l'intérieur du projet :

```bash
cd ~/projects/myblog

```

Les deux types de pages dans `src/models.rs` vous appartiennent et ne font pas partie du noyau du CMS ; leurs tables ne figurent donc pas dans les migrations fournies par défaut. `ArticlePage` stocke son contenu dans une table nommée `cms_article_page`, et la commande suivante génère la migration permettant de la créer :

```bash
cargo run -- makemigrations

```

La première compilation prend quelques minutes. Les commandes suivantes la réutiliseront.

```
no changes for registry scope
wrote migrations/0017_create_cms_article_page.json (tenant scope)
    + CreateTable("cms_article_page")
    + CreateIndex { name: "cms_article_page_page_id_idx", ... }

```

N'écrivez jamais ces fichiers JSON à la main : `makemigrations` compare vos modèles au dernier instantané (*snapshot*) et génère la différence. Relancez cette commande à chaque fois que vous modifiez un modèle, suivie de `cargo run -- migrate-tenants` pour l'appliquer.

---

## Étape 3 : Créer le site et le démarrer

```bash
cargo run -- quickstart

```

La commande vous demande un mot de passe pour l'utilisateur `admin` (au moins 12 caractères), puis démarre le serveur. Lors de la première exécution, elle effectue trois opérations au préalable :

1. **Création du registre.** rustango-cms est multi-tenant : une base de données de registre répertorie vos sites, et chaque site dispose de son propre stockage. Même un blog monosite passe par cette étape, ce qui vous permet d'ajouter un second site ultérieurement sans rien restructurer.
2. **Création du site `demo**` dans son propre fichier SQLite, `var/demo.db`, accessible via le nom d'hôte `demo.localhost`. Cela applique toutes les migrations, y compris celle de l'étape 2.
3. **Création de l'utilisateur `admin**`, afin que vous puissiez vous connecter.

Si vous relancez cette commande plus tard, elle ignorera ce qui existe déjà et démarrera simplement le serveur ; `cargo run -- runserver` fait la même chose. Pour effectuer ces étapes manuellement (un autre nom de site, un autre hôte), consultez le fichier `README.md` du projet.

> **L'envoi d'e-mails depuis les formulaires** nécessite un paramètre supplémentaire. Ajoutez une longue ligne aléatoire `RUSTANGO_SECRET_KEY=...` dans `.env` : elle chiffre les secrets stockés par le site, tels que les jetons de notification. Conservez la même clé d'un redémarrage à l'autre.

Laissez le serveur tourner et ouvrez [http://demo.localhost:8080/login](https://www.google.com/search?q=http://demo.localhost:8080/login). Le nom d'hôte a son importance : c'est ainsi que le serveur sait quel site vous demandez. `demo.localhost` pointe vers votre propre machine sans avoir à modifier le fichier `/etc/hosts`.

Connectez-vous en tant que `admin` avec le mot de passe que vous avez choisi. Vous arrivez sur le tableau de bord :

Tout est vide, ce qui est normal — vous n'avez encore rien créé.

---

## Étape 4 : Créer la page d'accueil

Cliquez sur **Pages** dans la barre latérale.

Sélectionnez **Create the first page** (Créer la première page). Le CMS vous demande quel type de page vous souhaitez créer :

Seuls deux types sont proposés, et « Article » n'en fait pas partie. C'est la configuration de `src/models.rs` qui entre en jeu :

```rust
#[async_trait]
impl PageTypeHandler for ArticlePage {
    fn allowed_parent_types(&self) -> &'static [&'static str] {
        &["HomePage"]
    }
    // …
}

```

Un article ne peut exister que sous une page d'accueil, le CMS ne le propose donc pas au sommet de l'arborescence. Il vous suffit de déclarer ce genre de règles une seule fois pour que l'interface d'administration les applique partout.

Choisissez **Home page**, donnez-lui le titre `My Blog` et définissez **Status** sur `Published`. Le slug se remplit automatiquement à partir du titre.

Cliquez sur **Create page**.

> Le slug correspond à ce qui apparaît dans l'URL ; cette page sera donc accessible à l'adresse `/my-blog`. Effacez complètement le slug si vous souhaitez plutôt placer la page à la racine du site — le texte d'aide sous le champ le précise, mais le remplissage automatique y aura déjà inscrit une valeur.

---

## Étape 5 : Rédiger un article

Ouvrez **My Blog**, puis cliquez sur **Add the first child** (Ajouter le premier enfant). Cette fois, le sélecteur de type affiche un choix différent :

Seul **Article** est proposé — c'est la même règle que précédemment, vue de l'autre côté. La bannière explique pourquoi : les options sont filtrées à la fois par `allowed_child_types` du parent et par `allowed_parent_types` du candidat.

Choisissez **Article**, intitulez-le `Hello, world`, définissez **Status** sur `Published` et, cette fois, cliquez sur **Create & keep editing** (Créer et continuer l'édition) afin de rester sur la page.

L'éditeur affiche maintenant des éléments absents de la page d'accueil : un champ **Body (Markdown)** doté d'une barre d'outils de mise en forme, ainsi qu'un sélecteur **Hero image**. Ils proviennent de la table d'extension typée de `ArticlePage` — ce sont de véritables colonnes déclarées dans `src/models.rs` :

```rust
#[derive(Model, Debug, Clone, Serialize, Deserialize)]
#[rustango(table = "cms_article_page", app = "site")]
pub struct ArticleBody {
    #[rustango(primary_key)]
    pub id: Auto<i64>,
    #[rustango(fk = "cms_page", on = "id", index, unique)]
    pub page_id: i64,
    #[rustango(max_length = 16000)]
    pub body_markdown: String,
    #[rustango(fk = "cms_media", on = "id")]
    pub hero_media_id: Option<i64>,
}

```

Saisissez du texte en Markdown dans le corps de l'article et cliquez sur **Save & keep editing**. Le volet d'aperçu à droite se met à jour :

> Le formulaire de création de page affiche également ces champs, vous permettant de remplir le contenu avant le premier enregistrement. Cette étape a utilisé **Create & keep editing** afin de rester dans l'éditeur et de visualiser l'aperçu.

---

## Étape 6 : Consulter le site

Ouvrez [http://demo.localhost:8080/my-blog](https://www.google.com/search?q=http://demo.localhost:8080/my-blog) :

L'article apparaît dans la liste parce que `templates/home_page.html` parcourt la variable `children`, que le CMS injecte dans le contexte de chaque page :

```html
{% for child in children %}
    <li><a href="{{ url_prefix }}/{{ child.slug }}">{{ child.title }}</a></li>
{% endfor %}

```

Suivez le lien :

Il s'agit du rendu de `templates/article_page.html`, suffisamment court pour être lu dans son intégralité :

```html
<article>
    <h1>{{ page.title }}</h1>
    {% if extension.hero_media_id %}
        <img src="{{ rcms_image_url(media_id=extension.hero_media_id, filter='fill-1200x600') }}"
             alt="{{ page.title }}">
    {% endif %}
    {{ extension.body_markdown | markdown | safe }}
</article>

```

`extension` correspond à l'enregistrement typé que vous avez vu dans l'éditeur. Le filtre `| markdown` le convertit en HTML ; `| safe` est indispensable à sa suite, car le filtre a déjà assaini (*sanitized*) sa sortie et Tera échapperait sinon les balises pour les afficher sous forme de texte brut.

---

## Comment tout s'articule

Trois concepts portent l'essentiel du CMS :

**L'arborescence des pages constitue le site.** Chaque page possède un parent, et l'URL est construite à partir des slugs le long du chemin. Déplacer une page dans l'administration modifie son URL, et ses pages enfants suivent le mouvement.

**Un type de page est une structure Rust associée à un gestionnaire (*handler*).** Le gestionnaire indique le nom du type, le template qui en assure le rendu et l'emplacement qu'il est autorisé à occuper dans l'arborescence. Le CMS lit ces réponses et construit l'interface d'administration autour d'elles : le sélecteur de type, la liste des champs et la validation.

**Les champs typés résident dans leur propre table.** Les données communes — titre, slug, statut, dates de publication — sont des colonnes de `cms_page`. Les champs propres à un type sont placés dans une table qui vous appartient, reliée par `page_id`. Le corps de vos articles est stocké dans des colonnes interrogeables, et non sous forme de JSON dans un blob.

Tout ce que voit un éditeur est généré à partir de ces trois principes. Vous n'avez écrit ni formulaire, ni vue de liste, ni route d'URL pour parvenir à ce résultat.

---

## Pour aller plus loin

* Modifiez `templates/_site.css.html` — il s'agit de CSS standard intégré directement dans les deux templates de pages, sans aucune autre dépendance.
* Ajoutez un troisième type de page : copiez le bloc `HomePage` dans `src/models.rs`, ajoutez une ligne de liaison forcée dans `src/main.rs` et exécutez `makemigrations` s'il comporte des champs typés.
* Passez à PostgreSQL lorsque vous serez prêt à déployer. Le fichier `README.md` généré présente la même séquence sans les options spécifiques à SQLite, et [Exécuter Rustango-CMS en production](production.md) couvre la gestion des secrets, les migrations, le proxy inverse, les médias et la mise en cache.