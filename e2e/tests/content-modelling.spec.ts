import { test, expect, type APIResponse, type Browser, type Page } from "@playwright/test";
import { DatabaseSync } from "node:sqlite";
import { crc32 } from "node:zlib";

// Library, categories, page types and components, templates, site theme and
// site settings: nothing is lost by an edit, a delete works or says why
// not, and each screen asks for the right it names.
const DB = process.env.E2E_DB ?? ".state/demo.db";
const PLAIN = "rcms_admin/schema_page.html";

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
const token = async (page: Page) =>
  (await page.context().cookies()).find((c) => c.name === "rustango_csrf")?.value ?? "";
const post = async (page: Page, url: string, form: Record<string, string> = {}) =>
  page.request.post(url, { form: { _csrf: await token(page), ...form }, maxRedirects: 0 });
const went = (res: APIResponse) => expect([302, 303], `${res.url()} answered ${res.status()}`).toContain(res.status());

async function sendFile(page: Page, url: string, field: string, name: string, buffer: Buffer) {
  return page.request.post(url, {
    headers: { "X-CSRF-Token": await token(page) },
    multipart: { [field]: { name, mimeType: "application/octet-stream", buffer } },
    maxRedirects: 0,
  });
}

const field = (key: string, extra = {}) => ({ kind: "field", id: `n_${key}`, key, label: key, widget: "text", ...extra });

/** A page type made in the admin, with `nodes` published. */
async function newType(page: Page, name: string, nodes?: object[]) {
  const res = await post(page, "/cms-admin/page-types/new", { verbose_name: name });
  went(res);
  const id = Number(res.headers()["location"].match(/page-types\/(\d+)/)![1]);
  if (nodes) await publish(page, id, nodes);
  return id;
}
async function publish(page: Page, type: number, nodes: object[]) {
  const res = await post(page, `/cms-admin/page-types/${type}/build/publish`, { schema: JSON.stringify({ nodes }) });
  went(res);
  const live = sql("SELECT document FROM cms_page_type_schema WHERE page_type_id = ? AND status = 'published'", type);
  expect(JSON.parse(live[0].document).nodes, "published").toHaveLength(nodes.length);
}
async function newPage(page: Page, type: number, slug: string, fields: Record<string, string> = {}) {
  const res = await post(page, "/cms-admin/pages/new", {
    page_type_id: `${type}`, title: slug, slug, status: "published", robots_index: "on", _action: "save", ...fields,
  });
  went(res);
  return sql("SELECT id FROM cms_page WHERE slug = ?", slug)[0].id as number;
}
async function dropPage(page: Page, id: number, type: number) {
  went(await post(page, `/cms-admin/pages/${id}/delete`));
  went(await post(page, `/cms-admin/page-types/${type}/delete`));
}

async function asRole(admin: Page, browser: Browser, baseURL: string | undefined, role: string) {
  const username = `${role.toLowerCase()}${uid()}`;
  const account = { username, email: `${username}@example.test`, active: "on" };
  await post(admin, "/cms-admin/users/new", { ...account, password: "Role-pass-12345" });
  const id = sql("SELECT id FROM rustango_users WHERE username = ?", username)[0].id;
  const roleId = sql("SELECT id FROM rustango_roles WHERE name = ?", role)[0].id;
  await post(admin, `/cms-admin/users/${id}/edit`, { ...account, role_id: `${roleId}` });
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
  await page.goto("/cms-admin/dashboard");
});

test.describe("rights", () => {
  test("a Viewer reads categories but can't change them", async ({ page, browser, baseURL }) => {
    const slug = `cat-${uid()}`;
    const base = "/cms-admin/taxonomies/category/categories";
    went(await post(page, `${base}/new`, { name: slug }));
    const id = sql("SELECT id FROM cms_category WHERE slug = ?", slug)[0].id;

    const viewer = await asRole(page, browser, baseURL, "Viewer");
    expect((await viewer.request.get("/cms-admin/taxonomies/category")).url()).toContain("/taxonomies/category");
    expect((await post(viewer, `${base}/new`, { name: `v-${slug}` })).status()).toBe(403);
    expect((await post(viewer, `${base}/${id}/edit`, { name: "Hacked", slug })).status()).toBe(403);
    expect((await post(viewer, `${base}/${id}/delete`)).status()).toBe(403);
    expect(sql("SELECT name FROM cms_category WHERE slug LIKE ?", `%${slug}`)).toEqual([{ name: slug }]);
    await viewer.context().close();

    const editor = await asRole(page, browser, baseURL, "Editor");
    went(await post(editor, `${base}/${id}/edit`, { name: "Renamed", slug }));
    expect(sql("SELECT name FROM cms_category WHERE id = ?", id)[0].name).toBe("Renamed");
    await editor.context().close();
    went(await post(page, `${base}/${id}/delete`));
  });

  test("an Administrator can delete a site setting", async ({ page, browser, baseURL }) => {
    const scope = `r6_${uid()}`;
    went(await post(page, `/cms-admin/site-settings/${scope}/edit`, { value_json: "{}" }));
    const admin = await asRole(page, browser, baseURL, "Administrator");
    went(await post(admin, `/cms-admin/site-settings/${scope}/delete`));
    expect(sql("SELECT id FROM cms_site_setting WHERE scope = ?", scope)).toEqual([]);
    await admin.context().close();
  });
});

