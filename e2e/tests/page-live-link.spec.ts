import { test, expect } from "@playwright/test";

// The list's "open the live page" button looked the address up by page id
// in a map with string keys. Tera 2 finds nothing there, and every button
// opened the site root.
test("the Pages list links each published page to its own address", async ({ page }) => {
  const slug = `live-${Date.now()}`;
  await page.goto("/cms-admin/pages");
  await page.getByRole("link", { name: /new root page/i }).click();
  await page.getByRole("link", { name: /sectioned page/i }).first().click();
  await page.locator('input[name="title"]').fill(slug);
  await page.locator('input[name="slug"]').fill(slug);
  await page.locator('select[name="status"]').selectOption("published");
  await page.locator('button[form="page-edit-form"][value="save"]').click();
  await page.waitForURL(/\/cms-admin\/pages(?!\/new)/);

  await page.goto(`/cms-admin/pages?q=${slug}`);
  const live = page.getByTitle("Open the live page in a new tab");
  await expect(live).toHaveCount(1);
  await expect(live).toHaveAttribute("href", `/${slug}`);
});
