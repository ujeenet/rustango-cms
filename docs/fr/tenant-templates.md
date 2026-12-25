# Des modèles par locataire

Dans une installation multisite, les locataires doivent pouvoir avoir une
apparence différente sans que leur code diffère. Chaque locataire peut
remplacer n'importe quel modèle public depuis son propre dossier, et garde
le jeu global pour tout ce qu'il n'a pas touché.

## Organisation des dossiers

```text
{base_dir}/
  templates/                 # le jeu global — le glob public existant
    _base.html
    landing.html
    blocks/hero.html
  templates_tenants/         # un dossier par slug de locataire
    acme/
      _base.html             # l'emporte sur templates/_base.html
    globex/
      landing.html           # l'emporte ; son _base.html reste le global
```

Les noms sont relatifs au dossier du locataire : `acme/blocks/hero.html`
est donc enregistré sous le nom `blocks/hero.html`, le même que dans le jeu
global. On peut ainsi copier un modèle depuis `templates/` et le déposer
dans le dossier d'un locataire **sans le modifier**, `{% extends %}`
compris.

`templates_tenants/` doit se trouver **en dehors** du glob
`templates/**/*.html`. À l'intérieur, les fichiers de chaque locataire
seraient chargés dans l'instance de tous les locataires.

## L'activer

Construisez **une seule** instance et partagez-la, pour que le moteur de
rendu, l'éditeur de l'administration et les outils MCP lisent et écrivent
tous le même cache :

```rust
let overrides = Arc::new(
    TenantTemplates::new(Arc::clone(&tera), format!("{base_dir}/templates_tenants"))
        .with_global_dir(format!("{base_dir}/templates")),
);
tenant_templates::install(Arc::clone(&overrides));   // éditeur + outils MCP

let public = PublicRouter::new(tera)
    .tenant_templates_shared(Arc::clone(&overrides)) // moteur de rendu
    .build();
```

Sans cela, rien ne change : chaque locataire est affiché avec le jeu
global, exactement comme avant.

Les deux moitiés échouent **séparément et sans bruit**, ce qu'il vaut mieux
savoir avant de chercher une panne :

| Ce qui manque | Symptôme |
| --- | --- |
| `tenant_templates_shared` (ou `tenant_templates`) | les modèles du locataire sont modifiables mais jamais affichés — le site les ignore |
| `install` | la page de l'éditeur et tous les outils MCP de modèles répondent *"per-tenant templates are not configured on this deployment"* (les modèles par locataire ne sont pas configurés sur ce déploiement) |
| les deux, c'est-à-dire `new` seul | la fonctionnalité est inactive aux trois endroits |

N'utilisez `tenant_templates(overrides)` — la forme sans `Arc` — que si
l'hôte veut vraiment le rendu sans l'éditeur. Passer une instance
*distincte* à `install` est la seule vraie erreur ici : l'éditeur écrirait
alors des fichiers qu'un autre cache est en train de servir, et les
enregistrements sembleraient sans effet jusqu'à la fin de l'intervalle de
rechargement de l'autre instance.

C'est `with_global_dir` qui permet à l'éditeur de montrer le modèle de
repli dont un locataire hériterait, et d'en faire le point de départ d'un
nouveau modèle ; sans lui, l'éditeur ne liste que les modèles propres au
locataire qui existent déjà.

## Déployer un changement

Les modèles sont des artefacts de déploiement, pas du code. Déposez un
dossier, et la requête suivante le prend en compte :

| | Recompiler | Redémarrer |
| --- | --- | --- |
| Un modèle public d'un locataire | non | non |
| Un modèle public global | non | oui — le Tera global est construit au démarrage |
| Un modèle de l'administration | **oui** — `include_str!`, intégré au binaire | sans objet |

La politique de rechargement se choisit pour chaque déploiement :

```rust
TenantTemplates::new(tera, root)
    .with_reload(Reload::Always)                            // dev
    .with_reload(Reload::Every(Duration::from_secs(30)))    // 5 s par défaut
    .with_reload(Reload::Never)                             // seulement si chaque déploiement recompile
```

