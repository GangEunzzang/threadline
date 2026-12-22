import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const git = (cwd, ...args) => execFileSync("git", args, { cwd, stdio: ["ignore", "pipe", "pipe"], encoding: "utf8" }).trim();

function commit(repo, message, files) {
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(repo, path)), { recursive: true });
    writeFileSync(join(repo, path), text);
  }
  git(repo, "add", "-A");
  git(repo, "commit", "-q", "-m", message);
}

/** A branch with commits, merged the way GitHub merges a pull request. */
function mergedPr(repo, number, branch, title, commits) {
  git(repo, "checkout", "-q", "-b", branch);
  for (const [message, files] of commits) commit(repo, message, files);
  git(repo, "checkout", "-q", "main");
  git(repo, "merge", "-q", "--no-ff", "-m", `Merge pull request #${number} from acme/${branch}\n\n${title}`, branch);
  git(repo, "branch", "-q", "-D", branch);
}

export const PRS = [
  { number: 11, title: "Bulk export of orders", branch: "mina/eng-41-bulk-export", state: "MERGED", body: "## What changes\n\nOrders can be exported as CSV from a new route. The column order is fixed.\n\n## How it was checked\n\n- [x] pytest\n" },
  { number: 12, title: "Export filters (ENG-41)", branch: "mina/eng-41-export-filters", state: "MERGED" },
  { number: 13, title: "fix: round order totals (ENG-52)", branch: "mina/eng-52-rounding", state: "MERGED" },
  { number: 14, title: "Retry failed exports", branch: "mina/eng-41-retry", state: "OPEN" },
];

/**
 * The history of a backend where the work happened outside Threadline: two merged pull requests and an open one for ENG-41,
 * a squash-merged fix for ENG-52, a commit straight on main, and a worktree elsewhere on disk for the open branch.
 * Returns the worktree's folder.
 */
export function outsideHistory(t, repo) {
  git(repo, "remote", "add", "origin", "git@github.com:acme/orders-api.git");
  mergedPr(repo, 11, "mina/eng-41-bulk-export", "Bulk export of orders", [
    ["export orders as csv", { "app/orders/export.py": "def export_rows(orders):\n    return [[o.id, o.customer_id, str(o.total), o.status] for o in orders]\n" }],
    ["route for the export", { "app/orders/router.py": readFileSync(join(repo, "app/orders/router.py"), "utf8") + "\n\n@router.get(\"/export\")\ndef export() -> list[list]:\n    from app.orders.export import export_rows\n\n    return export_rows(service.find_orders())\n", "tests/orders/test_export.py": "from app.orders.export import export_rows\n\n\ndef test_export_is_empty_for_no_orders():\n    assert export_rows([]) == []\n" }],
  ]);
  mergedPr(repo, 12, "mina/eng-41-export-filters", "Export filters (ENG-41)", [["filter the export by status", { "app/orders/export.py": "def export_rows(orders, status=None):\n    return [[o.id, o.customer_id, str(o.total), o.status] for o in orders if status is None or o.status == status]\n", "docs/orders.md": readFileSync(join(repo, "docs/orders.md"), "utf8") + "\n`GET /orders/export?status=paid` exports the paid ones.\n" }]]);
  commit(repo, "fix: round order totals (ENG-52) (#13)", { "app/orders/models.py": readFileSync(join(repo, "app/orders/models.py"), "utf8") + "\n\ndef rounded(total):\n    return total.quantize(total.__class__(\"0.01\"))\n", "tests/orders/test_models.py": "def test_placeholder():\n    assert True\n" });
  commit(repo, "chore: bump ruff", { "pyproject.toml": readFileSync(join(repo, "pyproject.toml"), "utf8").replace("ruff>=0.6", "ruff>=0.7") });
  git(repo, "checkout", "-q", "-b", "mina/eng-41-retry");
  commit(repo, "retry a failed export", { "app/orders/retry.py": "def retry(fn, times=3):\n    for _ in range(times):\n        try:\n            return fn()\n        except OSError:\n            continue\n" });
  git(repo, "checkout", "-q", "main");
  const worktree = join(t.work, "orca", `orders-api-${Math.random().toString(36).slice(2, 7)}`, "eng-41-retry");
  mkdirSync(dirname(worktree), { recursive: true });
  git(repo, "worktree", "add", "-q", worktree, "mina/eng-41-retry");
  const iso = (ago) => new Date(Date.now() - ago).toISOString();
  t.gh({
    auth: true,
    replies: [
      {
        args: "pr list --state all",
        stdout: JSON.stringify(
          PRS.map((p, i) => ({
            number: p.number,
            title: p.title,
            url: `https://github.com/acme/orders-api/pull/${p.number}`,
            state: p.state,
            isDraft: false,
            body: p.body ?? "",
            headRefName: p.branch,
            createdAt: iso((40 - i * 5) * 60_000),
            mergedAt: p.state === "MERGED" ? iso((30 - i * 5) * 60_000) : null,
            closedAt: null,
            updatedAt: iso((30 - i * 5) * 60_000),
          })),
        ),
      },
    ],
  });
  return worktree;
}

