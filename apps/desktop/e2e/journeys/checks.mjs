import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { macCalls, pretendMac } from "../lib/mac.mjs";
import { FAKES } from "../lib/paths.mjs";

const MISSING_TOOL = "A missing tool in the checks";
const NO_PACKAGES = "Install the packages the checks need";

/** npm that only makes node_modules, so the install needs no network. */
function fakeNpm(fakeDir) {
  const bin = join(fakeDir, "npm-bin");
  mkdirSync(bin, { recursive: true });
  const npm = join(bin, "npm");
  writeFileSync(npm, `#!/bin/sh\necho "$@" >> "${join(fakeDir, "npm-calls.txt")}"\nmkdir -p node_modules/.bin\necho "added 0 packages"\n`);
  chmodSync(npm, 0o755);
  return { PATH: `${bin}:${FAKES}:${process.env.PATH}`, THREADLINE_TOOL_DIRS: "" };
}

export const env = ({ fakeDir, journey }) => (journey === MISSING_TOOL ? pretendMac({ fakeDir, tools: ["brew"] }) : journey === NO_PACKAGES ? fakeNpm(fakeDir) : {});

const SPEC = "Show the cart count in the header\nCustomers see how many items are in the cart.\n\n## Done when\n- The header shows the count\n- An empty cart shows 0";

const criteria = (items) => "Checked both.\n\n```criteria\n" + JSON.stringify(items) + "\n```";

async function built(t, edits) {
  t.scenario([{ mode: "edit", once: true, edits, text: "Built it." }]);
  const f = await t.feature(SPEC);
  await t.goFeature(f.id);
  await t.see("Built it.");
  return f;
}

async function checksTab(t) {
  await t.tap(t.page.getByRole("tab", { name: /Checks|점검/ }));
  await t.see(t.page.getByRole("button", { name: /Run checks|Run again|점검 실행|다시 실행/ }).first());
}

