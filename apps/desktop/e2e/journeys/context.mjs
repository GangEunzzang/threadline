import { execFile, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { CLI } from "../lib/fleet.mjs";
import { fakeHome, homeOf, rulesRepo } from "../lib/rules.mjs";
import { collectWithHooks, hooksDialog } from "../lib/outside.mjs";

export { env } from "../lib/rules.mjs";

function tl(t, ...args) {
  return new Promise((resolve, reject) => {
    const env = { ...process.env, THREADLINE_SOCKET: t.client.sock, THREADLINE_REPO: t.repo };
    delete env.THREADLINE_FEATURE;
    execFile(CLI, args, { cwd: t.repo, env, timeout: 60_000 }, (err, stdout, stderr) => (err ? reject(new Error(`threadline ${args.join(" ")}: ${stderr || stdout || err.message}`.slice(0, 600))) : resolve(stdout)));
  });
}

/** One MCP tool call over `threadline mcp`. */
function mcpCall(t, name, args) {
  return new Promise((resolve, reject) => {
    const child = spawn(CLI, ["mcp"], { cwd: t.repo, env: { ...process.env, THREADLINE_SOCKET: t.client.sock, THREADLINE_REPO: t.repo }, stdio: ["pipe", "pipe", "pipe"] });
    const timer = setTimeout(() => (child.kill(), reject(new Error(`no answer to ${name}`))), 30_000);
    let buf = "";
    child.stdout.on("data", (d) => {
      buf += d;
      for (const line of buf.split("\n").slice(0, -1)) {
        const msg = JSON.parse(line);
        if (msg.id === 2) {
          clearTimeout(timer);
          child.kill();
          resolve(msg.result);
        }
      }
      buf = buf.slice(buf.lastIndexOf("\n") + 1);
    });
    child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id: 1, method: "initialize", params: { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "journey", version: "1" } } }) + "\n");
    child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id: 2, method: "tools/call", params: { name, arguments: args } }) + "\n");
  });
}

const hookOut = (command, input) =>
  new Promise((resolve) => {
    const child = execFile("/bin/sh", ["-c", command], { timeout: 20_000 }, (_err, stdout) => resolve(stdout));
    child.stdin.end(input);
  });

/** A sub-folder, a test that imports the area, and a personal file with a database host in it. */
const AREA_FILES = {
  "app/notification/templates/mail.py": "SUBJECT = \"Your parcel is on its way\"\n",
  "tests/notification/test_outbox.py": "from app.notification.outbox import Outbox\n\n\ndef test_put():\n    assert Outbox().put({})[\"state\"] == \"waiting\"\n",
  ".claude/CLAUDE.local.md": "# My local setup\n\n- Always connect to the reports database at db.internal.example:3306 before running the slow tests.\n- Use port 8010 for the local server.\n",
};

