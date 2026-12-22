import { describe, expect, it } from "vitest";
import { repoCopy, slugOf } from "./NewPage";

describe("a new page", () => {
  it("names its file after its title", () => {
    expect(slugOf("On-call notes: v2!")).toBe("on-call-notes-v2");
    expect(slugOf("  ")).toBe("untitled");
    expect(slugOf("주문 흐름")).toBe("주문-흐름");
  });

  it("copies a Notion page as a doc of the repository's own", () => {
    const page = "---\ntitle: Rollback plan\nsource: notion\nnotion_id: abc\nnotion_url: https://www.notion.so/abc\n---\n\n# Rollback plan\n\nRevert the tag.\n";
    expect(repoCopy("Rollback plan", page)).toBe("# Rollback plan\n\nRevert the tag.\n");
    expect(repoCopy("Notes", "Just text.\n")).toBe("# Notes\n\nJust text.\n");
  });
});
