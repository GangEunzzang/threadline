import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const SPEC = "Show the cart count in the header\nCustomers see how many items are in the cart.\n\n## Done when\n- The header shows the count";

function panes(node, out = []) {
  if (Array.isArray(node)) node.forEach((n) => panes(n, out));
  else if (node && typeof node === "object") {
    if (typeof node.id === "string" && node.kind !== undefined) out.push(node);
    Object.values(node).forEach((v) => panes(v, out));
  }
  return out;
}

async function shellPanes(t, id) {
  const layout = await t.rpc("term.layout", { repo: t.repo, id });
  return panes(layout).filter((p) => JSON.stringify(p.kind).includes("shell"));
}

async function typeInTerminal(t, text) {
  await t.page.locator(".xterm").last().click();
  await t.page.keyboard.type(text);
  await t.page.keyboard.press("Enter");
}

async function startShell(t) {
  const newShell = t.page.getByRole("button", { name: "New terminal", exact: true });
  await newShell.or(t.page.locator(".xterm")).first().waitFor();
  if (await newShell.count()) await t.tap(newShell.first());
}

async function openTerminal(t) {
  await t.open(t.fixture());
  const f = await t.feature(SPEC);
  await t.goFeature(f.id);
  await t.tap(t.page.getByRole("button", { name: "Terminal", exact: true }));
  return f;
}


const OTHER_TOOL = { model: "opus", hooks: { Stop: [{ hooks: [{ type: "command", command: "echo another-tool-hook >/dev/null" }] }] } };

/** Stands in for an agent CLI: runs the hooks in the Claude Code settings file with the payload each event sends. */
const STUB_AGENT = `import { readFileSync } from "node:fs";
import { execSync } from "node:child_process";
import { join } from "node:path";
const PAYLOADS = {
  UserPromptSubmit: { prompt: "Add a dark mode toggle to settings" },
  Notification: { message: "Claude needs your permission to use Bash", notification_type: "permission_prompt" },
  PostToolUse: { tool_name: "Bash", tool_input: { command: "ls" } },
  Stop: {},
};
const dir = process.env.CLAUDE_CONFIG_DIR ?? join(process.env.HOME, ".claude");
const settings = JSON.parse(readFileSync(join(dir, "settings.json"), "utf8"));
for (const event of process.argv.slice(2)) {
  const payload = JSON.stringify({ session_id: "stub", cwd: process.cwd(), hook_event_name: event, ...PAYLOADS[event] });
  for (const group of settings.hooks?.[event] ?? []) for (const hook of group.hooks ?? []) execSync(hook.command, { input: payload, shell: "/bin/sh", stdio: ["pipe", "inherit", "inherit"] });
}
console.log("stub-agent " + process.argv.slice(2).join(" ") + " ok");
`;

async function agentState(t, f) {
  const list = await t.rpc("term_agents.list");
  return list.find((s) => s.feature === f.id)?.state ?? null;
}

