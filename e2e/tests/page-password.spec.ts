import { test, expect, type Browser, type Page } from "@playwright/test";
import { DatabaseSync } from "node:sqlite";

// The form that opens a page behind a password.
const DB = process.env.E2E_DB ?? ".state/demo.db";
const PASSWORD = "Open-sesame-1";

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

async function protectedPage(page: Page, status = "published", password: string | null = PASSWORD) {
  const slug = `pp-${Date.now()}${Math.floor(Math.random() * 1000)}`;
  const type = sql("SELECT id FROM cms_page_type WHERE type_name = 'SectionedPage'")[0].id;
  await page.goto("/cms-admin/pages");
  await post(page, "/cms-admin/pages/new", {
    page_type_id: String(type), title: `Title ${slug}`, slug, status, robots_index: "on", _action: "save",
  });
  const id = Number(sql("SELECT id FROM cms_page WHERE slug = ?", slug)[0].id);
  if (password) await post(page, `/cms-admin/pages/${id}/privacy`, { kind: "password", password });
  return { id, slug, title: `Title ${slug}` };
}
const anonymous = async (browser: Browser, baseURL?: string) =>
  (await browser.newContext({ baseURL, storageState: { cookies: [], origins: [] } })).newPage();
async function guess(visitor: Page, password: string) {
  await visitor.locator("#vp-password").fill(password);
  await visitor.getByRole("button").click();
}

test.afterAll(async ({ browser }) => {
  const page = await browser.newPage({ storageState: ".state/admin.json" });
  await page.goto("/cms-admin/pages");
  for (const p of sql("SELECT id FROM cms_page WHERE slug LIKE 'pp-%'")) await post(page, `/cms-admin/pages/${p.id}/delete`);
  await page.close();
});

test("the password opens the page at the address asked for", async ({ page, browser, baseURL }) => {
  const p = await protectedPage(page);
  const visitor = await anonymous(browser, baseURL);
  await visitor.goto(`/${p.slug}?colour=blue&size=2`);
  await expect(visitor.getByRole("heading", { name: p.title })).toBeVisible();
  await guess(visitor, "nope");
  await expect(visitor.getByRole("alert")).toHaveText("Wrong password.");
  await guess(visitor, PASSWORD);
  await expect(visitor).toHaveURL(new RegExp(`/${p.slug}\\?colour=blue&size=2$`));
  await visitor.context().close();
});

test("the form does not name pages a visitor can't know of", async ({ page, browser, baseURL }) => {
  const draft = await protectedPage(page, "draft", null);
  const locked = await protectedPage(page, "draft");
  const visitor = await anonymous(browser, baseURL);
  expect((await visitor.goto(`/__cms-view-password?page=${draft.id}`))?.status()).toBe(404);
  await visitor.goto(`/__cms-view-password?page=${locked.id}`);
  expect(await visitor.content()).not.toContain(locked.title);
  await visitor.context().close();
});

test("wrong passwords run out, on that page only", async ({ page, browser, baseURL }) => {
  const p = await protectedPage(page);
  const other = await protectedPage(page);
  const visitor = await anonymous(browser, baseURL);
  await visitor.goto(`/${p.slug}`);
  for (let i = 0; i < 5; i += 1) await guess(visitor, `wrong-${i}`);
  await guess(visitor, PASSWORD);
  await expect(visitor.getByRole("alert")).toContainText("Too many wrong passwords");
  await visitor.goto(`/${other.slug}`);
  await guess(visitor, PASSWORD);
  await expect(visitor).toHaveURL(new RegExp(`/${other.slug}$`));
  await visitor.context().close();
});
