import { describe, expect, it } from "vitest";
import { allowRule } from "./allowRule";

describe("allowRule", () => {
  it("reads a command prefix and an exact command", () => {
    expect(allowRule("Bash(.:*)")).toEqual({ kind: "prefix", value: "." });
    expect(allowRule("Bash(pnpm test:*)")).toEqual({ kind: "prefix", value: "pnpm test" });
    expect(allowRule("Bash(git status)")).toEqual({ kind: "exact", value: "git status" });
  });
  it("reads a server and one of its tools", () => {
    expect(allowRule("mcp__github")).toEqual({ kind: "server", server: "github" });
    expect(allowRule("mcp__github__create_issue")).toEqual({ kind: "tool", server: "github", tool: "create_issue" });
  });
  it("keeps any other tool by name", () => {
    expect(allowRule("Read(docs/**)")).toEqual({ kind: "other", tool: "Read", value: "docs/**" });
    expect(allowRule("WebFetch")).toEqual({ kind: "other", tool: "WebFetch", value: null });
  });
});
