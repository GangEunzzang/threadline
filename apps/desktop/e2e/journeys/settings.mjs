import { costlyFeature } from "../lib/costs.mjs";
import { bigRepo } from "../lib/bigrepo.mjs";
import { seed as seedNotion, startNotion, TOKEN as NOTION_TOKEN } from "../fakes/notion.mjs";
import { execFile, execFileSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "..");
const CLI = process.env.THREADLINE_CLI_BIN ?? join(process.env.CARGO_TARGET_DIR ?? join(ROOT, "target"), "debug", "threadline");
const TOOLS_JOURNEYS = ["Tools for agents: one server for several agents", "Tools for agents: install and export skills"];

/** The tools journeys get a home folder of their own, with fake agent settings, so no other journey sees them. */
const toolsHome = (work, journey) => join(work, "tools-home", String(TOOLS_JOURNEYS.indexOf(journey)));

const KOREAN_WALK = "Every page in Korean: no destructive primary";
/**
 * Where the walk keeps a picture of every page (SETTINGS_SHOTS=<folder>). SETTINGS_FIXTURE=bigco walks the big backend instead of the sparse app,
 * and SETTINGS_FIXTURE=<a copy of a repository> walks that one. SETTINGS_WINDOWS=1280x800:dark,1024x768:light walks other windows than the two it holds.
 */
const SHOTS = process.env.SETTINGS_SHOTS;
const notion = await startNotion();

export const env = ({ work, journey, dataDir }) => {
  if (journey === CRASH_JOURNEY) crashDirs.set(journey, seedCrashes(dataDir));
  if (journey === KOREAN_WALK) {
    crashDirs.set(journey, seedCrashes(dataDir));
    return { THREADLINE_NOTION_BASE: notion.url, THREADLINE_OAUTH_PORT: "0" };
  }
  if (!TOOLS_JOURNEYS.includes(journey)) return {};
  const home = toolsHome(work, journey);
  mkdirSync(home, { recursive: true });
  writeFileSync(join(home, ".gitconfig"), "[user]\n\tname = Threadline E2E\n\temail = e2e@threadline.invalid\n[init]\n\tdefaultBranch = main\n");
  return { HOME: home, CLAUDE_CONFIG_DIR: join(home, ".claude"), CODEX_HOME: join(home, ".codex") };
};

const CODEX_TOML = "# my codex settings\nmodel = \"gpt-5\"\n\n[mcp_servers.docs]\ncommand = \"docs-mcp\" # keep this comment\nargs = [\"--stdio\"]\n";

/** Claude Code, Codex and Cursor settings as people have them, and one skill for each of the first two. */
function seedAgents(home) {
  const put = (path, body) => {
    mkdirSync(dirname(join(home, path)), { recursive: true });
    writeFileSync(join(home, path), body);
  };
  put(".claude/.claude.json", JSON.stringify({ numStartups: 4, mcpServers: { github: { type: "stdio", command: "gh-mcp", args: [] } }, projects: {} }, null, 2) + "\n");
  put(".codex/config.toml", CODEX_TOML);
  put(".cursor/mcp.json", "{}\n");
  put(".claude/skills/pdf-tools/SKILL.md", "---\nname: pdf-tools\ndescription: Fill and read PDF forms\n---\nUse pdftk.\n");
  put(".codex/skills/release-notes/SKILL.md", "---\nname: release-notes\ndescription: Draft release notes from merged pull requests\n---\nRead the log.\n");
}

function cli(t, ...args) {
  return new Promise((resolve, reject) => {
    execFile(CLI, args, { cwd: t.repo, env: { ...process.env, THREADLINE_SOCKET: t.client.sock, THREADLINE_REPO: t.repo }, timeout: 60_000 }, (err, stdout, stderr) => (err ? reject(new Error(stderr || err.message)) : resolve(stdout)));
  });
}

async function openTools(t) {
  await t.open(t.fixture("pocket"));
  await t.nav("Settings", "Agents");
  await t.tap(t.page.getByRole("button", { name: "Tools for agents", exact: true }));
  await t.see(t.page.getByRole("tablist", { name: "Tools for agents" }));
}

/** Every page of Settings by its name in the list, in order. */
const PAGES = [
  "General", "Appearance", "Notifications", "Voice", "This Mac", "Phone and other computers", "Usage", "Agents", "Accounts", "What agents can use", "Agents outside Threadline",
  "Git hosts", "Issues", "Notion", "Confluence", "Bots", "Work in this repository", "Folders and storage", "Privacy", "Diagnostics", "Updates",
];

const pages = (t) => t.page.getByRole("navigation", { name: /^(Settings pages|설정 페이지)$/ });
const title = (t, name) => t.page.locator("main").getByRole("heading", { name, exact: true, level: 1 });

async function openSettings(t, page = "General") {
  await t.open(t.fixture());
  await t.nav("Settings", page);
  await t.see(title(t, page));
}

const CRASH_JOURNEY = "Diagnostics groups repeated reports and clears them";
const crashDirs = new Map();

/** Thirty freezes of different lengths, two errors that differ only in a number and one crash of the background service, as the app and the service write them. */
function seedCrashes(dataDir) {
  const dir = join(dataDir, "logs", "crashes");
  mkdirSync(dir, { recursive: true });
  const now = Date.now();
  const put = (at, source, kind, message, details) => writeFileSync(join(dir, `${at}-${source}.json`), JSON.stringify({ source, kind, at_ms: at, version: "0.1.0", os: "macos aarch64", message, details }));
  for (let i = 0; i < 30; i++) {
    const secs = 5 + ((i * 7) % 35);
    put(now - 120_000 - i * 3_600_000, "app", "hang", i === 4 ? `The window stopped responding and was reloaded after ${secs} s` : `The window stopped responding for ${secs} s`, `Recovered after ${secs} s\nScreen: docs`);
  }
  for (let i = 0; i < 2; i++) put(now - 900_000 - i * 1000, "app", "error", `TypeError: rows[${i}] has no title`, "render@app.js:1:1");
  put(now - 500_000, "daemon", "panic", "the list had no first entry", "0: frame");
  return dir;
}

/** Labels that take something away: never on a filled button. */
const DESTRUCTIVE = /연결 끊기|연결 해제|삭제|지우기|제거|초기화|Disconnect|Delete|Remove|Clear|Reset|Sign out|로그아웃/;

const section = (t, name) => t.page.getByRole("heading", { name, exact: true }).first();

