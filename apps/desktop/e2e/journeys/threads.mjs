import { execFile, execFileSync, spawn } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { agentHomes, fireHook, outsideHistory, savedSession } from "../lib/outside.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "..");
const BIN = process.env.THREADLINE_CLI_BIN ?? join(process.env.CARGO_TARGET_DIR ?? join(ROOT, "target"), "debug", "threadline");

const git = (cwd, ...args) => execFileSync("git", args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
const main = (t) => t.page.locator("main");
const SESSION = "5e55105e-0000-4000-8000-00000000c0de";

const clean = (repo) => {
  const status = git(repo, "status", "--porcelain");
  if (status) throw new Error(`git status isn't clean:\n${status}`);
};

function tl(t, ...args) {
  return new Promise((resolve, reject) => {
    const env = { ...process.env, THREADLINE_SOCKET: t.client.sock };
    for (const k of ["THREADLINE_FEATURE", "THREADLINE_REPO", "THREADLINE_PANE"]) delete env[k];
    execFile(BIN, args, { cwd: t.repo, env, timeout: 60_000 }, (err, stdout, stderr) => (err ? reject(new Error(`threadline ${args.join(" ")}: ${stderr || stdout || err.message}`.slice(0, 600))) : resolve(stdout)));
  });
}

/** Calls tools of `threadline mcp` the way an MCP client does: newline-delimited JSON-RPC over stdio. */
async function mcpTools(t, calls) {
  const env = { ...process.env, THREADLINE_SOCKET: t.client.sock };
  for (const k of ["THREADLINE_FEATURE", "THREADLINE_REPO", "THREADLINE_PANE"]) delete env[k];
  const child = spawn(BIN, ["mcp"], { env, cwd: t.repo, stdio: ["pipe", "pipe", "pipe"] });
  const waiting = new Map();
  let buf = "";
  child.stdout.on("data", (d) => {
    buf += d;
    for (let i = buf.indexOf("\n"); i >= 0; i = buf.indexOf("\n")) {
      const msg = JSON.parse(buf.slice(0, i));
      buf = buf.slice(i + 1);
      waiting.get(msg.id)?.(msg);
    }
  });
  let next = 1;
  const request = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = next++;
      const timer = setTimeout(() => reject(new Error(`no answer to ${method}`)), 30_000);
      waiting.set(id, (m) => (clearTimeout(timer), m.error ? reject(new Error(`${method}: ${m.error.message}`)) : resolve(m.result)));
      child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n");
    });
  try {
    await request("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "e2e", version: "1" } });
    child.stdin.write(JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }) + "\n");
    const out = [];
    for (const [name, args] of calls) {
      const r = await request("tools/call", { name, arguments: args });
      if (r.isError) throw new Error(`${name}: ${r.content?.[0]?.text}`);
      out.push(r);
    }
    return out;
  } finally {
    child.stdin.end();
  }
}

/** Waits until collecting has read history, pull requests and saved sessions. */
async function collected(t) {
  return t.until(async () => {
    const v = await t.rpc("capture.get", { repo: t.repo });
    return !v.collecting && v.collected_ms ? v : null;
  }, { timeout: 30_000, what: "history, pull requests and saved sessions to be read" });
}

const allWork = (t) => t.tap(t.page.locator("aside").getByRole("button", { name: /^All work/ }));

