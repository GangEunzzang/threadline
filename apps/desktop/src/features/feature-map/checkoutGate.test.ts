import { describe, expect, it } from "vitest";
import type { CheckoutView } from "@threadline/api-client";
import { shouldAsk } from "./checkoutGate";

const view = (over: Partial<CheckoutView>): CheckoutView => ({ branch: null, against: "origin/master", behind: 20, dirty: false, offline: false, ...over });

describe("checking the checkout before a run", () => {
  it("asks when the code is behind, until the person runs anyway at that point", () => {
    expect(shouldAsk(view({}), null)).toBe(true);
    expect(shouldAsk(view({}), "origin/master:20")).toBe(false);
    expect(shouldAsk(view({ behind: 21 }), "origin/master:20")).toBe(true);
  });

  it("doesn't ask when up to date, unknown or with nothing to compare with", () => {
    expect(shouldAsk(view({ behind: 0 }), null)).toBe(false);
    expect(shouldAsk(null, null)).toBe(false);
    expect(shouldAsk(view({ against: null }), null)).toBe(false);
  });
});
