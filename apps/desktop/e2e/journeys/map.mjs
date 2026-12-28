import { spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { join } from "node:path";
import { macCalls, pretendAndroid, pretendMac, SIM_UDID } from "../lib/mac.mjs";
import { FIXTURES, ROOT } from "../lib/paths.mjs";
import { headlessChromium } from "../lib/chromium.mjs";
import { batchDone, fleet, makeFrames } from "../lib/fleet.mjs";
import { measureFps, measureUnits } from "../lib/stream.mjs";
import { git } from "../lib/repo.mjs";
import { showcase, snap } from "../lib/showcase.mjs";
import { BEFORE_AFTER } from "../lib/beforeAfter.mjs";

const DOCKER_OFF = "Docker off: ask then start it";
const DOCKER_MISSING = "Docker missing: install it first";
const ALWAYS = "Always start Docker for this repository";
const SIMULATOR = "The simulator shut down";
const HELPER = "The simulator's control helper stopped";
const NEEDS = "A journey command names what it needs";
const SIM_VIDEO = "Watch a simulator run as video";
const READY_DOCKER = "Get ready: Docker off is asked once before Run all";
const READY_HEAL = "Run all pauses when a helper dies and goes on";
const READY_INSTALL = "Get ready: a missing tool is offered for install";
const READY_PORT = "Get ready: another checkout's server holds the port";
const READY_AUTO = "Get ready: Docker starts without asking by default";
const READY_AGAIN = "A single run whose helper dies runs again by itself";
const PHOTOS = "See the web app's real screens on the map";
const ACCOUNT = "Sign in to the web app with a test account";
const BIGGER = "See the device bigger: resize then focus then pop out";
const ANDROID_RUN = "Run journeys on an Android emulator";

// Blocker journeys run on a pretend Mac (fakes/mac): nothing real starts, installs or opens.
export const env = ({ fakeDir, journey }) => {
  if (journey === PHOTOS || journey === ACCOUNT) return { THREADLINE_CHROME: headlessChromium() };
  if (journey === DOCKER_OFF || journey === ALWAYS) return pretendMac({ fakeDir, tools: ["docker"], apps: ["Docker"], state: { docker: "stopped" } });
  if (journey === DOCKER_MISSING) return pretendMac({ fakeDir, tools: ["brew"], apps: ["Docker"], state: {} });
  if (journey === SIMULATOR) return pretendMac({ fakeDir, state: { simulator: "shutdown" } });
  if (journey === HELPER) return pretendMac({ fakeDir, tools: ["idb_companion"], state: { simulator: "booted" } });
  if (journey === NEEDS) return pretendMac({ fakeDir });
  if (journey === SIM_VIDEO || journey === BIGGER) return pretendMac({ fakeDir, tools: ["idb"], state: { simulator: "booted" } });
  if (journey === READY_DOCKER || journey === READY_AUTO) return pretendMac({ fakeDir, tools: ["docker"], apps: ["Docker"], state: { docker: "stopped", docker_start_ms: process.env.READY_SHOTS ? 12_000 : 3000 } });
  if (journey === READY_HEAL || journey === READY_AGAIN) return pretendMac({ fakeDir, tools: ["idb_companion"], state: { simulator: "booted", companion_start_ms: process.env.READY_SHOTS ? 15_000 : 3000 } });
  if (journey === READY_INSTALL) return pretendMac({ fakeDir, tools: ["brew"] });
  if (journey === ANDROID_RUN) return { ...pretendAndroid({ fakeDir, has: ["sdk", "adb", "emulator", "image", "avd"], state: { android: "off", android_boot_ms: 1000 } }), THREADLINE_PACKAGE: "com.acme.shop" };
  return {};
};

const SHOP_MAP = (command) => ({
  areas: [{ name: "Shop", screens: [{ id: "home", name: "Home", route: "/", files: ["index.html", "src/cart.js"], journeys: [{ name: "Add to cart", steps: ["Open the page"], pass_when: "The cart says 1 item", watch_out: "", command }] }] }],
});

const manifest = (status, detail = "", needs) => `cat > "$THREADLINE_RUN_DIR/manifest.json" <<'JSON'\n${JSON.stringify({ steps: [{ journey: "Add to cart", name: "Open the page", status, detail }], ...(needs ? { needs } : {}) })}\nJSON\n`;

/** A shop whose Home journey passes only when `ready` (a shell test) does, printing `failure` otherwise, like a real harness would. */
function blockedShop(t, { ready, failure, needs, extra = {} }) {
  const script = `#!/bin/sh\nif ${ready}; then\n${manifest("pass")}echo "home: 1 step passed"\nexit 0\nfi\n${failure}\n${manifest("fail", "Couldn’t get ready", needs)}exit 1\n`;
  return t.fixture("shop", { files: { "threadline/map.json": SHOP_MAP("sh journeys/needs.sh"), "journeys/needs.sh": script, ...extra } });
}

/** These journeys show the cards a person answers, so the repository asks before fixing the Mac. */
const askFirst = (t) => t.rpc("map.set_ready_settings", { repo: t.repo, settings: { fix_without_asking: false, install_without_asking: false } });

const runPanel = (t) => t.page.getByRole("complementary").filter({ has: t.page.getByRole("separator", { name: "Resize the run panel" }) });

const card = (t, title) => t.page.getByRole("complementary").getByText(title, { exact: true });

async function runHome(t) {
  await t.tap(t.page.getByRole("button", { name: "Run", exact: true }));
}

async function passesAgain(t) {
  await t.until(async () => {
    const runs = await t.rpc("map.runs", { repo: t.repo, screen: "home", feature: null });
    return runs[0]?.finished_ms && runs[0].exit_code === 0 && runs.length >= 2;
  }, { timeout: 30_000, what: "Home to run again and pass" });
  await t.see(t.page.getByText("Passing", { exact: true }).first(), 15_000);
}

async function passingRun(t) {
  await t.rpc("map.run", { repo: t.repo, screen: "home" });
  await t.until(async () => {
    const runs = await t.rpc("map.runs", { repo: t.repo, screen: "home", feature: null });
    return runs.some((r) => r.finished_ms && r.exit_code === 0);
  }, { what: "the home run to pass" });
}

const shopScreen = (id, name, route, files, command, journey = "Add to cart") => ({
  id, name, route, files, journeys: [{ name: journey, steps: ["Open the page"], pass_when: "It passes", watch_out: "", command }],
});

/** Commits on the repository's main branch, the way a teammate's merge lands. */
function land(repo, message, files, drop = []) {
  for (const [p, body] of Object.entries(files)) writeFileSync(join(repo, p), body);
  for (const p of drop) retried(() => git(repo, "rm", "-q", p));
  retried(() => git(repo, "add", "-A"));
  retried(() => git(repo, "commit", "-q", "-m", message));
}

/** A person's git command, retried while the background service briefly holds the index. */
function retried(fn) {
  for (let i = 0; ; i++) {
    try {
      return fn();
    } catch (e) {
      if (i >= 20 || !String(e.message).includes("index.lock")) throw e;
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 100);
    }
  }
}

/** The map took note of where the code is, so the next commit is a change. */
async function followed(t) {
  await t.until(async () => (await t.rpc("map.follow", { repo: t.repo })).follows, { what: "the map to follow the code" });
}

const UPDATE = "Update a broken journey";
const STALE = "Run against stale code";
const NO_JOURNEY = "A screen with no journey file";

/** A shop whose origin is a bare folder two commits ahead of its detached checkout. */
function behindShop(t) {
  const repo = t.fixture();
  const bare = join(t.work, "remotes", `${repo.split("/").pop()}.git`);
  mkdirSync(bare, { recursive: true });
  git(bare, "init", "-q", "--bare", "-b", "main");
  git(repo, "remote", "add", "origin", bare);
  land(repo, "Rename the cart", { "src/cart.js": "export const label = 'Bag';\n" });
  land(repo, "Add a footer", { "index.html": readFileSync(join(repo, "index.html"), "utf8") + "<!-- footer -->\n" });
  git(repo, "push", "-q", "-u", "origin", "main");
  git(repo, "checkout", "-q", "--detach", "HEAD~2");
  return { repo, bare };
}
const SPARSE = "The sparse map adds up and follows its code";
const SHIPPED = "Shipping a feature updates the map";
const BRANCHES = "The map kept on this Mac follows the branch";
const FOLLOWS = "The map follows new commits";
const OWN_COMMIT = "Map updates commit on their own";
const LINKED = "Click from one screen to the next";
const GLANCE = "Every screen at a glance";

/** Clicks the first match when there is one; the screenshots run against older screens too. */
async function tapIf(locator) {
  if (await locator.count()) await locator.first().click();
}


/** A feature-qa style harness: `ready --json` says what is up, `prepare` starts the local server once Docker answers, `run` passes only when both are up. */
const READY_CTL = [
  "#!/usr/bin/env node",
  'import { execFileSync } from "node:child_process";',
  'import { existsSync, mkdirSync, writeFileSync } from "node:fs";',
  'import { join } from "node:path";',
  "const [, , , verb, screen] = process.argv;",
  'const docker = () => { try { execFileSync("docker", ["info"], { stdio: "ignore" }); return true; } catch { return false; } };',
  'const server = () => existsSync(".server-up");',
  'if (verb === "ready") {',
  '  console.log(JSON.stringify({ version: 1, items: [{ id: "docker", title: "Docker Desktop", detail: "The database needs it.", ready: docker(), consent: true, wait: 30 }, { id: "backend", title: "Local server (18080)", ready: server(), wait: 20 }] }));',
  "  process.exit(0);",
  "}",
  'if (verb === "prepare") {',
  '  if (!docker()) { console.log("FAIL 로컬 서버을(를) 준비하지 못함: Docker가 꺼져 있음"); process.exit(1); }',
  '  console.log("로컬 서버 켜는 중…");',
  "  await new Promise((r) => setTimeout(r, 2500));",
  '  writeFileSync(".server-up", "");',
  '  console.log("준비됨  로컬 서버 (3초)");',
  "  process.exit(0);",
  "}",
  "const ok = docker() && server();",
  "const dir = process.env.THREADLINE_RUN_DIR;",
  'if (dir) { mkdirSync(dir, { recursive: true }); writeFileSync(join(dir, "manifest.json"), JSON.stringify({ steps: [{ journey: screen, name: "Open it", status: ok ? "pass" : "fail", detail: ok ? "" : "connect ECONNREFUSED 127.0.0.1:18080" }] })); }',
  "process.exit(ok ? 0 : 1);",
].join("\n");

const readyScreen = (id, name, command) => ({ id, name, route: `/${id}`, files: [`src/${id}.js`], journeys: [{ name: "Open it", steps: ["Open it"], pass_when: "It opens", watch_out: "", command }] });

/** With READY_SHOTS set, a screenshot of the page in this state, in light and dark. */
async function readyShot(t, name, back) {
  const dir = process.env.READY_SHOTS;
  if (!dir) return;
  mkdirSync(dir, { recursive: true });
  for (const theme of ["light", "dark"]) {
    await t.theme(theme);
    await back();
    await t.page.waitForTimeout(500);
    await t.page.screenshot({ path: join(dir, `${name}-${theme}.png`) });
  }
  await t.theme("light");
  await back();
}

const readyPanel = (t) => t.page.getByRole("alert").or(t.page.getByRole("status")).filter({ has: t.page.getByRole("list", { name: /What the runs need|실행에 필요한 것/ }) });

// why: installing Docker is offered only on macOS, and READY_PORT reads the real listener with lsof and ps, as the Mac has them.
export const macOnly = [DOCKER_MISSING, READY_PORT];

/** The adb starter Threadline writes, with a few steps for the shop's Home journey. */
function androidShop(t) {
  const steps = ['    "Add to cart")', '      step "Taps the first product" tap 200 400', '      step "Adds it to the cart" tap 200 700', "      pause 10", '      step "Opens the cart" key BACK', "      ;;"].join("\n");
  const script = readFileSync(join(ROOT, "crates/tl-core/src/starters/android.sh"), "utf8").replace("__PACKAGE__", "com.acme.shop").replace("__SCHEME__", "").replace("    *) ;;", `${steps}\n    *) ;;`);
  return t.fixture("shop", { files: { "threadline/map.json": SHOP_MAP("bash threadline/journeys/android.sh"), "threadline/journeys/android.sh": script, "threadline/config.json": { platform: "android" } } });
}

