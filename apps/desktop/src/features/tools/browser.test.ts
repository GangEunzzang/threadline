import { describe, expect, it } from "vitest";
import { addEntry, customSize, errorsMessage, KEEP_ENTRIES, readConsole, readLocation, rotate, toApp, toProxy, type ConsoleEntry } from "./browser";

describe("preview browser", () => {
  it("keeps custom sizes in range and rotates", () => {
    expect(customSize("390", "844")).toEqual({ id: "custom", width: 390, height: 844 });
    expect(customSize("50", "9000")).toEqual({ id: "custom", width: 200, height: 4000 });
    expect(customSize("x", "1")).toBeNull();
    expect(rotate({ id: "phone", width: 390, height: 844 })).toEqual({ id: "phone", width: 844, height: 390 });
  });

  it("reads console lines and caps the list", () => {
    expect(readConsole({ threadline: "console", level: "error", text: "boom", source: "a.ts:3" })).toEqual({ level: "error", text: "boom", source: "a.ts:3" });
    expect(readConsole({ threadline: "console", level: "debug", text: "x" })?.level).toBe("log");
    expect(readConsole({ threadline: "picked" })).toBeNull();
    let list: ConsoleEntry[] = [];
    for (let i = 0; i < KEEP_ENTRIES + 5; i++) list = addEntry(list, { level: "log", text: String(i), source: "" });
    expect(list).toHaveLength(KEEP_ENTRIES);
    expect(list[list.length - 1]?.n).toBe(KEEP_ENTRIES + 5);
  });

  it("maps addresses between the proxy and the app", () => {
    const proxy = "http://localhost:5501/";
    const app = "http://localhost:5173";
    expect(readLocation({ threadline: "location", url: "http://localhost:5501/cart" })).toBe("http://localhost:5501/cart");
    expect(toApp("http://localhost:5501/cart?x=1", proxy, app)).toBe("http://localhost:5173/cart?x=1");
    expect(toProxy("/cart", proxy, app)).toBe("http://localhost:5501/cart");
    expect(toProxy("localhost:5173/account", proxy, app)).toBe("http://localhost:5501/account");
    expect(toProxy("https://example.com", proxy, app)).toBeNull();
  });

  it("writes the errors for the agent", () => {
    const entries: ConsoleEntry[] = [
      { n: 1, level: "log", text: "ok", source: "" },
      { n: 2, level: "error", text: "POST /api/cart 422 — {\"error\":\"code_expired\"}", source: "network" },
    ];
    expect(errorsMessage(entries, "http://localhost:5173/cart", "Errors in the preview at")).toBe(
      'Errors in the preview at http://localhost:5173/cart\n\n- POST /api/cart 422 — {"error":"code_expired"} (network)',
    );
  });
});
