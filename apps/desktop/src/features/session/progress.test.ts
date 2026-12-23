import type { Event } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { buildRuns, fileTree, shortTarget } from "./progress";

const ev = (at: number, kind: object) => ({ seq: at, feature_id: "FEAT-1", at_ms: at, v: 1, kind }) as unknown as Event;

describe("build progress", () => {
  it("times each step until the next one or the end of the run", () => {
    const runs = buildRuns([
      ev(0, { type: "message_sent", text: "Build it" }),
      ev(1, { type: "run_started", run_id: "r1", agent: "claude_code", purpose: "build" }),
      ev(2, { type: "agent_tool", run_id: "r1", tool: "TodoWrite", target: "[x] Read\n[~] Write" }),
      ev(10, { type: "agent_tool", run_id: "r1", tool: "Read", target: "a.ts" }),
      ev(40, { type: "agent_tool", run_id: "r1", tool: "Bash", target: "npm test" }),
      ev(100, { type: "run_finished", run_id: "r1", ok: true, duration_ms: 99 }),
      ev(101, { type: "run_started", run_id: "r2", agent: "claude_code", purpose: "spec_review" }),
    ]);
    expect(runs).toHaveLength(1);
    expect(runs[0]).toMatchObject({ asked: "Build it", ms: 99, ok: true });
    expect(runs[0]!.plan.map((p) => p.state)).toEqual(["done", "doing"]);
    expect(runs[0]!.steps.map((s) => s.ms)).toEqual([30, 60]);
  });

  it("groups changed files by folder", () => {
    const tree = fileTree([
      { path: "src/cart/a.ts", added: 3, removed: 1 },
      { path: "README.md", added: 1, removed: 0 },
      { path: "src/cart/b.ts", added: 2, removed: 0 },
    ]);
    expect(tree.map((g) => [g.dir, g.files.map((f) => f.name), g.added, g.removed])).toEqual([
      ["", ["README.md"], 1, 0],
      ["src/cart", ["a.ts", "b.ts"], 5, 1],
    ]);
  });
});

describe("shortTarget", () => {
  const roots = ["/Users/mina/code/acme/.threadline/worktrees/FEAT-1", "/Users/mina/code/acme"];
  it("drops the feature folder, the cd into a folder and variables set for the command", () => {
    expect(shortTarget("cd /Users/mina/code/acme/.threadline/worktrees/FEAT-1 && ENVIRONMENT=test DATABASE_URL=sqlite:///./t.db .venv/bin/pytest tests -q", roots)).toBe(".venv/bin/pytest tests -q");
    expect(shortTarget("cd /Users/mina/code/other; git status -sb | head -20", roots)).toBe("git status -sb | head -20");
    expect(shortTarget("/Users/mina/code/acme/app/orders/router.py", roots)).toBe("app/orders/router.py");
  });
  it("cuts a temporary folder down to its last two names and keeps one line", () => {
    expect(shortTarget("cat /private/var/folders/zz/abc123/T/tl-check-88213/acme/report.txt\necho done", roots)).toBe("cat …/acme/report.txt");
    expect(shortTarget("ls /tmp/run/out/logs/app.log", roots)).toBe("ls …/logs/app.log");
    expect(shortTarget("ls ~/code/acme", roots)).toBe("ls ~/code/acme");
  });
});
