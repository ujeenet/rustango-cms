import { test, expect, type Browser, type Page } from "@playwright/test";
import { DatabaseSync } from "node:sqlite";

// Reverting a page to an earlier revision: the same effects and rules as
// saving those values in the editor.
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
const pageRow = (id: number) => sql("SELECT * FROM cms_page WHERE id = ?", id)[0];
const uid = () => `${Date.now()}${Math.floor(Math.random() * 1000)}`;

/** Post an admin form and land where the browser would. */
async function post(page: Page, url: string, form: Record<string, string> = {}) {
  const csrf = (await page.context().cookies()).find((c) => c.name === "rustango_csrf")?.value ?? "";
  const res = await page.request.post(url, { form: { _csrf: csrf, ...form }, maxRedirects: 0 });
  expect([302, 303], await res.text()).toContain(res.status());
  await page.goto(res.headers()["location"]);
}

async function saveFields(page: Page, id: number, fields: Record<string, string>) {
  await page.goto(`/cms-admin/pages/${id}/edit`);
  const ok = await page.evaluate(async (fields) => {
    const form = document.getElementById("page-edit-form") as HTMLFormElement;
    const data = new FormData(form);
    for (const [k, v] of Object.entries(fields)) data.set(k, v);
    data.set("_action", "continue");
    const res = await fetch(form.action, {
      method: "POST",
      body: new URLSearchParams(data as unknown as Record<string, string>),
      credentials: "same-origin",
    });
    return res.ok;
  }, fields);
  expect(ok, "saved").toBe(true);
}

async function createPage(page: Page, slug: string, fields: Record<string, string> = {}, type = "SectionedPage") {
  const typeId = sql("SELECT id FROM cms_page_type WHERE type_name = ?", type)[0].id;
  await page.goto("/cms-admin/pages");
  await post(page, "/cms-admin/pages/new", { page_type_id: String(typeId), title: slug, slug, status: "draft", _action: "save", ...fields });
  return Number(sql("SELECT id FROM cms_page WHERE slug = ?", slug)[0].id);
}

const revision = (id: number, sequence: number) =>
  Number(sql("SELECT id FROM cms_revision WHERE page_id = ? AND sequence = ?", id, sequence)[0].id);
const revert = (page: Page, id: number, sequence: number) =>
  post(page, `/cms-admin/pages/${id}/revert/${revision(id, sequence)}`);
const status = async (page: Page, path: string) => (await page.request.get(path, { maxRedirects: 0 })).status();

test("reverting to a draft stops the page's redirects", async ({ page }) => {
  const stamp = uid();
  const id = await createPage(page, `rv-old-${stamp}`);
  await saveFields(page, id, { status: "published" });
  await saveFields(page, id, { slug: `rv-new-${stamp}` });
  expect(await status(page, `/rv-old-${stamp}`)).toBe(301);
  await revert(page, id, 1);
  expect(pageRow(id).status).toBe("draft");
  expect(await status(page, `/rv-old-${stamp}`)).toBe(404);
});

test("reverting to a published revision keeps the page up past that revision's expiry", async ({ page }) => {
  const slug = `rv-exp-${uid()}`;
  const id = await createPage(page, slug, { status: "published" });
  // The revision's expiry has passed since it was saved.
  sql("UPDATE cms_revision SET snapshot = json_set(snapshot, '$.expire_at', '2020-01-01T10:00:00Z') WHERE page_id = ?", id);
  await saveFields(page, id, { status: "draft" });
  await revert(page, id, 1);
  await page.goto("/cms-admin/pages");
  expect(await status(page, `/${slug}`)).toBe(200);
});

test("a revert restores the menu and sharing fields the compare screen shows", async ({ page }) => {
  const id = await createPage(page, `rv-share-${uid()}`, { og_title: "First share", show_in_menus: "on" });
  await saveFields(page, id, { og_title: "Second share" });
  sql("UPDATE cms_page SET show_in_menus = 0 WHERE id = ?", id);
  await revert(page, id, 1);
  expect(pageRow(id)).toMatchObject({ og_title: "First share", show_in_menus: 1 });
});

test("reverting a live page counts as a change to it", async ({ page }) => {
  const id = await createPage(page, `rv-stamp-${uid()}`, { status: "published" });
  await saveFields(page, id, { title: "Second title" });
  sql("UPDATE cms_page SET last_published_at = '2020-01-01T10:00:00+00:00' WHERE id = ?", id);
  await revert(page, id, 1);
  expect(String(pageRow(id).last_published_at)).not.toContain("2020-01-01");
});

test("a revision saved before a page column existed can still be reverted to", async ({ page }) => {
  const slug = `rv-legacy-${uid()}`;
  const id = await createPage(page, slug);
  sql("UPDATE cms_revision SET snapshot = json_remove(snapshot, '$.template_override', '$.preview_path') WHERE page_id = ?", id);
  await saveFields(page, id, { title: "Changed since" });
  await revert(page, id, 1);
  await expect(page.getByText("Reverted to revision #1.").filter({ visible: true })).toBeVisible();
  expect(pageRow(id).title).toBe(slug);
});

