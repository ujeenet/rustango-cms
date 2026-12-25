import { test, expect, type Browser, type Page } from "@playwright/test";
import { DatabaseSync } from "node:sqlite";

// Users, roles, sign-up, sign-in and the security log. Every account and
// role made here starts with `aa-` and is removed at the end.
const DB = process.env.E2E_DB ?? ".state/demo.db";
const PASSWORD = "Accounts-pass-123";

function sql(query: string, ...args: (string | number | null)[]) {
  const db = new DatabaseSync(DB);
  try {
    db.exec("PRAGMA busy_timeout = 5000");
    return db.prepare(query).all(...args) as Record<string, any>[];
  } finally {
    db.close();
  }
}
const uid = () => `aa-${Date.now()}${Math.floor(Math.random() * 1000)}`;
const userRow = (name: string) => sql("SELECT * FROM rustango_users WHERE username = ?", name)[0];
const roleRow = (name: string) => sql("SELECT * FROM rustango_roles WHERE name = ?", name)[0];

type Form = Record<string, string> | [string, string][];

/** Post a form without following the redirect. */
async function post(page: Page, url: string, form: Form = {}) {
  const csrf = (await page.context().cookies()).find((c) => c.name === "rustango_csrf")?.value ?? "";
  const body = new URLSearchParams(form as Record<string, string>);
  body.set("_csrf", csrf);
  return page.request.post(url, {
    headers: { "content-type": "application/x-www-form-urlencoded" },
    data: body.toString(),
    maxRedirects: 0,
  });
}
/** Post an admin form and land where the browser would, on its message. */
async function submit(page: Page, url: string, form: Form = {}) {
  const res = await post(page, url, form);
  expect([302, 303], `${url}: ${res.status()} ${await res.text()}`).toContain(res.status());
  await page.goto(res.headers()["location"]);
}

async function createUser(admin: Page, fields: [string, string][] = [], name = uid()) {
  await submit(admin, "/cms-admin/users/new", [["username", name], ["password", PASSWORD], ["active", "on"], ...fields]);
  return { name, id: Number(userRow(name).id) };
}
async function createRole(admin: Page, form: Record<string, string> = {}, name = uid()) {
  await submit(admin, "/cms-admin/roles/new", { name, ...form });
  return { name, id: Number(roleRow(name).id) };
}
/** A browser window of its own, signed out. */
async function visitor(browser: Browser, baseURL?: string) {
  const context = await browser.newContext({ baseURL, storageState: { cookies: [], origins: [] } });
  return context.newPage();
}
async function signIn(page: Page, username: string, password = PASSWORD) {
  await page.goto("/login");
  await page.locator('input[name="username"]').fill(username);
  await page.locator('input[type="password"]').fill(password);
  await page.locator('button[type="submit"]').click();
  await page.waitForLoadState("networkidle");
}
async function memberSignIn(page: Page, identifier: string, password = PASSWORD) {
  await page.goto("/members/login");
  return post(page, "/members/login", { identifier, password, next: "/robots.txt" });
}
async function signUp(page: Page, email: string) {
  await page.goto("/members/signup");
  const res = await post(page, "/members/signup", { email, password: PASSWORD, password_confirm: PASSWORD, next: "/robots.txt" });
  return res.headers()["location"];
}

test.beforeEach(async ({ page }) => {
  await page.goto("/cms-admin/users");
});

test.afterAll(() => {
  sql("DELETE FROM rustango_user_roles WHERE user_id IN (SELECT id FROM rustango_users WHERE username LIKE 'aa-%')");
  sql("DELETE FROM rustango_agents WHERE user_id IN (SELECT id FROM rustango_users WHERE username LIKE 'aa-%')");
  sql("DELETE FROM rustango_users WHERE username LIKE 'aa-%'");
  sql("DELETE FROM rustango_role_permissions WHERE role_id IN (SELECT id FROM rustango_roles WHERE name LIKE 'aa-%')");
  sql("DELETE FROM rustango_roles WHERE name LIKE 'aa-%'");
});

test("the security log opens once it has more than one page of events", async ({ page }) => {
  for (let i = 0; i < 30; i++) {
    sql(`INSERT INTO cms_security_event (event, source, username, created_at) VALUES ('login', 'api', 'aa-log', ?)`, new Date().toISOString().replace("Z", "+00:00"));
  }
  try {
    const res = await page.goto("/cms-admin/security-log?username=aa-log&per_page=25");
    expect(res!.status()).toBe(200);
    await expect(page.locator("tbody tr")).toHaveCount(25);
    // The next page keeps the filter.
    await page.locator('.rcms-pagination a[href*="&page=2"], .rcms-pagination a[href*="?page=2"]').first().click();
    await expect(page.locator("tbody tr")).toHaveCount(5);
    expect(page.url()).toContain("username=aa-log");
  } finally {
    sql("DELETE FROM cms_security_event WHERE username = 'aa-log'");
  }
});

