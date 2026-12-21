import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { macCalls, pretendAndroid } from "../lib/mac.mjs";
import { snap } from "../lib/showcase.mjs";

const ANDROID = "Get an Android emulator ready for map runs";

// The Android journey runs on a pretend Mac with a pretend SDK (fakes/mac): nothing is downloaded and no emulator starts.
export const env = ({ fakeDir, journey }) => (journey === ANDROID ? pretendAndroid({ fakeDir, tools: ["brew"], state: { android: "off", android_boot_ms: 1500 } }) : { GH_CONFIG_DIR: join(fakeDir, "gh") });

const git = (cwd, ...args) => execFileSync("git", args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();

/** The GitHub CLI's account list, as `gh auth login` leaves it. */
const signedInAs = (t, user) => {
  mkdirSync(join(t.fakeDir, "gh"), { recursive: true });
  writeFileSync(join(t.fakeDir, "gh", "hosts.yml"), `github.com:\n    git_protocol: https\n    users:\n        ${user}:\n    user: ${user}\n`);
};

const clean = (repo) => {
  const status = git(repo, "status", "--porcelain");
  if (status) throw new Error(`git status isn't clean:\n${status}`);
};

const config = (repo) => JSON.parse(readFileSync(join(repo, "threadline", "config.json"), "utf8"));

export default {
  "Set up a new repository": async (t) => {
    const repo = t.fixture("shop", { drop: ["threadline/config.json"] });
    await t.step("Open a repository with no setup", async () => {
      await t.open(repo);
      await t.see("Almost ready. Here’s what Threadline found.", 20_000);
    });
    await t.step("It found the agents, checks and preview", async () => {
      await t.see(t.page.getByText(/Claude Code [\d.]+ and Codex [\d.]+ are installed/).first());
      const checks = await t.page.getByLabel("Checks command").inputValue();
      if (!checks.includes("npm test")) throw new Error(`checks command is "${checks}"`);
      const preview = await t.page.getByLabel("Command that starts the app").inputValue();
      if (!preview.includes("npm")) throw new Error(`preview command is "${preview}"`);
    });
    await t.step("Start my own feature", async () => {
      await t.tap(t.page.getByRole("button", { name: "Start my own feature" }));
      await t.see("What do you want to build?", 15_000);
      await t.until(() => existsSync(join(repo, "threadline", "config.json")), { what: "threadline/config.json" });
      const saved = config(repo);
      if (!saved.checks?.includes("npm test")) throw new Error(`saved: ${JSON.stringify(saved)}`);
    });
  },
  "Keep the record on this Mac": async (t) => {
    const repo = t.fixture("pocket", { drop: ["threadline"] });
    git(repo, "remote", "add", "origin", "git@github.com:acme-corp/pocket.git");
    signedInAs(t, "mina");
    const commits = git(repo, "rev-list", "--count", "HEAD");
    let record;
    await t.step("Setup says whose repository this is", async () => {
      await t.open(repo);
      await t.see("Almost ready. Here’s what Threadline found.", 20_000);
      await t.see(/This repository belongs to acme-corp/);
      if ((await t.rpc("record.get", { repo: t.repo })).mode !== "repo") throw new Error("nothing moves before it is chosen");
    });
    await t.step("Keep the record on this Mac", async () => {
      await t.tap(t.page.getByRole("button", { name: "Keep on this Mac" }));
      await t.see(/Nothing is written into this repository/);
      record = await t.rpc("record.get", { repo: t.repo });
      if (record.mode !== "private") throw new Error(`mode is ${record.mode}`);
      await t.see(record.private_dir);
    });
    await t.step("Setup is saved outside the repository", async () => {
      await t.tap(t.page.getByRole("button", { name: "Start my own feature" }));
      await t.see("What do you want to build?", 15_000);
      await t.until(() => existsSync(join(record.private_dir, "config.json")), { what: "config.json on this Mac" });
      if (existsSync(join(repo, "threadline"))) throw new Error("threadline/ was written into the repository");
      clean(repo);
    });
    await t.step("The map is drawn and kept here, with no commit", async () => {
      await t.nav("Map");
      await t.until(() => existsSync(join(record.private_dir, "map.json")), { what: "map.json on this Mac", timeout: 30_000 });
      await t.see(/\d+ screens/, 20_000);
      if (existsSync(join(repo, "threadline"))) throw new Error("threadline/ was written into the repository");
      clean(repo);
      if (git(repo, "rev-list", "--count", "HEAD") !== commits) throw new Error(`a commit was made: ${git(repo, "log", "--oneline", "-3")}`);
    });
    await t.step("Docs and their index stay here too", async () => {
      await t.nav("Docs");
      await t.see(/\d+ docs/, 20_000);
      const docs = await t.rpc("docs.get", { repo: t.repo });
      if (!docs.docs.some((d) => d.path === "threadline/map-changelog.md") && existsSync(join(record.private_dir, "map-changelog.md"))) throw new Error("the map changelog kept on this Mac isn't listed");
      if (existsSync(join(repo, "threadline"))) throw new Error("threadline/ was written into the repository");
      clean(repo);
    });
    await t.step("A starter journey command is written here and runs from here", async () => {
      const starter = (await t.rpc("setup.starters", { repo: t.repo })).find((s) => s.kind === "maestro");
      if (!starter.command.startsWith(`bash "${record.private_dir}/journeys/`)) throw new Error(`the command still points into the repository: ${starter.command}`);
      const written = await t.rpc("setup.write_starter", { repo: t.repo, kind: "maestro", use_on_map: false });
      const file = join(record.private_dir, "journeys", "maestro.sh");
      if (!existsSync(file) || written.command !== starter.command) throw new Error(JSON.stringify(written));
      if (!readFileSync(file, "utf8").includes(`${record.private_dir}/journeys/maestro/$SCREEN.yaml`)) throw new Error("the script looks for its flows in the repository");
      if (existsSync(join(repo, "threadline"))) throw new Error("threadline/ was written into the repository");
      clean(repo);
    });
    await t.step("Repository setup shows where it is, in dark", async () => {
      await t.theme("dark");
      await t.nav("Repository setup");
      await t.see(t.page.getByRole("button", { name: "Move into the repository" }));
      await t.see(/Nothing is written into this repository/);
      await t.see("Saved on this Mac only.");
    });
    await t.step("In Korean", async () => {
      await t.lang("ko");
      await t.nav("저장소 설정");
      await t.see(t.page.getByRole("button", { name: "저장소로 옮기기" }));
    });
  },
  "Move a committed record to this Mac and back": async (t) => {
    const repo = t.fixture();
    await t.open(repo);
    const here = () => t.page.getByRole("button", { name: "Keep on this Mac" });
    const inRepo = () => t.page.getByRole("button", { name: "Move into the repository" });
    let record;
    await t.step("Moving asks about the committed files", async () => {
      await t.nav("Repository setup");
      await t.tap(here());
      await t.see("Keep the record on this Mac?");
      await t.see("threadline/config.json");
      await t.see("threadline/map.json");
    });
    await t.step("Leave them committed", async () => {
      await t.tap(t.page.getByRole("button", { name: "Leave them committed" }));
      await t.see(/2 committed Threadline files were left/);
      record = await t.rpc("record.get", { repo: t.repo });
      if (record.mode !== "private" || !existsSync(join(record.private_dir, "map.json"))) throw new Error(`not moved: ${JSON.stringify(record)}`);
      clean(repo);
    });
    await t.step("Changes are saved here, not in the repository", async () => {
      await t.page.getByLabel("Checks command").fill("npm test -- --here");
      await t.tap(t.page.getByRole("button", { name: "Save and close" }));
      await t.until(() => JSON.parse(readFileSync(join(record.private_dir, "config.json"), "utf8")).checks === "npm test -- --here", { what: "the saved checks command" });
      if (config(repo).checks === "npm test -- --here") throw new Error("the repository's copy changed");
      clean(repo);
    });
    await t.step("Move it back into the repository", async () => {
      await t.nav("Repository setup");
      await t.tap(inRepo());
      await t.see(/saved in threadline\/ in this repository/);
      await t.until(() => config(repo).checks === "npm test -- --here", { what: "the repository's config" });
      if (existsSync(join(record.private_dir, "config.json"))) throw new Error("a copy stayed on this Mac");
    });
    await t.step("Move again and remove the committed files", async () => {
      git(repo, "commit", "-q", "-am", "Use the new checks command");
      await t.tap(here());
      await t.tap(t.page.getByRole("button", { name: "Remove them in a commit" }));
      await t.see(/Nothing is written into this repository/);
      await t.until(() => git(repo, "log", "-1", "--format=%s") === "Remove Threadline's record from the repository", { what: "the removal commit" });
      if (existsSync(join(repo, "threadline"))) throw new Error("threadline/ is still in the repository");
      clean(repo);
      if (JSON.parse(readFileSync(join(record.private_dir, "config.json"), "utf8")).checks !== "npm test -- --here") throw new Error("the record didn't come along");
    });
  },
  "Preview address from the server file": async (t) => {
    const repo = t.fixture("shop", { drop: ["threadline/config.json"] });
    await t.step("Open a repository with no setup", async () => {
      await t.open(repo);
      await t.see("Almost ready. Here’s what Threadline found.", 20_000);
    });
    await t.step("The preview address is the port server.mjs listens on", async () => {
      const report = await t.rpc("repo.setup", { repo: t.repo });
      const url = report.detected?.preview?.url ?? report.config?.preview?.url ?? "";
      if (url !== "http://localhost:4173") throw new Error(`setup suggests ${JSON.stringify(report.detected?.preview ?? report.config?.preview)}`);
      const values = await t.page.locator("input").evaluateAll((els) => els.map((e) => e.value));
      if (!values.includes("http://localhost:4173")) throw new Error(`the setup screen shows ${values.join(", ")}`);
    });
  },
  "Living map settings": async (t) => {
    const repo = t.fixture();
    await t.open(repo);
    await t.step("The map follows the code unless turned off", async () => {
      await t.nav("Repository setup");
      const follows = t.page.getByRole("switch", { name: "Keep the map up to date" });
      await t.see(follows);
      if ((await follows.getAttribute("aria-checked")) !== "true") throw new Error("the map should follow by default");
      if ((await t.page.getByRole("switch", { name: "Fix broken journeys on their own" }).getAttribute("aria-checked")) !== "false") throw new Error("auto repair should start off");
      if ((await t.page.getByRole("switch", { name: "Run screen checks after each build" }).getAttribute("aria-checked")) !== "true") throw new Error("screen checks after builds should start on");
      await t.see(t.page.getByLabel("Folder for feature docs"));
    });
    await t.step("Turn feature docs off and save", async () => {
      await t.tap(t.page.getByRole("switch", { name: "Write feature docs" }));
      await t.tap(t.page.getByRole("button", { name: "Save and close" }));
      await t.until(() => config(repo).no_feature_docs === true && config(repo).manual_map === undefined && config(repo).auto_runs == null, { what: "the saved settings" });
    });
    await t.step("Turn screen checks after builds off and save", async () => {
      await t.nav("Repository setup");
      const auto = t.page.getByRole("switch", { name: "Run screen checks after each build" });
      await t.tap(auto);
      if ((await auto.getAttribute("aria-checked")) !== "false") throw new Error("the switch didn't turn off");
      await t.tap(t.page.getByRole("button", { name: "Save and close" }));
      await t.until(() => config(repo).auto_runs === false, { what: "auto-runs saved off" });
    });
    await t.step("Korean and dark", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.nav("저장소 설정");
      await t.see(t.page.getByRole("switch", { name: "지도 자동 갱신" }));
    });
  },
  "Change the checks command later": async (t) => {
    const repo = t.fixture();
    await t.open(repo);
    await t.step("Open Repository setup from the sidebar", async () => {
      await t.nav("Repository setup");
      await t.see(t.page.getByLabel("Checks command"));
    });
    await t.step("Change the checks command", async () => {
      await t.page.getByLabel("Checks command").fill("npm test -- --quiet");
      await t.tap(t.page.getByRole("button", { name: "Save and close" }));
      await t.see(t.page.getByRole("button", { name: "Features", exact: true }).first());
      await t.until(() => config(repo).checks === "npm test -- --quiet", { what: "the saved checks command" });
    });
    await t.step("Setup in dark", async () => {
      await t.theme("dark");
      await t.nav("Repository setup");
      await t.see(t.page.getByLabel("Checks command"));
    });
    await t.step("Setup in Korean", async () => {
      await t.lang("ko");
      await t.nav("저장소 설정");
      await t.see(t.page.getByLabel("점검 명령"));
      await t.see("저장하고 닫기");
    });
  },
  [ANDROID]: async (t) => {
    const repo = t.fixture("pocket");
    await t.open(repo);
    const card = (title) => t.page.getByRole("alert", { name: title });
    const openAndroid = async () => {
      const android = t.page.getByRole("radio", { name: "Android", exact: true });
      if (!(await android.isVisible().catch(() => false))) await t.nav("Repository setup");
      if ((await android.getAttribute("aria-checked")) !== "true") await t.tap(android);
      await android.scrollIntoViewIfNeeded();
      await t.page.mouse.wheel(0, 180);
    };
    const fix = async (title, button) => {
      await t.see(card(title), 20_000);
      await t.tap(card(title).getByRole("button", { name: button, exact: true }));
    };
    await t.step("Pick Android as the device for map runs", async () => {
      await t.nav("Repository setup");
      await t.tap(t.page.getByRole("radio", { name: "Android", exact: true }));
      await t.see(card("The Android SDK isn’t installed"), 15_000);
      await snap(t, "setup-android-sdk", async () => {
        await openAndroid();
        await t.see(card("The Android SDK isn’t installed"), 15_000);
      });
    });
    await t.step("Install the SDK's command-line tools with Homebrew", async () => {
      await fix("The Android SDK isn’t installed", "Install with Homebrew");
      await t.see(card("`adb` isn’t installed"), 30_000);
      if (!macCalls(t.fakeDir, "brew").some((c) => c.args.includes("android-commandlinetools"))) throw new Error("brew wasn't asked for android-commandlinetools");
    });
    await t.step("Install adb and the emulator", async () => {
      await fix("`adb` isn’t installed", "Install");
      await fix("The Android emulator isn’t installed", "Install");
      await t.see(card("No Android virtual device yet"), 30_000);
      const pkgs = macCalls(t.fakeDir, "sdkmanager").flatMap((c) => c.args);
      if (!pkgs.includes("platform-tools") || !pkgs.includes("emulator")) throw new Error(`sdkmanager got ${pkgs.join(" ")}`);
    });
    await t.step("Create a virtual device", async () => {
      await fix("No Android virtual device yet", "Create it");
      await t.see(card("No Android emulator is running"), 30_000);
      const made = macCalls(t.fakeDir, "avdmanager").find((c) => c.args[0] === "create");
      if (!made?.args.includes("threadline_api35")) throw new Error(`avdmanager got ${JSON.stringify(made?.args)}`);
    });
    await t.step("Start it without a window", async () => {
      await fix("No Android emulator is running", "Start threadline_api35");
      await t.see(t.page.getByText("Runs drive emulator-5554."), 30_000);
      const start = macCalls(t.fakeDir, "emulator").find((c) => c.args.includes("-avd"));
      if (!start?.args.includes("-no-window")) throw new Error(`the emulator started with ${JSON.stringify(start?.args)}`);
      await t.see(t.page.getByText("emulator-5554", { exact: true }));
      await snap(t, "setup-android-ready", async () => {
        await openAndroid();
        await t.see(t.page.getByText("Runs drive emulator-5554."), 15_000);
      });
    });
    await t.step("Save: the repository's map runs on Android", async () => {
      await t.tap(t.page.getByRole("button", { name: "Save and close" }));
      await t.until(() => config(repo).platform === "android", { what: "platform android in threadline/config.json" });
    });
    await t.step("Dark and Korean", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.nav("저장소 설정");
      await t.see(t.page.getByText("emulator-5554에서 실행."), 15_000);
    });
  },
};
