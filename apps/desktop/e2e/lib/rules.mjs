import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

/** The repository's own agent rule files: team instructions that point into docs/, a personal file, skills, a command and a subagent. */
export const RULE_FILES = {
  "AGENTS.md": "# Agent rules\n\n- New files under `docs/` go on the list in [the docs index](docs/README.md).\n- Never write commit messages in Korean.\n- Run `uv run pytest` before opening a pull request.\n- The style guide is [here](docs/style.md).\n",
  ".claude/CLAUDE.md":
    "# Parcel API guide\n\n> Personal settings live in `.claude/CLAUDE.local.md`.\n\n## Rules\n\n1. **Layers** - router → service → repository; a lower layer never imports a higher one\n2. **Lookups** - `find_*` may return nothing, `get_*` raises\n3. **Keep every `__init__.py` empty**\n4. Run `uv run pytest` before opening a pull request.\n\n## Details\n\n- **Conventions**: [`docs/conventions.md`](../docs/conventions.md)\n- **Sending**: [`docs/notification/usage.md`](../docs/notification/usage.md) for anything under `app/notification/`\n",
  ".claude/CLAUDE.local.md": "# My local setup\n\n- Use port 8010 for the local server.\n- The database password is in `.env.local`.\n",
  ".claude/skills/add-endpoint/SKILL.md": "---\nname: add-endpoint\ndescription: Adds a router, service and repository for a new resource, with a test.\n---\n\n# Add an endpoint\n\n- Copy the shape of `app/orders/`.\n- Always add a test under `tests/`.\n",
  ".claude/skills/send-message/SKILL.md": "---\nname: send-message\ndescription: Sends a customer message through the outbox.\n---\n\n# Send a message\n\n- Always go through `app/notification/outbox.py`.\n- Never call a provider from a request handler.\n",
  ".claude/commands/ship.md": "---\ndescription: Run the checks, then open a pull request.\n---\n\nRun `uv run pytest`, then open a pull request.\n",
  ".claude/agents/reviewer.md": "---\nname: reviewer\ndescription: Reviews a diff against docs/conventions.md.\n---\n\n- Always check the layer order first.\n",
};

/** A home folder of the journey's own, so one journey's global rules never show in another's. */
export const homeOf = (work, journey) => join(work, "rules-home", journey.replace(/\W+/g, "-").toLowerCase());

export const env = ({ work, journey }) => {
  const home = homeOf(work, journey);
  mkdirSync(home, { recursive: true });
  writeFileSync(join(home, ".gitconfig"), "[user]\n\tname = Threadline E2E\n\temail = e2e@threadline.invalid\n[init]\n\tdefaultBranch = main\n");
  return { HOME: home, CODEX_HOME: join(home, ".codex"), CLAUDE_CONFIG_DIR: join(home, ".claude") };
};

/** A global CLAUDE.md that points into a vault outside the repository, with a secrets folder next to the rules. */
export function fakeHome(home) {
  const files = {
    ".claude/CLAUDE.md":
      "# Global bootstrap\n\n> A pointer. The rules live in the vault.\n\n| # | Doc | What |\n|---|---|---|\n| 1 | `~/vault/harness/_bootstrap.md` | Global rules |\n| 2 | `~/vault/projects/_index.md` | Project entry points |\n\n## Absolute rules\n\n- No **AI signature** in commit messages\n- Always write commit messages in Korean.\n- Reusable secrets are kept in `~/vault/harness/_secrets/`\n- Keep code comments minimal\n",
    ".claude/skills/ship/SKILL.md": "---\nname: ship\ndescription: Commit, push and open a pull request.\n---\n\n- Lint only the files that changed.\n",
    "vault/.obsidian/app.json": "{}\n",
    "vault/harness/_bootstrap.md": "# Bootstrap\n\n- Never merge before the remote checks pass.\n- Always run a feature in the real app before calling it done.\n- Connection recipes: [connections](_secrets/connections.md)\n",
    "vault/harness/_secrets/connections.md": "token: not-a-real-secret\n",
    "vault/projects/_index.md": "# Projects\n\n- [notification](notification/decisions.md)\n",
    "vault/projects/notification/decisions.md": "# Notification decisions\n\n- Always send through the outbox; never call a provider from a request handler.\n",
  };
  for (const [p, text] of Object.entries(files)) {
    mkdirSync(dirname(join(home, p)), { recursive: true });
    writeFileSync(join(home, p), text);
  }
}

const MAP = {
  areas: [
    { name: "Orders", screens: [{ id: "orders", name: "Orders API", route: "/orders", files: ["app/orders"], journeys: [] }] },
    { name: "Notification", screens: [{ id: "notification", name: "Send a message", route: "/notification/send", files: ["app/notification"], journeys: [] }] },
  ],
};

/** The synthetic FastAPI repository with its rule files, a map, and a second commit in `app/notification`. */
export function rulesRepo(t, { map = true, files = {} } = {}) {
  return t.fixture("parcel", {
    files: { ...RULE_FILES, ...(map ? { "threadline/map.json": MAP } : {}), ...files },
    commits: [{ message: "PAR-12 retry waiting messages", files: { "app/notification/outbox.py": "class Outbox:\n    def __init__(self) -> None:\n        self.rows: list[dict] = []\n\n    def put(self, message: dict) -> dict:\n        row = {\"id\": len(self.rows) + 1, \"state\": \"waiting\", \"tries\": 0, **message}\n        self.rows.append(row)\n        return row\n\n    def retry(self, row_id: int) -> None:\n        self.rows[row_id - 1][\"tries\"] += 1\n" } }],
  });
}

/** Claude Code sessions saved on disk for the repository, in which the person keeps correcting the agent about comments. */
export function correctionSessions(home, cwd) {
  const dir = join(home, ".claude", "projects", cwd.replace(/[^A-Za-z0-9]/g, "-"));
  mkdirSync(dir, { recursive: true });
  const at = (days) => new Date(Date.now() - days * 86_400_000).toISOString();
  const sessions = [
    ["c0ffee00-0000-4000-8000-000000000001", 9, ["Add a retry count to the outbox", "Don't add comments that explain what the code does."]],
    ["c0ffee00-0000-4000-8000-000000000002", 4, ["Show the retry count in the API", "I said no comments again!"]],
    ["c0ffee00-0000-4000-8000-000000000003", 1, ["Make the outbox rows typed", "why did you add comments again?"]],
  ];
  for (const [id, days, prompts] of sessions) {
    const line = (v) => JSON.stringify({ sessionId: id, cwd, gitBranch: "main", entrypoint: "cli", ...v });
    const lines = prompts.flatMap((p, i) => [
      line({ type: "user", timestamp: at(days - i * 0.01), message: { role: "user", content: p } }),
      line({ type: "assistant", timestamp: at(days - i * 0.01 - 0.001), message: { role: "assistant", model: "claude-fable-5", content: [{ type: "text", text: "Done." }] } }),
    ]);
    writeFileSync(join(dir, `${id}.jsonl`), lines.join("\n") + "\n");
  }
}
