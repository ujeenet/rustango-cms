//! Sites served under a path on the main domain (`example.com/acme/`)
//! rather than on a host of their own.
//!
//! The framework finds the site from the path and takes the prefix off
//! before the host's routes run (`/acme/about` arrives as `/about`), but
//! every CMS link, redirect and cookie is written from the site's root.
//! [`serve`] wraps the host's router and puts the prefix back on the way
//! out: redirects, cookie paths, and the root-relative addresses in HTML,
//! CSS, JavaScript and JSON (links, pictures, forms, and the admin's own
//! `/cms-admin/…` calls). Absolute addresses (sitemap, feeds, robots.txt)
//! carry it through [`PREFIX_HEADER`].
//!
//! A host wires both halves:
//!
//! ```ignore
//! rustango::manage::Cli::new()
//!     .tenancy()
//!     .tenant_header(rustango_cms::path_prefix::tenant_header())
//!     .api(rustango_cms::path_prefix::serve(api))
//! ```
//!
//! Sites on their own host pass through untouched.

use std::sync::LazyLock;

use axum::body::Body;
use axum::http::{header, HeaderName, HeaderValue, Request, Response};
use axum::Router;
use regex::{Captures, Regex};
use rustango::core::tenant::TenantPathPrefix;

/// The header [`tenant_header`] reads. A copy sent by a client is dropped.
pub const TENANT_HEADER: &str = "x-rcms-path-tenant";

/// The prefix taken off the request (`/acme`). Set only by [`serve`];
/// absolute addresses add it after the host.
pub const PREFIX_HEADER: &str = "x-rcms-path-prefix";

/// Largest response body rewritten; a bigger one is sent as it is.
const MAX_REWRITE: usize = 32 * 1024 * 1024;

/// For `Cli::tenant_header`. It accepts no site: the framework finds a
/// path's site by itself, and a client must not be able to name one. Kept so
/// that a `main.rs` that calls it goes on working.
#[must_use]
pub fn tenant_header() -> rustango::tenancy::HeaderResolver {
    rustango::tenancy::HeaderResolver::new(HeaderName::from_static(TENANT_HEADER)).allow_only(Vec::<String>::new())
}

/// The prefix [`serve`] took off this request, if any.
#[must_use]
pub fn of(headers: &axum::http::HeaderMap) -> Option<&str> {
    headers.get(PREFIX_HEADER).and_then(|v| v.to_str().ok()).filter(|p| p.starts_with('/'))
}

/// `path` as the site sees it: without the prefix [`serve`] took off this
/// request. For addresses the browser reports (`location.pathname`, a
/// `Referer`) and a `?next=`, which [`serve`] prefixed on the way out.
#[must_use]
pub fn site_path<'a>(headers: &axum::http::HeaderMap, path: &'a str) -> &'a str {
    match of(headers).and_then(|p| path.strip_prefix(p)) {
        Some("") => "/",
        Some(rest) if rest.starts_with('/') => rest,
        _ => path,
    }
}

/// `router`, answering with the prefix on its addresses when the site is
/// served under one.
pub fn serve(router: Router) -> Router {
    router.layer(axum::middleware::from_fn(|req: Request<Body>, next: axum::middleware::Next| {
        let prefix = TenantPathPrefix::get(req.extensions()).map(|p| p.as_str().to_owned());
        under(prefix, req, next)
    }))
}

/// Run `req`, whose path no longer shows `prefix`.
async fn under(prefix: Option<String>, mut req: Request<Body>, next: axum::middleware::Next) -> Response<Body> {
    // Only this function may name the prefix.
    req.headers_mut().remove(TENANT_HEADER);
    req.headers_mut().remove(PREFIX_HEADER);
    let Some(prefix) = prefix.filter(|p| !p.is_empty()) else {
        return next.run(req).await;
    };
    let Ok(value) = HeaderValue::from_str(&prefix) else {
        return next.run(req).await;
    };
    req.headers_mut().insert(PREFIX_HEADER, value);
    // The page cache keys on this; a purge names the address without prefix.
    let uri = req.uri().clone();
    req.extensions_mut().insert(axum::extract::OriginalUri(uri));
    restore(next.run(req).await, &prefix).await
}