test("an Editor who can't publish can make a page private, but not open it", async ({ page, browser, baseURL }) => {
  const type = String(sql("SELECT id FROM cms_page_type WHERE type_name = 'SectionedPage'")[0].id);
  const make = async (parent?: number) => {
    const slug = uid();
    await submit(page, "/cms-admin/pages/new", { page_type_id: type, title: slug, slug, status: "published", _action: "save", ...(parent ? { parent_id: String(parent) } : {}) });
    return Number(sql("SELECT id FROM cms_page WHERE slug = ?", slug)[0].id);
  };
  const top = await make();
  const under = await make(top);
  const rule = (id: number) => sql("SELECT kind FROM cms_page_view_restriction WHERE page_id = ?", id)[0]?.kind;
  const parentOf = (id: number) => sql("SELECT parent_id FROM cms_page WHERE id = ?", id)[0].parent_id;
  const role = await createRole(page, { "perm[cms_admin][access]": "1", "perm[pages][view]": "1", "perm[pages][edit]": "1" });
  const user = await createUser(page, [["role_id", String(role.id)]]);
  const own = await visitor(browser, baseURL);
  try {
    await signIn(own, user.name);
    await submit(own, `/cms-admin/pages/${top}/privacy`, { kind: "login" });
    expect(rule(top)).toBe("login");
    for (const form of [{ kind: "none" }, { kind: "password", password: "Open-sesame-1" }] as Record<string, string>[]) {
      await submit(own, `/cms-admin/pages/${top}/privacy`, form);
      await expect(own.getByText("Only people who can publish it can change who sees it.").first()).toBeAttached();
      expect(rule(top)).toBe("login");
    }
    await expect(own.locator("#privacy-kind")).toBeDisabled();
    // Nor by moving a page out from under the private one.
    await submit(own, `/cms-admin/pages/${under}/move`, { new_parent: "0" });
    await expect(own.getByText("more people could see it there").first()).toBeVisible();
    await submit(own, "/cms-admin/pages/bulk", { action: "move", ids: String(under), new_parent: "0" });
    await expect(own.getByText("more people could see it there").first()).toBeVisible();
    expect(parentOf(under)).toBe(top);
    // Someone who can publish may do both.
    await submit(page, `/cms-admin/pages/${under}/move`, { new_parent: "0" });
    expect(parentOf(under)).toBeNull();
    await submit(page, `/cms-admin/pages/${top}/privacy`, { kind: "none" });
    expect(rule(top)).toBeUndefined();
  } finally {
    await submit(page, `/cms-admin/pages/${under}/delete`);
    await submit(page, `/cms-admin/pages/${top}/delete`);
    await own.context().close();
  }
});

