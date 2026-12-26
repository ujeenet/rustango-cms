# Bien démarrer : créer un blog avec Rustango-CMS

Ce guide vous mène d'un dossier vide à un blog qui fonctionne, avec une administration pour les éditeurs : une arborescence de pages, deux types de page, un corps en Markdown enregistré dans sa propre table de base de données, et des pages publiques servies à partir de modèles qui vous appartiennent. Aucun serveur de base de données à installer : ici, tout fonctionne sur SQLite.

> **Durée :** environ 20 minutes, passées surtout à attendre la première compilation.
>
> **Version prête à lancer :** les étapes ci-dessous produisent le projet qui se trouve dans [`examples/cms_demo`](../../examples/cms_demo). Si quelque chose vous semble anormal, comparez avec lui.

---

## Ce qu'il vous faut d'abord

| Outil | Pourquoi | Installation |
|---|---|---|
| Rust 1.88+ | Le compilateur | <https://rustup.rs> |
| Le générateur de projets, `rcms` | Crée un nouveau projet de site | `cargo install rcms-scaffold` |

`cargo install` ne télécharge que le générateur, un petit programme qui se compile en quelques secondes ; vous ne l'installez qu'une fois. Le projet généré récupère `rustango-cms` et le framework `rustango` depuis crates.io.

Vérifiez ce que vous avez :

```bash
rustc --version    # doit afficher 1.88 ou une version plus récente
rcms --version     # le générateur ; sa version est celle de Rustango-CMS qu'il installe
```

---

## Étape 1 : générer le projet

Le générateur s'appelle `rcms` : il crée un nouveau projet de site.

```bash
rcms new myblog --dir ~/projects --template blog
```