/// The response with `prefix` put back on its addresses.
async fn restore(resp: Response<Body>, prefix: &str) -> Response<Body> {
    let (mut parts, body) = resp.into_parts();
    if let Some(to) = parts.headers.get(header::LOCATION).and_then(|v| v.to_str().ok()) {
        if let Ok(v) = HeaderValue::from_str(&location(to, prefix)) {
            parts.headers.insert(header::LOCATION, v);
        }
    }
    let cookies: Vec<HeaderValue> = parts
        .headers
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|v| v.to_str().ok().map(|c| cookie_path(c, prefix)).and_then(|c| HeaderValue::from_str(&c).ok()).unwrap_or_else(|| v.clone()))
        .collect();
    if !cookies.is_empty() {
        parts.headers.remove(header::SET_COOKIE);
        for c in cookies {
            parts.headers.append(header::SET_COOKIE, c);
        }
    }
    let rewritable = parts.headers.get(header::CONTENT_ENCODING).is_none()
        && parts
            .headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|t| {
                let t = t.to_ascii_lowercase();
                ["text/html", "text/css", "javascript", "application/json"].iter().any(|k| t.contains(k))
            });
    if !rewritable {
        return Response::from_parts(parts, body);
    }
    let Ok(bytes) = axum::body::to_bytes(body, MAX_REWRITE).await else {
        // Too big (or broken): nothing is left to send but an error.
        return Response::from_parts(parts, Body::empty());
    };
    let out = match std::str::from_utf8(&bytes) {
        Ok(text) => Body::from(rewrite(text, prefix)),
        Err(_) => Body::from(bytes),
    };
    parts.headers.remove(header::CONTENT_LENGTH);
    Response::from_parts(parts, out)
}

/// A redirect target with the prefix, and so is its `next=`.
fn location(to: &str, prefix: &str) -> String {
    if !is_root_relative(to) {
        return to.to_owned();
    }
    let (path, query) = to.split_once('?').map_or((to, None), |(p, q)| (p, Some(q)));
    let query = query.map(|q| {
        q.split('&')
            .map(|pair| match pair.split_once('=') {
                Some(("next", v)) => {
                    let decoded = rustango::http::url_codec::url_decode(v);
                    if is_root_relative(&decoded) {
                        format!("next={}", rustango::http::url_codec::url_encode(&format!("{prefix}{decoded}")))
                    } else {
                        pair.to_owned()
                    }
                }
                _ => pair.to_owned(),
            })
            .collect::<Vec<_>>()
            .join("&")
    });
    match query {
        Some(q) => format!("{prefix}{path}?{q}"),
        None => format!("{prefix}{path}"),
    }
}

fn is_root_relative(url: &str) -> bool {
    url.starts_with('/') && !url.starts_with("//") && !url.starts_with("/\\")
}

/// A `Set-Cookie` value scoped under the prefix (`Path=/` → `Path=/acme`).
fn cookie_path(cookie: &str, prefix: &str) -> String {
    cookie
        .split(';')
        .map(|attr| {
            let t = attr.trim_start();
            let lead = &attr[..attr.len() - t.len()];
            match t.get(..5).filter(|n| n.eq_ignore_ascii_case("path=")).map(|_| &t[5..]) {
                Some("/") => format!("{lead}Path={prefix}"),
                Some(path) if is_root_relative(path) => format!("{lead}Path={prefix}{path}"),
                _ => attr.to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// Root-relative addresses, one alternative each, matched in one pass so
/// none is prefixed twice:
///
/// - `srcset` values, every candidate;
/// - URL attributes (`href`, `src`, `action`, `formaction`, `poster`,
///   `data-*`);
/// - CSS `url(/…)`;
/// - quoted strings naming a CMS address (`"/cms-admin/…"`,
///   `'/__media__/…'`, …) in scripts and JSON.
static ADDRESSES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"(?P<ss>\s(?i:srcset)\s*=\s*["'])(?P<ssv>[^"']*)"#,
        r#"|(?P<attr>\s(?i:href|src|action|formaction|poster|data-[a-z0-9_-]+)\s*=\s*["'])(?:/|&#x2[fF];|&#47;)(?P<an>&#x2[fF];|&#47;|[^/\\])"#,
        r#"|(?P<url>url\(\s*["']?)/(?P<un>[^/\\])"#,
        r#"|(?P<lit>["'`])/(?P<seg>(?:cms-admin|__media__|__cms[a-z_-]*|api|members|forms|login|logout|admin|feed|sitemap)(?:[/?#.'"`]|$))"#,
    ))
    .expect("valid address pattern")
});

