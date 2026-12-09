import type { FeatureView } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { isUnread, useInbox } from "./inbox";
import type { Need } from "./needs";

const f = { id: "FEAT-1", asked: null } as unknown as FeatureView;
const failed: Need = { kind: "failed", text: "Checks failed", action: "See checks", tab: "checks" };

describe("inbox reads", () => {
  it("is unread until opened, can be marked unread, and a new need is unread again", () => {
    const inbox = useInbox.getState();
    expect(isUnread(useInbox.getState().reads, "/r", f, failed)).toBe(true);
    inbox.markRead("/r", f, failed);
    expect(isUnread(useInbox.getState().reads, "/r", f, failed)).toBe(false);
    expect(isUnread(useInbox.getState().reads, "/other", f, failed)).toBe(true);
    inbox.markUnread("/r", "FEAT-1");
    expect(isUnread(useInbox.getState().reads, "/r", f, failed)).toBe(true);
    inbox.markRead("/r", f, failed);
    expect(isUnread(useInbox.getState().reads, "/r", f, { ...failed, text: "CI checks failed on the pull request" })).toBe(true);
  });
});
