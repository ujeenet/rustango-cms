import { test, expect, type Page } from "@playwright/test";
import { DatabaseSync } from "node:sqlite";

// Menus, locales and translations through the admin, and what visitors and
// API clients then get. Its own locale is `nl`: `fr` belongs to the API
// fixture and `de` to translation-screens.
const DB = process.env.E2E_DB ?? ".state/demo.db";
const CODE = "nl";

function sql(query: string, ...args: (string | number | null)[]) {
  const db = new DatabaseSync(DB);
  try {
    db.exec("PRAGMA busy_timeout = 5000");
    return db.prepare(query).all(...args) as Record<string, any>[];
  } finally {
    db.close();
  }
}
const uid = () => `${Date.now()}${Math.floor(Math.random() * 1000)}`;

/** Post an admin form without following the redirect. */
async function post(page: Page, url: string, form: Record<string, string> = {}) {
  const csrf = (await page.context().cookies()).find((c) => c.name === "rustango_csrf")?.value ?? "";
  return page.request.post(url, { form: { _csrf: csrf, ...form }, maxRedirects: 0 });
}
async function saveTree(page: Page, menu: number, items: Record<string, unknown>[]) {
  const csrf = (await page.context().cookies()).find((c) => c.name === "rustango_csrf")?.value ?? "";
  return page.request.post(`/cms-admin/navigation/${menu}/save-tree`, {
    headers: { "x-csrf-token": csrf },
    data: { items: items.map((it, i) => ({ local_id: i, label: "", ...it })) },
  });
}
async function createPage(page: Page, slug: string, fields: Record<string, string> = {}) {
  const typeId = sql("SELECT id FROM cms_page_type WHERE type_name = 'SectionedPage'")[0].id;
  const res = await post(page, "/cms-admin/pages/new", {
    page_type_id: String(typeId), title: slug, slug, status: "published", robots_index: "on", _action: "save", ...fields,
  });
  expect(res.status(), await res.text()).toBeLessThan(400);
  return Number(sql("SELECT id FROM cms_page WHERE slug = ?", slug)[0].id);
}
async function createMenu(page: Page, slug: string, name = slug) {
  expect((await post(page, "/cms-admin/navigation/new", { slug, name })).status()).toBeLessThan(400);
  return Number(sql("SELECT id FROM cms_menu WHERE slug = ?", slug)[0].id);
}
const menuItems = async (page: Page, slug: string, query = "") =>
  (await (await page.request.get(`/api/v2/menus/${slug}/${query}`)).json()).items as Record<string, any>[];
const locales = () => sql("SELECT id, code, is_default, active FROM cms_locale ORDER BY id");
const localeId = () => Number(sql("SELECT id FROM cms_locale WHERE code = ?", CODE)[0].id);

test.beforeAll(async ({ browser }) => {
  const page = await browser.newPage({ storageState: ".state/admin.json" });
  await page.goto("/cms-admin/locales");
  if (sql("SELECT id FROM cms_locale WHERE code = ?", CODE).length === 0) {
    await post(page, "/cms-admin/locales/new", { code: CODE, name: "Nederlands", active: "on", sort_order: "50" });
  }
  await page.close();
});
test.afterAll(async ({ browser }) => {
  const page = await browser.newPage({ storageState: ".state/admin.json" });
  await page.goto("/cms-admin/locales");
  await post(page, `/cms-admin/locales/${localeId()}/delete`);
  // The API specs count pages and look for the one cloned menu.
  sql("DELETE FROM cms_search_promotion WHERE page_id IN (SELECT id FROM cms_page WHERE slug LIKE 'x-mlp%')");
  for (const m of sql("SELECT id FROM cms_menu WHERE slug LIKE 'ml-%'")) {
    await post(page, `/cms-admin/navigation/${m.id}/delete`);
  }
  const mine = "SELECT id FROM cms_page WHERE slug LIKE 'ml-%' OR slug LIKE 'mlp%' OR slug LIKE 'x-mlp%'";
  for (const p of sql(`${mine} ORDER BY id DESC`)) await post(page, `/cms-admin/pages/${p.id}/delete`);
  expect(sql(`${mine} UNION SELECT id FROM cms_menu WHERE slug LIKE 'ml-%'`), "cleaned up").toEqual([]);
  await page.close();
});
test.beforeEach(async ({ page }) => {
  await page.goto("/cms-admin/navigation"); // sets the CSRF cookie
});

