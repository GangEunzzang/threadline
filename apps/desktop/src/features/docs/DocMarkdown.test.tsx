import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { decodeEntities, DocMarkdown, type DocContext } from "./DocMarkdown";
import { diffBlocks } from "./model";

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
