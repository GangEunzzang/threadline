#!/usr/bin/env node
// Draws the menu bar icon from icons/tray.svg at 18 and 36 pixels, headless.
//   node apps/desktop/e2e/tray-icon.mjs [preview.png]   (the preview shows both sizes on a light and a dark menu bar)
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const icons = join(dirname(fileURLToPath(import.meta.url)), "..", "src-tauri", "icons");
const svg = readFileSync(join(icons, "tray.svg"), "utf8");
const browser = await chromium.launch({ headless: true });
for (const scale of [1, 2]) {
  const page = await browser.newPage({ viewport: { width: 18, height: 18 }, deviceScaleFactor: scale });
  await page.setContent(`<style>html,body{margin:0;background:transparent}svg{display:block}</style>${svg}`);
  await page.screenshot({ path: join(icons, scale === 1 ? "tray.png" : "tray@2x.png"), omitBackground: true });
  await page.close();
}
const preview = process.argv[2];
if (preview) {
  const uri = (file) => `data:image/png;base64,${readFileSync(join(icons, file)).toString("base64")}`;
  const bar = (dark) => `<div class="bar ${dark ? "dark" : ""}">
    <span class="item"><img src="${uri("tray.png")}" width="18" height="18"></span>
    <span class="item"><img src="${uri("tray.png")}" width="18" height="18"><b>3</b></span>
    <span class="item"><img src="${uri("tray@2x.png")}" width="18" height="18"></span>
    <span class="item"><img src="${uri("tray@2x.png")}" width="18" height="18"><b>3</b></span>
    <span class="big"><img src="${uri("tray@2x.png")}" width="72" height="72"></span>
    <span class="note">1x · 1x with a count · 2x · 2x with a count · 2x enlarged</span></div>`;
  const page = await browser.newPage({ viewport: { width: 640, height: 200 }, deviceScaleFactor: 2 });
  await page.setContent(`<style>body{margin:0;font:13px -apple-system,system-ui,sans-serif}.bar{display:flex;align-items:center;gap:18px;height:100px;padding:0 24px;background:#ececec;color:#000}
    .dark{background:#1e1e1e;color:#fff}.dark img{filter:invert(1)}.item{display:inline-flex;align-items:center;gap:4px}b{font-weight:500;font-variant-numeric:tabular-nums}.note{font-size:11px;opacity:.55}.big{display:inline-flex}</style>${bar(false)}${bar(true)}`);
  await page.screenshot({ path: preview });
}
await browser.close();
