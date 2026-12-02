// UI smoke test: runs the interface in Chromium against the mock backend (src/devmock.ts)
// and fails on page errors, untranslated keys, or broken core screens.
// Usage: start `npx vite --port 1420`, then `node tests/ui-smoke.mjs`.
import { chromium } from "playwright";

const URL = process.env.UI_URL ?? "http://localhost:1420";
const LANGS = ["en", "fr", "es", "pt-BR", "tr", "ko"];
const failures = [];
const check = (ok, what) => {
  if (!ok) failures.push(what);
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
};

const browser = await chromium.launch(process.env.CHROMIUM_PATH ? { executablePath: process.env.CHROMIUM_PATH } : {});
for (const lang of LANGS) {
  const page = await browser.newPage({ viewport: { width: 1180, height: 760 } });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => m.type() === "error" && !m.text().startsWith("Failed to load resource") && errors.push(m.text()));
  page.on("response", (r) => r.status() >= 400 && !r.url().endsWith("/favicon.ico") && errors.push(`${r.status()} ${r.url()}`));
  await page.addInitScript((l) => localStorage.setItem("lang", l), lang);
  await page.goto(URL);
  await page.waitForSelector(".tile");

  check((await page.locator(".tile").count()) === 4, `[${lang}] shows the 4 sample accounts`);
  // Every game icon in the sidebar must really load (4 games in the sample data). They are CSS masks,
  // so read the image address from the --icon variable and load it.
  const icons = await page.locator(".rail-btn .glyph-mask").evaluateAll((nodes) =>
    Promise.all(
      nodes.map((n) => {
        const url = n.style.getPropertyValue("--icon").match(/url\("?(.*?)"?\)/)?.[1];
        return new Promise((resolve) => {
          const img = new Image();
          img.onload = () => resolve(img.naturalWidth);
          img.onerror = () => resolve(0);
          img.src = url;
        });
      }),
    ),
  );
  check(icons.length === 4 && icons.every((w) => w > 0), `[${lang}] sidebar game icons load (${icons.length})`);
  await page.locator(".tile").nth(1).click();
  check(await page.locator("#detail").isVisible(), `[${lang}] detail panel opens`);
  check((await page.locator("#detail-notes").textContent())?.includes("ranked only"), `[${lang}] notes show in the panel`);

  await page.selectOption("#sort", "name");
  const names = await page.locator(".tile strong").allTextContents();
  check(JSON.stringify(names) === JSON.stringify([...names].sort((a, b) => a.localeCompare(b))), `[${lang}] sort by name`);

  await page.click("#open-settings");
  check(await page.locator("#settings-dialog").isVisible(), `[${lang}] settings open`);
  // An untranslated key would show up as "section.key" text.
  const text = await page.evaluate(() => document.body.innerText);
  const leftovers = text.match(/\b(?:lock|update|top|sort|detail|account|settings|backup|progress|step|err|tray|tile|empty|session|newpin|common|lang|game)\.[a-z_]+\b/g);
  check(!leftovers, `[${lang}] no untranslated keys${leftovers ? `: ${leftovers.join(", ")}` : ""}`);
  check(errors.length === 0, `[${lang}] no page errors${errors.length ? `: ${errors.join(" | ")}` : ""}`);
  await page.close();
}
await browser.close();

if (failures.length) {
  console.error(`\n${failures.length} check(s) failed`);
  process.exit(1);
}
console.log("\nAll UI checks passed");
