#!/usr/bin/env node
// The README images on the rich fixture (Northwind): hero.gif, and 1440×900 screenshots at 2x of the hero surfaces.
//   node apps/desktop/e2e/showcase.mjs [--out docs/assets/readme] [--only hero,spec,build,map,compare,brief,review,ship] [--keep]
//   --serve builds Northwind, prints the UI address and waits, for looking around from another browser.
// Needs ffmpeg on the PATH for the GIF and for shrinking the PNGs.
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { startDaemon, stopDaemon, daemonBinary } from "./lib/daemon.mjs";
import { Journey } from "./lib/journey.mjs";
import { screens } from "./lib/northwind.mjs";
import { E2E, FAKES, ROOT } from "./lib/paths.mjs";
import { git, makeRepo } from "./lib/repo.mjs";
import { richShop } from "./lib/rich.mjs";
import { startUi } from "./lib/server.mjs";

const argv = process.argv.slice(2);
const option = (name) => {
  const i = argv.indexOf(name);
  return i >= 0 ? argv[i + 1] : undefined;
};
const out = resolve(option("--out") ?? join(ROOT, "docs", "assets", "readme"));
const only = option("--only")?.split(",");
const wants = (name) => !only || only.includes(name);
mkdirSync(out, { recursive: true });

const work = mkdtempSync(join(tmpdir(), "tl-showcase-"));
const home = join(work, "home");
mkdirSync(home, { recursive: true });
writeFileSync(join(home, ".gitconfig"), "[user]\n\tname = Mina Park\n\temail = mina@northwind.invalid\n[init]\n\tdefaultBranch = main\n");
const dataDir = join(work, "data");
const fakeDir = join(work, "fake");
mkdirSync(fakeDir, { recursive: true });
const env = { ...process.env, HOME: home, PATH: `${FAKES}:${process.env.PATH}`, THREADLINE_PATH_READY: "1", THREADLINE_KEYCHAIN: "dev.threadline.e2e", THREADLINE_NO_MAC_NOTIFY: "1", CLAUDE_CONFIG_DIR: join(home, ".claude"), CODEX_HOME: join(home, ".codex"), GH_TOKEN: "", GITHUB_TOKEN: "", GIT_TERMINAL_PROMPT: "0", THREADLINE_DATA_DIR: dataDir, TL_FAKE_DIR: fakeDir };
for (const k of ["THREADLINE_RUN_DIR", "THREADLINE_SCREEN", "THREADLINE_JOURNEYS", "THREADLINE_SOCKET", "THREADLINE_FEATURE", "THREADLINE_REPO"]) delete env[k];
Object.assign(process.env, { TL_FAKE_DIR: fakeDir, GIT_AUTHOR_NAME: "Mina Park", GIT_AUTHOR_EMAIL: "mina@northwind.invalid", GIT_COMMITTER_NAME: "Mina Park", GIT_COMMITTER_EMAIL: "mina@northwind.invalid" });

const ASK = "Handle expired codes and restore the total when a code is removed";
const CRITERIA = [
  "A code can be entered in the bag and applies at once",
  "The discount shows as its own line in the summary",
  "An expired or unknown code says why and keeps the bag as it was",
  "Removing the code restores the total",
];

/** The bag once coupon codes work: the code applied as a banner and the discount on its own line. */
async function cartAfter(t) {
  const dir = join(t.work, "frames-after", "cart");
  mkdirSync(dir, { recursive: true });
  const applied =
    '<div class="row between" style="margin-top:16px;padding:14px 16px;border-radius:12px;background:#2f5d50;color:#fff"><span><b>AUTUMN15 applied</b><div class="small" style="opacity:.8">15% off knitwear · you save $32.10</div></span><a class="btn ghost" style="height:34px">Remove</a></div>';
  const html = screens
    .cart()
    .replace(/<div class="row" style="padding-top:16px">.*?Apply<\/a><\/div>/, applied)
    .replace("$231.12", "$199.02")
    .replace('<span class="muted">Delivery</span>', '<span style="color:#2f5d50;font-weight:600">AUTUMN15</span><span style="color:#2f5d50;font-weight:600">−$32.10</span></div><div class="row between" style="padding:6px 0"><span class="muted">Delivery</span>');
  const page = await t.context.newPage();
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.setContent(html);
  await page.screenshot({ path: join(dir, "0.jpg"), type: "jpeg", quality: 82 });
  await page.close();
  return dir;
}

