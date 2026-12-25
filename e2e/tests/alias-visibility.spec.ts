import { test, expect, type Page } from "@playwright/test";
import { DatabaseSync } from "node:sqlite";

// An alias shows its source's content, so it is only as public as the source.
const DB = process.env.E2E_DB ?? ".state/demo.db";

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

/** A published page and its alias. */
async function aliased(page: Page) {
  const slug = `av-${Date.now()}${Math.floor(Math.random() * 1000)}`;
  const type = sql("SELECT id FROM cms_page_type WHERE type_name = 'SectionedPage'")[0].id;
  await page.goto("/cms-admin/pages");
  // The page sits under another one, which lists its children.
  await post(page, "/cms-admin/pages/new", { page_type_id: String(type), title: slug, slug: `${slug}-home`, status: "published", _action: "save" });
  const home = Number(sql("SELECT id FROM cms_page WHERE slug = ?", `${slug}-home`)[0].id);
  await post(page, "/cms-admin/pages/new", {
    parent_id: String(home), page_type_id: String(type), title: slug, slug, status: "published", show_in_menus: "on", robots_index: "on", _action: "save",
  });
  const id = Number(sql("SELECT id FROM cms_page WHERE slug = ?", slug)[0].id);
  await post(page, `/cms-admin/pages/${id}/alias`);
  const alias = sql("SELECT id, url_path FROM cms_page WHERE alias_of = ?", id)[0];
  return { slug, home: `/${slug}-home`, id, alias: Number(alias.id), url: String(alias.url_path) };
}

test.afterAll(async ({ browser }) => {
  const page = await browser.newPage({ storageState: ".state/admin.json" });
  await page.goto("/cms-admin/pages");
  for (const p of sql("SELECT id FROM cms_page WHERE slug LIKE 'av-%' ORDER BY alias_of IS NULL, LENGTH(path) DESC")) {
    await post(page, `/cms-admin/pages/${p.id}/delete`);
  }
  await page.close();
});

/** Where an anonymous visitor finds the alias. */
async function seen(visitor: Page, a: { slug: string; home: string; alias: number; url: string }) {
  const get = (path: string) => visitor.request.get(path, { maxRedirects: 0 });
  const ids = async (path: string) => ((await (await get(path)).json()).items ?? []).map((i: any) => i.id);
  return {
    page: (await get(a.url)).status(),
    api: (await get(`/api/v2/pages/${a.alias}/`)).status(),
    list: (await ids(`/api/v2/pages/?limit=100&search=${a.slug}`)).includes(a.alias),
    tree: JSON.stringify(await (await get("/api/v2/pages/tree/")).json()).includes(`"${a.url}"`),
    sitemap: (await (await get("/sitemap.xml")).text()).includes(`${a.url}<`),
    listed: (await (await get(a.home)).text()).includes(`href="${a.url}"`),
  };
}
const everywhere = { page: 200, api: 200, list: true, tree: true, sitemap: true, listed: true };

test("an alias goes offline and comes back with its source", async ({ page, browser, baseURL }) => {
  const a = await aliased(page);
  const visitor = await (await browser.newContext({ baseURL, storageState: { cookies: [], origins: [] } })).newPage();
  expect(await seen(visitor, a)).toEqual(everywhere);

  await post(page, "/cms-admin/pages/bulk", { action: "unpublish", ids: String(a.id) });
  expect(sql("SELECT status FROM cms_page WHERE id = ?", a.alias)[0].status).toBe("published");
  expect(await seen(visitor, a)).toEqual({ page: 404, api: 404, list: false, tree: false, sitemap: false, listed: false });

  await post(page, "/cms-admin/pages/bulk", { action: "publish", ids: String(a.id) });
  expect(await seen(visitor, a)).toEqual(everywhere);
  await visitor.context().close();
});

test("an alias asks for the login its source asks for", async ({ page, browser, baseURL }) => {
  const a = await aliased(page);
  const visitor = await (await browser.newContext({ baseURL, storageState: { cookies: [], origins: [] } })).newPage();
  await post(page, `/cms-admin/pages/${a.id}/privacy`, { kind: "login" });
  expect(await seen(visitor, a)).toEqual({ page: 303, api: 401, list: false, tree: false, sitemap: false, listed: false });

  // Deleting the source makes the alias a page of its own, still private.
  await post(page, `/cms-admin/pages/${a.id}/delete`);
  expect(sql("SELECT alias_of FROM cms_page WHERE id = ?", a.alias)[0].alias_of).toBeNull();
  expect((await seen(visitor, a)).page).toBe(303);
  await visitor.context().close();
});

const rule = (id: number) => sql("SELECT kind FROM cms_page_view_restriction WHERE page_id = ?", id)[0]?.kind;

test("deleting the source from the list keeps its alias private and complete", async ({ page, browser, baseURL }) => {
  const a = await aliased(page);
  await post(page, `/cms-admin/pages/${a.id}/privacy`, { kind: "login" });
  const locale = sql("SELECT id FROM cms_locale LIMIT 1")[0].id;
  sql(
    "INSERT INTO cms_translation (page_id, locale_id, field_path, value, updated_at) VALUES (?, ?, 'title', 'Lent title', '2026-01-01T00:00:00Z')",
    a.id, locale,
  );
  sql("UPDATE cms_page SET robots_index = 0 WHERE id = ?", a.id);
  await post(page, "/cms-admin/pages/bulk", { action: "delete", ids: String(a.id) });
  expect(sql("SELECT alias_of, robots_index FROM cms_page WHERE id = ?", a.alias)[0]).toEqual({ alias_of: null, robots_index: 0 });
  expect(sql("SELECT value FROM cms_translation WHERE page_id = ? AND field_path = 'title'", a.alias)).toEqual([{ value: "Lent title" }]);
  const visitor = await (await browser.newContext({ baseURL, storageState: { cookies: [], origins: [] } })).newPage();
  expect((await seen(visitor, a)).page).toBe(303);
  await visitor.context().close();
});

test("an alias with a looser rule of its own gets the source's when that is deleted", async ({ page }) => {
  const a = await aliased(page);
  await post(page, `/cms-admin/pages/${a.alias}/privacy`, { kind: "login" });
  await post(page, `/cms-admin/pages/${a.id}/privacy`, { kind: "password", password: "Open-sesame-1" });
  await post(page, `/cms-admin/pages/${a.id}/delete`);
  expect(rule(a.alias)).toBe("password");
});

test("an alias made of a draft goes live with it", async ({ page }) => {
  const slug = `av-draft-${Date.now()}`;
  const type = sql("SELECT id FROM cms_page_type WHERE type_name = 'SectionedPage'")[0].id;
  await page.goto("/cms-admin/pages");
  await post(page, "/cms-admin/pages/new", { page_type_id: String(type), title: slug, slug, status: "draft", _action: "save" });
  const id = Number(sql("SELECT id FROM cms_page WHERE slug = ?", slug)[0].id);
  await post(page, `/cms-admin/pages/${id}/alias`);
  const url = String(sql("SELECT url_path FROM cms_page WHERE alias_of = ?", id)[0].url_path);
  expect((await page.request.get(url)).status()).toBe(404);
  await post(page, "/cms-admin/pages/bulk", { action: "publish", ids: String(id) });
  expect((await page.request.get(url)).status()).toBe(200);
});
