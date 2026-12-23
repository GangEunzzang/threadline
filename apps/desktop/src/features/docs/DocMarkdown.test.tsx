import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { chunksOf, columnFit, decodeEntities, docLang, DocMarkdown, longDocHeadings, type DocContext } from "./DocMarkdown";
import { diffBlocks } from "./model";
import { outlineRows } from "./Outline";

afterEach(cleanup);

function renderDoc(props: { source?: string; diff?: ReturnType<typeof diffBlocks> }, ctx: Partial<DocContext> = {}) {
  const full: DocContext = { repo: "/r", path: "docs/guide.md", openDoc: vi.fn(), scrollTo: vi.fn(), ...ctx };
  const client = new QueryClient();
  render(
    <QueryClientProvider client={client}>
      <DocMarkdown {...props} ctx={full} />
    </QueryClientProvider>,
  );
  return full;
}

describe("DocMarkdown", () => {
  it("renders headings with ids, tables, code and decoded text", () => {
    renderDoc({ source: "# Set up\n\nTom &amp; Jerry\n\n| a | b |\n|---|--:|\n| 1 | 2 |\n\n```sh\nnpm i\n```\n" });
    expect(screen.getByRole("heading", { name: "Set up" }).id).toBe("set-up");
    expect(screen.getByText("Tom & Jerry")).toBeTruthy();
    expect(screen.getByRole("table")).toBeTruthy();
    expect(screen.getByText("npm i").tagName).toBe("CODE");
  });

  it("opens linked docs and anchors inside the app", () => {
    const ctx = renderDoc({ source: "[Install](../README.md#install) and [below](#more) and [code](../src/main.rs)" });
    fireEvent.click(screen.getByText("Install"));
    expect(ctx.openDoc).toHaveBeenCalledWith("README.md", "install");
    fireEvent.click(screen.getByText("below"));
    expect(ctx.scrollTo).toHaveBeenCalledWith("more");
    expect(screen.getByText("code").tagName).toBe("SPAN");
  });

  it("marks added and removed blocks", () => {
    renderDoc({ diff: diffBlocks("Run it.\n", "Run it fast.\n") });
    expect(screen.getByText("Run it.").closest("div")?.textContent).toContain("Removed");
    expect(screen.getByText("Run it fast.").closest("div")?.textContent).toContain("Added");
  });
});

describe("decodeEntities", () => {
  it("decodes named and numeric references", () => {
    expect(decodeEntities("&lt;a&gt; &#39;x&#39; &#x41; &copy;")).toBe("<a> 'x' A &copy;");
  });

  it("shows details as a toggle that opens, and alerts and emoji quotes as callouts", () => {
    renderDoc({ source: "<details>\n<summary>Why?</summary>\n\nBecause **reasons**.\n\n</details>\n\n> [!WARNING]\n> Careful now.\n\n> 💡 Bright idea.\n\n> Just a quote.\n" });
    const head = screen.getByRole("button", { name: "Why?" });
    expect(head.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByText("reasons")).toBeNull();
    fireEvent.click(head);
    expect(screen.getByText("reasons").tagName).toBe("STRONG");
    const notes = screen.getAllByRole("note");
    expect(notes.map((n) => n.textContent)).toEqual(["⚠️WarningCareful now.", "💡Bright idea."]);
    expect(screen.getByText("Just a quote.").closest("blockquote")).toBeTruthy();
  });
});

