import { expect, it } from "vitest";
import { findRanges } from "./find";

it("finds every match in reading order, ignoring case and skipped parts", () => {
  const root = document.createElement("div");
  root.innerHTML = "<p>Add a <b>Coupon</b> field</p><p>coupon codes, more coupons</p><div data-find-skip><p>coupon in the composer</p></div>";
  const ranges = findRanges(root, "coupon");
  expect(ranges.map((r) => r.toString())).toEqual(["Coupon", "coupon", "coupon"]);
  expect(findRanges(root, "  ")).toEqual([]);
  expect(findRanges(root, "missing")).toEqual([]);
});
