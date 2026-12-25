//! Every template the crate ships must load under Tera 2, in the order a
//! host sets Tera up: helpers, then `register_templates`, then its own.
//! Tera 2 checks syntax, filters, functions and components at load time.

use std::path::{Path, PathBuf};

use tera::Tera;

/// The helpers the scaffold's `main.rs` registers before the templates.
fn host_tera() -> Tera {
    let mut tera = Tera::default();
    rustango_cms::markdown::register_tera_filter(&mut tera);
    rustango_cms::richtext::register_tera_filter(&mut tera);
    rustango_cms::translation::register_tera_filter(&mut tera);
    rustango_cms::block::tera_helpers::register_tera_function(&mut tera);
    rustango_cms::auto_menu::register_tera_function(&mut tera);
    rustango_cms::children_filtered::register_tera_function(&mut tera);
    rustango_cms::page_url::register_tera_function(&mut tera);
    rustango_cms::snippet_render::register_tera_function(&mut tera);
    rustango_cms::rendition::register_tera_function(&mut tera);
    rustango_cms::date_filters::register_tera_filters(&mut tera);
    rustango_cms::admin::register_templates(&mut tera)
        .unwrap_or_else(|e| panic!("bundled admin templates: {e}"));
    tera
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// `(name relative to dir, source)` for every `.html` under `dir`.
fn html_files(dir: &Path) -> Vec<(String, String)> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).expect("read template dir").flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, out);
            } else if path.extension().is_some_and(|e| e == "html") {
                let name = path.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
                out.push((name, std::fs::read_to_string(&path).expect("read template")));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

fn load(mut tera: Tera, label: &str, files: Vec<(String, String)>) {
    assert!(!files.is_empty(), "{label}: no templates found");
    if let Err(e) = tera.add_raw_templates(files) {
        panic!("{label}: {e}");
    }
}

#[test]
fn the_bundled_admin_templates_load() {
    host_tera();
}

#[test]
fn every_scaffold_theme_loads() {
    let themes = root().join("crates/rcms-scaffold/themes");
    let shared = html_files(&themes.join("_shared/templates"));
    let mut seen = 0;
    for entry in std::fs::read_dir(&themes).unwrap().flatten() {
        let dir = entry.path();
        if !dir.join("theme.json").is_file() {
            continue;
        }
        // The theme's own files replace the shared ones of the same name.
        let own = html_files(&dir.join("templates"));
        let mut files: Vec<_> = shared.iter().filter(|(n, _)| !own.iter().any(|(o, _)| o == n)).cloned().collect();
        files.extend(own);
        load(host_tera(), &format!("theme {}", dir.display()), files);
        seen += 1;
    }
    assert!(seen > 0, "no scaffold themes found");
}

#[test]
fn the_scaffold_starter_pages_load() {
    let assets = root().join("crates/rcms-scaffold/assets");
    let read = |f: &str| std::fs::read_to_string(assets.join(f)).unwrap();
    for article in ["article_page.html", "article_page_blog.html"] {
        let files = vec![
            ("_site.css.html".to_owned(), read("site.css.html")),
            ("home_page.html".to_owned(), read("home_page.html")),
            ("article_page.html".to_owned(), read(article)),
        ];
        load(host_tera(), article, files);
    }
}

#[test]
fn the_example_templates_load() {
    load(host_tera(), "cms_demo", html_files(&root().join("examples/cms_demo/templates")));
    // The shop registers two functions of its own in its `main.rs`.
    let mut shop = host_tera();
    for name in ["shop_css_version", "now"] {
        shop.register_function(name, |_: tera::Kwargs, _: &tera::State| {
            Ok::<_, tera::Error>(tera::Value::from("2026-01-01T00:00:00Z"))
        });
    }
    let mut files = html_files(&root().join("examples/ceramics_shop/templates"));
    files.extend(html_files(&root().join("examples/ceramics_shop/templates_admin")));
    load(shop, "ceramics_shop", files);
}