export default {
  "Run a command in the feature folder": async (t) => {
    let f;
    await t.step("Open Terminal on a built feature", async () => {
      f = await openTerminal(t);
      await t.see(t.page.getByText(/Runs in the .* folder\./));
    });
    await t.step("Start a shell", async () => {
      await startShell(t);
      await t.see(t.page.locator(".xterm").last());
      await t.until(async () => (await shellPanes(t, f.id)).length > 0, { what: "a shell pane" });
    });
    await t.step("Type echo hello", async () => {
      const [first] = await shellPanes(t, f.id);
      await t.until(async () => /[%$#>] *$/m.test((await t.rpc("term.read", { repo: t.repo, pane: first.id })).text.trimEnd() + " "), { what: "the shell prompt" });
      await typeInTerminal(t, "echo hello-from-e2e; pwd");
      const [pane] = await shellPanes(t, f.id);
      const out = await t.until(async () => {
        const r = await t.rpc("term.read", { repo: t.repo, pane: pane.id });
        return /hello-from-e2e\s*\n/.test(r.text) ? r.text : null;
      }, { what: "the echo in term.read" });
      if (!out.includes("/.threadline/worktrees/FEAT-1")) throw new Error(`pwd isn't the feature folder:\n${out.slice(-300)}`);
      await t.see(t.page.locator(".xterm-rows").getByText("hello-from-e2e").last());
    });
  },
  "See what an agent in the terminal is doing": async (t) => {
    const claudeDir = join(t.home, ".claude");
    const settingsFile = join(claudeDir, "settings.json");
    const stub = join(t.work, "stub-agent.mjs");
    let f;
    await t.step("Open Terminal with Claude Code set up and another tool's hook", async () => {
      mkdirSync(claudeDir, { recursive: true });
      writeFileSync(settingsFile, JSON.stringify(OTHER_TOOL, null, 2) + "\n");
      writeFileSync(stub, STUB_AGENT);
      await t.open(t.fixture("pocket"));
      f = await t.feature(SPEC);
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("button", { name: "Terminal", exact: true }));
      await t.see(t.page.getByText(/See when Claude Code in these terminals finish or need you/));
    });
    await t.step("Turn on the hooks", async () => {
      await t.tap(t.page.getByRole("button", { name: "Turn on", exact: true }));
      await t.until(async () => !(await t.page.getByText(/See when Claude Code/).isVisible()), { what: "the offer to go" });
      const saved = JSON.parse(readFileSync(settingsFile, "utf8"));
      if (saved.model !== "opus" || !JSON.stringify(saved.hooks.Stop).includes("another-tool-hook")) throw new Error(`another tool's settings were lost: ${JSON.stringify(saved)}`);
      if (!JSON.stringify(saved.hooks.UserPromptSubmit ?? "").includes("THREADLINE_AGENT_HOOK")) throw new Error("no Threadline hook in settings.json");
    });
    await t.step("Run an agent that asks for permission", async () => {
      await startShell(t);
      const [pane] = await t.until(async () => {
        const list = await shellPanes(t, f.id);
        return list.length > 0 ? list : null;
      }, { what: "a shell pane" });
      await t.until(async () => /[%$#>] *$/m.test((await t.rpc("term.read", { repo: t.repo, pane: pane.id })).text.trimEnd() + " "), { what: "the shell prompt" });
      await typeInTerminal(t, `node ${stub} UserPromptSubmit PostToolUse Notification`);
      await t.until(async () => (await agentState(t, f)) === "waiting", { what: "the agent to be waiting", timeout: 20_000 });
      await t.see(t.page.getByRole("tab").getByText("Waiting for you"));
      const list = await t.rpc("term_agents.list");
      if (list[0]?.title !== "Add a dark mode toggle to settings") throw new Error(`the last prompt wasn't kept: ${JSON.stringify(list[0])}`);
    });
    await t.step("All work and the sidebar show it waiting", async () => {
      await t.tap(t.page.getByRole("button", { name: /^All work/ }).first());
      await t.see(t.page.getByText("Claude needs your permission to use Bash"));
      await t.see(t.page.getByRole("button", { name: /1 waiting in terminals/ }));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(t.page.getByText("Claude needs your permission to use Bash"));
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("button", { name: "Terminal", exact: true }));
      await t.see(t.page.getByRole("tab").getByText("Waiting for you"));
    });
    await t.step("It finishes", async () => {
      await typeInTerminal(t, `node ${stub} PostToolUse Stop`);
      await t.until(async () => (await agentState(t, f)) === "done", { what: "the agent to be done", timeout: 20_000 });
      await t.see(t.page.getByRole("tab").getByText("Done"));
      await t.theme("light");
      await t.tap(t.page.getByRole("button", { name: "Terminal", exact: true }));
      await t.see(t.page.getByRole("tab").getByText("Done"));
    });
    await t.step("Remove the hooks in Settings", async () => {
      await t.nav("Settings");
      const section = t.page.getByRole("region", { name: "Agent hooks" });
      await section.scrollIntoViewIfNeeded();
      await t.see(section.getByText("On", { exact: true }).first());
      await t.tap(section.getByRole("button", { name: "Remove" }).first());
      await t.until(async () => !readFileSync(settingsFile, "utf8").includes("THREADLINE_AGENT_HOOK"), { what: "Threadline's hooks to go" });
      const left = JSON.parse(readFileSync(settingsFile, "utf8"));
      if (JSON.stringify(left) !== JSON.stringify(OTHER_TOOL)) throw new Error(`settings.json isn't back to how it was: ${JSON.stringify(left)}`);
      await t.see(section.getByRole("button", { name: "Turn on" }).first());
    });
  },
  "Split and add a tab": async (t) => {
    let f;
    await t.step("Open Terminal on a built feature", async () => {
      f = await openTerminal(t);
      await startShell(t);
      await t.until(async () => (await shellPanes(t, f.id)).length === 1, { what: "one shell" });
    });
    await t.step("Split right", async () => {
      await t.tap(t.page.getByRole("button", { name: "Split right" }).first());
      await t.until(async () => (await shellPanes(t, f.id)).length === 2, { what: "two shells" });
    });
    await t.step("New terminal tab", async () => {
      await t.tap(t.page.getByRole("button", { name: "New terminal tab" }).first());
      await t.until(async () => (await shellPanes(t, f.id)).length === 3, { what: "three shells" });
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("button", { name: "Terminal", exact: true }));
      await t.see(t.page.locator(".xterm").last());
    });
  },
};
