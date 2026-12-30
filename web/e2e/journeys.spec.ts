import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

const errors: string[] = [];
test.beforeEach(({ page }) => {
  errors.length = 0;
  page.on("pageerror", (e) => errors.push(e.message));
  // Refused imports and uploads are reported in the page, not the console.
  page.on("console", (m) => { if (m.type() === "error" && !m.text().includes("422")) errors.push(m.text()); });
});
test.afterEach(() => { expect(errors).toEqual([]); });

const open = async (page: Page, url = "./") => {
  await page.goto(url);
  await expect(page.locator("#code-title")).toContainText("lines down to");
};

test("sample opens reduced; step, replay and copy work", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await open(page);
  await expect(page.locator(".code-chip")).toHaveText("E0502");
  await expect(page.locator("#code .anchor").first()).toContainText("self.plant");
  await page.getByRole("button", { name: "Previous step" }).click();
  await expect(page.locator('#history [aria-current="step"]')).toBeVisible();
  await page.getByRole("button", { name: "Replay" }).click();
  await expect(page.getByRole("button", { name: "Replay" })).toBeVisible({ timeout: 30_000 });
  await expect(page.getByRole("button", { name: "Next step" })).toBeDisabled();
  await page.getByRole("button", { name: "Copy issue text" }).click();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toContain("### Reduced reproducer");
  await page.getByRole("button", { name: "Print shop queue" }).click();
  await expect(page.locator(".code-chip")).toHaveText("E0382");
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
});

test("a tampered import is refused and a good one can be undone", async ({ page }) => {
  await open(page);
  const code = await page.locator("#code").innerText();
  const good = await (await page.request.get("./samples/tide-station.json")).text();
  const file = (body: string) => ({ name: "b.json", mimeType: "application/json", buffer: Buffer.from(body) });
  await page.locator("#import").setInputFiles(file(good.replace("Station", "Statiom")));
  await expect(page.locator("#notice")).toContainText("Your current reduction is unchanged");
  expect(await page.locator("#code").innerText()).toBe(code);
  await page.locator("#import").setInputFiles(file(good));
  await expect(page.locator(".code-chip")).toHaveText("E0599");
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(page.locator(".code-chip")).toHaveText("E0502");
  await expect(page.locator("#import")).toBeFocused();
});

test("reload restores the file and step", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "Tide station" }).click();
  await expect(page.locator(".code-chip")).toHaveText("E0599");
  await page.getByRole("button", { name: "Previous step" }).click();
  const title = await page.locator("#code-title").innerText();
  await page.reload();
  await expect(page.locator(".code-chip")).toHaveText("E0599");
  await expect(page.locator("#code-title")).toHaveText(title);
});

test("local server reduces a pasted file and refuses a dangerous one", async ({ page }) => {
  test.skip(!!process.env["WHITTLE_URL"], "needs the local compiler service");
  await open(page, "http://127.0.0.1:4173/");
  await page.getByRole("button", { name: "Reduce your own" }).click();
  await page.locator("#source").fill('const S: &str = include_str!("/etc/hosts");');
  await expect(page.locator("#refusals")).toContainText("include_str");
  await page.locator("#source").fill('pub struct Unused;\npub fn helper() {}\npub fn total() -> u32 {\n    "twelve"\n}\n');
  await page.getByRole("button", { name: "Reduce", exact: true }).click();
  await expect(page.locator(".code-chip")).toHaveText("E0308", { timeout: 60_000 });
  await expect(page.locator("#notice")).toContainText("same error");
  await page.reload();
  await expect(page.locator(".code-chip")).toHaveText("E0308");
});

test("no automatic accessibility violations; keyboard reaches history", async ({ page }) => {
  await open(page);
  const result = await new AxeBuilder({ page }).analyze();
  expect(result.violations.map((v) => `${v.id}: ${v.nodes[0]?.failureSummary} ${v.nodes[0]?.html.slice(0, 200)}`)).toEqual([]);
  const first = page.locator("#history button").first();
  await first.focus();
  await page.keyboard.press("Enter");
  await expect(page.locator("#code-title")).toContainText("Original");
});

test("360px wide shows a wrapped diff without sideways scrolling", async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 740 });
  await open(page);
  await expect(page.locator('#code[data-mode="diff"] .line.anchor')).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
});

test("keyboard focus survives history steps and returns after closing the editor", async ({ page }) => {
  await open(page);
  await page.locator("#history button").nth(2).focus();
  await page.keyboard.press("Enter");
  await expect(page.locator('#history [aria-current="step"]')).toBeFocused();
  await page.getByRole("button", { name: "Reduce your own" }).click();
  await expect(page.locator("#source")).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(page.locator("#own")).toBeHidden();
  await expect(page.locator("#open-own")).toBeFocused();
});
