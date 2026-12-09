import type { StackEntry } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { badgeOf, stackNote } from "./stack";
import { prNumber } from "../../shared/hosts";
import { readable } from "./commentText";

const entry = (id: string, on: string, state: StackEntry["state"], current = false): StackEntry => ({ id: id as StackEntry["id"], title: id, on, url: null, state, current, draft: false, auto_merge: false, checks: null });

describe("stackNote", () => {
  it("says the open feature moves when the one below merges", () => {
    const list = [entry("FEAT-3", "FEAT-2", "not_shipped"), entry("FEAT-2", "FEAT-1", "open", true), entry("FEAT-1", "main", "open")];
    expect(stackNote(list)).toEqual({ kind: "parent", parent: "FEAT-1", base: "main" });
  });

  it("talks about the one on top when nothing is below", () => {
    const list = [entry("FEAT-2", "FEAT-1", "open"), entry("FEAT-1", "main", "open", true)];
    expect(stackNote(list)).toEqual({ kind: "child", child: "FEAT-2", base: "main" });
  });

  it("is quiet for a feature alone", () => {
    expect(stackNote([entry("FEAT-1", "main", "open", true)])).toBeNull();
  });
});

describe("badgeOf", () => {
  it("prefers draft, then auto-merge, over open", () => {
    const open = entry("FEAT-1", "main", "open");
    expect(badgeOf(open)).toBe("open");
    expect(badgeOf({ ...open, auto_merge: true })).toBe("auto");
    expect(badgeOf({ ...open, draft: true, auto_merge: true })).toBe("draft");
    expect(badgeOf({ ...entry("FEAT-1", "main", "merged"), draft: true })).toBe("merged");
  });
});

describe("readable", () => {
  it("drops hidden HTML comments bots leave", () => {
    expect(readable("<!-- a -->\n\n\n\nReview skipped\n<!-- b:\nc -->")).toBe("Review skipped");
    expect(readable("Plain")).toBe("Plain");
    expect(readable("> ## Review skipped\n> \n> <details><summary>Run</summary>\n> Done")).toBe("## Review skipped\n\nRun\nDone");
    expect(readable("Keep > this\n> > and this")).toBe("Keep > this\nand this");
  });
});

describe("prNumber", () => {
  it("reads every host's link", () => {
    expect(prNumber("https://github.com/o/r/pull/7")).toBe("#7");
    expect(prNumber("https://gitlab.com/g/r/-/merge_requests/8")).toBe("!8");
    expect(prNumber("https://bitbucket.org/w/r/pull-requests/9")).toBe("#9");
    expect(prNumber("https://dev.azure.com/o/p/_git/r/pullrequest/10")).toBe("#10");
    expect(prNumber("http://localhost:3999/you/shop/pulls/1")).toBe("#1");
    expect(prNumber(null)).toBeNull();
  });
});