test.describe("locales", () => {
  test("a second locale with the same code is refused", async ({ page }) => {
    const before = locales();
    await post(page, "/cms-admin/locales/new", { code: CODE, name: "Again", active: "on" });
    expect(locales()).toEqual(before);
    await page.goto("/cms-admin/locales");
    await expect(page.getByText(`already a locale with the code ${CODE}`)).toBeVisible();
  });

  test("the site keeps an active default locale", async ({ page }) => {
    const def = sql("SELECT id, code, name FROM cms_locale WHERE is_default = 1")[0];
    const before = locales();
    try {
      await post(page, `/cms-admin/locales/${def.id}/edit`, { code: def.code, name: def.name, active: "on" });
      expect(locales(), "default unticked").toEqual(before);
      await post(page, `/cms-admin/locales/${def.id}/edit`, { code: def.code, name: def.name, is_default: "on" });
      expect(locales(), "default switched off").toEqual(before);
    } finally {
      await post(page, `/cms-admin/locales/${def.id}/edit`, { code: def.code, name: def.name, is_default: "on", active: "on" });
    }
  });

  test("an unknown ?lang= is ignored, and its case doesn't matter", async ({ page }) => {
    const slug = `ml-lang-${uid()}`;
    const id = await createPage(page, slug);
    await post(page, `/cms-admin/pages/${id}/translate?locale=${CODE}`, { tr__title: `Vertaald ${slug}` });
    const cookie = async (query: string) =>
      (await page.request.get(`/${slug}${query}`)).headersArray()
        .filter((h) => h.name.toLowerCase() === "set-cookie" && h.value.startsWith("rcms_locale="))
        .map((h) => h.value.split(";")[0]);
    expect(await cookie("?lang=zz")).toEqual([]);
    expect(await cookie(`?lang=${CODE.toUpperCase()}`)).toEqual([`rcms_locale=${CODE}`]);
    const res = await page.request.get(`/${slug}?lang=${CODE.toUpperCase()}`);
    expect(await res.text()).toContain(`Vertaald ${slug}`);
    await page.request.get(`/${slug}?lang=en`);
  });
});

test.describe("menus", () => {
  test("a taken or over-long slug is explained, not a server error", async ({ page }) => {
    const slug = `ml-a-${uid()}`;
    await createMenu(page, slug);
    expect((await post(page, "/cms-admin/navigation/new", { slug, name: "Twice" })).status()).toBe(302);
    await page.goto("/cms-admin/navigation");
    await expect(page.getByText(`already a menu with the slug “${slug}”`)).toBeVisible();
    expect((await post(page, "/cms-admin/navigation/new", { slug: "x".repeat(65), name: "Long" })).status()).toBe(302);
    await page.goto("/cms-admin/navigation");
    await expect(page.getByText("A menu slug can have up to 64 characters")).toBeVisible();
  });

  test("a clone keeps the translated labels, whatever the name's length", async ({ page }) => {
    const slug = `ml-c-${uid()}`.padEnd(64, "x");
    const menu = await createMenu(page, slug, "N".repeat(100));
    expect((await saveTree(page, menu, [{ label: "Shop", external_url: "/shop" }])).status()).toBe(200);
    const [item] = await menuItems(page, slug);
    await post(page, `/cms-admin/navigation/${menu}/translate?locale=${CODE}`, { [`tr__${item.id}__label`]: "Winkel" });
    expect((await post(page, `/cms-admin/navigation/${menu}/clone`)).status()).toBe(302);
    const copy = sql("SELECT slug FROM cms_menu ORDER BY id DESC LIMIT 1")[0].slug;
    expect(copy).not.toBe(slug);
    expect((await menuItems(page, copy, `?locale=${CODE}`))[0].label).toBe("Winkel");
  });

  test("a link that runs script is refused, and one already stored isn't served", async ({ page }) => {
    const slug = `ml-js-${uid()}`;
    const menu = await createMenu(page, slug);
    const bad = "javascript:alert(1)";
    expect((await saveTree(page, menu, [{ label: "Bad", external_url: bad }])).status()).toBe(400);
    expect((await post(page, `/cms-admin/navigation/${menu}/items`, { label: "Bad", external_url: bad })).status()).toBe(400);
    expect((await saveTree(page, menu, [{ label: "Good", external_url: "/shop" }])).status()).toBe(200);
    const [item] = await menuItems(page, slug);
    expect(item.url).toBe("/shop");
    const tr = await post(page, `/cms-admin/navigation/${menu}/translate?locale=${CODE}`, { [`tr__${item.id}__external_url`]: bad });
    expect(tr.status()).toBe(400);
    sql("UPDATE cms_menu_item SET external_url = ? WHERE id = ?", bad, item.id);
    expect((await menuItems(page, slug))[0]).toMatchObject({ label: "Good", url: null });
  });

  test("an item for a deleted page is a 400", async ({ page }) => {
    const menu = await createMenu(page, `ml-p-${uid()}`);
    expect((await saveTree(page, menu, [{ page_id: 987654 }])).status()).toBe(400);
  });

  test("saving twice in the builder keeps an item's id", async ({ page }) => {
    const slug = `ml-b-${uid()}`;
    const menu = await createMenu(page, slug);
    await page.goto(`/cms-admin/navigation/${menu}/edit`);
    await page.locator('.rcms-menu-builder-tab[data-tab="custom"]').click();
    await page.locator("#menu-builder-custom-url").fill("https://example.com/x");
    await page.locator("#menu-builder-custom-label").fill("Elsewhere");
    await page.locator("#menu-builder-custom-add").click();
    const save = () =>
      Promise.all([
        page.waitForResponse((r) => r.url().includes("/save-tree") && r.ok()),
        page.locator("#menu-builder-save").click(),
      ]);
    await save();
    await expect(page.locator(".rcms-menu-builder-dirty")).toBeHidden();
    const first = (await menuItems(page, slug))[0].id;
    await save();
    expect((await menuItems(page, slug))[0].id).toBe(first);
  });

  test("items generated from the pages follow a rename and a translation", async ({ page }) => {
    const slug = `ml-g-${uid()}`;
    const id = await createPage(page, slug, { show_in_menus: "on" });
    const menu = await createMenu(page, slug);
    expect((await post(page, `/cms-admin/navigation/${menu}/seed-from-pages`)).status()).toBe(302);
    await post(page, `/cms-admin/pages/${id}/translate?locale=${CODE}`, { tr__title: "Vertaald" });
    const label = async (q = "") => (await menuItems(page, slug, q)).find((i) => i.page_id === id)?.label;
    expect(await label(`?locale=${CODE}`)).toBe("Vertaald");
    sql("UPDATE cms_page SET title = 'Renamed' WHERE id = ?", id);
    expect(await label()).toBe("Renamed");
    sql("UPDATE cms_page SET show_in_menus = 0 WHERE id = ?", id);
  });
});

