# Sites running Rustango-CMS

**Goal:** see real sites that run on Rustango-CMS, and what each of them uses.

Three public sites run on Rustango-CMS, all on **one small server with two CPU cores and 1 GB of memory**. On 21 December 2026 the three together used about 195 MB of it.

## rustango.com

[rustango.com](https://rustango.com) is the home of the Rustango web framework and its documentation.

[![The rustango.com home page with the heading "Fast to run. Fast to write."](img/sites/rustango.png)](https://rustango.com)

- About 280 pages in English, French, German and Spanish in the sitemap, and the older versions of the documentation next to them.
- Its own page types for versions, sections, articles, API reference, release notes and recipes.
- Every page is also served as Markdown, for AI agents.
- Runs on SQLite, about 100 MB of memory.

## im-fullstack.dev

[im-fullstack.dev](https://im-fullstack.dev) is a developer's portfolio and blog.

[![The im-fullstack.dev home page](img/sites/im-fullstack.png)](https://im-fullstack.dev)

- Six languages: English, French, Spanish, Polish, Ukrainian and Chinese.
- Its own blocks for charts, project cards and a résumé.
- Resized images for every screen size.
- Runs on SQLite, about 45 MB of memory.

## cms.rustango.com

The site you are reading: documentation, a tutorial and a blog.

[![The cms.rustango.com home page with the heading "The page-tree CMS for Rust."](img/sites/cms-docs.png)](https://cms.rustango.com)

- The chapters are Markdown files. The site turns them into pages when it starts.
- Served from the built-in page cache at more than 60,000 requests a second on a laptop ([the numbers](https://cms.rustango.com/#performance)).
- Runs on SQLite, about 45 MB of memory.

## What they have in common

- Each site is **one program**, a folder of templates and a database file. There is no separate web app, cache server or search server to run.
- Each has its own design. The templates are plain HTML files.
- Editors use the same admin on all three.

## Show your site

Do you run a site on Rustango-CMS? Tell us in the [discussions on GitHub](https://github.com/ujeenet/rustango-cms/discussions), and we can add it here.

## Next

- [Getting started](getting-started.md): build your own site.
- [Stability and upgrades](stability.md): how each release is tested, and what stays the same.
- [Run Rustango-CMS in production](production.md): put it on a server.