/// `/`, as written or as an HTML escape (Tera escapes it in attributes).
fn is_slash(s: &str) -> bool {
    s == "/" || s == "&#47;" || s.eq_ignore_ascii_case("&#x2f;")
}

fn unescape_slashes(s: &str) -> String {
    s.replace("&#x2F;", "/").replace("&#x2f;", "/").replace("&#47;", "/")
}

/// `text` with `prefix` put on its root-relative addresses.
fn rewrite(text: &str, prefix: &str) -> String {
    ADDRESSES
        .replace_all(text, |c: &Captures<'_>| {
            if let (Some(lead), Some(value)) = (c.name("ss"), c.name("ssv")) {
                let candidates: Vec<String> = value
                    .as_str()
                    .split(',')
                    .map(|cand| {
                        let t = cand.trim_start();
                        if is_root_relative(&unescape_slashes(t)) {
                            format!("{}{prefix}{t}", &cand[..cand.len() - t.len()])
                        } else {
                            cand.to_owned()
                        }
                    })
                    .collect();
                format!("{}{}", lead.as_str(), candidates.join(","))
            } else if let (Some(lead), Some(next)) = (c.name("attr"), c.name("an")) {
                // `//host/…` (escaped or not) is another site: left alone.
                if is_slash(next.as_str()) {
                    return c[0].to_owned();
                }
                // Keeps the template's escaping: `&#x2F;about` stays escaped.
                let slash = &c[0][lead.len()..c[0].len() - next.len()];
                format!("{}{prefix}{slash}{}", lead.as_str(), next.as_str())
            } else if let (Some(lead), Some(next)) = (c.name("url"), c.name("un")) {
                format!("{}{prefix}/{}", lead.as_str(), next.as_str())
            } else if let (Some(quote), Some(seg)) = (c.name("lit"), c.name("seg")) {
                format!("{}{prefix}/{}", quote.as_str(), seg.as_str())
            } else {
                c[0].to_owned()
            }
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_addresses_get_the_prefix_once() {
        let html = r#"<a href="/">Home</a><a href='/about'>A</a><a href="//cdn.x/y">C</a><a href="https://x/y">X</a>
<img src="/__media__/raw/5" srcset="/__media__/r/5-w400.webp 400w, /__media__/r/5-w800.webp 800w">
<form action="/forms/submit/3"></form><div style="background:url('/__media__/raw/2')"></div>
<a href="&#x2F;work&#x2F;x">E</a><a href="&#x2F;&#x2F;cdn.x&#x2F;y">P</a>
<script>fetch(`/cms-admin/search?q=${q}`); const u = "/__media__/raw/" + id; const p = "/about";</script>"#;
        let out = rewrite(html, "/acme");
        for want in [
            r#"href="/acme/""#,
            r#"href='/acme/about'"#,
            // Tera escapes `/` in attributes; the escaping is kept.
            r#"href="/acme&#x2F;work&#x2F;x""#,
            r#"href="&#x2F;&#x2F;cdn.x&#x2F;y""#,
            r#"href="//cdn.x/y""#,
            r#"href="https://x/y""#,
            r#"src="/acme/__media__/raw/5""#,
            r#"srcset="/acme/__media__/r/5-w400.webp 400w, /acme/__media__/r/5-w800.webp 800w""#,
            r#"action="/acme/forms/submit/3""#,
            "url('/acme/__media__/raw/2')",
            "fetch(`/acme/cms-admin/search?q=${q}`)",
            r#""/acme/__media__/raw/" + id"#,
            // A page path in a script is not a CMS address: left alone.
            r#"const p = "/about""#,
        ] {
            assert!(out.contains(want), "missing {want}\n{out}");
        }
        assert!(!out.contains("/acme/acme"), "{out}");
    }

    #[test]
    fn json_addresses_get_the_prefix() {
        let out = rewrite(r#"{"url":"/cms-admin/pages/4/edit","thumb":"/__media__/r/4.webp","path":"/news"}"#, "/acme");
        assert_eq!(out, r#"{"url":"/acme/cms-admin/pages/4/edit","thumb":"/acme/__media__/r/4.webp","path":"/news"}"#);
    }

    #[test]
    fn redirects_and_their_next_get_the_prefix() {
        assert_eq!(location("/login?next=%2Fcms-admin%2F", "/acme"), "/acme/login?next=%2Facme%2Fcms-admin%2F");
        assert_eq!(location("/cms-admin/pages", "/acme"), "/acme/cms-admin/pages");
        assert_eq!(location("https://x.example/a", "/acme"), "https://x.example/a");
        assert_eq!(location("//evil.example/a", "/acme"), "//evil.example/a");
    }

    #[test]
    fn a_reported_path_loses_the_prefix() {
        let mut h = axum::http::HeaderMap::new();
        assert_eq!(site_path(&h, "/acme/about"), "/acme/about");
        h.insert(PREFIX_HEADER, HeaderValue::from_static("/acme"));
        assert_eq!(site_path(&h, "/acme/about"), "/about");
        assert_eq!(site_path(&h, "/acme"), "/");
        assert_eq!(site_path(&h, "/acmeco/x"), "/acmeco/x");
    }

    /// What the host's router saw, as a page linking to its root.
    fn site() -> Router {
        use axum::routing::get;
        let seen = |headers: axum::http::HeaderMap, original: axum::extract::OriginalUri, uri: axum::http::Uri| async move {
            let named = [TENANT_HEADER, PREFIX_HEADER].map(|h| headers.get(h).map_or("-", |v| v.to_str().unwrap_or("?")).to_owned());
            axum::response::Html(format!(r#"<p>{uri} {} {}</p><a href="/about">About</a>"#, original.0, named.join(" ")))
        };
        Router::new()
            .route("/about", get(seen))
            .route("/go", get(|| async { axum::response::Redirect::to("/login?next=%2Fcms-admin%2F") }))
    }

    /// `site` as the framework calls it for a site at `/acme`.
    fn prefixed() -> Router {
        site().layer(axum::middleware::from_fn(|req: Request<Body>, next: axum::middleware::Next| {
            under(Some("/acme".to_owned()), req, next)
        }))
    }

    async fn get_from(router: Router, req: axum::http::request::Builder) -> Response<Body> {
        use tower::ServiceExt as _;
        router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap()
    }

    async fn body_of(resp: Response<Body>) -> String {
        String::from_utf8(axum::body::to_bytes(resp.into_body(), 1 << 20).await.unwrap().to_vec()).unwrap()
    }

    #[tokio::test]
    async fn a_prefixed_site_answers_with_its_prefix() {
        let req = Request::get("/about?x=1").extension(axum::extract::OriginalUri("/acme/about?x=1".parse().unwrap()));
        let out = body_of(get_from(prefixed(), req).await).await;
        // The page cache keys on the original address: it is the site's own.
        assert!(out.contains("<p>/about?x=1 /about?x=1 - /acme</p>"), "{out}");
        assert!(out.contains(r#"href="/acme/about""#), "{out}");

        let resp = get_from(prefixed(), Request::get("/go")).await;
        assert_eq!(resp.headers()[header::LOCATION], "/acme/login?next=%2Facme%2Fcms-admin%2F");
    }

    #[tokio::test]
    async fn a_client_can_name_neither_site_nor_prefix() {
        let req = Request::get("/about").header(TENANT_HEADER, "other").header(PREFIX_HEADER, "/x");
        let out = body_of(get_from(serve(site()), req).await).await;
        assert!(out.contains("<p>/about /about - -</p>"), "{out}");
        assert!(out.contains(r#"href="/about""#), "untouched: {out}");
        // Routes merged in later work as before.
        let merged = serve(site()).merge(Router::new().route("/login", axum::routing::get(|| async { "login" })));
        assert_eq!(body_of(get_from(merged, Request::get("/login")).await).await, "login");
    }

    #[test]
    fn cookies_are_scoped_under_the_prefix() {
        assert_eq!(cookie_path("a=1; Path=/; HttpOnly", "/acme"), "a=1; Path=/acme; HttpOnly");
        assert_eq!(cookie_path("a=1; path=/cms-admin", "/acme"), "a=1; Path=/acme/cms-admin");
        assert_eq!(cookie_path("a=1; HttpOnly", "/acme"), "a=1; HttpOnly");
    }
}
