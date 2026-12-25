# Se faire aider par un agent IA

**Objectif :** donner à un assistant IA sa propre clé, pour qu'il rédige à votre place de nouvelles pages de produits comme brouillons. Vous les lisez et vous les publiez vous-même.

**Pour qui :** les propriétaires de boutique et les éditeurs. Une partie s'adresse à la personne qui installe l'assistant sur un ordinateur.

**Durée :** environ 15 minutes.

Voici le chapitre 16 de [Construire une boutique de céramique, étape par étape](shop-overview.md).

## Comment ça marche

Beaucoup d'assistants IA (dans un éditeur de code, sur le bureau ou dans un terminal) peuvent utiliser des outils grâce à **MCP** (Model Context Protocol). Rustango-CMS a un serveur MCP intégré. Avec une clé, un assistant peut :

- lire vos types de page, vos pages, vos photos et les éléments de la Bibliothèque,
- créer et modifier des pages (toujours comme **brouillons**, sauf si vous autorisez la publication),
- téléverser des photos et les placer sur des pages,
- écrire des traductions et modifier des modèles, si vous l'autorisez.

L'assistant travaille **en votre nom** : le CMS vérifie les mêmes permissions que dans l'administration, et chaque modification apparaît sous votre nom dans l'historique de la page. Une clé peut en faire **moins** que vous, jamais plus.

## Les mots que vous allez rencontrer

| Mot | Ce qu'il veut dire |
|---|---|
| **Clé MCP** | Un texte secret qui permet à un assistant de travailler dans le CMS en votre nom. C'est comme un mot de passe, mais vous pouvez en créer plusieurs et arrêter chacune séparément. |
| **Compétence** | Un groupe de choses que l'assistant a le droit de faire : lire, écrire, publier, gérer les modèles, traduire. |
| **Révoquer** | Arrêter une clé. Elle cesse aussitôt de fonctionner. |

## Étapes

### 1. Créer une clé qui ne peut écrire que des brouillons

Dans le menu de gauche, en bas, près de votre nom, cliquez sur **Préférences**. Descendez jusqu'à **Clés MCP**.

Dans **Libellé de la clé**, tapez **Product writer**. Sous **Limiter à des compétences (facultatif)**, cochez seulement **CMS read** et **CMS write**. Ne cochez pas **CMS publish** : l'assistant peut écrire, mais vous seul pouvez mettre une page en ligne.

![La carte Clés MCP : « Product writer » comme libellé, et seulement CMS read et CMS write cochés](../img/shop/ai-01.png)

Cliquez sur **Créer une clé MCP**.

> **Pourquoi la limiter ?** Si aucune case n'est cochée, la clé peut faire tout ce que vous pouvez faire : publier, supprimer, modifier les modèles. Une clé prévue pour une tâche ne doit servir qu'à cette tâche.

### 2. Copier la clé

Une fenêtre affiche la clé. **C'est la seule fois que vous la voyez.** Cliquez sur **Copier** et gardez-la en lieu sûr, comme un mot de passe.

![La fenêtre « Copiez votre nouvelle clé MCP » avec la clé, un bouton Copier et l'adresse /cms-admin/mcp](../img/shop/ai-02.png)

La fenêtre indique aussi où l'assistant se connecte : `/cms-admin/mcp` sur votre site.

### 3. Connecter l'assistant

*Cette partie s'adresse à la personne qui installe l'assistant.*

Chaque client MCP a un fichier ou un écran de réglages pour les serveurs. Ajoutez un serveur avec :

- l'adresse `https://your-site.example/cms-admin/mcp` (pour la boutique d'exemple : `http://shop.localhost:8080/cms-admin/mcp`),
- l'en-tête `Authorization: Bearer <votre clé>`.

Beaucoup de clients lisent un fichier JSON de cette forme :

```json
{
  "mcpServers": {
    "clay-and-kiln": {
      "type": "http",
      "url": "http://shop.localhost:8080/cms-admin/mcp",
      "headers": { "Authorization": "Bearer 33acf47f.5a38…" }
    }
  }
}
```

