import { test, expect, Page } from "@playwright/test";

// Redirect rules a visitor or an editor hits: after renames, for typed
// paths, and for a from-path that is already taken.
async function addRule(page: Page, from: string, to: string) {
  await page.goto("/cms-admin/redirects/new");
  await page.locator('input[name="from_path"]').fill(from);
  await page.locator('input[name="to_path"]').fill(to);
  await page.locator('form[action*="/cms-admin/redirects/new"] button[type="submit"]').click();
  await page.waitForLoadState("networkidle");
}

async function createRoot(page: Page, title: string, slug: string) {
  await page.goto("/cms-admin/pages");
  await page.getByRole("link", { name: /new root page/i }).click();
  await page.getByRole("link", { name: /sectioned page/i }).first().click();
  await page.locator('input[name="title"]').fill(title);
  await page.locator('input[name="slug"]').fill(slug);
  await page.locator('select[name="status"]').selectOption("published");
  await page.locator('button[form="page-edit-form"][value="save"]').click();
  await page.waitForURL(/\/cms-admin\/pages(?!\/new)/);
}

async function edit(page: Page, title: string, change: () => Promise<unknown>) {
  await page.goto("/cms-admin/pages");
  await page.getByRole("link", { name: title }).first().click();
  await page.waitForURL(/\/cms-admin\/pages\/\d+\/edit/);
  await change();
  await page.locator('button[form="page-edit-form"][value="save"]').click();
  await page.waitForURL(/\/cms-admin\/pages(?!\/\d+\/edit)/);
}

test("a page renamed there and back is a 404 once it expires, not a loop", async ({ page }) => {
  const stamp = Date.now();
  const title = `Loop ${stamp}`;
  await createRoot(page, title, `lp-a-${stamp}`);
  for (const slug of [`lp-b-${stamp}`, `lp-a-${stamp}`]) {
    await edit(page, title, () => page.locator('input[name="slug"]').fill(slug));
  }
  expect((await page.request.get(`/lp-b-${stamp}`)).url()).toContain(`/lp-a-${stamp}`);
  await edit(page, title, async () => {
    await page.locator('[data-tab-trigger="promote"]').click();
    await page.locator('input[name="expire_at"]').fill("2020-01-01T10:00");
  });
  expect((await page.request.get(`/lp-a-${stamp}`, { maxRedirects: 0 })).status()).toBe(404);
});

test("archiving a renamed page in the editor keeps its old address working", async ({ page }) => {
  const stamp = Date.now();
  const title = `Kept ${stamp}`;
  await createRoot(page, title, `kept-old-${stamp}`);
  await edit(page, title, () => page.locator('input[name="slug"]').fill(`kept-new-${stamp}`));
  await edit(page, title, () => page.locator('select[name="status"]').selectOption("archived"));
  const res = await page.request.get(`/kept-old-${stamp}`);
  expect(res.status()).toBe(200);
  expect(res.url()).toContain(`/kept-new-${stamp}`);
});

test("a second rule for a from-path is refused with a message", async ({ page }) => {
  const from = `/twice-${Date.now()}`;
  await addRule(page, from, "/one");
  await addRule(page, from, "/two");
  await expect(page.getByText(/already starts at that from-path/)).toBeVisible();
  expect((await page.request.get(from, { maxRedirects: 0 })).headers()["location"]).toBe("/one");
});

test("a from-path with an accent, or typed without its slash, serves", async ({ page }) => {
  const stamp = Date.now();
  await addRule(page, `/café-${stamp}`, "/coffee");
  await addRule(page, `bare-${stamp}`, "/dressed");
  const accent = await page.request.get(`/caf%C3%A9-${stamp}`, { maxRedirects: 0 });
  expect(accent.headers()["location"]).toBe("/coffee");
  const bare = await page.request.get(`/bare-${stamp}`, { maxRedirects: 0 });
  expect(bare.headers()["location"]).toBe("/dressed");
});

test("a wildcard rule with an accent serves, and keeps the visitor's encoding", async ({ page }) => {
  const stamp = Date.now();
  await addRule(page, `/été-${stamp}/*`, "/summer/*");
  const res = await page.request.get(`/%C3%A9t%C3%A9-${stamp}/caf%C3%A9%3Fx`, { maxRedirects: 0 });
  expect(res.headers()["location"]).toBe("/summer/caf%C3%A9%3Fx");
});
