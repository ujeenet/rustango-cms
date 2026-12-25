import { readFileSync } from "node:fs";
import { test, expect, type Page } from "@playwright/test";

// The admin can be read and used by everyone: axe finds nothing serious on
// the main screens, light, dark and on a phone, and the menu works by keyboard.
const AXE = readFileSync(process.env.E2E_AXE ?? "../src/admin/static/vendor/axe-core.min.js", "utf8");
const SCREENS = [
  "dashboard", "pages", "pages/new", "media", "documents", "forms", "navigation", "users", "roles/new", "permissions",
  "redirects", "locales", "workflows", "taxonomies", "sites", "notifications", "site-settings", "analytics", "reports/aging", "templates/edit?name=_site.css.html", "library/new", "help", "help/api",
];

async function violations(page: Page) {
  await page.evaluate(AXE);
  return page.evaluate(async () => {
    const run = await (window as any).axe.run(document, {
      runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"],
      resultTypes: ["violations"],
    });
    // The code editor scrolls by keyboard through its own input.
    return run.violations
      .flatMap((v: any) => v.nodes.map((n: any) => `${v.id}: ${n.target.join(" ")} (${n.any[0]?.message ?? ""})`))
      .filter((line: string) => !line.startsWith("scrollable-region-focusable: .CodeMirror-scroll "));
  });
}

for (const [mode, theme, width] of [["light", "light", 1280], ["dark", "dark", 1280], ["phone", "light", 375]] as const) {
  test(`the main screens pass axe: ${mode}`, async ({ page }) => {
    test.setTimeout(180_000);
    await page.setViewportSize({ width, height: 850 });
    await page.addInitScript((t) => localStorage.setItem("rcms-admin-mode", t), theme);
    const found: Record<string, string[]> = {};
    for (const screen of SCREENS) {
      const res = await page.goto(`/cms-admin/${screen}`);
      expect(res?.status(), screen).toBe(200);
      expect(await page.locator("html").getAttribute("data-theme"), screen).toBe(theme);
      const list = await violations(page);
      if (list.length) found[screen] = list;
      expect(await page.locator("h1").count(), `${screen}: one main heading`).toBe(1);
    }
    expect(found).toEqual({});
  });
}

test("the first tab stop skips the menu", async ({ page }) => {
  await page.goto("/cms-admin/pages");
  await page.keyboard.press("Tab");
  const skip = page.getByRole("link", { name: "Skip to content" });
  await expect(skip).toBeFocused();
  await expect(skip).toBeInViewport();
  await page.keyboard.press("Enter");
  await expect(page.locator("#rcms-main")).toBeFocused();
  await expect(page.locator('.rcms-sidebar-link[aria-current="page"]')).toHaveCount(1);
});

test("the phone menu works by keyboard", async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 800 });
  await page.goto("/cms-admin/pages");
  const button = page.locator("[data-nav-toggle]");
  const link = page.locator(".rcms-sidebar-link").first();
  await expect(link).toBeHidden();
  await button.focus();
  await page.keyboard.press("Enter");
  await expect(button).toHaveAttribute("aria-expanded", "true");
  await expect(link).toBeVisible();
  expect(await page.evaluate(() => !!document.activeElement?.closest("#rcms-sidebar"))).toBe(true);
  await page.keyboard.press("Escape");
  await expect(button).toHaveAttribute("aria-expanded", "false");
  await expect(button).toBeFocused();
  await expect(link).toBeHidden();
});

test("a label names its field and focuses it", async ({ page }) => {
  await page.goto("/cms-admin/users/new");
  await page.getByText("Username", { exact: false }).locator("visible=true").first().click();
  await expect(page.locator("input[name=username]")).toBeFocused();
});