`Every` prend une empreinte du dossier d'un locataire à cette fréquence au
maximum — noms, tailles et dates de modification des fichiers, pas leur
contenu. Remarquer un changement coûte donc un parcours de dossier, pas une
lecture.

## Modifier depuis l'administration

**Conception → Modèles** (superutilisateurs seulement) liste tous les
modèles avec lesquels le site s'affiche — ceux du locataire et les noms
globaux dont il hérite — et permet de les modifier dans CodeMirror, avec
une coloration syntaxique adaptée à Tera.

* **Personnaliser** un modèle hérité : l'éditeur s'ouvre avec le contenu
  du modèle global, et l'enregistrement écrit une copie pour ce locataire
  seulement.
* **Restaurer** supprime la copie du locataire ; le modèle global n'est pas
  touché. C'est refusé quand un type de page s'affiche avec ce modèle et
  qu'aucune version globale ne prendrait le relais — sinon toutes les pages
  de ce type répondraient par une erreur 500.
* **Nouveau modèle** en crée un à partir d'un nom.

Le bouton **Valider** vérifie le contenu sans l'enregistrer et répond sur
place : vous ne perdez pas la position du curseur. L'enregistrement valide
aussi — le bouton sert à avancer vite, ce n'est pas lui le filet de
sécurité.

Un enregistrement est validé avant toute écriture, avec la même instance
que celle que construit le moteur de rendu : `{% extends "_base.html" %}`
est donc résolu, et un parent manquant est repéré, pas seulement une faute
de syntaxe. Un enregistrement refusé réaffiche la page avec l'erreur
d'analyse et le texte de l'auteur intact.

L'accès dépend de la permission **`cms_template.edit`**, avec l'exception
habituelle pour les superutilisateurs — elle est donnée d'office à
**Developer** et **Administrator**, et ajoutée aux deux lors d'une mise à
niveau. Editor et Viewer ne la reçoivent volontairement pas : un modèle est
proche du code. Tera ne peut pas atteindre Rust, lancer un processus ou
lire des fichiers, mais toutes les fonctions et tous les filtres que l'hôte
a enregistrés peuvent y être appelés.

Donnez-la à un autre rôle dans **Utilisateurs et rôles → Rôles**, comme n'importe quelle
autre permission.

**L'éditeur écrit sur le disque local.** Avec plus d'un réplica derrière un
répartiteur de charge, un enregistrement arrive sur une machine et les
autres ne le voient jamais ; sur un système de fichiers éphémère, il est
perdu au déploiement suivant. Utilisez l'éditeur là où il n'y a qu'un seul
serveur d'application, ou là où le dossier est sur un stockage partagé —
sinon, gardez les modèles dans git et considérez l'éditeur comme étant en
lecture seule.

## Attribuer un modèle à un type de page

`render.rs` affiche `page_type.default_template` : *quel* fichier un type
utilise a donc toujours été une donnée — mais la ligne était écrite une
seule fois, à la création, et montrée en lecture seule. **Types de page →
la cellule du modèle** ouvre maintenant un sélecteur.

