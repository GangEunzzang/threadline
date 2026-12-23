import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { lookAtChecks, watchedPrs } from "../lib/checks.mjs";
import { snapHere } from "../lib/showcase.mjs";

const PR = "https://github.com/e2e/shop/pull/7";

const git = (cwd, ...args) => execFileSync("git", args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();

/** A repository whose origin is a bare folder next to it, so pushing works without a network. */
function withOrigin(t) {
  const repo = t.fixture();
  const bare = join(t.work, "remotes", `${repo.split("/").pop()}.git`);
  mkdirSync(bare, { recursive: true });
  git(bare, "init", "-q", "--bare", "-b", "main");
  git(repo, "remote", "add", "origin", bare);
  git(repo, "push", "-q", "-u", "origin", "main");
  return { repo, bare };
}

const prView = (state = "OPEN", head = "") =>
  JSON.stringify({ state, isDraft: false, statusCheckRollup: [{ __typename: "CheckRun", name: "test", status: "COMPLETED", conclusion: "SUCCESS", detailsUrl: "" }], reviews: [], comments: [], headRefOid: head, baseRefName: "main", mergeStateStatus: "CLEAN", autoMergeRequest: null });

async function built(t, title = "Show the cart count in the header") {
  t.scenario([{ mode: "edit", edits: { "src/header.js": "export const header = (n) => `Cart (${n})`;\n" }, text: "Built it." }]);
  const f = await t.feature(`${title}\nCustomers see how many items are in the cart.\n\n## Done when\n- The header shows the count`);
  await t.goFeature(f.id);
  await t.see("Built it.");
  return f;
}

async function shipTab(t) {
  await t.tap(t.page.getByRole("tab", { name: /Ship/ }));
}

/** Merge into main, then confirm in the dialog. */
async function mergeIt(t) {
  await t.tap(t.page.getByRole("button", { name: "Merge into main" }));
  await t.tap(t.page.getByRole("dialog").getByRole("button", { name: "Merge into main" }));
}

export default {
  "Merge a feature on this Mac": async (t) => {
    const repo = t.fixture();
    await t.open(repo);
    let f;
    await t.step("A feature the agent built", async () => {
      f = await built(t);
    });
    await t.step("Open the Ship step", async () => {
      await shipTab(t);
      await t.see("Merge on this machine");
    });
    await t.step("Merge into main", async () => {
      await mergeIt(t);
      await t.see(t.page.getByText("Merged into main").first(), 20_000);
      const files = git(repo, "ls-tree", "-r", "--name-only", "main");
      if (!files.split("\n").includes("src/header.js")) throw new Error("main doesn't have src/header.js");
      const after = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      if (!after.shipped) throw new Error("the feature isn't marked shipped");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await shipTab(t);
      await t.see(t.page.getByText("Merged into main").first());
    });
  },

  "Open a pull request": async (t) => {
    const { repo, bare } = withOrigin(t);
    t.gh({
      auth: true,
      replies: [
        { args: "pr create", stdout: `${PR}\n` },
        { args: "pr view", stdout: prView() },
        { args: "api graphql", stdout: JSON.stringify({ data: { repository: { pullRequest: { reviewThreads: { nodes: [] } } } } }) },
        { args: "api repos/", stdout: "[]" },
        { args: "pr list", stdout: "[]" },
      ],
    });
    await t.open(repo);
    let f;
    await t.step("A feature the agent built", async () => {
      f = await built(t);
    });
    await t.step("Open the Ship step", async () => {
      await shipTab(t);
      await t.see("Open a pull request");
    });
    await t.step("Open the pull request", async () => {
      await t.tap(t.page.getByRole("button", { name: "Open pull request" }));
      await t.see(t.page.getByText("Pull request opened against main").or(t.page.getByText("Pull request open against main")).first(), 20_000);
      const create = t.calls("gh").find((c) => c.args[0] === "pr" && c.args[1] === "create");
      if (!create) throw new Error("gh pr create was never called");
      const head = create.args[create.args.indexOf("--head") + 1];
      if (!git(bare, "branch", "--list", head)) throw new Error(`the branch ${head} wasn't pushed`);
      const after = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      if (after.shipped?.url !== PR) throw new Error(`shipped: ${JSON.stringify(after.shipped)}`);
    });
    await t.step("The pull request's checks show", async () => {
      await t.see(t.page.getByText("Passed").first(), 20_000);
    });
  },

  "Failing remote checks go back to the agent with the log": async (t) => {
    const URL = "https://github.com/acme/orders-api/pull/21";
    const failing = (head) =>
      JSON.stringify({ state: "OPEN", isDraft: false, statusCheckRollup: [{ __typename: "CheckRun", name: "unit", status: "COMPLETED", conclusion: "FAILURE", detailsUrl: "https://github.com/acme/orders-api/actions/runs/7/job/9" }], reviews: [], comments: [], headRefOid: head, baseRefName: "main", mergeStateStatus: "UNSTABLE", autoMergeRequest: null });
    const { repo, bare } = withOrigin(t);
    git(repo, "remote", "set-url", "origin", "git@github.com:acme/orders-api.git");
    git(repo, "remote", "set-url", "--push", "origin", bare);
    t.gh({ auth: true, replies: [{ args: "pr create", stdout: `${URL}\n` }, { args: "pr view", stdout: failing("") }, { args: "api graphql", stdout: JSON.stringify({ data: { repository: { pullRequest: { reviewThreads: { nodes: [] } } } } }) }, { args: "pr list", stdout: "[]" }] });
    await t.open(repo);
    let f;
    await t.step("A feature shipped as a pull request whose remote checks fail", async () => {
      f = await built(t);
      await shipTab(t);
      await t.tap(t.page.getByRole("button", { name: "Open pull request" }));
      await t.see(t.page.getByText("Pull request opened against main").or(t.page.getByText("Pull request open against main")).first(), 20_000);
      const shipped = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      watchedPrs(t, [{ number: 21, title: `${f.id}: Show the cart count in the header`, branch: shipped.last_run.branch, state: "failed" }]);
      const view = await lookAtChecks(t);
      if (view.prs[0]?.feature !== f.id || view.prs[0].state !== "failed") throw new Error(JSON.stringify(view));
      await t.see(t.page.getByRole("region", { name: "Pull request" }).getByText("unit"), 20_000);
    });
    await t.step("Send to the agent: the message carries the failing step and the end of its log", async () => {
      t.scenario([{ match: "Remote", mode: "edit", edits: { "src/header.js": "export const header = (n) => `Cart (${n})`; // fixed\n" }, text: "Fixed the retry count." }, { mode: "edit", text: "Fixed it." }]);
      await t.tap(t.page.getByRole("region", { name: "Pull request" }).getByRole("button", { name: "Send to the agent" }));
      const call = await t.until(() => t.calls("claude").find((c) => c.prompt?.includes("What the failing jobs' logs say")), { timeout: 30_000, what: "the agent to get the log" });
      for (const part of ["--- unit · Run tests ---", "- tests/orders/test_retry.py::test_gives_up_after_three_tries", "E       assert 4 == 3"]) if (!call.prompt.includes(part)) throw new Error(`the message lacks "${part}":\n${call.prompt}`);
      if (call.prompt.includes("Post job cleanup")) throw new Error("runner noise went to the agent");
      await t.idle(f.id);
    });
    await t.step("A pull request opened by hand from a feature's branch: the agent in its Threadline terminal gets the log typed in", async () => {
      const other = await t.feature("Show the tax line\nCustomers see the tax.\n\n## Done when\n- The cart shows tax");
      watchedPrs(t, [{ number: 31, title: "Show the tax line", branch: other.last_run.branch, state: "failed" }]);
      const view = await lookAtChecks(t);
      if (view.prs.length !== 1 || view.prs[0].feature) throw new Error(`a pull request the feature didn't ship isn't its own: ${JSON.stringify(view.prs)}`);
      const copied = await t.rpc("ci.send", { repo: t.repo, pr: "31" });
      if (copied.how !== "copy") throw new Error(`with no agent in a terminal the prompt comes back to copy: ${copied.how}`);
      const pane = await t.rpc("term.new", { repo: t.repo, id: other.id });
      await t.rpc("term.attach", { repo: t.repo, id: other.id, pane, cols: 120, rows: 30, restart: false });
      await t.rpc("term.write", { repo: t.repo, pane, data: "cat\r" });
      await t.rpc("term_agents.report", { pane, agent: "claude_code", event: "UserPromptSubmit", prompt: "Show the tax line" });
      const sent = await t.rpc("ci.send", { repo: t.repo, pr: "31" });
      if (sent.how !== "terminal" || sent.pane !== pane || sent.feature !== other.id || sent.agent !== "claude_code") throw new Error(JSON.stringify({ ...sent, prompt: undefined }));
      await t.until(async () => (await t.rpc("term.read", { repo: t.repo, pane })).text.includes("Remote CI failed on pull request #31"), { what: "the prompt in the terminal" });
      const text = (await t.rpc("term.read", { repo: t.repo, pane })).text;
      if (!text.includes("E       assert 4 == 3") || !text.includes("threadline ci 31")) throw new Error(text.slice(-1200));
    });
    await t.step("All work shows the failure on the feature's row", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^All work/ }));
      await t.see(t.page.locator("main").getByRole("button", { name: /Open FEAT-2 in/ }).getByText("Checks failed: unit"), 15_000);
    });
  },

  "Shipping writes a feature doc": async (t) => {
    const repo = t.fixture();
    await t.open(repo);
    let f;
    await t.step("A feature with a decision, built by the agent", async () => {
      t.scenario([{ mode: "edit", edits: { "src/header.js": "export const header = (n) => `Cart (${n})`;\n" }, text: "Built it.", result: "The header shows the cart count." }]);
      f = await t.feature("Show the cart count in the header\nCustomers see how many items are in the cart.\n\n## Decisions\n- Count items, not lines");
      await t.goFeature(f.id);
      await t.see("Built it.");
    });
    await t.step("Merge it on this Mac", async () => {
      await shipTab(t);
      await mergeIt(t);
      await t.see(t.page.getByText("Merged into main").first(), 20_000);
    });
    await t.step("The feature doc is on main", async () => {
      const doc = git(repo, "show", `main:docs/features/${f.id}.md`);
      for (const want of [`# Show the cart count in the header (${f.id})`, "Count items, not lines", "The header shows the cart count.", "src/header.js"]) {
        if (!doc.includes(want)) throw new Error(`the doc lacks "${want}":\n${doc}`);
      }
    });
    await t.step("It shows on the Docs screen", async () => {
      await t.nav("Docs");
      await t.tap(t.page.getByRole("button", { name: new RegExp(f.id) }).first());
      await t.see(t.page.getByRole("heading", { name: new RegExp(`Show the cart count in the header \\(${f.id}\\)`) }));
      await t.see("Count items, not lines");
    });
  },

  "Stack a feature on another": async (t) => {
    await t.open(t.fixture());
    let first;
    let second;
    await t.step("A first feature the agent built", async () => {
      first = await built(t);
    });
    await t.step("Start a second feature on its branch", async () => {
      second = await t.rpc("feature.create", { repo: t.repo, description: "Show the count on the cart page too", on: first.id });
      if (second.stacked_on !== first.id) throw new Error(`stacked_on = ${second.stacked_on}`);
      await t.nav("Features");
      await t.see(t.page.getByText(`on ${first.id}`).first());
    });
    await t.step("The second feature says where it builds", async () => {
      await t.goFeature(second.id);
      await t.see(t.page.getByText(first.id).first());
    });
  },

  "Merging asks first": async (t) => {
    const repo = t.fixture();
    await t.open(repo);
    let f;
    await t.step("A feature the agent built, on Ship", async () => {
      f = await built(t);
      await shipTab(t);
    });
    await t.step("Merge into main asks before it merges", async () => {
      const before = git(repo, "rev-parse", "main");
      await t.tap(t.page.getByRole("button", { name: "Merge into main" }));
      await t.see(t.page.getByRole("dialog").getByRole("heading", { name: /^Merge .+ into main\?$/ }));
      await t.tap(t.page.getByRole("dialog").getByRole("button", { name: "Cancel" }));
      if (git(repo, "rev-parse", "main") !== before) throw new Error("main moved without the confirm");
      if ((await t.rpc("feature.get", { repo: t.repo, id: f.id })).shipped) throw new Error("shipped after Cancel");
    });
    await t.step("In Korean, dark", async () => {
      await t.lang("ko");
      await t.theme("dark");
      await t.tap(t.page.getByRole("tab", { name: /출시/ }));
      await t.tap(t.page.getByRole("button", { name: "main에 병합" }));
      await t.see(t.page.getByRole("dialog").getByText(/되돌릴 수 없어요/));
      await t.tap(t.page.getByRole("dialog").getByRole("button", { name: "main에 병합" }));
      await t.until(async () => !!(await t.rpc("feature.get", { repo: t.repo, id: f.id })).shipped, { what: "the merge" });
    });
  },

  "Publish a repository that has no remote": async (t) => {
    const repo = t.fixture();
    t.gh({ auth: false, replies: [{ args: "pr list", stdout: "[]" }] });
    await t.open(repo);
    await t.step("A feature the agent built, on Ship", async () => {
      await built(t);
      await shipTab(t);
    });
    await t.step("The pull request option offers the fix instead of an error", async () => {
      await t.see("This repository has no origin to push to yet.");
      await t.see(t.page.getByRole("button", { name: "Publish to GitHub" }));
      if (await t.page.getByRole("button", { name: "Open pull request" }).isEnabled()) throw new Error("Open pull request is on without a remote");
      await snapHere(t, "publish-offer");
    });
    await t.step("Signed out of the GitHub CLI: publishing offers the sign-in", async () => {
      await t.tap(t.page.getByRole("button", { name: "Publish to GitHub" }));
      await t.see("Publishing needs the GitHub CLI signed in.");
      await t.tap(t.page.getByRole("button", { name: "Sign in with GitHub" }));
      await t.see("E2E0-CODE");
      await t.until(async () => !(await t.page.getByText("Publishing needs the GitHub CLI signed in.").isVisible()), { timeout: 20_000, what: "the sign-in to finish" });
    });
    await t.step("Publish to GitHub asks first: account, name, visibility and branch", async () => {
      await t.tap(t.page.getByRole("button", { name: "Publish to GitHub" }));
      const dialog = t.page.getByRole("dialog", { name: /^Publish .+ to GitHub\?$/ });
      await t.see(dialog);
      for (const [label, value] of [["Account", /\S/], ["Repository", repo.split("/").pop()], ["Visibility", "Private"], ["Pushes", "main"]]) {
        const row = dialog.locator("div").filter({ has: t.page.locator("dt", { hasText: label }) }).last();
        await t.see(row.locator("dd").getByText(value).first());
      }
      if (t.calls("gh").some((c) => c.args[0] === "repo" && c.args[1] === "create")) throw new Error("gh repo create ran before the confirmation");
      await snapHere(t, "publish-confirm");
      await t.tap(dialog.getByRole("button", { name: "Cancel" }));
      await t.page.waitForTimeout(300);
      if (t.calls("gh").some((c) => c.args[0] === "repo" && c.args[1] === "create")) throw new Error("Cancel still published");
      await t.tap(t.page.getByRole("button", { name: "Publish to GitHub" }));
      await t.tap(dialog.getByRole("button", { name: "Publish privately" }));
      await t.until(async () => !(await t.rpc("ship.options", { repo: t.repo, id: (await t.rpc("features.list", { repo: t.repo }))[0].id })).no_origin, { what: "origin to be set" });
      const create = t.calls("gh").find((c) => c.args[0] === "repo" && c.args[1] === "create");
      if (!create?.args.includes("--private")) throw new Error(`gh got: ${create?.args.join(" ")}`);
      const remote = git(repo, "remote", "get-url", "origin");
      if (git(remote, "rev-parse", "main") !== git(repo, "rev-parse", "main")) throw new Error("main wasn't pushed");
      await t.see(t.page.getByRole("button", { name: "Open pull request" }), 10_000);
      await t.until(async () => !(await t.page.getByText("This repository has no origin to push to yet.").isVisible()), { what: "the fix to go away" });
    });
  },

  "A record kept on this Mac folds publishing away": async (t) => {
    const repo = t.fixture("pocket");
    t.gh({ auth: true, replies: [{ args: "pr list", stdout: "[]" }] });
    await t.open(repo);
    await t.step("A sparse repository with no remote, its record kept on this Mac", async () => {
      await t.rpc("record.set", { repo: t.repo, mode: "private", committed: "keep" });
      t.scenario([{ mode: "edit", edits: { "mobile/notes.ts": "export const notes = [];\n" }, text: "Built it." }]);
      const f = await t.feature("Keep notes\nPeople jot things down.\n\n## Done when\n- Notes are kept");
      await t.goFeature(f.id);
      await shipTab(t);
      await t.see("Merge on this machine");
    });
    const fold = () => t.page.getByText("Put this repository on GitHub or add a remote");
    await t.step("Publish to GitHub is not one click from Merge", async () => {
      await t.see(fold());
      if (await t.page.getByRole("button", { name: "Publish to GitHub" }).isVisible()) throw new Error("Publish to GitHub shows without opening the fold");
      await snapHere(t, "publish-folded");
    });
    await t.step("Opening it still asks before anything leaves this Mac", async () => {
      await t.tap(fold());
      await t.tap(t.page.getByRole("button", { name: "Publish to GitHub" }));
      const dialog = t.page.getByRole("dialog", { name: /^Publish .+ to GitHub\?$/ });
      await t.see(dialog.getByText("Private", { exact: true }));
      await t.see(dialog.getByText(/record stays on this Mac/));
      await snapHere(t, "publish-confirm-private");
      await t.tap(dialog.getByRole("button", { name: "Cancel" }));
      if (t.calls("gh").some((c) => c.args[0] === "repo" && c.args[1] === "create")) throw new Error("gh repo create ran");
    });
  },

  "Add a remote by its address": async (t) => {
    const repo = t.fixture();
    const bare = join(t.work, "remotes", `added-${Date.now()}.git`);
    mkdirSync(bare, { recursive: true });
    git(bare, "init", "-q", "--bare", "-b", "main");
    await t.open(repo);
    await t.step("A feature the agent built, on Ship", async () => {
      await built(t);
      await shipTab(t);
      await t.see("This repository has no origin to push to yet.");
    });
    await t.step("Paste the address and add it", async () => {
      await t.page.getByLabel("Repository address").fill(bare);
      await t.tap(t.page.getByRole("button", { name: "Add remote" }));
      await t.until(() => git(bare, "rev-parse", "--verify", "-q", "main").length > 0, { what: "main to be pushed" });
      if (git(repo, "remote", "get-url", "origin") !== bare) throw new Error("origin isn't the address typed");
    });
    await t.step("In Korean", async () => {
      await t.lang("ko");
      await t.tap(t.page.getByRole("tab", { name: /출시/ }));
      await t.see(t.page.getByRole("button", { name: "PR 열기" }).last());
    });
  },
};
