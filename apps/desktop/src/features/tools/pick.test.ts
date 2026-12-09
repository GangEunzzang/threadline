import { describe, expect, it } from "vitest";
import { cropRect, readPicked, shotSize } from "./pick";

const msg = {
  threadline: "picked",
  selector: "#save",
  tag: "button",
  text: "Save",
  box: { x: 100.4, y: 50, width: 80, height: 30 },
  scroll: { x: 0, y: 400 },
  viewport: { width: 1024, height: 600 },
  url: "http://localhost:5501/orders",
};

describe("element picking", () => {
  it("reads only picker messages", () => {
    expect(readPicked({ threadline: "ready" })).toBeNull();
    expect(readPicked("hi")).toBeNull();
    const p = readPicked(msg);
    expect(p?.box.x).toBe(100);
    expect(p?.selector).toBe("#save");
    expect(p?.png).toBeNull();
    expect(readPicked({ ...msg, png: "data:image/png;base64,iVBOR" })?.png).toBe("iVBOR");
    expect(readPicked({ ...msg, png: "javascript:alert(1)" })?.png).toBeNull();
  });

  it("shoots a window tall enough for a scrolled element and crops around it", () => {
    const p = readPicked(msg)!;
    expect(shotSize(p)).toEqual({ width: 1024, height: 600 });
    const tall = { ...p, box: { ...p.box, y: 500 } };
    expect(shotSize(tall).height).toBe(400 + 500 + 30 + 16);
    expect(cropRect(p, { width: 1024, height: 1000 })).toEqual({ x: 88, y: 438, width: 104, height: 54 });
    expect(cropRect({ ...p, box: { x: 0, y: 0, width: 2000, height: 10 }, scroll: { x: 0, y: 0 } }, { width: 1024, height: 600 })).toEqual({ x: 0, y: 0, width: 1024, height: 22 });
  });
});
