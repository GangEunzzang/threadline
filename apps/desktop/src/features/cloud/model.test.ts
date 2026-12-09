import type { CloudProvider, CloudView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { costSoFar, dollars, sortProviders, upMinutes } from "./model";

const view = (over: Partial<CloudView> = {}): CloudView => ({
  provider: "codespaces",
  label: "GitHub Codespaces",
  machine: "2 cores",
  state: "ready",
  name: "tl-x",
  dir: "/w",
  region: null,
  cost_per_hour: 0.18,
  idle_min: 20,
  up_since_ms: 0,
  used_ms: 0,
  stopped_by: null,
  error: null,
  step: null,
  shell: null,
  pulled: null,
  started_ms: 0,
  ...over,
});

const provider = (id: string, ready: boolean, tested: boolean): CloudProvider => ({ id, label: id, machine: "", ready, reason: null, fix: null, cost_per_hour: null, free: false, tested });

describe("cloud model", () => {
  it("counts running time across stops and prices it by the hour", () => {
    const c = view({ used_ms: 30 * 60_000, up_since_ms: 1_000_000 });
    expect(upMinutes(c, 1_000_000 + 8 * 60_000)).toBe(38);
    expect(costSoFar(c, 1_000_000 + 30 * 60_000)).toBeCloseTo(0.18);
    expect(costSoFar(view({ cost_per_hour: null }), 5)).toBeNull();
  });

  it("stops the clock while the machine is stopped", () => {
    expect(upMinutes(view({ up_since_ms: null, used_ms: 120_000 }), 99_999_999)).toBe(2);
  });

  it("writes small amounts with cents", () => {
    expect(dollars(0.114)).toBe("$0.11");
    expect(dollars(12.4)).toBe("$12");
  });

  it("offers ready, tried providers first", () => {
    const sorted = sortProviders([provider("fly", false, false), provider("codespaces", false, false), provider("docker", true, true)]);
    expect(sorted.map((p) => p.id)).toEqual(["docker", "fly", "codespaces"]);
  });
});