/** The agent's next run on the coupon feature: it finishes the spec, and points the cart's journey at the new look. */
function finishCoupon(t, after) {
  const mapPath = join(t.repo, "threadline", "map.json");
  const map = JSON.parse(readFileSync(mapPath, "utf8"));
  for (const s of map.areas.flatMap((a) => a.screens)) if (s.id === "cart") for (const j of s.journeys) j.command = j.command.replace(/--frames \S+/, `--frames ${after}`);
  const text = `Expired and unknown codes now say why and leave the bag alone, and removing a code restores the total. The cart checks pass.\n\`\`\`criteria\n${JSON.stringify(CRITERIA.map((criterion) => ({ criterion, status: "done" })))}\n\`\`\``;
  t.scenario([
    {
      mode: "edit",
      match: "expired codes",
      sleep_ms: 600,
      step_ms: 650,
      usage: { input: 38_200, output: 2_600 },
      cost: 0.47,
      plan: ["Read the pricing service errors", "Say why an expired code fails", "Restore the total when the code is removed", "Run the cart checks"],
      plan_done: ["completed", "completed", "completed", "completed"],
      tools: [
        { name: "Read", target: "src/cart/codes.ts", first: true },
        { name: "Grep", target: "expired|validUntil", first: true },
        { name: "Bash", target: "npm test -- cart" },
      ],
      edits: {
        "src/cart/codes.ts": "export const codes = { AUTUMN15: { off: 0.15, until: '2026-11-30' } };\nexport const find = (c) => codes[c.toUpperCase()];\nexport const why = (c) => (find(c) ? 'expired' : 'unknown');\n",
        "src/cart/Coupon.tsx": "import { find, why } from './codes';\n\nexport function Coupon() {\n  return null;\n}\n\nexport const label = (code) => code.toUpperCase();\nexport const message = (code) => (find(code) ? null : `This code is ${why(code)}`);\n",
        "threadline/map.json": JSON.stringify(map, null, 2) + "\n",
      },
      text,
      result: text,
    },
  ]);
}

/** Recorded frames, each with how long it stays on screen. */
class Reel {
  constructor(page, dir) {
    Object.assign(this, { page, dir, frames: [] });
    mkdirSync(dir, { recursive: true });
  }
  async snap() {
    const file = join(this.dir, `${String(this.frames.length).padStart(4, "0")}.png`);
    await this.page.screenshot({ path: file, animations: "disabled" });
    return file;
  }
  async hold(ms) {
    this.frames.push({ file: await this.snap(), ms });
  }
  /** Frames as fast as screenshots come, for `ms` of real time or until `done()`; each frame lasts as long as it took. */
  async film(ms, done) {
    const end = Date.now() + ms;
    let last = Date.now();
    while (Date.now() < end) {
      const file = await this.snap();
      const now = Date.now();
      this.frames.push({ file, ms: now - last });
      last = now;
      if (done && (await done())) break;
    }
  }
  gif(path, width = 1280, fps = 12) {
    const list = join(this.dir, "list.txt");
    const lines = this.frames.flatMap((f) => [`file '${f.file}'`, `duration ${(f.ms / 1000).toFixed(3)}`]);
    writeFileSync(list, [...lines, `file '${this.frames.at(-1).file}'`].join("\n") + "\n");
    const graph = `fps=${fps},scale=${width}:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=256:stats_mode=full[p];[b][p]paletteuse=dither=sierra2_4a:diff_mode=rectangle`;
    execFileSync("ffmpeg", ["-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", list, "-vf", graph, "-loop", "0", path]);
  }
}

/** An 8-bit PNG: screenshots of a flat UI lose nothing you can see and shrink by about two thirds. */
function shrink(path) {
  const tmp = `${path}.tmp.png`;
  execFileSync("ffmpeg", ["-y", "-loglevel", "error", "-i", path, "-vf", "split[a][b];[a]palettegen=max_colors=256:reserve_transparent=0[p];[b][p]paletteuse=dither=none", "-compression_level", "9", tmp]);
  if (statSync(tmp).size < statSync(path).size) renameSync(tmp, path);
  else rmSync(tmp);
}

const kb = (p) => `${Math.round(statSync(p).size / 1024)} KB`;

