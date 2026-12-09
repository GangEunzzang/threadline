// Threadline journey command for a web app, using Playwright.
// Run from the repository root: node threadline/journeys/web.mjs
// Needs Playwright once: npm i -D playwright && npx playwright install chromium
//
// Threadline sets THREADLINE_RUN_DIR, THREADLINE_SCREEN and THREADLINE_JOURNEYS.
// Each step leaves a screenshot and a line in manifest.json in that folder.

import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const BASE_URL = process.env.THREADLINE_BASE_URL || "__BASE_URL__";
const START = process.env.THREADLINE_START ?? "__START__";
const VIEWPORT = { width: 1280, height: 800 };

// Routes with parameters need a real value to open, e.g. { "item-detail": "/items/1" }.
const routes = {};

// Steps per journey, by the journey's name in threadline/map.json. Each step can
//   tap:   a selector to click (its box becomes the prototype's hotspot)
//   fill:  [selector, text] to type
//   goto:  a path to open
//   press: a key, e.g. "Enter"
//   run:   async (page) => { ... } for anything else
//   expect: a selector that must show up for the step to pass
// A journey with no steps here just opens the screen.
const journeys = {
  // "Adds a todo": [
  //   { name: "Types a todo", fill: ["input[name=title]", "Buy milk"] },
  //   { name: "Saves it", tap: "text=Add", expect: "text=Buy milk" },
  // ],
};

const runDir = process.env.THREADLINE_RUN_DIR || mkdtempSync(join(tmpdir(), "threadline-run-"));
mkdirSync(runDir, { recursive: true });
const screenId = process.env.THREADLINE_SCREEN || "";
const asked = (process.env.THREADLINE_JOURNEYS || "").split(",").map((s) => s.trim()).filter(Boolean);

function readScreen() {
  try {
    const map = JSON.parse(readFileSync("threadline/map.json", "utf8"));
    for (const area of map.areas ?? []) for (const s of area.screens ?? []) if (s.id === screenId) return s;
  } catch {}
  return null;
}

const screen = readScreen();
const route = routes[screenId] ?? screen?.route ?? "/";
const names = asked.length ? asked : (screen?.journeys ?? []).map((j) => j.name).filter(Boolean);
const plan = (names.length ? names : [screen?.name || "Opens"]).map((name) => ({
  name,
  steps: [{ name: `Opens ${route}`, goto: route }, ...(journeys[name] ?? [])],
}));

const manifest = { target: `Chromium ${VIEWPORT.width}×${VIEWPORT.height}`, steps: [], current: null, pending: [] };
const save = () => writeFileSync(join(runDir, "manifest.json"), JSON.stringify(manifest, null, 2));
const remaining = (ji, si) =>
  plan.flatMap((j, a) => j.steps.map((s, b) => ({ journey: j.name, name: s.name, a, b }))).filter((s) => s.a > ji || (s.a === ji && s.b > si)).map(({ journey, name }) => ({ journey, name }));

async function reachable() {
  try {
    await fetch(BASE_URL, { signal: AbortSignal.timeout(2000) });
    return true;
  } catch {
    return false;
  }
}

async function startApp() {
  if (await reachable()) return null;
  if (!START) throw new Error(`Nothing answers at ${BASE_URL}. Start the app first.`);
  const app = spawn(START, { shell: true, detached: true, stdio: "ignore" });
  for (let i = 0; i < 120; i++) {
    await new Promise((r) => setTimeout(r, 1000));
    if (await reachable()) return app;
  }
  stopApp(app);
  throw new Error(`"${START}" didn't answer at ${BASE_URL} within 2 minutes.`);
}

function stopApp(app) {
  if (!app?.pid) return;
  try {
    process.kill(-app.pid);
  } catch {}
}

let app = null;

function fail(name, error) {
  stopApp(app);
  manifest.steps.push({ journey: plan[0]?.name ?? "", name, status: "fail", detail: String(error?.message ?? error) });
  manifest.current = null;
  manifest.pending = [];
  save();
  process.exit(1);
}

let playwright;
try {
  playwright = await import("playwright");
} catch {
  try {
    playwright = await import("@playwright/test");
  } catch {
    fail("Loads Playwright", "Playwright isn't installed. Run: npm i -D playwright && npx playwright install chromium");
  }
}

try {
  app = await startApp();
} catch (e) {
  fail("Starts the app", e);
}

let browser;
let page;
try {
  browser = await playwright.chromium.launch();
  page = await browser.newPage({ viewport: VIEWPORT });
} catch (e) {
  const missing = /Executable doesn't exist|playwright install/i.test(String(e?.message));
  fail("Opens the browser", missing ? "Chromium for Playwright isn't installed. Run: npx playwright install chromium" : e);
}
let failed = false;
let shot = 0;

for (const [ji, journey] of plan.entries()) {
  let last = null;
  let broken = false;
  for (const [si, step] of journey.steps.entries()) {
    const record = { journey: journey.name, name: step.name };
    if (broken) {
      manifest.steps.push({ ...record, status: "skip", detail: "An earlier step failed." });
      continue;
    }
    manifest.current = record;
    manifest.pending = remaining(ji, si);
    save();
    const began = Date.now();
    try {
      if (step.goto) await page.goto(new URL(step.goto, BASE_URL).href, { waitUntil: "load" });
      if (step.fill) await page.locator(step.fill[0]).first().fill(step.fill[1]);
      if (step.tap) {
        const target = page.locator(step.tap).first();
        await target.waitFor({ state: "visible", timeout: 10000 });
        const box = await target.boundingBox();
        if (box && last) last.hotspot = { x: box.x / VIEWPORT.width, y: box.y / VIEWPORT.height, w: box.width / VIEWPORT.width, h: box.height / VIEWPORT.height };
        await target.click();
      }
      if (step.press) await page.keyboard.press(step.press);
      if (step.run) await step.run(page);
      if (step.expect) await page.locator(step.expect).first().waitFor({ state: "visible", timeout: 10000 });
      await page.waitForLoadState("networkidle", { timeout: 3000 }).catch(() => {});
      record.status = "pass";
    } catch (e) {
      record.status = "fail";
      record.detail = String(e?.message ?? e).split("\n")[0];
      failed = broken = true;
    }
    shot += 1;
    const file = `${String(shot).padStart(2, "0")}.png`;
    await page.screenshot({ path: join(runDir, file) }).then(() => (record.screenshot = file), () => {});
    record.ms = Date.now() - began;
    record.route = new URL(page.url()).pathname;
    manifest.steps.push(record);
    manifest.live = record.screenshot;
    last = record;
    save();
  }
}

manifest.current = null;
manifest.pending = [];
delete manifest.live;
save();
await browser.close();
stopApp(app);
process.exit(failed ? 1 : 0);
