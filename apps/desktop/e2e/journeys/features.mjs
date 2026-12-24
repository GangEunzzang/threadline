import { git } from "../lib/repo.mjs";
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { promisify } from "node:util";

const SHOTS = process.env.REPO_SHOTS;

/** Keeps a picture of the screen when REPO_SHOTS names a folder. */
async function keep(t, name) {
  if (!SHOTS) return;
  mkdirSync(SHOTS, { recursive: true });
  await t.page.screenshot({ path: join(SHOTS, `${name}.png`) });
}

const PR_URL = "https://github.com/acme/shop/pull/12";
const ISSUE_URL = "https://github.com/acme/shop/issues/9";

/** A GitHub stand-in that knows one pull request with a failing check, and one issue; `origin` has the pull request's branch. */
function linkedHost(t, repo) {
  const bare = join(t.work, "remotes", `shop-${Math.random().toString(36).slice(2, 8)}.git`);
  mkdirSync(dirname(bare), { recursive: true });
  git(repo, "init", "-q", "--bare", bare);
  git(repo, "remote", "add", "origin", bare);
  git(repo, "push", "-q", "-u", "origin", "main");
  git(repo, "push", "-q", "origin", "main:coupons");
  t.gh({
    auth: true,
    replies: [
      { args: "headRefName", stdout: JSON.stringify({ number: 12, title: "Stack coupons with free shipping", body: "Lets one code stack with free shipping.", url: PR_URL, headRefName: "coupons", baseRefName: "main", state: "OPEN", isCrossRepository: false }) },
      { args: "statusCheckRollup", stdout: JSON.stringify({ state: "OPEN", isDraft: false, headRefOid: "abc", baseRefName: "main", mergeStateStatus: "BLOCKED", reviews: [], comments: [], statusCheckRollup: [{ name: "unit tests", status: "COMPLETED", conclusion: "FAILURE" }] }) },
      { args: "issue view", stdout: JSON.stringify({ number: 9, title: "Show the coupon on the receipt", body: "The receipt should name the code that was used.", url: ISSUE_URL, labels: [] }) },
    ],
  });
}

const palette = (t) => t.page.getByRole("dialog", { name: "Command palette" });
async function paste(t, text) {
  await t.page.locator("body").click({ position: { x: 700, y: 10 } });
  await t.page.keyboard.press("ControlOrMeta+k");
  await palette(t).getByRole("combobox").fill(text);
}

const PARTIAL = "Check out only some folders of a big repository";
const BIN = process.env.THREADLINE_CLI_BIN ?? join(process.env.CARGO_TARGET_DIR ?? join(import.meta.dirname, "..", "..", "..", "..", "target"), "debug", "threadline");

export const env = ({ journey }) => (journey === PARTIAL ? { THREADLINE_LARGE_REPO_FILES: "3" } : {});

