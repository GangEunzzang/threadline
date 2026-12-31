import type { Finished } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { due, FRESH, goodWork, later } from "./star";

const item = (kind: Finished["kind"], ok = true): Finished => ({ key: kind, kind, feature: null, title: "", ok, end: null, at_ms: 0, url: null, detail: "" });

describe("asking for a star", () => {
  it("counts builds and pull requests that went well", () => {
    expect(goodWork([item("build"), item("build", false), item("merged"), item("pr_opened"), item("map_run"), item("checks")])).toBe(3);
  });

  it("waits for three finished pieces of work", () => {
    expect(due(FRESH, 2, 0)).toBe(false);
    expect(due(FRESH, 3, 0)).toBe(true);
  });

  it("rests two weeks and until twice the work after Later", () => {
    const day = 24 * 60 * 60 * 1000;
    const ask = later(5, 0);
    expect(due(ask, 10, 13 * day)).toBe(false);
    expect(due(ask, 9, 15 * day)).toBe(false);
    expect(due(ask, 10, 15 * day)).toBe(true);
  });

  it("never asks again once done", () => {
    expect(due({ ...FRESH, done: true }, 100, Date.now())).toBe(false);
  });
});