export default {
  [GLANCE]: async (t) => {
    await t.step("A shop with eight screens, their runs and two features", async () => {
      await showcase(t);
      await t.page.reload();
      await t.see("8 screens", 15_000);
    });
    if (process.env.MAP_SHOTS) {
      await t.step("Screenshots", async () => {
        const grid = async () => {
          await t.see("8 screens", 15_000);
          await tapIf(t.page.getByRole("radio", { name: "Grid" }));
        };
        await snap(t, "map-grid", grid);
        await snap(t, "map-list", async () => {
          await t.see("8 screens", 15_000);
          await tapIf(t.page.getByRole("radio", { name: "List" }));
        });
        await snap(t, "map-screen-features", async () => {
          await grid();
          await t.page.getByRole("button", { name: /^Cart/ }).first().click();
          await t.page.getByText(/Features that changed (it|this screen)/).first().scrollIntoViewIfNeeded();
        });
        await t.page.evaluate(() => localStorage.removeItem("threadline.mapLayout"));
        await t.page.reload();
      });
    }
    await t.step("Each screen is a card with its screenshot", async () => {
      const names = ["Products", "Product detail", "Cart", "Checkout", "Order placed", "Sign in", "Settings", "Wishlist"];
      for (const n of names) await t.see(t.page.getByRole("button", { name: new RegExp(`^${n}`) }).first());
      const shots = await t.page.locator("ul img").count();
      if (shots < 6) throw new Error(`only ${shots} screenshots on the cards`);
      const areas = await t.page.getByRole("heading", { level: 2 }).allInnerTexts();
      if (!areas.some((a) => a.startsWith("Wishlist")) || areas.some((a) => a.includes(".html"))) throw new Error(`areas: ${areas.join(", ")}`);
    });
    await t.step("Each card says its state in a word or a count", async () => {
      for (const s of ["5/5", "2/3", "3/3", "2/2", "Out of date", "New", "No journey"]) await t.see(t.page.getByText(s, { exact: true }).first());
    });
    await t.step("A card opens the screen with the features that changed it", async () => {
      await t.tap(t.page.getByRole("button", { name: /^Cart/ }).first());
      const panel = t.page.getByRole("region", { name: "Cart" });
      await t.see(panel.getByText("Features that changed it"));
      await t.see(panel.getByRole("button", { name: /FEAT-1.*Free shipping over \$50/ }));
      await t.see(panel.getByRole("tab", { name: "Runs" }));
    });
    await t.step("Run, Keep and Update journey stay on the cards", async () => {
      await t.see(t.page.getByRole("button", { name: "Run", exact: true }).first());
      await t.tap(t.page.getByRole("button", { name: /^Cart/ }).first());
      if (await t.page.getByRole("region", { name: "Cart" }).count()) throw new Error("the card didn't close its panel");
    });
    await t.step("The list view is remembered", async () => {
      await t.tap(t.page.getByRole("radio", { name: "List" }));
      await t.see(t.page.getByRole("button", { name: /^Products/ }).first());
      await t.see("1 journey");
      await t.page.reload();
      await t.see("8 screens", 15_000);
      if ((await t.page.getByRole("radio", { name: "List" }).getAttribute("aria-checked")) !== "true") throw new Error("the list view wasn't kept");
      await t.tap(t.page.getByRole("radio", { name: "Grid" }));
    });
    await t.step("Dark and Korean", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.see("화면 8개", 15_000);
      await t.see(t.page.getByText("변경 후 미확인", { exact: true }).first());
      await t.see(t.page.getByRole("radio", { name: "격자" }));
    });
  },

  [STALE]: async (t) => {
    const { repo } = behindShop(t);
    await t.open(repo, { name: "map" });
    await askFirst(t);
    await t.open(repo, { name: "map" });
    const card = () => t.page.getByRole("alert").filter({ hasText: /commits? behind origin\/main/ });
    await t.step("Run on a detached checkout two commits behind", async () => {
      await runHome(t);
      await t.see(card().getByText("The code here is 2 commits behind origin/main"), 20_000);
      await t.see(card().getByText("This checkout isn’t on a branch. A run now tests old code."));
      const runs = await t.rpc("map.runs", { repo: t.repo, screen: "home", feature: null });
      if (runs.length) throw new Error("the run started before anyone answered");
    });
    await t.step("Update to latest, then it runs", async () => {
      await t.tap(card().getByRole("button", { name: "Update to latest" }));
      await t.see(t.page.getByText("Passing", { exact: true }).first(), 20_000);
      if (git(repo, "rev-parse", "HEAD") !== git(repo, "rev-parse", "origin/main")) throw new Error("the checkout wasn't moved to origin/main");
    });
    await t.step("A dirty checkout isn't touched", async () => {
      git(repo, "checkout", "-q", "--detach", "HEAD~1");
      writeFileSync(join(repo, "src/cart.js"), "export const label = 'Mine';\n");
      await runHome(t);
      await t.see(card().getByText(/uncommitted changes here/), 20_000);
      if ((await card().getByRole("button", { name: "Update to latest" }).count()) !== 0) throw new Error("Update offered on a dirty tree");
    });
    await t.step("Dark and Korean", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.tap(t.page.getByRole("button", { name: "실행", exact: true }));
      await t.see(t.page.getByText("코드가 origin/main보다 커밋 1개 뒤처짐"), 20_000);
    });
    await t.step("Run anyway runs the old code", async () => {
      await t.lang("en");
      await t.theme("light");
      await runHome(t);
      await t.tap(t.page.getByRole("alert").getByRole("button", { name: "Run anyway" }));
      await t.until(async () => (await t.rpc("map.runs", { repo: t.repo, screen: "home", feature: null })).length >= 2, { what: "the second run" });
      if (readFileSync(join(repo, "src/cart.js"), "utf8") !== "export const label = 'Mine';\n") throw new Error("the dirty change was touched");
    });
    await t.step("With Fix the Mac without asking it catches up by itself and says what it tested", async () => {
      git(repo, "checkout", "-q", "--", "src/cart.js");
      git(repo, "checkout", "-q", "--detach", "origin/main~1");
      await t.rpc("map.set_ready_settings", { repo: t.repo, settings: { fix_without_asking: true, install_without_asking: false } });
      await t.open(repo, { name: "map" });
      await runHome(t);
      await t.until(async () => git(repo, "rev-parse", "HEAD") === git(repo, "rev-parse", "origin/main"), { what: "the checkout to catch up" });
      const head = git(repo, "rev-parse", "--short=7", "HEAD");
      await t.see(runPanel(t).getByText(`Tested ${head} · Add a footer`), 20_000);
      if (await card().count()) throw new Error("asked although the setting is on");
      await t.tap(t.page.getByText(/^Fixed on the Mac/));
      await t.see(t.page.getByText(/Updated to latest/).first());
    });
  },

  [NO_JOURNEY]: async (t) => {
    const map = { areas: [{ name: "Shop", screens: [shopScreen("home", "Home", "/", ["index.html"], "node journeys/home.mjs"), shopScreen("extra", "Screens extra", "/extra", ["src/extra.js"], "node journeys/screens-extra.mjs", "Extra screens"), shopScreen("deps", "Packages", "/deps", ["src/deps.js"], "node journeys/deps.mjs", "Needs a package")] }] };
    await t.open(t.fixture("shop", { files: { "threadline/map.json": map, "journeys/deps.mjs": 'import "a-package-nobody-installed";\n' } }), { name: "map" });
    await t.step("Run all", async () => {
      await t.tap(t.page.getByRole("button", { name: "Run all", exact: true }));
      await t.until(async () => (await t.rpc("map.get", { repo: t.repo })).queue.batch?.finished_ms, { timeout: 40_000, what: "Run all to finish" });
    });
    await t.step("The screen without its journey file says No journey, not failing", async () => {
      await t.see(t.page.getByText("No journey", { exact: true }), 10_000);
      await t.see(t.page.getByText(/1 skipped/));
      const view = await t.rpc("map.get", { repo: t.repo });
      const extra = view.screens.find((s) => s.id === "extra");
      if (extra.health !== "no_journey") throw new Error(`extra is ${extra.health}`);
      if (view.queue.batch.items.find((i) => i.screen === "extra").outcome !== "skipped") throw new Error("Run all counted it");
    });
    await t.step("A journey whose package isn't installed fails instead of being skipped", async () => {
      const view = await t.rpc("map.get", { repo: t.repo });
      const deps = view.screens.find((s) => s.id === "deps");
      if (deps.health === "no_journey") throw new Error("a missing package was taken for a missing journey file");
      if (view.queue.batch.items.find((i) => i.screen === "deps").outcome !== "failed") throw new Error("Run all skipped it");
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.see(t.page.getByText("사용 흐름 파일 없음", { exact: true }));
    });
  },

  [SPARSE]: async (t) => {
    // The journey looks at the screen's own file, so it fails when the screen breaks and for no other reason.
    const look = [
      'import { readFileSync, writeFileSync } from "node:fs";',
      'const button = readFileSync("mobile/src/app/payment-methods.tsx", "utf8").includes("카드 추가");',
      'const steps = [{ journey: "카드를 더한다", name: "결제 수단 열기", status: "pass" }, { journey: "카드를 더한다", name: "카드 추가 누르기", status: button ? "pass" : "fail", detail: button ? "" : "카드 추가 버튼이 없어요" }];',
      'writeFileSync(`${process.env.THREADLINE_RUN_DIR}/manifest.json`, JSON.stringify({ steps }));',
      "process.exit(button ? 0 : 1);",
    ].join("\n");
    const screen = "export default function PaymentMethods() {\n  return <Button title=\"카드 추가\" />;\n}\n";
    const saved = JSON.parse(readFileSync(join(FIXTURES, "pocket/threadline/map.json"), "utf8"));
    const card = saved.areas.flatMap((a) => a.screens).find((s) => s.id === "payment-methods");
    card.journeys = [{ name: "카드를 더한다", steps: ["결제 수단 열기", "카드 추가 누르기"], pass_when: "카드가 목록에 있다", watch_out: "", command: "node journeys/look.mjs" }];
    const repo = t.fixture("pocket", { files: { "threadline/map.json": saved, "journeys/look.mjs": look, "mobile/src/app/payment-methods.tsx": screen } });
    const total = saved.areas.reduce((n, a) => n + a.screens.length, 0);
    const tile = (name) => t.page.getByRole("listitem").filter({ hasText: name }).first();
    await t.open(repo, { name: "map" });
    await t.lang("ko");
    await followed(t);
    for (const [width, height] of [[1440, 900], [1728, 1084]]) {
      await t.step(`${width}×${height}: the headline is the number of cards, and each opens itself`, async () => {
        await t.page.setViewportSize({ width, height });
        await t.see(t.page.getByRole("heading", { name: `화면 ${total}개`, exact: true }));
        for (const a of saved.areas) {
          const cards = t.page.getByRole("region", { name: a.name, exact: true }).getByRole("button", { expanded: false }).filter({ has: t.page.locator("code") });
          if ((await cards.count()) !== a.screens.length) throw new Error(`${a.name} shows ${await cards.count()} of ${a.screens.length} screens`);
        }
        for (const s of saved.areas.map((a) => a.screens[0])) {
          await t.tap(t.page.getByRole("button", { expanded: false }).filter({ has: t.page.locator("code", { hasText: new RegExp(`^${s.route.replace(/[[\]]/g, "\\$&")}$`) }) }));
          await t.see(t.page.getByRole("region", { name: s.name, exact: true }));
          await t.tap(t.page.getByRole("region", { name: s.name, exact: true }).getByRole("button", { name: "닫기", exact: true }));
        }
      });
    }
    const ran = async () => {
      const before = (await t.rpc("map.runs", { repo: t.repo, screen: "payment-methods" }))[0]?.id;
      await t.rpc("map.run", { repo: t.repo, screen: "payment-methods" });
      return t.until(async () => {
        const run = (await t.rpc("map.runs", { repo: t.repo, screen: "payment-methods" }))[0];
        return run && run.id !== before && run.finished_ms ? run : null;
      }, { what: "the run to end" });
    };
    await t.step("Its journey passes", async () => {
      await ran();
      await t.see(tile("Payment methods").getByText("2/2"));
    });
    await t.step("A commit breaks one screen and adds another: only those two are marked", async () => {
      land(repo, "카드 추가를 옮기고 선물함을 더한다", { "mobile/src/app/payment-methods.tsx": screen.replace("카드 추가", "추가"), "mobile/src/app/gift.tsx": "export default function Gift() {\n  return <Text>선물함</Text>;\n}\n" });
      await followed(t);
      await t.page.reload();
      await t.see(t.page.getByText("지도 갱신 · 변경 2개"), 15_000);
      await t.see(t.page.getByRole("heading", { name: `화면 ${total + 1}개`, exact: true }));
      await t.see(t.page.locator("code", { hasText: /^\/gift$/ }));
      const marked = (await t.rpc("map.get", { repo: t.repo })).screens.filter((s) => s.mark || s.out_of_date.length > 0).map((s) => s.id);
      if (marked.sort().join() !== "gift,payment-methods") throw new Error(`marked: ${marked}`);
    });
    await t.step("The broken screen fails its journey at the step that broke", async () => {
      const run = await ran();
      const failed = run.steps.filter((s) => s.status === "fail").map((s) => `${s.name}: ${s.detail}`);
      if (failed.join() !== "카드 추가 누르기: 카드 추가 버튼이 없어요") throw new Error(JSON.stringify(run.steps));
      await t.see(tile("Payment methods").getByText("변경 후 미확인"));
      await t.see(tile("Payment methods").getByText("실패", { exact: true }));
      await t.see(t.page.getByRole("region", { name: "Budget book", exact: true }).getByText("실패 1개", { exact: true }));
      if ((await t.page.getByText("실패 1개", { exact: true }).count()) !== 2) throw new Error("the headline and the area don't both say one screen fails");
    });
    await t.step("Put back, it passes and the marks go", async () => {
      land(repo, "카드 추가를 되돌린다", { "mobile/src/app/payment-methods.tsx": screen });
      await followed(t);
      await ran();
      await t.see(tile("Payment methods").getByText("2/2"));
      const now = (await t.rpc("map.get", { repo: t.repo })).screens.find((s) => s.id === "payment-methods");
      if (now.out_of_date.length > 0 || now.health !== "passing") throw new Error(JSON.stringify(now));
    });
  },

  [SHIPPED]: async (t) => {
    const map = { areas: [{ name: "Shop", screens: [shopScreen("home", "Home", "/", ["index.html", "src/cart.js"], "node journeys/home.mjs"), shopScreen("help", "Help", "/help.html", ["help.html"], "node journeys/home.mjs", "Read help")] }] };
    const repo = t.fixture("shop", { files: { "help.html": "<!doctype html><title>Help</title>\n", "threadline/map.json": map } });
    await t.open(repo, { name: "map" });
    await followed(t);
    let f;
    await t.step("The agent builds a feature in its own folder", async () => {
      t.scenario([{ mode: "edit", once: true, edits: { "deals.html": "<!doctype html><title>Deals</title>\n", "src/cart.js": "export const label = 'Pay less';\n" }, result: "Deals is a page of its own." }]);
      f = await t.feature("Deals page\nA page with this week's deals.");
      await followed(t);
      const now = await t.rpc("map.get", { repo: t.repo });
      if (now.living.updates.length || now.screens.some((s) => s.mark || s.out_of_date.length)) throw new Error("the map moved before the feature shipped");
      if (existsSync(join(repo, "deals.html"))) throw new Error("the agent wrote in the checkout");
    });
    await t.step("Ship it: merge into main", async () => {
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("tab", { name: /Ship/ }));
      await t.tap(t.page.getByRole("button", { name: "Merge into main" }));
      await t.tap(t.page.getByRole("dialog").getByRole("button", { name: "Merge into main" }));
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).shipped, { what: "the merge" });
      if (!git(repo, "log", "--merges", "--format=%s", "main").includes(`Merge ${f.id}`) || !existsSync(join(repo, "deals.html"))) throw new Error(git(repo, "log", "--oneline", "--graph", "-n", "8"));
    });
    await t.step("The map has the new page, and only the changed screen is out of date", async () => {
      await t.nav("Map");
      await followed(t);
      await t.see(t.page.getByText("Map updated · 2 changes"), 20_000);
      await t.see(t.page.getByRole("heading", { name: "3 screens", exact: true }));
      const now = await t.rpc("map.get", { repo: t.repo });
      const said = now.living.updates[0].changes.map((c) => `${c.kind} ${c.screen} ${c.causes.every((x) => x.feature === f.id)}`).sort();
      if (said.join() !== "added deals true,out_of_date home true") throw new Error(said.join());
      const help = now.screens.find((s) => s.id === "help");
      if (help.mark || help.out_of_date.length) throw new Error("Help was marked too");
    });
    await t.step("It is committed with what people wrote still in it", async () => {
      const saved = JSON.parse(git(repo, "show", "HEAD:threadline/map.json")).areas.flatMap((a) => a.screens);
      if (saved.map((s) => s.route).sort().join() !== "/,/deals.html,/help.html" || saved.find((s) => s.id === "home").journeys[0].name !== "Add to cart") throw new Error(JSON.stringify(saved));
      if (!readFileSync(join(repo, "threadline/map-changelog.md"), "utf8").includes("New screen: Deals")) throw new Error("no changelog entry");
      const left = git(repo, "status", "--porcelain", "--", "threadline/map.json", "deals.html", "src");
      if (left) throw new Error(`left uncommitted: ${left}`);
    });
  },

  [BRANCHES]: async (t) => {
    const repo = t.fixture("pocket");
    await t.open(repo, { name: "map" });
    const screens = JSON.parse(readFileSync(join(repo, "threadline/map.json"), "utf8")).areas.flatMap((a) => a.screens).length;
    const shows = async (n) => {
      await followed(t);
      await t.page.reload();
      await t.see(t.page.getByRole("heading", { name: `화면 ${n}개`, exact: true }), 20_000);
    };
    await t.step("The record of a repository moves to this Mac", async () => {
      await t.lang("ko");
      await t.rpc("record.set", { repo: t.repo, mode: "private", committed: "keep" });
      await shows(screens);
    });
    const gift = t.page.getByRole("listitem").filter({ hasText: "/gift" }).first();
    await t.step("On a branch, a new screen joins the map and gets a name", async () => {
      retried(() => git(repo, "checkout", "-q", "-b", "gifts"));
      land(repo, "선물함", { "mobile/src/app/gift.tsx": "export default function Gift() {\n  return <Text>선물함</Text>;\n}\n", "mobile/src/app/categories/index.tsx": "export default function Categories() {\n  return <Text>분류</Text>;\n}\n" });
      await shows(screens + 1);
      const { map } = await t.rpc("map.get", { repo: t.repo });
      Object.assign(map.areas.flatMap((a) => a.screens).find((s) => s.route === "/gift"), { name: "선물함 (매장)", locked: true });
      await t.rpc("map.save", { repo: t.repo, map });
      await t.page.reload();
      await t.see(gift.getByText("선물함 (매장)"));
      await t.see(t.page.getByText("지도 갱신 · 변경 2개"));
    });
    for (const time of ["", " again"]) {
      await t.step(`Back on main it is gone${time}, and nothing is marked`, async () => {
        retried(() => git(repo, "checkout", "-q", "main"));
        await shows(screens);
        if (await t.page.getByText("선물함 (매장)").count()) throw new Error("the branch's screen is still on the map");
        if (await t.page.getByText(/지도 갱신/).count()) throw new Error("the note of the branch still shows");
        const marked = (await t.rpc("map.get", { repo: t.repo })).screens.filter((s) => s.mark || s.out_of_date.length).map((s) => s.id);
        if (marked.length) throw new Error(`marked on main: ${marked}`);
      });
      await t.step(`On the branch it is back${time} with its name`, async () => {
        retried(() => git(repo, "checkout", "-q", "gifts"));
        await shows(screens + 1);
        await t.see(gift.getByText("선물함 (매장)"));
        await t.see(t.page.getByText("지도 갱신 · 변경 2개"));
      });
    }
  },

  [FOLLOWS]: async (t) => {
    const map = { areas: [{ name: "Shop", screens: [shopScreen("home", "Home", "/", ["index.html", "src/cart.js"], "node journeys/home.mjs"), shopScreen("help", "Help", "/help.html", ["help.html"], "node journeys/home.mjs", "Read help")] }] };
    const repo = t.fixture("shop", { files: { "help.html": "<!doctype html><title>Help</title>\n", "threadline/map.json": map } });
    await t.open(repo, { name: "map" });
    await followed(t);
    await t.step("A teammate's commits land on main", async () => {
      land(repo, "Add about, drop help, rename the cart button", { "about.html": "<!doctype html><title>About</title>\n", "src/cart.js": "export const label = 'Pay';\n" }, ["help.html"]);
      await t.page.reload();
      await t.see(t.page.getByText("Map updated · 3 changes"), 15_000);
      await t.see(/from [0-9a-f]{7} Add about/);
    });
    await t.step("Review what changed", async () => {
      await t.tap(t.page.getByRole("button", { name: "Review" }));
      const list = t.page.getByRole("list", { name: "Changes" });
      await t.see(list.getByText("New", { exact: true }));
      await t.see(list.getByText("Route gone", { exact: true }));
      await t.see(list.getByText("Out of date", { exact: true }));
      await t.see(list.getByText("About", { exact: true }));
    });
    await t.step("The screens show it", async () => {
      await t.see(t.page.getByRole("button", { name: /About/ }).first());
      await t.see(t.page.getByRole("button", { name: "Keep" }));
      await t.see(t.page.getByRole("button", { name: "Remove from map" }));
      const saved = JSON.parse(readFileSync(join(repo, "threadline/map.json"), "utf8"));
      if (saved.areas[0].screens[0].journeys[0].name !== "Add to cart") throw new Error("the hand-written journey was lost");
      if (!readFileSync(join(repo, "threadline/map-changelog.md"), "utf8").includes("Route gone: Help")) throw new Error("no changelog entry");
    });
    await t.step("Dark and Korean", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.see(t.page.getByText("지도 갱신 · 변경 3개"));
      await t.see(t.page.getByText("사라진 경로").first());
    });
    await t.step("Undo takes it back", async () => {
      await t.lang("en");
      await t.theme("light");
      await t.tap(t.page.getByRole("button", { name: "Undo" }));
      await t.until(async () => (await t.rpc("map.get", { repo: t.repo })).living.updates.length === 0, { what: "the update to be undone" });
      await t.page.reload();
      await t.see(t.page.getByText("Help", { exact: true }).first());
      const saved = JSON.parse(readFileSync(join(repo, "threadline/map.json"), "utf8"));
      if (saved.areas.some((a) => a.screens.some((s) => s.route === "/about.html"))) throw new Error("the new screen stayed after undo");
    });
  },

  [OWN_COMMIT]: async (t) => {
    const map = { areas: [{ name: "Shop", screens: [shopScreen("home", "Home", "/", ["index.html", "src/cart.js"], "node journeys/home.mjs")] }] };
    const repo = t.fixture("shop", { files: { "threadline/map.json": map } });
    await t.open(repo, { name: "map" });
    await t.step("The team keeps the docs index in git", async () => {
      await t.rpc("docs.get", { repo: t.repo });
      await t.until(() => existsSync(join(repo, "threadline/docs.json")), { what: "the docs index" });
      retried(() => git(repo, "add", "threadline/docs.json"));
      retried(() => git(repo, "commit", "-q", "-m", "Keep the docs index"));
    });
    await followed(t);
    await t.step("A commit adds a page and the map takes it in", async () => {
      land(repo, "Add an about page", { "about.html": "<!doctype html><title>About</title>\n" });
      await t.page.reload();
      await t.see(t.page.getByText(/Map updated/), 15_000);
    });
    await t.step("The update is its own commit, so main has nothing uncommitted", async () => {
      await t.until(() => git(repo, "log", "-1", "--format=%s") === "Update the map", { what: "the map commit" });
      const files = git(repo, "show", "--name-only", "--format=", "HEAD");
      if (files !== "threadline/docs.json\nthreadline/map.json") throw new Error(`the map commit has ${files}`);
      const left = git(repo, "status", "--porcelain", "--untracked-files=no");
      if (left) throw new Error(`uncommitted changes left: ${left}`);
      const report = await t.rpc("repo.setup", { repo: t.repo });
      if (!report.clean) throw new Error("Repository setup still says uncommitted changes");
    });
    await t.step("Repository setup reads clean", async () => {
      await t.nav("Repository setup");
      await t.see(t.page.getByText("main", { exact: true }).first(), 10_000);
      await t.until(async () => (await t.page.getByText(/with uncommitted changes/).count()) === 0, { what: "setup to read clean" });
    });
  },

  [UPDATE]: async (t) => {
    const script = `import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
const dir = process.env.THREADLINE_RUN_DIR ?? "run";
mkdirSync(dir, { recursive: true });
const ok = existsSync("journeys/pay.txt");
writeFileSync(join(dir, "manifest.json"), JSON.stringify({ steps: [{ journey: "Add to cart", name: "Press the pay button", status: ok ? "pass" : "fail", detail: ok ? "" : "No Checkout button" }] }));
console.log(ok ? "home: passed" : "home: No Checkout button");
process.exit(ok ? 0 : 1);
`;
    const repo = t.fixture("shop", { files: { "journeys/home.mjs": script } });
    t.scenario([{ match: "journey now fails", mode: "edit", edits: { "journeys/pay.txt": "Pay\n" }, text: "The button says Pay now; the journey presses Pay." }]);
    await t.open(repo, { name: "map" });
    await followed(t);
    await t.step("A commit renames the button and Home is out of date", async () => {
      land(repo, "Rename Checkout to Pay", { "src/cart.js": "export const label = 'Pay';\n" });
      await t.page.reload();
      await t.see(t.page.getByText("Out of date", { exact: true }).first(), 15_000);
    });
    await t.step("Its journey fails", async () => {
      await runHome(t);
      await t.see(t.page.getByText("Failing", { exact: true }).first(), 20_000);
    });
    await t.step("Update journey starts the agent", async () => {
      await t.tap(t.page.getByRole("button", { name: "Update journey" }));
      await t.see(t.page.getByText(/Updating the journey in FEAT-1|Running the updated journey in FEAT-1/), 10_000);
      await t.see(t.page.getByText(/Updating journey|Checking the fix|Fix passes/).first());
      const call = await t.until(() => t.calls("claude").find((c) => c.prompt.includes("journey now fails")), { what: "the agent to start" });
      if (!call?.prompt.includes("No Checkout button") || !call.prompt.includes("Rename Checkout to Pay")) throw new Error("the agent didn't get the failure and the change");
    });
    await t.step("The updated journey passes in its feature", async () => {
      await t.see(t.page.getByText("Updated journey passes in FEAT-1. Ship it to keep it."), 40_000);
      if (existsSync(join(repo, "journeys/pay.txt"))) throw new Error("the fix landed on main before anyone shipped it");
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.see(t.page.getByText("수정 통과", { exact: true }));
      await t.tap(t.page.getByRole("button", { name: /Home/ }).first());
      await t.see(t.page.getByText("FEAT-1의 고친 사용 흐름 통과. 출시하면 반영"));
    });
  },

  [LINKED]: async (t) => {
    const frames = await makeFrames(t, 2);
    const script = `import { copyFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
const dir = process.env.THREADLINE_RUN_DIR ?? "run";
mkdirSync(dir, { recursive: true });
copyFileSync(${JSON.stringify(join(frames, "00.jpg"))}, join(dir, "1.jpg"));
copyFileSync(${JSON.stringify(join(frames, "01.jpg"))}, join(dir, "2.jpg"));
const all = { x: 0, y: 0, w: 1, h: 1 };
const steps = process.env.THREADLINE_SCREEN === "cart"
  ? [{ journey: "Pay", name: "See the bag", status: "pass", route: "/cart", screenshot: "1.jpg" }]
  : [{ journey: "Add to cart", name: "Open the bag", status: "pass", route: "http://localhost:4173/", screenshot: "1.jpg", hotspot: all }, { journey: "Add to cart", name: "The bag", status: "pass", route: "/cart?from=home", screenshot: "2.jpg" }];
writeFileSync(join(dir, "manifest.json"), JSON.stringify({ steps }));
`;
    const map = { areas: [{ name: "Shop", screens: [shopScreen("home", "Home", "/", ["index.html"], "node journeys/linked.mjs"), shopScreen("cart", "Cart", "/cart", ["src/cart.js"], "node journeys/linked.mjs", "Pay")] }] };
    await t.open(t.fixture("shop", { files: { "journeys/linked.mjs": script, "threadline/map.json": map } }), { name: "map" });
    await t.step("Both screens have a passing run", async () => {
      for (const screen of ["home", "cart"]) {
        await t.rpc("map.run", { repo: t.repo, screen });
        await t.until(async () => (await t.rpc("map.runs", { repo: t.repo, screen, feature: null })).some((r) => r.finished_ms && r.exit_code === 0), { what: `${screen} to pass` });
      }
      const proto = await t.rpc("map.prototype", { repo: t.repo });
      if (proto.links.length !== 1 || proto.links[0].to !== "cart") throw new Error(`links: ${JSON.stringify(proto.links)}`);
    });
    await t.step("The prototype shows where a tap leads", async () => {
      await t.page.reload();
      await t.tap(t.page.getByRole("button", { name: "Prototype" }));
      const dialog = t.page.getByRole("dialog");
      await t.see(dialog.getByText("Opens Cart"));
      await t.see(dialog.getByText("Leads to"));
    });
    await t.step("Tapping it opens the next screen", async () => {
      const dialog = t.page.getByRole("dialog");
      await t.tap(dialog.getByRole("button", { name: /Open the bag/ }).first());
      await t.see(dialog.getByText("See the bag"));
      await t.see(dialog.getByText("Reached from"));
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("button", { name: "Prototype" }));
      await t.see(t.page.getByRole("dialog").getByText("Leads to"));
    });
  },

  "Run a screen's journeys": async (t) => {
    await t.open(t.fixture(), { name: "map" });
    await t.step("See the shop's screens", async () => {
      await t.see(t.page.getByText("Home", { exact: true }));
      await t.see("Not run yet");
    });
    await t.step("Run the Home screen", async () => {
      await t.tap(t.page.getByRole("button", { name: "Run", exact: true }));
      await t.see(t.page.getByText("Passing", { exact: true }), 20_000);
    });
    await t.step("The run opens with its step", async () => {
      await t.see(t.page.getByText("1 of 1 step", { exact: false }).first());
      await t.see(t.page.getByText("Open the page").first());
    });
    await t.step("Open its runs", async () => {
      const row = t.page.getByRole("button", { name: /Home/ }).first();
      if ((await row.getAttribute("aria-expanded")) !== "true") await t.tap(row);
      await t.tap(t.page.getByRole("tab", { name: "Runs" }));
      await t.see("1 of 1 passed");
      await t.see(t.page.getByText("Open the page").first());
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.see(t.page.getByText("통과", { exact: true }));
    });
  },

  [PHOTOS]: async (t) => {
    const port = await new Promise((resolve) => {
      const s = createServer().listen(0, "127.0.0.1", () => {
        const { port } = s.address();
        s.close(() => resolve(port));
      });
    });
    const config = JSON.parse(readFileSync(join(FIXTURES, "shop/threadline/config.json"), "utf8"));
    const names = ["home", "cart", "orders", "help", "account", "gifts"];
    const screen = (id) => ({ id, name: id[0].toUpperCase() + id.slice(1), route: id === "home" ? "/" : `/${id}`, files: [`${id}.html`], journeys: id === "home" ? [{ name: "Adds up", steps: [], pass_when: "The sums are right", watch_out: "", command: "sleep 2" }] : [] });
    const colors = ["#d33", "#3a3", "#33d", "#dd3", "#3dd", "#d3d"];
    const server = `import { createServer } from "node:http";
import { existsSync } from "node:fs";
const names = ${JSON.stringify(names)}, colors = ${JSON.stringify(colors)};
createServer((q, r) => {
  const i = Math.max(0, names.indexOf(q.url.slice(1)));
  const signedIn = existsSync("signed-in");
  r.setHeader("content-type", "text/html");
  r.end(signedIn ? \`<body style="margin:0"><div style="width:\${(i + 1) * 150}px;height:900px;background:\${colors[i]}">\${names[i]}</div>\` : "<h1>Sign in</h1>");
}).listen(${port}, "127.0.0.1");
`;
    const repo = t.fixture("shop", { files: { "server.mjs": server, "threadline/config.json": { ...config, preview: { command: "node server.mjs", url: `http://127.0.0.1:${port}` } }, "threadline/map.json": { areas: [{ name: "Shop", screens: [...names.map(screen), { ...screen("item"), route: "/item/[id]" }] }] } } });
    await t.open(repo, { name: "map" });
    const strip = t.page.getByRole("region", { name: "Take photos" });
    const photos = () => t.page.locator('main img[src^="data:image/png"], [class*="tile"] img[src^="data:image/png"]');
    await t.step("The map offers photos of the real pages", async () => {
      await t.see(strip.getByText("See the real screens here"));
    });
    await t.step("Pages that all look the same mean signing in first", async () => {
      await t.tap(strip.getByRole("button", { name: "Take photos" }));
      await t.see(strip.getByRole("button", { name: "Sign in myself" }), 60_000);
      if (await photos().count()) throw new Error("the sign-in page was kept as a screen's picture");
    });
    await t.step("Signed in, every page gets its own picture", async () => {
      writeFileSync(join(t.repo, "signed-in"), "");
      await t.rpc("map.photos_take", { repo: t.repo, screen: null });
      await t.see(strip.getByText("Photographed 6 screens"), 60_000);
      await t.until(async () => (await photos().count()) === 6, { what: "six cards with a picture" });
      await t.tap(strip.getByRole("button", { name: "OK" }));
      await t.until(async () => (await strip.count()) === 0, { what: "the strip to go" });
    });
    await t.step("The app it started is stopped again", async () => {
      await t.until(() => fetch(`http://127.0.0.1:${port}`).then(() => false, () => true), { what: "the port to be free" });
    });
    await t.step("A test that opens no screen shows the page's photo, and says so", async () => {
      await t.tap(t.page.getByRole("button", { name: "Run", exact: true }));
      await t.see(runPanel(t).getByText(/A photo of this page from/), 20_000);
      await t.see(t.page.getByText("Passing", { exact: true }), 20_000);
      await t.see(runPanel(t).getByText(/not this run/));
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.see(t.page.getByRole("button", { name: "실제 화면 찍기" }));
    });
  },

  [ACCOUNT]: async (t) => {
    const port = await new Promise((resolve) => {
      const s = createServer().listen(0, "127.0.0.1", () => {
        const { port } = s.address();
        s.close(() => resolve(port));
      });
    });
    const config = JSON.parse(readFileSync(join(FIXTURES, "shop/threadline/config.json"), "utf8"));
    const names = ["home", "cart", "login", "exam", "orders"];
    const secret = `p"w' 한`;
    // Like a React app: only typed input events count, the pages send you to /login themselves, and each try is counted. A signed-in page keeps a request open for good, and /exam has a password field of its own.
    const server = `import { createServer } from "node:http";
import { appendFileSync } from "node:fs";
const form = \`<form><input name="search" type="hidden"><input id="i" type="text"><input id="p" type="password"><button type="submit">Go</button></form><p id="m"></p><script>
const typed = {}; for (const k of ["i", "p"]) document.getElementById(k).addEventListener("input", (e) => typed[k] = e.target.value);
document.querySelector("form").onsubmit = async (e) => { e.preventDefault(); const r = await fetch("/try", { method: "POST", body: JSON.stringify(typed) }); if (r.ok) { localStorage.token = "yes"; location.href = "/"; } else document.getElementById("m").textContent = "Wrong ID or password"; };
</script>\`;
createServer((q, r) => {
  r.setHeader("content-type", "text/html");
  if (q.method === "POST") { let b = ""; q.on("data", (d) => b += d).on("end", () => { appendFileSync("tries.log", "x"); const a = JSON.parse(b); r.statusCode = a.i === "tester" && a.p === ${JSON.stringify(secret)} ? 200 : 401; r.end(); }); return; }
  if (q.url === "/login") return r.end(\`<script>if (localStorage.token) location.replace("/")</script>\${form}\`);
  if (q.url === "/exam") return r.end(\`<h1>Enter the exam code</h1>\${form.split("<script>")[0]}\`);
  if (q.url === "/open") return r.write("still here");
  r.end(\`<script>if (!localStorage.token) location.replace("/login"); fetch("/open")</script><h1 style="font-size:\${q.url.length * 20}px">\${q.url}</h1>\`);
}).listen(${port}, "127.0.0.1");
`;
    const screens = names.map((id) => ({ id, name: id[0].toUpperCase() + id.slice(1), route: id === "home" ? "/" : `/${id}`, files: ["index.html"], journeys: [] }));
    const files = (env) => ({ "server.mjs": server, ".env.e2e": env, "threadline/config.json": { ...config, preview: { command: "node server.mjs", url: `http://127.0.0.1:${port}` } }, "threadline/map.json": { areas: [{ name: "Shop", screens }] } });
    const strip = t.page.getByRole("region", { name: "Take photos" });
    const tries = () => (existsSync(join(t.repo, "tries.log")) ? readFileSync(join(t.repo, "tries.log"), "utf8").length : 0);
    await t.open(t.fixture("shop", { files: files("E2E_LOGIN_ID=tester\nE2E_LOGIN_PASSWORD=out-of-date\n") }), { name: "map" });
    await t.step("Pages behind a sign-in ask for a test account and offer the repository's own", async () => {
      await t.tap(strip.getByRole("button", { name: "Take photos" }));
      await t.see(strip.getByText("tester", { exact: true }), 60_000);
      await t.see(strip.getByText(".env.e2e", { exact: true }));
    });
    await t.step("A wrong password is tried once and said plainly", async () => {
      await t.tap(strip.getByRole("button", { name: "Sign in with this account" }));
      await t.see(strip.getByText(/Wrong ID or password/), 60_000);
      await t.see(strip.getByRole("button", { name: "Try again" }));
      if (tries() !== 1) throw new Error(`the account was tried ${tries()} times`);
    });
    await t.step("The right one signs in and every page is photographed", async () => {
      await t.tap(strip.getByRole("button", { name: "Use another account" }));
      await strip.getByLabel("Test account ID").fill("tester");
      await strip.getByLabel("Password").fill(secret);
      await t.tap(strip.getByRole("button", { name: "Save and sign in" }));
      await t.see(strip.getByText("Photographed 5 screens"), 60_000);
      if (tries() !== 2) throw new Error(`the account was tried ${tries()} times`);
    });
    await t.step("The password never comes back to the window", async () => {
      const view = await t.rpc("map.test_account", { repo: t.repo });
      if (view.id !== "tester" || JSON.stringify(view).includes("한")) throw new Error(JSON.stringify(view));
    });
    await t.step("Forgetting it", async () => {
      await t.rpc("map.set_test_account", { repo: t.repo, account: null });
      if ((await t.rpc("map.test_account", { repo: t.repo })).id !== null) throw new Error("the account was kept");
    });
  },

  "The map drafts itself": async (t) => {
    const shopConfig = JSON.parse(readFileSync(join(ROOT, "apps/desktop/e2e/fixtures/shop/threadline/config.json"), "utf8"));
    await t.step("A set-up repository without a map gets one on its own", async () => {
      await t.open(t.fixture("shop", { drop: ["threadline/map.json"] }), { name: "map" });
      await t.see(t.page.getByRole("button", { name: "Edit map" }), 20_000);
      await t.see(t.page.getByText("Not run yet", { exact: true }));
      const map = await t.rpc("map.get", { repo: t.repo });
      if (!map.exists) throw new Error("threadline/map.json was not written");
      if (!git(t.repo, "log", "--format=%s", "-1").includes("Draft the map")) throw new Error("the drafted map is not in a commit of its own");
    });
    await t.step("With the map kept by hand, the draft waits as a preview", async () => {
      await t.open(t.fixture("shop", { drop: ["threadline/map.json"], files: { "threadline/config.json": { ...shopConfig, manual_map: true } } }), { name: "map" });
      await t.see(t.page.getByText(/Drafted from the code: \d+ screens? in \d+ areas?/), 20_000);
      if ((await t.rpc("map.get", { repo: t.repo })).exists) throw new Error("a manual map was saved without asking");
    });
    await t.step("Advanced: the draft as JSON", async () => {
      await t.tap(t.page.getByRole("button", { name: "Edit as JSON" }));
      const json = await t.see(t.page.getByLabel("Map as JSON"));
      if (!(await json.inputValue()).includes('"index.html"')) throw new Error("the draft has no index.html screen");
    });
    await t.step("One click saves it", async () => {
      await t.tap(t.page.getByRole("button", { name: "Save map" }));
      await t.see(t.page.getByRole("button", { name: "Edit map" }));
      await t.see(t.page.getByText("Not run yet", { exact: true }));
      if (!(await t.rpc("map.get", { repo: t.repo })).exists) throw new Error("threadline/map.json was not written");
    });
  },

  "Tidy the map and docs": async (t) => {
    const tidy = (items) => "Four clean-ups.\n```tidy\n" + JSON.stringify(items) + "\n```";
    const reply = tidy([
      { op: "nest_screen", screen: "invest-empty", parent: "invest", reason: "The empty state of Invest, not a screen of its own" },
      { op: "rename_screen", screen: "screens-extra", name: "More", reason: "Says how it was made, not what it is" },
      { op: "merge_areas", from: "Missions", into: "Reports", reason: "Two one-screen areas about looking back at spending" },
      { op: "rename_area", area: "Other", name: "More", reason: "Other says nothing" },
      { op: "rename_screen", screen: "no-such-screen", name: "Ghost", reason: "Not on the map" },
      { op: "mark_duplicate", path: "mobile/CLAUDE.md", of: "mobile/AGENTS.md", reason: "Repeats the agent instructions" },
      { op: "move_doc", path: "mobile/ARCHITECTURE.md", area: "Budget book", reason: "Describes how the budget book is built" },
    ]);
    t.scenario([{ mode: "plan", match: "Tidy this project", text: reply, result: reply }]);
    const map = async () => (await t.rpc("map.get", { repo: t.repo })).map;
    const screen = async (id) => (await map()).areas.flatMap((a) => a.screens.map((s) => ({ ...s, area: a.name }))).find((s) => s.id === id);
    const dialog = () => t.page.getByRole("dialog", { name: "Tidy suggestions" });
    await t.step("The sparse Expo app is looked over by itself", async () => {
      await t.open(t.fixture("pocket", { files: { "threadline/config.json": { agent: "claude_code", app: "mobile", ignore: ["web/**"], tidy_auto: true } } }), { name: "map" });
      await t.see(t.page.getByRole("button", { name: /^Tidy · 6 suggestions/ }), 30_000);
      const prompt = t.calls("claude").map((c) => c.prompt ?? "").find((p) => p.includes("Tidy this project")) ?? "";
      if (!prompt.includes("invest-empty") || !prompt.includes("mobile/AGENTS.md")) throw new Error("the agent didn't get the map and docs");
      if ((await screen("invest-empty")).parent) throw new Error("a proposal changed the map before it was accepted");
    });
    await t.step("One review, map and docs apart, with why and what changes", async () => {
      await t.tap(t.page.getByRole("button", { name: /^Tidy · 6 suggestions/ }));
      const d = dialog();
      await t.see(d.getByRole("region", { name: "Map" }));
      await t.see(d.getByRole("region", { name: "Docs" }).getByText("Repeats the agent instructions"));
      await t.see(d.getByText("Under Invest"));
      await t.see(d.getByText("The empty state of Invest, not a screen of its own"));
      if (await d.getByText("Not on the map").count()) throw new Error("a proposal for a screen that isn't there is shown");
    });
    await t.step("Reject one", async () => {
      await t.tap(dialog().getByRole("button", { name: "Reject: Rename area Other" }));
      await t.until(async () => (await dialog().getByRole("listitem").count()) === 5, { what: "the rejected one to go" });
    });
    await t.step("Accept one", async () => {
      await t.tap(dialog().getByRole("button", { name: "Accept: Nest screen Invest — no records yet" }));
      await t.see(dialog().getByText("Applied 1 and committed them."));
      const s = await screen("invest-empty");
      if (s.parent !== "invest" || s.kind !== "detail" || !s.locked) throw new Error(`nested wrongly: ${JSON.stringify(s)}`);
      if (git(t.repo, "log", "--format=%s", "-1") !== "Tidy the map") throw new Error("not committed on its own");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("button", { name: /^Tidy · 4 suggestions/ }));
      await t.see(dialog().getByRole("region", { name: "Docs" }));
    });
    await t.step("Accept all", async () => {
      await t.tap(dialog().getByRole("button", { name: "Accept all" }));
      await t.see(dialog().getByText("Applied 4 and committed them."));
      if ((await screen("mission")).area !== "Reports" || (await screen("screens-extra")).name !== "More") throw new Error("the map changes didn't land");
      const index = JSON.parse(readFileSync(join(t.repo, "threadline/docs.json"), "utf8"));
      const entry = (p) => index.docs.find((d) => d.path === p);
      if (entry("mobile/CLAUDE.md")?.same_as !== "mobile/AGENTS.md" || entry("mobile/ARCHITECTURE.md")?.areas?.[0] !== "Budget book") throw new Error("the docs index changes didn't land");
      if (git(t.repo, "log", "--format=%s", "-1") !== "Tidy the map and docs") throw new Error("not committed");
      if (git(t.repo, "status", "--porcelain", "--", "threadline")) throw new Error("left uncommitted changes");
    });
    await t.step("Looking again finds nothing new", async () => {
      const before = t.calls("claude").length;
      await t.tap(dialog().getByRole("button", { name: "Look again" }));
      await t.until(() => t.calls("claude").length > before, { what: "a second run" });
      await t.see(dialog().getByText("Nothing to tidy"), 20_000);
    });
    await t.step("Korean", async () => {
      await t.page.keyboard.press("Escape");
      await t.lang("ko");
      await t.see(t.page.getByRole("button", { name: "정리", exact: true }));
    });
  },

  "Tidy asks for what it needs": async (t) => {
    const config = { agent: "claude_code", app: "mobile", ignore: ["web/**"], docs_drafts: false };
    const dialog = () => t.page.getByRole("dialog", { name: "Tidy suggestions" });
    writeFileSync(join(t.fakeDir, "uninstalled"), "");
    await t.step("No agent: a card that offers the fix", async () => {
      await t.open(t.fixture("pocket", { files: { "threadline/config.json": config } }), { name: "map" });
      await t.tap(t.page.getByRole("button", { name: "Tidy", exact: true }));
      await t.see(dialog().getByText("No agent to tidy with"));
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("button", { name: "Tidy", exact: true }));
      await t.see(dialog().getByText("No agent to tidy with"));
    });
    await t.step("Set up an agent opens Agents", async () => {
      await t.tap(dialog().getByRole("button", { name: "Set up an agent" }));
      await t.see(t.page.getByText("Agents", { exact: true }).first());
      await t.theme("light");
    });
    await t.step("With the agent there and docs drafts off, it waits to be asked", async () => {
      rmSync(join(t.fakeDir, "uninstalled"));
      const reply = "One.\n```tidy\n" + JSON.stringify([{ op: "rename_area", area: "Other", name: "More", reason: "Other says nothing" }]) + "\n```";
      t.scenario([{ mode: "plan", match: "Tidy this project", text: reply, result: reply }]);
      await t.nav("Map");
      await t.tap(t.page.getByRole("button", { name: "Tidy", exact: true }));
      await t.see(dialog().getByText("Tidy the map and docs"));
      if (t.calls("claude").some((c) => (c.prompt ?? "").includes("Tidy this project"))) throw new Error("ran without being asked");
      await t.tap(dialog().getByRole("button", { name: "Find clean-ups" }));
      await t.see(dialog().getByText("Other says nothing"), 20_000);
    });
    await t.step("Docs with no map yet ask for one", async () => {
      await t.open(t.fixture("pocket", { drop: ["threadline/map.json"], files: { "threadline/config.json": { ...config, manual_map: true } } }), { name: "docs" });
      await t.more("Tidy");
      await t.see(dialog().getByText("No map yet"));
      await t.tap(dialog().getByRole("button", { name: "Draft the map" }));
      await t.see(t.page.getByText(/Drafted from the code/), 20_000);
    });
  },

  "Organize the map": async (t) => {
    await t.open(t.fixture("pocket"), { name: "map" });
    const screen = async (id) => (await t.rpc("map.get", { repo: t.repo })).map.areas.flatMap((a) => a.screens.map((s) => ({ ...s, area: a.name }))).find((s) => s.id === id);
    await t.step("Edit map opens areas and screens", async () => {
      await t.tap(t.page.getByRole("button", { name: "Edit map" }));
      await t.see(t.page.getByRole("heading", { name: "Edit map" }));
      await t.see(t.page.getByRole("region", { name: "Budget book" }));
    });
    await t.step("Rename a screen", async () => {
      await t.tap(t.page.getByRole("button", { name: "Rename Categories" }));
      await t.page.getByRole("textbox", { name: "Rename Categories" }).fill("Spending categories");
      await t.page.keyboard.press("Enter");
      await t.until(async () => (await screen("categories"))?.name === "Spending categories", { what: "the new name saved" });
      if (!(await screen("categories")).locked) throw new Error("a renamed screen is not kept on redraft");
    });
    await t.step("Move a screen to another area", async () => {
      await t.page.getByRole("combobox", { name: "Move Payment methods to area" }).selectOption("Start · account");
      await t.until(async () => (await screen("payment-methods"))?.area === "Start · account", { what: "the screen moved" });
    });
    await t.step("Merge two areas", async () => {
      const reports = t.page.getByRole("region", { name: "Reports" });
      await t.tap(reports.getByRole("button", { name: "Merge into…" }));
      await t.tap(t.page.getByRole("menuitem", { name: "Missions" }));
      await t.until(async () => (await screen("report"))?.area === "Missions", { what: "the areas merged" });
      await t.see(t.page.getByRole("region", { name: "Missions" }));
    });
    await t.step("Rename an area", async () => {
      await t.tap(t.page.getByRole("region", { name: "Missions" }).getByRole("button", { name: "Area name" }));
      await t.page.getByRole("textbox", { name: "Area name" }).fill("Reports and missions");
      await t.page.keyboard.press("Enter");
      await t.until(async () => (await screen("mission"))?.area === "Reports and missions", { what: "the area renamed" });
    });
    await t.step("Done shows the map with the new names", async () => {
      await t.tap(t.page.getByRole("region", { name: "Edit map" }).getByRole("button", { name: "Done" }));
      await t.see(t.page.getByText("Spending categories", { exact: true }));
      await t.see(t.page.getByRole("heading", { name: "Reports and missions" }));
    });
    await t.step("Drafting again keeps the renamed screen", async () => {
      await t.tap(t.page.getByRole("button", { name: "Draft again from code" }));
      await t.see(t.page.getByText(/Drafted from the code/), 15_000);
      await t.see(t.page.getByRole("button", { name: "Rename Spending categories" }));
      await t.tap(t.page.getByRole("button", { name: "Discard" }));
      await t.see(t.page.getByRole("button", { name: "Edit map" }));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("button", { name: "Edit map" }));
      await t.see(t.page.getByRole("region", { name: "Reports and missions" }));
    });
  },

  "Click through the prototype": async (t) => {
    await t.open(t.fixture(), { name: "map" });
    await t.step("A screen has a passing run", async () => {
      await passingRun(t);
      await t.page.reload();
      await t.see(t.page.getByText("Passing", { exact: true }));
    });
    await t.step("Open the prototype", async () => {
      await t.tap(t.page.getByRole("button", { name: "Prototype" }));
      await t.see(t.page.getByRole("dialog").getByText("Open the page").first());
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(t.page.getByText("Passing", { exact: true }));
    });
  },

  [DOCKER_OFF]: async (t) => {
    await t.open(blockedShop(t, { ready: "docker info >/dev/null 2>&1", failure: "docker info" }), { name: "map" });
    await askFirst(t);
    await t.step("Run Home while Docker Desktop is off", async () => {
      await runHome(t);
      await t.see(card(t, "Docker Desktop is off"), 20_000);
      await t.see(t.page.getByRole("complementary").getByText("This run needs Docker."));
    });
    await t.step("The card says what it will do and nothing has started", async () => {
      const box = t.page.getByRole("complementary");
      await t.see(box.getByText("Opens Docker"));
      await t.see(box.getByText('open -a "Docker"'));
      await t.see(box.getByRole("button", { name: "Not now" }));
      if (macCalls(t.fakeDir, "open").length) throw new Error("Docker was opened before anyone pressed Start Docker");
    });
    await t.step("Start Docker shows progress", async () => {
      await t.tap(t.page.getByRole("complementary").getByRole("button", { name: "Start Docker" }));
      await t.see(t.page.getByText(/Starting Docker… \d+ s/), 5_000);
      const opened = await t.until(() => macCalls(t.fakeDir, "open").length > 0 && macCalls(t.fakeDir, "open"), { what: "open -a Docker" });
      if (opened.length !== 1 || opened[0].args.join(" ") !== "-a Docker") throw new Error(`open got ${JSON.stringify(opened)}`);
    });
    await t.step("Docker is up and the run goes again by itself", async () => {
      await passesAgain(t);
    });
    await t.step("Korean and dark", async () => {
      writeFileSync(join(t.fakeDir, "mac.json"), JSON.stringify({ docker: "stopped" }));
      await t.page.evaluate(() => localStorage.setItem("threadline.theme", "dark"));
      await t.lang("ko");
      await t.tap(t.page.getByRole("button", { name: "실행", exact: true }));
      await t.see(card(t, "Docker Desktop이 꺼져 있어요"), 20_000);
      await t.see(t.page.getByRole("complementary").getByRole("button", { name: "Docker 켜기" }));
    });
  },

  [DOCKER_MISSING]: async (t) => {
    await t.open(blockedShop(t, { ready: "docker info >/dev/null 2>&1", failure: "docker info" }), { name: "map" });
    await askFirst(t);
    await t.step("Run Home on a Mac without Docker", async () => {
      await runHome(t);
      await t.see(card(t, "Docker isn’t installed"), 20_000);
      await t.see(t.page.getByRole("complementary").getByText("brew install --cask docker"));
    });
    await t.step("Get Docker Desktop opens its page", async () => {
      await t.tap(t.page.getByRole("complementary").getByRole("button", { name: "Get Docker Desktop" }));
      const opened = await t.page.evaluate(() => window.__tl.opened);
      if (!JSON.stringify(opened).includes("docker.com")) throw new Error(`opened ${JSON.stringify(opened)}`);
      if (macCalls(t.fakeDir, "brew").length) throw new Error("brew ran without a click");
    });
    await t.step("Install with Homebrew shows progress", async () => {
      await t.tap(t.page.getByRole("complementary").getByRole("button", { name: "Install with Homebrew" }));
      await t.see(t.page.getByText(/Installing… \d+ s/), 5_000);
    });
    await t.step("Installed, the card asks to start it", async () => {
      await t.see(card(t, "Docker Desktop is off"), 20_000);
      const brew = macCalls(t.fakeDir, "brew");
      if (brew.length !== 1 || brew[0].args.join(" ") !== "install --cask docker") throw new Error(`brew got ${JSON.stringify(brew)}`);
      if (macCalls(t.fakeDir, "open").length) throw new Error("Docker started without a click");
    });
    await t.step("Start Docker and run again", async () => {
      await t.tap(t.page.getByRole("complementary").getByRole("button", { name: "Start Docker" }));
      await passesAgain(t);
    });
  },

  [ALWAYS]: async (t) => {
    await t.open(blockedShop(t, { ready: "docker info >/dev/null 2>&1", failure: "docker info" }), { name: "map" });
    await askFirst(t);
    await t.step("Run Home while Docker Desktop is off", async () => {
      await runHome(t);
      await t.see(card(t, "Docker Desktop is off"), 20_000);
    });
    await t.step("Tick Always start Docker", async () => {
      await t.tap(t.page.getByRole("complementary").getByLabel("Always start Docker when a run here needs it"));
      await passesAgain(t);
      const saved = JSON.parse(await t.rpc("blockers.auto", { repo: t.repo, id: "docker", on: true }).then((ids) => JSON.stringify(ids)));
      if (!saved.includes("docker")) throw new Error("the choice wasn't kept");
    });
    await t.step("Next time Docker starts without asking", async () => {
      writeFileSync(join(t.fakeDir, "mac.json"), JSON.stringify({ docker: "stopped" }));
      await t.page.reload();
      await runHome(t);
      await t.until(async () => (await t.rpc("map.runs", { repo: t.repo, screen: "home", feature: null })).filter((r) => r.exit_code === 0).length >= 2, { timeout: 40_000, what: "Docker to start by itself and the run to pass" });
      if (macCalls(t.fakeDir, "open").length !== 2) throw new Error(`open ran ${macCalls(t.fakeDir, "open").length} times`);
      if (!existsSync(join(t.repo, ".threadline", "fixes.json"))) throw new Error("not kept in .threadline/fixes.json");
    });
  },

  [SIMULATOR]: async (t) => {
    const failure = 'echo "An error was encountered processing the command (domain=com.apple.CoreSimulator.SimError, code=405):"; echo "Unable to lookup in current state: Shutdown"';
    await t.open(blockedShop(t, { ready: "xcrun simctl list devices | grep -q Booted", failure }), { name: "map" });
    await askFirst(t);
    await t.step("Run Home with the simulator shut down", async () => {
      await runHome(t);
      await t.see(card(t, "The simulator is off"), 20_000);
      await t.see(t.page.getByRole("complementary").getByText(`xcrun simctl boot ${SIM_UDID} 2>/dev/null; open -a Simulator`));
    });
    await t.step("Start it again and run again", async () => {
      await t.tap(t.page.getByRole("complementary").getByRole("button", { name: "Start it again" }));
      await passesAgain(t);
      const boot = macCalls(t.fakeDir, "xcrun").filter((c) => c.args[1] === "boot");
      if (boot.length !== 1 || boot[0].args[2] !== SIM_UDID) throw new Error(`boot: ${JSON.stringify(boot)}`);
    });
  },

  [HELPER]: async (t) => {
    const sock = `"$THREADLINE_IDB_DIR/${SIM_UDID}_companion.sock"`;
    const ready = `node -e 'require("net").connect(process.argv[1]).on("connect",()=>process.exit(0)).on("error",()=>process.exit(1))' ${sock}`;
    const failure = `echo "FAIL Add to cart — 앱을 띄우지 못함: Command failed: idb ui describe-all --udid ${SIM_UDID} --json"`;
    await t.open(blockedShop(t, { ready, failure }), { name: "map" });
    await askFirst(t);
    const idb = JSON.parse(readFileSync(join(t.fakeDir, "mac.json"), "utf8")).idb;
    writeFileSync(join(idb, `${SIM_UDID}_companion.sock`), "");
    await t.step("Run Home with a stale idb socket", async () => {
      await runHome(t);
      await t.see(card(t, "The simulator’s control helper isn’t running"), 20_000);
      await t.see(t.page.getByRole("complementary").getByText(/nohup idb_companion --udid E2E00000/));
    });
    await t.step("Start it and run again", async () => {
      await t.tap(t.page.getByRole("complementary").getByRole("button", { name: "Start it", exact: true }));
      await passesAgain(t);
      if (macCalls(t.fakeDir, "idb_companion").length !== 1) throw new Error("the helper didn't start once");
    });
  },

  [NEEDS]: async (t) => {
    const needs = [{ id: "dev-build", title: "The dev build isn’t installed", detail: "The simulator needs the app before the journey can open it.", fix: { label: "Install the dev build", command: "sh scripts/install-build.sh", confirm: true } }];
    const extra = { "scripts/install-build.sh": "#!/bin/sh\necho building…\nsleep 1\ntouch .dev-build\necho installed\n" };
    await t.open(blockedShop(t, { ready: "test -f .dev-build", failure: "echo 'FAIL 개발 빌드을(를) 준비하지 못함: 개발 빌드가 깔려 있지 않음'", needs, extra }), { name: "map" });
    await askFirst(t);
    await t.step("Run Home without the dev build", async () => {
      await runHome(t);
      await t.see(card(t, "The dev build isn’t installed"), 20_000);
      await t.see(t.page.getByRole("complementary").getByText("sh scripts/install-build.sh"));
    });
    await t.step("Install it and run again", async () => {
      await t.tap(t.page.getByRole("complementary").getByRole("button", { name: "Install the dev build" }));
      await passesAgain(t);
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.see(t.page.getByText("Passing", { exact: true }).first());
    });
  },

  "Run every screen": async (t) => {
    const frames = await makeFrames(t);
    const screens = [
      { id: "home", name: "Home" },
      { id: "cart", name: "Cart", result: "fail" },
      { id: "budget", name: "Budget" },
      { id: "checkout", name: "Checkout", result: "fail" },
      { id: "account", name: "Account" },
    ];
    await t.open(fleet(t, screens, frames), { name: "map" });
    const panel = runPanel(t);
    await t.step("Run all on the Map header", async () => {
      await t.see(t.page.getByText("Not run yet", { exact: true }).first());
      await t.tap(t.page.getByRole("button", { name: "Run all", exact: true }));
      await t.see(t.page.getByText(/Running 1 of 5 · Home/), 10_000);
    });
    await t.step("The run panel opens by itself on the running screen", async () => {
      await t.see(t.page.getByRole("complementary", { name: "Home" }), 10_000);
      await t.see(panel.getByRole("img", { name: "The app’s screen" }), 10_000);
    });
    await t.step("The running row shows its step", async () => {
      await t.see(t.page.getByRole("status").filter({ hasText: /Step \d/ }).first(), 10_000);
    });
    await t.step("The panel follows the queue without a blank frame", async () => {
      const seen = await t.page.evaluate(async () => {
        const names = new Set();
        let blank = 0;
        let frames = 0;
        const end = performance.now() + 4500;
        while (performance.now() < end) {
          const aside = document.querySelector('[role="separator"][aria-label="Resize the run panel"]')?.closest("aside");
          if (aside) names.add(aside.getAttribute("aria-label"));
          const ready = aside?.querySelector('img[alt="The app’s screen"][data-ready]');
          if (ready) frames += 1;
          else if (frames > 0) { blank += 1; window.__blank = (window.__blank ?? []).concat([(aside?.getAttribute("aria-label") ?? "none") + ":" + (aside?.innerText ?? "").slice(0, 160).replaceAll("\n", "|")]); }
          await new Promise((r) => requestAnimationFrame(r));
        }
        return { names: [...names], blank, frames };
      });
      if (seen.names.length < 2) throw new Error(`the panel stayed on ${seen.names.join(", ")}`);
      if (seen.blank > 0) throw new Error(`${seen.blank} blank frames while moving through ${seen.names.join(" → ")}: ${JSON.stringify(await t.page.evaluate(() => window.__blank))}`);
    });
    await t.step("Stay on this screen keeps it while the run moves on", async () => {
      await t.tap(panel.getByRole("button", { name: "Stay on this screen" }));
      const kept = await panel.getAttribute("aria-label");
      const pill = await t.text(/Running \d of 5/).textContent();
      await t.until(async () => (await t.text(/Running \d of 5|Ran 5 screens/).textContent()) !== pill, { timeout: 15_000, what: "the queue to move on" });
      if ((await panel.getAttribute("aria-label")) !== kept) throw new Error("the panel moved although it was pinned");
      await t.tap(panel.getByRole("button", { name: "Follow the run" }));
    });
    await t.step("A summary when it ends, failing screens first", async () => {
      await batchDone(t);
      await t.see("Ran 5 screens · 3 passed · 2 failed", 10_000);
      const list = t.page.getByRole("list", { name: "Failing" });
      await t.see(list.getByText("Cart"));
      await t.see(list.getByText("Checkout"));
    });
    await t.step("Watch a failing run from the summary", async () => {
      await t.tap(t.page.getByRole("list", { name: "Failing" }).getByRole("button", { name: /Checkout/ }));
      await t.see(t.page.getByRole("complementary", { name: "Checkout" }));
      await t.see(runPanel(t).getByText("Failed", { exact: true }).first());
    });
    await t.step("Run failing again", async () => {
      await t.tap(t.page.getByRole("button", { name: "Run failing again" }));
      await t.see(t.page.getByText(/Running \d of 2/), 10_000);
      const b = await batchDone(t);
      if (b.items.map((i) => i.screen).join() !== "cart,checkout") throw new Error(`ran ${b.items.map((i) => i.screen)}`);
      await t.see("Ran 2 screens · 0 passed · 2 failed", 10_000);
    });
    await t.step("Korean and dark", async () => {
      await t.page.evaluate(() => localStorage.setItem("threadline.theme", "dark"));
      await t.lang("ko");
      await t.see(t.page.getByRole("button", { name: "전체 실행", exact: true }));
      await t.see("화면 2개 실행 · 통과 0 · 실패 2");
      await t.tap(t.page.getByRole("button", { name: "다른 실행 방법" }));
      await t.see(t.page.getByRole("menuitem", { name: /실패한 화면만 실행/ }));
    });
  },

  "Stop Run all and reopen the panel": async (t) => {
    const frames = await makeFrames(t);
    const screens = ["home", "cart", "budget", "account"].map((id) => ({ id, name: id[0].toUpperCase() + id.slice(1), ms: 700 }));
    await t.open(fleet(t, screens, frames), { name: "map" });
    await t.step("Run all from ⌘K", async () => {
      await t.page.locator("body").click({ position: { x: 700, y: 10 } });
      await t.page.keyboard.press("ControlOrMeta+k");
      const dialog = t.page.getByRole("dialog", { name: "Command palette" });
      await dialog.getByRole("combobox").fill("run all");
      await t.see(dialog.getByRole("option", { name: /Run all screens/ }));
      await t.page.keyboard.press("Enter");
      await t.see(t.page.getByText(/Running 1 of 4/), 10_000);
    });
    await t.step("Closed during Run all, it stays closed", async () => {
      await t.see(runPanel(t), 10_000);
      await t.tap(runPanel(t).getByRole("button", { name: "Close" }));
      await t.see(t.page.getByText(/Running 2 of 4/), 15_000);
      await t.page.waitForTimeout(1500);
      if (await runPanel(t).count()) throw new Error("the panel opened again during the same Run all");
    });
    await t.step("Watch in the header reopens it on the running screen", async () => {
      await t.tap(t.page.getByRole("status").getByRole("button", { name: "Watch" }));
      await t.see(runPanel(t));
    });
    await t.step("Stop ends Run all and says where it stopped", async () => {
      await t.tap(t.page.getByRole("status").getByRole("button", { name: "Stop" }));
      const b = await batchDone(t);
      if (!b.stopped || !b.items.some((i) => i.outcome === "stopped")) throw new Error(JSON.stringify(b));
      await t.see(/Stopped after \d of 4 screens/);
    });
  },

  "A run started elsewhere shows live": async (t) => {
    const frames = await makeFrames(t);
    await t.open(fleet(t, [{ id: "home", name: "Home" }, { id: "budget", name: "Budget", steps: 5, ms: 900 }], frames), { name: "map" });
    await t.step("A run starts from outside the app", async () => {
      await t.see(t.page.getByText("Not run yet", { exact: true }).first());
      await t.rpc("map.run", { repo: t.repo, screen: "budget" });
    });
    await t.step("The panel opens on it and the row shows its step", async () => {
      await t.see(t.page.getByRole("complementary", { name: "Budget" }), 10_000);
      await t.see(t.page.getByRole("status").filter({ hasText: /Step \d/ }).first());
    });
    await t.step("Running pill in the header after closing the panel", async () => {
      await t.tap(runPanel(t).getByRole("button", { name: "Close" }));
      const pill = t.page.getByRole("status").filter({ hasText: "Running · Budget" });
      await t.see(pill);
      await t.tap(pill.getByRole("button", { name: "Watch" }));
      await t.see(t.page.getByRole("complementary", { name: "Budget" }));
    });
    await t.step("Run on a running screen just opens it, without an error", async () => {
      await t.tap(runPanel(t).getByRole("button", { name: "Close" }));
      await t.rpc("map.run", { repo: t.repo, screen: "budget" });
      const row = t.page.getByRole("listitem").filter({ hasText: "/budget" });
      await t.tap(row.getByRole("button", { name: "Watch", exact: true }));
      await t.see(t.page.getByRole("complementary", { name: "Budget" }));
      if (await t.page.getByText("already running").count()) throw new Error("an error banner showed");
    });
    await t.step("Dark, with the next run", async () => {
      await t.theme("dark");
      await t.until(async () => (await t.rpc("map.runs", { repo: t.repo, screen: "budget", feature: null })).every((r) => r.finished_ms), { timeout: 20_000, what: "the run to end" });
      await t.rpc("map.run", { repo: t.repo, screen: "budget" });
      await t.see(t.page.getByRole("complementary", { name: "Budget" }), 10_000);
      await t.see(t.page.getByRole("status").filter({ hasText: /Step \d/ }).first());
    });
  },

  "Watch a run as a live stream": async (t) => {
    const frames = await makeFrames(t);
    await t.open(fleet(t, [{ id: "budget", name: "Budget", steps: 6, ms: 1500, stream: true }], frames), { name: "map" });
    let url = "";
    await t.step("Run a screen whose command serves a stream", async () => {
      await t.tap(t.page.getByRole("button", { name: "Run", exact: true }));
      url = await t.until(async () => (await t.rpc("map.runs", { repo: t.repo, screen: "budget", feature: null }))[0]?.stream?.url, { timeout: 15_000, what: "the run to name its stream" });
      if (!/^http:\/\/127\.0\.0\.1:\d+\/stream$/.test(url)) throw new Error(`stream ${url}`);
    });
    await t.step("The panel plays the stream, marked Live", async () => {
      const panel = t.page.getByRole("complementary", { name: "Budget" });
      await t.see(panel.getByText("Live", { exact: true }), 10_000);
      const img = panel.locator(`img[src="${url}"][data-ready]`);
      await t.see(img, 10_000);
      await t.until(() => img.evaluate((el) => el.naturalWidth > 0), { what: "the stream to paint" });
    });
    await t.step("At least 20 frames a second", async () => {
      const fps = await measureFps(url, 2000);
      t.evidence.add({ journey: t.name, name: `Measured ${fps.toFixed(1)} frames a second`, status: fps >= 20 ? "pass" : "fail", detail: "", ms: 2000 });
      if (fps < 20) throw new Error(`${fps.toFixed(1)} fps`);
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.see(t.page.getByText("실시간", { exact: true }), 10_000);
    });
  },

  [SIM_VIDEO]: async (t) => {
    const frames = await makeFrames(t);
    await t.open(fleet(t, [{ id: "budget", name: "Budget", steps: 8, ms: 2500, device: SIM_UDID }], frames), { name: "map" });
    const panel = t.page.getByRole("complementary", { name: "Budget" });
    const video = panel.locator("canvas[data-ready]");
    let url = "";
    await t.step("Run a screen whose journey names the booted simulator", async () => {
      await t.tap(t.page.getByRole("button", { name: "Run", exact: true }));
      const stream = await t.until(async () => (await t.rpc("map.runs", { repo: t.repo, screen: "budget", feature: null }))[0]?.stream, { timeout: 15_000, what: "the run to get the simulator's video" });
      url = stream.url;
      if (stream.kind !== "h264" || !url.endsWith(`/device/${SIM_UDID}`)) throw new Error(JSON.stringify(stream));
    });
    await t.step("The panel plays it as video, marked Live", async () => {
      await t.see(panel.getByText("Live", { exact: true }), 10_000);
      await t.see(video, 15_000);
      const a = await video.evaluate((c) => c.toDataURL("image/jpeg", 0.5));
      await t.until(async () => (await video.evaluate((c) => c.toDataURL("image/jpeg", 0.5))) !== a, { timeout: 3000, what: "the picture to move" });
      if (!macCalls(t.fakeDir, "idb").some((c) => c.args.includes("video-stream") && c.args.includes(SIM_UDID))) throw new Error("idb video-stream wasn't asked for the simulator");
    });
    await t.step("At least 20 pictures a second", async () => {
      const { fps } = await measureUnits(url, 3000);
      t.evidence.add({ journey: t.name, name: `Measured ${fps.toFixed(1)} pictures a second`, status: fps >= 20 ? "pass" : "fail", detail: "", ms: 3000 });
      if (fps < 20) throw new Error(`${fps.toFixed(1)} fps`);
    });
    await t.step("Dark and Korean, joining the video midway", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.see(panel.getByText("실시간", { exact: true }), 10_000);
      await t.see(video, 15_000);
      if (macCalls(t.fakeDir, "idb").filter((c) => c.args.includes("video-stream")).length > 2) throw new Error("the capture restarted for every viewer instead of being shared");
    });
  },

  [BIGGER]: async (t) => {
    const frames = await makeFrames(t);
    await t.open(fleet(t, [{ id: "budget", name: "Budget", steps: 16, ms: 3000, device: SIM_UDID }, { id: "cart", name: "Cart", steps: 16, ms: 3000 }], frames), { name: "map" });
    const panel = (name = "Budget") => t.page.getByRole("complementary", { name });
    const box = (name) => panel(name).locator("[class*=frames]").first();
    const size = async (name) => {
      const b = await box(name).boundingBox();
      if (!b) throw new Error("the device isn't on screen");
      return b;
    };
    const ratioOk = (b, w = 390, h = 844) => Math.abs(b.width / b.height - w / h) < 0.02;
    const shots = process.env.BIGGER_SHOTS;
    const shot = async (name) => {
      if (!shots) return;
      await t.page.waitForTimeout(500);
      await t.page.screenshot({ path: join(shots, `${name}.png`) });
    };
    if (shots) mkdirSync(shots, { recursive: true });
    let medium;
    await t.step("Run the simulator screen; the device plays at the medium size", async () => {
      await t.rpc("map.run", { repo: t.repo, screen: "budget" });
      await t.see(panel().locator("canvas[data-ready]"), 20_000);
      await t.see(panel().getByRole("radio", { name: "M", checked: true }));
      medium = await size();
      if (!ratioOk(medium)) throw new Error(`the device lost its shape: ${medium.width}×${medium.height}`);
      await shot("medium-light");
    });
    await t.step("L makes it bigger and keeps its shape", async () => {
      await t.tap(panel().getByRole("radio", { name: "L" }));
      await t.until(async () => (await size()).height > medium.height + 100, { what: "the device to grow" });
      if (!ratioOk(await size())) throw new Error("the large device lost its shape");
    });
    await t.step("Drag the handle between the device and the steps", async () => {
      const handle = panel().getByRole("separator", { name: "Resize the device" });
      const before = await size();
      const h = await handle.boundingBox();
      await t.page.mouse.move(h.x + h.width / 2, h.y + h.height / 2);
      await t.page.mouse.down();
      await t.page.mouse.move(h.x + h.width / 2, h.y - 120, { steps: 6 });
      await t.page.mouse.up();
      const after = await size();
      if (after.height > before.height - 80) throw new Error(`dragging up 120px went ${before.height} → ${after.height}`);
      if ((await panel().getByRole("radio", { checked: true }).count()) !== 0) throw new Error("a quick size still shows as picked after dragging");
      await handle.focus();
      await t.page.keyboard.press("ArrowDown");
      await t.until(async () => (await size()).height > after.height + 10, { what: "↓ to make it taller" });
    });
    await t.step("Fit fills the panel and is remembered for the repository", async () => {
      await t.tap(panel().getByRole("radio", { name: "Fit" }));
      const fit = await size();
      const p = await panel().boundingBox();
      if (fit.height < p.height * 0.55) throw new Error(`Fit is ${fit.height}px in a ${p.height}px panel`);
      await t.page.reload();
      await t.see(panel().getByRole("radio", { name: "Fit", checked: true }), 20_000);
      const kept = JSON.parse(await t.page.evaluate(() => localStorage.getItem("threadline.deviceSize")));
      if (kept[t.repo] !== "fit") throw new Error(`kept ${JSON.stringify(kept)}`);
      await t.tap(panel().getByRole("radio", { name: "M" }));
    });
    await t.step("F focuses on the device with the steps in a rail; Esc comes back", async () => {
      await t.see(panel().locator("canvas[data-ready]"), 20_000);
      const before = await size();
      await t.page.locator("body").click({ position: { x: 5, y: 5 } }).catch(() => undefined);
      await t.page.keyboard.press("f");
      await t.see(panel().locator("ol[data-rail]"));
      await t.see(panel().getByRole("button", { name: "Show the steps (F or Esc)" }));
      const focused = await size();
      if (focused.height < before.height + 40) throw new Error(`focus went ${before.height} → ${focused.height}`);
      if (!ratioOk(focused)) throw new Error("the focused device lost its shape");
      await shot("focus-light");
      await t.page.keyboard.press("Escape");
      await t.until(async () => (await panel().locator("ol[data-rail]").count()) === 0, { what: "Esc to leave focus" });
      if (!(await panel().isVisible())) throw new Error("Esc closed the panel instead of leaving focus");
    });
    await t.step("Pop out shows it large over the window with the live step under it", async () => {
      await t.tap(panel().getByRole("button", { name: "Pop out (O)" }));
      const pop = t.page.getByRole("dialog", { name: "Budget, large" });
      await t.see(pop);
      await t.see(pop.getByText(/Running · Step \d+ of 16 · Step \d+/));
      const big = await pop.locator("[class*=frames]").boundingBox();
      const view = t.page.viewportSize();
      if (big.height < view.height * 0.7) throw new Error(`the popped device is ${big.height}px in a ${view.height}px window`);
      if (!ratioOk(big)) throw new Error("the popped device lost its shape");
      await t.see(pop.locator("canvas[data-ready]"));
      await t.see(panel().getByText("Shown in the pop-out"));
      await shot("pop-light");
      await t.page.keyboard.press("Escape");
      await t.until(async () => (await pop.count()) === 0, { what: "Esc to close the pop-out" });
      if (!(await panel().isVisible())) throw new Error("Esc closed the panel too");
      await t.page.keyboard.press("o");
      await t.see(pop);
      await t.page.mouse.click(view.width - 12, view.height / 2);
      await t.until(async () => (await pop.count()) === 0, { what: "a click outside to close the pop-out" });
    });
    await t.step("The screenshot fallback grows and pops out the same way", async () => {
      await t.rpc("map.cancel", { repo: t.repo, feature: null, screen: "budget" });
      await t.rpc("map.run", { repo: t.repo, screen: "cart" });
      const cart = panel("Cart");
      await t.see(cart.locator("img[data-ready]").last(), 20_000);
      await t.tap(cart.getByRole("radio", { name: "L" }));
      if (!ratioOk(await size("Cart"))) throw new Error("the screenshot lost its shape");
      await t.page.keyboard.press("o");
      const pop = t.page.getByRole("dialog", { name: "Cart, large" });
      await t.see(pop.locator("img[data-ready]").last());
      const big = await pop.locator("[class*=frames]").boundingBox();
      if (!ratioOk(big) || big.height < t.page.viewportSize().height * 0.7) throw new Error(`popped screenshot ${big.width}×${big.height}`);
      await t.page.keyboard.press("Escape");
    });
    await t.step("Listed in the shortcuts dialog", async () => {
      await t.page.keyboard.press("ControlOrMeta+/");
      const dialog = t.page.getByRole("dialog", { name: "Keyboard shortcuts" });
      await t.see(dialog.getByText("Focus on the device (Esc to leave)"));
      await t.see(dialog.getByText("Pop out the device (Esc to close)"));
      await t.page.keyboard.press("Escape");
    });
    await t.step("Dark and Korean", async () => {
      await t.theme("dark");
      await t.lang("ko");
      const cart = panel("Cart");
      await t.see(cart.getByRole("radio", { name: "맞춤" }), 20_000);
      await t.see(cart.getByRole("radio", { name: "L", checked: true }));
      await t.see(cart.locator("img[data-ready]").last(), 20_000);
      await t.see(cart.getByText("실행 중", { exact: true }).first());
      await shot("panel-dark-ko");
      await t.page.keyboard.press("f");
      await t.see(cart.getByRole("button", { name: "단계 다시 보기 (F, Esc)" }));
      await shot("focus-dark-ko");
      await t.page.keyboard.press("Escape");
      await t.page.keyboard.press("o");
      await t.see(t.page.getByRole("dialog", { name: "Cart 크게 보기" }));
      await t.see(cart.getByText("크게 보는 중"));
      await shot("pop-dark-ko");
      await t.page.keyboard.press("Escape");
    });
  },

  [READY_DOCKER]: async (t) => {
    const map = { areas: [{ name: "Shop", screens: [readyScreen("home", "Home", "node qa/ctl.mjs qa run home"), readyScreen("cart", "Cart", "node qa/ctl.mjs qa run cart")] }] };
    const repo = t.fixture("shop", { files: { "threadline/map.json": map, "qa/ctl.mjs": READY_CTL } });
    await t.open(repo, { name: "map" });
    await askFirst(t);
    const back = async () => {
      await t.see(t.page.getByRole("heading", { name: /Get ready to run|실행 준비/ }), 20_000);
    };
    await t.step("Run all with Docker Desktop off asks before anything runs", async () => {
      await t.tap(t.page.getByRole("button", { name: "Run all", exact: true }));
      await back();
      const panel = readyPanel(t);
      await t.see(panel.getByText("Docker Desktop is off"));
      await t.see(panel.getByText("Asks first"));
      await t.see(panel.getByText("Local server (18080)"));
      await t.see(panel.getByText("Waits for the rest"));
      await t.see(panel.getByRole("button", { name: "Start and run" }));
      if (macCalls(t.fakeDir, "open").length) throw new Error("Docker was opened before anyone said yes");
      const q = await t.rpc("map.get", { repo: t.repo });
      if (q.queue.batch) throw new Error("Run all started before the Mac was ready");
    });
    await readyShot(t, "asking", back);
    await t.step("Start and run with Don't ask again starts Docker, then the local server", async () => {
      await t.tap(readyPanel(t).getByLabel("Don’t ask again"));
      await t.tap(readyPanel(t).getByRole("button", { name: "Start and run" }));
      await t.see(readyPanel(t).getByText(/Starting… \d+ s/), 10_000);
      await readyShot(t, "starting", async () => t.see(t.page.getByRole("heading", { name: /Getting ready|실행 준비 중/ }), 10_000));
      await t.until(() => existsSync(join(repo, ".server-up")), { timeout: 30_000, what: "the harness to start the local server" });
    });
    await t.step("Once everything is ready Run all goes and passes", async () => {
      await t.see(t.page.getByText("Ran 2 screens · 2 passed · 0 failed"), 40_000);
      const opened = macCalls(t.fakeDir, "open");
      if (opened.length !== 1 || opened[0].args.join(" ") !== "-a Docker") throw new Error(`open got ${JSON.stringify(opened)}`);
      const kept = await t.rpc("map.ready_settings", { repo: t.repo });
      if (!kept.fix_without_asking || kept.install_without_asking) throw new Error(`Don't ask again kept ${JSON.stringify(kept)}`);
    });
    await t.step("Korean and dark", async () => {
      await askFirst(t);
      writeFileSync(join(t.fakeDir, "mac.json"), JSON.stringify({ ...JSON.parse(readFileSync(join(t.fakeDir, "mac.json"), "utf8")), docker: "stopped" }));
      rmSync(join(repo, ".server-up"), { force: true });
      await t.page.evaluate(() => localStorage.setItem("threadline.theme", "dark"));
      await t.lang("ko");
      await t.tap(t.page.getByRole("button", { name: "전체 실행", exact: true }));
      await t.see(t.page.getByRole("heading", { name: "실행 준비" }), 20_000);
      await t.see(readyPanel(t).getByText("Docker Desktop이 꺼져 있어요"));
      await t.see(readyPanel(t).getByRole("button", { name: "켜고 실행" }));
      await t.tap(readyPanel(t).getByRole("button", { name: "취소" }));
      await t.until(async () => !(await t.rpc("map.get", { repo: t.repo })).queue.ready, { what: "the panel to go" });
    });
  },

  [READY_HEAL]: async (t) => {
    const sock = `"$THREADLINE_IDB_DIR/${SIM_UDID}_companion.sock"`;
    const answers = `node -e 'require("net").connect(process.argv[1]).on("connect",()=>process.exit(0)).on("error",()=>process.exit(1))' ${sock}`;
    const script = [
      "#!/bin/sh",
      'dir="$THREADLINE_RUN_DIR"',
      'if [ "$1" = "b" ] && ! ' + answers + "; then",
      `  echo "FAIL b — 앱을 띄우지 못함: Command failed: idb ui describe-all --udid ${SIM_UDID} --json"`,
      `  printf '{"steps":[{"journey":"Open it","name":"Open it","status":"fail","detail":"Command failed: idb ui describe-all --udid ${SIM_UDID} --json"}]}' > "$dir/manifest.json"`,
      "  exit 1",
      "fi",
      `printf '{"steps":[{"journey":"Open it","name":"Open it","status":"pass","detail":""}]}' > "$dir/manifest.json"`,
      'echo "$1: passed"',
    ].join("\n");
    const map = { areas: [{ name: "Shop", screens: [readyScreen("a", "Alpha", "sh journeys/heal.sh a"), readyScreen("b", "Beta", "sh journeys/heal.sh b"), readyScreen("c", "Gamma", "sh journeys/heal.sh c")] }] };
    await t.open(t.fixture("shop", { files: { "threadline/map.json": map, "journeys/heal.sh": script } }), { name: "map" });
    await t.step("Run all reaches a screen whose helper is gone", async () => {
      await t.tap(t.page.getByRole("button", { name: "Run all", exact: true }));
      await t.see(t.page.getByRole("heading", { name: "Run all paused at Beta" }), 30_000);
      await t.see(readyPanel(t).getByText("The simulator’s control helper isn’t running", { exact: true }));
      await t.see(t.page.getByRole("complementary", { name: "Beta" }).getByText("Paused · getting the Mac ready").first(), 10_000);
      const q = (await t.rpc("map.get", { repo: t.repo })).queue;
      const outcomes = q.batch.items.map((i) => i.outcome);
      if (outcomes[1] !== null || outcomes[2] !== null) throw new Error(`screens were marked before the Mac was fixed: ${JSON.stringify(outcomes)}`);
    });
    await readyShot(t, "paused", async () => t.see(t.page.getByRole("heading", { name: "Run all paused at Beta" }), 10_000));
    await t.step("It starts the helper without asking and goes on", async () => {
      await t.see(t.page.getByText("Ran 3 screens · 3 passed · 0 failed"), 40_000);
      await t.see(t.page.getByText("1 ran again after the Mac was fixed"));
      await readyShot(t, "run-all-done", async () => t.see(t.page.getByText("1 ran again after the Mac was fixed"), 10_000));
      if (macCalls(t.fakeDir, "idb_companion").length !== 1) throw new Error("the helper didn't start once");
    });
  },

  [READY_INSTALL]: async (t) => {
    const map = { areas: [{ name: "Shop", screens: [readyScreen("home", "Home", "glab --version && sh journeys/pass.sh")] }] };
    const pass = `#!/bin/sh\nprintf '{"steps":[{"journey":"Open it","name":"Open it","status":"pass","detail":""}]}' > "$THREADLINE_RUN_DIR/manifest.json"\n`;
    await t.open(t.fixture("shop", { files: { "threadline/map.json": map, "journeys/pass.sh": pass } }), { name: "map" });
    await t.step("Run Home on a Mac without the tool its journey calls", async () => {
      await runHome(t);
      await t.see(t.page.getByRole("heading", { name: "Get ready to run" }), 20_000);
      await t.see(readyPanel(t).getByText("brew install glab"));
      await t.see(readyPanel(t).getByText("Asks first"));
      if (macCalls(t.fakeDir, "brew").length) throw new Error("brew ran without a click");
    });
    await t.step("Start and run installs it, then the run passes", async () => {
      await t.tap(readyPanel(t).getByRole("button", { name: "Start and run" }));
      await t.until(async () => (await t.rpc("map.runs", { repo: t.repo, screen: "home", feature: null })).some((r) => r.finished_ms && r.exit_code === 0), { timeout: 30_000, what: "the run to pass after the install" });
      const brew = macCalls(t.fakeDir, "brew");
      if (brew.length !== 1 || brew[0].args.join(" ") !== "install glab") throw new Error(`brew got ${JSON.stringify(brew)}`);
    });
  },

  [READY_PORT]: async (t) => {
    const port = 18_500 + Math.floor(Math.random() * 400);
    const ctl = [
      "#!/usr/bin/env node",
      'import { execFileSync } from "node:child_process";',
      'import { mkdirSync, writeFileSync } from "node:fs";',
      'import { join } from "node:path";',
      "const [, , , verb] = process.argv;",
      `const held = () => { try { return execFileSync("lsof", ["-ti", "tcp:${port}", "-sTCP:LISTEN"], { encoding: "utf8" }).trim() !== ""; } catch { return false; } };`,
      'if (verb === "ready") {',
      `  console.log(JSON.stringify({ items: [{ id: "metro", title: "Metro(${port})", detail: "another program holds it", ready: !held(), consent: true, fixable: false, port: ${port} }] }));`,
      "  process.exit(0);",
      "}",
      "const dir = process.env.THREADLINE_RUN_DIR;",
      'if (dir) { mkdirSync(dir, { recursive: true }); writeFileSync(join(dir, "manifest.json"), JSON.stringify({ steps: [{ journey: "Open it", name: "Open it", status: "pass", detail: "" }] })); }',
    ].join("\n");
    const map = { areas: [{ name: "Shop", screens: [readyScreen("home", "Home", "node qa/ctl.mjs qa run home")] }] };
    const repo = t.fixture("shop", { files: { "threadline/map.json": map, "qa/ctl.mjs": ctl } });
    const other = `${repo}-nautilus`;
    git(join(repo, ".."), "clone", "-q", repo, other);
    const metro = spawn(process.execPath, ["-e", `require("net").createServer().listen(${port}, "127.0.0.1")`, "expo", "start"], { cwd: other, stdio: "ignore" });
    try {
      await t.until(async () => {
        try {
          const { execFileSync } = await import("node:child_process");
          return execFileSync("lsof", ["-ti", `tcp:${port}`, "-sTCP:LISTEN"], { encoding: "utf8" }).trim() !== "";
        } catch {
          return false;
        }
      }, { what: "the other checkout's Metro to listen" });
      await t.open(repo, { name: "map" });
      await t.step("Run Home while another checkout's Metro holds its port: it stops it without asking", async () => {
        await runHome(t);
        await t.until(() => metro.exitCode !== null || metro.signalCode !== null, { what: "the other Metro to stop" });
        await t.until(async () => (await t.rpc("map.runs", { repo: t.repo, screen: "home", feature: null })).some((r) => r.finished_ms && r.exit_code === 0), { timeout: 30_000, what: "the run to pass" });
      });
      await t.step("The map says what it stopped", async () => {
        const fixed = (await t.rpc("map.get", { repo: t.repo })).queue.fixed;
        if (!fixed.some((n) => n.auto && n.fix === "Stop it and use this checkout" && new RegExp(`Metro from .*nautilus holds ${port}`).test(n.item))) throw new Error(`fixed: ${JSON.stringify(fixed)}`);
        const log = t.page.getByRole("status", { name: /^Fixed on the Mac · \d+$/ });
        await t.see(log, 10_000);
        await t.tap(log.getByText(/^Fixed on the Mac/));
        await t.see(log.getByText(new RegExp(`^Stop it and use this checkout · Metro from .*nautilus holds ${port}$`)));
      });
    } finally {
      metro.kill();
    }
  },

  "A sketched fix is completed and runs": async (t) => {
    const ctl = [
      "#!/usr/bin/env node",
      'import { existsSync, writeFileSync } from "node:fs";',
      "const [, , dir, verb] = process.argv;",
      'if (verb === "down") { writeFileSync(".metro-ready", dir); console.log("stopped"); process.exit(0); }',
      'if (existsSync(".metro-ready")) { console.log("home: passed"); process.exit(0); }',
      'console.log("FAIL 앱 개발 서버 Metro(8081)을(를) 준비하지 못함: 응답 없음 — `ctl.mjs … down` 뒤 다시 돌린다");',
      "process.exit(1);",
    ].join("\n");
    const map = { areas: [{ name: "Shop", screens: [{ id: "home", name: "Home", route: "/", files: ["index.html"], journeys: [{ name: "Fake", steps: ["Open it"], pass_when: "It opens", watch_out: "", command: 'node harness/ctl.mjs "qa maps" run home' }] }] }] };
    await t.open(t.fixture("shop", { files: { "threadline/map.json": map, "harness/ctl.mjs": ctl } }), { name: "map" });
    await askFirst(t);
    const panel = runPanel(t);
    await t.step("Run Home while its harness can't get Metro ready", async () => {
      await t.tap(t.page.getByRole("button", { name: "Run", exact: true }));
      await t.see(panel.getByText("앱 개발 서버 Metro(8081) isn’t ready"), 20_000);
    });
    await t.step("The card shows the whole command, not ctl.mjs …", async () => {
      await t.see(panel.getByText('node harness/ctl.mjs "qa maps" down', { exact: true }));
      await t.see(panel.getByRole("button", { name: "Fix it and run again" }));
      if (await panel.getByText(/ctl\.mjs …/).count()) throw new Error("the sketched command still shows");
      if (await panel.getByRole("button", { name: "Copy the command" }).count()) throw new Error("only a copy button");
    });
    await t.step("Fix it and run again passes", async () => {
      await t.tap(panel.getByRole("button", { name: "Fix it and run again" }));
      await passesAgain(t);
    });
  },

  [READY_AUTO]: async (t) => {
    const map = { areas: [{ name: "Shop", screens: [readyScreen("home", "Home", "node qa/ctl.mjs qa run home"), readyScreen("cart", "Cart", "node qa/ctl.mjs qa run cart")] }] };
    const repo = t.fixture("shop", { files: { "threadline/map.json": map, "qa/ctl.mjs": READY_CTL } });
    await t.open(repo, { name: "map" });
    await t.step("Run all with Docker Desktop off starts it without asking", async () => {
      const kept = await t.rpc("map.ready_settings", { repo: t.repo });
      if (!kept.fix_without_asking || kept.install_without_asking) throw new Error(`defaults ${JSON.stringify(kept)}`);
      await t.tap(t.page.getByRole("button", { name: "Run all", exact: true }));
      await t.see(t.page.getByRole("heading", { name: "Getting ready…" }), 20_000);
      await t.see(readyPanel(t).getByText("Fixing the Mac without asking. The runs start once everything is ready."), 10_000);
      await t.see(readyPanel(t).getByText("Without asking").first());
      await t.see(readyPanel(t).getByRole("list", { name: "Done so far" }));
      if (await readyPanel(t).getByRole("button", { name: "Start and run" }).count()) throw new Error("asked although the setting is on");
      await t.until(() => macCalls(t.fakeDir, "open").length > 0, { what: "Docker to start by itself" });
    });
    await readyShot(t, "auto", async () => t.see(t.page.getByRole("heading", { name: /Getting ready|실행 준비 중/ }), 10_000));
    await t.step("Run all passes and the map keeps what was done", async () => {
      await t.see(t.page.getByText("Ran 2 screens · 2 passed · 0 failed"), 40_000);
      const fixed = t.page.getByRole("status", { name: /^Fixed on the Mac · \d+$/ });
      await t.see(fixed);
      await t.tap(fixed.getByText(/^Fixed on the Mac/));
      await t.see(fixed.getByText(/^Start Docker · /));
      await t.see(fixed.getByText(/^Ready in \d+ s$/).first());
      await readyShot(t, "fixed", async () => t.see(t.page.getByRole("status", { name: /^(Fixed on the Mac|Mac에서 처리한 작업)/ }), 10_000));
      await t.tap(fixed.getByRole("button", { name: "Dismiss" }));
      await t.until(async () => (await fixed.count()) === 0, { what: "the log to go" });
    });
    await t.step("Settings has the switch, on for this repository", async () => {
      await t.nav("Settings", "Folders and storage");
      const sw = t.page.getByRole("switch", { name: "Fix the Mac without asking" });
      await sw.scrollIntoViewIfNeeded();
      await t.see(sw);
      if ((await sw.getAttribute("aria-checked")) !== "true") throw new Error("not on by default");
      if ((await t.page.getByRole("switch", { name: "Install missing tools without asking" }).getAttribute("aria-checked")) !== "false") throw new Error("installing is on by default");
      await t.tap(sw);
      await t.until(async () => !(await t.rpc("map.ready_settings", { repo: t.repo })).fix_without_asking, { what: "the switch to be kept" });
      await t.lang("ko");
      await t.see(t.page.getByRole("switch", { name: "묻지 않고 Mac 준비" }));
    });
  },

  [READY_AGAIN]: async (t) => {
    const sock = `"$THREADLINE_IDB_DIR/${SIM_UDID}_companion.sock"`;
    const answers = `node -e 'require("net").connect(process.argv[1]).on("connect",()=>process.exit(0)).on("error",()=>process.exit(1))' ${sock}`;
    const script = [
      "#!/bin/sh",
      'dir="$THREADLINE_RUN_DIR"',
      "if ! " + answers + "; then",
      `  echo "FAIL home — 앱을 띄우지 못함: Command failed: idb ui describe-all --udid ${SIM_UDID} --json"`,
      `  printf '{"steps":[{"journey":"Open it","name":"Open it","status":"fail","detail":"Command failed: idb ui describe-all --udid ${SIM_UDID} --json"}]}' > "$dir/manifest.json"`,
      "  exit 1",
      "fi",
      `printf '{"steps":[{"journey":"Open it","name":"Open it","status":"pass","detail":""}]}' > "$dir/manifest.json"`,
      'echo "home: passed"',
    ].join("\n");
    const map = { areas: [{ name: "Shop", screens: [readyScreen("home", "Home", "sh journeys/heal.sh")] }] };
    await t.open(t.fixture("shop", { files: { "threadline/map.json": map, "journeys/heal.sh": script } }), { name: "map" });
    await t.step("Run Home while the simulator's control helper is gone", async () => {
      await runHome(t);
      await t.see(t.page.getByRole("heading", { name: "Home stopped on the Mac" }), 30_000);
      await t.see(readyPanel(t).getByText("Something on the Mac stopped it, not the app. Once it’s fixed, Home runs again."));
    });
    await readyShot(t, "again", async () => t.see(t.page.getByRole("heading", { name: /Home stopped on the Mac|Home 중단/ }), 10_000));
    await t.step("It starts the helper without asking and Home passes", async () => {
      await t.until(async () => (await t.rpc("map.runs", { repo: t.repo, screen: "home", feature: null })).some((r) => r.finished_ms && r.exit_code === 0), { timeout: 40_000, what: "Home to run again and pass" });
      if (macCalls(t.fakeDir, "idb_companion").length !== 1) throw new Error("the helper didn't start once");
      const runs = await t.rpc("map.runs", { repo: t.repo, screen: "home", feature: null });
      if (runs.length !== 2) throw new Error(`ran ${runs.length} times`);
    });
  },
  [ANDROID_RUN]: async (t) => {
    const repo = androidShop(t);
    await t.open(repo, { name: "map" });
    await askFirst(t);
    const panel = t.page.getByRole("complementary", { name: "Home" });
    await t.step("The emulator is off: the run asks to start it, without a window", async () => {
      await runHome(t);
      const start = t.page.getByRole("alert", { name: "No Android emulator is running" });
      await t.see(start, 30_000);
      await t.tap(start.getByRole("button", { name: "Start Pixel_7" }));
      await t.until(async () => (await t.rpc("map.runs", { repo: t.repo, screen: "home", feature: null })).length >= 2, { timeout: 30_000, what: "the run to start again once the emulator is up" });
      const call = macCalls(t.fakeDir, "emulator").find((c) => c.args.includes("-avd"));
      if (!call?.args.includes("-no-window")) throw new Error(`the emulator started with ${JSON.stringify(call?.args)}`);
    });
    await t.step("The journey drives emulator-5554 and its screen plays as video", async () => {
      const stream = await t.until(async () => (await t.rpc("map.runs", { repo: t.repo, screen: "home", feature: null })).find((r) => r.stream)?.stream, { timeout: 30_000, what: "the run to get the emulator's video" });
      if (stream.kind !== "h264" || !stream.url.endsWith("/device/emulator-5554")) throw new Error(JSON.stringify(stream));
      await t.see(panel.locator("canvas[data-ready]"), 15_000);
      if (!macCalls(t.fakeDir, "adb").some((c) => c.args.includes("screenrecord") && c.args.includes("emulator-5554"))) throw new Error("adb screenrecord wasn't asked for the emulator");
      await snap(t, "map-android-run", async () => {
        if (!(await panel.locator("canvas[data-ready]").isVisible().catch(() => false))) await t.tap(t.page.getByRole("button", { name: "Watch", exact: true }).first());
        await t.see(panel.locator("canvas[data-ready]"), 15_000);
      });
    });
    await t.step("Every step passed with a screenshot, and the taps went through adb", async () => {
      const run = await t.until(async () => (await t.rpc("map.runs", { repo: t.repo, screen: "home", feature: null })).find((r) => r.finished_ms && r.exit_code === 0), { timeout: 45_000, what: "a passing run" });
      if (run.target !== "Android" || run.steps.length !== 4 || run.steps.some((s) => s.status !== "pass" || !s.screenshot)) throw new Error(JSON.stringify(run.steps));
      const taps = macCalls(t.fakeDir, "adb").filter((c) => c.args.join(" ").includes("input tap"));
      if (taps.length !== 2 || !taps.every((c) => c.args[1] === "emulator-5554")) throw new Error(`taps: ${JSON.stringify(taps.map((c) => c.args))}`);
      await t.see(panel.getByText("Opens the cart"), 15_000);
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByText("Home", { exact: true }).first());
      await t.tap(t.page.getByRole("tab", { name: "Runs" }));
      await t.see(t.page.getByText("on Android").first(), 15_000);
    });
  },
  ...BEFORE_AFTER,
};
