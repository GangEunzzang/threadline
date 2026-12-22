import type { AppNote, NoteAnchor } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { anchorLabel, composerPlace, groupNotes, pageKey, pinList, placeIn, readAnchor } from "./model";

const anchor = (over: Partial<NoteAnchor> = {}): NoteAnchor => ({ selector: "main > button.pay", tag: "button", text: "Pay now", rect: { x: 100, y: 200, width: 120, height: 40 }, scroll_x: 0, scroll_y: 0, viewport_width: 1280, viewport_height: 800, url: "http://localhost:5173/cart", source: null, component: null, ...over });
const note = (id: number, over: Partial<AppNote> = {}): AppNote => ({ id, text: `note ${id}`, anchor: anchor(), surface: "browser", shot: null, at_ms: id, sent_ms: null, resolved_ms: null, ...over });

describe("groupNotes", () => {
  it("splits waiting, sent and resolved, newest first", () => {
    const g = groupNotes([note(1), note(2, { sent_ms: 5 }), note(3), note(4, { sent_ms: 5, resolved_ms: 9 }), note(5, { resolved_ms: 9 })]);
    expect(g.open.map((n) => n.id)).toEqual([3, 1]);
    expect(g.sent.map((n) => n.id)).toEqual([2]);
    expect(g.resolved.map((n) => n.id)).toEqual([5, 4]);
  });
});

describe("anchorLabel", () => {
  it("names the element by its last selector step and its words", () => {
    expect(anchorLabel(anchor())).toBe("button.pay “Pay now”");
    expect(anchorLabel(anchor({ text: "" }))).toBe("button.pay");
    expect(anchorLabel(anchor({ selector: "#total", text: "A very long line of words that goes on and on" }))).toBe("#total “A very long line of words th…”");
  });
});

describe("pageKey", () => {
  it("ignores the host, the query and a trailing slash", () => {
    expect(pageKey("http://localhost:5173/cart/?x=1#top")).toBe("/cart");
    expect(pageKey("http://127.0.0.1:49152/cart")).toBe("/cart");
    expect(pageKey("http://localhost:5173")).toBe("/");
    expect(pageKey("/settings/")).toBe("/settings");
  });
});

describe("placeIn", () => {
  const page = { width: 1280, height: 800 };
  it("turns a page rectangle into percentages of the picture", () => {
    expect(placeIn({ x: 128, y: 80, width: 256, height: 40 }, page)).toEqual({ left: 10, top: 10, width: 20, height: 5 });
  });
  it("clips to the picture and drops what is outside it", () => {
    expect(placeIn({ x: -64, y: 760, width: 128, height: 80 }, page)).toEqual({ left: 0, top: 95, width: 5, height: 5 });
    expect(placeIn({ x: 0, y: 900, width: 100, height: 20 }, page)).toBeNull();
    expect(placeIn({ x: 0, y: 0, width: 10, height: 10 }, { width: 0, height: 0 })).toBeNull();
  });
});

describe("composerPlace", () => {
  it("opens below the element, or above when it is low on the page", () => {
    expect(composerPlace({ left: 10, top: 10, width: 20, height: 5 })).toEqual({ left: 10, top: 16.5, bottom: null });
    expect(composerPlace({ left: 90, top: 80, width: 8, height: 5 })).toEqual({ left: 58, top: null, bottom: 21.5 });
  });
});

describe("pinList", () => {
  it("lists the notes that are still open with the page each is on", () => {
    expect(pinList([note(1), note(2, { resolved_ms: 3 }), note(3, { sent_ms: 2, anchor: anchor({ url: "http://localhost:5173/" }) })])).toEqual([
      { id: 1, selector: "main > button.pay", text: "Pay now", tag: "button", path: "/cart" },
      { id: 3, selector: "main > button.pay", text: "Pay now", tag: "button", path: "/" },
    ]);
  });
});

describe("readAnchor", () => {
  it("reads the picker's message and ignores anything else", () => {
    const got = readAnchor({ threadline: "note-picked", token: "t1", anchor: { ...anchor({ source: "src/Cart.tsx:4", component: "Cart" }), rect: { x: 1.4, y: 2.6, width: 10, height: -3 } } });
    expect(got?.token).toBe("t1");
    expect(got?.anchor.rect).toEqual({ x: 1, y: 3, width: 10, height: 0 });
    expect(got?.anchor.source).toBe("src/Cart.tsx:4");
    expect(readAnchor({ threadline: "picked", selector: "#a" })).toBeNull();
    expect(readAnchor({ threadline: "note-picked", token: "t", anchor: { selector: 3 } })).toBeNull();
    expect(readAnchor(null)).toBeNull();
  });
});