test.describe("categories", () => {
  test("a refused move changes nothing, and a move can't make two of one slug", async ({ page }) => {
    const u = uid();
    const base = "/cms-admin/taxonomies/category/categories";
    const make = async (name: string, parent = "") => {
      const res = await post(page, `${base}/new`, { name, parent_id: parent });
      went(res);
      return res.headers()["location"].match(/categories\/(\d+)/)![1];
    };
    const a = await make(`A ${u}`);
    const b = await make(`B ${u}`);
    const inA = await make(`News ${u}`, a);
    const inB = await make(`News ${u}`, b);
    const row = (id: string) => sql("SELECT name, slug, parent_id FROM cms_category WHERE id = ?", Number(id))[0];

    await post(page, `${base}/${inB}/edit`, { name: "Changed", slug: `news-${u}`, parent_id: a });
    expect(row(inB)).toEqual({ name: `News ${u}`, slug: `news-${u}`, parent_id: Number(b) });
    await post(page, `${base}/${b}/edit`, { name: "Changed", slug: `b-${u}`, parent_id: b });
    expect(row(b).name).toBe(`B ${u}`);
    // With another slug in the same save, it goes.
    await post(page, `${base}/${inB}/edit`, { name: "Moved", slug: `news-b-${u}`, parent_id: a });
    expect(row(inB)).toEqual({ name: "Moved", slug: `news-b-${u}`, parent_id: Number(a) });
    for (const id of [inA, inB, a, b]) went(await post(page, `${base}/${id}/delete`));
  });
});

