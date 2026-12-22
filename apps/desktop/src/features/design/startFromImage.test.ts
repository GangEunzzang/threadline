import type { FeatureView, ImageReady } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { agentGap, readyFeatures } from "./StartFromImage";

const ready = (over: Partial<ImageReady>): ImageReady => ({ agent: "claude_code", label: "Claude Code", installed: true, sees_images: true, able: [{ agent: "claude_code", label: "Claude Code" }], ...over });
const feature = (over: Partial<FeatureView>) => ({ id: "X-1", title: "x", spec_approved: true, last_run: null, shipped: null, parent: null, updated_ms: 1, ...over }) as FeatureView;

describe("starting a design from an image", () => {
  it("lets the image through when the feature's agent reads images", () => {
    expect(agentGap(ready({}), null)).toBeNull();
    expect(agentGap(undefined, null)).toBeNull();
  });

  it("names what is missing: the agent, its eyes, or any agent at all", () => {
    const other = [{ agent: "codex", label: "Codex" }];
    expect(agentGap(ready({ agent: "aider", installed: true, sees_images: false, able: other }), null)).toBe("blind");
    expect(agentGap(ready({ installed: false, able: other }), null)).toBe("notInstalled");
    expect(agentGap(ready({ installed: false, able: [] }), null)).toBe("none");
    expect(agentGap(ready({ agent: "aider", sees_images: false, able: [] }), null)).toBe("none");
  });

  it("is settled once another agent is picked for this design", () => {
    expect(agentGap(ready({ sees_images: false, able: [{ agent: "codex", label: "Codex" }] }), "codex")).toBeNull();
  });

  it("offers features with an approved spec that aren't running, shipped or workers, newest first", () => {
    const list = [
      feature({ id: "X-1", updated_ms: 1 }),
      feature({ id: "X-2", updated_ms: 5 }),
      feature({ id: "X-3", spec_approved: false }),
      feature({ id: "X-4", last_run: { running: true } as FeatureView["last_run"] }),
      feature({ id: "X-5", parent: "X-1" }),
      feature({ id: "X-6", shipped: {} as FeatureView["shipped"] }),
    ];
    expect(readyFeatures(list).map((f) => f.id)).toEqual(["X-2", "X-1"]);
  });
});
