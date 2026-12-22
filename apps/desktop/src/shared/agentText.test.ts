import { describe, expect, it } from "vitest";
import { hasSpecDraft, withoutBlocks } from "./agentText";

describe("agent text", () => {
  it("hides every block written for Threadline", () => {
    const reply = 'Done.\n```notes\n[{"path": "a.py", "line": 1, "text": "x"}]\n```\n```criteria\n[]\n```\n```spec\nTitle\n\n## Done when\n- a\n```\n```questions\n[]\n```\n```suggestions\n[]\n```\n```pins\n[]\n```';
    expect(withoutBlocks(reply)).toBe("Done.");
  });

  it("hides a block that is still streaming in", () => {
    expect(withoutBlocks('Moved the helpers.\n```notes\n[{"path": "a.py", "li')).toBe("Moved the helpers.");
  });

  it("keeps ordinary code fences", () => {
    expect(withoutBlocks("Run it:\n```sh\nnpm test\n```")).toBe("Run it:\n```sh\nnpm test\n```");
    expect(withoutBlocks("```specs\nx\n```")).toBe("```specs\nx\n```");
  });

  it("knows a reply that drafted the spec", () => {
    expect(hasSpecDraft("Drafted it.\n```spec\nTitle\n```")).toBe(true);
    expect(hasSpecDraft("See the spec.")).toBe(false);
  });
});
