import { describe, expect, it } from "vitest";
import { blank, detail, draftFor, idOf, levels, linkOf, list, ordered } from "./enforceModel";
import type { CorrectionCluster } from "@threadline/api-client";

const group = (id: string, count: number, rule: boolean): CorrectionCluster => ({ id, label: id, count, sessions: 1, quotes: [], weeks: [], rule: rule ? { file: "AGENTS.md", line: 1, text: id } : null, proposal: null, named: false });

describe("enforce model", () => {
  it("scales a trend to the busiest week", () => {
    expect(levels([0, 1, 2, 0, 4, 0])).toEqual([0, 1, 2, 0, 4, 0]);
    expect(levels([0, 0, 0])).toEqual([0, 0, 0]);
    expect(levels([1, 10])).toEqual([1, 4]);
  });

  it("reads comma-separated fields", () => {
    expect(list(" docs/**/*.md, ,tests/test_docs.py ")).toEqual(["docs/**/*.md", "tests/test_docs.py"]);
  });

  it("says what a check looks for in one line", () => {
    expect(detail({ kind: "diff_pattern", pattern: "style=\\{\\{", paths: ["**/*.tsx"] })).toBe("style=\\{\\{ · **/*.tsx");
    expect(detail({ kind: "touch_together", when: ["docs/**"], require: ["tests/test_docs.py"], new_only: true })).toBe("docs/** → tests/test_docs.py");
    expect(detail(blank("comment_density"))).toBe("≤ 20%");
    expect(detail(blank("comment_density"), "8+ lines")).toBe("≤ 20% · 8+ lines");
    expect(idOf("  One line_comments ")).toBe("one-line-comments");
    expect(detail(blank("protect_branch"))).toBe("main, master");
  });

  it("starts a check from the guess or a pattern to fill in", () => {
    expect(draftFor("Keep comments few", "AGENTS.md", null).check.kind).toBe("diff_pattern");
    expect(draftFor("Keep comments few", "AGENTS.md", blank("comment_density")).check.kind).toBe("comment_density");
  });

  it("links quotes to the feature or thread they came from", () => {
    expect(linkOf("feature:FEAT-3")).toEqual({ name: "feature", id: "FEAT-3" });
    expect(linkOf("thread:issue:ABC-1")).toEqual({ name: "thread", id: "issue:ABC-1" });
    expect(linkOf(null)).toBeNull();
  });

  it("puts corrections no rule covers first", () => {
    expect(ordered([group("a", 5, true), group("b", 2, false), group("c", 3, false)]).map((g) => g.id)).toEqual(["c", "b", "a"]);
  });
});
