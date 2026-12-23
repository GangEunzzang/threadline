import { afterEach, describe, expect, it } from "vitest";
import { useLang } from "./i18n";
import { classifyPrompt, firstOwnMessage, isSystemPrompt, sentLabel } from "./systemPrompt";

afterEach(() => useLang.setState({ lang: "en" }));

describe("classifyPrompt", () => {
  it("knows the messages Threadline sends for the person", () => {
    expect(classifyPrompt("Draft the spec from my request.")?.kind).toBe("spec_draft");
    expect(classifyPrompt("Review the spec and ask about anything unclear.")?.kind).toBe("spec_review");
    expect(classifyPrompt('Check the work against each "Done when" item.')?.kind).toBe("verify");
    expect(classifyPrompt("Name this chat from the user's first request.")?.kind).toBe("chat_title");
  });

  it("reads the command out of a fix request built by fixPrompt", () => {
    const p = classifyPrompt("The checks failed when I ran `pnpm test`. Fix the failures, then run the command yourself to confirm it passes.\n\nOutput:\n```\n1 failed\n```");
    expect(p?.kind).toBe("fix_checks");
    expect(p?.detail).toBe("pnpm test");
  });

  it("knows the allow and resume messages in both languages", () => {
    expect(classifyPrompt("I allowed `Bash(npm install:*)`. Try that again.")).toMatchObject({ kind: "tool_allowed", detail: "Bash(npm install:*)" });
    expect(classifyPrompt("`Bash(npm install:*)` 허용했어요. 다시 해 주세요.")?.detail).toBe("Bash(npm install:*)");
    expect(classifyPrompt("Go on where you stopped.")?.kind).toBe("resume");
    expect(classifyPrompt("멈춘 곳부터 이어서 해 주세요.")?.kind).toBe("resume");
    expect(classifyPrompt("I allowed it, go on")).toBeNull();
  });

  it("says it in the app's language", () => {
    useLang.setState({ lang: "ko" });
    expect(classifyPrompt("Draft the spec from my request.")?.label).toBe("에이전트에게 스펙 초안을 요청했어요");
  });

  it("names what a built prompt asked for, by the kind the transcript gives", () => {
    useLang.setState({ lang: "ko" });
    expect(sentLabel("spec_draft")).toBe("에이전트에게 스펙 초안을 요청했어요");
    expect(sentLabel("build")).toBe("에이전트에게 빌드를 요청했어요");
    useLang.setState({ lang: "en" });
    expect(sentLabel("wrapped")).toBe("Instructions Threadline added");
  });

  it("leaves what a person typed alone", () => {
    expect(classifyPrompt("Draft the spec from my request, but keep it short")).toBeNull();
    expect(isSystemPrompt("Bulk export of orders")).toBe(false);
    expect(firstOwnMessage(["Name this chat from the user's first request.", " ", "Bulk export of orders"])).toBe("Bulk export of orders");
  });
});
