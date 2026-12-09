import type { EnvView, Release, ReleasesView, ReleaseStep } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { activeRelease, canRollBack, reached, stepMs } from "./model";

const step = (environment: string | null, state: ReleaseStep["state"], kind: ReleaseStep["kind"] = "deploy"): ReleaseStep => ({
  kind,
  environment,
  command: "c",
  production: environment === "production",
  state,
  started_ms: 10,
  finished_ms: state === "running" ? null : 40,
  log: "",
  smoke: [],
});
const release = (id: number, over: Partial<Release> = {}): Release => ({
  id,
  kind: "release",
  branch: "main",
  commit: `c${id}`,
  rollback_to: null,
  note: "",
  features: [],
  state: "done",
  steps: [step("staging", "passed"), step("production", "passed")],
  error: null,
  created_ms: id,
  approved_ms: null,
  finished_ms: null,
  ...over,
});
const env = (name: string, kind: EnvView["environment"]["kind"], live: string | null): EnvView => ({
  environment: { name, kind, deploy: "d", url: "" },
  live: null,
  live_commit: live,
  live_ms: null,
  url: "",
});
const view = (releases: Release[], live: string | null): ReleasesView => ({
  config: { environments: [] },
  environments: [env("staging", "staging", null), env("production", "production", live)],
  releases,
  branches: ["main"],
  smoke_screens: 0,
});

describe("releases", () => {
  it("rolls back only to code that reached production and isn't live", () => {
    const old = release(1);
    const current = release(2);
    const stagedOnly = release(3, { steps: [step("staging", "passed"), step("production", "skipped")] });
    const v = view([stagedOnly, current, old], "c2");
    expect(canRollBack(old, v)).toBe(true);
    expect(canRollBack(current, v)).toBe(false);
    expect(canRollBack(stagedOnly, v)).toBe(false);
    expect(canRollBack(release(4, { kind: "preview" }), v)).toBe(false);
  });

  it("holds rollbacks while a release is under way", () => {
    const waiting = release(5, { state: "waiting_for_user", steps: [step("staging", "passed"), step("production", "waiting")] });
    const v = view([waiting, release(2), release(1)], "c2");
    expect(activeRelease(v)?.id).toBe(5);
    expect(canRollBack(release(1), v)).toBe(false);
  });

  it("lists where a release went and how long a step took", () => {
    expect(reached(release(1, { steps: [step(null, "passed", "build"), step("staging", "passed"), step("production", "failed")] }))).toEqual(["staging"]);
    expect(stepMs(step("staging", "running"), 100)).toBe(90);
    expect(stepMs({ ...step("staging", "waiting"), started_ms: null })).toBeNull();
  });
});
