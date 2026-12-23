#!/usr/bin/env node
// Screenshots of the hero screens on the rich fixture (Northwind), in light and dark, at 1440×900.
//   node apps/desktop/e2e/tour.mjs --out <dir> [--only spec,design] [--keep]
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { startDaemon, stopDaemon, daemonBinary } from "./lib/daemon.mjs";
import { Journey } from "./lib/journey.mjs";
import { E2E, FAKES } from "./lib/paths.mjs";
import { richShop } from "./lib/rich.mjs";
import { startUi } from "./lib/server.mjs";

const argv = process.argv.slice(2);
const option = (name) => {
  const i = argv.indexOf(name);
  return i >= 0 ? argv[i + 1] : undefined;
};
const out = option("--out") ?? join(tmpdir(), "threadline-tour");
const only = option("--only")?.split(",");
mkdirSync(out, { recursive: true });

const tab = (id, name) => ({ view: { name: "feature", id }, tab: name });

/** Each stop: a view, optionally a stage tab, and what to wait for. */
const STOPS = (ids) => [
  { name: "spec", ...tab(ids.coupon, "spec") },
  { name: "spec-draft", ...tab(ids.stock, "spec") },
  { name: "design", ...tab(ids.slots, "design") },
  { name: "design-picked", ...tab(ids.guest, "design") },
  { name: "build", ...tab(ids.coupon, "changes") },
  { name: "designs", view: { name: "designs" } },
  { name: "docs", view: { name: "docs" } },
  { name: "screen", view: { name: "screen", screen: process.env.TOUR_SCREEN ?? "checkout" } },
  { name: "map", view: { name: "map" } },
];

const work = mkdtempSync(join(tmpdir(), "tl-tour-"));
const home = join(work, "home");
mkdirSync(home, { recursive: true });
writeFileSync(join(home, ".gitconfig"), "[user]\n\tname = Mina Park\n\temail = mina@northwind.invalid\n[init]\n\tdefaultBranch = main\n");
const dataDir = join(work, "data");
const fakeDir = join(work, "fake");
mkdirSync(fakeDir, { recursive: true });
const env = { ...process.env, HOME: home, PATH: `${FAKES}:${process.env.PATH}`, THREADLINE_PATH_READY: "1", THREADLINE_KEYCHAIN: "dev.threadline.e2e", CLAUDE_CONFIG_DIR: join(home, ".claude"), CODEX_HOME: join(home, ".codex"), GH_TOKEN: "", GITHUB_TOKEN: "", GIT_TERMINAL_PROMPT: "0", THREADLINE_DATA_DIR: dataDir, TL_FAKE_DIR: fakeDir };
for (const k of ["THREADLINE_RUN_DIR", "THREADLINE_SCREEN", "THREADLINE_JOURNEYS", "THREADLINE_SOCKET", "THREADLINE_FEATURE", "THREADLINE_REPO"]) delete env[k];
Object.assign(process.env, { TL_FAKE_DIR: fakeDir, GIT_AUTHOR_NAME: "Mina Park", GIT_AUTHOR_EMAIL: "mina@northwind.invalid", GIT_COMMITTER_NAME: "Mina Park", GIT_COMMITTER_EMAIL: "mina@northwind.invalid" });

daemonBinary();
const { chromium } = await import("playwright");
const daemon = await startDaemon({ dataDir, env, log: join(work, "daemon.log") });
const ui = await startUi({ client: daemon.client, port: Number(option("--port") ?? 1483), dataDir });
const browser = await chromium.launch({ headless: true, args: ["--hide-scrollbars"] });
const evidence = { begin() {}, add() {}, file: (n) => `${n}.png`, dir: out };
try {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, colorScheme: "light", locale: "en-US" });
  await context.addInitScript({ path: join(E2E, "lib", "shim.js") });
  const page = await context.newPage();
  page.setDefaultTimeout(15_000);
  await page.goto(ui.url, { timeout: 60_000 });
  const t = new Journey({ name: "tour", page, context, client: daemon.client, work, fakeDir, evidence, ui, home });
  console.log("tour: building Northwind");
  const { ids } = await richShop(t);
  console.log(`tour: ${JSON.stringify(ids)}`);
  for (const theme of ["light", "dark"]) {
    for (const stop of STOPS(ids)) {
      if (only && !only.includes(stop.name)) continue;
      await page.evaluate(
        ([repo, stop, theme]) => {
          localStorage.setItem("threadline.theme", theme);
          localStorage.setItem(`threadline.view.${repo}`, JSON.stringify(stop.view));
          if (stop.tab) {
            localStorage.setItem(`threadline.tab.${repo}.${stop.view.id}`, stop.tab);
            localStorage.setItem(`threadline.tabNeed.${repo}.${stop.view.id}`, "*");
          }
        },
        [t.repo, stop, theme],
      );
      await page.reload();
      await page.waitForTimeout(1800);
      const file = join(out, `${stop.name}-${theme}.png`);
      await page.screenshot({ path: file, animations: "disabled" });
      console.log(`  ${file}`);
    }
  }
  if (t.problems.length) console.log(`page errors: ${t.problems.slice(0, 3).join(" | ")}`);
} catch (e) {
  console.error(`tour failed: ${e?.stack ?? e}`);
  process.exitCode = 1;
} finally {
  await browser.close().catch(() => undefined);
  await ui.server.close().catch(() => undefined);
  await stopDaemon(daemon);
  if (!argv.includes("--keep")) rmSync(work, { recursive: true, force: true });
  else console.log(`kept ${work}`);
}
process.exit();
