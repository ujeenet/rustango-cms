import { test, expect, type Browser, type Page } from "@playwright/test";
import { DatabaseSync } from "node:sqlite";

// The dashboard, reports, traffic figures, admin search, search pins, edit
// locks, autosave, and links on a hostname that serves one page. Everything
// made here is named `rsl-…` and removed at the end.
const DB = process.env.E2E_DB ?? ".state/demo.db";
const PASSWORD = "Reports-pass-123";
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
let count = 0;
const uid = () => `rsl-${Date.now()}-${++count}`;
const daysAgo = (n: number) => new Date(Date.now() - n * 864e5).toISOString().replace("Z", "+00:00");

async function post(page: Page, url: string, form: Record<string, string> = {}) {
  const csrf = (await page.context().cookies()).find((c) => c.name === "rustango_csrf")?.value ?? "";
  return page.request.post(url, { form: { _csrf: csrf, ...form }, maxRedirects: 0 });
}

/** A page made through the page editor's own post. */
async function createPage(admin: Page, fields: Record<string, string> = {}) {
  const type = String(sql("SELECT id FROM cms_page_type WHERE type_name = 'SectionedPage'")[0].id);
  const slug = uid();
  const res = await post(admin, "/cms-admin/pages/new", {
    page_type_id: type, title: slug, slug, status: "draft", _action: "save", robots_index: "on", ...fields,
  });
  expect(res.status(), await res.text()).toBeLessThan(400);
  const row = sql("SELECT id, title FROM cms_page WHERE slug = ?", slug)[0];
  return { id: Number(row.id), slug, title: String(row.title) };
}

/** Signs in, in a browser of its own, as a new user with one role. */
async function userWith(admin: Page, browser: Browser, baseURL: string | undefined, role: string | string[]) {
  const username = uid();
  let name = role as string;
  if (Array.isArray(role)) {
    name = username;
    await post(admin, "/cms-admin/roles/new", { name });
    for (const code of role) {
      sql("INSERT INTO rustango_role_permissions (role_id, codename) SELECT id, ? FROM rustango_roles WHERE name = ?", code, name);
    }
  }
  const roleId = sql("SELECT id FROM rustango_roles WHERE name = ?", name)[0].id;
  const made = await post(admin, "/cms-admin/users/new", { username, password: PASSWORD, active: "on", role_id: String(roleId) });
  expect(made.status(), await made.text()).toBeLessThan(400);
  const context = await browser.newContext({ baseURL, storageState: { cookies: [], origins: [] } });
  const page = await context.newPage();
  await page.goto("/login");
  await page.locator('input[name="username"]').fill(username);
  await page.locator('input[type="password"]').fill(PASSWORD);
  await page.locator('button[type="submit"]').click();
  await page.waitForURL((url) => !url.pathname.startsWith("/login"));
  return page;
}

const mapHost = (admin: Page, root: string) =>
  post(admin, "/cms-admin/sites/root", { hostname: HOST, root_page_id: root });

test.beforeEach(async ({ page }) => {
  await page.goto("/cms-admin/pages");
});

test.afterAll(async ({ browser, baseURL }) => {
  const context = await browser.newContext({ baseURL, storageState: ".state/admin.json" });
  const admin = await context.newPage();
  await admin.goto("/cms-admin/pages");
  await mapHost(admin, "");
  for (const { id } of sql("SELECT id FROM cms_page WHERE slug LIKE 'rsl-%' ORDER BY depth DESC")) {
    await post(admin, `/cms-admin/pages/${id}/delete`);
  }
  await context.close();
  sql("DELETE FROM cms_search_promotion WHERE query_id IN (SELECT id FROM cms_search_query WHERE normalized LIKE '%rsl%')");
  sql("DELETE FROM cms_search_query WHERE normalized LIKE '%rsl%'");
  sql("DELETE FROM cms_analytics_event WHERE visitor_id LIKE 'rsl-%'");
  sql("DELETE FROM cms_media WHERE title LIKE 'rsl-%'");
  sql("DELETE FROM rustango_user_roles WHERE user_id IN (SELECT id FROM rustango_users WHERE username LIKE 'rsl-%')");
  sql("DELETE FROM rustango_users WHERE username LIKE 'rsl-%'");
  sql("DELETE FROM rustango_role_permissions WHERE role_id IN (SELECT id FROM rustango_roles WHERE name LIKE 'rsl-%')");
  sql("DELETE FROM rustango_roles WHERE name LIKE 'rsl-%'");
});