test.describe("library", () => {
  const create = (page: Page, slug: string, extra = {}) =>
    post(page, "/cms-admin/library/new", { type_name: "Note", slug, title: slug, body_markdown: "Hello", ...extra });
  const idOf = (slug: string) => sql("SELECT id FROM cms_snippet WHERE slug = ?", slug)[0]?.id;

  test("a taken slug, an empty title and a too long one are refused with a reason", async ({ page }) => {
    const u = uid();
    went(await create(page, `one-${u}`));
    went(await create(page, `two-${u}`));
    const taken = await create(page, `one-${u}`);
    expect(taken.status()).toBe(400);
    expect(await taken.text()).toContain(`one-${u}`);
    const edit = `/cms-admin/library/${idOf(`two-${u}`)}/edit`;
    expect((await post(page, edit, { slug: `one-${u}`, title: "Two" })).status()).toBe(400);
    expect((await post(page, edit, { slug: `two-${u}`, title: "  " })).status()).toBe(400);
    expect((await post(page, edit, { slug: `two-${u}`, title: "x".repeat(250) })).status()).toBe(400);
    expect(sql("SELECT title FROM cms_snippet WHERE slug = ?", `two-${u}`)[0].title).toBe(`two-${u}`);
    for (const s of ["one", "two"]) went(await post(page, `/cms-admin/library/${idOf(`${s}-${u}`)}/delete`));
  });

  test("a translated snippet can be deleted", async ({ page }) => {
    const code = "tlh";
    went(await post(page, "/cms-admin/locales/new", { code, name: "Test language", active: "on" }));
    const slug = `tr-${uid()}`;
    went(await create(page, slug));
    const id = idOf(slug);
    went(await post(page, `/cms-admin/library/${id}/translate?locale=${code}`, { tr__title: "Titre" }));
    went(await post(page, `/cms-admin/library/${id}/delete`));
    expect(idOf(slug)).toBeUndefined();
    expect(sql("SELECT id FROM cms_snippet_translation WHERE snippet_id = ?", id)).toEqual([]);
    const locale = sql("SELECT id FROM cms_locale WHERE code = ?", code)[0].id;
    await post(page, `/cms-admin/locales/${locale}/delete`);
  });

  test("a form reverts though its old slug is taken by now", async ({ page }) => {
    const u = uid();
    went(await create(page, `old-${u}`, { type_name: "form" }));
    const form = idOf(`old-${u}`);
    const schema = JSON.stringify({ steps: [{ title: "", fields: [{ key: "name", label: "Name", type: "text" }] }] });
    went(await post(page, `/cms-admin/forms/${form}/publish`, { schema }));
    went(await post(page, `/cms-admin/library/${form}/edit`, { slug: `new-${u}`, title: "Renamed" }));
    went(await create(page, `old-${u}`));
    went(await post(page, `/cms-admin/library/${form}/revert/1`));
    expect(sql("SELECT slug, title FROM cms_snippet WHERE id = ?", form)).toEqual([
      { slug: `new-${u}`, title: `old-${u}` },
    ]);
    for (const id of [form, idOf(`old-${u}`)]) went(await post(page, `/cms-admin/library/${id}/delete`));
  });

  test("a CSV saved by Excel, with a byte order mark, imports", async ({ page }) => {
    const slug = `bom-${uid()}`;
    const csv = Buffer.from(`\ufeffslug,title,body\n${slug},From Excel,Text\n`);
    went(await sendFile(page, "/cms-admin/library/Note/import", "file", "a.csv", csv));
    expect(sql("SELECT title FROM cms_snippet WHERE slug = ?", slug)).toEqual([{ title: "From Excel" }]);
    went(await post(page, `/cms-admin/library/${idOf(slug)}/delete`));
  });

  test("a slug can't run script in the delete question", async ({ page }) => {
    const u = uid();
    const slug = `x'+(window.__ran=1)+'${u}`;
    went(await create(page, slug));
    const id = idOf(slug);
    let asked = "";
    page.on("dialog", (d) => {
      asked = d.message();
      void d.dismiss();
    });
    await page.goto("/cms-admin/library?type=Note");
    await page.locator(`form[action="/cms-admin/library/${id}/delete"] button`).click();
    expect(await page.evaluate(() => (window as any).__ran)).toBeUndefined();
    expect(asked).toContain(slug);
    expect(idOf(slug), "dismissed: still there").toBe(id);
    went(await post(page, `/cms-admin/library/${id}/delete`));
  });
});

