import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { join } from "node:path";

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
      await t.tap(t.page.getByRole("button", { name: "Merge into main" }));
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
      await t.tap(t.page.getByRole("button", { name: "Merge into main" }));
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
};
