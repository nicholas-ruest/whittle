// Capture the README images from a running build: node e2e/screenshots.mjs <url>
import { chromium, devices } from "@playwright/test";
import { fileURLToPath } from "node:url";

const url = process.argv[2] ?? "http://127.0.0.1:4177/";
const out = fileURLToPath(new URL("../../docs/assets/", import.meta.url));
const browser = await chromium.launch();
const sizes = [["desktop", { viewport: { width: 1440, height: 900 } }], ["mobile", { ...devices["iPhone 13"], defaultBrowserType: undefined }], ["narrow", { viewport: { width: 360, height: 740 } }]];
for (const [name, options] of sizes) {
  const page = await (await browser.newContext(options)).newPage();
  await page.goto(url);
  await page.waitForSelector("#code .line.anchor");
  await page.screenshot({ path: `${out}${name}.png` });
  console.log(name, "horizontal overflow", await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth));
}
await browser.close();
