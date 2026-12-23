import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { macCalls, pretendAndroid } from "../lib/mac.mjs";
import { snap } from "../lib/showcase.mjs";

const ANDROID = "Get an Android emulator ready for map runs";
const BACKEND = "Set up a repository with only backend code";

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
      await t.see(/doesn’t change this repository’s tracked files/);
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
      await t.see(/doesn’t change this repository’s tracked files/);
      await t.see("Changes save as you make them, on this Mac only.");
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
      await t.tap(t.page.getByRole("button", { name: "Close", exact: true }));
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
      await t.see(/doesn’t change this repository’s tracked files/);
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
      const values = () => t.page.locator("input").evaluateAll((els) => els.map((e) => e.value));
      await t.until(async () => (await values()).includes("http://localhost:4173"), { what: "the preview address on the setup screen" });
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
      await t.tap(t.page.getByRole("button", { name: "Close", exact: true }));
      await t.until(() => config(repo).no_feature_docs === true && config(repo).manual_map === undefined && config(repo).auto_runs == null, { what: "the saved settings" });
    });
    await t.step("Turn screen checks after builds off and save", async () => {
      await t.nav("Repository setup");
      const auto = t.page.getByRole("switch", { name: "Run screen checks after each build" });
      await t.tap(auto);
      if ((await auto.getAttribute("aria-checked")) !== "false") throw new Error("the switch didn't turn off");
      await t.tap(t.page.getByRole("button", { name: "Close", exact: true }));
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
    await t.step("It opens beside the sidebar, with labelled fields and no first-run buttons", async () => {
      await t.see(t.page.locator("aside").getByRole("button", { name: "Brief", exact: true }));
      await t.see(t.page.getByRole("navigation", { name: "Breadcrumb" }).getByText("Repository setup"));
      for (const label of ["Command that starts the app", "Address of the running app", "Setup command for new feature folders", "Folder the app lives in"]) await t.see(t.page.locator("label").filter({ hasText: label }).first());
      for (const gone of ["Start my own feature", "Try it with a sample feature"]) if (await t.page.getByRole("button", { name: gone }).count()) throw new Error(`"${gone}" shows on a repository already in use`);
      await t.see(t.page.locator("code", { hasText: "{title}" }).first());
      const foot = t.page.getByText(/Changes save as you make them, (to|on this Mac)/).last();
      await foot.scrollIntoViewIfNeeded();
      const [box, view] = [await foot.boundingBox(), t.page.viewportSize()];
      if (!box || box.y + box.height > view.height - 24) throw new Error(`the last line sits ${view.height - (box ? box.y + box.height : 0)}px from the window's bottom edge`);
    });
    await t.step("Change the checks command", async () => {
      await t.page.getByLabel("Checks command").fill("npm test -- --quiet");
      await t.tap(t.page.getByRole("button", { name: "Close", exact: true }));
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
      await t.see("바꾸는 대로");
    });
  },
  "Close keeps what you changed": async (t) => {
    const repo = t.fixture("shop", { drop: ["threadline/config.json"] });
    await t.step("Open a repository with no setup", async () => {
      await t.open(repo);
      await t.see("Almost ready. Here’s what Threadline found.", 20_000);
    });
    await t.step("Change the checks command and it saves by itself", async () => {
      await t.page.getByLabel("Checks command").fill("npm test -- --quiet");
      await t.see(t.page.getByRole("status").getByText("Saved", { exact: true }), 10_000);
      await t.until(() => existsSync(join(repo, "threadline", "config.json")) && config(repo).checks === "npm test -- --quiet", { what: "the checks command in threadline/config.json" });
      await t.see("Almost ready. Here’s what Threadline found.");
    });
    await t.step("Type and close right away", async () => {
      await t.page.getByLabel("Checks command").fill("npm test -- --bail");
      await t.tap(t.page.getByRole("button", { name: "Close", exact: true }));
      await t.see(t.page.getByRole("button", { name: "Features", exact: true }).first());
      await t.until(() => config(repo).checks === "npm test -- --bail", { what: "the last edit in threadline/config.json" });
      if (!(await t.rpc("repo.setup", { repo: t.repo })).configured) throw new Error("the repository still counts as not set up");
    });
    await t.step("Open it again and the edit is there", async () => {
      await t.nav("Repository setup");
      const shown = await t.page.getByLabel("Checks command").inputValue();
      if (shown !== "npm test -- --bail") throw new Error(`checks command is "${shown}"`);
      await t.see("Repository setup");
    });
    await t.step("A change that can't be saved says so and asks before closing", async () => {
      await t.page.getByLabel("Folder the app lives in").fill("no-such-folder");
      await t.see(t.page.getByRole("status").getByText(/Not saved/), 10_000);
      await t.tap(t.page.getByRole("button", { name: "Close", exact: true }));
      await t.see(t.page.getByRole("dialog", { name: "Close without saving?" }));
    });
    await t.step("Go back, fix it and close", async () => {
      await t.tap(t.page.getByRole("dialog", { name: "Close without saving?" }).getByRole("button", { name: "Cancel" }));
      await t.page.getByLabel("Folder the app lives in").fill("");
      await t.see(t.page.getByRole("status").getByText("Saved", { exact: true }), 10_000);
      await t.tap(t.page.getByRole("button", { name: "Close", exact: true }));
      await t.see(t.page.getByRole("button", { name: "Features", exact: true }).first());
      if (config(repo).app) throw new Error(`a folder that isn't there was saved: ${config(repo).app}`);
    });
    await t.step("Saved shows in dark too", async () => {
      await t.theme("dark");
      await t.nav("Repository setup");
      await t.page.getByLabel("Checks command").fill("npm test");
      await t.see(t.page.getByRole("status").getByText("Saved", { exact: true }), 10_000);
    });
    await t.step("Closing an untouched first setup keeps what was found", async () => {
      await t.theme("light");
      const fresh = t.fixture("shop", { drop: ["threadline/config.json"] });
      await t.open(fresh);
      await t.see("Almost ready. Here’s what Threadline found.", 20_000);
      await t.see(t.page.getByLabel("Checks command"));
      await t.tap(t.page.getByRole("button", { name: "Close", exact: true }));
      await t.until(() => existsSync(join(fresh, "threadline", "config.json")), { what: "threadline/config.json" });
      if (!config(fresh).checks?.includes("npm test")) throw new Error(`saved: ${JSON.stringify(config(fresh))}`);
    });
  },
  "Keep on this Mac then Close": async (t) => {
    const repo = t.fixture("pocket", { drop: ["threadline"] });
    git(repo, "remote", "add", "origin", "git@github.com:acme-corp/pocket.git");
    signedInAs(t, "mina");
    await t.step("Closing before choosing writes nothing into someone else's repository", async () => {
      await t.open(repo);
      await t.see(/This repository belongs to acme-corp/, 20_000);
      await t.tap(t.page.getByRole("button", { name: "Close", exact: true }));
      await t.see(t.page.getByRole("button", { name: "Features", exact: true }).first());
      if (existsSync(join(repo, "threadline"))) throw new Error("threadline/ was written into the repository");
      if ((await t.rpc("repo.setup", { repo: t.repo })).configured) throw new Error("it counts as set up before the record's place was chosen");
    });
    await t.step("Keep on this Mac and close", async () => {
      await t.nav("Repository setup");
      await t.tap(t.page.getByRole("button", { name: "Keep on this Mac" }));
      await t.see(/doesn’t change this repository’s tracked files/);
      await t.see("Changes save as you make them, on this Mac only.");
      await t.tap(t.page.getByRole("button", { name: "Close", exact: true }));
      await t.see(t.page.getByRole("button", { name: "Features", exact: true }).first());
    });
    await t.step("The repository is set up, with nothing written into it", async () => {
      const record = await t.rpc("record.get", { repo: t.repo });
      await t.until(() => existsSync(join(record.private_dir, "config.json")), { what: "config.json on this Mac" });
      if (!(await t.rpc("repo.setup", { repo: t.repo })).configured) throw new Error("the repository still counts as not set up");
      if (existsSync(join(repo, "threadline"))) throw new Error("threadline/ was written into the repository");
      clean(repo);
    });
  },
  [BACKEND]: async (t) => {
    const repo = t.fixture("api", { drop: ["threadline/config.json"] });
    const marks = (label) => t.page.getByRole("list", { name: "What Threadline found" }).getByLabel(label, { exact: true }).count();
    await t.step("Open a repository with only backend code", async () => {
      await t.open(repo);
      await t.see("Almost ready. Here’s what Threadline found.", 20_000);
      await t.see(t.page.getByLabel("Checks command"));
    });
    await t.step("Setup leaves out what only apps with screens need", async () => {
      await t.until(async () => (await t.page.getByText("Device for map runs").count()) === 0, { what: "the screen-only rows to go" });
      for (const gone of ["App preview", "Journey command", "Design rules", "Design system", "Screen checks after each build", "Fix broken journeys on their own", "Computer use"]) {
        if (await t.page.getByText(gone, { exact: true }).count()) throw new Error(`"${gone}" is shown for a repository with no screens`);
      }
      for (const kept of ["Checks", "Feature folders", "Docs", "Commits", "Environments"]) await t.see(t.page.getByText(kept, { exact: true }).first());
    });
    await t.step("The ready count is the checks on screen", async () => {
      const [ready, fix] = [await marks("Ready"), await marks("Needs attention")];
      const optional = await marks("Optional");
      await t.see(t.page.getByText(`${ready} of ${ready + fix} ready · ${optional} optional`, { exact: true }));
      await t.tap(t.page.getByRole("button", { name: "Close", exact: true }));
    });
    let f;
    await t.step("Approving a spec with no screens goes straight to build", async () => {
      f = await t.feature("Split the orders router\n\n## Screens\n- None\n\n## Done when\n- The order routes answer as before", { approve: false, build: false });
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("button", { name: "Approve spec" }));
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).stages[1].status === "skipped", { what: "the Design step to be skipped" });
      if (await t.page.getByRole("button", { name: "Skip design" }).count()) throw new Error("it still asks to skip design");
    });
    await t.step("The build shows the domains it changed, not a missing screen map", async () => {
      t.scenario([{ mode: "edit", edits: { "app/orders/router.py": "from fastapi import APIRouter\n\nrouter = APIRouter()\n\n\n@router.get(\"\")\ndef list_orders() -> list[dict]:\n    return []\n", "app/orders/export.py": "ROWS = 500\n" }, text: "Split the router." }]);
      await t.rpc("message.send", { repo: t.repo, id: f.id, text: "Build it", agent: null, allow_commands: null, attachments: [] });
      await t.idle(f.id);
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      const panel = t.page.getByRole("region", { name: "Code this changed" });
      await t.see(panel.getByText("Orders", { exact: true }), 15_000);
      await t.see(panel.getByText(/2 files/));
      if (await t.page.getByText(/There’s no map/).count()) throw new Error("it still says there's no map");
      await panel.scrollIntoViewIfNeeded();
    });
    await t.step("The same in dark", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      const panel = t.page.getByRole("region", { name: "Code this changed" });
      await t.see(panel.getByText("Orders", { exact: true }), 15_000);
      await panel.scrollIntoViewIfNeeded();
    });
    await t.step("Setup in dark", async () => {
      await t.nav("Repository setup");
      await t.see(t.page.getByLabel("Checks command"));
      if (await t.page.getByText("Device for map runs").count()) throw new Error("the device row is back");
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
      await t.tap(t.page.getByRole("button", { name: "Close", exact: true }));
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