/** A stand-in for Discord and Slack: every POST it gets, by path. */
async function hookServer() {
  const got = [];
  const server = createServer((req, res) => {
    let body = "";
    req.on("data", (d) => (body += d));
    req.on("end", () => {
      got.push({ path: req.url, body: JSON.parse(body || "{}") });
      res.writeHead(req.url.startsWith("/api/webhooks") ? 204 : 200).end(req.url.startsWith("/api/webhooks") ? undefined : "ok");
    });
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  return { got, base: `http://127.0.0.1:${server.address().port}`, close: () => server.close() };
}

/** A finished run of the shop's Home screen in `.threadline/runs`, with a screenshot and recordings of `videos` kilobytes each. */
function seedRun(repo, { id, at, passed, videos }) {
  const dir = join(repo, ".threadline", "runs", id);
  mkdirSync(dir, { recursive: true });
  const run = { id, screen: "home", command: "node journeys/home.mjs", started_ms: at, finished_ms: at + 5000, exit_code: passed ? 0 : 1, steps: [{ journey: "Add to cart", name: "Open the page", status: passed ? "pass" : "fail", screenshot: "1.jpg" }], video: "run.mp4" };
  writeFileSync(join(dir, "run.json"), JSON.stringify(run));
  writeFileSync(join(dir, "1.jpg"), Buffer.alloc(2048));
  for (const [name, kb] of Object.entries(videos)) writeFileSync(join(dir, name), Buffer.alloc(kb * 1024));
  return dir;
}

// why: memory on This Mac is measured only on macOS.
export const macOnly = ["Memory on This Mac with a report to copy"];

export default {
  "Usage per repository and week": async (t) => {
    await t.step("Two repositories: three runs in the pocket app, none in the shop", async () => {
      const [, pocket] = await t.openAll([t.fixture("shop"), t.fixture("pocket")]);
      await costlyFeature(t, pocket.path);
    });
    const usage = () => t.page.getByRole("table", { name: "Usage" });
    await t.step("Settings → Usage", async () => {
      await t.nav("Settings", "Usage");
      await usage().scrollIntoViewIfNeeded();
      const pocket = usage().getByRole("rowgroup", { name: /^pocket-/ });
      await t.see(pocket.getByText("This week"));
      await t.see(pocket.getByText("1 retried"));
      await t.see(pocket.getByText("70k · 4.3k"));
      await t.see(pocket.getByText("$0.84"));
      await t.see(pocket.getByText("Some runs show time only"));
      await t.see(usage().getByRole("rowgroup", { name: /^shop-/ }).getByText("No agent runs in the last 6 weeks."));
      await t.see(t.page.locator('main [title$="prices.json"]'));
    });
    await t.step("One repository at a time", async () => {
      await t.page.getByRole("combobox", { name: "Repository" }).selectOption({ label: (await usage().getByRole("rowgroup").first().getAttribute("aria-label")) ?? "" });
      await t.until(async () => (await usage().getByRole("rowgroup").count()) === 1, { what: "one repository" });
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.nav("Settings", "Usage");
      await usage().scrollIntoViewIfNeeded();
      await t.see(usage().getByText("$0.84"));
    });
  },
  "Run storage: clean up old videos and keep a run": async (t) => {
    const repo = t.fixture();
    const now = Date.now();
    const leftover = seedRun(repo, { id: `${now - 50_000}-home`, at: now - 50_000, passed: true, videos: { "run.mp4": 100, "raw.mp4": 400 } });
    await t.step("Opening the repository drops a leftover raw recording", async () => {
      await t.open(repo);
      await t.until(() => !existsSync(join(leftover, "raw.mp4")), { what: "raw.mp4 to go" });
      if (!existsSync(join(leftover, "run.mp4"))) throw new Error("the run's own recording went too");
    });
    const dirs = [40_000, 30_000, 20_000, 10_000].map((ago, i) => seedRun(repo, { id: `${now - ago}-home`, at: now - ago, passed: i !== 1, videos: { "run.mp4": 300 } }));
    await t.step("Settings shows the runs and their size", async () => {
      await t.nav("Settings", "Folders and storage");
      const h = section(t, "Run storage");
      await h.scrollIntoViewIfNeeded();
      await t.see(h);
      await t.see(t.page.getByText(/5 runs · videos 1\.3 MB|5 runs · videos 1 MB/));
      await t.see(t.page.getByRole("progressbar", { name: "Storage used" }));
    });
    await t.step("Clean up now keeps video for the newest two runs and the newest failure", async () => {
      await t.tap(t.page.getByRole("button", { name: "Clean up now" }));
      await t.see(t.page.getByText(/Freed \d+ KB/));
      const kept = [leftover, ...dirs].map((d) => existsSync(join(d, "run.mp4")));
      if (JSON.stringify(kept) !== JSON.stringify([false, false, true, true, true])) throw new Error(`videos kept: ${kept}`);
      if (![leftover, ...dirs].every((d) => existsSync(join(d, "1.jpg")))) throw new Error("a screenshot went");
      const cleared = JSON.parse(readFileSync(join(leftover, "run.json"), "utf8"));
      if (cleared.video !== null || !cleared.video_cleared) throw new Error(`run.json: ${JSON.stringify(cleared)}`);
    });
    await t.step("Keep a run from the map", async () => {
      await t.nav("Map");
      const row = t.page.getByRole("button", { name: /^Home/ }).first();
      if ((await row.getAttribute("aria-expanded")) !== "true") await t.tap(row);
      await t.tap(t.page.getByRole("tab", { name: "Runs" }));
      await t.see(t.page.getByText(/^All runs .* of 1\.0 GB · videos/));
      const chips = t.page.getByRole("listbox", { name: "Runs" }).getByRole("option");
      await t.tap(chips.nth(2));
      await t.tap(t.page.getByRole("button", { name: "Keep this run" }));
      await t.see(t.page.getByRole("button", { name: "Kept", pressed: true }));
      await t.until(() => JSON.parse(readFileSync(join(dirs[1], "run.json"), "utf8")).pinned, { what: "the pin to be saved" });
    });
    await t.step("Fewer videos: the kept run keeps its video", async () => {
      await t.nav("Settings", "Folders and storage");
      await section(t, "Run storage").scrollIntoViewIfNeeded();
      await t.page.getByRole("combobox", { name: "Keep videos" }).selectOption({ label: "Newest run" });
      await t.until(() => !existsSync(join(dirs[2], "run.mp4")), { what: "the second newest video to go" });
      if (!existsSync(join(dirs[3], "run.mp4")) || !existsSync(join(dirs[1], "run.mp4"))) throw new Error("the newest or the kept run lost its video");
      await t.see(t.page.getByText(/· 1 kept/));
    });
    await t.step("Korean and dark", async () => {
      await t.lang("ko");
      await t.theme("dark");
      const h = section(t, "실행 기록 저장 공간");
      await h.scrollIntoViewIfNeeded();
      await t.see(h);
      await t.see(t.page.getByRole("button", { name: "지금 정리" }));
      await t.see(t.page.getByText(/실행 기록 5개 · 영상/));
    });
  },

  "Walk every section": async (t) => {
    const errors = [];
    t.page.on("pageerror", (e) => errors.push(String(e)));
    await t.step("Open Settings from the sidebar: General, and the list of pages", async () => {
      await openSettings(t);
      const names = await pages(t).getByRole("button").filter({ has: t.page.locator("svg") }).allInnerTexts();
      if (JSON.stringify(names.map((n) => n.trim())) !== JSON.stringify(PAGES)) throw new Error(`the pages are ${names.join(", ")}`);
    });
    for (const name of PAGES) {
      await t.step(`See ${name}`, async () => {
        const item = pages(t).getByRole("button", { name, exact: true });
        await t.tap(item);
        await t.see(title(t, name));
        if ((await item.getAttribute("aria-current")) !== "page") throw new Error(`${name} isn't marked as the current page`);
        if ((await t.page.locator("main h1").count()) !== 1) throw new Error(`${name} shows ${await t.page.locator("main h1").count()} headlines`);
        const alerts = await t.page.locator("main").getByRole("alert").allInnerTexts();
        const bad = alerts.filter((a) => /couldn|failed|error/i.test(a));
        if (bad.length) throw new Error(`errors on ${name}: ${bad.join(" | ")}`);
      });
    }
    await t.step("Search finds a page by the name of a setting on it", async () => {
      const search = t.page.getByRole("searchbox", { name: "Search settings" });
      await search.fill("token");
      await t.until(async () => (await pages(t).getByRole("button", { name: "General", exact: true }).count()) === 0, { what: "the list to be filtered" });
      await t.see(pages(t).getByRole("button", { name: "Usage", exact: true }));
      await t.tap(pages(t).getByRole("button", { name: "Tokens", exact: true }));
      await t.see(title(t, "Usage"));
    });
    await t.step("Nothing matches: it says so, and clearing brings the list back", async () => {
      const search = t.page.getByRole("searchbox", { name: "Search settings" });
      await search.fill("zzzz");
      await t.see(pages(t).getByText("No setting matches “zzzz”."));
      await search.fill("");
      await t.see(pages(t).getByRole("button", { name: "General", exact: true }));
    });
    await t.step("Docs → ⋯ → Notion opens the Notion page of Settings", async () => {
      await t.nav("Docs");
      await t.more("Notion");
      await t.see(title(t, "Notion"));
      await t.until(async () => (await pages(t).getByRole("button", { name: "Notion", exact: true }).getAttribute("aria-current")) === "page", { what: "Notion to be the current page" });
    });
    await t.step("Settings opens again on the page used last", async () => {
      await t.tap(pages(t).getByRole("button", { name: "Voice", exact: true }));
      await t.see(title(t, "Voice"));
      await t.nav("Features");
      await t.page.keyboard.press("ControlOrMeta+,");
      await t.see(title(t, "Voice"));
    });
    await t.step("Settings in dark, still on that page", async () => {
      await t.theme("dark");
      await t.see(title(t, "Voice"));
    });
    await t.step("No page threw", async () => {
      if (errors.length) throw new Error(`page errors: ${errors.join(" | ")}`);
    });
  },

  [KOREAN_WALK]: async (t) => {
    const real = process.env.SETTINGS_FIXTURE?.startsWith("/") ? process.env.SETTINGS_FIXTURE : null;
    const fixture = real ? "real" : process.env.SETTINGS_FIXTURE === "bigco" ? "bigco" : "pocket";
    const windows = process.env.SETTINGS_WINDOWS?.split(",").map((w) => [...w.split(":")[0].split("x").map(Number), w.split(":")[1] ?? "light"]) ?? [[1440, 900, "solarized-dark"], [1728, 1084, "light"]];
    await t.step("A repository with Notion connected and crash reports, in Korean", async () => {
      if (real) {
        await t.open(real);
        const setup = await t.rpc("repo.setup", { repo: t.repo });
        if (!setup.configured) await t.rpc("config.save", { repo: t.repo, config: setup.config });
      } else if (fixture === "bigco") await bigRepo(t, { chat: 1 });
      else await t.open(t.fixture("pocket"));
      const ids = seedNotion(notion);
      const c = await t.rpc("notion.connect", { token: NOTION_TOKEN });
      if (c.state !== "connected") throw new Error(JSON.stringify(c));
      await t.rpc("notion.pick", { repo: t.repo, ids: [ids.handbook] });
      await t.lang("ko");
      await t.nav("설정");
    });
    for (const [width, height, theme] of windows) {
      await t.step(`${width}×${height}, ${theme}: no page has a filled button that disconnects, deletes or clears`, async () => {
        await t.page.setViewportSize({ width, height });
        await t.theme(theme);
        const names = await pages(t).getByRole("button").filter({ has: t.page.locator("svg") }).allInnerTexts();
        if (names.length !== PAGES.length) throw new Error(`${names.length} pages in the list`);
        const bad = [];
        for (const [i, raw] of names.entries()) {
          const name = raw.trim();
          await t.tap(pages(t).getByRole("button", { name, exact: true }));
          await t.see(title(t, name));
          await t.until(() => t.page.locator("main").evaluate((m) => ![...m.querySelectorAll("[aria-hidden]")].some((el) => /skeleton/i.test(String(el.className)) && el.checkVisibility()) && !/확인 중…|불러오는 중…/.test(m.textContent ?? "")), { what: `${name} to finish loading` });
          const found = await t.page.locator("main").evaluate((main) => {
            const filled = [...main.querySelectorAll("button")].filter((b) => /(^|\s)_?primary_/.test(typeof b.className === "string" ? b.className : "") && b.checkVisibility());
            return filled.map((b) => (b.textContent ?? "").trim());
          });
          for (const label of found) if (DESTRUCTIVE.test(label)) bad.push(`${name}: "${label}"`);
          if (found.length > 1) bad.push(`${name}: ${found.length} primary buttons (${found.join(", ")})`);
          if (SHOTS) {
            mkdirSync(SHOTS, { recursive: true });
            await t.page.screenshot({ path: join(SHOTS, `${fixture}-${width}-${theme}-${String(i + 1).padStart(2, "0")}.png`), fullPage: false });
            const scroller = t.page.locator("main [data-settings-body]");
            if ((await scroller.count()) && (await scroller.evaluate((el) => el.scrollHeight > el.clientHeight + 40))) {
              await scroller.evaluate((el) => el.scrollTo(0, el.scrollHeight));
              await t.page.screenshot({ path: join(SHOTS, `${fixture}-${width}-${theme}-${String(i + 1).padStart(2, "0")}b.png`) });
              await scroller.evaluate((el) => el.scrollTo(0, 0));
            }
          }
        }
        if (bad.length) throw new Error(bad.join("\n"));
        if (SHOTS) {
          for (const [file, view] of [["agent-tools", { name: "agent-tools" }], ["resources", { name: "resources" }], ["ports", { name: "ports" }], ["automations", { name: "automations" }], ["shortcuts", { name: "shortcuts" }]]) {
            await t.page.evaluate(([repo, v]) => localStorage.setItem(`threadline.view.${repo}`, JSON.stringify(v)), [t.repo, view]);
            await t.page.reload();
            await t.see(t.page.locator("main h1").first(), 15_000);
            await t.page.waitForLoadState("networkidle");
            await t.page.screenshot({ path: join(SHOTS, `${fixture}-${width}-${theme}-${file}.png`) });
          }
          await t.nav("저장소 설정");
          const secrets = t.page.getByRole("group", { name: "변수 추가" });
          await secrets.scrollIntoViewIfNeeded();
          await t.page.screenshot({ path: join(SHOTS, `${fixture}-${width}-${theme}-repo-setup-secrets.png`) });
          await t.nav("설정");
        }
      });
    }
  },

  "Keyboard in the sidebar and the shortcuts dialog": async (t) => {
    const focused = () => t.page.evaluate(() => {
      const el = document.activeElement;
      return el ? `${el.tagName.toLowerCase()}|${el.getAttribute("aria-label") ?? (el.textContent ?? "").trim().slice(0, 40)}` : "";
    });
    const ring = () => t.page.evaluate(() => {
      const el = document.activeElement;
      return !!el && el.matches(":focus-visible") && getComputedStyle(el).outlineStyle !== "none";
    });
    const status = () => t.page.locator("aside").getByRole("button", { name: /^\d+ agents ready$/ });
    // why: the app's window turns on tab-to-links (wry sets WKPreferences.tabFocusesLinks), so Tab stops at every control. The macOS test build of WebKit has it off, where Option+Tab does the same; on Linux WebKit plain Tab already stops everywhere and Alt+Tab moves nothing.
    const TAB = process.env.E2E_BROWSER === "webkit" && process.platform === "darwin" ? "Alt+Tab" : "Tab";
    await t.step("Open the status details and press Esc: focus is back on the status row, with its ring", async () => {
      await t.open(t.fixture());
      await t.see(status(), 15_000);
      await status().focus();
      await t.page.keyboard.press("Enter");
      await t.see(t.page.getByRole("dialog", { name: "Status" }));
      await t.page.keyboard.press("Escape");
      await t.until(async () => (await t.page.getByRole("dialog", { name: "Status" }).count()) === 0, { what: "the details to close" });
      if (!(await focused()).endsWith("ready")) throw new Error(`focus went to ${await focused()}`);
      if (!(await ring())) throw new Error("the status row has focus but no ring");
    });
    await t.step("A mouse click on the status row draws no ring", async () => {
      await t.page.locator("main").click({ position: { x: 400, y: 400 } });
      await t.tap(status());
      const drawn = await status().evaluate((el) => el.matches(":focus-visible"));
      await t.tap(status());
      if (drawn) throw new Error("a click left a focus ring on the status row");
    });
    await t.step("Shift+Tab walks back up the sidebar and Tab comes down the same way, never stuck", async () => {
      await status().focus();
      // why: Playwright's Linux build of WebKit moves focus with neither Tab nor Option+Tab (CI's screenshot shows the row still focused after the press), so there is no walk to check there. The app's window is macOS WebKit, where this step runs, and Chromium runs it on every platform.
      const before = await focused();
      await t.page.keyboard.press(`Shift+${TAB}`);
      const moves = (await focused()) !== before;
      await status().focus();
      if (!moves) {
        if (process.env.E2E_BROWSER !== "webkit" || process.platform === "darwin") throw new Error(`Shift+${TAB} left focus on ${before}`);
        console.log("       this WebKit build does not move focus with Tab; the walk is checked on macOS WebKit and in Chromium");
        return;
      }
      const up = [];
      for (let i = 0; i < 8; i++) {
        await t.page.keyboard.press(`Shift+${TAB}`);
        up.push(await focused());
        if (!(await ring())) throw new Error(`no focus ring on ${up.at(-1)}`);
      }
      if (new Set(up).size !== up.length) throw new Error(`Shift+Tab stopped moving: ${up.join(" → ")}`);
      const inSidebar = await t.page.evaluate(() => !!document.activeElement?.closest("aside"));
      if (!inSidebar) throw new Error(`Shift+Tab left the sidebar early: ${up.join(" → ")}`);
      const down = [];
      for (let i = 0; i < 8; i++) {
        await t.page.keyboard.press(TAB);
        down.push(await focused());
      }
      if (!down.at(-1).endsWith("ready")) throw new Error(`Tab didn't come back to the status row: ${down.join(" → ")}`);
      if (JSON.stringify(down.slice(0, -1)) !== JSON.stringify(up.slice(0, -1).reverse())) throw new Error(`Tab and Shift+Tab disagree: ${up.join(" → ")} / ${down.join(" → ")}`);
    });
    await t.step("Nothing that takes keyboard focus is invisible while it has it", async () => {
      await t.page.addStyleTag({ content: "*, *::before, *::after { transition: none !important; }" });
      // Focus arrives by the keyboard first, the way the first step showed (Enter, then Esc gives the row back with its ring): what is focused from there on counts as keyboard focus in every engine, also where Tab moves nothing.
      await status().focus();
      await t.page.keyboard.press("Enter");
      await t.see(t.page.getByRole("dialog", { name: "Status" }));
      await t.page.keyboard.press("Escape");
      await t.until(async () => (await t.page.getByRole("dialog", { name: "Status" }).count()) === 0, { what: "the details to close" });
      if (!(await ring())) throw new Error("the status row has no ring after Esc");
      const hidden = await t.page.evaluate(() => {
        const out = [];
        for (const el of document.querySelectorAll("a[href], button, input, select, textarea, [tabindex]")) {
          if (el.tabIndex < 0 || el.disabled || el.closest("[inert], [aria-hidden=true]") || !el.checkVisibility()) continue;
          el.focus();
          if (document.activeElement !== el) continue;
          const r = el.getBoundingClientRect();
          const seen = el.checkVisibility({ opacityProperty: true, visibilityProperty: true }) && r.width >= 4 && r.height >= 4 && !/rect\(0|inset\(50%\)|inset\(100%\)/.test(getComputedStyle(el).clip + getComputedStyle(el).clipPath);
          if (!seen) out.push(`${el.tagName.toLowerCase()} "${el.getAttribute("aria-label") ?? (el.textContent ?? "").trim().slice(0, 30)}" ${Math.round(r.width)}×${Math.round(r.height)}`);
        }
        return out;
      });
      if (hidden.length) throw new Error(`focusable but invisible: ${hidden.join(" | ")}`);
    });
    await t.step("⌘/ opens the shortcuts: Close has a ring from the keyboard and Esc gives focus back", async () => {
      await status().focus();
      await t.page.keyboard.press("ControlOrMeta+/");
      const dialog = t.page.getByRole("dialog");
      await t.see(dialog);
      const close = dialog.getByRole("button", { name: "Close" }).first();
      await t.see(close);
      for (let i = 0; i < 12 && !(await close.evaluate((el) => el === document.activeElement)); i++) await t.page.keyboard.press(TAB);
      if (!(await close.evaluate((el) => el === document.activeElement))) throw new Error("Tab never reaches Close");
      if (!(await ring())) throw new Error("Close has focus but no ring");
      await t.page.keyboard.press("Escape");
      await t.until(async () => (await t.page.getByRole("dialog").count()) === 0, { what: "the dialog to close" });
      if (!(await focused()).endsWith("ready")) throw new Error(`focus went to ${await focused()}`);
    });
  },

  "Shortcuts are grouped by where they apply": async (t) => {
    const groups = () => t.page.locator("[data-shortcut-group]");
    await t.step("Shortcuts: one block per place, none longer than 30 rows, no row outside a block", async () => {
      await t.open(t.fixture(), { name: "shortcuts" });
      await t.see(t.page.getByRole("table", { name: "Shortcuts" }));
      const sizes = await groups().evaluateAll((els) => els.map((el) => ({ name: el.getAttribute("aria-label"), rows: el.querySelectorAll("[role=row]").length - 1 })));
      if (sizes.length < 5) throw new Error(`only ${sizes.length} groups`);
      const long = sizes.filter((g) => g.rows > 30 || g.rows < 1);
      if (long.length) throw new Error(`groups out of bounds: ${long.map((g) => `${g.name} ${g.rows}`).join(", ")}`);
      const loose = await t.page.getByRole("table", { name: "Shortcuts" }).evaluate((table) => [...table.querySelectorAll("[role=row]")].filter((r) => !r.closest("[role=rowgroup]") && !r.querySelector("[role=columnheader]")).length);
      if (loose) throw new Error(`${loose} rows sit outside a group`);
    });
    await t.step("The keys line up across the groups, and the place is said once: in the group's head", async () => {
      const lefts = await t.page.locator("[data-shortcut-group] [role=row] > [role=cell]:last-child").evaluateAll((els) => [...new Set(els.filter((el) => !el.closest("[role=row]").querySelector("[role=rowheader]")).map((el) => Math.round(el.getBoundingClientRect().left)))]);
      if (lefts.length !== 1) throw new Error(`the keys start at ${lefts.join(", ")}`);
      if (await t.page.getByRole("columnheader", { name: "Where" }).count()) throw new Error("the place is still a column");
    });
    await t.step("Search narrows across groups and drops the empty ones", async () => {
      await t.page.getByRole("textbox", { name: "Find a shortcut" }).fill("palette");
      await t.until(async () => (await groups().count()) === 1, { what: "one group left" });
      await t.see(groups().getByText("Command palette", { exact: true }));
      await t.page.getByRole("textbox", { name: "Find a shortcut" }).fill("zzzz");
      await t.see("No shortcut matches “zzzz”.");
      if (await groups().count()) throw new Error("an empty group stays");
    });
    await t.step("Korean, Solarized dark", async () => {
      await t.lang("ko");
      await t.theme("solarized-dark");
      await t.see(groups().first());
      if (SHOTS) await t.page.screenshot({ path: join(SHOTS, "shortcuts-solarized-dark.png") });
    });
  },

  "One left edge on every list page": async (t) => {
    const LIST = [{ name: "brief" }, { name: "work" }, { name: "features" }, { name: "releases" }, { name: "ports" }, { name: "sessions" }, { name: "automations" }, { name: "resources" }, { name: "agents" }];
    const NARROW = ["general", "notifications", "usage", "notion", "diagnostics"];
    // why: WebKit reserves no gutter for `scrollbar-gutter: stable` while scrollbars are styled, so the scrollers always show their (transparent) track instead.
    const edge = async (view) => {
      await t.page.evaluate(([repo, v]) => localStorage.setItem(`threadline.view.${repo}`, JSON.stringify(v)), [t.repo, view]);
      await t.page.reload();
      const h1 = t.page.locator("main h1").first();
      await h1.waitFor({ state: "visible", timeout: 15_000 }).catch(() => {
        throw new Error(`${view.name} has no headline`);
      });
      const measure = () => h1.evaluate((el) => {
        let p = el.parentElement;
        while (p && !/(auto|scroll)/.test(getComputedStyle(p).overflowY)) p = p.parentElement;
        const box = el.getBoundingClientRect();
        // What takes the headline's box away, when it has none: it left the page (a screen swaps its loading tree for the loaded one, and the node found a moment ago is no longer in it), or an ancestor is not drawn.
        let gone = el.isConnected ? "" : "the node was replaced";
        for (let a = el; a && !gone; a = a.parentElement) {
          const cs = getComputedStyle(a);
          if (cs.display === "none" || cs.contentVisibility === "hidden" || a.hidden) gone = `${a.tagName.toLowerCase()}.${String(a.className).split(" ")[0]} display:${cs.display} hidden:${a.hidden}`;
        }
        return { left: Math.round(box.left * 2) / 2, width: box.width, always: !!p && getComputedStyle(p).overflowY === "scroll", gone, said: (el.textContent ?? "").slice(0, 40), heads: document.querySelectorAll("main h1").length };
      });
      let last;
      let noted = false;
      const laid = await t.until(async () => {
        last = await measure();
        if (last.width === 0 && !noted) {
          noted = true;
          console.log(`       ${view.name}: the headline "${last.said}" was in the page with no box yet (${last.gone || "no hidden ancestor"}; ${last.heads} h1 in main)`);
        }
        return last.width > 0 ? last : null;
      }, { what: `${view.name}'s headline to have a box` }).catch(() => {
        throw new Error(`${view.name}: the headline "${last?.said}" has no box (${last?.gone || "no hidden ancestor"}; ${last?.heads} h1 in main)`);
      });
      return { left: laid.left, always: laid.always };
    };
    await t.step("A repository with a feature", async () => {
      await t.open(t.fixture());
      await t.rpc("feature.create", { repo: t.repo, description: "Bulk export of orders\nExport every order of a month as one file." });
    });
    for (const [width, height] of [[1440, 900], [1728, 1084]]) {
      await t.step(`${width}×${height}: list pages share one left edge and keep room for the scrollbar`, async () => {
        await t.page.setViewportSize({ width, height });
        const seen = [];
        for (const view of LIST) seen.push({ view: view.name, ...(await edge(view)) });
        const lefts = new Set(seen.map((s) => s.left));
        if (lefts.size !== 1) throw new Error(`left edges differ: ${seen.map((s) => `${s.view} ${s.left}`).join(", ")}`);
        const loose = seen.filter((s) => !s.always);
        if (loose.length) throw new Error(`a scrollbar would move the page on: ${loose.map((s) => s.view).join(", ")}`);
      });
      await t.step(`${width}×${height}: Settings pages share one left edge, short or long`, async () => {
        const seen = [];
        for (const at of NARROW) seen.push({ view: at, ...(await edge({ name: "settings", at })) });
        const lefts = new Set(seen.map((s) => s.left));
        if (lefts.size !== 1) throw new Error(`left edges differ: ${seen.map((s) => `${s.view} ${s.left}`).join(", ")}`);
        const loose = seen.filter((s) => !s.always);
        if (loose.length) throw new Error(`a scrollbar would move the page on: ${loose.map((s) => s.view).join(", ")}`);
      });
    }
  },

  [CRASH_JOURNEY]: async (t) => {
    const dir = crashDirs.get(CRASH_JOURNEY);
    const left = () => readdirSync(dir).filter((f) => f.endsWith(".json"));
    const group = (name) => t.page.locator("[data-crash-group]").filter({ hasText: name });
    await t.step("Settings → Diagnostics: 33 reports in three rows", async () => {
      await openSettings(t, "Diagnostics");
      await t.see(t.page.getByRole("status").filter({ hasText: "33 reports" }));
      await t.until(async () => (await t.page.locator("[data-crash-group]").count()) === 3, { what: "three rows" });
    });
    await t.step("Thirty freezes are one row with a count and the longest one", async () => {
      const freezes = group("The window stopped responding");
      await t.see(freezes.getByText(/^Window · 30 times · last \d+m ago · longest 33 s$/));
      if (await t.page.getByText(/stopped responding for \d+ s/).count()) throw new Error("single freezes are listed outside their row");
    });
    await t.step("Errors that differ only in a number are one row; the service's crash is its own", async () => {
      await t.see(group("The window hit an error").getByText(/^Window · 2 times · last/));
      await t.see(group("The background service stopped").getByText(/^Background service · /));
    });
    await t.step("The program's own message is quoted under the title, folded, never the title", async () => {
      const crash = group("The background service stopped");
      const titles = await t.page.locator("[data-crash-group] [data-crash-title]").allInnerTexts();
      if (titles.some((x) => /no first entry|TypeError/.test(x))) throw new Error(`a raw message is a title: ${titles.join(" | ")}`);
      const fold = crash.getByRole("button", { name: "Show the technical detail" });
      if ((await fold.getAttribute("aria-expanded")) !== "false") throw new Error("the technical detail starts open");
      await t.tap(fold);
      await t.see(crash.locator("pre").getByText("the list had no first entry", { exact: true }));
      await t.tap(fold);
    });
    await t.step("Show: the report as it would be sent, and each time, five at first", async () => {
      const freezes = group("The window stopped responding");
      await t.tap(freezes.getByRole("button", { name: "Show the report that would be sent" }));
      await t.see(freezes.locator("pre").getByText(/Recovered after \d+ s/));
      await t.see(freezes.getByText("Each time"));
      if ((await freezes.getByRole("listitem").filter({ hasText: /stopped responding/ }).count()) !== 5) throw new Error("not five times at first");
      await t.tap(freezes.getByRole("button", { name: "Show 20 more" }));
      await t.until(async () => (await freezes.getByRole("listitem").filter({ hasText: /stopped responding/ }).count()) === 25, { what: "25 times" });
      await t.see(freezes.getByText("The window stopped responding and was reloaded after 33 s"));
    });
    await t.step("Korean: a freeze reads in Korean", async () => {
      await t.lang("ko");
      await t.see(title(t, "진단"));
      await t.see(group("백그라운드 서비스가 멈췄어요").getByRole("button", { name: "기술 정보 보기" }));
      await t.see(group("창이 응답하지 않았어요").getByText(/^창 · 30회 · 마지막 \d+분 전 · 가장 길게 33초$/));
      await t.lang("en");
      await t.see(title(t, "Diagnostics"));
    });
    await t.step("Delete on the errors' row removes both files", async () => {
      await t.tap(group("The window hit an error").getByRole("button", { name: "Delete these 2 reports" }));
      await t.until(() => left().length === 31, { what: "31 files left" });
      await t.see(t.page.getByRole("status").filter({ hasText: "31 reports" }));
    });
    await t.step("Clear all asks first, then nothing is left", async () => {
      await t.tap(t.page.getByRole("button", { name: "Clear all", exact: true }));
      const dialog = t.page.getByRole("dialog", { name: "Delete all 31 reports?" });
      await t.see(dialog);
      if (left().length !== 31) throw new Error("reports went before the answer");
      await t.tap(dialog.getByRole("button", { name: "Clear all", exact: true }));
      await t.see("No crash reports.");
      await t.until(() => left().length === 0, { what: "an empty folder" });
      if (await t.page.getByRole("button", { name: "Clear all", exact: true }).count()) throw new Error("Clear all stays with nothing to clear");
    });
    await t.step("Diagnostics in dark", async () => {
      await t.theme("dark");
      await t.see("No crash reports.");
    });
  },

  "Switch language and theme": async (t) => {
    await t.step("Open Settings", () => openSettings(t));
    await t.step("Pick 한국어", async () => {
      await t.tap(t.page.getByRole("radiogroup", { name: "Language", exact: true }).getByRole("radio", { name: "한국어" }));
      await t.see(title(t, "일반"));
      await t.see(pages(t).getByRole("button", { name: "모양", exact: true }));
      await t.see(t.page.locator("aside").getByRole("button", { name: "도움말과 설정", exact: true }));
      await t.see(t.page.locator("aside").getByRole("navigation", { name: "작업", exact: true }).getByRole("button", { name: "기능", exact: true }));
    });
    await t.step("Page names are all Korean", async () => {
      const titles = [...(await pages(t).getByRole("button").allInnerTexts()), ...(await pages(t).getByRole("group").evaluateAll((els) => els.map((el) => el.getAttribute("aria-label") ?? "")))];
      if (titles.length < 20) throw new Error(`only ${titles.length} names in the list`);
      const english = titles.filter((s) => /^[A-Za-z][A-Za-z ·&-]+$/.test(s.trim()) && !/^(Git|Slack|GitHub|Linear|Jira|Notion|Confluence|Threadline)/.test(s.trim()));
      if (english.length) throw new Error(`English page names in Korean: ${english.join(", ")}`);
    });
    await t.step("Pick the dark theme", async () => {
      await t.tap(pages(t).getByRole("button", { name: "모양", exact: true }));
      await t.tap(t.page.getByRole("radio", { name: /다크|Dark/ }).first());
      const dark = await t.page.evaluate(() => document.documentElement.dataset.theme ?? document.documentElement.className);
      if (!/dark/.test(dark)) throw new Error(`theme is "${dark}"`);
    });
    await t.step("Back to English and light", async () => {
      await t.tap(pages(t).getByRole("button", { name: "일반", exact: true }));
      await t.tap(t.page.getByRole("radiogroup", { name: "언어", exact: true }).getByRole("radio", { name: "English" }));
      await t.see(title(t, "General"));
      await t.tap(pages(t).getByRole("button", { name: "Appearance", exact: true }));
      await t.tap(t.page.getByRole("radio", { name: "Light", exact: true }));
      const stored = await t.page.evaluate(() => [localStorage.getItem("threadline.lang"), localStorage.getItem("threadline.theme")]);
      if (stored[0] !== "en" || stored[1] !== "light") throw new Error(`stored ${stored.join(", ")}`);
    });
  },

  "Korean reaches the text the service writes": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("A feature with an approved spec", async () => {
      f = await t.feature("Show the cart count in the header", { build: false });
      await t.goFeature(f.id);
      await t.see("Waiting for design");
    });
    await t.step("Switch to 한국어 in Settings and go back", async () => {
      await t.nav("Settings", "General");
      await t.tap(t.page.getByRole("radiogroup", { name: "Language", exact: true }).getByRole("radio", { name: "한국어" }));
      await t.tap(t.page.getByRole("button", { name: /^기능/ }).first());
      await t.tap(t.page.getByText("Show the cart count in the header").first());
      await t.see("디자인을 기다리고 있어요");
    });
    await t.step("After the app starts again it's still Korean", async () => {
      await t.page.reload();
      await t.see(t.page.getByRole("button", { name: /^기능/ }).first());
      await t.page.waitForTimeout(1500);
      const main = await t.page.locator("main").innerText();
      const english = ["Waiting for design", "Approved", "Waiting"].filter((w) => main.includes(w));
      if (english.length) throw new Error(`English from the service in Korean: ${english.join(", ")}`);
    });
  },

  "Notifications and command defaults": async (t) => {
    await t.step("Open Settings → Notifications", () => openSettings(t, "Notifications"));
    await t.step("Turn notifications off", async () => {
      const sw = t.page.getByRole("switch", { name: "Notifications" });
      const before = await sw.getAttribute("aria-checked");
      await t.tap(sw);
      await t.until(async () => (await sw.getAttribute("aria-checked")) !== before, { what: "the notifications switch" });
    });
    await t.step("New chats can't run commands", async () => {
      await t.tap(pages(t).getByRole("button", { name: "Agents", exact: true }));
      const sw = t.page.getByRole("switch", { name: "Allow commands by default" });
      await t.tap(sw);
      await t.until(async () => (await t.page.evaluate(() => Object.entries(localStorage).some(([k, v]) => /allow/i.test(k) && v === "false"))), { what: "the saved default" });
    });
    await t.step("Shortcuts → Change opens the shortcuts screen", async () => {
      await t.tap(pages(t).getByRole("button", { name: "General", exact: true }));
      await t.tap(t.page.getByRole("button", { name: "Change", exact: true }));
      await t.see(t.page.getByRole("heading", { name: /Shortcuts|Keyboard shortcuts/ }).first());
    });
  },

  "Add a plain variable": async (t) => {
    await t.open(t.fixture());
    await t.step("Open Repository setup → Secrets and environment", async () => {
      await t.nav("Repository setup");
      const h = t.page.getByText("Secrets and environment").first();
      await h.scrollIntoViewIfNeeded();
      await t.see(h);
    });
    await t.step("Add SHOP_REGION as a plain value", async () => {
      await t.page.getByLabel("Name", { exact: true }).fill("shop_region");
      await t.page.getByLabel("Kept in").selectOption("plain");
      await t.page.getByLabel("Value", { exact: true }).fill("eu-west");
      await t.tap(t.page.getByRole("listitem").filter({ hasText: "Secrets and" }).getByRole("button", { name: "Add", exact: true }));
      await t.see(t.page.getByRole("button", { name: "Remove SHOP_REGION" }));
    });
    await t.step("Each input of the new variable has its label above it, not only a placeholder", async () => {
      const group = t.page.getByRole("group", { name: "Add a variable" });
      const labels = await group.locator("label > span").allInnerTexts();
      if (JSON.stringify(labels) !== JSON.stringify(["Name", "Kept in", "Value"])) throw new Error(`labels are ${labels.join(", ")}`);
      const above = await group.locator("label").evaluateAll((els) => els.every((el) => el.firstElementChild.getBoundingClientRect().bottom <= el.lastElementChild.getBoundingClientRect().top + 1));
      if (!above) throw new Error("a label is not above its input");
    });
    await t.step("It's kept in the app's data, not the repository", async () => {
      const saved = await t.rpc("env.get", { repo: t.repo });
      const row = saved.rows?.find((r) => r.name === "SHOP_REGION");
      if (!row) throw new Error(`env.get: ${JSON.stringify(saved).slice(0, 300)}`);
      const tracked = readdirSync(join(t.repo, "threadline"));
      if (tracked.some((f) => /env/i.test(f))) throw new Error(`env file in the repository: ${tracked.join(", ")}`);
    });
    await t.step("Remove it", async () => {
      await t.tap(t.page.getByRole("button", { name: "Remove SHOP_REGION" }));
      await t.until(async () => !(await t.rpc("env.get", { repo: t.repo })).rows?.some((r) => r.name === "SHOP_REGION"), { what: "the variable to go" });
    });
  },

  "Keep a secret without the keychain": async (t) => {
    await t.open(t.fixture());
    await t.step("Open Repository setup → Secrets and environment", async () => {
      await t.nav("Repository setup");
      const h = t.page.getByText("Secrets and environment").first();
      await h.scrollIntoViewIfNeeded();
      await t.see(h);
    });
    await t.step("Add SHOP_TOKEN as a keychain secret", async () => {
      await t.page.getByLabel("Name", { exact: true }).fill("shop_token");
      await t.page.getByLabel("Kept in").selectOption("keychain");
      await t.page.getByLabel("Secret value", { exact: true }).fill("tok-e2e-123");
      await t.tap(t.page.getByRole("listitem").filter({ hasText: "Secrets and" }).getByRole("button", { name: "Add", exact: true }));
      await t.see(t.page.getByRole("button", { name: "Remove SHOP_TOKEN" }));
    });
    await t.step("It reads back from the test store, not the login keychain", async () => {
      const row = (await t.rpc("env.get", { repo: t.repo })).rows?.find((r) => r.name === "SHOP_TOKEN");
      if (!row || row.missing || row.shown) throw new Error(`env.get: ${JSON.stringify(row)}`);
      const stores = readdirSync(join(t.work, "data")).map((d) => join(t.work, "data", d, "secrets.json")).filter(existsSync);
      const encoded = `b64:${Buffer.from("tok-e2e-123").toString("base64")}`;
      const store = stores.find((f) => readFileSync(f, "utf8").includes(encoded));
      if (!store) throw new Error(`no secrets.json holds the value: ${stores.join(", ")}`);
      if ((statSync(store).mode & 0o777) !== 0o600) throw new Error(`secrets.json mode ${(statSync(store).mode & 0o777).toString(8)}`);
    });
    await t.step("Remove it", async () => {
      await t.tap(t.page.getByRole("button", { name: "Remove SHOP_TOKEN" }));
      await t.until(async () => !(await t.rpc("env.get", { repo: t.repo })).rows?.some((r) => r.name === "SHOP_TOKEN"), { what: "the secret to go" });
    });
  },

  "Git hosts for a repository without a remote": async (t) => {
    await t.step("Open Settings → Git hosts", async () => {
      await openSettings(t, "Git hosts");
    });
    await t.step("Hosts are listed, none connected", async () => {
      await t.until(async () => !(await t.page.getByText("Checking hosts…").isVisible()), { what: "hosts to load" });
      await t.see("GitLab");
      if (await t.page.getByText("Couldn’t check the hosts.").isVisible()) throw new Error("hosts failed to load");
    });
  },

  "Ping Discord and Slack when a feature waits on you": async (t) => {
    const hooks = await hookServer();
    const discord = `${hooks.base}/api/webhooks/42/SECRET-discord-token`;
    const slack = `${hooks.base}/services/T0/B0/SECRET-slack-token`;
    try {
      await t.step("Open Settings → Notifications", async () => {
        await openSettings(t, "Notifications");
        const h = section(t, "What pings you");
        await h.scrollIntoViewIfNeeded();
        await t.see(h);
        await t.see(t.page.getByRole("switch", { name: "The agent asks you something" }));
      });
      await t.step("Save a Discord webhook and send a test", async () => {
        const discordInput = t.page.getByLabel("Webhook URL").first();
        await discordInput.fill(discord);
        await t.tap(t.page.getByRole("button", { name: "Save", exact: true }).first());
        await t.see("Saved. The address stays in the macOS keychain.");
        await t.see(t.page.getByRole("switch", { name: "Discord", checked: true }));
        await t.tap(t.page.getByRole("button", { name: "Send test" }).nth(1));
        await t.see("Test sent to Discord.");
        await t.until(() => hooks.got.some((g) => g.path.startsWith("/api/webhooks/42") && g.body.content?.includes("FEAT-0")), { what: "the test on Discord" });
      });
      await t.step("Save a Slack webhook", async () => {
        await t.page.getByLabel("Webhook URL").last().fill(slack);
        await t.tap(t.page.getByRole("button", { name: "Save", exact: true }).last());
        await t.see(t.page.getByRole("switch", { name: "Slack", checked: true }));
        await t.see("hooks.slack.com/services/••••");
      });
      await t.step("Send pings right away and keep quiet hours off", async () => {
        await t.tap(t.page.getByRole("radiogroup", { name: "Group pings" }).getByRole("radio", { name: "Right away" }));
        await t.until(async () => (await t.rpc("pings.get")).prefs.debounce_secs === 0, { what: "the grouping to be saved" });
        const view = await t.rpc("pings.get");
        if (JSON.stringify(view).includes("SECRET")) throw new Error("pings.get sent a webhook address back");
        if (!view.discord_hook || !view.slack_hook) throw new Error(`hooks not saved: ${JSON.stringify(view)}`);
      });
      let f;
      await t.step("The agent asks a question and both places hear it once", async () => {
        f = await t.feature("Show the cart count in the header", { build: false });
        t.scenario([{ mode: "edit", once: true, ask: "Should the count include saved-for-later items?", result: "Should the count include saved-for-later items?" }]);
        const before = hooks.got.length;
        await t.rpc("message.send", { repo: t.repo, id: f.id, text: "Build the header count", agent: null, allow_commands: null, attachments: [] });
        await t.idle(f.id);
        await t.until(() => hooks.got.slice(before).some((g) => g.path.startsWith("/services/") && g.body.text?.includes(f.id)), { what: "the ping on Slack" });
        const toDiscord = hooks.got.slice(before).filter((g) => g.path.startsWith("/api/webhooks/") && g.body.content?.includes(f.id));
        if (toDiscord.length !== 1) throw new Error(`Discord got ${toDiscord.length} pings`);
        const text = toDiscord[0].body.content;
        if (!text.includes("The agent asked you something") || !text.includes(`threadline://open?repo=${encodeURIComponent(t.repo)}&feature=${f.id}`)) throw new Error(`ping text: ${text}`);
      });
      await t.step("Turned-off kinds stay quiet", async () => {
        await t.tap(t.page.getByRole("switch", { name: "The agent asks you something" }));
        await t.until(async () => (await t.rpc("pings.get")).prefs.off.includes("question"), { what: "questions to be off" });
        const g = await t.feature("Add a wishlist", { build: false });
        t.scenario([{ mode: "edit", once: true, ask: "Public or private lists?", result: "Public or private lists?" }]);
        const before = hooks.got.length;
        await t.rpc("message.send", { repo: t.repo, id: g.id, text: "Build it", agent: null, allow_commands: null, attachments: [] });
        await t.idle(g.id);
        await new Promise((r) => setTimeout(r, 1500));
        if (hooks.got.length !== before) throw new Error(`a turned-off kind pinged: ${JSON.stringify(hooks.got.slice(before))}`);
      });
      await t.step("The link in the ping opens the feature", async () => {
        await t.page.evaluate((url) => {
          window.__tl.links.push(url);
          window.__tlEmit("threadline://link", null);
        }, `threadline://open?repo=${encodeURIComponent(t.repo)}&feature=${f.id}`);
        await t.see(t.page.getByText("Show the cart count in the header").first());
        await t.until(async () => (await t.page.evaluate((repo) => localStorage.getItem(`threadline.view.${repo}`), t.repo))?.includes(f.id), { what: "the feature to open" });
      });
      await t.step("No webhook address in the service's log", async () => {
        const logs = readdirSync(t.work).filter((n) => n.endsWith("-daemon.log"));
        for (const l of logs) if (readFileSync(join(t.work, l), "utf8").includes("SECRET")) throw new Error(`${l} has a webhook address`);
      });
      await t.step("Notifications in dark", async () => {
        await t.nav("Settings", "Notifications");
        await t.theme("dark");
        const h = section(t, "What pings you");
        await h.scrollIntoViewIfNeeded();
        await t.see(h);
      });
    } finally {
      hooks.close();
    }
  },

  "A webhook that isn't one is turned down": async (t) => {
    await t.step("Open Settings → Notifications", async () => {
      await openSettings(t, "Notifications");
      await section(t, "What pings you").scrollIntoViewIfNeeded();
    });
    await t.step("A random address is refused with how to get the right one", async () => {
      await t.page.getByLabel("Webhook URL").first().fill("https://example.com/hook");
      await t.tap(t.page.getByRole("button", { name: "Save", exact: true }).first());
      await t.see("That isn't a Discord webhook address. It starts with https://discord.com/api/webhooks/.");
      if ((await t.rpc("pings.get")).discord_hook) throw new Error("it was saved");
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.nav("설정", "알림");
      const h = section(t, "알림 받을 때");
      await h.scrollIntoViewIfNeeded();
      await t.see(h);
    });
  },
  "Memory on This Mac with a report to copy": async (t) => {
    const region = () => t.page.getByRole("region", { name: "Memory" });
    await t.step("A pocket feature with a terminal open", async () => {
      await t.open(t.fixture("pocket"));
      const f = await t.feature("Show the balance on the home screen");
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("button", { name: "Terminal", exact: true }));
      const newShell = t.page.getByRole("button", { name: "New terminal", exact: true });
      await newShell.or(t.page.locator(".xterm")).first().waitFor();
      if (await newShell.count()) await t.tap(newShell.first());
      await t.see(t.page.locator(".xterm"));
    });
    await t.step("Settings → This Mac → Memory", async () => {
      await t.nav("Settings", "This Mac");
      await region().scrollIntoViewIfNeeded();
      await t.see(region().getByText("Background service"));
      await t.see(t.page.getByText(/^Threadline uses \d+(\.\d)? (KB|MB|GB) in all/));
      await t.until(async () => (await region().getByText("Terminal", { exact: true }).count()) > 0, { what: "the terminal to be measured", timeout: 40_000 });
      await t.see(region().getByText("No agent is running."));
    });
    await t.step("Copy report", async () => {
      await t.tap(t.page.getByRole("button", { name: "Copy report" }));
      await t.see(t.page.getByRole("button", { name: "Copied" }));
      const report = await t.page.evaluate(() => window.__tl.copied);
      for (const want of ["Threadline memory report", "Threadline in all:", "Background service (threadline-daemon", "Terminals\n", "Terminal · FEAT-1"]) if (!report?.includes(want)) throw new Error(`the report has no "${want}":\n${report}`);
      if (report.includes("Show the balance") || report.includes(t.repo)) throw new Error(`the report names the feature or the folder:\n${report}`);
    });
    await t.step("Hibernate idle agents after 15 minutes", async () => {
      const group = t.page.getByRole("radiogroup", { name: "Hibernate agents and dev servers idle for" });
      await t.tap(group.getByRole("radio", { name: "15 min" }));
      await t.until(async () => (await t.rpc("machine.get")).prefs.sleep_after_min === 15, { what: "the setting to save" });
    });
    await t.step("Memory in dark", async () => {
      await t.theme("dark");
      await region().scrollIntoViewIfNeeded();
      await t.see(region().getByText("Background service"));
    });
  },

  "Tools for agents: one server for several agents": async (t) => {
    const home = toolsHome(t.work, "Tools for agents: one server for several agents");
    const codex = join(home, ".codex", "config.toml");
    const claude = join(home, ".claude", ".claude.json");
    const cursor = join(home, ".cursor", "mcp.json");
    seedAgents(home);
    await t.step("Settings → Tools for agents shows which agent has which server", async () => {
      await openTools(t);
      const matrix = t.page.getByRole("table");
      await t.see(matrix.getByRole("columnheader", { name: "Claude Code" }));
      await t.see(matrix.getByRole("columnheader", { name: "Codex" }));
      await t.see(matrix.getByRole("columnheader", { name: "Cursor" }));
      await t.see(matrix.getByRole("button", { name: "github is in Claude Code. Remove it" }));
      await t.see(matrix.getByRole("button", { name: "docs is in Codex. Remove it" }));
    });
    await t.step("Copy github to Codex after seeing the diff", async () => {
      await t.page.getByRole("row", { name: /github/ }).hover();
      await t.tap(t.page.getByRole("button", { name: "Add github to Codex" }));
      const dialog = t.page.getByRole("dialog", { name: "Add github to Codex" });
      await t.see(dialog.getByText("[mcp_servers.github]"));
      await t.tap(dialog.getByRole("button", { name: "Apply" }));
      await t.see(t.page.getByRole("button", { name: "github is in Codex. Remove it" }));
      const text = readFileSync(codex, "utf8");
      if (!text.includes("[mcp_servers.github]") || !text.includes("# keep this comment")) throw new Error(text);
    });
    await t.step("Undo puts Codex's file back as it was", async () => {
      await t.tap(t.page.getByRole("button", { name: "Undo" }));
      await t.see("Put back.");
      await t.until(() => readFileSync(codex, "utf8") === CODEX_TOML, { what: "config.toml restored byte for byte" });
    });
    await t.step("Add a server once for three agents, its key in the Keychain", async () => {
      await t.tap(t.page.getByRole("button", { name: "Add server" }).first());
      const dialog = t.page.getByRole("dialog", { name: "Add a server" });
      await dialog.getByLabel("Name").fill("search");
      await dialog.getByLabel("Command").fill("npx -y @acme/search-mcp");
      await t.tap(dialog.getByRole("button", { name: "Add variable" }));
      await dialog.getByRole("textbox", { name: "Name" }).last().fill("SEARCH_API_KEY");
      await dialog.getByLabel("Value").last().fill("sk-test-123");
      await t.tap(dialog.getByRole("button", { name: "Add variable" }));
      await dialog.getByRole("textbox", { name: "Name" }).last().fill("REGION");
      await dialog.getByLabel("Value").last().fill("eu");
      if (!(await dialog.getByLabel("Keep SEARCH_API_KEY in the Keychain").isChecked())) throw new Error("the key wasn't marked secret");
      await t.tap(dialog.getByLabel("Cursor"));
      await t.tap(dialog.getByRole("button", { name: "Preview changes" }));
      const preview = t.page.getByRole("dialog", { name: "Changes to 3 files" });
      await t.see(preview.getByText("Kept in the Keychain, not in the file: SEARCH_API_KEY"));
      await t.see(preview.getByText("REGION").first());
      await t.page.screenshot({ path: join(t.evidence.dir, "tools-preview-light.png") });
      await t.tap(preview.getByRole("button", { name: "Apply" }));
      await t.see(t.page.getByRole("button", { name: "search is in Cursor. Remove it" }));
      for (const f of [codex, claude, cursor]) {
        const text = readFileSync(f, "utf8");
        if (!text.includes("search") || !text.includes("mcp-env")) throw new Error(`${f}: ${text}`);
        if (text.includes("sk-test-123")) throw new Error(`${f} holds the secret`);
      }
      if (!JSON.parse(readFileSync(claude, "utf8")).numStartups) throw new Error("other settings were lost");
      await t.see(t.page.getByText("1 in Keychain"));
    });
    await t.step("Remove it from Cursor", async () => {
      await t.tap(t.page.getByRole("button", { name: "search is in Cursor. Remove it" }));
      const dialog = t.page.getByRole("dialog", { name: "Remove search from Cursor?" });
      await t.tap(dialog.getByRole("button", { name: "Apply" }));
      await t.see(t.page.getByRole("button", { name: "Add search to Cursor" }));
      if (readFileSync(cursor, "utf8").includes("search")) throw new Error("still in Cursor");
    });
    await t.step("threadline tools lists the same, read-only", async () => {
      const out = await cli(t, "tools", "servers");
      if (!out.includes("search — Claude Code, Codex · 1 in Keychain") || !out.includes("github — Claude Code")) throw new Error(out);
    });
    await t.step("Light", async () => {
      await t.page.screenshot({ path: join(t.evidence.dir, "tools-servers-light.png") });
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.see(t.page.getByRole("button", { name: "search is in Codex. Remove it" }));
      await t.page.screenshot({ path: join(t.evidence.dir, "tools-servers-dark.png") });
    });
  },

  "Tools for agents: install and export skills": async (t) => {
    const home = toolsHome(t.work, "Tools for agents: install and export skills");
    seedAgents(home);
    const incoming = join(t.work, "incoming", "lint-helper");
    mkdirSync(join(incoming, "scripts"), { recursive: true });
    writeFileSync(join(incoming, "SKILL.md"), "---\nname: lint-helper\ndescription: Fix lint errors the house way\n---\nRun scripts/run.sh.\n");
    const marker = join(t.work, "incoming", "ran.txt");
    writeFileSync(join(incoming, "scripts", "run.sh"), `#!/bin/sh\necho ran > ${marker}\n`);
    chmodSync(join(incoming, "scripts", "run.sh"), 0o755);
    const repo = join(t.work, "skills-repo");
    mkdirSync(join(repo, "skills", "changelog"), { recursive: true });
    mkdirSync(join(repo, "skills", "triage"), { recursive: true });
    writeFileSync(join(repo, "skills", "changelog", "SKILL.md"), "---\nname: changelog\ndescription: Keep CHANGELOG.md tidy\n---\n");
    writeFileSync(join(repo, "skills", "triage", "SKILL.md"), "---\nname: triage\ndescription: Label new issues\n---\n");
    execFileSync("git", ["init", "-q"], { cwd: repo });
    execFileSync("git", ["add", "."], { cwd: repo });
    execFileSync("git", ["-c", "user.name=e2e", "-c", "user.email=e2e@threadline.invalid", "commit", "-qm", "skills"], { cwd: repo });
    await t.step("The Skills tab lists each agent's skills", async () => {
      await openTools(t);
      await t.tap(t.page.getByRole("tab", { name: /Skills/ }));
      await t.see(t.page.getByRole("region", { name: "Claude Code · Yours" }).getByText("pdf-tools"));
      await t.see(t.page.getByRole("region", { name: "Codex · Yours" }).getByText("release-notes"));
    });
    await t.step("Install from a folder: review first, its script is copied but never run", async () => {
      await t.tap(t.page.getByRole("button", { name: "Install skill" }).first());
      const dialog = t.page.getByRole("dialog", { name: "Install skill" });
      await dialog.getByLabel("Folder or Git address").fill(incoming);
      await t.tap(dialog.getByRole("button", { name: "Review" }));
      const review = t.page.getByRole("dialog", { name: "Install lint-helper" });
      await t.see(review.getByText("scripts/run.sh"));
      await t.see(review.getByText("Runnable"));
      await t.see(review.getByText("Files are copied as they are. Threadline runs none of them."));
      await t.page.screenshot({ path: join(t.evidence.dir, "tools-review-light.png") });
      await t.tap(review.getByRole("button", { name: "Install" }));
      await t.see(t.page.getByRole("region", { name: "Codex · Yours" }).getByText("lint-helper", { exact: true }));
      await t.see(t.page.getByRole("region", { name: "Claude Code · Yours" }).getByText("lint-helper", { exact: true }));
      if (!existsSync(join(home, ".codex", "skills", "lint-helper", "scripts", "run.sh"))) throw new Error("not copied");
      if (existsSync(marker)) throw new Error("the skill's script ran");
    });
    await t.step("A Git address holding two skills asks which one", async () => {
      await t.tap(t.page.getByRole("button", { name: "Install skill" }).first());
      const dialog = t.page.getByRole("dialog", { name: "Install skill" });
      await dialog.getByLabel("Folder or Git address").fill(`file://${repo}`);
      await t.tap(dialog.getByRole("button", { name: "Review" }));
      await t.see(dialog.getByText(/It holds 2 skills: skills\/changelog, skills\/triage/));
      await dialog.getByLabel("Folder or Git address").fill(`file://${repo}#skills/changelog`);
      await t.tap(dialog.getByRole("button", { name: "Review" }));
      const review = t.page.getByRole("dialog", { name: "Install changelog" });
      await t.tap(review.getByLabel("Codex", { exact: true }));
      await t.tap(review.getByRole("button", { name: "Install" }));
      await t.see(t.page.getByRole("region", { name: "Claude Code · Yours" }).getByText("changelog", { exact: true }));
      if (existsSync(join(home, ".codex", "skills", "changelog"))) throw new Error("installed for Codex too");
    });
    await t.step("Export two skills as a zip", async () => {
      await t.tap(t.page.getByLabel("Select pdf-tools"));
      await t.tap(t.page.getByLabel("Select release-notes"));
      await t.see("2 selected");
      await t.tap(t.page.getByRole("button", { name: "Export", exact: true }));
      const dialog = t.page.getByRole("dialog", { name: "Export 2 skills" });
      const out = join(t.work, "exports");
      mkdirSync(out, { recursive: true });
      await dialog.getByRole("textbox").fill(out);
      await t.tap(dialog.getByRole("button", { name: "Export", exact: true }));
      await t.see(/Saved to .*\.zip/);
      const zips = readdirSync(out).filter((f) => f.endsWith(".zip"));
      if (zips.length !== 1) throw new Error(`exports: ${readdirSync(out).join(", ")}`);
      const list = execFileSync("unzip", ["-l", join(out, zips[0])], { encoding: "utf8" });
      if (!list.includes("pdf-tools/SKILL.md") || !list.includes("release-notes/SKILL.md")) throw new Error(list);
      await t.page.screenshot({ path: join(t.evidence.dir, "tools-skills-light.png") });
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("tab", { name: /Skills/ }));
      await t.see(t.page.getByText("lint-helper").first());
      await t.page.screenshot({ path: join(t.evidence.dir, "tools-skills-dark.png") });
    });
  },

  "Menu bar item: the switch and what the window sends": async (t) => {
    const tray = () => t.page.evaluate(() => window.__tl.tray ?? null);
    const sent = (ok, what) => t.until(async () => { const m = await tray(); return m && ok(m) ? m : null; }, { what });
    const labels = (m) => m.entries.filter((e) => e.kind !== "separator").map((e) => e.label);
    const sw = () => t.page.getByRole("switch", { name: "Show in the menu bar" });
    await t.step("A repository with nothing waiting sends the calm menu", async () => {
      await t.open(t.fixture("pocket"));
      const m = await sent((m) => m.show && m.entries[0]?.label === "Nothing is waiting on you", "the calm menu");
      if (m.title !== "") throw new Error(`a count of "${m.title}" with nothing waiting`);
      const got = labels(m).join(" | ");
      if (got !== "Nothing is waiting on you | New feature… | Open Threadline | Pause notifications for 1 hour | Quit Threadline") throw new Error(`the menu is ${got}`);
    });
    let asked;
    await t.step("Two repositories, a question and a spec waiting: the count and the top items", async () => {
      const [, pocket] = await t.openAll([t.fixture("shop"), t.fixture("pocket")]);
      await t.rpc("feature.create", { repo: pocket.path, description: "Savings goal on Home\nShow how close this month is to the goal." });
      asked = await t.feature("Show the cart count in the header", { build: false });
      t.scenario([{ mode: "edit", once: true, match: "cart count", ask: "Should the count include saved-for-later items?", result: "Should the count include saved-for-later items?" }]);
      await t.rpc("message.send", { repo: t.repo, id: asked.id, text: "Build the cart count", agent: null, allow_commands: null, attachments: [] });
      await t.idle(asked.id);
      const m = await sent((m) => m.title === "2", "a count of 2");
      if (m.counts.waiting !== 2 || m.counts.failed !== 0) throw new Error(`counts ${JSON.stringify(m.counts)}`);
      const items = m.entries.filter((e) => e.kind === "link" && e.url.includes("feature="));
      if (!/^shop-.* · FEAT-\d+ · Show the cart count in the header — The agent asked: Should the count include/.test(items[0]?.label ?? "")) throw new Error(`the question isn't first: ${items.map((i) => i.label).join(" | ")}`);
      if (!/^pocket-.* · FEAT-\d+ · Savings goal on Home — /.test(items[1]?.label ?? "")) throw new Error(`second is ${items[1]?.label}`);
      await t.see(t.page.locator("aside").getByLabel("2 waiting on you, every repository"));
    });
    await t.step("Clicking an item opens its feature", async () => {
      const m = await tray();
      await t.page.evaluate((url) => {
        window.__tl.links.push(url);
        window.__tlEmit("threadline://link", null);
      }, m.entries.find((e) => e.kind === "link").url);
      await t.until(async () => (await t.page.evaluate((repo) => localStorage.getItem(`threadline.view.${repo}`), t.repo))?.includes(asked.id), { what: "the feature to open" });
    });
    await t.step("Settings → Notifications → Show in the menu bar is on", async () => {
      await t.nav("Settings", "Notifications");
      await sw().scrollIntoViewIfNeeded();
      if ((await sw().getAttribute("aria-checked")) !== "true") throw new Error("the switch starts off");
    });
    await t.step("Pause for 1 hour hides the count everywhere it is read", async () => {
      await t.tap(t.page.getByRole("button", { name: "Pause for 1 hour" }));
      await t.see(t.page.getByText(/^Paused until (\S+ )?\d\d:\d\d$/));
      const m = await sent((m) => m.held === "paused", "the paused menu");
      if (m.title !== "" || m.counts.waiting !== 2) throw new Error(`paused: title "${m.title}", counts ${JSON.stringify(m.counts)}`);
      if (!labels(m).some((l) => /^Notifications paused until (\S+ )?\d\d:\d\d$/.test(l)) || !labels(m).includes("Resume notifications")) throw new Error(`the menu is ${labels(m).join(" | ")}`);
      const until = (await t.rpc("pings.get")).prefs.paused_until_ms;
      if (!(until > Date.now() + 50 * 60_000)) throw new Error(`the service has ${until}`);
    });
    await t.step("Resume from the menu brings it back", async () => {
      await t.page.evaluate(() => window.__tlEmit("tray://action", "resume"));
      await sent((m) => m.held === null && m.title === "2", "the count again");
      await t.see(t.page.getByRole("button", { name: "Pause for 1 hour" }));
      if ((await t.rpc("pings.get")).prefs.paused_until_ms !== null) throw new Error("the service is still paused");
    });
    await t.step("Turned off, the window asks for no menu bar item, also after a restart", async () => {
      await t.tap(sw());
      await sent((m) => m.show === false && m.entries.length === 0, "the item to go");
      await t.page.reload();
      await sent((m) => m.show === false, "no item after a restart");
      await sw().scrollIntoViewIfNeeded();
      if ((await sw().getAttribute("aria-checked")) !== "false") throw new Error("the switch came back on");
    });
    await t.step("Back on in dark", async () => {
      await t.theme("dark");
      await t.nav("Settings", "Notifications");
      await sw().scrollIntoViewIfNeeded();
      await t.tap(sw());
      await sent((m) => m.show && m.title === "2", "the item again");
    });
  },
};