/** The tidied navigation on one fixture: sidebar groups, the gear menu, the feature header's switcher and ⋯, and the Docs strip. */
async function tidyNav(t, fixture) {
  const side = t.page.getByRole("complementary", { name: "Main", exact: true });
  const header = t.page.locator("main header").first();
  const pane = (name) => header.getByRole("group", { name: "What the right side shows" }).getByRole("button", { name, exact: true });
  const pressed = (button, on) => t.until(async () => (await button.getAttribute("aria-pressed")) === String(on), { what: `${on ? "" : "not "}pressed` });
  let f;
  await t.step("The sidebar groups a repository's pages", async () => {
    await t.open(t.fixture(fixture));
    f = await t.feature("Show the cart count in the header", { build: false });
    await t.page.reload();
    const groups = { Work: ["Features", "Issues", "Designs", "Releases"], Knowledge: ["Map", "Docs", "Rules", "Decisions"], History: ["Sessions", "Automations"] };
    for (const [group, pages] of Object.entries(groups)) {
      const nav = side.getByRole("navigation", { name: group, exact: true });
      await t.see(nav.getByRole("button", { name: pages[0] }).first());
      const got = (await nav.getByRole("button").allInnerTexts()).map((x) => x.replace(/\s*\d+$/, "").trim()).filter(Boolean);
      assert.deepEqual(got, pages);
    }
    assert.equal(await side.getByRole("button", { name: /^Done/ }).count(), 0, "Done shows with nothing to review");
    for (const gone of ["Settings", "Agents", "Repository setup", "Getting started"]) assert.equal(await side.getByRole("button", { name: gone, exact: true }).count(), 0, `${gone} is still a sidebar row`);
  });
  await t.step("The gear opens Settings, Agents, Shortcuts, Getting started and Repository setup", async () => {
    await t.nav("Settings");
    await t.see(t.page.getByRole("heading", { name: "General" }));
    await t.nav("Agents");
    await t.see(header.getByText("Agents", { exact: true }));
    await t.nav("Shortcuts");
    await t.see(t.page.getByRole("dialog", { name: "Keyboard shortcuts" }));
    await t.page.keyboard.press("Escape");
    await t.page.getByRole("dialog", { name: "Keyboard shortcuts" }).waitFor({ state: "detached" });
    await t.nav("Getting started");
    await t.see(t.page.getByRole("complementary", { name: "Getting started" }));
    await t.nav("Getting started");
    await t.page.getByRole("complementary", { name: "Getting started" }).waitFor({ state: "detached" });
    await t.nav("Repository setup");
    await t.tap(t.page.getByRole("button", { name: "Close", exact: true }));
    await t.see(side.getByRole("button", { name: "Features" }).first());
  });
  await t.step("+ on Work starts a feature, and Done is in All work", async () => {
    await t.tap(side.getByRole("navigation", { name: "Work", exact: true }).getByRole("button", { name: "New feature" }));
    await t.see(t.page.getByRole("textbox", { name: "Describe the feature", exact: true }));
    await t.tap(side.getByRole("button", { name: /^All work/ }));
    await t.tap(t.page.locator("main").getByRole("button", { name: "Done inbox" }));
    await t.see(header.getByText("Done", { exact: true }));
    await t.see(side.getByRole("button", { name: /^Done/ }));
  });
  await t.step("A feature's header has one switcher; Links, Runs, Workers, Ports and Cloud are in ⋯", async () => {
    await t.goFeature(f.id);
    await pressed(pane("Stage"), true);
    for (const name of ["Preview", "Browser", "Device", "Terminal", "Files"]) await t.see(pane(name));
    await t.tap(pane("Terminal"));
    await pressed(pane("Terminal"), true);
    await pressed(pane("Stage"), false);
    await t.tap(pane("Stage"));
    await pressed(pane("Terminal"), false);
    assert.equal(await header.getByRole("button", { name: /^(Workers|Ports)/ }).count(), 0, "a chip shows with nothing to count");
    for (const name of ["Runs", "Workers", "Ports", "Cloud"]) {
      await t.more(name);
      await pressed(pane("Stage"), false);
    }
    await t.tap(pane("Stage"));
    await t.more("Links");
    await t.see(t.page.getByRole("dialog", { name: "Links" }));
    await t.page.keyboard.press("Escape");
    await t.page.getByRole("dialog", { name: "Links" }).waitFor({ state: "detached" });
    await t.page.keyboard.press("ControlOrMeta+Alt+KeyP");
    await pressed(header.getByRole("button", { name: /^Ports/ }), true);
    await t.tap(pane("Stage"));
  });
  await t.step("Nothing in the header is cut off at 1280 or 1024 wide", async () => {
    for (const width of [1280, 1024]) {
      await t.page.setViewportSize({ width, height: 800 });
      const out = await header.evaluate((h) => {
        const box = h.getBoundingClientRect();
        const cut = [...h.querySelectorAll("button")].filter((b) => {
          const r = b.getBoundingClientRect();
          return r.width > 0 && (r.right > box.right + 0.5 || r.left < box.left - 0.5);
        }).length;
        const title = h.querySelector("nav")?.getBoundingClientRect().width ?? 0;
        return { cut, title: Math.round(title), overflow: h.scrollWidth - h.clientWidth };
      });
      assert.ok(out.cut === 0 && out.overflow <= 0 && out.title >= 160, `at ${width}px: ${JSON.stringify(out)}`);
    }
    const label = await pane("Terminal").boundingBox();
    assert.ok(label && label.width < 40, "the switcher folds to icons at 1024px");
    await t.page.setViewportSize({ width: 1440, height: 900 });
  });
  await t.step("Docs: Health, To review and Ask in the strip, the rest in ⋯", async () => {
    await t.nav("Docs");
    const strip = t.page.getByRole("toolbar", { name: "Docs health" });
    await t.see(strip.getByRole("button", { name: "Ask" }));
    await t.until(async () => (await t.rpc("docs.get", { repo: t.repo })).score !== null, { what: "the docs to be read", timeout: 20_000 });
    const names = await strip.getByRole("button").evaluateAll((els) => els.map((e) => e.getAttribute("aria-label") ?? e.textContent?.trim() ?? ""));
    assert.ok(names.length <= 3 && names.every((n) => /^(Docs health |To review: |Ask$)/.test(n)), `the strip has ${JSON.stringify(names)}`);
    await t.tap(t.page.locator("main").getByRole("button", { name: "More", exact: true }));
    const menu = t.page.locator("main").getByRole("menu", { name: "More" });
    for (const item of ["Tidy", "Export site", /Notion/, /Confluence/]) await t.see(menu.getByRole("menuitem", { name: item }).first());
    await t.page.keyboard.press("Escape");
    await menu.waitFor({ state: "detached" });
    await t.see(t.page.locator("main").getByRole("button", { name: "New page" }));
  });
  await t.step("Dark mode", async () => {
    await t.theme("dark");
    await t.goFeature(f.id);
    await pressed(pane("Stage"), true);
  });
}