test.describe("page types", () => {
  test("a type with a draft can be deleted, after asking", async ({ page }) => {
    const id = await newType(page, `Draft ${uid()}`);
    await page.goto(`/cms-admin/page-types/${id}/build`);
    const button = page.locator(`form[action$="/page-types/${id}/delete"] button`);
    let asked = 0;
    page.once("dialog", (d) => {
      asked++;
      void d.dismiss();
    });
    await button.click();
    await page.waitForTimeout(300);
    expect(asked).toBe(1);
    expect(sql("SELECT id FROM cms_page_type WHERE id = ?", id)).toHaveLength(1);
    page.once("dialog", (d) => void d.accept());
    await button.click();
    await page.waitForURL(/\/cms-admin\/page-types$/);
    expect(sql("SELECT id FROM cms_page_type WHERE id = ?", id)).toEqual([]);
    expect(sql("SELECT id FROM cms_page_type_schema WHERE page_type_id = ?", id)).toEqual([]);
  });

  test("a new label keeps the field's key, and its content", async ({ page }) => {
    const u = uid();
    const type = await newType(page, `Relabel ${u}`, [
      field("price"),
      { kind: "group", id: "g", key: "hero", label: "Hero", children: [field("intro")] },
    ]);
    const id = await newPage(page, type, `relabel-${u}`, { pb__price: "42 euro", pb__hero__intro: "Welcome" });
    await page.goto(`/cms-admin/page-types/${type}/build`);
    for (const [node, label] of [["n_price", "Cost"], ["g", "Banner"], ["n_intro", "Lead"]]) {
      await page.locator(`[data-node-id="${node}"] .ptb-node-head button`).first().click();
      await page.locator("#ptb-inspector input[type=text]").first().fill(label);
    }
    const nodes = JSON.parse(await page.locator("#ptb-schema").inputValue()).nodes;
    expect(nodes.map((n: any) => [n.key, n.label])).toEqual([["price", "Cost"], ["hero", "Banner"]]);
    await publish(page, type, nodes);
    const live = await (await page.request.get(`/relabel-${u}`)).text();
    expect(live).toContain("42 euro");
    expect(live).toContain("Welcome");
    await dropPage(page, id, type);
  });

  test("a field added again gets its content back", async ({ page }) => {
    const u = uid();
    const type = await newType(page, `Again ${u}`, [field("price"), field("size")]);
    const id = await newPage(page, type, `again-${u}`, { pb__price: "42 euro", pb__size: "L" });
    await publish(page, type, [field("size")]);
    went(
      await post(page, `/cms-admin/pages/${id}/edit`, {
        page_type_id: `${type}`, title: "Again", slug: `again-${u}`, status: "published", robots_index: "on",
        _action: "continue", pb__size: "XL",
      }),
    );
    await publish(page, type, [field("price"), field("size")]);
    await page.goto(`/cms-admin/pages/${id}/edit`);
    await expect(page.locator('[name="pb__price"]')).toHaveValue("42 euro");
    const live = await (await page.request.get(`/again-${u}`)).text();
    expect(live).toContain("42 euro");
    expect(live).toContain("XL");
    await dropPage(page, id, type);
  });

  test("two flexible zones keep their own groups", async ({ page }) => {
    const type = await newType(page, `Zones ${uid()}`);
    await page.goto(`/cms-admin/page-types/${type}/build`);
    for (const zone of [0, 1]) {
      await page.locator('#ptb-canvas > .ptb-palette button[data-t="Flexible zone"]').click();
      await page.locator("#ptb-canvas > .ptb-node").nth(zone).getByRole("button", { name: /Zone group/ }).click();
    }
    const nodes = JSON.parse(await page.locator("#ptb-schema").inputValue()).nodes;
    const keys = nodes.map((n: any) => n.groups[0].key);
    expect(new Set(keys).size, `keys ${keys}`).toBe(2);

    // A document that still clashes is not published over the live one.
    const zone = (key: string, f: string) => ({
      kind: "flex", id: key, key, label: key, allowed: ["group1"], groups: [{ key: "group1", label: "G", children: [field(f)] }],
    });
    const res = await post(page, `/cms-admin/page-types/${type}/build/publish`, {
      schema: JSON.stringify({ nodes: [zone("left", "alpha"), zone("right", "beta")] }),
    });
    went(res);
    await page.goto(`/cms-admin/page-types/${type}/build`);
    await expect(page.locator("body")).toContainText("both define group");
    expect(sql("SELECT id FROM cms_page_type_schema WHERE page_type_id = ? AND status = 'published'", type)).toEqual([]);
    went(await post(page, `/cms-admin/page-types/${type}/delete`));
  });
});

test.describe("templates", () => {
  const save = (page: Page, name: string, body: string) => post(page, "/cms-admin/templates/edit", { name, body });
  const drop = (page: Page, name: string) => post(page, "/cms-admin/templates/delete", { name });
  const names = async (page: Page) => (await page.request.get("/cms-admin/templates")).text();

  test("a saved template can be assigned and shows at once", async ({ page }) => {
    const u = uid();
    const type = await newType(page, `Tpl ${u}`, [field("x")]);
    const id = await newPage(page, type, `tpl-${u}`);
    went(await save(page, `r6_other_${u}.html`, "other"));
    await page.request.get(`/tpl-${u}`); // builds the site's cached templates
    went(await save(page, `r6_${u}.html`, "FIRST"));
    went(await post(page, `/cms-admin/page-types/${type}/template`, { template: `r6_${u}.html` }));
    expect(await (await page.request.get(`/tpl-${u}`)).text()).toContain("FIRST");
    went(await save(page, `r6_${u}.html`, "SECOND"));
    expect(await (await page.request.get(`/tpl-${u}`)).text()).toContain("SECOND");
    await post(page, `/cms-admin/page-types/${type}/template`, { template: PLAIN });
    await dropPage(page, id, type);
    await drop(page, `r6_${u}.html`);
    await drop(page, `r6_other_${u}.html`);
  });

  test("a template others extend can't be removed; a bad name says so", async ({ page }) => {
    const u = uid();
    went(await save(page, `r6_base_${u}.html`, "BASE {% block c %}{% endblock %}"));
    went(await save(page, `r6_child_${u}.html`, `{% extends "r6_base_${u}.html" %}{% block c %}CHILD{% endblock %}`));
    await drop(page, `r6_base_${u}.html`);
    await page.goto("/cms-admin/templates");
    await expect(page.locator("body")).toContainText(`Cannot remove r6_base_${u}.html`);
    expect(await names(page)).toContain(`r6_base_${u}.html`);
    await drop(page, `r6_child_${u}.html`);
    await drop(page, `r6_base_${u}.html`);
    expect(await names(page)).not.toContain(`r6_base_${u}.html`);

    await page.goto("/cms-admin/templates");
    await page.locator('main input[name="name"]').fill("hero");
    await page.getByRole("button", { name: "New template" }).click();
    await expect(page.locator("body")).toContainText("“hero” is not a template name");
  });
});

