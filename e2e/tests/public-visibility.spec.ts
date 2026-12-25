import { test, expect, type Browser, type Page } from "@playwright/test";
import { DatabaseSync } from "node:sqlite";

// What a public page tells a visitor about pages they may not open, and how
// private pages, redirect rules and the password form answer.
const DB = process.env.E2E_DB ?? ".state/demo.db";
const PASSWORD = "Open-sesame-1";
const HOST = "demo.localhost";

function sql(query: string, ...args: (string | number | null)[]) {
  const db = new DatabaseSync(DB);
  try {
    db.exec("PRAGMA busy_timeout = 5000");
    return db.prepare(query).all(...args) as Record<string, any>[];
  } finally {
    db.close();
  }
}

async function post(page: Page, url: string, form: Record<string, string> = {}) {
  const csrf = (await page.context().cookies()).find((c) => c.name === "rustango_csrf")?.value ?? "";
  const res = await page.request.post(url, { form: { _csrf: csrf, ...form }, maxRedirects: 0 });
  expect([302, 303], await res.text()).toContain(res.status());
}

async function make(page: Page, form: Record<string, string> = {}) {
  const slug = `pv-${Date.now()}${Math.floor(Math.random() * 1000)}`;
  const type = sql("SELECT id FROM cms_page_type WHERE type_name = 'SectionedPage'")[0].id;
  await post(page, "/cms-admin/pages/new", {
    page_type_id: String(type), title: `Title ${slug}`, slug, status: "published", robots_index: "on", _action: "save", ...form,
  });
  const row = sql("SELECT id, url_path FROM cms_page WHERE slug = ?", slug)[0];
  return { id: Number(row.id), url: String(row.url_path), slug, title: `Title ${slug}` };
}
const anonymous = async (browser: Browser, baseURL?: string) =>
  (await browser.newContext({ baseURL, storageState: { cookies: [], origins: [] } })).newPage();
const privacy = (page: Page, id: number, kind: string) =>
  post(page, `/cms-admin/pages/${id}/privacy`, { kind, password: kind === "password" ? PASSWORD : "" });

test.beforeEach(async ({ page }) => {
  await page.goto("/cms-admin/pages");
});

test.afterAll(async ({ browser }) => {
  const page = await browser.newPage({ storageState: ".state/admin.json" });
  await page.goto("/cms-admin/pages");
  await post(page, "/cms-admin/sites/root", { hostname: HOST, root_page_id: "" });
  sql("DELETE FROM cms_redirect WHERE from_path LIKE '%/pv-%'");
  for (const p of sql("SELECT id FROM cms_page WHERE slug LIKE 'pv-%' ORDER BY depth DESC")) {
    await post(page, `/cms-admin/pages/${p.id}/delete`);
  }
  await page.close();
});

test("a page link names only what the visitor may see", async ({ page, browser, baseURL }) => {
  const open = await make(page);
  const draft = await make(page, { status: "draft" });
  const locked = await make(page);
  await privacy(page, locked.id, "login");
  const from = await make(page);
  const link = (id: string, to: number, label = "") => ({ type: "page_chooser", id, value: { page_id: String(to), label } });
  sql(
    "UPDATE demo_sectioned_page SET body = ? WHERE page_id = ?",
    JSON.stringify([
      link("a", open.id), link("b", draft.id, "To the draft"), link("c", locked.id), link("d", locked.id, "Members, this way"),
    ]),
    from.id,
  );
  const visitor = await anonymous(browser, baseURL);
  await visitor.goto(from.url);
  const body = visitor.locator(".stream-body");
  await expect(body.getByRole("link")).toHaveText([open.title, "Members, this way"]);
  await expect(body.getByRole("link").first()).toHaveAttribute("href", open.url);
  const html = await visitor.content();
  for (const secret of [draft.slug, draft.title, locked.title]) expect(html).not.toContain(secret);
  // Signed in, the private page's title shows.
  await page.goto(from.url);
  await expect(page.locator(".stream-body").getByRole("link")).toHaveText([open.title, locked.title, "Members, this way"]);
  await visitor.context().close();
});

test("the way up skips pages the visitor can't open", async ({ page, browser, baseURL }) => {
  const top = await make(page);
  const hidden = await make(page, { parent_id: String(top.id) });
  const leaf = await make(page, { parent_id: String(hidden.id) });
  const visitor = await anonymous(browser, baseURL);
  await visitor.goto(leaf.url);
  await expect(visitor.locator(".breadcrumb a")).toHaveText([top.title, hidden.title]);
  await post(page, "/cms-admin/pages/bulk", { action: "unpublish", ids: String(hidden.id) });
  await visitor.goto(leaf.url);
  await expect(visitor.locator(".breadcrumb a")).toHaveText([top.title]);
  await visitor.context().close();
});

test("a private page is not for a shared cache", async ({ page, browser, baseURL }) => {
  const p = await make(page);
  const below = await make(page, { parent_id: String(p.id) });
  const visitor = await anonymous(browser, baseURL);
  const cached = async (url: string) => {
    const res = await visitor.request.get(url, { maxRedirects: 0 });
    return [res.status(), res.headers()["cache-control"] ?? ""];
  };
  expect(await cached(below.url)).toEqual([200, ""]);
  await privacy(page, p.id, "password");
  await visitor.goto(p.url);
  await visitor.locator("#vp-password").fill(PASSWORD);
  await visitor.getByRole("button").click();
  await expect(visitor).toHaveURL(new RegExp(`${p.url}$`));
  expect(await cached(p.url)).toEqual([200, "private, no-store"]);
  expect(await cached(below.url)).toEqual([200, "private, no-store"]);
  await visitor.context().close();
});

test("a rule that beats the page does so on a hostname and in a language", async ({ page }) => {
  const root = await make(page);
  const from = await make(page, { parent_id: String(root.id) });
  const to = await make(page, { parent_id: String(root.id) });
  await post(page, "/cms-admin/redirects/new", { from_path: from.url, to_path: to.url, overrides_live: "on" });
  const goes = async (path: string) => (await page.request.get(path, { maxRedirects: 0 })).headers()["location"];
  const code = sql("SELECT code FROM cms_locale WHERE active = 1 LIMIT 1")[0].code;
  expect(await goes(from.url)).toBe(to.url);
  expect(await goes(`/${code}${from.url}`)).toBe(`/${code}${to.url}`);
  // The hostname serves `root` as its home page: the addresses are shorter.
  await post(page, "/cms-admin/sites/root", { hostname: HOST, root_page_id: String(root.id) });
  const short = await goes(`/${from.slug}`);
  await post(page, "/cms-admin/sites/root", { hostname: HOST, root_page_id: "" });
  expect(short).toBe(`/${to.slug}`);
});

test("the password form speaks the page's language", async ({ page, browser, baseURL }) => {
  const added = !sql("SELECT id FROM cms_locale WHERE code = 'fr'").length;
  if (added) await post(page, "/cms-admin/locales/new", { code: "fr", name: "Français", active: "on", sort_order: "61" });
  const p = await make(page);
  await privacy(page, p.id, "password");
  const visitor = await anonymous(browser, baseURL);
  await visitor.goto(`/fr${p.url}`);
  await expect(visitor.locator("label[for=vp-password]")).toHaveText("Mot de passe");
  await visitor.locator("#vp-password").fill(PASSWORD);
  await visitor.getByRole("button").click();
  await expect(visitor).toHaveURL(new RegExp(`/fr${p.url}$`));
  await visitor.context().close();
  if (added) await post(page, `/cms-admin/locales/${sql("SELECT id FROM cms_locale WHERE code = 'fr'")[0].id}/delete`);
});