export default {
  "Brief an agent from the command line": async (t) => {
    fakeHome(homeOf(t.work, t.name));
    await t.open(rulesRepo(t, { files: AREA_FILES }), { name: "rules" });
    await t.step("threadline context for an area", async () => {
      const out = await tl(t, "context", "notification");
      for (const want of ["# Context: Notification (area)", "`.claude/skills/send-message/SKILL.md`", "Never call a provider from a request handler", "`docs/notification/usage.md` — Sending messages", "PAR-12 retry waiting messages", "applies everywhere"]) {
        if (!out.includes(want)) throw new Error(`missing "${want}" in:\n${out}`);
      }
      if (out.indexOf("send-message") > out.indexOf("applies everywhere")) throw new Error("the specific rule isn't first");
      if (out.includes("vault")) throw new Error("a folder nobody allowed is in the briefing");
    });
    await t.step("The team's rules lead, a personal file's connection details stay out", async () => {
      const out = await tl(t, "context", "notification");
      const [team, mine] = [out.indexOf("- `AGENTS.md`"), out.indexOf("- `.claude/CLAUDE.local.md`")];
      if (team < 0 || mine < team) throw new Error(`the personal file comes before the team's:\n${out}`);
      if (out.includes("db.internal.example") || !out.includes("Use port 8010 for the local server")) throw new Error(`the personal file's lines:\n${out}`);
    });
    await t.step("The area's layout and the docs its rules point to are in it", async () => {
      const out = await tl(t, "context", "notification");
      for (const want of ["## Structure\n- Sub-folders: `templates` (1)\n- Imported by: `main.py` (1)\n- Tests: `tests/notification` (1)", "`docs/conventions.md` — Conventions", "(`.claude/CLAUDE.md` points here)"]) {
        if (!out.includes(want)) throw new Error(`missing "${want}" in:\n${out}`);
      }
      const loud = JSON.parse(await tl(t, "context", "NOTIFICATION", "--json")).result;
      if (loud.target.kind !== "area" || loud.structure.length !== 3) throw new Error(JSON.stringify([loud.target, loud.structure]));
    });
    await t.step("An issue key, a path and a budget", async () => {
      const issue = JSON.parse(await tl(t, "context", "PAR-12", "--json")).result;
      if (issue.target.kind !== "issue" || issue.changes.length !== 1 || !issue.target.paths.includes("app/notification")) throw new Error(JSON.stringify(issue.target));
      const path = JSON.parse(await tl(t, "context", "app/orders", "--json")).result;
      if (path.target.kind !== "path" || path.target.area !== "Orders") throw new Error(JSON.stringify(path.target));
      const small = JSON.parse(await tl(t, "context", "notification", "--budget", "220", "--json")).result;
      if (!small.trimmed || small.tokens > 220) throw new Error(`budget not kept: ${small.tokens}`);
      const again = await tl(t, "context", "notification", "--budget", "220");
      if (again !== (await tl(t, "context", "notification", "--budget", "220"))) throw new Error("the same query gave different text");
    });
    await t.step("Open work and a failing check are in it", async () => {
      t.scenario([{ mode: "edit", edits: { "app/notification/outbox.py": "class Outbox:\n    pass\n" }, text: "Emptied the outbox." }]);
      const f = await t.feature("Retry failed sends");
      await t.rpc("checks.run", { repo: t.repo, id: f.id, command: "false" });
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).checks?.ok === false, { what: "the failing check" });
      const out = await tl(t, "context", "notification");
      if (!out.includes(`${f.id} Retry failed sends`) || !out.includes(`${f.id} checks — \`false\` failed`)) throw new Error(out);
    });
    await t.step("Work collected outside Threadline is in it", async () => {
      await collectWithHooks(t, { on: true, issue_pattern: "[A-Z][A-Z0-9]+-\\d+", backfill_days: 30 });
      await t.rpc("capture.collect", { repo: t.repo });
      const out = await t.until(async () => {
        const text = await tl(t, "context", "PAR-12");
        return text.includes("## Work threads") ? text : null;
      }, { what: "the collected thread in the briefing", timeout: 30_000 });
      const threads = out.slice(out.indexOf("## Work threads")).split("\n\n")[0];
      if (!/- PAR-12 .*1 commit/.test(threads)) throw new Error(threads);
    });
    await t.step("The same over MCP", async () => {
      const r = await mcpCall(t, "get_context", { query: "orders", budget: 600 });
      const text = r.content?.[0]?.text ?? "";
      if (!text.includes("# Context: Orders (area)") || r.structuredContent?.target?.kind !== "area") throw new Error(JSON.stringify(r).slice(0, 600));
    });
  },

  "Give agents context when a session starts": async (t) => {
    const home = homeOf(t.work, t.name);
    fakeHome(home);
    const settings = join(home, ".claude", "settings.json");
    const theirs = { model: "opus", hooks: { SessionStart: [{ hooks: [{ type: "command", command: "echo mine" }] }], Stop: [{ hooks: [{ type: "command", command: "echo stop" }] }] } };
    mkdirSync(join(home, ".claude"), { recursive: true });
    writeFileSync(settings, JSON.stringify(theirs, null, 2) + "\n");
    await t.open(rulesRepo(t), { name: "rules" });
    const toggle = () => t.page.getByRole("switch", { name: "Give agents this context when a session starts" });
    const ours = () => (JSON.parse(readFileSync(settings, "utf8")).hooks.SessionStart ?? []).flatMap((g) => g.hooks).filter((h) => h.command.includes(" context-hook "));
    await t.step("Off by default: nothing is installed", async () => {
      await t.see(toggle());
      if ((await toggle().getAttribute("aria-checked")) !== "false" || ours().length) throw new Error("the hook is there before anyone asked");
    });
    let command;
    await t.step("Turn it on", async () => {
      await t.tap(toggle());
      const dialog = hooksDialog(t);
      await t.see(dialog.getByText(/context-hook claude_code/));
      if (ours().length) throw new Error("the hook was written before anyone agreed");
      await t.tap(dialog.getByRole("button", { name: "Add hooks" }));
      await t.see(/Claude Code: a session-start hook in .*settings\.json/);
      await t.see(/Codex: not on this Mac/);
      const now = JSON.parse(readFileSync(settings, "utf8"));
      if (ours().length !== 1 || now.hooks.SessionStart.length !== 2 || now.hooks.SessionStart[0].hooks[0].command !== "echo mine" || now.hooks.Stop[0].hooks[0].command !== "echo stop" || now.model !== "opus") throw new Error(`other settings changed: ${JSON.stringify(now)}`);
      command = ours()[0].command;
    });
    await t.step("A session started in the repository gets a short pointer", async () => {
      const out = JSON.parse(await hookOut(command, JSON.stringify({ hook_event_name: "SessionStart", source: "startup", cwd: join(t.repo, "app", "orders") })));
      const text = out.hookSpecificOutput.additionalContext;
      if (out.hookSpecificOutput.hookEventName !== "SessionStart" || !text.includes("threadline context") || !text.includes("get_context") || !/\d+ rule files/.test(text)) throw new Error(text);
      if (text.length > 700 || text.includes("Never write commit messages")) throw new Error(`not a short pointer: ${text}`);
    });
    await t.step("A session anywhere else gets nothing", async () => {
      const out = await hookOut(command, JSON.stringify({ hook_event_name: "SessionStart", source: "startup", cwd: home }));
      if (out.trim()) throw new Error(`printed outside the repository: ${out}`);
    });
    await t.step("Turn it off: only Threadline's hook goes", async () => {
      await t.tap(toggle());
      await t.until(() => existsSync(settings) && ours().length === 0, { what: "the hook to be removed" });
      const now = JSON.parse(readFileSync(settings, "utf8"));
      if (JSON.stringify(now) !== JSON.stringify(theirs)) throw new Error(`left something behind: ${JSON.stringify(now)}`);
    });
  },
};