/** A session Claude Code saved on disk for `cwd` a while ago, the way `~/.claude/projects` holds it. */
export function savedSession(t, cwd, { id = "0f0f0f0f-aaaa-4bbb-8ccc-121212121212", branch = "mina/eng-41-bulk-export" } = {}) {
  const dir = join(t.home, ".claude", "projects", cwd.replace(/[^A-Za-z0-9]/g, "-"));
  mkdirSync(dir, { recursive: true });
  const at = (ago) => new Date(Date.now() - ago).toISOString();
  const line = (v) => JSON.stringify({ sessionId: id, cwd, gitBranch: branch, entrypoint: "cli", ...v });
  writeFileSync(
    join(dir, `${id}.jsonl`),
    [
      line({ type: "user", timestamp: at(50 * 60_000), message: { role: "user", content: "Add a bulk export of orders as CSV\n\nKeep the column order stable: id, customer, total, status." } }),
      line({ type: "assistant", timestamp: at(49 * 60_000), message: { role: "assistant", model: "claude-fable-5", content: [{ type: "text", text: "I'll add an export module and a route." }, { type: "tool_use", name: "Write", input: { file_path: join(cwd, "app/orders/export.py") } }] } }),
      line({ type: "user", timestamp: at(45 * 60_000), message: { role: "user", content: "now cover it with a test" } }),
      line({ type: "assistant", timestamp: at(44 * 60_000), message: { role: "assistant", model: "claude-fable-5", content: [{ type: "tool_use", name: "Write", input: { file_path: join(cwd, "tests/orders/test_export.py") } }, { type: "text", text: "Added a test for the empty case." }] } }),
    ].join("\n") + "\n",
  );
  return id;
}

/** The dialog every hook install goes through: what would be written into the agent's settings, and nothing written until agreed. */
export const hooksDialog = (t) => t.page.getByRole("dialog", { name: "Add Threadline’s hooks to your agent settings?" });

export async function agreeToHooks(t) {
  await t.see(hooksDialog(t));
  await t.tap(hooksDialog(t).getByRole("button", { name: "Add hooks" }));
}

/** Turns collecting on the way the switch does once the person agreed to the hooks it showed. */
export async function collectWithHooks(t, settings) {
  const plan = await t.rpc("agent_hooks.plan", {}).catch(() => null);
  return t.rpc("capture.set", { repo: t.repo, settings, ...(plan?.needs_consent ? { consent: plan.token } : {}) });
}

/** So the agents count as installed on this Mac and get their hooks when collecting is turned on. */
export function agentHomes(t) {
  mkdirSync(join(t.home, ".claude"), { recursive: true });
  mkdirSync(join(t.home, ".codex"), { recursive: true });
}

/**
 * What an agent CLI does when one of its hook events fires in `cwd`: runs every command its own settings list for the event, with the event on stdin.
 * Nothing of Threadline's terminals is in the environment, so this is a session started anywhere else.
 */
export function fireHook(t, dataDir, agent, cwd, event, payload = {}, more = {}) {
  const file = agent === "codex" ? join(t.home, ".codex", "hooks.json") : join(t.home, ".claude", "settings.json");
  if (!existsSync(file)) throw new Error(`${file} has no hooks yet`);
  const groups = JSON.parse(readFileSync(file, "utf8")).hooks?.[event] ?? [];
  if (!groups.length) throw new Error(`${file} has no hook for ${event}`);
  const input = JSON.stringify({ hook_event_name: event, cwd, ...payload });
  const env = { PATH: process.env.PATH, HOME: t.home, THREADLINE_DATA_DIR: dataDir, ...more };
  for (const g of groups)
    for (const h of g.hooks ?? []) {
      const r = spawnSync("/bin/sh", ["-c", h.command], { input, env, cwd: existsSync(cwd) ? cwd : t.home, encoding: "utf8" });
      if (r.status !== 0 || r.stdout || r.stderr) throw new Error(`the hook must stay silent and succeed: ${r.status} ${r.stdout} ${r.stderr}`);
    }
}
