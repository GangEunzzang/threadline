import { describe, expect, it } from "vitest";
import { plainText } from "./plainText";

describe("plainText", () => {
  it("drops the marks and keeps the words", () => {
    expect(plainText("## Problem\n\n- [ ] `orders.export()` returns **all** rows\n- [x] *(recommended)* keep `snake_case`")).toBe("Problem orders.export() returns all rows (recommended) keep snake_case");
  });

  it("keeps the lines when asked and removes fences and the blocks meant for Threadline", () => {
    expect(plainText("Run it:\n```sh\npnpm test\n```\n[the guide](docs/guide.md)\n```questions\n[]\n```", { oneLine: false })).toBe("Run it:\npnpm test\nthe guide");
  });

  it("leaves snake_case and a lone asterisk alone", () => {
    expect(plainText("a_b_c * d")).toBe("a_b_c * d");
  });
});
