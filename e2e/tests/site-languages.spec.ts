import { test, expect, type Page } from "@playwright/test";
import { DatabaseSync } from "node:sqlite";

// Addresses in another language: redirects, aliases, copies and a hostname
// that serves one branch of the tree.
const DB = process.env.E2E_DB ?? ".state/demo.db";
const CODE = "sv";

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

async function post(page: Page, url: string, form: Record<string, string> = {}) {
  const csrf = (await page.context().cookies()).find((c) => c.name === "rustango_csrf")?.value ?? "";
  const res = await page.request.post(url, { form: { _csrf: csrf, ...form }, maxRedirects: 0 });
  expect([302, 303], await res.text()).toContain(res.status());
  return res;
}
async function createPage(page: Page, slug: string) {
  const type = sql("SELECT id FROM cms_page_type WHERE type_name = 'SectionedPage'")[0].id;
  await post(page, "/cms-admin/pages/new", { page_type_id: String(type), title: slug, slug, status: "published", _action: "save" });
  return Number(sql("SELECT id FROM cms_page WHERE slug = ?", slug)[0].id);
}
const translate = (page: Page, id: number, title: string) =>
  post(page, `/cms-admin/pages/${id}/translate?locale=${CODE}`, { tr__title: title });
const get = async (page: Page, path: string) => {
  const res = await page.request.get(path, { maxRedirects: 0 });
  return [res.status(), res.headers()["location"]];
};
const html = async (page: Page, path: string) => (await page.request.get(path)).text();
const localeId = () => sql("SELECT id FROM cms_locale WHERE code = ?", CODE)[0]?.id;

test.beforeAll(async ({ browser }) => {
  const page = await browser.newPage({ storageState: ".state/admin.json" });
  await page.goto("/cms-admin/locales");
  if (!localeId()) await post(page, "/cms-admin/locales/new", { code: CODE, name: "Svenska", active: "on", sort_order: "60" });
  await page.close();
});
test.afterAll(async ({ browser }) => {
  const page = await browser.newPage({ storageState: ".state/admin.json" });
  await page.goto("/cms-admin/pages");
  for (const p of sql("SELECT id FROM cms_page WHERE slug LIKE 'sl-%' ORDER BY depth DESC, id DESC")) await post(page, `/cms-admin/pages/${p.id}/delete`);
  await post(page, `/cms-admin/locales/${localeId()}/delete`);
  await page.close();
});
test.beforeEach(async ({ page }) => {
  await page.goto("/cms-admin/pages");
});

test("an old address redirects in the visitor's language", async ({ page }) => {
  const s = uid();
  const [parent, id] = [await createPage(page, `sl-parent-${s}`), await createPage(page, `sl-moved-${s}`)];
  await post(page, `/cms-admin/pages/${id}/move`, { new_parent: String(parent) });
  const now = `/sl-parent-${s}/sl-moved-${s}`;
  expect(await get(page, `/sl-moved-${s}`)).toEqual([301, now]);
  expect(await get(page, `/${CODE}/sl-moved-${s}`)).toEqual([301, `/${CODE}${now}`]);
  expect((await get(page, `/${CODE}${now}`))[0]).toBe(200);
});

test("an alias shows its source's translation", async ({ page }) => {
  const slug = `sl-src-${uid()}`;
  const id = await createPage(page, slug);
  await translate(page, id, `Svensk ${slug}`);
  await post(page, `/cms-admin/pages/${id}/alias`);
  const alias = sql("SELECT url_path FROM cms_page WHERE alias_of = ?", id)[0].url_path;
  expect(await html(page, `/${CODE}${alias}`)).toContain(`<h1>Svensk ${slug}</h1>`);
});

test("a copy keeps the translations", async ({ page }) => {
  const slug = `sl-copy-${uid()}`;
  const id = await createPage(page, slug);
  await translate(page, id, `Svensk ${slug}`);
  await post(page, `/cms-admin/pages/${id}/clone`);
  const copy = sql("SELECT id FROM cms_page WHERE slug = ?", `${slug}-copy`)[0].id;
  expect(sql("SELECT value FROM cms_translation WHERE page_id = ? AND field_path = 'title'", copy)).toEqual([{ value: `Svensk ${slug}` }]);
});

test("a hostname that serves one branch links its languages and old addresses there", async ({ page }) => {
  const s = uid();
  const [root, team] = [await createPage(page, `sl-root-${s}`), await createPage(page, `sl-team-${s}`)];
  await post(page, `/cms-admin/pages/${team}/move`, { new_parent: String(root) });
  const host = new URL(page.url()).hostname;
  sql("INSERT INTO cms_site (hostname, root_page_id) VALUES (?, ?)", host, root);
  try {
    const body = await html(page, `/sl-team-${s}`);
    expect(body).toContain(`href="/${CODE}/sl-team-${s}"`);
    expect((await get(page, `/${CODE}/sl-team-${s}`))[0]).toBe(200);
    // Renamed: the rule holds the page's address in the whole tree.
    await page.goto(`/cms-admin/pages/${team}/edit`);
    const slug = page.locator('input[name="slug"]');
    await slug.fill(`sl-crew-${s}`);
    await page.locator('button[form="page-edit-form"][value="save"]').click();
    await expect.poll(() => sql("SELECT slug FROM cms_page WHERE id = ?", team)[0].slug).toBe(`sl-crew-${s}`);
    expect(await get(page, `/sl-team-${s}`)).toEqual([301, `/sl-crew-${s}`]);
    expect(await get(page, `/${CODE}/sl-team-${s}`)).toEqual([301, `/${CODE}/sl-crew-${s}`]);
  } finally {
    sql("DELETE FROM cms_site WHERE hostname = ?", host);
  }
});