test.describe("roles", () => {
  test("deleting a role takes its page and folder permissions with it", async ({ page }) => {
    const slug = uid();
    const type = String(sql("SELECT id FROM cms_page_type WHERE type_name = 'SectionedPage'")[0].id);
    await submit(page, "/cms-admin/pages/new", { page_type_id: type, title: slug, slug, status: "draft", _action: "save" });
    const target = Number(sql("SELECT id FROM cms_page WHERE slug = ?", slug)[0].id);
    try {
      const role = await createRole(page);
      const user = await createUser(page, [["role_id", String(role.id)]]);
      const csrf = (await page.context().cookies()).find((c) => c.name === "rustango_csrf")!.value;
      const grant = await page.request.post(`/cms-admin/pages/${target}/permissions`, {
        headers: { "x-csrf-token": csrf },
        data: { grants: [{ role_id: role.id, action: "edit" }] },
      });
      expect(grant.status()).toBe(204);
      await submit(page, `/cms-admin/roles/${role.id}/delete`);
      expect(roleRow(role.name)).toBeUndefined();
      expect(sql("SELECT id FROM cms_page_permission WHERE role_id = ?", role.id)).toEqual([]);
      expect(sql("SELECT id FROM rustango_user_roles WHERE user_id = ?", user.id)).toEqual([]);
    } finally {
      sql("DELETE FROM cms_page_permission WHERE page_id = ?", target);
      await submit(page, `/cms-admin/pages/${target}/delete`);
    }
  });

  test("a role a workflow step needs is kept whole", async ({ page }) => {
    const role = await createRole(page, { "perm[pages][view]": "1" });
    const user = await createUser(page, [["role_id", String(role.id)]]);
    const name = uid();
    await submit(page, "/cms-admin/workflows/new", { name, active: "on" });
    const workflow = Number(sql("SELECT id FROM cms_workflow WHERE name = ?", name)[0].id);
    try {
      await submit(page, `/cms-admin/workflows/${workflow}/tasks/add`, { name: "Check", role_id: String(role.id), kind: "group_approval" });
      await submit(page, `/cms-admin/roles/${role.id}/delete`);
      await expect(page.getByText(`the workflow “${name}” uses it`)).toBeVisible();
      expect(sql("SELECT user_id FROM rustango_user_roles WHERE role_id = ?", role.id)).toEqual([{ user_id: user.id }]);
      expect(sql("SELECT codename FROM rustango_role_permissions WHERE role_id = ?", role.id)).toHaveLength(1);
    } finally {
      await submit(page, `/cms-admin/workflows/${workflow}/delete`);
    }
    await submit(page, `/cms-admin/roles/${role.id}/delete`);
    expect(roleRow(role.name)).toBeUndefined();
  });

  test("a role name that is taken is refused with a message", async ({ page }) => {
    const one = await createRole(page);
    const two = await createRole(page);
    await submit(page, "/cms-admin/roles/new", { name: one.name });
    await expect(page.getByText(`already a role named “${one.name}”`)).toBeVisible();
    await submit(page, `/cms-admin/roles/${two.id}/edit`, { name: one.name });
    await expect(page.getByText(`already a role named “${one.name}”`)).toBeVisible();
    // Saving a role under its own name still works.
    await submit(page, `/cms-admin/roles/${two.id}/edit`, { name: two.name, description: "kept" });
    expect(roleRow(two.name).description).toBe("kept");
  });

  test("the permissions overview needs the right to see roles", async ({ page, browser, baseURL }) => {
    const viewer = await createUser(page, [["role_id", String(roleRow("Viewer").id)]]);
    const other = await visitor(browser, baseURL);
    await signIn(other, viewer.name);
    await other.goto("/cms-admin/pages");
    expect(other.url(), "control: a Viewer uses the admin").toContain("/cms-admin/pages");
    await other.goto("/cms-admin/permissions");
    expect(other.url()).toContain("/cms-admin/no-access");
    await page.goto("/cms-admin/permissions");
    expect(page.url()).toContain("/cms-admin/permissions");
    await other.context().close();
  });
});

