import { test, expect, type Browser, type Page } from "@playwright/test";
import { DatabaseSync } from "node:sqlite";

// Review workflow: what the approval publishes, and that nothing goes
// around it.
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

/** Save the page's own editor form with some fields changed. */
async function saveFields(page: Page, id: number, fields: Record<string, string>) {
  await page.goto(`/cms-admin/pages/${id}/edit`);
  const landed = await page.evaluate(async (fields) => {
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
  expect(landed, "saved").toBe(true);
}

/** A workflow with one step per kind, and a page type that goes through it. */
async function reviewedType(page: Page, kinds = ["group_approval"], reapproval = false) {
  const stamp = uid();
  const name = `Review ${stamp}`;
  await page.goto("/cms-admin/workflows");
  await post(page, "/cms-admin/workflows/new", { name, active: "on", ...(reapproval ? { require_reapproval_on_edit: "on" } : {}) });
  const workflow = Number(sql("SELECT id FROM cms_workflow WHERE name = ?", name)[0].id);
  const role = String(sql("SELECT id FROM rustango_roles WHERE name = 'Administrator'")[0].id);
  for (const [n, kind] of kinds.entries()) {
    await post(page, `/cms-admin/workflows/${workflow}/tasks/add`, { name: `Step ${n + 1}`, role_id: role, kind });
  }
  await post(page, "/cms-admin/page-types/new", { verbose_name: `Reviewed ${stamp}`, type_name: `reviewed_${stamp}`, view_mode: "auto", workflow: name });
  const type = Number(sql("SELECT id FROM cms_page_type WHERE type_name = ?", `reviewed_${stamp}`)[0].id);
  return { workflow, type, name };
}

async function createPage(page: Page, type: number, slug: string, fields: Record<string, string> = {}) {
  await post(page, "/cms-admin/pages/new", { page_type_id: String(type), title: slug, slug, status: "draft", _action: "save", ...fields });
  return Number(sql("SELECT id FROM cms_page WHERE slug = ?", slug)[0].id);
}

const submit = (page: Page, id: number) => post(page, `/cms-admin/pages/${id}/workflow/submit`);
const approve = (page: Page, id: number) => post(page, `/cms-admin/pages/${id}/workflow/approve`);
const status = async (page: Page, slug: string) =>
  (await page.request.get(`/${slug}`, { maxRedirects: 0 })).status();

/** A signed-in user holding the seeded role `role`. */
async function userWith(admin: Page, browser: Browser, baseURL: string | undefined, role: string) {
  const username = `u${uid()}`;
  await admin.goto("/cms-admin/users/new");
  await admin.locator('input[name="username"]').fill(username);
  await admin.locator('input[name="email"]').fill(`${username}@example.test`);
  await admin.locator('input[name="password"]').fill("Role-pass-12345");
  await admin.locator('form[action*="/cms-admin/users"] button[type="submit"]').first().click();
  await admin.waitForLoadState("networkidle");
  const user = sql("SELECT id FROM rustango_users WHERE username = ?", username)[0].id;
  await admin.goto(`/cms-admin/users/${user}/edit`);
  await admin.locator(`label:has(strong:text-is("${role}")) input[name="role_id"]`).check();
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

/** The admin's editor lock would refuse the next user's save. */
const unlock = (id: number) => sql("DELETE FROM cms_page_lock WHERE page_id = ?", id);

test("approving the last step drops a go-live or expiry that would undo it", async ({ page }) => {
  const { type } = await reviewedType(page);
  const future = await createPage(page, type, `wf-future-${uid()}`, { go_live_at: "2099-01-01T10:00" });
  await submit(page, future);
  await approve(page, future);
  expect(pageRow(future)).toMatchObject({ status: "published", go_live_at: null });

  const slug = `wf-past-${uid()}`;
  const past = await createPage(page, type, slug, { expire_at: "2020-01-01T10:00" });
  await submit(page, past);
  await approve(page, past);
  await page.goto("/cms-admin/pages");
  expect(await status(page, slug)).toBe(200);
});

test("the approval is recorded in the page's revisions", async ({ page }) => {
  const { type } = await reviewedType(page);
  const id = await createPage(page, type, `wf-rev-${uid()}`);
  await submit(page, id);
  await approve(page, id);
  const last = sql("SELECT snapshot FROM cms_revision WHERE page_id = ? ORDER BY sequence DESC LIMIT 1", id)[0];
  expect(JSON.parse(last.snapshot).status).toBe("published");
});

test("approving a held take-down takes the page down", async ({ page, browser, baseURL }) => {
  const { type } = await reviewedType(page, ["group_approval"], true);
  const slug = `wf-down-${uid()}`;
  const id = await createPage(page, type, slug, { status: "published" });
  const editor = await userWith(page, browser, baseURL, "Editor");
  unlock(id);
  await saveFields(editor, id, { status: "draft" });
  expect(await status(page, slug), "held").toBe(200);
  await approve(page, id);
  expect(await status(page, slug)).toBe(404);
  await editor.context().close();
});

test("an approval whose held change can't be applied says so", async ({ page, browser, baseURL }) => {
  const { type } = await reviewedType(page, ["group_approval"], true);
  const stamp = uid();
  const id = await createPage(page, type, `wf-held-${stamp}`, { status: "published" });
  const editor = await userWith(page, browser, baseURL, "Editor");
  unlock(id);
  await saveFields(editor, id, { slug: `wf-want-${stamp}` });
  await createPage(page, type, `wf-want-${stamp}`);
  await approve(page, id);
  await expect(page.getByText(/could not be applied and the page is as it was/)).toBeVisible();
  await expect(page.getByText(/workflow complete, page published/)).toHaveCount(0);
  await editor.context().close();
});

test("a workflow of automatic steps publishes on submit", async ({ page }) => {
  const { type } = await reviewedType(page, ["auto_approve"]);
  const slug = `wf-auto-${uid()}`;
  const id = await createPage(page, type, slug);
  await submit(page, id);
  expect(await status(page, slug)).toBe(200);
});

test("automatic steps don't publish for someone who can't", async ({ page, browser, baseURL }) => {
  const { type } = await reviewedType(page, ["auto_approve"]);
  const slug = `wf-auto-denied-${uid()}`;
  const id = await createPage(page, type, slug);
  unlock(id);
  const editor = await userWith(page, browser, baseURL, "Editor");
  await submit(editor, id);
  await expect(editor.getByText(/Ask someone who can publish to submit it/).filter({ visible: true })).toBeVisible();
  expect(pageRow(id).status).toBe("draft");
  expect(await status(page, slug)).toBe(404);
  // Someone who can, does.
  await submit(page, id);
  expect(await status(page, slug)).toBe(200);
  await editor.context().close();
});

test("submitting past an automatic step names the step that waits", async ({ page }) => {
  const { type } = await reviewedType(page, ["auto_approve", "group_approval"]);
  const id = await createPage(page, type, `wf-mixed-${uid()}`);
  await submit(page, id);
  await expect(page.getByText("first step: “Step 2”")).toBeVisible();
  expect(pageRow(id).status).toBe("draft");
});

test("automatic steps apply a change to a live page", async ({ page, browser, baseURL }) => {
  const { type } = await reviewedType(page, ["auto_approve"], true);
  const slug = `wf-auto-held-${uid()}`;
  const id = await createPage(page, type, slug, { status: "published" });
  const editor = await userWith(page, browser, baseURL, "Editor");
  unlock(id);
  await saveFields(editor, id, { title: "Changed by the editor" });
  expect(pageRow(id).title).toBe("Changed by the editor");
  await editor.context().close();
});

test("the page list's bulk actions don't go around the review", async ({ page, browser, baseURL }) => {
  const { type } = await reviewedType(page);
  const slug = `wf-bulk-${uid()}`;
  const id = await createPage(page, type, slug);
  const publisher = await userWith(page, browser, baseURL, "Administrator");
  await publisher.goto("/cms-admin/pages");
  for (const action of ["publish", "archive"]) {
    await post(publisher, "/cms-admin/pages/bulk", { action, ids: String(id) });
    expect(await status(page, slug), action).toBe(404);
  }
  await publisher.context().close();
});

test("bulk archive doesn't put a draft online for an editor who can't publish", async ({ page, browser, baseURL }) => {
  const type = Number(sql("SELECT id FROM cms_page_type WHERE type_name = 'SectionedPage'")[0].id);
  await page.goto("/cms-admin/pages");
  const slug = `wf-arch-${uid()}`;
  const id = await createPage(page, type, slug);
  const editor = await userWith(page, browser, baseURL, "Editor");
  await editor.goto("/cms-admin/pages");
  await post(editor, "/cms-admin/pages/bulk", { action: "archive", ids: String(id) });
  expect(await status(page, slug)).toBe(404);
  await editor.context().close();
});

test("removing a step with history is refused with a message", async ({ page }) => {
  const { type, workflow } = await reviewedType(page);
  const id = await createPage(page, type, `wf-step-${uid()}`);
  await submit(page, id);
  const task = sql("SELECT id FROM cms_workflow_task WHERE workflow_id = ?", workflow)[0].id;
  await post(page, `/cms-admin/workflows/${workflow}/tasks/${task}/delete`);
  await expect(page.getByText(/has review history/)).toBeVisible();
});

test("a workflow can't be renamed to a blank", async ({ page }) => {
  const { type, workflow, name } = await reviewedType(page);
  await post(page, `/cms-admin/workflows/${workflow}/edit`, { name: " ", active: "on" });
  await expect(page.getByText("Workflow name is required.")).toBeVisible();
  expect(sql("SELECT workflow FROM cms_page_type WHERE id = ?", type)[0].workflow).toBe(name);
});

test("a page under review can't be changed through its translations", async ({ page, browser, baseURL }) => {
  const { type } = await reviewedType(page);
  const id = await createPage(page, type, `wf-tr-${uid()}`);
  await submit(page, id);
  const editor = await userWith(page, browser, baseURL, "Editor");
  unlock(id);
  const code = "it";
  await page.goto("/cms-admin/locales");
  await post(page, "/cms-admin/locales/new", { code, name: "Italiano", active: "on" });
  try {
    await editor.goto("/cms-admin/pages");
    await post(editor, `/cms-admin/pages/${id}/translate?locale=${code}`, { tr__title: "Tradotto" });
    await expect(editor.getByText(/page is under review/)).toBeVisible();
    expect(sql("SELECT value FROM cms_translation WHERE page_id = ?", id)).toEqual([]);
  } finally {
    const locale = sql("SELECT id FROM cms_locale WHERE code = ?", code)[0].id;
    await post(page, `/cms-admin/locales/${locale}/delete`);
    await editor.context().close();
  }
});

test("a translation of a live page waits for the review", async ({ page, browser, baseURL }) => {
  const { type } = await reviewedType(page, ["group_approval"], true);
  const slug = `wf-trlive-${uid()}`;
  const id = await createPage(page, type, slug, { status: "published" });
  const editor = await userWith(page, browser, baseURL, "Editor");
  unlock(id);
  const code = "es";
  await page.goto("/cms-admin/locales");
  await post(page, "/cms-admin/locales/new", { code, name: "Español", active: "on" });
  const live = () => sql("SELECT value FROM cms_translation WHERE page_id = ? AND field_path = 'title'", id).map((r) => r.value);
  const translate = async (title: string) => {
    await editor.goto(`/cms-admin/pages/${id}/edit?locale=${code}`);
    await editor.locator('[name="tr__title"]').fill(title);
    await editor.locator('[name="tr__title"]').evaluate((input: HTMLInputElement) => input.form!.requestSubmit());
    await editor.waitForLoadState("networkidle");
  };
  try {
    await translate("Rechazado");
    await expect(editor.getByText(/wait for review/).filter({ visible: true }).first()).toBeVisible();
    await expect(editor.locator('[name="tr__title"]')).toHaveValue("Rechazado");
    expect(live()).toEqual([]);

    // The reviewer is pointed at the language and sees the proposal there.
    unlock(id);
    await page.goto(`/cms-admin/pages/${id}/edit`);
    await page.locator("[data-pending-change]").getByRole("link", { name: code }).click();
    await expect(page.locator('[name="tr__title"]')).toHaveValue("Rechazado");
    await post(page, `/cms-admin/pages/${id}/workflow/reject`, { comment: "Not that word" });
    expect(live()).toEqual([]);

    // Sent back, corrected and approved.
    unlock(id);
    await translate("Aprobado");
    await submit(editor, id);
    expect(live()).toEqual([]);
    await approve(page, id);
    expect(live()).toEqual(["Aprobado"]);
    expect(pageRow(id).status).toBe("published");
    expect(sql("SELECT id FROM cms_page_pending_change WHERE page_id = ?", id)).toEqual([]);

    // Someone who needs no review saves directly.
    await post(page, `/cms-admin/pages/${id}/translate?locale=${code}`, { tr__title: "Directo" });
    expect(live()).toEqual(["Directo"]);
  } finally {
    const locale = sql("SELECT id FROM cms_locale WHERE code = ?", code)[0].id;
    await post(page, `/cms-admin/locales/${locale}/delete`);
    await editor.context().close();
  }
});