/** A page of its own on the same app, set to `repo` with the Brief and Done read as of a working day. */
async function openPage(browser, ui, info, size, scale) {
  const context = await browser.newContext({ viewport: size, deviceScaleFactor: scale, colorScheme: "light", locale: "en-US" });
  await context.addInitScript({ path: join(E2E, "lib", "shim.js") });
  const page = await context.newPage();
  page.setDefaultTimeout(15_000);
  await page.goto(ui.url, { timeout: 60_000 });
  await page.evaluate((info) => {
    localStorage.setItem("threadline.repo", JSON.stringify(info));
    localStorage.setItem("threadline.guide.v2", "closed");
    localStorage.setItem("threadline.theme", "light");
    localStorage.setItem("threadline.brief.seen", String(Date.now() - 6 * 3600_000));
    localStorage.setItem("threadline.done", JSON.stringify({ since: 0, marks: {}, archived: [] }));
  }, info);
  const go = async (view, tab) => {
    await page.evaluate(
      ([repo, view, tab]) => {
        localStorage.setItem(`threadline.view.${repo}`, JSON.stringify(view));
        if (tab) {
          localStorage.setItem(`threadline.tab.${repo}.${view.id}`, tab);
          localStorage.setItem(`threadline.tabNeed.${repo}.${view.id}`, "*");
        }
      },
      [info.path, view, tab],
    );
    await page.reload();
    await page.getByRole("button", { name: "Features", exact: true }).first().waitFor({ timeout: 20_000 });
    await page.waitForLoadState("networkidle").catch(() => undefined);
    await page.waitForTimeout(900);
  };
  return { context, page, go };
}

const stage = (page, name) => page.getByRole("tablist", { name: "Stages" }).getByRole("tab", { name: new RegExp(name) });

async function hero(t, ui, info, ids) {
  const { context, page, go } = await openPage(t.browser, ui, info, { width: 1280, height: 800 }, 1);
  const reel = new Reel(page, join(t.work, "reel"));
  const id = ids.coupon;
  const settle = () => page.waitForTimeout(500);

  await go({ name: "feature", id }, "spec");
  await reel.hold(2200);

  await stage(page, "Build").click();
  await settle();
  await reel.hold(600);
  const box = page.locator("#composer");
  await box.click();
  for (const word of ASK.split(" ")) {
    await box.pressSequentially(`${word} `, { delay: 12 });
    await reel.hold(90);
  }
  await reel.hold(500);
  await box.press("Enter");
  await reel.film(14_000, async () => {
    const f = await t.rpc("feature.get", { repo: t.repo, id });
    return f.last_run && !f.last_run.running;
  });
  await settle();
  await reel.hold(1500);

  await page.getByRole("tab", { name: /^Changes/ }).first().click();
  await settle();
  await reel.hold(2500);

  await t.until(async () => {
    const s = await t.rpc("qa.screens", { repo: t.repo, id });
    return s.screens.some((x) => x.id === "cart" && x.visual?.kind === "changed" && !x.after?.running);
  }, { timeout: 30_000, what: "the cart to be compared" });
  await stage(page, "Checks").click();
  await settle();
  await reel.hold(600);
  await page.getByRole("button", { name: "Run checks" }).last().click();
  await reel.film(8000, async () => (await page.getByText("Passed", { exact: true }).count()) > 0);
  await settle();
  await reel.hold(2200);

  await go({ name: "map" });
  await reel.hold(2400);
  await page.getByRole("button", { name: `Compare Cart before and after ${id}` }).click();
  const dialog = page.getByRole("dialog", { name: /^Compare / });
  await dialog.getByRole("img", { name: /^After/ }).waitFor();
  await page.waitForTimeout(700);
  await reel.hold(2600);
  await dialog.getByRole("radio", { name: /Overlay/ }).click();
  await dialog.getByText(/changed area/).waitFor();
  await page.waitForTimeout(600);
  await page.evaluate(() => document.activeElement?.blur());
  await reel.hold(2800);
  await page.keyboard.press("Escape");

  await go({ name: "feature", id }, "ship");
  await reel.hold(2400);

  const file = join(out, "hero.gif");
  reel.gif(file);
  console.log(`  ${file} · ${kb(file)} · ${(reel.frames.reduce((n, f) => n + f.ms, 0) / 1000).toFixed(1)}s`);
  await context.close();
}

