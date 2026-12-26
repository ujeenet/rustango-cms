import { test, expect } from "@playwright/test";
import { DatabaseSync } from "node:sqlite";

const DB = process.env.E2E_DB ?? ".state/demo.db";
function sql(query: string, ...args: (string | number)[]) {
  const db = new DatabaseSync(DB);
  try {
    db.exec("PRAGMA busy_timeout = 5000");
    return db.prepare(query).all(...args) as Record<string, any>[];
  } finally {
    db.close();
  }
}

// The admin's shell keeps its place and fits any screen: the menu does not
// jump back to the top on every page load, no screen scrolls sideways on a
// phone or a tablet, and the preview re-fits when its pane changes size.

test("the menu keeps its scroll position across page loads", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 560 });
  await page.goto("/cms-admin/dashboard");
  const menu = page.locator("#rcms-sidebar");
  await menu.evaluate((m) => { m.scrollTop = m.scrollHeight; });
  const before = await menu.evaluate((m) => m.scrollTop);
  expect(before).toBeGreaterThan(0);

  await page.locator('a.rcms-sidebar-link[href$="/cms-admin/settings"]').click();
  await expect(page).toHaveURL(/\/cms-admin\/settings$/);
  expect(Math.abs((await menu.evaluate((m) => m.scrollTop)) - before)).toBeLessThanOrEqual(2);
  await expect(page.locator('.rcms-sidebar-link[aria-current="page"]')).toBeInViewport();
});

test("a page opened directly shows its menu item", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 560 });
  await page.goto("/cms-admin/workflows");
  await expect(page.locator('.rcms-sidebar-link[aria-current="page"]')).toBeInViewport();
});

const SCREENS = [
  "dashboard", "pages", "pages/new", "media", "documents", "library", "forms", "taxonomies", "navigation",
  "site-settings", "redirects", "locales", "sites", "page-types", "templates", "users", "roles", "permissions",
  "workflows", "notifications", "settings", "me", "history", "analytics", "reports/aging", "help",
];

for (const width of [360, 768]) {
  test(`no screen scrolls sideways at ${width}px`, async ({ page }) => {
    test.setTimeout(120_000);
    await page.setViewportSize({ width, height: 800 });
    const wide: string[] = [];
    for (const screen of SCREENS) {
      const res = await page.goto(`/cms-admin/${screen}`);
      expect(res?.status(), screen).toBe(200);
      // Content outside a scroll box (tables scroll in their own wrap) must
      // stay inside the window.
      const over = await page.evaluate(() => {
        const main = document.getElementById("rcms-main")!;
        const sticking: string[] = [];
        for (const el of main.querySelectorAll<HTMLElement>("*")) {
          const box = el.getBoundingClientRect();
          if (!box.width || box.right <= window.innerWidth + 1) continue;
          let p = el.parentElement;
          let clipped = false;
          while (p && p !== main) {
            if (getComputedStyle(p).overflowX !== "visible") { clipped = true; break; }
            p = p.parentElement;
          }
          if (!clipped) sticking.push(`${el.tagName.toLowerCase()}.${[...el.classList].join(".")}`);
        }
        return sticking.slice(0, 3);
      });
      if (over.length) wide.push(`${screen}: ${over.join(", ")}`);
    }
    expect(wide).toEqual([]);
  });
}

test("the preview re-fits when the menu collapses", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const slug = `layout-${Date.now()}`;
  const typeId = String(sql("SELECT id FROM cms_page_type WHERE type_name = ?", "SectionedPage")[0].id);
  await page.goto("/cms-admin/pages");
  const csrf = (await page.context().cookies()).find((c) => c.name === "rustango_csrf")?.value ?? "";
  const res = await page.request.post("/cms-admin/pages/new", {
    form: { _csrf: csrf, page_type_id: typeId, title: slug, slug, status: "draft", _action: "save" },
    maxRedirects: 0,
  });
  expect([302, 303]).toContain(res.status());
  const id = Number(sql("SELECT id FROM cms_page WHERE slug = ?", slug)[0].id);
  await page.goto(`/cms-admin/pages/${id}/edit`);
  const sizer = page.locator("[data-preview-frame-sizer]");
  await page.locator('[data-viewport="full"]').first().click();
  const width = () => sizer.evaluate((s) => s.style.getPropertyValue("--rcms-pv-sizer-w"));
  const before = await width();
  await page.evaluate(() => document.documentElement.toggleAttribute("data-sidebar-collapsed"));
  await expect.poll(width).not.toBe(before);
});

test("a new settings group is named first, then opens its own form", async ({ page }) => {
  await page.goto("/cms-admin/site-settings");
  await page.getByRole("link", { name: "+ New settings group" }).click();
  await expect(page.locator("h1")).toHaveText("New settings group");
  await page.fill("#group-name", "e2e_footer");
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page).toHaveURL(/\/site-settings\/e2e_footer\/edit$/);
  await page.fill('textarea[name="value_json"]', '{"copy": "© Clay & Kiln"}');
  await page.locator('form[method="post"] button[type="submit"]').last().click();
  await expect(page.locator("table.rcms-data")).toContainText("e2e_footer");
});

test("a name templates cannot use is refused beside the box, which keeps it", async ({ page }) => {
  await page.goto("/cms-admin/site-settings/new/edit?name=Not%20Valid");
  const box = page.locator("#group-name");
  await expect(box).toHaveValue("Not Valid");
  await expect(box).toHaveAttribute("aria-invalid", "true");
  await expect(page.locator("#group-name-error")).toContainText("Use lower-case letters");
  await expect(box).toHaveAttribute("aria-describedby", /group-name-error/);
});

test("the site's name, logo and icon are on Site settings", async ({ page }) => {
  await page.goto("/cms-admin/settings");
  await page.getByRole("link", { name: "Site settings" }).last().click();
  await expect(page).toHaveURL(/\/cms-admin\/site-settings/);
  await expect(page.locator("#branding-site-name")).toBeVisible();
});
