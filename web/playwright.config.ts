import { defineConfig, devices } from "@playwright/test";

const target = process.env["CARGO_TARGET_DIR"] ?? "../target";
const live = process.env["WHITTLE_URL"];

export default defineConfig({
  testDir: "e2e",
  workers: 1,
  outputDir: "../test-results",
  use: { baseURL: live ?? "http://127.0.0.1:4174/" },
  webServer: live ? [] : [
    { command: "npx vite preview --host 127.0.0.1 --port 4174 --strictPort", url: "http://127.0.0.1:4174/" },
    { command: `rm -rf ../.evidence-tmp && WHITTLE_PORT=4173 WHITTLE_WEB=dist WHITTLE_STATE=../.evidence-tmp/w.json ${target}/release/wh-server`, url: "http://127.0.0.1:4173/" },
  ],
  projects: [
    { name: "desktop", use: { ...devices["Desktop Chrome"], viewport: { width: 1440, height: 960 } } },
    { name: "mobile", use: { ...devices["Pixel 7"] } },
  ],
});