test.describe("what the API and the sitemap serve", () => {
  test("a page past its expiry is gone everywhere, a due one is there", async ({ page }) => {
    const [over, due] = [`ml-over-${uid()}`, `ml-due-${uid()}`];
    const overId = await createPage(page, over);
    const dueId = await createPage(page, due);
    const slug = `ml-e-${uid()}`;
    const menu = await createMenu(page, slug);
    await saveTree(page, menu, [{ page_id: overId }, { page_id: dueId }]);
    // Set here rather than in the form: this is the moment between the
    // date passing and the next schedule sweep.
    const past = new Date(Date.now() - 1000).toISOString().replace("Z", "+00:00");
    const lapse = () => {
      sql("UPDATE cms_page SET expire_at = ?, status = 'published' WHERE id = ?", past, overId);
      sql("UPDATE cms_page SET go_live_at = ?, status = 'scheduled' WHERE id = ?", past, dueId);
    };
    lapse();
    expect((await page.request.get(`/${over}`)).status()).toBe(404);
    expect((await page.request.get(`/${due}`)).status()).toBe(200);
    for (const [name, url] of [
      ["list", `/api/v2/pages/?id_in=${overId},${dueId}`],
      ["search", "/api/v2/search/?q=ml-&type=page&limit=100"],
      ["tree", "/api/v2/pages/tree/"],
      ["menu", `/api/v2/menus/${slug}/`],
      ["sitemap", "/sitemap.xml"],
    ]) {
      lapse();
      const body = await (await page.request.get(url)).text();
      expect(body, name).not.toContain(over);
      expect(body, name).toContain(due);
    }
    const code = async (url: string) => (await page.request.get(url, { maxRedirects: 0 })).status();
    lapse();
    expect(await code(`/api/v2/pages/${overId}/`)).toBe(404);
    expect(await code(`/api/v2/pages/find/?html_path=/${over}`)).toBe(404);
    expect(await code(`/api/v2/pages/${dueId}/`)).toBe(200);
  });

  test("a promoted page leads the search", async ({ page }) => {
    const word = `mlp${uid()}`;
    const first = await createPage(page, word);
    const promoted = await createPage(page, `x-${word}`);
    const ids = async () =>
      (await (await page.request.get(`/api/v2/search/?q=${word}`)).json()).items.map((i: { id: number }) => i.id);
    // Before the first search, which would log the query itself.
    sql("INSERT INTO cms_search_query (raw, normalized, hits) VALUES (?, ?, 1)", word, word);
    expect(await ids()).toEqual([first, promoted]);
    const query = sql("SELECT id FROM cms_search_query WHERE normalized = ?", word)[0].id;
    sql("INSERT INTO cms_search_promotion (query_id, page_id, sort_order, description) VALUES (?, ?, 0, '')", query, promoted);
    expect(await ids()).toEqual([promoted, first]);
  });

  test("an alias shows its source's current and translated title", async ({ page }) => {
    const slug = `ml-src-${uid()}`;
    const id = await createPage(page, slug);
    expect((await post(page, `/cms-admin/pages/${id}/alias`)).status()).toBe(302);
    const alias = sql("SELECT id, url_path FROM cms_page WHERE alias_of = ?", id)[0];
    await post(page, `/cms-admin/pages/${id}/translate?locale=${CODE}`, { tr__title: "Vertaald" });
    sql("UPDATE cms_page SET title = ? WHERE id = ?", `Renamed ${slug}`, id);
    const get = async (url: string) => (await page.request.get(url)).json();
    expect((await get(`/api/v2/pages/${alias.id}/?locale=${CODE}`)).title).toBe("Vertaald");
    expect((await get(`/api/v2/pages/?id_in=${alias.id}`)).items[0].title).toBe(`Renamed ${slug}`);
    const found = (await get(`/api/v2/search/?q=${encodeURIComponent(`Renamed ${slug}`)}&type=page`)).items;
    expect(found.map((h: { id: number }) => h.id).sort()).toEqual([id, alias.id].sort());

    // The alias is no translation: it doesn't join the source's hreflang
    // links, nor push the source's own language addresses out.
    const xml = await (await page.request.get("/sitemap.xml")).text();
    const entry = xml.split("<url>").find((u) => u.includes(`/${slug}</loc>`))!;
    expect(entry).toContain(`hreflang="${CODE}"`);
    expect(entry).not.toContain(alias.url_path);
  });
});

