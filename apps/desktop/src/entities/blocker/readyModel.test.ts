import type { ReadyItem, ReadyView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { asking, byHand, progressOf, ringOf, showsHere, sorted } from "./readyModel";

const item = (over: Partial<ReadyItem>): ReadyItem => ({ id: "docker", title: "Docker Desktop is off", detail: "", status: "needs_you", consent: true, fix: "Start Docker", command: "open -a 'Docker'", link: null, started_ms: null, wait_s: 120, output: "", ...over });
const view = (items: ReadyItem[], over: Partial<ReadyView> = {}): ReadyView => ({ goal: { kind: "all", scope: "all" }, phase: "asking", items, started_ms: 0, consented: false, error: null, ...over });

describe("get ready", () => {
  it("shows each status as a ring and fills it while starting", () => {
    expect(ringOf(item({ status: "ready" }))).toBe("done");
    expect(ringOf(item({ status: "waiting" }))).toBe("waiting");
    expect(progressOf(item({ status: "starting", started_ms: 0, wait_s: 100 }), 50_000)).toBeCloseTo(0.5);
    expect(progressOf(item({ status: "starting", started_ms: 0, wait_s: 100 }), 500_000)).toBe(0.95);
    expect(progressOf(item({ status: "ready", started_ms: 0 }), 50_000)).toBe(0);
  });

  it("puts what needs the person first", () => {
    const list = sorted([item({ id: "a", status: "ready" }), item({ id: "b", status: "starting" }), item({ id: "c" }), item({ id: "d", status: "waiting" })]);
    expect(list.map((i) => i.id)).toEqual(["c", "b", "d", "a"]);
  });

  it("asks once for the fixes that ask first, and leaves the rest to the person", () => {
    const v = view([item({}), item({ id: "port:3000", consent: true }), item({ id: "harness", command: null }), item({ id: "metro", status: "starting", consent: false })]);
    expect(asking(v).map((i) => i.id)).toEqual(["docker", "port:3000"]);
    expect(byHand(v).map((i) => i.id)).toEqual(["harness"]);
    expect(asking({ ...v, consented: true })).toEqual([]);
  });

  it("shows a feature's panel only on that feature", () => {
    const feature = view([], { goal: { kind: "feature", feature: "FEAT-1" } });
    expect(showsHere(feature, "FEAT-1")).toBe(true);
    expect(showsHere(feature, null)).toBe(false);
    expect(showsHere(view([]), null)).toBe(true);
    expect(showsHere(view([]), "FEAT-1")).toBe(false);
    expect(showsHere(null, null)).toBe(false);
  });
});
