import { existsSync, mkdirSync, symlinkSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { join } from "node:path";
import { FAKES } from "../lib/paths.mjs";

const SPEC = "Add a coupon to the cart total\nShoppers can apply a percentage coupon at checkout.\n\n## Done when\n- total() takes an optional coupon\n- count() still counts items";

const GOOD = `export function total(items, coupon = 0) {
  const sum = items.reduce((s, item) => s + item.price * item.qty, 0);
  return coupon ? Math.round(sum * (100 - coupon)) / 100 : sum;
}

export function count(items) {
  return items.reduce((n, item) => n + item.qty, 0);
}
`;

const BROKEN = `export function total(items, coupon = 0) {
  return items.length - coupon;
}

export function count(items) {
  return items.length;
}
`;

const LONG = `${GOOD}
export function couponLabel(coupon) {
  return coupon ? \`\${coupon}% off\` : "";
}

export function validCoupon(coupon) {
  return Number.isInteger(coupon) && coupon > 0 && coupon < 100;
}
`;

const RECOMMEND = 'All three changed src/cart.js. FEAT-2 keeps count() intact and its checks pass; FEAT-3 breaks both functions.\n\n```recommend\n{"pick": "FEAT-2", "reasons": ["Its checks pass", "Smallest change that meets the spec", "FEAT-3 breaks count()"]}\n```';

const ONE_AGENT = "Try two ways with only one agent installed";

/** For the one-agent journey: a PATH with the Claude Code stand-in and no Codex. */
export const env = ({ work, journey }) => {
  if (journey !== ONE_AGENT) return {};
  const bin = join(work, "claude-only-bin");
  mkdirSync(bin, { recursive: true });
  for (const [name, target] of [["claude", join(FAKES, "claude")], ["gh", join(FAKES, "gh")], ["node", null], ["git", null]]) {
    const to = target ?? execFileSync("/usr/bin/which", [name], { encoding: "utf8" }).trim();
    if (!existsSync(join(bin, name))) symlinkSync(to, join(bin, name));
  }
  return { PATH: `${bin}:/usr/bin:/bin:/usr/sbin:/sbin`, THREADLINE_TOOL_DIRS: "" };
};

async function attemptsOf(t, id) {
  return t.rpc("attempts.get", { repo: t.repo, id });
}

async function settled(t, id, n) {
  return t.until(
    async () => {
      const v = await attemptsOf(t, id);
      const g = v.groups[0];
      return g && g.attempts.length === n && g.attempts.every((a) => !["working", "waiting", "queued"].includes(a.state) && !(a.checks && a.checks.running)) ? g : null;
    },
    { timeout: 60_000, what: `${n} attempts to finish` },
  );
}

const panel = (t) => t.page.getByRole("region", { name: "Attempts" });
const card = (t, label) => panel(t).getByRole("article", { name: label });

export default {
  "Try several ways and keep the best": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("A feature with an approved spec, nothing built yet", async () => {
      f = await t.feature(SPEC, { build: false });
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
    });
    t.scenario([
      { match: "Compare the attempts", edits: null, text: RECOMMEND, result: RECOMMEND },
      { agent: "claude", match: "attempt 1 of 3", mode: "edit", edits: { "src/cart.js": GOOD }, text: "total() takes a coupon now; count() is unchanged." },
      { agent: "codex", match: "attempt 2 of 3", mode: "edit", edits: { "src/cart.js": BROKEN }, text: "Rewrote the cart maths." },
      { agent: "claude", match: "attempt 3 of 3", mode: "edit", edits: { "src/cart.js": LONG }, text: "Added the coupon plus a label and a validator." },
    ]);
    await t.step("Try several ways: Claude Code, Codex and Claude Code again", async () => {
      await t.tap(t.page.getByRole("button", { name: "Try several ways" }).first());
      const dialog = t.page.getByRole("dialog", { name: "Try several ways" });
      await t.see(dialog.getByText("Each attempt does the same task in its own folder"));
      await t.tap(dialog.getByRole("button", { name: "Add attempt" }));
      await dialog.getByRole("combobox", { name: "Attempt 1 · Agent" }).selectOption("claude_code");
      await dialog.getByRole("combobox", { name: "Attempt 2 · Agent" }).selectOption("codex");
      await dialog.getByRole("combobox", { name: "Attempt 3 · Agent" }).selectOption("claude_code");
      await t.tap(dialog.getByRole("button", { name: "Start 3 attempts" }));
      await t.see(panel(t));
    });
    let group;
    await t.step("Three attempts side by side with their changes and checks", async () => {
      group = await settled(t, f.id, 3);
      if (group.attempts.map((a) => a.agent).join() !== "claude_code,codex,claude_code") throw new Error(`agents: ${group.attempts.map((a) => a.agent)}`);
      const checks = group.attempts.map((a) => a.checks?.ok);
      if (checks.join() !== "true,false,true") throw new Error(`checks: ${JSON.stringify(checks)}`);
      await t.see(card(t, "Codex · FEAT-3").getByText("Failed"));
      await t.see(card(t, "Claude Code · FEAT-2").getByText("Passed"));
      await t.see(card(t, "Claude Code · FEAT-4").getByText(/1 file · \+\d+ −\d+/));
      const folders = new Set(group.attempts.map((a) => a.folder));
      if (folders.size !== 3) throw new Error("each attempt has its own folder");
    });
    await t.step("Open one attempt's diff", async () => {
      await t.tap(card(t, "Codex · FEAT-3").getByRole("button", { name: "Diff" }));
      const diff = t.page.getByRole("region", { name: "FEAT-3 · Codex" });
      await t.see(diff.getByText("+  return items.length - coupon;"));
    });
    await t.step("Ask an agent to compare them", async () => {
      await t.tap(panel(t).getByRole("button", { name: "Compare with an agent" }));
      await t.see(panel(t).getByText(/recommends FEAT-2/), 30_000);
      await t.see(panel(t).getByText("Its checks pass", { exact: true }));
      await t.see(card(t, "Claude Code · FEAT-2").getByText("Recommended"));
      const call = t.calls("claude").find((c) => c.prompt.includes("Compare the attempts"));
      if (!call?.prompt.includes("```diff")) throw new Error("the comparing agent gets each diff");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(panel(t).getByText(/recommends FEAT-2/));
      await t.tap(card(t, "Codex · FEAT-3").getByRole("button", { name: "Diff" }));
      await t.see(t.page.getByRole("region", { name: "FEAT-3 · Codex" }).getByText("+  return items.length - coupon;"));
    });
    await t.step("Keep the recommended one, keep one other folder", async () => {
      await t.theme("light");
      await t.tap(card(t, "Claude Code · FEAT-2").getByRole("button", { name: "Keep this" }));
      const dialog = t.page.getByRole("dialog", { name: /Keep FEAT-2/ });
      await dialog.getByRole("checkbox", { name: /FEAT-4/ }).check();
      await t.tap(dialog.getByRole("button", { name: "Keep FEAT-2" }));
      await t.until(async () => (await attemptsOf(t, f.id)).groups[0]?.winner === "FEAT-2", { what: "FEAT-2 to win" });
    });
    await t.step("The feature has the winner's changes; the other folders are cleaned up", async () => {
      const lead = await t.idle(f.id);
      if (!lead.files.some((c) => c.path === "src/cart.js")) throw new Error(`lead files: ${lead.files.map((c) => c.path)}`);
      if (lead.last_run.agent !== "claude_code") throw new Error(`lead agent ${lead.last_run.agent}`);
      await t.see(t.page.getByRole("tablist", { name: "Progress, changes or commit" }));
      const folder = (id) => group.attempts.find((a) => a.id === id).folder;
      await t.until(() => !existsSync(folder("FEAT-3")) && !existsSync(folder("FEAT-2")), { what: "the losers' folders to go" });
      if (!existsSync(folder("FEAT-4"))) throw new Error("FEAT-4's folder was kept");
      await t.tap(t.page.getByRole("tab", { name: /^Changes/ }));
      await t.see(t.page.getByText("src/cart.js").first());
    });
  },

  "Try two ways on a sparse repository and drop them": async (t) => {
    await t.open(t.fixture("pocket"));
    let f;
    await t.step("An approved feature in the sparse Expo app", async () => {
      f = await t.feature("Show the balance on the home tab\nThe home tab shows the account balance.", { build: false });
      await t.goFeature(f.id);
    });
    await t.step("Workers → Try several ways with the defaults", async () => {
      await t.tap(t.page.getByRole("button", { name: /^Workers/ }));
      await t.tap(t.page.getByRole("button", { name: "Try several ways" }));
      const dialog = t.page.getByRole("dialog", { name: "Try several ways" });
      await dialog.getByRole("textbox", { name: "Task" }).fill("Show the balance on the home tab");
      await t.tap(dialog.getByRole("button", { name: "Start 2 attempts" }));
    });
    await t.step("Both attempts finish, each with its own file", async () => {
      const g = await settled(t, f.id, 2);
      if (g.attempts.map((a) => a.agent).join() !== "claude_code,codex") throw new Error(`agents: ${g.attempts.map((a) => a.agent)}`);
      if (!g.attempts.every((a) => a.files.length === 1)) throw new Error("each wrote its file");
      await t.see(card(t, "Codex · FEAT-3").getByText("Done", { exact: true }));
      await t.see(panel(t).getByText("Show the balance on the home tab"));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(card(t, "Claude Code · FEAT-2"));
    });
    await t.step("Drop all; nothing comes into the feature", async () => {
      await t.tap(panel(t).getByRole("button", { name: "Drop all" }));
      await t.tap(t.page.getByRole("dialog", { name: "Drop all attempts?" }).getByRole("button", { name: "Drop attempts" }));
      await t.until(async () => (await attemptsOf(t, f.id)).groups[0]?.closed, { what: "the attempts to close" });
      await t.see(t.page.getByText("Dropped the attempts").first());
      await t.tap(t.page.getByRole("button", { name: /^Workers/ }));
      await t.see(t.page.getByRole("region", { name: "Earlier attempts" }).getByText("Dropped all 2"));
      const lead = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      if (lead.last_run) throw new Error("nothing was built in the feature");
    });
  },

  [ONE_AGENT]: async (t) => {
    await t.open(t.fixture("pocket"));
    let f;
    await t.step("Only Claude Code is on this Mac", async () => {
      f = await t.feature("Show the balance on the home tab", { build: false });
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
    });
    await t.step("The dialog offers to set up another agent", async () => {
      await t.tap(t.page.getByRole("button", { name: "Try several ways" }).first());
      const dialog = t.page.getByRole("dialog", { name: "Try several ways" });
      await t.see(dialog.getByText("Only Claude Code is installed"));
      await t.see(dialog.getByRole("button", { name: "Set up agents" }));
    });
    await t.step("Start Claude Code twice", async () => {
      await t.tap(t.page.getByRole("dialog", { name: "Try several ways" }).getByRole("button", { name: "Start 2 attempts" }));
      const g = await settled(t, f.id, 2);
      if (g.attempts.some((a) => a.agent !== "claude_code")) throw new Error("both on Claude Code");
    });
  },
};