Le serveur parle MCP sur HTTP (des requêtes JSON-RPC, avec un flux d'événements pour les clients qui en ouvrent un). Un client qui ne sait lancer que des programmes locaux peut l'atteindre par une passerelle HTTP vers stdio comme `mcp-remote` :

```sh
npx mcp-remote http://shop.localhost:8080/cms-admin/mcp --header "Authorization: Bearer $RCMS_KEY"
```

Quand la connexion fonctionne, l'assistant liste les outils qu'il a reçus. Avec la clé **Product writer**, il y en a 23 — `list_page_types`, `search_pages`, `get_page`, `create_page`, `update_page`, `upload_media`, `attach_media`, `submit_for_review` et les autres outils de lecture et d'écriture — et **pas** de `publish_page`.

### 4. Demander un produit

Parlez maintenant à l'assistant comme à une personne qui vous aide. Par exemple :

> Ajoute un nouveau produit sous Shop : « Speckled serving plate », 64 €, émail Satin white, avec la photo white serving bowl. Écris deux phrases courtes à son sujet. Garde-le comme brouillon.

L'assistant lit d'abord vos types de page. Il sait donc qu'un **Product** a un prix, un émail, une photo et une description, et qu'il ne peut se trouver que sous **Shop**. Puis il crée la page. Dans le protocole, c'est un seul appel à `create_page` :

```json
{
  "name": "create_page",
  "arguments": {
    "page_type": "product",
    "parent_id": 2,
    "title": "Speckled serving plate",
    "builder": {
      "price": 64,
      "glaze": "Satin white",
      "photo": 14,
      "description": "<p>A wide, flat plate for bread, cheese or fruit. The glaze has small dark speckles from iron in the clay.</p>"
    }
  }
}
```

La réponse indique que la page est `"status": "draft"`.

### 5. Vérifier le brouillon et le publier

Dans l'administration, ouvrez **Pages → Shop**. **Speckled serving plate** est là, comme **Brouillon**. Ouvrez-le : le prix, l'émail, la photo et le texte sont remplis, et l'aperçu montre la page avec votre design.

![L'éditeur de page avec le brouillon « Speckled serving plate » : prix 64, émail Satin white, la photo, et l'aperçu à droite](../img/shop/ai-03.png)

Modifiez ce qui ne vous plaît pas. Quand tout est bon, publiez la page comme au [chapitre 7](shop-products.md), ou envoyez-la en relecture si votre boutique utilise le flux de travail du [chapitre 14](shop-team.md).

Si vous demandez à cet assistant de publier, il ne peut pas : le CMS répond que `publish_page` n'est pas autorisé pour cette clé.

### 6. Arrêter une clé

De retour dans **Préférences → Clés MCP**, chaque clé a une ligne avec son libellé, le début de la clé et ses compétences. Cliquez sur **Révoquer** pour l'arrêter. La requête suivante faite avec cette clé reçoit « invalid token », tout de suite, sans délai.

![La liste des clés MCP : une ligne « Product writer » avec les compétences CMS read et CMS write, et un bouton Révoquer](../img/shop/ai-04.png)

> **Pour les administrateurs :** sous **Utilisateurs**, ouvrez la fiche d'une personne et vous trouverez la même carte **Clés MCP**. Vous pouvez y créer ou révoquer des clés pour cette personne, par exemple quand un assistant est remplacé. **Désactiver** supprime définitivement toutes les clés de cette personne.

## Ce que permet chaque compétence

| Compétence | Outils | Permission nécessaire |
|---|---|---|
| **CMS read** | `list_page_types`, `search_pages`, `get_page`, `list_locales`, `list_media`, `list_collections`, `list_snippets`, `list_translatable_fields`, `list_taxonomies` | voir les pages |
| **CMS write** | `create_page`, `update_page`, `upload_media`, `attach_media`, `upsert_snippet`, `submit_for_review`, `cancel_review`, `move_page`, `clone_page`, `schedule_page`, `list_page_revisions`, `revert_page`, `preview_link`, `set_page_privacy` | ajouter ou modifier des pages |
| **CMS publish** | `publish_page` | publier des pages |
| **CMS review** | `approve_review`, `reject_review` | voir les pages, et avoir le rôle de l'étape de relecture |
| **CMS structure** | `create_page_type`, `update_page_type`, `change_page_type` | construire des types de page |
| **CMS delete** | `delete_page`, `delete_media` | supprimer des pages ou des médias |
| **CMS media** | `update_media`, `replace_media`, `list_unused_media`, `upsert_collection` | modifier des médias, ou ajouter ou modifier des collections |
| **CMS redirects** | `list_redirects`, `upsert_redirect`, `delete_redirect` | voir, ajouter, modifier ou supprimer des redirections |
| **CMS library** | `get_library_item`, `list_forms` | voir la Bibliothèque |
| **CMS library, forms and categories** | `revert_library_item`, `publish_form`, `upsert_category`, `set_page_categories` | modifier la Bibliothèque, ou modifier des pages |
| **CMS form submissions** | `list_form_submissions` | voir la Bibliothèque |
| **CMS templates** | `list_templates`, `read_template`, `write_template`, `validate_template`, `set_page_type_template` | modifier les modèles |
| **CMS translate** | `upsert_translations` | modifier des pages |

Une compétence ne fonctionne que si le propriétaire de la clé a la permission correspondante. Une clé créée par une personne qui a le rôle **Editor**, sans la permission de publier, ne peut donc pas publier, même si **CMS publish** est coché. Si vous retirez une permission à une personne, ses clés la perdent dès la requête suivante.

## Vérifier le résultat

- La ligne de la clé dans **Clés MCP** montre **CMS read** et **CMS write**.
- L'assistant liste 23 outils, sans `publish_page`.
- Le nouveau produit est dans **Pages** comme **Brouillon**, et son historique montre votre nom.
- Après **Révoquer**, l'assistant reçoit « invalid token ».

## En cas de problème

| Problème | Que faire |
|---|---|
| L'assistant dit « missing or invalid agent token ». | La clé est fausse, révoquée, ou n'est pas précédée de `Bearer `. Créez une nouvelle clé. |
| L'assistant a moins d'outils que prévu. | La clé est limitée à certaines compétences, ou il vous manque une permission (voir le tableau). |
| « tool … is not authorized for this agent ». | La clé n'a pas de compétence qui contient cet outil. C'est justement le but : créez une autre clé si la tâche l'exige. |
| Toutes les requêtes échouent avec une erreur CSRF. | L'application hôte doit exempter `/cms-admin/mcp` du contrôle CSRF (`CsrfConfig::exempt_prefix(rustango_cms::mcp::MCP_PREFIX)`) ; la boutique d'exemple le fait. |
| La page arrive au mauvais endroit, ou elle est refusée. | Les règles de parent du type de page s'appliquent aussi à l'assistant. Un **Product** ne peut être que sous **Shop**. |

## Suite

Retour à [la liste des chapitres](shop-overview.md).
