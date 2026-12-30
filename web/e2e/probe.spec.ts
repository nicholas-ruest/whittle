import { expect, test } from "@playwright/test";
test("long values", async ({ page }) => {
  const long = "a_very_long_identifier_".repeat(8);
  const src = `pub struct Unused;\npub fn helper() {}\npub fn ${long}total(${long}x: u32) -> u32 {\n    "${"twelve thousand ".repeat(20)}"\n}\n`;
  for (const [n, w, h] of [["wide", 1440, 900], ["phone", 360, 740]] as const) {
    await page.setViewportSize({ width: w, height: h });
    await page.goto("http://127.0.0.1:4173/"); await expect(page.locator("#code-title")).toContainText("lines");
    await page.getByRole("button", { name: "Reduce your own" }).click();
    await page.locator("#source").fill(src);
    await page.getByRole("button", { name: "Reduce", exact: true }).click();
    await expect(page.locator("#notice")).toContainText("same error", { timeout: 60000 });
    console.log(n, await page.evaluate(() => document.documentElement.scrollWidth - innerWidth), await page.evaluate(() => document.activeElement?.id));
    await page.screenshot({ path: `../.probe/${n}.png`, fullPage: true });
  }
});