test.describe("users", () => {
  test("a name or email that is taken is refused with a message", async ({ page }) => {
    const email = `${uid()}@example.test`;
    const one = await createUser(page, [["email", email]]);
    const two = await createUser(page);
    const other = uid();
    await submit(page, "/cms-admin/users/new", { username: one.name, password: PASSWORD, active: "on" });
    await expect(page.getByText(`already a user named “${one.name}”`)).toBeVisible();
    await submit(page, "/cms-admin/users/new", { username: other, email: email.toUpperCase(), password: PASSWORD, active: "on" });
    await expect(page.getByText(`Another user already has the email ${email}`)).toBeVisible();
    await submit(page, `/cms-admin/users/${two.id}/edit`, { username: one.name, active: "on" });
    await expect(page.getByText(`already a user named “${one.name}”`)).toBeVisible();
    await submit(page, `/cms-admin/users/${two.id}/edit`, { username: two.name, email, active: "on" });
    await expect(page.getByText(`Another user already has the email ${email}`)).toBeVisible();
    expect(userRow(two.name).email).toBeNull();
    // Saving a user unchanged still works.
    await submit(page, `/cms-admin/users/${one.id}/edit`, { username: one.name, email, active: "on" });
    expect(userRow(one.name).email).toBe(email);
  });

  test("your own new email can't be another account's", async ({ page, browser, baseURL }) => {
    const email = `${uid()}@example.test`;
    await createUser(page, [["email", email]]);
    const editor = await createUser(page, [["role_id", String(roleRow("Editor").id)]]);
    const own = await visitor(browser, baseURL);
    await signIn(own, editor.name);
    await own.goto("/cms-admin/me");
    await submit(own, "/cms-admin/me/email", { new_email: email });
    await expect(own.getByText(`Another user already has the email ${email}`)).toBeVisible();
    expect(userRow(editor.name).email).toBeNull();
    await own.context().close();
  });

  test("an email typed with capitals works for sign-in and reset, and can't be signed up again", async ({ page, browser, baseURL }) => {
    const local = uid();
    const user = await createUser(page, [["email", `Aa.${local}@Example.test`]]);
    const lower = `aa.${local}@example.test`;
    const guest = await visitor(browser, baseURL);
    const login = await memberSignIn(guest, lower);
    expect(login.headers()["location"]).toBe("/robots.txt");
    await guest.context().clearCookies();
    await guest.goto("/members/password-reset");
    await post(guest, "/members/password-reset", { email: lower });
    expect(sql("SELECT id FROM cms_security_event WHERE event = 'password_reset_requested' AND user_id = ?", user.id)).toHaveLength(1);
    expect(await signUp(guest, lower)).toContain("error=email_taken");
    // Rows saved before keep their capitals: they are found all the same.
    sql("UPDATE rustango_users SET email = ? WHERE id = ?", `Aa.${local}@Example.test`, user.id);
    expect((await memberSignIn(guest, lower)).headers()["location"]).toBe("/robots.txt");
    await guest.context().close();
  });

  test("a password with spaces around it is kept as typed, a short one refused", async ({ page, browser, baseURL }) => {
    const spaced = `  ${PASSWORD} `;
    const name = uid();
    await submit(page, "/cms-admin/users/new", { username: name, password: spaced, active: "on" });
    const guest = await visitor(browser, baseURL);
    expect((await memberSignIn(guest, name, spaced)).headers()["location"]).toBe("/robots.txt");
    await guest.context().close();

    const hash = userRow(name).password_hash;
    await submit(page, `/cms-admin/users/${userRow(name).id}/edit`, { username: name, password: "abc", active: "on" });
    await expect(page.getByText("Password must be at least 8 characters.")).toBeVisible();
    expect(userRow(name).password_hash).toBe(hash);
  });

  test("a superuser can't lock themselves out", async ({ page, browser, baseURL }) => {
    const boss = await createUser(page, [["is_superuser", "on"]]);
    const own = await visitor(browser, baseURL);
    await signIn(own, boss.name);
    await own.goto("/cms-admin/users");
    for (const [url, form] of [
      [`/cms-admin/users/${boss.id}/edit`, { username: boss.name, active: "on" }],
      [`/cms-admin/users/${boss.id}/edit`, { username: boss.name, is_superuser: "on" }],
      [`/cms-admin/users/${boss.id}/deactivate`, {}],
    ] as [string, Record<string, string>][]) {
      await submit(own, url, form);
      await expect(own.getByText("your own account").first()).toBeVisible();
      expect(userRow(boss.name)).toMatchObject({ is_superuser: 1, active: 1 });
    }
    // Another superuser can.
    await submit(page, `/cms-admin/users/${boss.id}/deactivate`);
    expect(userRow(boss.name).active).toBe(0);
    await own.context().close();
  });

  for (const how of ["the Deactivate button", "the form", "the list"]) {
    test(`enabling an account again doesn't revive its old sessions or MCP keys (${how})`, async ({ page, browser, baseURL }) => {
      const user = await createUser(page, [["is_superuser", "on"]]);
      const own = await visitor(browser, baseURL);
      await signIn(own, user.name);
      await submit(page, `/cms-admin/users/${user.id}/edit`, { username: user.name, is_superuser: "on", active: "on" });
      expect((await post(page, `/cms-admin/users/${user.id}/mcp-keys`, { label: "aa" })).status()).toBeLessThan(400);
      const keys = () => sql("SELECT id FROM rustango_agents WHERE user_id = ?", user.id).length;
      expect(keys(), "control: one key, kept by a plain save").toBe(1);
      const status = async () => (await own.request.get("/cms-admin/users", { maxRedirects: 0 })).status();
      expect(await status()).toBe(200);
      if (how === "the list") {
        await submit(page, "/cms-admin/users/bulk", { action: "disable", user_id: String(user.id) });
      } else if (how === "the form") {
        await submit(page, `/cms-admin/users/${user.id}/edit`, { username: user.name, is_superuser: "on" });
      } else {
        await submit(page, `/cms-admin/users/${user.id}/deactivate`);
      }
      expect(keys(), "MCP keys go with the account").toBe(0);
      await submit(page, "/cms-admin/users/bulk", { action: "enable", user_id: String(user.id) });
      expect(await status(), "the old session").toBe(302);
      await own.context().clearCookies();
      await signIn(own, user.name);
      expect(await status(), "a new sign-in").toBe(200);
      await own.context().close();
    });
  }

  test("a new password set by a superuser is logged and lifts the lock", async ({ page, browser, baseURL }) => {
    const user = await createUser(page);
    const guest = await visitor(browser, baseURL);
    for (let i = 0; i < 5; i++) await memberSignIn(guest, user.name, "wrong-pass-000");
    expect((await memberSignIn(guest, user.name)).headers()["location"], "control: locked").toContain("throttled");
    await submit(page, `/cms-admin/users/${user.id}/edit`, { username: user.name, password: "Another-pass-456", active: "on" });
    expect((await memberSignIn(guest, user.name, "Another-pass-456")).headers()["location"]).toBe("/robots.txt");
    expect(sql("SELECT actor FROM cms_security_event WHERE event = 'password_reset' AND user_id = ?", user.id)).toEqual([{ actor: "admin" }]);
    await guest.context().close();
  });

  test("changing your own password keeps you signed in and ends the other sessions", async ({ page, browser, baseURL }) => {
    const user = await createUser(page, [["role_id", String(roleRow("Editor").id)]]);
    const here = await visitor(browser, baseURL);
    const there = await visitor(browser, baseURL);
    await signIn(here, user.name);
    await signIn(there, user.name);
    await here.goto("/cms-admin/me");
    await submit(here, "/cms-admin/me/password", {
      current_password: PASSWORD, new_password: "Another-pass-456", new_password_confirm: "Another-pass-456",
    });
    expect(here.url()).toContain("/cms-admin/me");
    await expect(here.getByText("Password changed.")).toBeVisible();
    await there.goto("/cms-admin/me");
    expect(there.url()).toContain("/login");
    await here.context().close();
    await there.context().close();
  });

  test("a reset request finds the account with spaces typed around its name", async ({ page, browser, baseURL }) => {
    const user = await createUser(page);
    const guest = await visitor(browser, baseURL);
    await guest.goto("/cms-admin/password-reset");
    await post(guest, "/cms-admin/password-reset", { username: ` ${user.name} ` });
    expect(sql("SELECT id FROM cms_security_event WHERE event = 'password_reset_requested' AND user_id = ?", user.id)).toHaveLength(1);
    await guest.context().close();
  });

  test("no MCP key is made for a user that doesn't exist", async ({ page }) => {
    const res = await post(page, "/cms-admin/users/987654/mcp-keys", { label: "aa" });
    expect(res.status()).toBe(404);
    expect(sql("SELECT id FROM rustango_agents WHERE user_id = 987654")).toEqual([]);
  });
});

