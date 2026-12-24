import type { LinkedStatus } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { stateOf } from "./linkedState";

const status = (shipped: Partial<NonNullable<LinkedStatus["link"]["shipped"]>> | null, extra: Partial<LinkedStatus> = {}): LinkedStatus => ({
  link: {
    repo: "/c/web",
    name: "web",
    folder: "/c/web/.threadline/worktrees/api-FEAT-1",
    branch: "thread/feat-1",
    base: "b",
    from: null,
    kind: "ui",
    checks: null,
    shipped: shipped && { commit: "c", url: null, at_ms: 0, merged: false, closed: false, pending: false, failing: [], ...shipped },
  },
  files: [],
  error: null,
  check_command: null,
  place: 1,
  ...extra,
});

describe("linked repository state", () => {
  it("follows the pull request once there is one", () => {
    expect(stateOf(status({ url: "u", failing: ["ci"] }), false).key).toBe("prFailing");
    expect(stateOf(status({ url: "u", pending: true }), false).key).toBe("prRunning");
    expect(stateOf(status({ url: "u", merged: true }), false).key).toBe("prMerged");
    expect(stateOf(status({ url: "u" }), false).key).toBe("prOpen");
    expect(stateOf(status({ url: null }), false).key).toBe("merged");
  });

  it("shows the work before shipping", () => {
    expect(stateOf(status(null), true).key).toBe("working");
    expect(stateOf(status(null), false).key).toBe("noChanges");
    expect(stateOf(status(null, { files: [{ path: "a", added: 1, removed: 0 }] }), false).key).toBe("done");
    expect(stateOf(status(null, { error: "gone" }), false).key).toBe("folderGone");
  });
});
