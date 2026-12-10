import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { macCalls, pretendMac, SIM_UDID } from "../lib/mac.mjs";

const DOCKER_OFF = "Docker off: ask then start it";
const DOCKER_MISSING = "Docker missing: install it first";
const ALWAYS = "Always start Docker for this repository";
const SIMULATOR = "The simulator shut down";
const HELPER = "The simulator's control helper stopped";
const NEEDS = "A journey command names what it needs";

// Blocker journeys run on a pretend Mac (fakes/mac): nothing real starts, installs or opens.
export const env = ({ fakeDir, journey }) => {
  if (journey === DOCKER_OFF || journey === ALWAYS) return pretendMac({ fakeDir, tools: ["docker"], apps: ["Docker"], state: { docker: "stopped" } });
  if (journey === DOCKER_MISSING) return pretendMac({ fakeDir, tools: ["brew"], apps: ["Docker"], state: {} });
  if (journey === SIMULATOR) return pretendMac({ fakeDir, state: { simulator: "shutdown" } });
  if (journey === HELPER) return pretendMac({ fakeDir, tools: ["idb_companion"], state: { simulator: "booted" } });
  if (journey === NEEDS) return pretendMac({ fakeDir });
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

export default {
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
      const row = t.page.getByRole("button", { name: /journey/ }).first();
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

  "Draft the map from code": async (t) => {
    await t.open(t.fixture("shop", { drop: ["threadline/map.json"] }), { name: "map" });
    await t.step("An empty map offers a draft", async () => {
      await t.see("Map your app’s screens");
    });
    await t.step("Draft it from the code", async () => {
      await t.tap(t.page.getByRole("button", { name: "Draft the map from code" }));
      const json = await t.see(t.page.getByLabel("Map as JSON"), 15_000);
      if (!(await json.inputValue()).includes('"index.html"')) throw new Error("the draft has no index.html screen");
    });
    await t.step("Save the draft", async () => {
      await t.tap(t.page.getByRole("button", { name: "Save map" }));
      await t.see(t.page.getByRole("button", { name: "Edit map" }));
      await t.see(t.page.getByText("Not run yet", { exact: true }));
      const map = await t.rpc("map.get", { repo: t.repo });
      if (!map.exists) throw new Error("threadline/map.json was not written");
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
};