describe("chunksOf", () => {
  const section = (n: number) => `## Section ${n}\n\nText about item ${n}.\n\n- [ ] check ${n}\n\n\`\`\`sh\n# not a heading ${n}\ncurl /items/${n}\n\`\`\`\n`;
  const rows = (n: number) => Array.from({ length: n }, (_, i) => `| row ${i} | value |`).join("\n");

  it("leaves a short doc whole", () => {
    expect(chunksOf("# Title\n\nText.\n")).toHaveLength(1);
  });

  it("cuts a long doc at headings and knows every heading id before parsing", () => {
    const source = `# Long\n\n${Array.from({ length: 400 }, (_, i) => section(i % 2 ? 1 : i)).join("\n")}`;
    const chunks = chunksOf(source);
    expect(chunks.length).toBeGreaterThan(300);
    expect(chunks.map((c) => c.raw).join("\n")).toBe(source);
    const ids = chunks.flatMap((c) => c.headings);
    expect(ids.slice(0, 5)).toEqual(["long", "section-0", "section-1", "section-2", "section-1-1"]);
    expect(new Set(ids).size).toBe(ids.length);
    expect(chunks.every((c) => (c.raw.match(/```/g)?.length ?? 0) % 2 === 0)).toBe(true);
    expect(chunks[3]?.tasksBefore).toBe(2);
  });

  it("keeps the rest of a long table for later", () => {
    const source = `# Table\n\n${"Filler line of text.\n\n".repeat(1200)}| Name | Value |\n|---|---|\n${rows(500)}\n\nAfter the table.\n`;
    const table = chunksOf(source).find((c) => c.rows);
    expect(table?.rows).toHaveLength(440);
    expect(table?.raw.split("\n")).toHaveLength(62);
  });
});

describe("reading", () => {
  it("knows the language a doc is mostly in", () => {
    expect(docLang("# Setup\n\nInstall it and run it.")).toBeUndefined();
    expect(docLang("# 설치\n\n먼저 저장소를 받고 실행합니다. Then run it.")).toBe("ko");
    expect(docLang("# 設定\n\nまずリポジトリを取得して実行します。")).toBe("ja");
  });

  it("keeps short values on one line and gives long text room", () => {
    const long = "담당자가 확인하면 다음 발주부터 다시 포함됩니다";
    expect(columnFit([["Name", "Note"], ["id", long]])).toEqual(["tight", "narrow"]);
    expect(columnFit([["a", "b", "c", "d", "e"], ["1", "2", "3", "중앙 물류센터 10층 냉장 구역", long]])).toEqual(["tight", "tight", "tight", "narrow", "roomy"]);
    expect(columnFit([["a", "b", "c", "d"], ["1", "2", "3", long.repeat(3)]])).toEqual(["tight", "tight", "tight", "roomy"]);
  });

  it("keeps a name whole with few columns and lets it break in a crowded table", () => {
    const name = "BRANCH_SCHEDULE_READ_ENABLED";
    expect(columnFit([["Setting", "Meaning"], [name, "Opens the calendar for reading, for every branch"]])[0]).toBe("tight");
    expect(columnFit([["Column", "Meaning"], ["cursor_pk · upper_pk", "Where it stopped"], ["last_full_scan_completed_at", "When"]])[0]).toBe("tight");
    expect(columnFit([["Setting", "a", "b", "c"], [name, "1", "2", "3"]])[0]).toBe("name");
    renderDoc({ source: `| Setting | a | b | c |\n|---|---|---|---|\n| \`${name}\` | 1 | 2 | 3 |\n` });
    expect(screen.getByRole("cell", { name }).querySelectorAll("wbr")).toHaveLength(3);
  });

  it("folds a long code block and opens it", () => {
    renderDoc({ source: `\`\`\`py\n${Array.from({ length: 40 }, (_, i) => `x = ${i}`).join("\n")}\n\`\`\`\n\n\`\`\`sh\nls\n\`\`\`\n` });
    expect(screen.getByText("py")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Show all 40 lines" }));
    expect(screen.getByRole("button", { name: "Show fewer lines" }).getAttribute("aria-expanded")).toBe("true");
  });

  it("outlines two levels without the title, and nothing for a doc of two headings", () => {
    const h = (level: number, text: string) => ({ id: text, level, text });
    expect(outlineRows([h(1, "Title"), h(2, "A"), h(3, "A1"), h(4, "deep"), h(2, "B")]).map((r) => [r.text, r.depth])).toEqual([["A", 0], ["A1", 1], ["B", 0]]);
    expect(outlineRows([h(1, "Title"), h(2, "A"), h(2, "B")])).toEqual([]);
    expect(outlineRows([h(2, "A"), h(3, "B"), h(4, "C"), h(4, "D")]).map((r) => r.depth)).toEqual([0, 1, 2, 2]);
  });

  it("lists the headings of a long doc from its source, without those inside a toggle", () => {
    expect(longDocHeadings("# Short\n")).toBeNull();
    const source = `# Long\n\n${"Filler line of text.\n\n".repeat(1200)}## One **bold**\n\n<details>\n<summary>More</summary>\n\n## Hidden\n\n</details>\n\n## Two\n`;
    expect(longDocHeadings(source)?.map((x) => x.text)).toEqual(["Long", "One bold", "Two"]);
  });
});
