import { QueryClient } from "@tanstack/react-query";
import type { EventKind } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { keys } from "../shared/queryKeys";
import { applyDaemonEvent } from "./sync";

function stale(kind: EventKind) {
  const client = new QueryClient();
  client.setQueryData(keys.file("/r", "FEAT-1", "src/a.ts"), { version: "1" });
  applyDaemonEvent(client, { kind: "thread", repo: "/r", event: { seq: 1, feature_id: "FEAT-1", at_ms: 0, v: 1, kind } });
  return client.getQueryState(keys.file("/r", "FEAT-1", "src/a.ts"))?.isInvalidated;
}

describe("daemon events and open files", () => {
  it("rereads open files when the agent writes, not when it only reads", () => {
    expect(stale({ type: "agent_tool", run_id: "r1", tool: "Edit", target: "src/a.ts" })).toBe(true);
    expect(stale({ type: "agent_tool", run_id: "r1", tool: "Read", target: "src/a.ts" })).toBe(false);
    expect(stale({ type: "files_changed", run_id: "r1", files: [] })).toBe(true);
  });
});

describe("plugin events", () => {
  it("rereads the plugin list when a plugin changes", () => {
    const client = new QueryClient();
    client.setQueryData(keys.plugins, []);
    applyDaemonEvent(client, { kind: "plugins" });
    expect(client.getQueryState(keys.plugins)?.isInvalidated).toBe(true);
  });
});

describe("finished work", () => {
  it("rereads the Done inbox when work ends, not on every agent message", () => {
    const ended = (kind: EventKind) => {
      const client = new QueryClient();
      client.setQueryData(keys.workFinished("/r"), []);
      applyDaemonEvent(client, { kind: "thread", repo: "/r", event: { seq: 1, feature_id: "FEAT-1", at_ms: 0, v: 1, kind } });
      return client.getQueryState(keys.workFinished("/r"))?.isInvalidated;
    };
    expect(ended({ type: "checks_finished", command: "npm test", ok: true, output: "", duration_ms: 1 })).toBe(true);
    expect(ended({ type: "pr_merged", url: "u" })).toBe(true);
    expect(ended({ type: "agent_text", run_id: "r1", text: "hi" } as EventKind)).toBe(false);
  });
});
