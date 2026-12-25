import { test, expect, Page } from "@playwright/test";
import { DatabaseSync } from "node:sqlite";

// Move, copy, bulk publish/delete and alias promotion from the page list.
const DB = process.env.E2E_DB ?? ".state/demo.db";

function rows(sql: string, ...args: (string | number)[]) {
  const db = new DatabaseSync(DB);
  try {
    return db.prepare(sql).all(...args) as Record<string, any>[];
  } finally {
    db.close();
  }
}
const pageRow = (id: number) => rows("SELECT * FROM cms_page WHERE id = ?", id)[0];

async function createRoot(page: Page, title: string, slug: string, status = "published"): Promise<number> {
  await page.goto("/cms-admin/pages");
  await page.getByRole("link", { name: /new root page/i }).click();
  await page.getByRole("link", { name: /sectioned page/i }).first().click();
  await page.locator('input[name="title"]').fill(title);
  await page.locator('input[name="slug"]').fill(slug);
  await page.locator('select[name="status"]').selectOption(status);
  await page.locator('button[form="page-edit-form"][value="save"]').click();
  await page.waitForURL(/\/cms-admin\/pages(?!\/new)/);
  return Number(rows("SELECT id FROM cms_page WHERE title = ?", title)[0].id);
}

/** Post an admin form and land where the browser would. */
async function post(page: Page, url: string, form: Record<string, string>) {
  const csrf = (await page.context().cookies()).find((c) => c.name === "rustango_csrf")?.value ?? "";
  const res = await page.request.post(url, { form: { _csrf: csrf, ...form }, maxRedirects: 0 });
  expect([302, 303], await res.text()).toContain(res.status());
  await page.goto(res.headers()["location"]);
}
const bulk = (page: Page, action: string, id: number, extra = {}) =>
  post(page, "/cms-admin/pages/bulk", { action, ids: String(id), ...extra });

/** Save the page's own editor form with some fields changed. */
async function saveFields(page: Page, id: number, fields: Record<string, string>) {
  await page.goto(`/cms-admin/pages/${id}/edit`);
  const ok = await page.evaluate(async (fields) => {
    const form = document.getElementById("page-edit-form") as HTMLFormElement;
    const data = new FormData(form);
    for (const [k, v] of Object.entries(fields)) data.set(k, v);
    data.set("_action", "save");
    const res = await fetch(form.action, {
      method: "POST",
      body: new URLSearchParams(data as unknown as Record<string, string>),
      credentials: "same-origin",
      redirect: "manual",
    });
    return res.type === "opaqueredirect";
  }, fields);
  expect(ok, "saved").toBe(true);
}

test("Move under… returns to the page list with a message", async ({ page }) => {
  const stamp = Date.now();
  const parent = await createRoot(page, `Move parent ${stamp}`, `mv-parent-${stamp}`);
  const child = await createRoot(page, `Move child ${stamp}`, `mv-child-${stamp}`);
  await page.goto("/cms-admin/pages");
  const form = page.locator(`form[action$="/pages/${child}/move"]`);
  await form.locator("xpath=ancestor::details").locator("summary").click();
  await form.locator("select").selectOption(String(parent));
  await form.locator("button").click();
  await expect(page).toHaveURL(/\/cms-admin\/pages/);
  await expect(page.getByText(`under “Move parent ${stamp}”`)).toBeVisible();
  expect(pageRow(child).url_path).toBe(`/mv-parent-${stamp}/mv-child-${stamp}`);
});

