import { test, expect } from "@playwright/test";
import { execFileSync, spawn, type ChildProcess } from "node:child_process";
import { existsSync, mkdirSync, openSync, readFileSync, rmSync } from "node:fs";
import { resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";

// A server of its own, started the way a live site is: `RUSTANGO_ENV=prod`,
// with one site on a hostname and one under a path of the main domain.
const PORT = Number(process.env.E2E_PORT || 8210) + 1;
const STATE = resolve(".state/prod");
const LOG = resolve(STATE, "server.log");
const BIN = ["../target/debug/examples/cms_demo.exe", "../target/debug/examples/cms_demo"].map((p) => resolve(p)).find(existsSync)!;
const db = (name: string) => `sqlite:${STATE.replaceAll("\\", "/")}/${name}.db?mode=rwc`;
const ACME = `http://localhost:${PORT}/acme`;
const env = {
  ...process.env,
  RUSTANGO_ENV: "prod",
  DATABASE_URL: db("registry"),
  RUSTANGO_BIND: `127.0.0.1:${PORT}`,
  RUSTANGO_APEX_DOMAIN: "localhost",
  RCMS_SECRET_KEY: "e2e-preview-signing-key-not-a-secret",
  RUSTANGO_SESSION_SECRET: Buffer.alloc(32, 7).toString("base64"),
  RUSTANGO_SECRET_KEY: "e2e-sealing-key-of-32-characters-or-more",
  RUST_LOG: "warn",
};
let server: ChildProcess | undefined;

test.describe.configure({ mode: "serial" });

test.beforeAll(async ({ request }) => {
  test.setTimeout(120_000);
  rmSync(STATE, { recursive: true, force: true });
  mkdirSync(STATE, { recursive: true });
  const manage = (...args: string[]) => execFileSync(BIN, args, { cwd: STATE, env, stdio: "pipe" });
  manage("dbmigrate", "apply");
  manage("create-tenant", "shop", "--mode", "database", "--database-url", db("shop"), "--host-pattern", "shop.localhost");
  manage("create-tenant", "acme", "--mode", "database", "--database-url", db("acme"), "--path-prefix", "/acme");
  manage("create-user", "acme", "admin", "--password", "TestPw123!long", "--superuser");
  const log = openSync(LOG, "w");
  server = spawn(BIN, ["runserver"], { cwd: STATE, env, stdio: ["ignore", log, log] });
  await expect
    .poll(
      async () => {
        if (server!.exitCode !== null) throw new Error(`the server stopped:\n${readFileSync(LOG, "utf8")}`);
        return request.get(`http://shop.localhost:${PORT}/login`).then((r) => r.status(), () => 0);
      },
      { timeout: 60_000 },
    )
    .toBe(200);
});

test.afterAll(() => {
  server?.kill();
});

test("a production server starts and counts failed sign-ins for every server", async ({ browser }) => {
  const counted = () => {
    const registry = new DatabaseSync(resolve(STATE, "registry.db"));
    try {
      return Number(registry.prepare("SELECT COUNT(*) AS n FROM rustango_cache").get()!.n);
    } finally {
      registry.close();
    }
  };
  const before = counted();
  const context = await browser.newContext({ storageState: { cookies: [], origins: [] } });
  const page = await context.newPage();
  await page.goto(`http://shop.localhost:${PORT}/login`);
  await page.locator('input[name="username"]').fill("nobody");
  await page.locator('input[type="password"]').fill("wrong");
  await page.locator('button[type="submit"]').click();
  await page.waitForLoadState("load");
  expect(counted()).toBeGreaterThan(before);
  await context.close();
});

test("a site under a path keeps its visitors under that path", async ({ browser }) => {
  const context = await browser.newContext({ storageState: { cookies: [], origins: [] } });
  const page = await context.newPage();
  await page.goto(`${ACME}/cms-admin/pages`);
  await expect(page).toHaveURL(`${ACME}/login?next=%2Facme%2Fcms-admin%2Fpages`);
  await page.locator('input[name="username"]').fill("admin");
  await page.locator('input[type="password"]').fill("TestPw123!long");
  await page.locator('button[type="submit"]').click();
  await expect(page).toHaveURL(`${ACME}/cms-admin/pages`);
  // The stylesheet and the links of the page stay with this site.
  const links = await page.locator("a[href^='/'], link[href^='/'], form[action^='/']").evaluateAll((all) =>
    all.map((e) => e.getAttribute("href") ?? e.getAttribute("action")!),
  );
  expect(links.length).toBeGreaterThan(10);
  expect(links.filter((l) => !l.startsWith("/acme"))).toEqual([]);
  await context.close();
});

test("a page password works under the path, with a secure cookie", async ({ browser }) => {
  const own = new DatabaseSync(resolve(STATE, "acme.db"));
  const type = String(own.prepare("SELECT id FROM cms_page_type WHERE type_name = 'SectionedPage'").get()!.id);
  const anonymous = { storageState: { cookies: [], origins: [] } };
  const editor = await browser.newContext(anonymous);
  const page = await editor.newPage();
  await page.goto(`${ACME}/login?next=%2Facme%2Fcms-admin%2Fpages`);
  await page.locator('input[name="username"]').fill("admin");
  await page.locator('input[type="password"]').fill("TestPw123!long");
  await page.locator('button[type="submit"]').click();
  await page.waitForURL(`${ACME}/cms-admin/pages`);
  // From the page itself: only a browser sends secure cookies to localhost.
  const post = (path: string, form: Record<string, string>) =>
    page.evaluate(
      async ({ path, form }) => {
        const _csrf = document.querySelector<HTMLInputElement>('input[name="_csrf"]')!.value;
        return (await fetch(path, { method: "POST", body: new URLSearchParams({ _csrf, ...form }) })).status;
      },
      { path, form },
    );
  expect(
    await post("/acme/cms-admin/pages/new", { page_type_id: type, title: "Vault", slug: "vault", status: "published", _action: "save" }),
  ).toBe(200);
  const id = own.prepare("SELECT id FROM cms_page WHERE slug = 'vault'").get()!.id;
  own.close();
  expect(await post(`/acme/cms-admin/pages/${id}/privacy`, { kind: "password", password: "Open-sesame-1" })).toBe(200);
  // Changing the language comes back to the screen it was changed on.
  const back = await page.evaluate(async () => {
    const _csrf = document.querySelector<HTMLInputElement>('input[name="_csrf"]')!.value;
    return (await fetch("/acme/cms-admin/set-language", { method: "POST", body: new URLSearchParams({ _csrf, lang: "fr" }) })).url;
  });
  expect(back).toBe(`${ACME}/cms-admin/pages`);
  await editor.close();

  const context = await browser.newContext(anonymous);
  const visitor = await context.newPage();
  // A sign-in form carries the site's own address: the path is added once.
  await visitor.goto(`${ACME}/members/login?next=%2Facme%2Fvault`);
  await expect(visitor.locator('input[name="next"]').first()).toHaveValue("/vault");
  await visitor.goto(`${ACME}/vault`);
  await visitor.locator("#vp-password").fill("Open-sesame-1");
  await visitor.getByRole("button").click();
  await expect(visitor).toHaveURL(`${ACME}/vault`);
  await expect(visitor.getByRole("heading", { name: "Vault" })).toBeVisible();
  const grant = (await context.cookies()).filter((c) => c.name.includes(String(id)));
  expect(grant.map((c) => c.secure)).toEqual([true]);
  await context.close();
});

test("no client can name the site it wants", async ({ request }) => {
  const res = await request.get(`http://shop.localhost:${PORT}/cms-admin/pages`, {
    headers: { "x-rcms-path-tenant": "acme", "x-rcms-path-prefix": "/evil" },
    maxRedirects: 0,
  });
  expect(res.headers()["location"]).toBe("/login?next=%2Fcms-admin%2Fpages");
});
