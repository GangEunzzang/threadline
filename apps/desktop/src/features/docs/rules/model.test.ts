import type { RuleFile, RuleFinding, RulesView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { appliesTo, asksFromRepo, consentOf, fileName, groups, inRepo, loadedInRuns, needsStarter, pairs, rulesWaiting, sides, tally } from "./model";

const file = (path: string, more: Partial<RuleFile> = {}): RuleFile => ({
  path,
  place: path.startsWith("~") ? "home" : "repo",
  layer: "team",
  kind: "instructions",
  title: path,
  summary: "",
  rules: [],
  links: [],
  linked_from: [],
  hops: 0,
  changed_ms: null,
  applies: [],
  scoped: false,
  mentions: [],
  areas: [],
  agent: "Any agent",
  in_docs: true,
  ...more,
});

const view = (files: RuleFile[]): RulesView => ({ files, findings: [], asks: [], allowed: [], refused: [], secrets: [], areas: [], context_on_start: false, summarising: [], drafting: false, draft_ready: false });

describe("rules model", () => {
  it("orders layers, then skills, agents and commands, and keeps linked docs with their layer", () => {
    const g = groups([
      file(".claude/commands/ship.md", { kind: "command" }),
      file(".claude/skills/refactor/SKILL.md", { kind: "skill" }),
      file("~/.claude/skills/ship/SKILL.md", { kind: "skill", layer: "global" }),
      file(".claude/CLAUDE.local.md", { layer: "personal" }),
      file("docs/style.md", { kind: "linked" }),
      file("AGENTS.md"),
      file("~/.claude/CLAUDE.md", { layer: "global" }),
      file("~/vault/boot.md", { layer: "global", kind: "linked", place: "outside" }),
    ]);
    expect(g.map((x) => [x.key, x.files.length, x.linked.length])).toEqual([
      ["global", 1, 1],
      ["team", 1, 1],
      ["personal", 1, 0],
      ["skills", 2, 0],
      ["commands", 1, 0],
    ]);
  });

  it("shows only a declared scope: what a file mentions doesn't narrow where it applies", () => {
    expect(appliesTo(file(".claude/CLAUDE.md", { areas: ["Notification"], mentions: ["docs/", "tests/layout_test.py"] })).shown).toEqual([]);
    const a = appliesTo(file(".cursor/rules/cart.mdc", { scoped: true, areas: ["Checkout"], applies: ["src/cart/", "src/pay/", "docs/"] }));
    expect(a.shown.map((s) => s.label)).toEqual(["src/cart/", "src/pay/", "docs/"]);
    expect(a.more).toBe(1);
    expect(appliesTo(file("x")).shown).toEqual([]);
    expect(appliesTo(file(".claude/skills/send/SKILL.md", { kind: "skill", areas: ["Notification"], mentions: ["app/notification/outbox.py"] })).shown.map((s) => s.label)).toEqual(["Notification"]);
    expect(appliesTo(file("mobile/CLAUDE.md", { scoped: true, areas: ["Reports"], applies: ["mobile/"] })).shown.map((s) => s.label)).toEqual(["mobile/", "Reports"]);
  });

  it("knows which user-level files Threadline's own runs load", () => {
    const global = file("~/.claude/CLAUDE.md", { layer: "global" });
    const skill = file("~/.claude/skills/ship/SKILL.md", { layer: "global", kind: "skill" });
    expect([loadedInRuns(global, "tools"), loadedInRuns(global, "off"), loadedInRuns(global, "all"), loadedInRuns(global, undefined)]).toEqual([false, false, true, true]);
    expect([loadedInRuns(skill, "tools"), loadedInRuns(skill, "off"), loadedInRuns(skill, "all")]).toEqual([true, false, true]);
    expect(loadedInRuns(file("AGENTS.md"), "off")).toBe(true);
    expect(loadedInRuns(file("~/.codex/AGENTS.md", { layer: "global" }), "off")).toBe(true);
  });

  it("offers a starter only when the repository has no instruction file of its own", () => {
    expect(needsStarter(view([]))).toBe(true);
    expect(needsStarter(view([file("~/.claude/CLAUDE.md", { layer: "global" }), file(".claude/skills/a/SKILL.md", { kind: "skill" })]))).toBe(true);
    expect(needsStarter(view([file("AGENTS.md")]))).toBe(false);
  });

  it("pairs finding lines and knows what a feature can change", () => {
    const f: RuleFinding = { id: "c", kind: "conflict", files: ["~/.claude/CLAUDE.md", "AGENTS.md"], lines: [{ file: "~/.claude/CLAUDE.md", line: 3, text: "Always A" }, { file: "AGENTS.md", line: 9, text: "Never A" }], count: 1, target: null, suggest: null };
    expect(pairs(f)).toHaveLength(1);
    expect(inRepo(f)).toBe(true);
    expect(inRepo({ ...f, files: ["~/.claude/CLAUDE.md", "~/.codex/AGENTS.md"] })).toBe(false);
    expect(fileName(".claude/skills/refactor/SKILL.md")).toBe("refactor/SKILL.md");
    expect(fileName("docs/style.md")).toBe("style.md");
  });
  it("keeps the repository's rules apart from the person's own setup", () => {
    const finding = (id: string, files: string[]): RuleFinding => ({ id, kind: "broken", files, lines: [], count: 1, target: null, suggest: null });
    const v = {
      ...view([
        file("AGENTS.md"),
        file(".claude/CLAUDE.local.md", { layer: "personal" }),
        file(".claude/skills/a/SKILL.md", { kind: "skill" }),
        file("~/.claude/CLAUDE.md", { layer: "global" }),
        file("~/vault/rules.md", { layer: "global", kind: "linked", place: "outside" }),
        ...Array.from({ length: 118 }, (_, i) => file(`~/.claude/skills/s${i}/SKILL.md`, { layer: "global", kind: "skill" })),
      ]),
      findings: [finding("a", ["AGENTS.md"]), finding("b", ["~/.claude/CLAUDE.md", "AGENTS.md"]), finding("c", ["~/.claude/skills/s1/SKILL.md"]), finding("d", ["~/.claude/CLAUDE.md", "~/.codex/AGENTS.md"])],
    };
    const s = sides(v);
    expect([s.repoFiles, s.ownFiles]).toEqual([3, 120]);
    expect(s.repo.map((g) => g.key)).toEqual(["team", "personal", "skills"]);
    expect(tally(s.own)).toEqual([{ key: "global", n: 2 }, { key: "skills", n: 118 }]);
    expect(s.repoFindings.map((f) => f.id)).toEqual(["a", "b"]);
    expect(s.ownFindings.map((f) => f.id)).toEqual(["c", "d"]);
  });

  it("counts the documents and folders of the one question, and settles only what the repository can fix", () => {
    const line = (file: string, text: string) => ({ file, line: 1, text });
    const asks = [
      { folder: "~/vault", pointers: [line("~/.claude/CLAUDE.md", "~/vault/a.md"), line("~/.claude/CLAUDE.md", "~/vault/b.md")] },
      { folder: "~/handbook", pointers: [line("~/.claude/skills/x/SKILL.md", "~/handbook/review.md"), line("~/.claude/skills/y/SKILL.md", "~/vault/a.md")] },
    ];
    expect(consentOf(asks)).toEqual({ folders: ["~/vault", "~/handbook"], files: 3 });
    expect(consentOf([])).toBeNull();
    expect(asksFromRepo(asks)).toBe(false);
    expect(asksFromRepo([...asks, { folder: "~/team-docs", pointers: [line(".claude/CLAUDE.md", "~/team-docs/api.md")] }])).toBe(true);
    const finding = (files: string[]): RuleFinding => ({ id: files.join(), kind: "conflict", files, lines: [], count: 1, target: null, suggest: null });
    const v = { ...view([]), asks, findings: [finding(["AGENTS.md", "~/.claude/CLAUDE.md"]), finding(["~/.claude/CLAUDE.md", "~/.codex/AGENTS.md"])] };
    expect(rulesWaiting(v)).toBe(1);
    expect(rulesWaiting({ ...v, findings: [] })).toBe(0);
    expect(rulesWaiting(undefined)).toBe(0);
  });
});
