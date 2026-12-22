import { describe, expect, it } from "vitest";
import { adfHeadings, confluenceTree, jiraKey, pageIdOf, share, statusTone, toneOf, type Adf } from "./adf";

describe("a Confluence page's document", () => {
  it("finds headings wherever they sit and keeps their anchors apart", () => {
    const h = (text: string, level = 2): Adf => ({ type: "heading", attrs: { level }, content: [{ type: "text", text }] });
    const doc: Adf = { type: "doc", content: [h("Rollout", 1), { type: "panel", content: [h("Risks")] }, { type: "layoutSection", content: [{ type: "layoutColumn", content: [h("Risks")] }] }] };
    expect([...adfHeadings(doc).values()]).toEqual([
      { id: "rollout", level: 1, text: "Rollout" },
      { id: "risks", level: 2, text: "Risks" },
      { id: "risks-1", level: 2, text: "Risks" },
    ]);
  });

  it("maps Confluence's colours to the app's tints", () => {
    expect(toneOf("#deebff")).toBe("blue");
    expect(toneOf("#e3fcef")).toBe("green");
    expect(toneOf("#fffae6")).toBe("yellow");
    expect(toneOf("#ffebe6")).toBe("red");
    expect(toneOf("#eae6ff")).toBe("purple");
    expect(toneOf("#f4f5f7")).toBe("gray");
    expect(toneOf("#ffffff")).toBeNull();
    expect(toneOf("nope")).toBeNull();
    expect(statusTone("neutral")).toBe("gray");
    expect(statusTone("green")).toBe("green");
  });

  it("reads page ids and issue keys out of links, and column widths as shares", () => {
    expect(pageIdOf("https://acme.atlassian.net/wiki/spaces/ENG/pages/1002/Order+flow")).toBe("1002");
    expect(pageIdOf("https://acme.atlassian.net/wiki/pages/viewpage.action?pageId=77")).toBe("77");
    expect(pageIdOf("https://example.com")).toBeNull();
    expect(jiraKey("https://acme.atlassian.net/browse/ABC-123")).toBe("ABC-123");
    expect(jiraKey("https://acme.atlassian.net/wiki")).toBeNull();
    expect([share(33.33), share(66.66), share(50), share(undefined), share(25)]).toEqual(["33", "66", "50", "50", "25"]);
  });

  it("nests pages under their space, and a page whose parent wasn't read at the top", () => {
    const doc = (page: string, title: string, parent: string | null, source: string) => ({ path: `threadline/confluence/${page}.md`, page, title, url: "", source, space: "Engineering", parent, position: 0, version: 1, edited: "", editor: "", labels: [], synced_ms: 0, head: "" });
    const tree = confluenceTree({
      sources: [{ id: "9001", kind: "space", title: "Engineering", url: "" }, { id: "2000", kind: "page", title: "Runbooks", url: "" }],
      docs: [doc("1", "Home", null, "9001"), doc("2", "Order flow", "1", "9001"), doc("2000", "Runbooks", "555", "2000"), doc("2001", "Rollback", "2000", "2000")],
    });
    expect(tree.map((n) => n.title)).toEqual(["Engineering", "Runbooks"]);
    expect(tree[0]?.children[0]?.children.map((n) => n.title)).toEqual(["Order flow"]);
    expect(tree[1]?.children.map((n) => n.title)).toEqual(["Rollback"]);
  });
});
