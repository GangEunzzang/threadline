import type { Link } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { linkName, linksOf, pastedLink, shortUrl } from "./model";

describe("links", () => {
  it("tells a pasted address or key from ordinary text", () => {
    for (const yes of ["https://github.com/acme/shop/pull/12", " https://linear.app/acme/issue/ABC-123/title ", "ABC-123", "abc-7", "#12"]) expect(pastedLink(yes), yes).toBe(true);
    for (const no of ["", "Show the cart count", "FEAT-3", "feat-3", "cart-count", "#abc", "https://github.com", "see https://github.com/acme/shop/pull/1", "x-1"]) expect(pastedLink(no), no).toBe(false);
  });

  it("lists a feature's issue, pull request and attached links once each", () => {
    const shown = linksOf({
      issue: { source: "github", key: "#9", title: "Stack coupons", body: "", url: "https://github.com/acme/shop/issues/9", labels: [] },
      shipped: { method: "pr", commit: "c", target: "main", url: "https://github.com/acme/shop/pull/12", at_ms: 1, stale: false, merged_ms: null },
      references: [
        { url: "https://github.com/acme/shop/pull/12", title: null, kind: "pull_request", key: "#12", at_ms: 2 },
        { url: "https://example.com/notes/1", title: "Pricing notes", kind: "link", key: null, at_ms: 3 },
        { url: "https://example.com/plain", title: null, kind: "link", key: null, at_ms: 4 },
      ],
    } as unknown as Parameters<typeof linksOf>[0]);
    expect(shown.map((s) => [s.label, s.detail, s.removable])).toEqual([
      ["#9 · Stack coupons", "github.com/acme/shop/issues/9", false],
      ["#12", "github.com/acme/shop/pull/12", false],
      ["Pricing notes", "example.com/notes/1", true],
      ["example.com/plain", "", true],
    ]);
  });

  it("names a link in a sentence", () => {
    const words = { pull_request: "pull request", issue: "issue", link: "link" };
    expect(linkName({ kind: "pull_request", key: "#12" } as Link, words)).toBe("pull request #12");
    expect(linkName({ kind: "link", key: null } as Link, words)).toBe("link");
    expect(shortUrl("https://www.example.com/a/")).toBe("example.com/a");
  });
});
