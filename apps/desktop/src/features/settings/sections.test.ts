import { describe, expect, it } from "vitest";
import { findSections, GROUPS, isSection, SECTIONS } from "./sections";

describe("settings pages", () => {
  it("gives every page one group, a name and settings to search in both languages", () => {
    expect(new Set(SECTIONS.map((s) => s.id)).size).toBe(SECTIONS.length);
    for (const s of SECTIONS) {
      expect(GROUPS.some((g) => g.id === s.group)).toBe(true);
      expect(s.title.en && s.title.ko).toBeTruthy();
      expect(s.settings.en.length).toBeGreaterThan(0);
      expect(s.settings.ko.length).toBe(s.settings.en.length);
    }
  });

  it("finds a page by the name of a setting, whatever the case", () => {
    expect(findSections("TOKEN", "en").map((h) => [h.section.id, h.settings])).toEqual([["usage", ["Tokens"]]]);
    expect(findSections("토큰", "ko").map((h) => h.section.id)).toEqual(["usage"]);
  });

  it("finds a page by its own name and names no setting for it", () => {
    const hits = findSections("notion", "en");
    expect(hits.map((h) => h.section.id)).toEqual(["notion"]);
    expect(hits[0]?.settings).toEqual(["Publish to Notion"]);
    expect(findSections("diagnos", "en")[0]?.settings).toEqual([]);
  });

  it("lists every page for an empty query and none for nonsense", () => {
    expect(findSections("  ", "en")).toHaveLength(SECTIONS.length);
    expect(findSections("zzzz", "ko")).toEqual([]);
  });

  it("knows a page id from anything else", () => {
    expect(isSection("notion")).toBe(true);
    expect(isSection("nope")).toBe(false);
    expect(isSection(null)).toBe(false);
  });
});
