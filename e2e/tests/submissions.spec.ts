import { test, expect, type APIRequestContext, type Page } from "@playwright/test";
import { existsSync, readdirSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";

// What a visitor sends through a form, and what the admin gets out of it.
const DB = process.env.E2E_DB ?? ".state/demo.db";
const UPLOADS = ".state/var/form-uploads";
const SLUG = "e2e-submissions";
let FORM = 0;

function sql(query: string, ...args: (string | number | null)[]) {
  const db = new DatabaseSync(DB);
  try {
    db.exec("PRAGMA busy_timeout = 5000");
    return db.prepare(query).all(...args) as Record<string, any>[];
  } finally {
    db.close();
  }
}
const field = (key: string, type: string, extra = {}) => ({ id: `f-${key}`, key, type, label: key, ...extra });
const schema = (fields: unknown[]) => ({
  settings: {},
  pages: [{ id: "p", label: "", sections: [{ id: "s", title: "", rows: [{ id: "r", columns: [{ id: "c", width: 12, fields }] }] }] }],
});
const FIELDS = [field("name", "text"), field("note", "textarea"), field("cv", "file")];

function clear() {
  sql("DELETE FROM cms_form_entry WHERE form_snippet_id IN (SELECT id FROM cms_snippet WHERE slug LIKE ?)", `${SLUG}%`);
  sql("DELETE FROM cms_snippet WHERE slug LIKE ?", `${SLUG}%`);
}
test.beforeEach(({}) => {
  clear();
  sql(
    `INSERT INTO cms_snippet (slug, title, type_name, body_markdown, data, folder_path) VALUES (?, 'E2E Submissions', 'form', '', ?, '')`,
    SLUG, JSON.stringify(schema(FIELDS)),
  );
  FORM = Number(sql("SELECT id FROM cms_snippet WHERE slug = ?", SLUG)[0].id);
});
test.afterAll(clear);

async function csrf(request: APIRequestContext) {
  await request.get("/login");
  return (await request.storageState()).cookies.find((c) => c.name === "rustango_csrf")?.value ?? "";
}
async function send(request: APIRequestContext, form: Record<string, string>) {
  return request.post(`/forms/submit/${FORM}`, { form: { _csrf: await csrf(request), ...form }, maxRedirects: 0 });
}
const file = (name: string) => ({ name, mimeType: "text/plain", buffer: Buffer.from(`file ${name}`) });
async function sendFiles(request: APIRequestContext, parts: Record<string, any>) {
  const res = await request.post(`/forms/submit/${FORM}`, {
    headers: { "X-CSRF-Token": await csrf(request) }, multipart: parts, maxRedirects: 0,
  });
  expect(res.status(), await res.text()).toBe(303);
}
const stored = (name: string) =>
  existsSync(UPLOADS) ? readdirSync(UPLOADS, { recursive: true }).map(String).filter((f) => f.endsWith(name)) : [];
const entries = () => sql("SELECT data_json FROM cms_form_entry WHERE form_snippet_id = ? ORDER BY id", FORM).map((e) => JSON.parse(e.data_json));
const csv = async (page: Page) => (await page.request.get(`/cms-admin/forms/${FORM}/submissions/export.csv`)).text();

test("a visitor's answer can't be a formula in the exported CSV", async ({ page, request }) => {
  await send(request, { name: '=HYPERLINK("http://evil.test","open")', note: "@SUM(1+1)*cmd|' /C calc'!A0" });
  await send(request, { name: "+44 20 7946 0000", note: "-12.5" });
  const text = await csv(page);
  expect(text).toContain(`"'=HYPERLINK(""http://evil.test"",""open"")"`);
  expect(text).toContain(",'@SUM(1+1)*cmd|");
  expect(text, "a phone number and a number are data").toContain(",+44 20 7946 0000,-12.5");
  // The admin screen shows the answer as it was sent.
  await page.goto(`/cms-admin/forms/${FORM}/submissions`);
  await expect(page.getByText('=HYPERLINK("http://evil.test","open")', { exact: true })).toBeVisible();
});

test("only the form's own file questions store a file", async ({ request }) => {
  const stamp = Date.now();
  await sendFiles(request, { name: "Ana", cv: file(`cv-${stamp}.txt`), nosuch: file(`extra-${stamp}.txt`) });
  expect(entries()[0].cv).toMatch(new RegExp(`cv-${stamp}\\.txt$`));
  expect(stored(`cv-${stamp}.txt`)).toHaveLength(1);
  expect(stored(`extra-${stamp}.txt`), "no question asked for it").toEqual([]);
});

test("a file with two dots in its name can be downloaded", async ({ page, request }) => {
  const name = `scan..${Date.now()}.txt`;
  await sendFiles(request, { name: "Ana", cv: file(name) });
  await page.goto(`/cms-admin/forms/${FORM}/submissions`);
  const href = await page.getByRole("link", { name }).getAttribute("href");
  const res = await page.request.get(href!);
  expect(res.status()).toBe(200);
  expect(await res.text()).toBe(`file ${name}`);
});

test("answers to a question since removed stay in the list and the export", async ({ page, request }) => {
  await send(request, { name: "Ana", note: "keep this" });
  sql("UPDATE cms_snippet SET data = ? WHERE id = ?", JSON.stringify(schema([field("name", "text")])), FORM);
  await page.goto(`/cms-admin/forms/${FORM}/submissions`);
  await expect(page.getByText("keep this")).toBeVisible();
  expect(await csv(page)).toContain("Ana,keep this");
});

test("a deleted form keeps its submissions, and can be restored", async ({ page, request }) => {
  await send(request, { name: "Kept answer" });
  await page.goto("/cms-admin/forms");
  page.once("dialog", (d) => d.accept());
  await page.locator(`form[action="/cms-admin/library/${FORM}/delete"] button`).click();
  await expect(page.getByRole("heading", { name: "Deleted forms" })).toBeVisible();
  expect((await send(request, { name: "Too late" })).status(), "collects no more").toBe(404);
  expect((await page.request.get(`/cms-admin/forms/${FORM}/build`)).status()).toBe(404);

  // Its slug is free for a new form.
  sql(
    "INSERT INTO cms_snippet (slug, title, type_name, body_markdown, data, folder_path) VALUES (?, 'E2E Next', 'form', '', ?, '')",
    SLUG, JSON.stringify(schema(FIELDS)),
  );

  const row = page.locator("tr", { has: page.locator(`form[action="/cms-admin/forms/${FORM}/restore"]`) });
  await row.getByRole("link", { name: "Submissions" }).click();
  await expect(page.getByText("Kept answer")).toBeVisible();
  expect(await csv(page)).toContain("Kept answer");
  await page.getByRole("link", { name: "arrow_back Forms" }).click();

  await row.getByRole("button", { name: "Restore" }).click();
  await expect(page.locator(`form[action="/cms-admin/library/${FORM}/delete"]`)).toBeVisible();
  expect(sql("SELECT slug FROM cms_snippet WHERE id = ?", FORM)[0].slug).toBe(`${SLUG}-2`);
  await send(request, { name: "Open again" });
  expect(entries().map((e) => e.name)).toEqual(["Kept answer", "Open again"]);
});