`--template blog` vous donne une page d'accueil et un type d'article avec un vrai corps en Markdown. (L'autre option, `--template minimal`, vous donne les deux mêmes types de page sans champs typés : utile quand vous voulez concevoir les vôtres à partir de zéro.)

> **Vous préférez un site déjà fini ?** `--theme blog`, `--theme news`, `--theme portfolio` ou `--theme blog-portfolio` crée un site complet, avec des pages, des menus et des couleurs, et sans modèles Rust. Voir [Thèmes de démarrage](themes.md). Ce guide construit un site à la main, pour que vous voyiez comment chaque pièce fonctionne.

Il affiche exactement ce qu'il faut lancer ensuite :

```
Created Rustango-CMS project `myblog` (blog template) at /Users/you/projects/myblog

Next:
  cd /Users/you/projects/myblog
  cargo run -- dbmigrate make   # emits cms_article_page
  cargo run -- quickstart
```

Toutes les commandes de ce guide sont les mêmes dans bash, zsh et Windows PowerShell. Le projet garde l'emplacement de sa base de données dans un fichier `.env` et se compile pour SQLite par défaut : il n'y a donc aucune variable à exporter et aucune option à passer.

> **Sous Windows**, utilisez `$HOME` au lieu de `~` dans les chemins : `--dir $HOME\projects`. PowerShell ne remplace pas toujours `~`, et vous obtiendriez un dossier qui s'appelle littéralement `~`.

Voici ce qu'il a écrit :

```
myblog/
├── Cargo.toml              # dépend de rustango-cms + rustango
├── .env                    # réglages locaux : la base SQLite, RUSTANGO_ENV=dev
├── .env.example            # tous les réglages, documentés
├── .gitignore
├── README.md               # les mêmes commandes, pour plus tard
├── cms/migrations/         # écrit au premier lancement : les migrations du CMS
├── migrations/             # les vôtres, écrites par `dbmigrate make`
├── src/
│   ├── main.rs             # relie l'administration et le routeur public
│   ├── models.rs           # vos types de page
│   └── quickstart.rs       # l'installation locale en une commande
└── templates/
    ├── _site.css.html      # styles de départ, inclus par les deux modèles
    ├── home_page.html
    └── article_page.html
```

Deux éléments sont à vous et faits pour être modifiés ; vous pouvez à peu près ignorer le reste au début. `src/models.rs` définit quelles sortes de pages existent, et `templates/` décide de leur apparence.

---

## Étape 2 : générer votre propre migration

À partir d'ici, tout se lance dans le projet :

```bash
cd ~/projects/myblog
```

Les deux types de page de `src/models.rs` sont à vous, pas au CMS : leurs tables ne sont donc pas dans les migrations fournies. `ArticlePage` enregistre son corps dans une table nommée `cms_article_page`, et cette commande écrit la migration qui la crée :

```bash
cargo run -- dbmigrate make
```

La première compilation prend quelques minutes. Les commandes suivantes la réutilisent.

```
Models seen (57):
  cms: …
  site: ArticleBody
Wrote /home/you/projects/myblog/migrations/0001_create_table_cms_article_page.json
  + create_table cms_article_page
```

`dbmigrate make` compare vos modèles de données avec les migrations que vous avez et écrit la différence. Relancez-la chaque fois que vous changez un modèle de données, puis lancez `cargo run -- dbmigrate apply`. Ajoutez les deux dossiers à votre dépôt git, et ne modifiez jamais les fichiers de `cms/migrations/` : ils appartiennent au CMS.

---

## Étape 3 : créer le site et le démarrer

```bash
cargo run -- quickstart
```

La commande demande un mot de passe pour l'utilisateur `admin` (12 caractères au minimum), puis démarre le serveur. Au premier lancement, elle fait d'abord trois choses :

1. **Elle crée le registre.** rustango-cms est multi-locataire : une base de données, le registre, connaît vos sites, et chaque site a son propre stockage. Même un blog à un seul site passe par là : vous pourrez ainsi ajouter un deuxième site plus tard sans rien restructurer.
2. **Elle crée le site `demo`** dans son propre fichier SQLite, `var/demo.db`, accessible sous le nom d'hôte `demo.localhost`. Toutes les migrations sont alors appliquées, y compris celle de l'étape 2.
3. **Elle crée l'utilisateur `admin`**, pour que vous puissiez vous connecter.

Si vous la relancez plus tard, elle saute ce qui existe déjà et démarre simplement le serveur ; `cargo run -- runserver` fait de même. Pour faire ces étapes à la main (un autre nom de site, un autre hôte), voir le README du projet.

> **Les emails envoyés par les formulaires** demandent un réglage de plus. Ajoutez à `.env` une ligne `RUSTANGO_SECRET_KEY=...` avec une longue valeur aléatoire : elle chiffre les secrets que le site enregistre, comme les jetons de notification. Gardez la même valeur d'un redémarrage à l'autre.

Laissez le serveur tourner et ouvrez <http://demo.localhost:8080/login>. Le nom d'hôte compte : c'est par lui que le serveur sait quel site vous demandez. `demo.localhost` mène à votre propre machine, sans rien modifier dans `/etc/hosts`.

![La page de connexion du CMS : une carte centrée avec les champs du nom d'utilisateur et du mot de passe](../img/gs-01-login.png)

Connectez-vous en tant que `admin` avec le mot de passe que vous avez choisi. Vous arrivez sur le tableau de bord :

![Le tableau de bord de l'administration : zéro page, zéro extrait et aucune modification récente sur une installation neuve](../img/gs-02-dashboard.png)

Tout est vide, et c'est normal : vous n'avez encore rien créé.

---

## Étape 4 : créer la page d'accueil

Cliquez sur **Pages** dans la barre latérale.

![L'écran Pages d'un site neuf, qui indique qu'il n'y a encore aucune page, avec un lien pour créer la première](../img/gs-03-pages-empty.png)

Choisissez **Créer la première page**. Le CMS demande quel type de page vous voulez :

![Le choix du type de page, qui propose deux types à la racine : Error page et Home page](../img/gs-04-choose-type.png)

Seuls deux types sont proposés, et « Article » n'en fait pas partie. C'est `src/models.rs` qui parle :

```rust
#[async_trait]
impl PageTypeHandler for ArticlePage {
    fn allowed_parent_types(&self) -> &'static [&'static str] {
        &["HomePage"]
    }
    // …
}
```

Un article ne peut vivre que sous une page d'accueil : le CMS ne le propose donc pas en haut de l'arborescence. Vous énoncez ce genre de règle une seule fois, et l'administration l'applique partout.

Choisissez **Home page**, donnez-lui le titre `My Blog` et mettez le **Statut** sur **Publié**. Le slug se remplit tout seul à partir du titre.

![Le formulaire de nouvelle page avec le titre « My Blog », le slug « my-blog » et le statut Publié](../img/gs-05-new-home-page.png)

Cliquez sur **Créer la page**.

> Le slug est ce qui apparaît dans l'URL : cette page sera donc servie à l'adresse `/my-blog`. Si vous voulez plutôt une page à la racine du site, videz complètement le slug. Le texte d'aide sous le champ le dit, mais le remplissage automatique y aura déjà mis quelque chose.

---

## Étape 5 : écrire un article

De retour sur **Pages**, ouvrez le menu ⋮ de **My Blog** et choisissez **+ Page enfant**. Cette fois, le choix du type est différent :

![Le choix du type sous My Blog, qui ne propose que Article](../img/gs-06-add-child-type.png)

Seul **Article** est proposé : c'est la même règle que tout à l'heure, vue de l'autre côté. Le bandeau explique pourquoi : les choix sont filtrés à la fois par les `allowed_child_types` du parent et par les `allowed_parent_types` du candidat.

Choisissez **Article**, donnez-lui le titre `Hello, world`, mettez le **Statut** sur **Publié** et, cette fois, utilisez **Créer et continuer la modification** pour rester sur la page.

L'éditeur montre maintenant ce que la page d'accueil n'avait pas : un champ **Body (Markdown)** avec une barre de mise en forme, et un sélecteur **Hero image**. Ils viennent de la table d'extension typée d'`ArticlePage` : ce sont de vraies colonnes, déclarées dans `src/models.rs` :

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

Tapez un peu de Markdown dans le corps et cliquez sur **Enregistrer et continuer la modification**. Le volet d'aperçu, à droite, se met à jour :

![L'éditeur de page, avec un corps en Markdown à gauche et un aperçu en direct de l'article à droite](../img/gs-07-editor-with-preview.png)

> Le formulaire de nouvelle page montre aussi ces champs : vous pouvez donc remplir le corps avant le premier enregistrement. Cette étape a utilisé **Créer et continuer la modification** pour que vous restiez dans l'éditeur et que vous voyiez l'aperçu.

---

## Étape 6 : regarder le site

Ouvrez <http://demo.localhost:8080/my-blog> :

![La page d'accueil publique, qui liste « Hello, world » sous un titre Articles](../img/gs-08-home-rendered.png)

L'article est listé parce que `templates/home_page.html` parcourt `children`, que le CMS met dans le contexte de chaque page :

```html
{% for child in children %}
    <li><a href="{{ child | page_href }}">{{ child.title }}</a></li>
{% endfor %}
```

Suivez le lien :

![L'article affiché, avec des titres, une liste à puces et une citation qui viennent du corps en Markdown](../img/gs-09-article-rendered.png)

C'est `templates/article_page.html`, assez court pour être lu en entier :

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

`extension` est la ligne typée que vous avez vue dans l'éditeur. `| markdown` la transforme en HTML ; `| safe` est obligatoire juste après, car le filtre a déjà nettoyé sa sortie, et Tera échapperait sinon les balises et les afficherait comme du texte.

---

## Comment tout s'assemble

Trois idées portent l'essentiel du CMS :

**L'arborescence de pages est le site.** Chaque page a un parent, et l'URL est construite à partir des slugs le long du chemin. Déplacer une page dans l'administration déplace son URL, et ses enfants la suivent.

**Un type de page est une struct Rust et un handler.** Le handler dit comment s'appelle le type, quel modèle l'affiche et où il a le droit de se trouver dans l'arborescence. Le CMS lit ces réponses et construit l'administration autour d'elles : le choix du type, la liste des champs, la validation.

**Les champs typés vivent dans leur propre table.** Ce qui est commun (titre, slug, statut, dates de publication) est en colonnes dans `cms_page`. Les champs propres à un type vont dans une table qui vous appartient, reliée par `page_id`. Le corps de vos articles est une colonne que vous pouvez interroger, pas du JSON dans un blob.

Tout ce que voit un éditeur est généré à partir de ces trois idées. Pour en arriver là, vous n'avez écrit ni formulaire, ni vue de liste, ni route d'URL.

---

## Pour continuer

- Modifiez `templates/_site.css.html` : c'est du simple CSS, inséré dans les deux modèles de page, et rien d'autre n'en dépend.
- Ajoutez un troisième type de page : copiez le bloc `HomePage` dans `src/models.rs`, ajoutez une ligne « force-link » dans `src/main.rs`, et lancez `dbmigrate make` s'il a des champs typés.
- Passez à PostgreSQL quand vous êtes prêt à déployer. Le `README.md` généré donne les commandes à utiliser, et [Mettre Rustango-CMS en production](production.md) traite des secrets, des migrations, du proxy inverse, des médias et du cache.
- Faites tourner un deuxième site web à partir du même projet : [Ajouter un deuxième site à la même installation](second-site.md).