test("a move onto a sibling's slug is refused, one page or many", async ({ page }) => {
  const stamp = Date.now();
  const parent = await createRoot(page, `Dup parent ${stamp}`, `dup-parent-${stamp}`);
  const first = await createRoot(page, `Dup first ${stamp}`, `dup-same-${stamp}`);
  await bulk(page, "move", first, { new_parent: String(parent) });
  const second = await createRoot(page, `Dup second ${stamp}`, `dup-same-${stamp}`);

  await bulk(page, "move", second, { new_parent: String(parent) });
  await expect(page.getByText(/already uses the slug/)).toBeVisible();
  await post(page, `/cms-admin/pages/${second}/move`, { new_parent: String(parent) });
  await expect(page.getByText(/already uses the slug/)).toBeVisible();
  expect(pageRow(second).url_path).toBe(`/dup-same-${stamp}`);
  expect(rows("SELECT id FROM cms_page WHERE url_path = ?", `/dup-parent-${stamp}/dup-same-${stamp}`)).toHaveLength(1);
});

test("a bulk move checks its destination: gone, or a root the type can't be", async ({ page }) => {
  const stamp = Date.now();
  const parent = await createRoot(page, `Dest parent ${stamp}`, `dest-parent-${stamp}`);
  const child = await createRoot(page, `Dest child ${stamp}`, `dest-child-${stamp}`);
  await bulk(page, "move", child, { new_parent: String(parent) });

  await bulk(page, "move", child, { new_parent: "99999999" });
  expect(pageRow(child).parent_id, "not moved to the root").toBe(parent);

  // An Article may only live under a Home page.
  const article = rows("SELECT id FROM cms_page_type WHERE type_name = 'ArticlePage'")[0].id;
  const db = new DatabaseSync(DB);
  const own = pageRow(child).page_type_id;
  db.prepare("UPDATE cms_page SET page_type_id = ? WHERE id = ?").run(article, child);
  await bulk(page, "move", child, { new_parent: "0" });
  db.prepare("UPDATE cms_page SET page_type_id = ? WHERE id = ?").run(own, child);
  db.close();
  await expect(page.getByText(/can't be a root page/)).toBeVisible();
  expect(pageRow(child).parent_id).toBe(parent);
});

test("bulk delete refuses a page a hostname serves", async ({ page }) => {
  const stamp = Date.now();
  const host = `served-${stamp}.localhost`;
  const id = await createRoot(page, `Served ${stamp}`, `served-${stamp}`);
  await post(page, "/cms-admin/sites/new", { hostname: host, root_page_id: String(id) });
  await bulk(page, "delete", id);
  await expect(page.getByText(`it is the root served by ${host}`)).toBeVisible();
  expect(pageRow(id)).toBeTruthy();
  expect(rows("SELECT id FROM cms_site WHERE hostname = ?", host)).toHaveLength(1);
});

for (const how of ["row", "bulk"]) {
  test(`deleting a page (${how}) leaves its alias with the content`, async ({ page }) => {
    const stamp = Date.now();
    const marker = `alias-marker-${how}-${stamp}`;
    const id = await createRoot(page, `Aliased ${how} ${stamp}`, `aliased-${how}-${stamp}`);
    await saveFields(page, id, { body: JSON.stringify([{ type: "heading", id: "h1", value: { text: marker } }]) });
    await post(page, `/cms-admin/pages/${id}/alias`, {});
    const url = `/aliased-${how}-${stamp}-alias`;
    expect(await (await page.request.get(url)).text()).toContain(marker);

    if (how === "row") await post(page, `/cms-admin/pages/${id}/delete`, {});
    else await bulk(page, "delete", id);
    expect(pageRow(id)).toBeUndefined();
    const res = await page.request.get(url);
    expect(res.status()).toBe(200);
    expect(await res.text()).toContain(marker);
  });
}

test("bulk publish and unpublish outlive the page's old schedule", async ({ page }) => {
  const stamp = Date.now();
  const slug = `bulk-sched-${stamp}`;
  const id = await createRoot(page, `Bulk sched ${stamp}`, slug, "draft");
  await saveFields(page, id, { go_live_at: "2031-01-01T10:00" });
  expect(pageRow(id).status).toBe("scheduled");

  await bulk(page, "publish", id);
  const [rev] = rows("SELECT snapshot FROM cms_revision WHERE page_id = ? ORDER BY sequence DESC LIMIT 1", id);
  expect(JSON.parse(rev.snapshot).status, "the revision has the new status").toBe("published");
  // A later edit used to put the page back on its old schedule: a 404.
  await saveFields(page, id, { seo_title: "Typo fixed" });
  expect((await page.request.get(`/${slug}`)).status()).toBe(200);

  await saveFields(page, id, { go_live_at: "2031-01-01T10:00" });
  await bulk(page, "unpublish", id);
  await saveFields(page, id, { seo_title: "Still a draft" });
  expect(pageRow(id).status).toBe("draft");
});

test("bulk publish and unarchive bring an expired page back", async ({ page }) => {
  const stamp = Date.now();
  const slug = `bulk-expired-${stamp}`;
  const id = await createRoot(page, `Bulk expired ${stamp}`, slug);
  await saveFields(page, id, { expire_at: "2020-01-01T10:00" });
  await page.goto("/cms-admin/pages"); // runs the sweep
  expect(pageRow(id).status).toBe("expired");

  await bulk(page, "publish", id);
  await page.goto("/cms-admin/pages");
  expect((await page.request.get(`/${slug}`)).status()).toBe(200);

  await saveFields(page, id, { status: "archived", expire_at: "2020-01-01T10:00" });
  await bulk(page, "unarchive", id);
  await page.goto("/cms-admin/pages");
  expect((await page.request.get(`/${slug}`)).status()).toBe(200);
});

test("a page with a long slug can be cloned more than once", async ({ page }) => {
  const stamp = Date.now();
  const slug = `long-${stamp}-${"x".repeat(60)}`.slice(0, 58);
  const id = await createRoot(page, `Long ${stamp}`, slug);
  for (const suffix of ["-copy", "-copy-2"]) {
    await post(page, `/cms-admin/pages/${id}/clone`, {});
    const copy = Number(page.url().match(/pages\/(\d+)\/edit/)![1]);
    expect(pageRow(copy).slug).toBe(slug.slice(0, 50) + suffix);
  }
  expect(rows("SELECT id FROM cms_redirect WHERE from_path LIKE ?", `/long-${stamp}%`), "no rule for a new copy").toHaveLength(0);
});

for (const how of ["row", "bulk"]) {
  test(`a moved page (${how}) keeps its old address, and its children theirs`, async ({ page }) => {
    const stamp = Date.now();
    const slug = (name: string) => `mr-${name}-${how}-${stamp}`;
    const parent = await createRoot(page, `Mr parent ${how} ${stamp}`, slug("parent"));
    const moved = await createRoot(page, `Mr moved ${how} ${stamp}`, slug("moved"));
    const child = await createRoot(page, `Mr child ${how} ${stamp}`, slug("child"));
    const move = (id: number, to: number) =>
      how === "row"
        ? post(page, `/cms-admin/pages/${id}/move`, { new_parent: String(to) })
        : bulk(page, "move", id, { new_parent: String(to) });
    const get = async (path: string) => {
      const res = await page.request.get(path, { maxRedirects: 0 });
      return [res.status(), res.headers()["location"]];
    };
    await move(child, moved);
    await move(moved, parent);
    const [old, now] = [`/${slug("moved")}`, `/${slug("parent")}/${slug("moved")}`];
    expect(pageRow(moved).url_path).toBe(now);
    expect(await get(old)).toEqual([301, now]);
    expect(await get(`${old}/${slug("child")}`)).toEqual([301, `${now}/${slug("child")}`]);
    // The child's first address skips the one in between.
    expect(await get(`/${slug("child")}`)).toEqual([301, `${now}/${slug("child")}`]);

    await move(moved, 0);
    expect((await get(old))[0], "moved back: served, no loop").toBe(200);
    expect(await get(now)).toEqual([301, old]);
  });
}
