import type { AgentModels, RunState } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { currentChoice, optionsFor, sameChoice, withModel } from "./modelPick";

const claude: AgentModels = {
  agent: "claude_code",
  models: [
    { id: "opus", label: "Opus", efforts: ["low", "high", "max"], context_window: null, fast: true },
    { id: "haiku", label: "Haiku", efforts: ["low"], context_window: null, fast: false },
  ],
  efforts: ["low", "medium", "high"],
  fast: true,
};

const run = (agent: string, model: RunState["model"]): RunState => ({
  end: null, run_id: "r",
  ok: true,
  agent,
  running: false,
  purpose: "build",
  session_id: null,
  branch: "b",
  worktree: "w",
  base: "c",
  model,
  account: null,
});

describe("model pick", () => {
  it("prefers this chat's pick, then its last run, then the repository default", () => {
    const opus = { model: "opus", fast: false };
    const defaults = { claude_code: { model: "haiku", fast: false } };
    expect(currentChoice("claude_code", { agent: "claude_code", choice: opus }, null, defaults)).toEqual(opus);
    expect(currentChoice("claude_code", { agent: "codex", choice: opus }, run("claude_code", { model: "sonnet", fast: false }), defaults).model).toBe("sonnet");
    expect(currentChoice("claude_code", undefined, run("codex", { model: "gpt", fast: false }), defaults).model).toBe("haiku");
    expect(currentChoice("codex", undefined, null, defaults)).toEqual({ fast: false });
  });

  it("drops what the new model doesn't offer", () => {
    expect(withModel(claude, { model: "opus", effort: "max", fast: true }, "haiku")).toEqual({ model: "haiku", effort: undefined, fast: false });
    expect(withModel(claude, { model: "haiku", effort: "low", fast: false }, "opus")).toEqual({ model: "opus", effort: "low", fast: false });
    expect(optionsFor(claude, { fast: false }).efforts).toEqual(["low", "medium", "high"]);
    expect(sameChoice({ fast: false }, { model: undefined, effort: undefined, fast: false })).toBe(true);
    expect(sameChoice({ model: "opus", fast: false }, { fast: false })).toBe(false);
  });
});