/** Finishes the coupon feature without filming it, for when only the stills are wanted. */
async function finishQuietly(t, id) {
  await t.rpc("message.send", { repo: t.repo, id, text: ASK, agent: null, allow_commands: null, attachments: [] });
  await t.idle(id);
  await t.until(async () => {
    const s = await t.rpc("qa.screens", { repo: t.repo, id });
    return s.screens.some((x) => x.id === "cart" && x.visual?.kind === "changed" && !x.after?.running);
  }, { timeout: 30_000, what: "the cart to be compared" });
  await t.rpc("checks.run", { repo: t.repo, id, command: "npm test" });
  await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id })).checks?.ok, { timeout: 30_000, what: "the checks to pass" });
}

async function stills(t, ui, info, ids) {
  const { context, page, go } = await openPage(t.browser, ui, info, { width: 1440, height: 900 }, 2);
  const id = ids.coupon;
  const save = async (name) => {
    const file = join(out, `${name}.png`);
    await page.screenshot({ path: file, animations: "disabled" });
    shrink(file);
    console.log(`  ${file} · ${kb(file)}`);
  };
  if (wants("spec")) {
    await go({ name: "feature", id }, "spec");
    await save("spec");
  }
  if (wants("build")) {
    await go({ name: "feature", id }, "changes");
    await page.getByRole("tab", { name: /^Changes/ }).first().click();
    await page.waitForTimeout(800);
    await save("build");
  }
  if (wants("map")) {
    await go({ name: "map" });
    await save("map");
  }
  if (wants("compare")) {
    await go({ name: "map" });
    await page.getByRole("button", { name: `Compare Cart before and after ${id}` }).click();
    const dialog = page.getByRole("dialog", { name: /^Compare / });
    await dialog.getByRole("img", { name: /^After/ }).waitFor();
    await page.waitForTimeout(800);
    await save("compare");
    await page.keyboard.press("Escape");
  }
  if (wants("brief")) {
    await go({ name: "brief" });
    await save("brief");
  }
  if (wants("review")) {
    await go({ name: "done" });
    await page.getByRole("button", { name: "Review one by one" }).click();
    await page.getByRole("article", { name: new RegExp(`^${id} · `) }).getByRole("region", { name: "Screens this changed" }).waitFor();
    await page.waitForTimeout(1200);
    await save("review");
  }
  if (wants("ship")) {
    await go({ name: "feature", id }, "ship");
    await save("ship");
  }
  await context.close();
}

daemonBinary();
const { chromium } = await import("playwright");
const daemon = await startDaemon({ dataDir, env, log: join(work, "daemon.log") });
const ui = await startUi({ client: daemon.client, port: Number(option("--port") ?? 1487), dataDir });
const browser = await chromium.launch({ headless: true, args: ["--hide-scrollbars"] });
const evidence = { begin() {}, add() {}, file: (n) => `${n}.png`, dir: work };
try {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2, colorScheme: "light", locale: "en-US" });
  await context.addInitScript({ path: join(E2E, "lib", "shim.js") });
  const page = await context.newPage();
  page.setDefaultTimeout(15_000);
  await page.goto(ui.url, { timeout: 60_000 });
  const t = new Journey({ name: "showcase", page, context, client: daemon.client, work, fakeDir, evidence, ui, home });
  t.browser = browser;
  t.fixture = (name = "shop", opts = {}) => makeRepo(join(work, "repos", "northwind"), name, opts);
  console.log("showcase: building Northwind");
  const { ids } = await richShop(t);
  git(t.repo, "remote", "add", "origin", "git@github.com:northwind/shop.git");
  t.gh({ auth: true });
  const after = await cartAfter(t);
  finishCoupon(t, after);
  const info = await t.rpc("repo.open", { path: t.repo });
  if (argv.includes("--serve")) {
    console.log(JSON.stringify({ url: ui.url, repo: t.repo, ids, work }));
    await new Promise(() => {});
  }
  if (wants("hero")) await hero(t, ui, info, ids);
  else await finishQuietly(t, ids.coupon);
  await stills(t, ui, info, ids);
  if (t.problems.length) console.log(`page errors: ${t.problems.slice(0, 3).join(" | ")}`);
} catch (e) {
  console.error(`showcase failed: ${e?.stack ?? e}`);
  process.exitCode = 1;
} finally {
  await browser.close().catch(() => undefined);
  await ui.server.close().catch(() => undefined);
  await stopDaemon(daemon);
  if (!argv.includes("--keep")) rmSync(work, { recursive: true, force: true });
  else console.log(`kept ${work}`);
}
process.exit();