export default {
  "Collect work done outside Threadline": async (t) => {
    let worktree;
    let dataDir;
    const row = (name) => main(t).getByRole("button", { name: new RegExp(`Open collected work ${name}`) });
    await t.step("A backend whose work happened in other terminals", async () => {
      const repo = t.fixture("api");
      worktree = outsideHistory(t, repo);
      agentHomes(t);
      await t.open(repo);
      await t.rpc("record.set", { repo: t.repo, mode: "private", committed: "keep" });
      savedSession(t, t.repo);
      await allWork(t);
      await t.see("Collect work done outside Threadline");
      if ((await t.rpc("threads.list", { repo: t.repo })).length) throw new Error("something was collected before it was turned on");
    });
    await t.step("Settings says what is stored before anything is collected", async () => {
      await t.tap(main(t).getByRole("button", { name: "Set up" }));
      const section = main(t).getByRole("region", { name: /Work outside Threadline/ });
      await section.scrollIntoViewIfNeeded();
      await t.see(section.getByText(/Off\. Nothing is collected for this repository/));
      await t.see(section.getByText(/what you typed \(in full\)/));
      await t.see(section.getByText(/stays on this Mac/));
      if (existsSync(join(t.home, ".claude", "settings.json"))) throw new Error("hooks were installed before anyone agreed");
    });
    await t.step("Turn collecting on for this repository", async () => {
      const section = main(t).getByRole("region", { name: /Work outside Threadline/ });
      await t.tap(section.getByRole("switch", { name: "Collect work done outside Threadline" }));
      const view = await collected(t);
      dataDir = dirname(dirname(view.stored.dir));
      await t.see(section.getByText(/9 commits · 4 pull requests · 1 saved session ·/), 15_000);
      await t.see(section.getByText("Claude Code sessions in any terminal"));
      if ((await section.getByText("Reporting", { exact: true }).count()) !== 2) throw new Error("both agents should be reporting");
      const hooks = readFileSync(join(t.home, ".claude", "settings.json"), "utf8");
      if (!hooks.includes("agent-hook claude_code") || !hooks.includes(":-/")) throw new Error(`the hook can't run outside Threadline's terminals:\n${hooks}`);
      await section.scrollIntoViewIfNeeded();
    });
    await t.step("All work lists the collected threads under the repository", async () => {
      await allWork(t);
      await t.see(row("ENG-41"));
      const text = await row("ENG-41").innerText();
      for (const part of ["ENG-41", "Bulk export of orders", "3 PRs", "4 commits", "1 session", "In review", "#14"]) if (!text.includes(part)) throw new Error(`the ENG-41 row lacks "${part}": ${text}`);
      await t.see(row("ENG-52"));
      if (!(await row("ENG-52").innerText()).includes("Merged")) throw new Error("ENG-52 landed");
      await t.see(main(t).getByRole("group", { name: "Collected" }).getByText("Collected"));
    });
    await t.step("Filter to collected work and find an issue", async () => {
      await t.tap(main(t).getByRole("tab", { name: "Collected", exact: true }));
      await main(t).getByLabel("Find work").fill("eng-52");
      await t.see(row("ENG-52"));
      if (await row("ENG-41").count()) throw new Error("ENG-41 doesn't match eng-52");
      await main(t).getByLabel("Find work").fill("#12");
      await t.see(row("ENG-41"));
      await main(t).getByLabel("Find work").fill("");
      await t.tap(main(t).getByRole("tab", { name: "In review" }));
      await t.see(row("ENG-41"));
      if (await row("ENG-52").count()) throw new Error("ENG-52 isn't in review");
      await t.tap(main(t).getByRole("tab", { name: /^All/ }).first());
      await t.tap(main(t).getByRole("tab", { name: "Everything" }));
    });
    await t.step("A Claude Code session in a worktree elsewhere shows as working", async () => {
      fireHook(t, dataDir, "claude_code", worktree, "UserPromptSubmit", { session_id: SESSION, prompt: "Retry failed exports with a backoff\n\nThree tries, then give up and report which rows failed." });
      fireHook(t, dataDir, "claude_code", worktree, "PostToolUse", { session_id: SESSION, tool_name: "Edit", tool_input: { file_path: join(worktree, "app/orders/retry.py") } });
      await t.see(row("ENG-41").getByText("Claude Code working"), 30_000);
      await t.see(t.page.locator("aside").getByText("1 working outside Threadline"));
      clean(t.repo);
    });
    await t.step("It asks for permission: waiting on you, in All work and the Brief", async () => {
      fireHook(t, dataDir, "claude_code", worktree, "Notification", { session_id: SESSION, message: "Claude needs your permission to use Bash", notification_type: "permission_prompt" });
      await t.see(row("ENG-41").getByText("Waiting on you"), 30_000);
      await t.see(row("ENG-41").getByText("Claude needs your permission to use Bash"));
      await t.tap(main(t).getByRole("tab", { name: "Needs me" }));
      await t.see(row("ENG-41"));
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^Brief/ }));
      const group = main(t).getByRole("region", { name: "Running outside Threadline" });
      await t.see(group.getByText("Retry failed exports with a backoff"));
      await t.see(group.getByText("Waiting for you"));
    });
    await t.step("Open the thread: pull requests, sessions, changed folders and timeline", async () => {
      await t.tap(main(t).getByRole("region", { name: "Running outside Threadline" }).getByRole("button", { name: "Open", exact: true }));
      await t.see(main(t).getByRole("heading", { name: "Bulk export of orders" }));
      const prs = main(t).getByRole("region", { name: "Pull requests" });
      for (const part of ["#11", "#12", "#14", "Retry failed exports", "Merged", "Open"]) await t.see(prs.getByText(part, { exact: part.startsWith("#") || part === "Open" }).first());
      const sessions = main(t).getByRole("region", { name: "Agent sessions" });
      await t.see(sessions.getByText("Retry failed exports with a backoff"));
      await t.see(sessions.getByText("Add a bulk export of orders as CSV"));
      await t.see(sessions.getByText("From saved session"));
      await t.see(main(t).getByRole("region", { name: "Where it changed" }).getByText("app/orders"));
      await t.see(main(t).getByRole("region", { name: "Timeline" }).getByText("Pull request merged").first());
    });
    await t.step("What was asked is kept in full", async () => {
      const sessions = main(t).getByRole("region", { name: "Agent sessions" });
      await t.tap(sessions.getByRole("button", { name: /Show what was asked: Retry failed exports/ }));
      await t.tap(sessions.getByRole("button", { name: /Retry failed exports with a backoff/ }).last());
      await t.see(sessions.getByText(/Three tries, then give up and report which rows failed/));
      await t.see(sessions.getByText(worktree).first());
    });
    await t.step("The session ends; the thread is back in review", async () => {
      fireHook(t, dataDir, "claude_code", worktree, "Stop", { session_id: SESSION });
      fireHook(t, dataDir, "claude_code", worktree, "SessionEnd", { session_id: SESSION, reason: "exit" });
      await t.until(async () => (await t.rpc("capture.live")).length === 0, { what: "no live session" });
      const thread = (await t.rpc("threads.find", { repo: t.repo, query: "ENG-41" }))[0];
      if (thread.state !== "in_review" || thread.sessions.length !== 2) throw new Error(JSON.stringify(thread).slice(0, 400));
      clean(t.repo);
    });
    await t.step("The thread in dark", async () => {
      await t.theme("dark");
      await t.see(main(t).getByRole("heading", { name: "Bulk export of orders" }));
      await t.see(main(t).getByRole("region", { name: "Pull requests" }).getByText("#14", { exact: true }));
    });
    await t.step("All work in dark", async () => {
      await allWork(t);
      await t.see(row("ENG-41"));
    });
    await t.step("Make it a feature: spec, design and build apply, and the history stays", async () => {
      await t.tap(row("ENG-41"));
      await t.tap(t.page.getByRole("button", { name: "Make it a feature" }));
      await t.see(t.page.getByRole("tab", { name: /Spec/ }).first(), 15_000);
      const features = await t.rpc("features.list", { repo: t.repo });
      const f = features.find((x) => x.adopted_thread === "issue:ENG-41");
      if (!f || !f.title.startsWith("ENG-41 Bulk export of orders") || f.branch_from !== "mina/eng-41-retry") throw new Error(JSON.stringify(features.map((x) => [x.id, x.title, x.branch_from, x.adopted_thread])));
      if (!f.spec.includes("#14 Retry failed exports (open)")) throw new Error(f.spec);
      await t.tap(t.page.getByRole("button", { name: "More", exact: true }));
      await t.tap(t.page.getByRole("menuitem", { name: "Collected history" }));
      await t.see(t.page.getByRole("button", { name: `Open ${f.id}` }));
      await t.see(main(t).getByRole("region", { name: "Pull requests" }).getByText("#11", { exact: true }));
      await allWork(t);
      await t.see(main(t).getByRole("button", { name: new RegExp(`Open ${f.id} in`) }));
      await t.until(async () => (await row("ENG-41").count()) === 0, { what: "the adopted thread to show as its feature only" });
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.see(main(t).getByRole("group", { name: "수집됨" }));
    });
  },
  "Collect a Codex session and find threads from the command line": async (t) => {
    let dataDir;
    await t.step("Collecting is on for a backend with history", async () => {
      const repo = t.fixture("api");
      outsideHistory(t, repo);
      agentHomes(t);
      await t.open(repo);
      savedSession(t, t.repo);
      await t.rpc("capture.set", { repo: t.repo, settings: { on: true, issue_pattern: "[A-Z][A-Z0-9]+-\\d+", backfill_days: 30 } });
      const view = await collected(t);
      if (view.stored.sessions !== 1 || view.transcripts !== 1) throw new Error(`the saved session wasn't read: ${JSON.stringify(view)}`);
      dataDir = dirname(dirname(view.stored.dir));
    });
    await t.step("A Codex prompt on main, with no session id of its own", async () => {
      fireHook(t, dataDir, "codex", t.repo, "UserPromptSubmit", { prompt: "why does the ruff bump change import order?" });
      const live = await t.until(async () => (await t.rpc("capture.live"))[0], { what: "the Codex session" });
      if (live.agent !== "codex" || live.thread !== "branch:main" || live.state !== "working") throw new Error(JSON.stringify(live));
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^All work/ }));
      await t.see(main(t).getByRole("button", { name: /Open collected work Straight on main/ }).getByText("Codex working"), 30_000);
    });
    await t.step("A session in a repository nobody agreed to collect is ignored", async () => {
      const other = t.fixture("pocket");
      fireHook(t, dataDir, "claude_code", other, "UserPromptSubmit", { session_id: "elsewhere", prompt: "add a savings goal" });
      fireHook(t, dataDir, "claude_code", join(t.repo, ".threadline", "worktrees", "FEAT-9"), "UserPromptSubmit", { session_id: "native", prompt: "this is a Threadline feature folder" });
      await new Promise((r) => setTimeout(r, 400));
      const live = await t.rpc("capture.live");
      if (live.length !== 1) throw new Error(JSON.stringify(live));
    });
    await t.step("A hook call the background service can't hear is kept and read when it is back", async () => {
      const nobody = join(t.work, "nobody-home");
      fireHook(t, nobody, "claude_code", t.repo, "UserPromptSubmit", { session_id: "x", prompt: "nobody collects here" });
      if (existsSync(nobody)) throw new Error("the hook must not start the service or leave files where nothing is collected");
      const spool = join(dataDir, "capture", "spool.jsonl");
      fireHook(t, dataDir, "claude_code", t.repo, "UserPromptSubmit", { session_id: "while-away", prompt: "ENG-52 check the rounding again" }, { THREADLINE_SOCKET: join(t.work, "no-such.sock") });
      if (!existsSync(spool) || readFileSync(spool, "utf8").trim().split("\n").length !== 1) throw new Error("the call wasn't kept");
      const live = await t.until(async () => (await t.rpc("capture.live")).find((l) => l.session === "while-away"), { what: "the kept call to be read" });
      if (live.thread !== "issue:ENG-52" || existsSync(spool)) throw new Error(JSON.stringify(live));
    });
    await t.step("threadline threads lists, finds and shows them", async () => {
      const list = JSON.parse(await tl(t, "threads", "--json")).result;
      if (!list.some((x) => x.id === "issue:ENG-41") || !list.some((x) => x.id === "issue:ENG-52")) throw new Error(list.map((x) => x.id).join(", "));
      const byUrl = JSON.parse(await tl(t, "threads", "find", "https://github.com/acme/orders-api/pull/12", "--json")).result;
      if (byUrl.length !== 1 || byUrl[0].issue_key !== "ENG-41") throw new Error(JSON.stringify(byUrl.map((x) => x.id)));
      const text = await tl(t, "threads", "find", "eng-52");
      if (!text.includes("ENG-52") || !text.includes("1 PR")) throw new Error(text);
      const shown = await tl(t, "threads", "show", "ENG-41");
      for (const part of ["#11 Bulk export of orders (merged)", "#14 Retry failed exports (open)", "Changed: app/orders", "retry a failed export"]) if (!shown.includes(part)) throw new Error(`threads show lacks "${part}":\n${shown}`);
    });
    await t.step("An MCP client finds the same threads", async () => {
      const [found, one] = await mcpTools(t, [
        ["work_threads", { find: "ENG-41" }],
        ["work_thread", { thread: "#12" }],
      ]);
      const text = found.content?.[0]?.text ?? "";
      if (!text.includes("ENG-41") || !text.includes("3 PRs")) throw new Error(`work_threads: ${JSON.stringify(found).slice(0, 500)}`);
      const shown = one.content?.[0]?.text ?? "";
      if (!shown.includes("#14 Retry failed exports (open)") || !shown.includes("Changed: app/orders")) throw new Error(`work_thread: ${shown}`);
    });
    await t.step("Delete what was collected: the sessions go, the choice stays", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: "Settings", exact: true }));
      const section = main(t).getByRole("region", { name: /Work outside Threadline/ });
      await section.scrollIntoViewIfNeeded();
      await t.see(section.getByText(/3 sessions · 4 prompts/));
      await t.tap(section.getByRole("button", { name: "Delete what was collected" }));
      await t.see(t.page.getByRole("dialog").getByText(/are deleted from this Mac/));
      await t.tap(t.page.getByRole("dialog").getByRole("button", { name: "Delete what was collected" }));
      await t.see(section.getByText("Nothing stored yet."));
      const view = await t.rpc("capture.get", { repo: t.repo });
      if (view.stored.sessions !== 0 || !view.settings.on) throw new Error(JSON.stringify(view));
      if ((await t.rpc("capture.live")).length) throw new Error("a deleted session still shows as live");
      await t.rpc("capture.collect", { repo: t.repo });
      const again = await collected(t);
      if (again.stored.sessions !== 0 || again.commits !== 9) throw new Error(`reading again brought deleted sessions back, or lost the history: ${JSON.stringify(again)}`);
    });
  },
  "Collected work on a repository with only commits": async (t) => {
    await t.step("A sparse app: no remote, no pull requests, no agent sessions", async () => {
      await t.open(t.fixture("pocket", { commits: [{ message: "Tighten the budget rounding", files: { "mobile/src/budget.ts": "export const round = (n: number) => Math.round(n * 100) / 100;\n" } }] }));
      await t.rpc("record.set", { repo: t.repo, mode: "private", committed: "keep" });
      await t.rpc("capture.set", { repo: t.repo, settings: { on: true, issue_pattern: "[A-Z][A-Z0-9]+-\\d+", backfill_days: 30 } });
      const view = await collected(t);
      if (view.commits !== 2 || view.prs !== 0 || !/no origin remote/.test(view.pr_note ?? "")) throw new Error(JSON.stringify(view));
    });
    await t.step("All work shows the branch as one collected thread", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^All work/ }));
      const row = main(t).getByRole("button", { name: /Open collected work/ });
      await t.see(row);
      if (!(await row.innerText()).includes("2 commits")) throw new Error(await row.innerText());
    });
    await t.step("Its page has commits and changed folders, and no empty sections", async () => {
      await t.tap(main(t).getByRole("button", { name: /Open collected work/ }));
      await t.see(main(t).getByRole("region", { name: "Commits" }).getByText("Tighten the budget rounding"));
      await t.see(main(t).getByRole("region", { name: "Where it changed" }).getByText("mobile/src"));
      for (const name of ["Pull requests", "Agent sessions"]) if (await main(t).getByRole("region", { name }).count()) throw new Error(`an empty ${name} section shows`);
      clean(t.repo);
    });
    await t.step("Settings says pull requests come from merge commits here", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: "Settings", exact: true }));
      const section = main(t).getByRole("region", { name: /Work outside Threadline/ });
      await section.scrollIntoViewIfNeeded();
      await t.see(section.getByText(/no origin remote, so pull requests come from merge commits/));
    });
    await t.step("An issue pattern that isn't a regular expression is refused", async () => {
      const section = main(t).getByRole("region", { name: /Work outside Threadline/ });
      const field = section.getByLabel("Issue key pattern");
      await field.fill("([A-Z");
      await field.press("Enter");
      await t.see(section.getByText(/isn't a regular expression/));
      if ((await t.rpc("capture.get", { repo: t.repo })).settings.issue_pattern !== "[A-Z][A-Z0-9]+-\\d+") throw new Error("a broken pattern was saved");
      await field.fill("#\\d+");
      await field.press("Enter");
      await t.until(async () => (await t.rpc("capture.get", { repo: t.repo })).settings.issue_pattern === "#\\d+", { what: "the new pattern to be saved" });
    });
  },
};
