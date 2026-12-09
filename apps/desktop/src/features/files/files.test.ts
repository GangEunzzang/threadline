import { describe, expect, it } from "vitest";
import { withRefs, fileLabel, type FileRef } from "../../shared/composerRefs";
import { detectDelimiter, parseCsv } from "./csv";
import { languageOf } from "./languages";
import { dirtyKey, featureKey, marked, parseQuery, useFiles, viewerFor } from "./model";

describe("quick open queries", () => {
  it("reads a path with a line, or a bare line", () => {
    expect(parseQuery("cart sum")).toEqual({ query: "cart sum", line: null });
    expect(parseQuery("src/a.ts:12")).toEqual({ query: "src/a.ts", line: 12 });
    expect(parseQuery("src/a.ts:12:4")).toEqual({ query: "src/a.ts", line: 12 });
    expect(parseQuery(":40")).toEqual({ query: "", line: 40 });
  });

  it("marks the matched characters of a file name", () => {
    expect(marked("CartSummary.tsx", [9, 13, 14], 9)).toEqual([
      { text: "C", on: true },
      { text: "art", on: false },
      { text: "Su", on: true },
      { text: "mmary.tsx", on: false },
    ]);
  });
});

describe("viewers", () => {
  it("picks a viewer by kind and extension", () => {
    expect(viewerFor("docs/flow.mmd", "text")).toBe("mermaid");
    expect(viewerFor("README.md", "text")).toBe("markdown");
    expect(viewerFor("reports/orders.csv", "text")).toBe("csv");
    expect(viewerFor("a.tsx", "text")).toBe("code");
    expect(viewerFor("guide.pdf", "pdf")).toBe("pdf");
    expect(viewerFor("logo.png", "image")).toBe("image");
  });

  it("knows common languages", () => {
    expect(languageOf("web/cart/CouponField.tsx")?.name).toBe("TypeScript React");
    expect(languageOf("api/rules.py")?.name).toBe("Python");
    expect(languageOf("Dockerfile")?.name).toBe("Dockerfile");
    expect(languageOf("notes.txt")).toBeNull();
  });

  it("parses CSV with quotes, line breaks and a BOM", () => {
    const text = '﻿order_id,total,code\n10482,42.90,"SPRING,10"\r\n10483,18.00,"say ""hi""\nthere"\n';
    expect(detectDelimiter(text, "orders.csv")).toBe(",");
    expect(parseCsv(text, ",")).toEqual([
      ["order_id", "total", "code"],
      ["10482", "42.90", "SPRING,10"],
      ["10483", "18.00", 'say "hi"\nthere'],
    ]);
    expect(detectDelimiter("a;b;c\n1;2;3", "x.csv")).toBe(";");
    expect(detectDelimiter("a,b", "x.tsv")).toBe("\t");
  });
});

describe("open files", () => {
  it("keeps tabs per feature, opens parents and keeps unsaved tabs open", () => {
    const key = featureKey("/repo", "FEAT-1");
    const s = useFiles.getState();
    s.open(key, "web/cart/CartSummary.tsx");
    s.open(key, "README.md", 4);
    let f = useFiles.getState().byFeature[key];
    expect(f?.tabs).toEqual(["web/cart/CartSummary.tsx", "README.md"]);
    expect(f?.expanded).toEqual(["web", "web/cart"]);
    expect(useFiles.getState().reveal).toMatchObject({ path: "README.md", line: 4 });
    s.setDirty(key, "web/cart/CartSummary.tsx", true);
    for (let i = 0; i < 14; i++) s.open(key, `f${i}.ts`);
    f = useFiles.getState().byFeature[key];
    expect(f?.tabs.length).toBeLessThanOrEqual(13);
    expect(f?.tabs).toContain("web/cart/CartSummary.tsx");
    s.close(key, "f13.ts");
    expect(useFiles.getState().byFeature[key]?.active).toBe("f12.ts");
    expect(useFiles.getState().dirty[dirtyKey(key, "web/cart/CartSummary.tsx")]).toBe(true);
  });
});

describe("file refs in chat", () => {
  it("tells the agent which file and lines a message is about", () => {
    const whole: FileRef = { kind: "file", id: "a", path: "web/cart/CouponField.tsx", from: null, to: null, text: null };
    const lines: FileRef = { kind: "file", id: "b", path: "web/cart/CouponField.tsx", from: 7, to: 9, text: "const a = 1;" };
    expect(fileLabel(whole)).toBe("CouponField.tsx");
    expect(fileLabel(lines)).toBe("CouponField.tsx:7–9");
    const out = withRefs("Why?", [whole, lines]);
    expect(out).toContain("About this file in the feature folder: `web/cart/CouponField.tsx`");
    expect(out).toContain("About lines 7–9 of `web/cart/CouponField.tsx` in the feature folder:\n```\nconst a = 1;\n```");
  });
});