test("a sign-in provider's slug that is taken is refused with a message", async ({ page }) => {
  const slug = uid();
  const provider = { slug, label: "Aa", kind: "google", client_id: "id", client_secret: "secret", sort_order: "0" };
  await submit(page, "/cms-admin/sso-providers/new", provider);
  try {
    await submit(page, "/cms-admin/sso-providers/new", provider);
    await expect(page.getByText(`already a sign-in provider with the slug “${slug}”`)).toBeVisible();
  } finally {
    sql("DELETE FROM rustango_sso_providers WHERE slug = ?", slug);
  }
});

test.describe("sign-up", () => {
  test("a long address can sign up and sign in again", async ({ browser, baseURL }) => {
    const email = `${uid()}${"x".repeat(45)}@example.test`;
    const guest = await visitor(browser, baseURL);
    expect(await signUp(guest, email)).toBe("/robots.txt");
    await guest.context().clearCookies();
    expect((await memberSignIn(guest, email)).headers()["location"]).toBe("/robots.txt");
    await guest.context().close();
  });

  test("an address that isn't one is refused", async ({ browser, baseURL }) => {
    const guest = await visitor(browser, baseURL);
    for (const bad of [`${uid()}@`, `${uid()}@a@b`, `${uid()} x@example.test`]) {
      expect(await signUp(guest, bad), bad).toContain("error=invalid_email");
    }
    await guest.context().close();
  });

  test("an address that is another account's username is taken", async ({ page, browser, baseURL }) => {
    const email = `${uid()}@example.test`;
    await createUser(page, [], email);
    const guest = await visitor(browser, baseURL);
    expect(await signUp(guest, email)).toContain("error=email_taken");
    await guest.context().close();
  });

  test("the way from sign-in to sign-up keeps the whole address to return to", async ({ browser, baseURL }) => {
    const guest = await visitor(browser, baseURL);
    const next = "/catalogue?colour=blue&size=m";
    await guest.goto(`/members/login?next=${encodeURIComponent(next)}`);
    await guest.getByRole("link", { name: "Create an account" }).click();
    await expect(guest.locator('input[name="next"]')).toHaveValue(next);
    await guest.getByRole("link", { name: "Already have an account?" }).click();
    await expect(guest.locator('input[name="next"]')).toHaveValue(next);
    await guest.context().close();
  });
});