export default {
  "Navigation groups with one switcher": (t) => tidyNav(t, "shop"),
  "Navigation on a sparse repository": (t) => tidyNav(t, "pocket"),

  [PARTIAL]: async (t) => {
    const repo = t.fixture("pocket", { files: { "web/index.html": "<h1>Pocket</h1>\n", "web/app.js": "console.log(1);\n", "docs/notes.md": "# Notes\n" } });
    let feature;
    const only = t.page.getByRole("checkbox", { name: /Check out only some folders/ });
    const folders = t.page.getByRole("list", { name: "Folders to check out" });
    await t.step("New feature offers a partial checkout with the app folder ticked", async () => {
      await t.open(repo, { name: "new" });
      await t.page.getByRole("textbox", { name: "Describe the feature", exact: true }).fill("Show the balance on the home screen");
      await t.see(only);
      await t.tap(only);
      await t.see(folders.getByRole("checkbox", { name: /mobile/ }));
      assert.equal(await folders.getByRole("checkbox", { name: /mobile/ }).isChecked(), true);
      assert.equal(await folders.getByRole("checkbox", { name: /web/ }).isChecked(), false);
      await t.see(t.page.getByText(/Files at the top of the repository always come along/));
    });
    await t.step("Nothing ticked can't start", async () => {
      await folders.getByRole("checkbox", { name: /mobile/ }).uncheck();
      await t.see(t.page.getByText("Pick at least one folder."));
      assert.equal(await t.page.getByRole("button", { name: "Start spec" }).isDisabled(), true);
      await folders.getByRole("checkbox", { name: /mobile/ }).check();
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.page.getByRole("textbox", { name: "Describe the feature", exact: true }).fill("Show the balance on the home screen");
      if (!(await only.isChecked())) await t.tap(only);
      await t.see(folders);
    });
    await t.step("Back to light", async () => {
      await t.theme("light");
      await t.page.getByRole("textbox", { name: "Describe the feature", exact: true }).fill("Show the balance on the home screen");
      if (!(await only.isChecked())) await t.tap(only);
      await t.see(folders.getByRole("checkbox", { name: /mobile/ }));
    });
    await t.step("The feature folder has only mobile and Threadline's record", async () => {
      await t.tap(t.page.getByRole("button", { name: "Start spec" }));
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: "FEAT-1" })).partial_checkout?.length === 2, { what: "the partial checkout to be recorded" });
      await t.idle("FEAT-1");
      t.scenario([{ mode: "edit", edits: { "mobile/Balance.tsx": "export const Balance = () => null;\n" }, text: "Added the balance." }]);
      await t.rpc("spec.approve", { repo: t.repo, id: "FEAT-1" });
      await t.rpc("message.send", { repo: t.repo, id: "FEAT-1", text: "Build it", agent: null, allow_commands: null, attachments: [] });
      feature = await t.idle("FEAT-1");
      const tree = feature.last_run.worktree;
      assert.deepEqual(feature.partial_checkout, ["mobile", "threadline"]);
      assert.ok(existsSync(join(tree, "mobile", "Balance.tsx")), "the agent's file");
      assert.ok(existsSync(join(tree, "README.md")), "top-level files");
      assert.ok(!existsSync(join(tree, "web")) && !existsSync(join(tree, "docs")), "left-out folders");
      assert.ok(existsSync(join(repo, "web", "index.html")), "the main checkout keeps everything");
    });
    await t.step("Build → Commit says what it checks out", async () => {
      await t.goFeature("FEAT-1");
      await t.tap(t.page.getByRole("tab", { name: /Build/ }).first());
      await t.tap(t.page.getByRole("tab", { name: /^Commit/ }));
      await t.see(t.page.getByText("mobile, threadline"));
    });
    await t.step("Check out everything", async () => {
      await t.tap(t.page.getByRole("button", { name: "Check out everything" }));
      await t.until(() => existsSync(join(feature.last_run.worktree, "web", "index.html")), { what: "web to be checked out" });
      await t.until(async () => (await t.page.getByText("mobile, threadline").count()) === 0, { what: "the note to go" });
    });
    await t.step("threadline feature new --only", async () => {
      const r = await promisify(execFile)(BIN, ["feature", "new", "Export the budget", "--only", "web"], { cwd: repo, env: { ...process.env, THREADLINE_SOCKET: t.client.sock } });
      if (!r.stdout.includes("Checks out only threadline, web")) throw new Error(r.stdout);
    });
  },


  "Build one feature in several repositories": async (t) => {
    const [api, web, docs] = [t.fixture("ledger"), t.fixture("ledger-web"), t.fixture("pocket")];
    const names = [api, web, docs].map((p) => basename(p));
    for (const [i, repo] of [api, web].entries()) {
      const bare = join(t.work, "remotes", `${names[i]}.git`);
      mkdirSync(bare, { recursive: true });
      git(bare, "init", "-q", "--bare", "-b", "main");
      git(repo, "remote", "add", "origin", bare);
      git(repo, "push", "-q", "-u", "origin", "main");
    }
    const url = (n) => `https://github.com/acme/ledger/pull/${n}`;
    const view = (state) => JSON.stringify({ state, isDraft: false, statusCheckRollup: [], reviews: [], comments: [], headRefOid: "", baseRefName: "main", mergeStateStatus: "CLEAN", autoMergeRequest: null });
    const gh = (state) =>
      t.gh({
        auth: true,
        replies: [
          { args: "pr create", in: `${names[0]}/`, stdout: `${url(1)}\n` },
          { args: "pr create", stdout: `${url(2)}\n` },
          { args: "pr merge", stdout: "" },
          { args: "pr view", stdout: view(state) },
          { args: "api graphql", stdout: JSON.stringify({ data: { repository: { pullRequest: { reviewThreads: { nodes: [] } } } } }) },
          { args: "pr list", stdout: "[]" },
        ],
      });
    gh("OPEN");
    await t.open(web, { name: "features" });
    const picker = t.page.getByRole("region", { name: "Repositories", exact: true }).last();
    const sidebar = t.page.getByRole("region", { name: "Repositories", exact: true }).first();
    const dialog = t.page.getByRole("dialog", { name: "Group repositories into a project" });
    await t.step("With one repository open, New feature offers the ones next to it on disk", async () => {
      await t.tap(t.page.getByRole("button", { name: "New feature" }).first());
      await t.tap(t.page.getByRole("button", { name: "Work with other repositories too…" }));
      await t.see(dialog.getByRole("checkbox", { name: names[0], exact: true }));
      if (!(await dialog.getByRole("button", { name: "Group as a project" }).isDisabled())) throw new Error("one repository can be grouped alone");
      await t.page.keyboard.press("Escape");
      await dialog.waitFor({ state: "hidden" });
    });
    await t.step("Group them from the sidebar; the ones not open yet are opened", async () => {
      await t.tap(sidebar.getByRole("button", { name: "Group into a project…" }));
      await dialog.getByRole("searchbox", { name: "Find a repository" }).fill(names[0]);
      await dialog.getByRole("checkbox", { name: names[0], exact: true }).check();
      await dialog.getByRole("searchbox", { name: "Find a repository" }).fill("");
      await dialog.getByRole("checkbox", { name: names[2], exact: true }).check();
      await dialog.getByLabel("Project name").fill("Ledger");
      await keep(t, "group");
      await t.tap(dialog.getByRole("button", { name: "Group as a project" }));
      await dialog.waitFor({ state: "hidden" });
      for (const name of names) await t.see(sidebar.getByRole("button", { name: new RegExp(`^${name} main`) }));
      await t.see(picker.getByText("3 of 3"));
      await keep(t, "sidebar");
    });
    await t.step("Edit the project: take a repository out, put it back, rename it", async () => {
      const edit = t.page.getByRole("dialog", { name: "Edit project" });
      const change = async (name, fill, box) => {
        await t.tap(sidebar.getByRole("button", { name: `Edit ${name}` }));
        await box(edit.getByRole("checkbox", { name: names[2], exact: true }));
        await edit.getByLabel("Project name").fill(fill);
        await t.tap(edit.getByRole("button", { name: "Save" }));
        await edit.waitFor({ state: "hidden" });
      };
      await change("Ledger", "Books", (b) => b.uncheck());
      await t.see(picker.getByText("2 of 2"));
      await change("Books", "Ledger", (b) => b.check());
      await t.see(picker.getByText("3 of 3"));
    });
    await t.step("Every repository is on; turn one off and start the API from main", async () => {
      if (!(await picker.getByRole("checkbox", { name: `Include ${names[1]}` }).isDisabled())) throw new Error("the home repository can be turned off");
      await picker.getByRole("checkbox", { name: `Include ${names[2]}` }).click();
      await t.see(picker.getByText("2 of 3"));
      await picker.getByRole("combobox", { name: `Start branch of ${names[0]}` }).selectOption({ label: "main" });
    });
    await keep(t, "picker");
    const folder = (repo) => `../../../../${basename(repo)}/.threadline/worktrees/${names[1]}-FEAT-1`;
    const spec = [
      "Void an invoice", "", "## Problem", "A wrong invoice can't be taken back.", "", "## Done when", "- An invoice can be voided from its page", "",
      "## Shared API", "- `POST /api/v1/invoices/{id}/void` → `{ id, status }`", "", "## Work by repository", `### ${names[0]}`, "- Add the endpoint", "", `### ${names[1]}`, "- Add the button",
    ].join("\n");
    t.scenario([
      { match: "Draft the spec", mode: "plan", result: `Drafted.\n\`\`\`spec\n${spec}\n\`\`\`\n\`\`\`questions\n[]\n\`\`\`` },
      { mode: "edit", edits: { "void.md": "The button.\n", [`${folder(api)}/void.md`]: "The endpoint.\n" }, text: "Built both sides." },
    ]);
    await t.step("The agent drafts one spec from both repositories", async () => {
      await t.page.getByLabel("Describe the feature").fill("Void an invoice");
      await t.tap(t.page.getByRole("button", { name: "Start spec" }));
      await t.see(t.page.getByRole("heading", { name: "Shared API" }), 40_000);
      await t.see(t.page.getByRole("heading", { name: "Work by repository" }));
      const strip = t.page.getByRole("list", { name: "Repositories in this feature" });
      await t.see(strip.getByText(names[0], { exact: true }));
      const prompt = t.calls("claude").find((c) => c.prompt?.includes("Draft the spec")).prompt;
      if (!prompt.includes("spans 2 repositories") || !prompt.includes(`${names[1]}-FEAT-1`)) throw new Error(prompt);
      const f = await t.rpc("feature.get", { repo: t.repo, id: "FEAT-1" });
      if (f.linked.length !== 1 || f.linked[0].from !== "main" || f.linked[0].kind !== "backend") throw new Error(JSON.stringify(f.linked));
    });
    await keep(t, "spec");
    await t.step("Build both and open a pull request for each", async () => {
      await t.rpc("spec.approve", { repo: t.repo, id: "FEAT-1" });
      await t.rpc("design.skip", { repo: t.repo, id: "FEAT-1" });
      await t.rpc("message.send", { repo: t.repo, id: "FEAT-1", text: "Build it", attachments: [] });
      await t.idle("FEAT-1");
      await t.tap(t.page.getByRole("tab", { name: /Ship/ }));
      const both = t.page.getByRole("region", { name: "Repositories in this feature" });
      await t.see(both.getByLabel("Merges 1"), 20_000);
      const text = await both.innerText();
      if (text.indexOf(names[0]) > text.lastIndexOf(names[1])) throw new Error(`the API should merge first:\n${text}`);
      await t.tap(t.page.getByRole("button", { name: "Open pull request" }));
      await t.see(t.page.getByText("Pull request open against main").first(), 20_000);
    });
    await keep(t, "ship");
    await t.step("Merge: the API goes first", async () => {
      await t.tap(t.page.getByRole("button", { name: "Merge", exact: true }));
      await t.see("Squash and merge 2 pull requests on GitHub, one repository after another?", 10_000);
      await t.tap(t.page.getByRole("group", { name: "Merge" }).getByRole("button", { name: "Merge", exact: true }));
      const merged = await t.until(() => {
        const calls = t.calls("gh").filter((c) => c.args[0] === "pr" && c.args[1] === "merge").map((c) => c.args.find((a) => a.startsWith("https://")));
        return calls.length === 2 && calls;
      }, { what: "both merges" });
      if (merged.join() !== [url(1), url(2)].join()) throw new Error(`merged in the wrong order: ${merged}`);
      gh("MERGED");
    });
    await t.step("New feature in the project, from the sidebar", async () => {
      await t.tap(t.page.getByRole("button", { name: "New feature in Ledger" }));
      await t.see(picker.getByText("3 of 3"));
    });
    await t.step("In Korean and dark", async () => {
      await t.lang("ko");
      await t.theme("dark");
      await t.tap(t.page.getByRole("button", { name: "Ledger에 새 기능" }));
      await t.see("켜 둔 저장소 모두에서 에이전트가 작업해요. 저장소마다 브랜치와 PR이 따로 생겨요.");
    });
    await keep(t, "picker-ko");
    await t.step("Ungroup it: the repositories stay in the sidebar", async () => {
      await t.tap(t.page.getByRole("button", { name: "Ledger 편집" }));
      const edit = t.page.getByRole("dialog", { name: "프로젝트 편집" });
      await t.see(edit.getByRole("checkbox", { name: names[0], exact: true }));
      await keep(t, "edit-ko");
      await t.tap(edit.getByRole("button", { name: "묶음 풀기" }));
      await edit.waitFor({ state: "hidden" });
      await t.see(t.page.getByRole("button", { name: "다른 저장소와 함께 작업…" }));
      for (const name of names) await t.see(t.page.getByRole("button", { name: `사이드바에서 ${name} 빼기` }));
      if ((await t.rpc("projects.list")).length) throw new Error("the project is still there");
    });
  },

  "Start from a pull request link": async (t) => {
    const repo = t.fixture();
    linkedHost(t, repo);
    await t.open(repo);
    await t.step("Paste the pull request's address into ⌘K", async () => {
      await paste(t, PR_URL);
      await t.see(palette(t).getByText("Links", { exact: true }));
      await t.see(palette(t).getByRole("option", { name: /Start a feature from pull request #12/ }));
    });
    await t.step("New feature offers to start from it", async () => {
      await t.page.keyboard.press("Enter");
      await t.see(t.page.getByRole("region", { name: "Pull request #12" }));
      await t.see("The feature's folder starts on top of the pull request's branch.");
    });
    let f;
    await t.step("Start from this pull request", async () => {
      await t.tap(t.page.getByRole("button", { name: "Start from this pull request" }));
      await t.see(t.page.getByText("FEAT-1 · Stack coupons with free shipping").first());
      f = await t.rpc("feature.get", { repo: t.repo, id: "FEAT-1" });
      if (f.branch_from !== "origin/coupons") throw new Error(`starts from ${f.branch_from}, not the pull request's branch`);
      if (f.references[0]?.url !== PR_URL || !f.spec.includes("From pull request #12") || !f.spec.includes("- unit tests")) throw new Error(`spec or link missing: ${JSON.stringify({ references: f.references, spec: f.spec })}`);
    });
    await t.step("Links on the feature", async () => {
      await t.more("Links");
      const links = t.page.getByRole("dialog", { name: "Links" });
      await t.see(links.getByText("#12 · Stack coupons with free shipping"));
      await links.getByRole("textbox", { name: "Paste an address…" }).fill("https://example.com/pricing-notes?ref=chat");
      await t.tap(links.getByRole("button", { name: "Add" }));
      await t.see(links.getByText("example.com/pricing-notes"));
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: "FEAT-1" })).references.length === 2, { what: "the second link" });
    });
    await t.step("Detach one", async () => {
      const links = t.page.getByRole("dialog", { name: "Links" });
      await links.getByText("example.com/pricing-notes").hover();
      await t.tap(links.getByRole("button", { name: "Remove example.com/pricing-notes" }));
      await links.getByText("example.com/pricing-notes").waitFor({ state: "detached" });
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: "FEAT-1" })).references.length === 1, { what: "one link left" });
      await t.page.keyboard.press("Escape");
      await links.waitFor({ state: "detached" });
    });
    await t.step("The same address now jumps to the feature", async () => {
      await t.nav("Features");
      await paste(t, `${PR_URL}/files`);
      await t.see(palette(t).getByRole("option", { name: /FEAT-1 · Stack coupons with free shipping/ }));
      await t.page.keyboard.press("Enter");
      await t.see(t.page.getByText("FEAT-1 · Stack coupons with free shipping").first());
    });
    await t.step("An issue's address starts one too", async () => {
      await t.page.evaluate((repo) => localStorage.setItem(`threadline.view.${repo}`, JSON.stringify({ name: "features" })), t.repo);
      await t.page.reload();
      await t.nav("New feature");
      await t.page.locator("#idea").fill(ISSUE_URL);
      await t.see(t.page.getByRole("region", { name: "Issue #9" }));
      await t.tap(t.page.getByRole("button", { name: "Start from this issue" }));
      await t.see(t.page.getByText("FEAT-2 · Show the coupon on the receipt").first());
    });
    await t.step("Found by number, key and search", async () => {
      const byNumber = await t.rpc("links.find", { repo: t.repo, query: "#12" });
      if (byNumber.features.map((x) => x.id).join() !== "FEAT-1") throw new Error(`#12 found ${JSON.stringify(byNumber.features)}`);
      const byIssue = await t.rpc("links.find", { repo: t.repo, query: ISSUE_URL });
      if (byIssue.features.map((x) => x.id).join() !== "FEAT-2") throw new Error(`the issue found ${JSON.stringify(byIssue.features)}`);
      const hits = await t.rpc("search.all", { repo: t.repo, query: PR_URL });
      if (hits[0]?.key !== "FEAT-1") throw new Error(`search by address found ${JSON.stringify(hits.slice(0, 2))}`);
    });
    await t.step("Dark mode", async () => {
      await t.goFeature("FEAT-1");
      await t.theme("dark");
      await t.more("Links");
      await t.see(t.page.getByRole("dialog", { name: "Links" }).getByText("#12 · Stack coupons with free shipping"));
    });
  },
  "A link with nothing behind it": async (t) => {
    await t.open(t.fixture("pocket"), { name: "new" });
    await t.step("Type an issue key", async () => {
      await t.page.locator("#idea").fill("ABC-123");
      await t.see(t.page.getByRole("region", { name: "Issue ABC-123" }));
      await t.see("The issue becomes the spec, and the feature's pull request closes it.");
    });
    await t.step("No tracker is connected", async () => {
      await t.tap(t.page.getByRole("button", { name: "Start from this issue" }));
      await t.see(/Couldn’t start from it: .*Connect Jira in Settings first/);
      await t.see(t.page.getByRole("button", { name: "Open Settings" }));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.page.locator("#idea").fill("ABC-123");
      await t.see(t.page.getByRole("region", { name: "Issue ABC-123" }));
    });
    await t.step("A feature with no links says so", async () => {
      await t.theme("light");
      const f = await t.feature("Add a settings tab", { build: false });
      await t.goFeature(f.id);
      await t.more("Links");
      await t.see("No links yet. Paste a pull request, an issue or any page to find this feature by it later.");
    });
  },
  "Start a quick task and restore selected files": async (t) => {
    const repo = t.fixture();
    const cart = "export const total = 42;\n";
    const tax = "export const tax = 0;\n";
    const originalCart = readFileSync(join(repo, "src/cart.js"), "utf8");
    let feature;
    await t.step("Start a quick task in its own worktree", async () => {
      await t.open(repo, { name: "new" });
      t.scenario([{ mode: "edit", edits: { "src/cart.js": cart, "src/tax.js": tax }, text: "Updated the cart and tax." }]);
      await t.tap(t.page.getByRole("tab", { name: "Quick task", exact: true }));
      await t.page.getByRole("textbox", { name: "Describe the feature", exact: true }).fill("Update the cart and tax");
      await t.tap(t.page.getByRole("button", { name: "Start task", exact: true }));
      feature = await t.idle("FEAT-1");
      assert.equal(feature.spec_approved, true);
      assert.equal(readFileSync(join(repo, "src/cart.js"), "utf8"), originalCart);
      assert.equal(existsSync(join(repo, "src/tax.js")), false);
      assert.equal(readFileSync(join(feature.last_run.worktree, "src/cart.js"), "utf8"), cart);
    });
    await t.step("Restore the cart and keep the tax change", async () => {
      await t.more("Runs");
      await t.tap(t.page.getByRole("button", { name: "Restore files…", exact: true }));
      await t.page.getByRole("checkbox", { name: "src/tax.js", exact: true }).uncheck();
      await t.tap(t.page.getByRole("button", { name: "Rewind", exact: true }));
      await t.until(() => readFileSync(join(feature.last_run.worktree, "src/cart.js"), "utf8") === originalCart, { what: "the cart file to be restored" });
      assert.equal(readFileSync(join(feature.last_run.worktree, "src/tax.js"), "utf8"), tax);
    });
  },

  "Start a feature from the list": async (t) => {
    const repo = t.fixture();
    await t.step("Open the shop repository", async () => {
      await t.open(repo);
      await t.see("Start your first feature");
    });
    await t.step("Describe a new feature", async () => {
      await t.tap(t.page.getByRole("button", { name: "New feature" }).first());
      await t.page.locator("textarea").first().fill("Show the cart count in the header\nCustomers should see how many items are in the cart.");
    });
    await t.step("Start the spec", async () => {
      await t.tap(t.page.getByRole("button", { name: "Start spec" }));
      await t.see(t.page.getByText("Show the cart count in the header").first());
    });
    await t.step("Back on the list it shows as in progress", async () => {
      await t.nav("Features");
      await t.see("Show the cart count in the header");
      const list = await t.rpc("features.list", { repo: t.repo });
      if (list.length !== 1) throw new Error(`expected 1 feature, found ${list.length}`);
    });
  },

  "Filter and pin features": async (t) => {
    await t.open(t.fixture());
    await t.step("Two features in progress", async () => {
      await t.feature("Show the cart count in the header", { approve: false });
      await t.feature("Let customers remove an item", { approve: false });
      await t.page.reload();
      await t.see("Let customers remove an item");
      await t.see("Show the cart count in the header");
    });
    await t.step("Shipped tab is empty", async () => {
      await t.tap(t.page.getByRole("tab", { name: "Shipped" }));
      await t.see("Nothing here yet.");
    });
    await t.step("All tab lists both", async () => {
      await t.tap(t.page.getByRole("tab", { name: "All" }));
      await t.see("Let customers remove an item");
    });
    await t.step("Pin FEAT-1 to the sidebar", async () => {
      await t.tap(t.page.getByRole("button", { name: "Pin FEAT-1 to the sidebar" }).first());
      await t.see(t.page.getByRole("button", { name: "Unpin FEAT-1 from the sidebar" }).first());
      const sidebar = t.page.locator("aside, nav").filter({ hasText: "Repositories" }).first();
      await t.see(sidebar.getByText("Show the cart count in the header").first());
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see("Let customers remove an item");
    });
  },

  "Empty list in Korean": async (t) => {
    await t.open(t.fixture());
    await t.step("Empty list in English", async () => {
      await t.see("Start your first feature");
    });
    await t.step("Empty list in Korean", async () => {
      await t.lang("ko");
      await t.see(t.page.getByRole("button", { name: "새 기능" }).first());
      const body = await t.page.locator("main").innerText();
      const english = ["Start your first feature", "New feature", "Nothing here yet"].filter((w) => body.includes(w));
      if (english.length) throw new Error(`English left in Korean: ${english.join(", ")}`);
    });
  },

  "Agent status while it loads": async (t) => {
    await t.open(t.fixture());
    await t.step("The sidebar never says no agent while it is still checking", async () => {
      await t.page.reload();
      const seen = new Set();
      const end = Date.now() + 4000;
      while (Date.now() < end) {
        const text = await t.page.locator("aside").last().innerText().catch(() => "");
        for (const s of ["No agent found", "2 agents ready", "Starting background service…"]) if (text.includes(s)) seen.add(s);
        if (seen.has("2 agents ready")) break;
        await new Promise((r) => setTimeout(r, 15));
      }
      if (seen.has("No agent found")) throw new Error(`showed "No agent found" before the agents were detected (saw: ${[...seen].join(" → ")})`);
      if (!seen.has("2 agents ready")) throw new Error(`never showed the stand-in agents as ready (saw: ${[...seen].join(" → ")})`);
    });
  },

  "From an issue without a tracker": async (t) => {
    await t.open(t.fixture());
    await t.step("Open New feature", async () => {
      await t.tap(t.page.getByRole("button", { name: "New feature" }).first());
      await t.see("What do you want to build?");
    });
    await t.step("Pick From an issue", async () => {
      await t.tap(t.page.getByText("From an issue", { exact: true }).first());
      await t.see("Connect GitHub, Linear or Jira to start features from issues.");
    });
    await t.step("Each tracker's sign-in is right here, not in Settings", async () => {
      const linear = t.page.locator('[data-service="linear"]');
      await t.see(linear.getByRole("button", { name: /^(Sign in|Set up sign-in)$/ }));
      await t.see(t.page.locator('[data-service="jira"]'));
      await t.see(t.page.locator('[data-service="github"]'));
      if (await t.page.getByRole("button", { name: "Open Settings" }).count()) throw new Error("it still sends you to Settings");
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      if (!(await t.page.locator('[data-service="linear"]').count())) {
        await t.tap(t.page.getByRole("button", { name: "New feature" }).first());
        await t.tap(t.page.getByText("From an issue", { exact: true }).first());
      }
      await t.see(t.page.locator('[data-service="linear"]'));
    });
  },

  "Move through the list with the keyboard": async (t) => {
    await t.open(t.fixture());
    await t.step("Three features", async () => {
      for (const title of ["Show the cart count in the header", "Let customers remove an item", "Save the cart between visits"]) await t.feature(title, { approve: false });
      await t.page.reload();
      await t.see("Save the cart between visits");
    });
    await t.step("↓ and J move down the rows", async () => {
      await t.page.locator("body").click({ position: { x: 900, y: 700 } });
      await t.page.keyboard.press("ArrowDown");
      await t.page.keyboard.press("j");
      const focused = await t.page.evaluate(() => document.activeElement?.textContent ?? "");
      if (!focused.includes("Let customers remove an item")) throw new Error(`focus is on "${focused}"`);
    });
    await t.step("Enter opens it", async () => {
      await t.page.keyboard.press("Enter");
      await t.see(t.page.getByText("FEAT-2 · Let customers remove an item").first());
    });
  },

  "An empty list starts from an issue": async (t) => {
    await t.open(t.fixture());
    await t.step("A repository with no features", async () => {
      await t.see("Start your first feature");
      if (await t.page.getByText(/sample project/).count()) throw new Error("it offers a sample project inside a real repository");
    });
    await t.step("Start from an issue", async () => {
      await t.tap(t.page.getByRole("button", { name: "start from an issue" }));
      await t.see(t.page.getByRole("tab", { name: "From an issue", selected: true }));
    });
    await t.step("You decide reads quiet, not orange", async () => {
      const color = (sel) => t.page.getByText(sel, { exact: true }).first().evaluate((el) => getComputedStyle(el).color);
      const muted = await t.page.evaluate(() => {
        const probe = document.createElement("span");
        probe.style.color = "var(--tl-muted)";
        document.body.append(probe);
        const c = getComputedStyle(probe).color;
        probe.remove();
        return c;
      });
      if ((await color("You decide")) !== muted) throw new Error("You decide isn't muted");
    });
    await t.step("In Korean", async () => {
      await t.lang("ko");
      await t.nav("기능");
      await t.see(t.page.getByRole("button", { name: "이슈에서 시작" }));
    });
  },
};