test("admin access alone shows no page, library or file names", async ({ page, browser, baseURL }) => {
  const draft = await createPage(page);
  const soon = await createPage(page);
  sql("UPDATE cms_page SET status = 'scheduled', go_live_at = ? WHERE id = ?", daysAgo(-1), soon.id);
  const file = uid();
  sql(
    `INSERT INTO cms_media (title, filename, storage_key, mime, kind, size, alt_text, description, content_hash, uploaded_at)
     VALUES (?, 'a.png', 'a.png', 'image/png', 'image', 1, '', '', '', ?)`,
    file, daysAgo(0),
  );

  const outsider = await userWith(page, browser, baseURL, ["cms_admin.access"]);
  const dashboard = await (await outsider.request.get("/cms-admin/dashboard")).text();
  expect(dashboard).not.toContain(draft.title);
  expect(dashboard).not.toContain(soon.title);
  const found = await outsider.request.get("/cms-admin/search?autocomplete=1&q=rsl-");
  expect(await found.json()).toMatchObject({ pages: [], snippets: [], media: [] });
  for (const path of ["/cms-admin/report/unpublished-changes", "/cms-admin/analytics"]) {
    const res = await outsider.request.get(path, { maxRedirects: 0 });
    expect(res.headers()["location"] ?? "", path).toContain("/cms-admin/no-access");
  }

  // A grant on one page shows that page, and only that one.
  const role = sql(
    "SELECT role_id AS id FROM rustango_user_roles ORDER BY id DESC LIMIT 1",
  )[0].id;
  sql("INSERT INTO cms_page_permission (page_id, role_id, permission) VALUES (?, ?, 'view')", draft.id, role);
  const granted = await (await outsider.request.get("/cms-admin/dashboard")).text();
  expect(granted).toContain(draft.title);
  expect(granted).not.toContain(soon.title);
  sql("DELETE FROM cms_page_permission WHERE page_id = ?", draft.id);
  await outsider.context().close();

  // Everyone with the rights still sees all three.
  const mine = await (await page.request.get("/cms-admin/search?q=rsl-")).text();
  expect(mine).toContain(file);
  expect(await (await page.request.get("/cms-admin/dashboard")).text()).toContain(soon.title);
});

test("admin search finds an older page by its title before newer mentions", async ({ page }) => {
  const word = uid().replace(/-/g, "x");
  const old = await createPage(page, { title: `Handbook ${word}` });
  sql("UPDATE cms_page SET updated_at = ? WHERE id = ?", daysAgo(30), old.id);
  for (let i = 0; i < 20; i++) await createPage(page, { seo_description: `About ${word}` });
  const res = await page.request.get(`/cms-admin/search?autocomplete=1&q=${word}`);
  expect((await res.json()).pages[0]?.title).toBe(old.title);
});

test("someone who may only look does not lock the page", async ({ page, browser, baseURL }) => {
  const { id, slug } = await createPage(page);
  const viewer = await userWith(page, browser, baseURL, "Viewer");
  await viewer.goto(`/cms-admin/pages/${id}/edit`);
  await expect(viewer.locator("#page-edit-form")).toBeAttached();
  expect(sql("SELECT user_id FROM cms_page_lock WHERE page_id = ?", id)).toEqual([]);

  const editor = await userWith(page, browser, baseURL, "Editor");
  await editor.goto(`/cms-admin/pages/${id}/edit`);
  expect(sql("SELECT user_id FROM cms_page_lock WHERE page_id = ?", id)).toHaveLength(1);
  await post(editor, `/cms-admin/pages/${id}/edit`, { title: `${slug} edited`, slug, status: "draft" });
  expect(sql("SELECT title FROM cms_page WHERE id = ?", id)[0].title).toBe(`${slug} edited`);
  await viewer.context().close();
  await editor.context().close();
});

