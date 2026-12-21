import { QueryClient, QueryObserver } from "@tanstack/react-query";
import type { EventKind } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { keys } from "../shared/queryKeys";
import { applyDaemonEvent, reread } from "./sync";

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

describe("workers", () => {
  it("rereads the Workers view on every tool call, so its activity is live", () => {
    const client = new QueryClient();
    client.setQueryData(keys.workers("/r", "FEAT-1"), { lead: null, workers: [], log: [] });
    applyDaemonEvent(client, { kind: "thread", repo: "/r", event: { seq: 1, feature_id: "FEAT-2", at_ms: 0, v: 1, kind: { type: "agent_tool", run_id: "r1", tool: "Read", target: "src/a.ts" } } });
    expect(client.getQueryState(keys.workers("/r", "FEAT-1"))?.isInvalidated).toBe(true);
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

describe("the thread while it loads", () => {
  it("loads the thread again when an event lands during a load, so the event isn't lost", async () => {
    const client = new QueryClient();
    const key = keys.thread("/r", "FEAT-1");
    let calls = 0;
    let release: (v: unknown[]) => void = () => undefined;
    const observer = new QueryObserver(client, { queryKey: key, staleTime: Infinity, queryFn: () => (calls++ === 0 ? new Promise<unknown[]>((r) => (release = r)) : Promise.resolve([{ seq: 2 }])) });
    const off = observer.subscribe(() => undefined);
    await new Promise((r) => setTimeout(r, 0));
    applyDaemonEvent(client, { kind: "thread", repo: "/r", event: { seq: 2, feature_id: "FEAT-1", at_ms: 0, v: 1, kind: { type: "run_finished", run_id: "r1", ok: true, summary: "" } as EventKind } });
    release([]);
    await new Promise((r) => setTimeout(r, 10));
    expect(calls).toBe(2);
    expect(client.getQueryData(key)).toEqual([{ seq: 2 }]);
    off();
  });
});

describe("a list while it first loads", () => {
  it("loads the Done inbox again when work ends during its first load, so the newest result isn't missed", async () => {
    const client = new QueryClient();
    const key = keys.workFinished("/r");
    let calls = 0;
    let release: (v: unknown[]) => void = () => undefined;
    const observer = new QueryObserver(client, { queryKey: key, staleTime: Infinity, queryFn: () => (calls++ === 0 ? new Promise<unknown[]>((r) => (release = r)) : Promise.resolve([{ key: "FEAT-1#4" }, { key: "FEAT-2#4" }])) });
    const off = observer.subscribe(() => undefined);
    await new Promise((r) => setTimeout(r, 0));
    const finished = (feature_id: string) => applyDaemonEvent(client, { kind: "thread", repo: "/r", event: { seq: 4, feature_id, at_ms: 0, v: 1, kind: { type: "run_finished", run_id: "r1", ok: false, summary: "" } as EventKind } });
    finished("FEAT-1");
    finished("FEAT-2");
    release([{ key: "FEAT-1#4" }]);
    await new Promise((r) => setTimeout(r, 10));
    expect(calls).toBe(2);
    expect(client.getQueryData(key)).toEqual([{ key: "FEAT-1#4" }, { key: "FEAT-2#4" }]);
    off();
  });
});

describe("everything read again", () => {
  it("loads a first load in flight again, so an answer read before the language changed doesn't stay", async () => {
    const client = new QueryClient();
    const key = keys.feature("/r", "FEAT-1");
    let calls = 0;
    let release: (v: string) => void = () => undefined;
    const observer = new QueryObserver(client, { queryKey: key, staleTime: Infinity, queryFn: () => (calls++ === 0 ? new Promise<string>((r) => (release = r)) : Promise.resolve("승인됨")) });
    const off = observer.subscribe(() => undefined);
    await new Promise((r) => setTimeout(r, 0));
    reread(client);
    release("Approved");
    await new Promise((r) => setTimeout(r, 10));
    expect(client.getQueryData(key)).toBe("승인됨");
    off();
  });
});