export default {
  "Run the repository checks": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("A feature the agent built", async () => {
      f = await built(t, { "src/header.js": "export const header = (n) => `Cart (${n})`;\n" });
    });
    await t.step("Open the Checks step", async () => {
      await checksTab(t);
      const cmd = t.page.getByLabel("Command");
      if ((await cmd.inputValue()) !== "npm test") throw new Error(`command is "${await cmd.inputValue()}", not the repository's npm test`);
    });
    await t.step("Run the checks", async () => {
      await t.tap(t.page.getByRole("button", { name: "Run checks" }).last());
      await t.see(t.page.getByText("Passed", { exact: true }).first(), 20_000);
      const after = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      if (!after.checks?.ok || !after.checks.output.includes("cart: 2 checks passed")) throw new Error(`checks: ${JSON.stringify(after.checks)?.slice(0, 300)}`);
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await checksTab(t);
      await t.see(t.page.getByText("Passed", { exact: true }).first());
    });
  },

  "Failing checks go back to the agent": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("A feature that breaks the cart total", async () => {
      f = await built(t, { "src/cart.js": "export function total() {\n  return 0;\n}\n\nexport function count(items) {\n  return items.length;\n}\n" });
    });
    await t.step("The checks fail", async () => {
      await checksTab(t);
      await t.tap(t.page.getByRole("button", { name: "Run checks" }).last());
      await t.see(t.page.getByText("Failed", { exact: true }).first(), 20_000);
      const after = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      if (after.checks?.ok !== false) throw new Error(`checks ok = ${after.checks?.ok}`);
      if (after.stages.find((s) => s.stage === "checks")?.state === "done") throw new Error("a failing check marked the step done");
    });
    t.scenario([{ mode: "edit", match: "npm test", edits: { "src/cart.js": "export function total(items) {\n  return items.reduce((s, i) => s + i.price * i.qty, 0);\n}\n\nexport function count(items) {\n  return items.reduce((n, i) => n + i.qty, 0);\n}\n" }, text: "Fixed the total." }]);
    await t.step("Ask the agent to fix it", async () => {
      await t.tap(t.page.getByRole("button", { name: "Ask the agent to fix it" }));
      await t.see("Fixed the total.", 20_000);
      const last = t.calls("claude").at(-1);
      if (!last.prompt.includes("npm test")) throw new Error("the fix prompt didn't carry the command");
    });
  },

  "Agent checks each done-when item": async (t) => {
    await t.open(t.fixture());
    await t.step("A feature the agent built", async () => {
      await built(t, { "src/header.js": "export const header = (n) => `Cart (${n})`;\n" });
    });
    const report = criteria([
      { criterion: "The header shows the count", status: "done", note: "header.js renders it" },
      { criterion: "An empty cart shows 0", status: "partial", note: "no test for 0 yet" },
    ]);
    t.scenario([{ match: "Done when", edits: {}, text: report, result: report }]);
    await t.step("Check against the spec", async () => {
      await checksTab(t);
      await t.tap(t.page.getByRole("button", { name: "Run the check" }));
      await t.see(t.page.getByText("no test for 0 yet").first(), 20_000);
    });
    await t.step("What the agent reported is quoted under each item", async () => {
      await t.see(t.page.getByRole("group", { name: "Agent’s report" }).getByText("header.js renders it").first());
      await t.lang("ko");
      await t.see(t.page.getByRole("group", { name: "에이전트 보고" }).getByText("no test for 0 yet").first());
      await t.lang("en");
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await checksTab(t).catch(() => undefined);
      await t.see(t.page.getByText("다시 점검").first());
    });
    await t.step("The check could not change files", async () => {
      const call = t.calls("claude").at(-1);
      if (call.mode !== "plan") throw new Error(`the spec check ran with --permission-mode ${call.args[call.args.indexOf("--permission-mode") + 1]}, so the agent may change files`);
    });
  },

  [MISSING_TOOL]: async (t) => {
    const config = { agent: "claude_code", checks: "glab --version", preview: { command: "npm start", url: "http://localhost:4173" } };
    await t.open(t.fixture("shop", { files: { "threadline/config.json": config } }));
    await t.step("A feature the agent built", async () => {
      await built(t, { "src/header.js": "export const header = (n) => `Cart (${n})`;\n" });
    });
    await t.step("The checks need glab, which isn't installed", async () => {
      await checksTab(t);
      await t.tap(t.page.getByRole("button", { name: "Run checks" }).last());
      await t.see(t.page.getByText("Failed", { exact: true }).first(), 20_000);
      await t.see(t.page.getByRole("heading", { name: "glab isn’t installed" }), 10_000);
      await t.see(t.page.getByText("brew install glab", { exact: true }));
      if (macCalls(t.fakeDir, "brew").length) throw new Error("brew ran without a click");
    });
    await t.step("Install shows progress", async () => {
      await t.tap(t.page.getByRole("button", { name: "Install", exact: true }));
      await t.see(t.page.getByText(/Installing… \d+ s/), 5_000);
    });
    await t.step("Installed, the checks run again and pass", async () => {
      await t.see(t.page.getByText("Passed", { exact: true }).first(), 30_000);
      const brew = macCalls(t.fakeDir, "brew");
      if (brew.length !== 1 || brew[0].args.join(" ") !== "install glab") throw new Error(`brew got ${JSON.stringify(brew)}`);
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await checksTab(t).catch(() => undefined);
      await t.see(t.page.getByText("통과", { exact: true }).first());
    });
  },

  "A new feature reuses the last checks command": async (t) => {
    await t.open(t.fixture("pocket"));
    await t.step("The app sits in mobile/, so the command goes there", async () => {
      const report = await t.rpc("repo.setup", { repo: t.repo });
      if (report.config.checks !== "cd mobile && npm test") throw new Error(`suggested "${report.config.checks}"`);
    });
    let second;
    await t.step("Change the command on one feature", async () => {
      t.scenario([{ mode: "edit", edits: { "mobile/src/goal.ts": "export const goal = 1;\n" }, text: "Built it." }]);
      const f = await t.feature("Savings goal\n\n## Done when\n- Home shows the goal");
      await t.rpc("checks.run", { repo: t.repo, id: f.id, command: "echo ok" });
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).checks?.ok === true, { what: "the checks to pass" });
      second = await t.feature("Split a bill\n\n## Done when\n- Each friend gets a share");
      await t.goFeature(second.id);
    });
    await t.step("The next feature's Run checks runs it at once", async () => {
      await t.tap(t.page.getByRole("button", { name: "Run checks" }).first());
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: second.id })).checks?.ok === true, { what: "the second feature's checks" });
      await t.see(t.page.getByText("Passed", { exact: true }).first(), 10_000);
      if ((await t.page.getByLabel("Command").inputValue()) !== "echo ok") throw new Error("the remembered command isn't shown");
    });
  },

  [NO_PACKAGES]: async (t) => {
    await t.open(t.fixture());
    let f;
    const command = `test -d node_modules || { echo "sh: jest: command not found" >&2; exit 127; }`;
    await t.step("Checks fail because jest isn't there", async () => {
      f = await built(t, { "src/header.js": "export const header = (n) => `Cart (${n})`;\n" });
      await t.rpc("checks.run", { repo: t.repo, id: f.id, command });
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).checks?.ok === false, { what: "the checks to fail" });
      await checksTab(t);
    });
    await t.step("The card names the missing packages and offers to install them", async () => {
      await t.see(t.page.getByRole("heading", { name: "The packages aren’t installed in this feature’s folder" }), 15_000);
      await t.see(t.page.getByText(/npm install/).first());
      if (await t.page.getByRole("heading", { name: /`jest` isn’t installed/ }).isVisible()) throw new Error("a second card blames jest");
    });
    await t.step("Install dependencies runs npm in the feature folder, then the checks again", async () => {
      await t.tap(t.page.getByRole("button", { name: "Install dependencies" }));
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).checks?.ok === true, { timeout: 30_000, what: "the checks to pass after the install" });
      const folder = (await t.rpc("feature.get", { repo: t.repo, id: f.id })).last_run.worktree;
      if (!existsSync(join(folder, "node_modules"))) throw new Error("node_modules isn't in the feature folder");
      if (!readFileSync(join(t.fakeDir, "npm-calls.txt"), "utf8").includes("install")) throw new Error("npm install never ran");
      await t.see(t.page.getByText("Passed", { exact: true }).first(), 10_000);
    });
    await t.step("In Korean, dark", async () => {
      await t.rpc("checks.run", { repo: t.repo, id: f.id, command: "exit 3" });
      await t.lang("ko");
      await t.theme("dark");
      await t.tap(t.page.getByRole("tab", { name: /점검/ }));
      await t.see(t.page.getByText("실패", { exact: true }).first(), 15_000);
    });
  },
};