test.describe("page translations", () => {
  test("a new translation moves the page's change stamp, the same text again doesn't", async ({ page }) => {
    const id = await createPage(page, `ml-ts-${uid()}`);
    const stamp = async () =>
      (await (await page.request.get(`/api/v2/pages/${id}/`)).json()).meta.updated_at as string;
    const save = () => post(page, `/cms-admin/pages/${id}/translate?locale=${CODE}`, { tr__title: "Vertaald" });
    const before = await stamp();
    await save();
    const after = await stamp();
    expect(Date.parse(after)).toBeGreaterThan(Date.parse(before));
    await save();
    expect(await stamp()).toBe(after);
  });

  test("spaces alone clear a translation", async ({ page }) => {
    const slug = `ml-ws-${uid()}`;
    const id = await createPage(page, slug);
    await post(page, `/cms-admin/pages/${id}/translate?locale=${CODE}`, { tr__title: "   " });
    expect((await (await page.request.get(`/api/v2/pages/${id}/?locale=${CODE}`)).json()).title).toBe(slug);
  });

  test("a page someone else is editing can't be translated", async ({ page }) => {
    const id = await createPage(page, `ml-lock-${uid()}`);
    const name = `ml-other-${uid()}`;
    const at = (ms: number) => new Date(Date.now() + ms).toISOString().replace("Z", "+00:00");
    sql(
      `INSERT INTO rustango_users (username, password_hash, is_superuser, active, data, created_at)
       VALUES (?, 'x', 0, 1, '{}', ?)`, name, at(0));
    const other = sql("SELECT id FROM rustango_users WHERE username = ?", name)[0].id;
    sql("INSERT INTO cms_page_lock (page_id, user_id, acquired_at, expires_at) VALUES (?, ?, ?, ?)", id, other, at(0), at(600_000));
    await post(page, `/cms-admin/pages/${id}/translate?locale=${CODE}`, { tr__title: "Vertaald" });
    expect(sql("SELECT value FROM cms_translation WHERE page_id = ?", id)).toEqual([]);
    sql("DELETE FROM cms_page_lock WHERE page_id = ?", id);
    await post(page, `/cms-admin/pages/${id}/translate?locale=${CODE}`, { tr__title: "Vertaald" });
    expect(sql("SELECT value FROM cms_translation WHERE page_id = ?", id)).toEqual([{ value: "Vertaald" }]);
  });
});
