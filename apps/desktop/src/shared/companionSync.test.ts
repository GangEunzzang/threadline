import { describe, expect, it, vi } from "vitest";

vi.mock("@threadline/api-client", () => ({ call: vi.fn(() => Promise.resolve(null)) }));

import { call } from "@threadline/api-client";
import { companionPrefs, keepCompanionInSync, ALLOW_COMMANDS_KEY } from "./companionSync";
import { muteKey, useNotifyPrefs } from "./notifyPrefs";

describe("phone follows the Mac", () => {
  it("sends the command permission, notification switch and mutes, and again when they change", () => {
    localStorage.setItem(ALLOW_COMMANDS_KEY, "false");
    useNotifyPrefs.getState().update({ enabled: true, muted: [] });
    expect(companionPrefs()).toEqual({ allow_commands: false, notify: true, muted: [] });
    const stop = keepCompanionInSync();
    expect(call).toHaveBeenLastCalledWith("companion.set", { allow_commands: false, notify: true, muted: [] });
    useNotifyPrefs.getState().toggleMute(muteKey("/r", "FEAT-2"));
    expect(call).toHaveBeenLastCalledWith("companion.set", { allow_commands: false, notify: true, muted: ["/r#FEAT-2"] });
    stop();
  });
});
