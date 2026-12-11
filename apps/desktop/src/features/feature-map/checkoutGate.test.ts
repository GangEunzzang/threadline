import { describe, expect, it } from "vitest";
import type { CheckoutView } from "@threadline/api-client";
import { catchesUp, shouldAsk } from "./checkoutGate";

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

describe("catching up before a run", () => {
  const on = { fix_without_asking: true, install_without_asking: false };
  it("moves a clean checkout that is behind when the setting is on", () => {
    expect(catchesUp(view({}), on)).toBe(true);
    expect(catchesUp(view({}), undefined)).toBe(true);
  });

  it("leaves it to the card when the setting is off, the tree is dirty or it's up to date", () => {
    expect(catchesUp(view({}), { ...on, fix_without_asking: false })).toBe(false);
    expect(catchesUp(view({ dirty: true }), on)).toBe(false);
    expect(catchesUp(view({ behind: 0 }), on)).toBe(false);
    expect(catchesUp(null, on)).toBe(false);
  });
});