test("a lock taken over from someone who left starts now", async ({ page }) => {
  const { id } = await createPage(page);
  sql("DELETE FROM cms_page_lock WHERE page_id = ?", id);
  const other = sql("SELECT id FROM rustango_users ORDER BY id DESC LIMIT 1")[0].id;
  sql("INSERT INTO cms_page_lock (page_id, user_id, acquired_at, expires_at) VALUES (?, ?, ?, ?)", id, other, daysAgo(2), daysAgo(1));
  await page.goto(`/cms-admin/pages/${id}/edit`);
  const { acquired_at } = sql("SELECT acquired_at FROM cms_page_lock WHERE page_id = ?", id)[0];
  expect(Date.now() - Date.parse(acquired_at)).toBeLessThan(60_000);
});

test("losing the edit lock keeps unsaved text on the screen", async ({ page }) => {
  const { id } = await createPage(page);
  await page.clock.install();
  await page.goto(`/cms-admin/pages/${id}/edit`);
  await page.route("**/lock-heartbeat*", (route) => route.fulfill({ status: 409, body: "held" }));
  await page.route("**/autosave", (route) => route.fulfill({ status: 409, body: "locked" }));
  await page.locator('input[name="title"]').fill("Not saved yet");
  let reloaded = false;
  page.on("framenavigated", (frame) => { if (frame === page.mainFrame()) reloaded = true; });
  page.on("dialog", (dialog) => dialog.accept());
  const beat = page.waitForResponse("**/lock-heartbeat*");
  await page.clock.runFor(61_000);
  await beat;
  await expect(page.locator(".rcms-toast--warning")).toContainText("Another editor took over");
  await page.clock.runFor(5_000);
  await page.waitForTimeout(500);
  expect(reloaded).toBe(false);
  await expect(page.locator('input[name="title"]')).toHaveValue("Not saved yet");
});

test("autosave does not wipe a page's title while it is being retyped", async ({ page }) => {
  const { id, slug } = await createPage(page);
  const res = await post(page, `/cms-admin/pages/${id}/autosave`, { title: "  ", slug, seo_title: "Saved" });
  expect(res.status()).toBe(204);
  expect(sql("SELECT title, seo_title FROM cms_page WHERE id = ?", id)[0]).toEqual({ title: slug, seo_title: "Saved" });
});

test("a page deleted while it is open answers 404, not an error", async ({ page }) => {
  const { id } = await createPage(page);
  expect((await post(page, `/cms-admin/pages/${id}/delete`)).status()).toBeLessThan(400);
  for (const action of ["lock-heartbeat", "subscribe"]) {
    expect((await post(page, `/cms-admin/pages/${id}/${action}`)).status(), action).toBe(404);
  }
});

test("aging pages: every status, and no formulas in the export", async ({ page }) => {
  const draft = await createPage(page);
  const formula = await createPage(page, { title: `=HYPERLINK("http://x.test","${uid()}")`, status: "published" });
  sql("UPDATE cms_page SET updated_at = ? WHERE id IN (?, ?)", daysAgo(400), draft.id, formula.id);
  await page.goto("/cms-admin/reports/aging?status=all&min_days=365&per_page=100");
  await expect(page.locator("table").getByText(draft.title, { exact: true }).first()).toBeVisible();
  await expect(page.locator('select[name="status"]')).toHaveValue("all");
  const csv = await (await page.request.get("/cms-admin/reports/aging.csv?status=all")).text();
  expect(csv).toContain(draft.title);
  expect(csv).toContain(`${formula.id},"'=HYPERLINK(`);
});

test("the scheduled export writes plain dates", async ({ page }) => {
  const { id } = await createPage(page);
  sql("UPDATE cms_page SET status = 'scheduled', go_live_at = ? WHERE id = ?", daysAgo(-2), id);
  const csv = await (await page.request.get("/cms-admin/reports/scheduled.csv")).text();
  const line = csv.split("\n").find((l) => l.startsWith(`publish,${id},`))!;
  expect(Date.parse(line.split(",")[5])).not.toBeNaN();
});