Les choix viennent de l'instance Tera du locataire plutôt que du contenu
d'un dossier. Ils comprennent donc les modèles que l'hôte a enregistrés en
code (qui n'ont pas de fichier à examiner) à côté de ceux du disque — et
c'est exactement l'ensemble où le moteur de rendu cherchera. L'habillage de
l'administration est écarté. Un nom introuvable est refusé et non
enregistré, car toutes les pages de ce type répondraient par une erreur
500.

Les types de page créés dans le constructeur marchent de la même façon. Un
type créé dans l'interface commence avec `rcms_admin/schema_page.html` — le
modèle générique des schémas définis dans l'interface, qui se trouve dans
l'espace de noms de l'administration mais *est* un modèle de page publique
— et vous pouvez lui donner ici un modèle à vous. Le modèle actuel d'un
type apparaît toujours dans le sélecteur, même s'il ne serait pas proposé
autrement : ouvrir le formulaire et enregistrer ne peut donc pas le changer
en silence.

Choisir **— aucun —** a un sens, ce n'est pas « non défini » : sans modèle,
un type de page n'a pas de représentation HTML et ne sert que du JSON
(`page_view::resolve_kind`). Le formulaire le dit dans les deux sens.

## Ce que cela coûte

Mesuré sur une compilation en mode release, avec un corpus global de
60 modèles
(`cargo test --features sqlite --lib cost_of -- --ignored --nocapture`) :

| Modèles du locataire | Construction à froid | Lecture en cache | Prise d'empreinte |
| --- | --- | --- | --- |
| aucun | — | **1,05 µs** | — |
| 1 | 309 µs | **2,4 µs** | 19 µs |
| 5 | 396 µs | **1,5 µs** | 29 µs |
| 20 | 977 µs | **1,3 µs** | 78 µs |

Pour un rendu de page d'environ 4,5 ms, le chemin en cache représente
**environ 0,03 %** — moins que le bruit de mesure, et les durées de bout en
bout pour des locataires avec 0, 1 et 2 modèles propres étaient identiques.
Un locataire sans dossier coûte un clone d'`Arc`.

Deux choses ont un coût, et les deux sont bornées :

* **La prise d'empreinte** — un parcours du dossier du locataire, au plus
  une fois par intervalle `Reload` et par locataire, pas à chaque requête.
  19 à 78 µs à ces tailles. Pour un locataire avec des centaines de modèles
  propres, augmentez l'intervalle ou utilisez `Reload::Never`.
* **Une construction à froid** — de 0,3 à 1 ms, à la première requête d'un
  locataire et après une éviction. C'est le chiffre qui compte à grande
  échelle : au-delà de la limite de 64 entrées, le locataire utilisé le
  moins récemment est évincé. Avec **plus d'environ 64 locataires actifs en
  même temps**, les moins sollicités paient donc une reconstruction à
  chaque requête. Augmentez `with_capacity` selon votre nombre de
  locataires très actifs, et n'oubliez pas que chaque instance en cache
  contient un clone du corpus.



L'instance d'un locataire est un clone du Tera global, plus l'analyse des
fichiers propres à ce locataire. C'est le clone qui domine (environ 2,4 ms
pour un corpus complet) : les instances sont donc mises en cache, et ce
cache est borné — à 64 par défaut, comme le `max_cached_scoped_pools` du
framework. Au-delà de la limite, le locataire utilisé le moins récemment
est évincé, puis reconstruit à sa requête suivante ; c'est un coût, jamais
un changement de comportement.

Un locataire **sans** dossier reçoit l'instance globale elle-même — pas de
clone, pas de place dans le cache. Le cas courant est gratuit.

Quand c'est possible, donnez à `TenantTemplates::new` un Tera qui ne
contient que les modèles *publics*. Une instance qui porte aussi le corpus
de l'administration rend chaque clone bien plus gros, et le rendu public
n'étend jamais un modèle de l'administration.

## Depuis un agent (MCP)

La compétence `cms-templates` apporte cinq outils, soumis à la même
permission `cms_template.edit` :

| Outil | Ce qu'il fait |
| --- | --- |
| `list_templates` | les modèles du locataire et les noms hérités, avec leur `source` |
| `read_template` | la copie du locataire, sinon le contenu hérité |
| `validate_template` | analyse un contenu **sans l'écrire** |
| `write_template` | crée ou remplace un modèle du locataire |
| `set_page_type_template` | attribue un modèle à un type de page |

Un agent peut **attribuer** des modèles aux types de page, mais ne peut pas
**créer** un type de page — il n'y a pas d'outil `create_page_type`. Les
types se créent dans l'interface (Types de page → Nouveau), y compris ceux
du constructeur ; MCP les relie ensuite à un modèle.