/** An uncompressed zip. */
function zip(files: Record<string, string>): Buffer {
  const local: Buffer[] = [];
  const central: Buffer[] = [];
  let at = 0;
  for (const [name, text] of Object.entries(files)) {
    const body = Buffer.from(text);
    const shared = Buffer.alloc(26);
    shared.writeUInt16LE(20, 0);
    shared.writeUInt32LE(crc32(body), 10);
    shared.writeUInt32LE(body.length, 14);
    shared.writeUInt32LE(body.length, 18);
    shared.writeUInt16LE(name.length, 22);
    const end = Buffer.alloc(14);
    end.writeUInt32LE(at, 10);
    local.push(Buffer.from("PK\x03\x04"), shared, Buffer.from(name), body);
    central.push(Buffer.from("PK\x01\x02"), Buffer.from([20, 0]), shared, end, Buffer.from(name));
    at += 30 + name.length + body.length;
  }
  const dir = Buffer.concat(central);
  const tail = Buffer.alloc(18);
  const count = Object.keys(files).length;
  tail.writeUInt16LE(count, 4);
  tail.writeUInt16LE(count, 6);
  tail.writeUInt32LE(dir.length, 8);
  tail.writeUInt32LE(at, 12);
  return Buffer.concat([...local, dir, Buffer.from("PK\x05\x06"), tail]);
}

test("the previous look comes back whole, and a broken package doesn't replace it", async ({ page }) => {
  const u = uid();
  const name = `look_${u}`;
  const component = `cta_${u}`;
  went(
    await post(page, "/cms-admin/components/new", {
      slug: component, label: "CTA", schema: JSON.stringify({ nodes: [field("text")] }),
    }),
  );
  const type = await newType(page, name, [{ kind: "component", id: "c", ref: component }]);
  const typeName = sql("SELECT type_name FROM cms_page_type WHERE id = ?", type)[0].type_name;
  const id = await newPage(page, type, `look-${u}`);
  const themeBefore = sql("SELECT id FROM cms_theme WHERE is_default = 1")[0].id;
  const pack = (template: string) =>
    zip({
      "theme.json": JSON.stringify({
        name: "Pack",
        theme: { base: "paper", slug: `pack-${u}`, name: "Pack", tokens: {} },
        page_types: [
          {
            type_name: typeName, verbose_name: name, template: `pack_${u}.html`, parents: [], children: [],
            // The site has this component, so the package may use it.
            schema: { nodes: [{ kind: "component", ref: component }] },
          },
        ],
      }),
      [`templates/pack_${u}.html`]: template,
    });
  const install = async (template: string) => {
    const up = await sendFile(page, "/cms-admin/site-theme/upload", "package", "t.zip", pack(template));
    went(up);
    return post(page, "/cms-admin/site-theme/install", { token: up.headers()["location"].split("token=")[1] });
  };
  const live = async () => {
    const res = await page.request.get(`/look-${u}`);
    return { status: res.status(), packed: (await res.text()).includes("PACKED") };
  };

  went(await install("PACKED {{ page.title }}"));
  expect(await live()).toEqual({ status: 200, packed: true });
  expect((await install("PACKED {% if %}")).status()).toBe(400);

  went(await post(page, "/cms-admin/site-theme/restore"));
  expect(await live()).toEqual({ status: 200, packed: false });
  expect(sql("SELECT id FROM cms_theme WHERE is_default = 1")[0].id).toBe(themeBefore);
  // Once more swaps forward, and back again.
  went(await post(page, "/cms-admin/site-theme/restore"));
  expect(await live()).toEqual({ status: 200, packed: true });
  went(await post(page, "/cms-admin/site-theme/restore"));
  expect(await live()).toEqual({ status: 200, packed: false });
  expect(await (await page.request.get("/cms-admin/site-settings")).text()).not.toContain("starter_previous");

  await dropPage(page, id, type);
  const row = sql("SELECT id FROM cms_component WHERE slug = ?", component)[0].id;
  went(await post(page, `/cms-admin/components/${row}/delete`));
  went(await post(page, "/cms-admin/site-settings/starter/delete"));
});