test("pinned results: a mistake changes nothing, and notes stay with their page", async ({ page }) => {
  const [one, two] = [await createPage(page, { status: "published" }), await createPage(page, { status: "published" })];
  const word = uid();
  await page.request.get(`/cms-admin/search?q=${word}`);
  const query = sql("SELECT id FROM cms_search_query WHERE normalized = ?", word)[0].id;
  const url = `/cms-admin/reports/search/${query}/edit`;
  const pins = () => sql("SELECT page_id, description FROM cms_search_promotion WHERE query_id = ? ORDER BY sort_order", query);
  const both = [{ page_id: one.id, description: "" }, { page_id: two.id, description: "second" }];

  await post(page, url, { page_ids: `${one.id},${two.id}`, descriptions: "\nsecond" });
  expect(pins()).toEqual(both);
  // Opened and saved untouched, in the browser.
  await page.goto(url);
  await page.locator('form[action$="/edit"] button[type="submit"]').click();
  await page.waitForURL(/reports\/search$/);
  expect(pins()).toEqual(both);

  for (const [form, message] of [
    [{ page_ids: `${one.id},99999999`, descriptions: "" }, "99999999"],
    [{ page_ids: `${one.id},about`, descriptions: "" }, "about"],
    [{ page_ids: `${one.id}`, descriptions: "x".repeat(201) }, "200"],
  ] as const) {
    const res = await post(page, url, form);
    await page.goto(res.headers()["location"]);
    await expect(page.locator("body")).toContainText("Nothing was saved");
    await expect(page.locator("body")).toContainText(message);
    expect(pins()).toEqual(both);
  }
  await post(page, url, { page_ids: `${one.id},${one.id}`, descriptions: "" });
  expect(pins()).toHaveLength(1);
});

test("traffic: previews don't count, quiet days do", async ({ page }) => {
  const agent = { "User-Agent": "Mozilla/5.0 (Windows NT 10.0) Chrome/130.0 Safari/537.36" };
  const visitor = uid();
  const csrf = (await page.context().cookies()).find((c) => c.name === "rustango_csrf")!.value;
  const visit = (p: string) =>
    page.request.post("/__cms__/collect", {
      headers: { ...agent, "X-CSRF-Token": csrf },
      data: { t: "pageview", vid: visitor, sid: visitor, p },
    });
  await visit("/cms-admin/pages/1/preview");
  await visit("/rsl-visited");
  expect(sql("SELECT path FROM cms_analytics_event WHERE visitor_id = ?", visitor)).toEqual([{ path: "/rsl-visited" }]);

  sql("UPDATE cms_analytics_event SET created_at = ? WHERE visitor_id = ?", daysAgo(3), visitor);
  await visit("/rsl-visited");
  await page.goto("/cms-admin/analytics?days=7");
  await expect(page.locator('div[title*=" · "]')).toHaveCount(8);
});

test("a link in the text works on a hostname that serves one page", async ({ page, browser, baseURL }) => {
  const shop = await createPage(page, { status: "published" });
  const about = await createPage(page, { status: "published", parent_id: String(shop.id) });
  const text = `<p><a linktype="page" id="${about.id}">about us</a> <a linktype="page" id="${shop.id}">home</a></p>`;
  const linking = await createPage(page, {
    status: "published",
    parent_id: String(shop.id),
    body: JSON.stringify([{ id: uid(), type: "rich_text", value: { body: text } }]),
  });
  const context = await browser.newContext({ baseURL, storageState: { cookies: [], origins: [] } });
  const visitor = await context.newPage();
  try {
    expect((await mapHost(page, String(shop.id))).status()).toBeLessThan(400);
    // The admin on that hostname opens the page where the hostname serves it.
    await page.goto(`/cms-admin/pages?q=${linking.slug}`);
    await expect(page.getByTitle("Open the live page in a new tab")).toHaveAttribute("href", `/${linking.slug}`);
    await visitor.goto(`/${linking.slug}`);
    await expect(visitor.getByRole("link", { name: "home", exact: true })).toHaveAttribute("href", "/");
    await visitor.getByRole("link", { name: "about us" }).click();
    await expect(visitor.locator("h1")).toHaveText(about.title);
  } finally {
    await mapHost(page, "");
  }
  // Without the mapping the same link is the full path again.
  await visitor.goto(`/${shop.slug}/${linking.slug}`);
  await expect(visitor.getByRole("link", { name: "about us" })).toHaveAttribute("href", `/${shop.slug}/${about.slug}`);
  // A page with no SEO title shows its own in the browser tab.
  await expect(visitor).toHaveTitle(linking.title);
  await context.close();
});
