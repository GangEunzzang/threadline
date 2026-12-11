import type { Connection } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { accountLine, initials, primaryAction } from "./connectModel";

const base: Connection = { service: "linear", state: "off", via: null, source: null, account: null, place: null, way: "browser", found: [], register: null, needs_server: false };

describe("primaryAction", () => {
  it("offers a sign-in already on this Mac first", () => {
    expect(primaryAction({ ...base, found: [{ id: "env:LINEAR_API_KEY", via: "env", source: "LINEAR_API_KEY" }] })).toEqual({ kind: "use", id: "env:LINEAR_API_KEY", source: "LINEAR_API_KEY" });
  });
  it("signs in, registers once, or shows a code", () => {
    expect(primaryAction(base)).toEqual({ kind: "sign_in" });
    expect(primaryAction({ ...base, way: "register" })).toEqual({ kind: "register" });
    expect(primaryAction({ ...base, service: "github", way: "code" })).toEqual({ kind: "code" });
  });
  it("reconnects an expired sign-in through the browser even with a found login", () => {
    expect(primaryAction({ ...base, state: "expired", found: [{ id: "x", via: "env", source: "X" }] })).toEqual({ kind: "sign_in" });
    expect(primaryAction({ ...base, state: "connected" })).toBeNull();
  });
});

describe("accountLine", () => {
  it("names the account, how and where", () => {
    const c: Connection = { ...base, state: "connected", via: "browser", account: { name: "Ada", login: "ada@acme.dev", avatar: null }, place: "Acme" };
    expect(accountLine(c, () => "Browser sign-in")).toEqual(["Ada (ada@acme.dev)", "Browser sign-in", "Acme"]);
    expect(accountLine({ ...c, place: "https://gitlab.com" }, () => "")).toEqual(["Ada (ada@acme.dev)"]);
  });
  it("makes initials", () => {
    expect(initials("Ada Lovelace")).toBe("AL");
    expect(initials("octo")).toBe("O");
    expect(initials("")).toBe("?");
  });
});
