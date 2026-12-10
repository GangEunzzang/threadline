import type { ResourceItem } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { bytes, cpu, groups, memoryShare } from "./format";

const item = (over: Partial<ResourceItem>): ResourceItem => ({
  id: "x",
  repo: "/r",
  repo_name: "r",
  feature: null,
  title: null,
  kind: "agent",
  label: "",
  cpu: 0,
  memory: 0,
  processes: 1,
  state: "idle",
  idle_ms: null,
  asleep_since_ms: null,
  session: null,
  ...over,
});

describe("resources", () => {
  it("formats sizes and CPU", () => {
    expect(bytes(512)).toBe("512 B");
    expect(bytes(3 * 1024 ** 2)).toBe("3 MB");
    expect(bytes(3.94 * 1024 ** 3)).toBe("3.9 GB");
    expect(cpu(3.25)).toBe("3.3%");
    expect(cpu(131.4)).toBe("131%");
    expect(memoryShare(14.6, 18)).toBe(81);
    expect(memoryShare(1, 0)).toBe(0);
  });

  it("groups parts by feature, working first and the background service last", () => {
    const list = groups([
      item({ id: "daemon", kind: "daemon", cpu: 1, memory: 50 }),
      item({ id: "a", feature: "FEAT-1", title: "Coupons", kind: "preview", memory: 100, state: "idle" }),
      item({ id: "b", feature: "FEAT-2", title: "Alerts", kind: "agent", cpu: 30, memory: 900, state: "working" }),
      item({ id: "c", feature: "FEAT-1", title: "Coupons", kind: "agent_pane", memory: 400, state: "asleep" }),
    ]);
    expect(list.map((g) => g.key)).toEqual(["/r#FEAT-2", "/r#FEAT-1", "daemon"]);
    expect(list[1]).toMatchObject({ memory: 500, state: "idle" });
    expect(list[1]?.items.map((i) => i.id)).toEqual(["a", "c"]);
  });
});
