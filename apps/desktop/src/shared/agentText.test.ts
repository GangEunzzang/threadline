import { describe, expect, it } from "vitest";
import { hasSpecDraft, withoutBlocks, splitTranslation } from "./agentText";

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

describe("splitTranslation", () => {
  const en = "No, I haven't started yet.\n\n1. **App or web?** Which one are we building?";
  const ko = "아니요, 아직 시작하지 않았어요.\n\n1. **앱이에요, 웹이에요?** 어느 쪽을 만들까요?";
  it("shows the half in the app's language and keeps the other as the original", () => {
    const text = `${en}\n\n---\n\n한국어 해석:\n\n${ko}`;
    expect(splitTranslation(text, "ko")).toEqual({ shown: ko, original: en });
    expect(splitTranslation(text, "en")).toEqual({ shown: en, original: ko });
    expect(splitTranslation(`${ko}\n\n**English translation:**\n\n${en}`, "ko")).toEqual({ shown: ko, original: en });
  });
  it("leaves a message alone when it isn't two halves in two languages", () => {
    expect(splitTranslation(en, "ko")).toBeNull();
    expect(splitTranslation(`${en}\n\n---\n\n${en}`, "ko")).toBeNull();
    expect(splitTranslation(`${ko}\n\n번역:\n\n${ko}`, "ko")).toBeNull();
    expect(splitTranslation("```md\nTranslation:\n```\n\n한국어", "ko")).toBeNull();
    expect(splitTranslation(`Translation:\n\n${ko}`, "ko")).toBeNull();
  });
});
