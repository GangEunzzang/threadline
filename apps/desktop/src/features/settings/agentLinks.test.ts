import { describe, expect, it } from "vitest";
import type { AgentLink } from "@threadline/api-client";
import { linkState } from "./agentLinks";

const link = (over: Partial<AgentLink>): AgentLink => ({ id: "codex", name: "Codex", found: true, connected: false, current: false, config: "/h/.codex/config.toml", guide: null, guide_installed: false, error: null, ...over });

describe("linkState", () => {
  it("offers Connect only for agents on this Mac", () => {
    expect(linkState(link({ found: false }))).toBe("absent");
    expect(linkState(link({}))).toBe("ready");
  });
  it("tells a current entry from one that runs another copy", () => {
    expect(linkState(link({ connected: true, current: true }))).toBe("connected");
    expect(linkState(link({ connected: true, current: false }))).toBe("outdated");
    expect(linkState(link({ found: false, connected: true, current: true }))).toBe("connected");
  });
});
