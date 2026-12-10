import type { BlockerView, MapRun } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { phase, providerProbe, runText, shows } from "./model";

const view = (over: Partial<BlockerView>): BlockerView => ({
  blocker: { id: "docker", title: "Docker Desktop is off", detail: "", fixes: [], probe: { kind: "docker" } },
  state: { kind: "stopped" },
  cleared: false,
  fixing: null,
  auto: false,
  wait_s: 180,
  ...over,
});
const fix = (over: Partial<NonNullable<BlockerView["fixing"]>>) => ({ label: "Start Docker", command: 'open -a "Docker"', started_ms: 1_000, running: false, ok: true, output: "", ...over });

describe("blocker cards", () => {
  it("asks first, waits while the fix works, and says when it never took", () => {
    expect(phase(view({}), 0)).toBe("ask");
    expect(phase(view({ fixing: fix({ running: true, ok: null }) }), 5_000)).toBe("fixing");
    expect(phase(view({ fixing: fix({}) }), 60_000)).toBe("fixing");
    expect(phase(view({ fixing: fix({}) }), 200_000)).toBe("stuck");
    expect(phase(view({ fixing: fix({ ok: false }) }), 2_000)).toBe("failed");
    expect(phase(view({ cleared: true, fixing: fix({}) }), 2_000)).toBe("cleared");
  });

  it("a blocker without a probe clears when its command succeeds", () => {
    const b = { id: "dev-build", title: "The dev build isn’t installed", detail: "", fixes: [], probe: null };
    expect(phase(view({ blocker: b, fixing: fix({ running: true, ok: null }) }), 2_000)).toBe("fixing");
    expect(phase(view({ blocker: b, fixing: fix({ ok: false }) }), 2_000)).toBe("failed");
  });

  it("shows what a fix runs or opens", () => {
    expect(shows({ kind: "open_app", app: "Docker" })).toBe('open -a "Docker"');
    expect(shows({ kind: "command", command: "brew install --cask docker" })).toBe("brew install --cask docker");
  });

  it("looks for blockers in the output and the failed steps", () => {
    const run = { output: "exit 1", steps: [{ status: "fail", detail: "Docker가 꺼져 있음" }, { status: "pass", detail: "fine" }] } as unknown as MapRun;
    expect(runText(run)).toBe("exit 1\nDocker가 꺼져 있음");
  });

  it("gives only Docker, which runs on this Mac, a card in the cloud picker", () => {
    expect(providerProbe({ id: "docker", ready: false })).toEqual({ kind: "docker" });
    expect(providerProbe({ id: "docker", ready: true })).toBeNull();
    expect(providerProbe({ id: "fly", ready: false })).toBeNull();
  });
});
