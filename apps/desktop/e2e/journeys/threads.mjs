import { execFile, execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { lookAtChecks, lookAway, notifications, watchedPrs } from "../lib/checks.mjs";
import { agentHomes, agreeToHooks, collectWithHooks, fireHook, hooksDialog, outsideHistory, savedSession } from "../lib/outside.mjs";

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

/** Runs `threadline` and hands back how it ended instead of throwing on a non-zero exit. */
function tlExit(t, ...args) {
  return new Promise((resolve) => {
    const env = { ...process.env, THREADLINE_SOCKET: t.client.sock };
    for (const k of ["THREADLINE_FEATURE", "THREADLINE_REPO", "THREADLINE_PANE"]) delete env[k];
    execFile(BIN, args, { cwd: t.repo, env, timeout: 60_000 }, (err, stdout, stderr) => resolve({ code: err ? (err.code ?? 1) : 0, stdout, stderr }));
  });
}

const RETRY = { number: 14, title: "Retry failed exports", branch: "mina/eng-41-retry" };
const COLLECT = { on: true, issue_pattern: "[A-Z][A-Z0-9]+-\\d+", backfill_days: 30 };

/** The orders backend with its history collected and pull request #14 open. */
async function collectedBackend(t, prs) {
  const repo = t.fixture("api");
  outsideHistory(t, repo);
  watchedPrs(t, prs);
  agentHomes(t);
  await t.open(repo);
  await collectWithHooks(t, COLLECT);
  await collected(t);
  await lookAtChecks(t);
}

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
      await agreeToHooks(t);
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
      await collectWithHooks(t, { on: true, issue_pattern: "[A-Z][A-Z0-9]+-\\d+", backfill_days: 30 });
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
  "A failing pull request sends its log to the session": async (t) => {
    const row = () => main(t).getByRole("button", { name: /Open collected work ENG-41/ });
    const checks = () => main(t).getByRole("group", { name: "Checks on #14" });
    await t.step("A backend whose open pull request fails its remote checks", async () => {
      await collectedBackend(t, [{ ...RETRY, state: "failed" }]);
      const view = await t.rpc("ci.list", { repo: t.repo });
      const pr = view.prs[0];
      if (view.prs.length !== 1 || pr.state !== "failed" || pr.checks.find((c) => c.state === "fail")?.name !== "unit") throw new Error(JSON.stringify(view));
    });
    await t.step("All work names the failing job on the thread's row", async () => {
      await allWork(t);
      await t.see(row().getByText("Checks failed: unit"), 15_000);
    });
    await t.step("The thread shows the failing step, the failed test and the end of the log", async () => {
      await t.tap(row());
      await t.see(main(t).getByRole("region", { name: "Remote checks" }));
      await t.see(checks().getByText("Checks failed", { exact: true }));
      await t.see(checks().getByText("Run tests").first(), 15_000);
      await t.see(checks().getByRole("list", { name: "Failed tests" }).getByText("tests/orders/test_retry.py::test_gives_up_after_three_tries"));
      const log = await checks().getByLabel("Log of unit").innerText();
      for (const part of ["$ pytest -q", "E       assert 4 == 3", "error: Process completed with exit code 1."]) if (!log.includes(part)) throw new Error(`the log lacks "${part}":\n${log}`);
      for (const noise of ["Post job cleanup", "shell: /usr/bin/bash", "2026-03-02T", "Current runner version"]) if (log.includes(noise)) throw new Error(`the log still has "${noise}":\n${log}`);
      await t.see(checks().getByText(/last \d+ of 15 lines/));
      await t.see(checks().getByText(/Show 2 that passed or were skipped/));
      await checks().scrollIntoViewIfNeeded();
    });
    await t.step("Send to the session: nothing of this branch runs in Threadline, so the prompt is copied", async () => {
      await t.tap(checks().getByRole("button", { name: "Send to the session" }));
      await t.see(checks().getByText(/No session of this branch runs in Threadline, so the prompt was copied/));
      const copied = await t.page.evaluate(() => window.__tl.copied);
      for (const part of ["Remote CI failed on pull request #14 \"Retry failed exports\"", "branch mina/eng-41-retry", "--- unit · Run tests ---", "- tests/orders/test_retry.py::test_gives_up_after_three_tries", "Don't run the whole suite locally", "`threadline ci 14`"]) {
        if (!copied?.includes(part)) throw new Error(`the copied prompt lacks "${part}":\n${copied}`);
      }
      const logs = t.calls("gh").filter((c) => c.args.includes("--log-failed"));
      if (logs.length !== 1 || logs[0].args.join(" ") !== "run view --job 9 --log-failed -R acme/orders-api") throw new Error(`the failing job's log is read once: ${JSON.stringify(logs.map((c) => c.args))}`);
    });
    await t.step("threadline ci prints the same log from the branch's worktree and exits 1", async () => {
      const byNumber = await tlExit(t, "ci", "14");
      if (byNumber.code !== 1 || !byNumber.stdout.includes("#14 Retry failed exports (failed: unit)") || !byNumber.stdout.includes("E       assert 4 == 3")) throw new Error(JSON.stringify(byNumber));
      const list = await tlExit(t, "ci");
      if (list.code !== 0 || !/#14\s+Retry failed exports\s+\(failed: unit · mina\/eng-41-retry\)/.test(list.stdout)) throw new Error(JSON.stringify(list));
      const json = JSON.parse((await tlExit(t, "ci", "https://github.com/acme/orders-api/pull/14", "--json")).stdout).result;
      if (json.logs[0].step !== "Run tests" || json.logs[0].tests.length !== 1 || !json.prompt.includes("Failing checks:")) throw new Error(JSON.stringify(json).slice(0, 600));
    });
    await t.step("An agent elsewhere pulls it over MCP", async () => {
      const [one, all] = await mcpTools(t, [["pr_checks", { pr: "#14" }], ["pr_checks", {}]]);
      const text = one.content?.[0]?.text ?? "";
      if (!text.includes("--- unit · Run tests ---") || !text.includes("Don't run the whole suite locally")) throw new Error(text);
      if (!(all.content?.[0]?.text ?? "").includes("failed: unit")) throw new Error(JSON.stringify(all).slice(0, 400));
    });
    await t.step("The fix is pushed: the checks run again on the new commit", async () => {
      watchedPrs(t, [{ ...RETRY, sha: "fixed0001", state: "running" }]);
      await lookAtChecks(t);
      await t.see(checks().getByText("Checks running · 1/2"), 15_000);
      if (await checks().getByLabel("Log of unit").count()) throw new Error("the old commit's log still shows");
    });
    await t.step("The thread's checks in dark", async () => {
      watchedPrs(t, [{ ...RETRY, sha: "fixed0002", state: "failed" }]);
      await lookAtChecks(t);
      await t.theme("dark");
      await t.see(checks().getByRole("list", { name: "Failed tests" }).getByText("tests/orders/test_retry.py::test_gives_up_after_three_tries"), 15_000);
      await checks().scrollIntoViewIfNeeded();
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.see(main(t).getByRole("group", { name: "#14 점검" }).getByText("점검 실패", { exact: true }), 15_000);
      await t.see(main(t).getByRole("group", { name: "#14 점검" }).getByRole("button", { name: "세션에 보내기" }));
    });
  },
  "A pull request turns ready to merge": async (t) => {
    const row = () => main(t).getByRole("button", { name: /Open collected work ENG-41/ });
    const merges = () => t.calls("gh").filter((c) => c.args[0] === "pr" && c.args[1] === "merge");
    const approved = [{ user: { login: "bo" }, state: "APPROVED" }];
    await t.step("Its checks are still running", async () => {
      await collectedBackend(t, [{ ...RETRY, state: "running" }]);
      await allWork(t);
      await t.see(row().getByText("Checks running · 1/2"), 15_000);
    });
    await t.step("They pass and it is approved: ready to merge, told once", async () => {
      await lookAway(t);
      watchedPrs(t, [{ ...RETRY, state: "passed", reviews: approved }]);
      await lookAtChecks(t);
      await t.see(row().getByText("Ready to merge · approved"), 15_000);
      const told = await t.until(async () => (await notifications(t)).find((n) => n.title === "#14 · Retry failed exports"), { what: "the ready notification" });
      if (told.body !== "Approved and checks passed. Ready to merge.") throw new Error(JSON.stringify(told));
      await lookAtChecks(t);
      await new Promise((r) => setTimeout(r, 400));
      if ((await notifications(t)).length !== 1) throw new Error(`it was told again: ${JSON.stringify(await notifications(t))}`);
      if (merges().length) throw new Error("it was merged though nobody turned that on");
    });
    await t.step("Threadline asks once whether to merge by itself next time", async () => {
      const ask = main(t).getByRole("group", { name: "Merge automatically when checks pass?" });
      await t.see(ask.getByText(/with squash and merge/));
      await t.tap(ask.getByRole("button", { name: "Turn on" }));
      await t.until(async () => (await ask.count()) === 0, { what: "the question to go away" });
      const view = await t.rpc("ci.list", { repo: t.repo });
      if (!view.settings.auto_merge || !view.settings.auto_merge_asked) throw new Error(JSON.stringify(view.settings));
    });
    await t.step("The ready pull request is merged the way the repository allows", async () => {
      const done = await t.until(() => merges()[0], { what: "gh pr merge" });
      if (done.args.join(" ") !== "pr merge https://github.com/acme/orders-api/pull/14 --squash") throw new Error(done.args.join(" "));
      const told = await t.until(async () => (await notifications(t)).find((n) => n.body === "Checks passed, so it was merged."), { what: "the merged notification" });
      if (told.title !== "#14 · Retry failed exports") throw new Error(JSON.stringify(told));
      await lookAtChecks(t);
      if (merges().length !== 1) throw new Error("it was merged twice at the same commit");
    });
    await t.step("One that needs a review is not merged", async () => {
      watchedPrs(t, [{ number: 15, title: "Export as JSON (ENG-41)", branch: "mina/eng-41-json", state: "passed", mergeable: "blocked" }]);
      await lookAtChecks(t);
      const view = await t.rpc("ci.list", { repo: t.repo });
      if (view.prs[0].state !== "passed" || view.prs[0].review !== "required" || merges().length !== 1) throw new Error(JSON.stringify(view.prs));
    });
    await t.step("Settings: watching, merging and the method", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: "Settings", exact: true }));
      const section = main(t).getByRole("region", { name: /Pull request checks/ });
      await section.scrollIntoViewIfNeeded();
      await t.see(section.getByRole("switch", { name: "Merge when checks pass and reviews are satisfied" }));
      if ((await section.getByRole("switch", { name: "Merge when checks pass and reviews are satisfied" }).getAttribute("aria-checked")) !== "true") throw new Error("auto-merge should show as on");
      const options = await section.getByLabel("How to merge").locator("option").allInnerTexts();
      if (options.join("|") !== "Squash and merge|Merge commit") throw new Error(`only the allowed ways are offered: ${options}`);
      await t.see(section.getByText(/1 open pull request · checked/));
    });
    await t.step("GitHub's rate limit runs out: the last state stays and Settings says when it looks again", async () => {
      const file = join(t.fakeDir, "gh.json");
      const script = JSON.parse(readFileSync(file, "utf8"));
      const reset = Math.floor(Date.now() / 1000) + 1800;
      script.replies.unshift({ args: "pulls?state=open", api: { status: 403, etag: '"limited"', headers: { "X-Ratelimit-Remaining": "0", "X-Ratelimit-Reset": String(reset) }, body: { message: "API rate limit exceeded for user ID 1." } } });
      t.gh(script);
      const view = await lookAtChecks(t);
      if (view.problem?.kind !== "rate_limited" || view.prs.length !== 1) throw new Error(JSON.stringify(view));
      const section = main(t).getByRole("region", { name: /Pull request checks/ });
      await t.see(section.getByText(/GitHub’s rate limit is used up\. Checking again at (\S+ )?\d\d:\d\d/));
      await section.scrollIntoViewIfNeeded();
    });
    await t.step("Settings in dark", async () => {
      await t.theme("dark");
      const section = main(t).getByRole("region", { name: /Pull request checks/ });
      await section.scrollIntoViewIfNeeded();
      await t.see(section.getByText(/GitHub’s rate limit is used up/));
    });
    await t.step("Turning watching off forgets what was seen", async () => {
      const section = main(t).getByRole("region", { name: /Pull request checks/ });
      await t.tap(section.getByRole("switch", { name: "Watch the checks of my open pull requests" }));
      await t.see(section.getByText("Off. Nothing is read for this repository."));
      const view = await t.rpc("ci.list", { repo: t.repo, refresh: true });
      if (view.prs.length || view.problem || view.settings.watch) throw new Error(JSON.stringify(view));
    });
  },
  "Checks without a GitHub sign-in or a GitHub remote": async (t) => {
    const fix = () => main(t).getByRole("group", { name: /Pull request checks of / });
    await t.step("The GitHub CLI is signed out: All work offers the sign-in instead of an error", async () => {
      const repo = t.fixture("api");
      outsideHistory(t, repo);
      watchedPrs(t, [{ ...RETRY, state: "failed" }], { auth: false });
      await t.open(repo);
      await t.feature("Add a health endpoint", { build: false });
      const view = await lookAtChecks(t);
      if (view.problem?.kind !== "signed_out" || view.prs.length) throw new Error(JSON.stringify(view));
      await allWork(t);
      await t.see(fix().getByText("Sign in to GitHub to watch pull request checks"), 15_000);
      await t.see(fix().getByRole("button", { name: "Sign in with GitHub" }));
    });
    await t.step("Sign in from the card", async () => {
      await t.tap(fix().getByRole("button", { name: "Sign in with GitHub" }));
      await t.see(fix().getByText("E2E0-CODE"));
      await t.until(async () => (await t.rpc("ci.list", { repo: t.repo })).prs.length === 1, { timeout: 30_000, what: "the checks to be read once signed in" });
      await t.until(async () => (await fix().count()) === 0, { what: "the card to go away" });
    });
    await t.step("The sign-in card in dark, for a second repository", async () => {
      const other = t.fixture("api");
      git(other, "remote", "add", "origin", "git@github.com:acme/orders-api.git");
      const file = join(t.fakeDir, "gh.json");
      t.gh({ ...JSON.parse(readFileSync(file, "utf8")), auth: false });
      await t.openAll([other], { name: "work" });
      await t.feature("Add a health endpoint", { build: false });
      await lookAtChecks(t);
      await t.theme("dark");
      await allWork(t);
      await t.see(fix().getByText("Sign in to GitHub to watch pull request checks"), 15_000);
    });
    await t.step("Not now puts the card away for good", async () => {
      await t.tap(fix().getByRole("button", { name: "Not now" }));
      await t.until(async () => (await fix().count()) === 0, { what: "the card to go away" });
      await t.page.reload();
      await allWork(t);
      await t.see(main(t).getByRole("heading", { level: 1 }));
      if (await fix().count()) throw new Error("the card came back after a reload");
      await t.theme("light");
    });
    await t.step("A sparse app with no remote: nothing is asked, and Settings says why", async () => {
      await t.open(t.fixture("pocket"));
      const view = await lookAtChecks(t);
      if (view.problem?.kind !== "no_remote") throw new Error(JSON.stringify(view));
      await allWork(t);
      if (await fix().count()) throw new Error("a repository without a remote asks for a sign-in");
      await t.tap(t.page.locator("aside").getByRole("button", { name: "Settings", exact: true }));
      const section = main(t).getByRole("region", { name: /Pull request checks/ });
      await section.scrollIntoViewIfNeeded();
      await t.see(section.getByText(/has no origin remote, so there are no pull requests to watch/));
    });
    await t.step("A repository on another host is left alone", async () => {
      const lab = t.fixture("pocket");
      git(lab, "remote", "add", "origin", "https://gitlab.com/acme/pocket.git");
      await t.open(lab);
      const view = await lookAtChecks(t);
      if (view.problem?.kind !== "other_host" || view.problem.host !== "GitLab") throw new Error(JSON.stringify(view));
      await t.tap(t.page.locator("aside").getByRole("button", { name: "Settings", exact: true }));
      const section = main(t).getByRole("region", { name: /Pull request checks/ });
      await section.scrollIntoViewIfNeeded();
      await t.see(section.getByText(/Checks are read from GitHub\..* pushes to GitLab/));
      if (t.calls("gh").some((c) => c.cwd === lab && c.args[0] === "api")) throw new Error("GitHub was asked about a GitLab repository");
    });
  },
  "Hooks go into the agent's settings only after you agree": async (t) => {
    const MINE = JSON.stringify({ model: "opus", permissions: { allow: ["Bash(npm test:*)"] }, hooks: { Stop: [{ hooks: [{ type: "command", command: "echo mine" }] }] } }, null, 2) + "\n";
    let settings;
    const section = () => main(t).getByRole("region", { name: /Work outside Threadline/ });
    const sw = () => section().getByRole("switch", { name: "Collect work done outside Threadline" });
    const on = async () => (await t.rpc("capture.get", { repo: t.repo })).settings.on;
    await t.step("A sparse app, and Claude Code settings with a hook of your own", async () => {
      settings = join(t.home, ".claude", "settings.json");
      mkdirSync(join(t.home, ".claude"), { recursive: true });
      writeFileSync(settings, MINE);
      await t.open(t.fixture("pocket"), { name: "settings" });
      await section().scrollIntoViewIfNeeded();
      await t.see(section().getByText(/Off\. Nothing is collected for this repository/));
    });
    await t.step("The switch shows exactly what it would write first", async () => {
      await t.tap(sw());
      const dialog = hooksDialog(t);
      await t.see(dialog.getByText(settings));
      await t.see(dialog.getByText(/Adds 7 hooks, on Notification, PermissionRequest, PostToolUse, SessionEnd, Stop, StopFailure, UserPromptSubmit\. Nothing else in the file changes/));
      await t.see(dialog.getByText(/agent-hook claude_code/).first());
      await t.see(dialog.getByText(/Nothing is written until you agree/));
      if (readFileSync(settings, "utf8") !== MINE || (await on())) throw new Error("something was written before anyone agreed");
    });
    await t.step("Cancel: the switch stays off and the file is byte for byte the same", async () => {
      await t.tap(hooksDialog(t).getByRole("button", { name: "Cancel" }));
      await t.until(async () => !(await hooksDialog(t).isVisible()), { what: "the dialog to close" });
      if ((await sw().getAttribute("aria-checked")) !== "false" || (await on())) throw new Error("collecting was turned on by declining");
      if (readFileSync(settings, "utf8") !== MINE) throw new Error("the settings file changed after declining");
      const direct = await t.client.send("agent_hooks.install", {});
      if (direct.ok || readFileSync(settings, "utf8") !== MINE) throw new Error("the background service wrote hooks nobody agreed to");
    });
    await t.step("Collect without hooks: commits and pull requests only", async () => {
      await t.tap(sw());
      await t.tap(hooksDialog(t).getByRole("button", { name: "Collect without hooks" }));
      await t.until(on, { what: "collecting to be on" });
      await t.see(section().getByText(/Its hook isn't in yet, so only commits, pull requests and saved sessions are collected/));
      if (readFileSync(settings, "utf8") !== MINE) throw new Error("hooks were written without consent");
    });
    await t.step("Turn on Claude Code's hook: agree, and yours stays", async () => {
      await t.tap(section().getByRole("button", { name: "Turn on" }));
      await agreeToHooks(t);
      await t.see(section().getByText("Reporting", { exact: true }));
      const now = JSON.parse(readFileSync(settings, "utf8"));
      if (now.model !== "opus" || now.hooks.Stop[0].hooks[0].command !== "echo mine" || !JSON.stringify(now.hooks.SessionEnd).includes("agent-hook claude_code")) throw new Error(JSON.stringify(now));
    });
    await t.step("The same hooks aren't asked about twice", async () => {
      await t.rpc("agent_hooks.uninstall", {});
      if (JSON.stringify(JSON.parse(readFileSync(settings, "utf8"))) !== JSON.stringify(JSON.parse(MINE))) throw new Error("taking the hooks out left something behind");
      await t.tap(sw());
      await t.until(async () => !(await on()), { what: "collecting to be off" });
      await t.tap(sw());
      await t.until(on, { what: "collecting to be on again" });
      await t.until(() => readFileSync(settings, "utf8").includes("agent-hook claude_code"), { what: "the hooks you agreed to before" });
      if (await hooksDialog(t).isVisible()) throw new Error("asked again about the same hooks");
    });
    await t.step("A different file is a new question, in dark", async () => {
      mkdirSync(join(t.home, ".codex"), { recursive: true });
      await t.theme("dark");
      await section().scrollIntoViewIfNeeded();
      await t.tap(section().getByRole("button", { name: "Turn on" }));
      await t.see(hooksDialog(t).getByText("New file"));
      await t.see(hooksDialog(t).getByText(/agent-hook codex/).first());
      if (existsSync(join(t.home, ".codex", "hooks.json"))) throw new Error("Codex's hooks were written before anyone agreed");
    });
    await t.step("Korean", async () => {
      await t.tap(hooksDialog(t).getByRole("button", { name: "Cancel" }));
      await t.lang("ko");
      await t.theme("light");
      await main(t).getByRole("region", { name: /Threadline 밖 작업/ }).scrollIntoViewIfNeeded();
      await t.tap(main(t).getByRole("region", { name: /Threadline 밖 작업/ }).getByRole("button", { name: "켜기" }));
      await t.see(t.page.getByRole("dialog", { name: "에이전트 설정에 Threadline 훅을 넣을까요?" }).getByRole("button", { name: "훅 넣기" }));
    });
  },
  "A product name with a dash is not an issue key": async (t) => {
    const section = () => main(t).getByRole("region", { name: /Work outside Threadline/ });
    const pill = async (name) => Number((await main(t).getByRole("tab", { name: new RegExp(`^${name}`) }).innerText()).replace(/\D/g, ""));
    const row = (name) => main(t).getByRole("button", { name: new RegExp(`Open collected work ${name}`) });
    await t.step("History whose titles name a product and carry the issue in brackets", async () => {
      const repo = t.fixture("pocket");
      const then = new Date(Date.now() - 12 * 86_400_000).toISOString();
      const titles = ["feat: ABC-5G export (XYZ-123) (#3)", "feat: ABC-5G results lookup (XYZ-123) (#4)", "fix: ABC-5G rounding (XYZ-140) (#5)", "chore: UTF-8 names in the SHA-256 sums (#6)"];
      titles.forEach((title, i) => {
        writeFileSync(join(repo, `notes-${i}.md`), `${title}\n`);
        execFileSync("git", ["add", "-A"], { cwd: repo });
        execFileSync("git", ["commit", "-q", "-m", title], { cwd: repo, env: { ...process.env, GIT_AUTHOR_DATE: then, GIT_COMMITTER_DATE: then } });
      });
      await t.open(repo, { name: "settings" });
      await t.rpc("record.set", { repo: t.repo, mode: "private", committed: "keep" });
      await collectWithHooks(t, { on: true, issue_pattern: "[A-Z][A-Z0-9]+-\\d+", backfill_days: 30 });
      await collected(t);
    });
    await t.step("All work: one thread per bracketed key, and All counts every thread", async () => {
      await allWork(t);
      await t.see(row("XYZ-123"));
      if (!(await row("XYZ-123").innerText()).includes("ABC-5G")) throw new Error(`the product name was cut out of the title: ${await row("XYZ-123").innerText()}`);
      const ids = (await t.rpc("threads.list", { repo: t.repo })).map((x) => x.id).sort();
      if (ids.some((id) => /ABC-5|UTF-8|SHA-256/.test(id)) || !ids.includes("issue:XYZ-140")) throw new Error(`threads: ${ids}`);
      const [all, done] = [await pill("All"), await pill("Done")];
      const cli = JSON.parse(await tl(t, "threads", "--json")).result.length;
      if (all < done || all !== ids.length || all !== cli) throw new Error(`All ${all}, Done ${done}, threads ${ids.length}, command line ${cli}`);
    });
    await t.step("Settings: what is stored agrees with what was collected", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: "Settings", exact: true }));
      await section().scrollIntoViewIfNeeded();
      await t.see(section().getByText(/5 commits · 4 pull requests · 0 saved sessions · read/));
      await t.see(section().getByText(/^5 commits · 4 pull requests · [\d.]+ (B|KB|MB)$/));
      if (await section().getByText("Nothing stored yet.").count()) throw new Error("says nothing is stored next to what was collected");
    });
    await t.step("Name the prefixes that count", async () => {
      const field = section().getByLabel("Project prefixes");
      await field.fill("ops");
      await field.press("Enter");
      await t.until(async () => (await t.rpc("capture.get", { repo: t.repo })).settings.issue_prefixes?.join() === "OPS", { what: "the prefixes to be saved" });
      if ((await t.rpc("threads.list", { repo: t.repo })).some((x) => x.issue_key)) throw new Error("a key outside the named prefixes still made a thread");
      await field.fill("xyz, ops");
      await field.press("Enter");
      await t.until(async () => (await t.rpc("threads.list", { repo: t.repo })).some((x) => x.issue_key === "XYZ-123"), { what: "XYZ keys to count again" });
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await allWork(t);
      await t.see(row("XYZ-123"));
    });
  },
  "Collected work on a repository with only commits": async (t) => {
    await t.step("A sparse app: no remote, no pull requests, no agent sessions", async () => {
      await t.open(t.fixture("pocket", { commits: [{ message: "Tighten the budget rounding", files: { "mobile/src/budget.ts": "export const round = (n: number) => Math.round(n * 100) / 100;\n" } }] }));
      await t.rpc("record.set", { repo: t.repo, mode: "private", committed: "keep" });
      await collectWithHooks(t, { on: true, issue_pattern: "[A-Z][A-Z0-9]+-\\d+", backfill_days: 30 });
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