**L'absence d'outil de suppression est voulue.** Créer et modifier sont
des opérations rattrapables — le contenu précédent est dans git, et un
contenu cassé est refusé avant d'être écrit. Supprimer un modèle du
locataire est la seule opération qu'un agent ne peut ni examiner d'avance
ni annuler : le locataire revient en silence au modèle global, et la
personnalisation est perdue. La restauration reste dans l'administration,
derrière une demande de confirmation, là où une personne décide. Un agent
qui veut qu'un modèle cesse de faire quelque chose en réécrit le contenu.

Le locataire vient du jeton (`ctx.agent.tenant`), qui est lié à un seul
locataire : un agent ne peut donc pas viser le dossier d'un autre
locataire, même par son nom.

## Comment l'accès aux dossiers des locataires est contrôlé

Quatre couches, dans l'ordre où une requête les rencontre :

1. **Le locataire n'est pas un paramètre.** Le slug vient de
   `tenant.org.slug` — trouvé dans le registre à partir du `Host` de la
   requête — jamais d'un champ de formulaire ni de l'URL. Aucune entrée ne
   permet de choisir *quel* dossier de locataire est touché.
2. **La permission** : `cms_template.edit`, avec l'exception pour les
   superutilisateurs.
3. **Le nom est validé en tant que texte.** `safe_name` refuse `..` dans
   n'importe quel segment, les chemins absolus, les barres obliques
   inverses, les fichiers cachés (qui commencent par un point) et tout ce
   qui ne finit pas par `.html`. Un `/` au début est retiré par commodité :
   `/etc/passwd.html` devient donc un modèle au nom curieux *à l'intérieur*
   du dossier du locataire, et non une évasion.
4. **Le chemin résolu est vérifié.** Chaque lecture, écriture, suppression
   et parcours de dossier exige que le chemin — liens symboliques résolus —
   se trouve dans le dossier de ce locataire.

La couche 4 existe parce que les couches 1 à 3 ne portent que sur le
*texte*. Un lien symbolique déjà présent sur le disque a un nom tout à fait
ordinaire : un lien `templates_tenants/acme/peek.html` pointant vers le
fichier d'un autre locataire permettait à `acme` de le lire **et de
l'écraser**. Les modèles arrivent par rsync ou par git, où un lien
symbolique passe facilement inaperçu à la relecture : la vérification doit
donc porter sur l'endroit où le chemin aboutit vraiment. Elle s'applique au
parcours autant qu'aux écritures — sinon le lien serait toujours *affiché*,
ce qui reviendrait à fermer la porte en laissant une fenêtre ouverte.

Un lien symbolique qui reste dans l'arborescence du locataire ne pose pas
de problème : la règle est de rester à l'intérieur, pas d'interdire les
liens.

Ce que cela **ne** contrôle **pas** : tout ce qui a accès au dossier racine
par le système de fichiers. Tous les locataires vivent sous une même
racine : un opérateur, une chaîne de déploiement ou un autre processus de la
machine peut donc atteindre les modèles de chaque locataire. La frontière
est ici l'application, pas le système de fichiers.

## Comportement en cas d'échec

- Un modèle de locataire qui ne s'analyse pas est ignoré avec un
  avertissement, et ce nom revient au modèle global. Un mauvais fichier
  coûte une page, pas tout le site du locataire.
- Si les modèles d'un locataire, pris ensemble, cassent l'héritage, le
  locataire est servi avec les modèles globaux et l'erreur est notée dans
  les journaux.
- Un slug qui pourrait sortir de la racine (`..`, `a/b`) est refusé.

## Le piège de la dérive

Un modèle propre à un locataire est un fork. Un locataire qui copie
`_base.html` cesse de recevoir toutes les améliorations ultérieures du
modèle global — de la même façon que le `_base.html` personnalisé de
l'administration de la documentation s'est écarté en silence de la version
fournie.

Remplacez de préférence les modèles de page et les blocs plutôt que
l'habillage de base. Et quand un locataire fait quand même un fork d'une
base, notez de quelle version il est parti, pour que la dérive soit visible
au lieu d'être découverte.
