import { test, expect, type Browser, type Page } from "@playwright/test";
import { existsSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { crc32, deflateSync } from "node:zlib";

// The media library: a file is lost only when its last item goes, items in
// use say so, and uploads keep what the editor uploaded.
const DB = process.env.E2E_DB ?? ".state/demo.db";
const FILES = ".state/var/media/demo";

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
const media = (id: number) => sql("SELECT * FROM cms_media WHERE id = ?", id)[0];
const token = async (page: Page) =>
  (await page.context().cookies()).find((c) => c.name === "rustango_csrf")?.value ?? "";

/** A PNG no other test uploads: random pixels, `w` by `h`. */
function png(w = 8, h = 8): Buffer {
  const chunk = (type: string, data: Buffer) => {
    const body = Buffer.concat([Buffer.from(type), data]);
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(body));
    return Buffer.concat([len, body, crc]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(w, 0);
  head.writeUInt32BE(h, 4);
  head.set([8, 2, 0, 0, 0], 8);
  const rows = Buffer.alloc(h * (1 + w * 3));
  for (let y = 0; y < h; y++)
    for (let i = 1; i <= w * 3; i++) rows[y * (1 + w * 3) + i] = Math.floor(Math.random() * 256);
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", head),
    chunk("IDAT", deflateSync(rows)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

async function post(page: Page, url: string, form: Record<string, string> = {}) {
  return page.request.post(url, { form: { _csrf: await token(page), ...form }, maxRedirects: 0 });
}

async function sendFile(page: Page, url: string, name: string, mimeType: string, buffer: Buffer, fields = {}) {
  return page.request.post(url, {
    headers: { "X-CSRF-Token": await token(page) },
    multipart: { ...fields, file: { name, mimeType, buffer } },
    maxRedirects: 0,
  });
}

async function upload(page: Page, name: string, buffer: Buffer, mimeType = "image/png") {
  const title = `m${uid()}`;
  const res = await sendFile(page, "/cms-admin/media/upload", name, mimeType, buffer, { title });
  expect(res.status(), await res.text()).toBeLessThan(400);
  return Number(sql("SELECT id FROM cms_media WHERE title = ?", title)[0].id);
}

async function stage(page: Page, name: string, buffer: Buffer) {
  const res = await sendFile(page, "/cms-admin/media/upload-staged", name, "image/png", buffer);
  return (await res.json()).id as number;
}

async function commit(page: Page, id: number) {
  const res = await page.request.post("/cms-admin/media/upload-staged/commit", {
    headers: { "X-CSRF-Token": await token(page) },
    data: { items: [{ uploaded_file_id: id }] },
  });
  return res.json() as Promise<{ committed: number[]; failed: unknown[] }>;
}

const raw = async (page: Page, id: number) => {
  const res = await page.request.get(`/__media__/raw/${id}`);
  return { status: res.status(), body: await res.body() };
};

/** A page made through the page editor's own post. */
async function createPage(page: Page, typeName: string, fields: Record<string, string> = {}) {
  const type = String(sql("SELECT id FROM cms_page_type WHERE type_name = ?", typeName)[0].id);
  const slug = `media-${uid()}`;
  const res = await post(page, "/cms-admin/pages/new", {
    page_type_id: type, title: slug, slug, status: "draft", _action: "save", ...fields,
  });
  expect(res.status(), await res.text()).toBeLessThan(400);
  return { id: Number(sql("SELECT id FROM cms_page WHERE slug = ?", slug)[0].id), slug };
}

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

test.beforeEach(async ({ page }) => {
  await page.goto("/cms-admin/media");
});

test("deleting an item keeps the file another item shares", async ({ page }) => {
  const file = png();
  const first = await upload(page, "logo.png", file);
  const second = await upload(page, "other.png", png());
  const swapped = await sendFile(page, `/cms-admin/media/${second}/replace`, "logo.png", "image/png", file);
  expect(swapped.status()).toBeLessThan(400);
  await post(page, `/cms-admin/media/${first}/delete`);
  expect((await raw(page, second)).status).toBe(200);
  // The last item takes the file with it.
  const stored = `${FILES}/${media(second).storage_key}`;
  expect(existsSync(stored)).toBe(true);
  await post(page, `/cms-admin/media/${second}/delete`);
  expect(existsSync(stored)).toBe(false);
});

test("replacing an item's file keeps the file another item shares", async ({ page }) => {
  const file = png();
  const first = await upload(page, "logo.png", file);
  const second = await upload(page, "logo.png", file);
  await sendFile(page, `/cms-admin/media/${first}/replace`, "new.png", "image/png", png());
  expect((await raw(page, second)).status).toBe(200);
});

test("cropping an item leaves another item with the same file alone", async ({ page }) => {
  const file = png();
  const first = await upload(page, "photo.png", file);
  const second = await upload(page, "photo.png", file);
  const before = (await raw(page, second)).body;
  const crop = await post(page, `/cms-admin/media/${first}/crop`, { crop_x: "0", crop_y: "0", crop_w: "4", crop_h: "4", mode: "apply" });
  expect(crop.status(), await crop.text()).toBeLessThan(400);
  expect((await raw(page, second)).body.equals(before)).toBe(true);
  expect((await raw(page, first)).body.readUInt32BE(16), "cropped width").toBe(4);
});

test("uploading the original again doesn't undo a crop", async ({ page }) => {
  const file = png();
  const first = await upload(page, "photo.png", file);
  await post(page, `/cms-admin/media/${first}/crop`, { crop_x: "0", crop_y: "0", crop_w: "4", crop_h: "4", mode: "apply" });
  await upload(page, "photo.png", file);
  expect((await raw(page, first)).body.readUInt32BE(16), "still cropped").toBe(4);
});

test("cancelling one of two equal uploads keeps the other", async ({ page }) => {
  const file = png();
  const first = await stage(page, "twice.png", file);
  const second = await stage(page, "twice.png", file);
  await post(page, `/cms-admin/media/upload-staged/${first}/cancel`);
  const { committed, failed } = await commit(page, second);
  expect(failed).toEqual([]);
  expect((await raw(page, committed[0])).status).toBe(200);
});

test("an item its page still needs isn't half deleted", async ({ page }) => {
  const id = await upload(page, "hero.png", png());
  const parent = await createPage(page, "HomePage");
  const { id: article, slug } = await createPage(page, "ArticlePage", { parent_id: String(parent.id), hero_media_id: String(id) });
  const res = await post(page, `/cms-admin/media/${id}/delete`);
  expect(media(id), "still listed").toBeTruthy();
  expect((await raw(page, id)).status, "with its file").toBe(200);
  expect(res.status()).toBe(400);
  expect(await res.text()).toContain(slug);
  for (const p of [article, parent.id]) await post(page, `/cms-admin/pages/${p}/delete`);
  expect((await post(page, `/cms-admin/media/${id}/delete`)).status()).toBeLessThan(400);
});

test("documents, rich text and categories count as uses of a file", async ({ page }) => {
  const doc = await upload(page, "terms.pdf", Buffer.from(`%PDF-1.4 ${uid()}`), "application/pdf");
  const linked = await upload(page, "menu.pdf", Buffer.from(`%PDF-1.4 ${uid()}`), "application/pdf");
  const inline = await upload(page, "inline.png", png());
  const translated = await upload(page, "translated.png", png());
  const note = await upload(page, "note.png", png());
  const featured = await upload(page, "featured.png", png());
  const spare = await upload(page, "spare.png", png());
  const body = [
    { id: `a${uid()}`, type: "document_chooser", value: { document_id: String(doc), label: "Terms" } },
    { id: `b${uid()}`, type: "paragraph", value: { text: `<p><a linktype="media" id="${linked}">Menu</a> <img src="/__media__/raw/${inline}" alt=""></p>` } },
  ];
  const { id: used } = await createPage(page, "SectionedPage", { body: JSON.stringify(body) });
  // A translation's own picture, and one in a library element's text.
  sql(
    "INSERT INTO cms_translation (page_id, locale_id, field_path, value) SELECT ?, MIN(id), 'body', ? FROM cms_locale",
    used, `<img src="/__media__/raw/${translated}" alt="">`,
  );
  sql(
    "INSERT INTO cms_snippet (slug, title, type_name, body_markdown, data, folder_path) VALUES (?, 'Note', 'note', ?, '{}', '')",
    `note-${uid()}`, `![](/__media__/raw/${note})`,
  );
  const made = await post(page, "/cms-admin/taxonomies/category/categories/new", { name: `Used ${uid()}`, featured_image_id: String(featured) });
  expect(made.status(), await made.text()).toBeLessThan(400);

  await page.goto("/cms-admin/media/unused");
  const box = (id: number) => page.locator(`#unused-media-table input[name="id"][value="${id}"]`);
  await expect(box(spare)).toHaveCount(1);
  for (const [what, id] of Object.entries({ doc, linked, inline, translated, note, featured })) {
    await expect.soft(box(id), what).toHaveCount(0);
  }
  await page.goto(`/cms-admin/media/${featured}/edit`);
  await expect(page.getByRole("heading", { name: "Used by 1 page" })).toBeVisible();
});

test("deleting a private collection doesn't make its files public", async ({ page, playwright, baseURL }) => {
  const stamp = uid();
  await post(page, "/cms-admin/media/collections/new", { name: `Private ${stamp}` });
  const top = Number(sql("SELECT id FROM cms_media_collection WHERE name = ?", `Private ${stamp}`)[0].id);
  await post(page, "/cms-admin/media/collections/new", { name: `Inner ${stamp}`, parent_id: String(top) });
  const inner = Number(sql("SELECT id FROM cms_media_collection WHERE name = ?", `Inner ${stamp}`)[0].id);
  await post(page, `/cms-admin/media/collections/${top}/privacy`, { kind: "login" });
  const a = await upload(page, "a.png", png());
  const b = await upload(page, "b.png", png());
  await post(page, "/cms-admin/media/bulk-move-collection", { collection_id: String(top), ids: String(a) });
  await post(page, "/cms-admin/media/bulk-move-collection", { collection_id: String(inner), ids: String(b) });
  const anon = await playwright.request.newContext({ baseURL, storageState: { cookies: [], origins: [] } });
  const seen = async (id: number) => (await anon.get(`/__media__/raw/${id}`)).status();
  expect([await seen(a), await seen(b)]).toEqual([401, 401]);
  await post(page, `/cms-admin/media/collections/${top}/delete`);
  await page.goto("/cms-admin/media/collections");
  await expect(page.getByText(/is private, and deleting it would make its files public/)).toBeVisible();
  expect([await seen(a), await seen(b)]).toEqual([401, 401]);
  // Once empty, it goes, with its restriction.
  await post(page, `/cms-admin/media/collections/${inner}/privacy`, { kind: "login" });
  await post(page, `/cms-admin/media/collections/${inner}/edit`, { name: `Inner ${stamp}`, parent_id: "", sort_order: "100" });
  await post(page, "/cms-admin/media/bulk-move-collection", { collection_id: String(inner), ids: String(a) });
  await post(page, `/cms-admin/media/collections/${top}/delete`);
  expect(sql("SELECT id FROM cms_media_collection WHERE id = ?", top)).toEqual([]);
  expect([await seen(a), await seen(b)]).toEqual([401, 401]);
  await anon.dispose();
});

test("an animated GIF stays animated", async ({ page }) => {
  // Two 1x1 frames; the comment makes the file unique.
  const note = Buffer.from(uid());
  const frame = [0x21, 0xf9, 4, 0, 10, 0, 0, 0, 0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 0x44, 1, 0];
  const gif = Buffer.concat([
    Buffer.from("GIF89a"),
    Buffer.from([1, 0, 1, 0, 0x80, 0, 0, 0, 0, 0, 255, 255, 255]),
    Buffer.from([0x21, 0xfe, note.length]), note, Buffer.from([0]),
    Buffer.from(frame), Buffer.from(frame), Buffer.from([0x3b]),
  ]);
  const id = await upload(page, "spin.gif", gif, "image/gif");
  expect((await raw(page, id)).body.equals(gif)).toBe(true);
  expect(media(id)).toMatchObject({ width: 1, height: 1 });
});

test("a phone photo keeps its orientation", async ({ page }) => {
  const plain = Buffer.from(
    await page.evaluate(() => {
      const c = document.createElement("canvas");
      c.width = 40;
      c.height = 20;
      const g = c.getContext("2d")!;
      g.fillStyle = `rgb(${[0, 0, 0].map(() => Math.floor(Math.random() * 256))})`;
      g.fillRect(0, 0, 40, 20);
      return c.toDataURL("image/jpeg").split(",")[1];
    }),
    "base64",
  );
  // EXIF orientation 6: shown turned a quarter clockwise, so 20 by 40.
  const exif = Buffer.from("457869660000" + "49492a0008000000" + "0100" + "1201030001000000" + "06000000" + "00000000", "hex");
  const len = Buffer.alloc(2);
  len.writeUInt16BE(exif.length + 2);
  const photo = Buffer.concat([plain.subarray(0, 2), Buffer.from([0xff, 0xe1]), len, exif, plain.subarray(2)]);
  const id = await upload(page, "phone.jpg", photo, "image/jpeg");
  const shown = await page.evaluate(async (id) => {
    const img = new Image();
    img.src = `/__media__/raw/${id}`;
    await img.decode();
    return [img.naturalWidth, img.naturalHeight];
  }, id);
  expect(shown).toEqual([20, 40]);
  expect(media(id)).toMatchObject({ width: 20, height: 40 });
});

test("a photo over 2 MB can be uploaded and can replace a picture", async ({ page }) => {
  const id = await upload(page, "small.png", png());
  const big = png(1000, 900);
  await upload(page, "big.png", png(1000, 900));
  expect(big.length).toBeGreaterThan(2 * 1024 * 1024);
  const res = await sendFile(page, `/cms-admin/media/${id}/replace`, "big.png", "image/png", big);
  expect(res.status(), await res.text()).toBeLessThan(400);
  expect(media(id).width).toBe(1000);
});

test("an Editor can't hand out collection permissions", async ({ page, browser, baseURL }) => {
  const name = `Perms ${uid()}`;
  await post(page, "/cms-admin/media/collections/new", { name });
  const id = Number(sql("SELECT id FROM cms_media_collection WHERE name = ?", name)[0].id);
  const role = Number(sql("SELECT id FROM rustango_roles WHERE name = 'Editor'")[0].id);
  const editor = await editorPage(page, browser, baseURL);
  await editor.goto("/cms-admin/media");
  const res = await editor.request.post(`/cms-admin/media/collections/${id}/permissions`, {
    headers: { "X-CSRF-Token": await token(editor) },
    data: { grants: [{ role_id: role, action: "delete" }] },
  });
  expect(res.status()).toBe(403);
  expect(sql("SELECT id FROM cms_collection_permission WHERE collection_id = ?", id)).toEqual([]);
  await editor.context().close();
});

test("a collection can't move under its own child", async ({ page }) => {
  const stamp = uid();
  await post(page, "/cms-admin/media/collections/new", { name: `Outer ${stamp}` });
  const outer = Number(sql("SELECT id FROM cms_media_collection WHERE name = ?", `Outer ${stamp}`)[0].id);
  await post(page, "/cms-admin/media/collections/new", { name: `Child ${stamp}`, parent_id: String(outer) });
  const child = Number(sql("SELECT id FROM cms_media_collection WHERE name = ?", `Child ${stamp}`)[0].id);
  const res = await post(page, `/cms-admin/media/collections/${outer}/edit`, { name: `Outer ${stamp}`, parent_id: String(child), sort_order: "100" });
  // The loop used to overflow the stack here and stop the whole server.
  await page.goto("/cms-admin/media/collections");
  const row = page.locator("td strong", { hasText: `Outer ${stamp}` });
  await expect(row).toBeVisible();
  expect(res.status()).toBe(400);
  // A loop saved before the check still lists.
  sql("UPDATE cms_media_collection SET parent_id = ? WHERE id = ?", child, outer);
  await page.reload();
  await expect(row).toBeVisible();
  sql("UPDATE cms_media_collection SET parent_id = NULL WHERE id = ?", outer);
});
