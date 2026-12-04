// Makes the pictures used in the README and the download page, from the real interface running
// on sample data (src/devmock.ts), so no real account ever appears in them.
// Usage: start `npx vite --port 1420`, then `node tests/screenshots.mjs`.
import { chromium } from "playwright";

const APP = process.env.UI_URL ?? "http://localhost:1420";
const OUT = new URL("../docs/", import.meta.url).pathname;

const browser = await chromium.launch(process.env.CHROMIUM_PATH ? { executablePath: process.env.CHROMIUM_PATH } : {});
const page = await browser.newPage({ viewport: { width: 1180, height: 740 }, deviceScaleFactor: 2 });
await page.addInitScript(() => localStorage.setItem("lang", "en"));
await page.goto(APP);
await page.waitForSelector(".tile");
await page.evaluate(() => document.getElementById("update-bar")?.classList.add("hidden"));

// 1. The main window.
await page.locator(".tile").nth(1).click();
await page.screenshot({ path: `${OUT}screenshot.png` });

// 2. Switching: the progress screen.
await page.click('.game-btn[data-game="league_of_legends"]');
await page.waitForSelector("#progress:not(.hidden)");
await page.waitForTimeout(300);
await page.screenshot({ path: `${OUT}screenshot-switching.png` });

// 3. Settings (language, PIN, backup).
await page.reload();
await page.waitForSelector(".tile");
await page.evaluate(() => document.getElementById("update-bar")?.classList.add("hidden"));
await page.click("#open-settings");
await page.waitForTimeout(300);
await page.setViewportSize({ width: 1180, height: 1040 });
await page.screenshot({ path: `${OUT}screenshot-settings.png` });

await browser.close();
console.log("Saved screenshot.png, screenshot-switching.png, screenshot-settings.png in docs/");