test("an editor can't change a live page by reverting it when edits need approval", async ({ page, browser, baseURL }) => {
  const stamp = uid();
  await page.goto("/cms-admin/workflows");
  await post(page, "/cms-admin/workflows/new", { name: `Rv ${stamp}`, active: "on", require_reapproval_on_edit: "on" });
  const workflow = sql("SELECT id FROM cms_workflow WHERE name = ?", `Rv ${stamp}`)[0].id;
  const role = sql("SELECT id FROM rustango_roles WHERE name = 'Administrator'")[0].id;
  await post(page, `/cms-admin/workflows/${workflow}/tasks/add`, { name: "Check", role_id: String(role), kind: "group_approval" });
  await post(page, "/cms-admin/page-types/new", { verbose_name: `Rv ${stamp}`, type_name: `rv_${stamp}`, view_mode: "auto", workflow: `Rv ${stamp}` });
  const id = await createPage(page, `rv-live-${stamp}`, { status: "published" }, `rv_${stamp}`);
  await saveFields(page, id, { title: "Approved title" });
  sql("DELETE FROM cms_page_lock WHERE page_id = ?", id);

  const editor = await editorPage(page, browser, baseURL);
  await revert(editor, id, 1);
  await expect(editor.getByText(/wait for review/).first()).toBeVisible();
  expect(pageRow(id).title).toBe("Approved title");
  await editor.context().close();
});

const block = (text: string) => JSON.stringify([{ type: "heading", id: "h1", value: { text } }]);
const html = async (page: Page, path: string) => (await page.request.get(path)).text();
const tags = (id: number) =>
  sql("SELECT name FROM cms_page_tag WHERE page_id = ? ORDER BY name", id).map((r) => r.name);

test("a revert restores the body and the tags, and the undone version can be restored too", async ({ page }) => {
  const stamp = uid();
  const slug = `rv-body-${stamp}`;
  const [first, second] = [`first-${stamp}`, `second-${stamp}`];
  const id = await createPage(page, slug, { status: "published", tags: first, body: block(first) });
  await saveFields(page, id, { body: block(second), tags: second });
  expect(await html(page, `/${slug}`)).toContain(second);

  await revert(page, id, 1);
  await expect(page.getByText("Reverted to revision #1.", { exact: true }).filter({ visible: true })).toBeVisible();
  expect(await html(page, `/${slug}`)).toContain(first);
  expect(await html(page, `/${slug}`)).not.toContain(second);
  expect(tags(id)).toEqual([first]);

  await revert(page, id, 2);
  expect(await html(page, `/${slug}`)).toContain(second);
  expect(tags(id)).toEqual([second]);
});

test("a revert first keeps content no revision has", async ({ page }) => {
  const stamp = uid();
  const id = await createPage(page, `rv-keep-${stamp}`, { body: block(`old-${stamp}`) });
  await saveFields(page, id, { body: block(`latest-${stamp}`) });
  sql("DELETE FROM cms_revision WHERE page_id = ? AND sequence = 2", id);
  await revert(page, id, 1);
  const kept = sql("SELECT snapshot FROM cms_revision WHERE page_id = ? ORDER BY sequence", id).map((r) => String(r.snapshot));
  expect(kept).toHaveLength(3);
  expect(kept[1]).toContain(`latest-${stamp}`);
  expect(kept[2]).toContain(`old-${stamp}`);
});

test("a revision without the body leaves the body alone and says so", async ({ page }) => {
  const stamp = uid();
  const slug = `rv-nobody-${stamp}`;
  const id = await createPage(page, slug, { status: "published", body: block(`old-${stamp}`) });
  sql("UPDATE cms_revision SET snapshot = json_remove(snapshot, '$.__content') WHERE page_id = ?", id);
  await saveFields(page, id, { title: "Changed", body: block(`latest-${stamp}`) });
  await revert(page, id, 1);
  await expect(page.getByText(/so the body did not change/).filter({ visible: true })).toBeVisible();
  expect(pageRow(id).title).toBe(slug);
  expect(await html(page, `/${slug}`)).toContain(`latest-${stamp}`);
});

test("the compare screen shows a changed body", async ({ page }) => {
  const stamp = uid();
  const id = await createPage(page, `rv-diff-${stamp}`, { body: block(`old-${stamp}`) });
  await saveFields(page, id, { body: block(`latest-${stamp}`) });
  await page.goto(`/cms-admin/pages/${id}/history`);
  const href = `/cms-admin/pages/${id}/history/diff?a=${revision(id, 1)}&b=${revision(id, 2)}`;
  await page.goto(href);
  await expect(page.getByText(`old-${stamp}`).first()).toBeVisible();
  await expect(page.getByText(`latest-${stamp}`).first()).toBeVisible();
});

/** A fresh user with the seeded Editor role, signed in. */
async function editorPage(admin: Page, browser: Browser, baseURL: string | undefined) {
  const username = `u${uid()}`;
  await admin.goto("/cms-admin/users/new");
  await admin.locator('input[name="username"]').fill(username);
  await admin.locator('input[name="email"]').fill(`${username}@example.test`);
  await admin.locator('input[name="password"]').fill("Role-pass-12345");
  await admin.locator('form[action*="/cms-admin/users"] button[type="submit"]').first().click();
  await admin.waitForLoadState("networkidle");
  const user = sql("SELECT id FROM rustango_users WHERE username = ?", username)[0].id;
  await admin.goto(`/cms-admin/users/${user}/edit`);
  await admin.locator('label:has(strong:text-is("Editor")) input[name="role_id"]').check();
  await admin.locator('form[data-primary-save] button[type="submit"]:not([form])').click();
  await admin.waitForLoadState("networkidle");
  const context = await browser.newContext({ baseURL, storageState: { cookies: [], origins: [] } });
  const page = await context.newPage();
  await page.goto("/login");
  await page.locator('input[name="username"]').fill(username);
  await page.locator('input[type="password"]').fill("Role-pass-12345");
  await page.locator('button[type="submit"]').click();
  await page.waitForURL((url) => !url.pathname.startsWith("/login"));
  return page;
}
