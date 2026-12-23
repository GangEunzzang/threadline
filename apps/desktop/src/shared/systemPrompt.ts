import type { SentPrompt } from "@threadline/api-client";
import { tr, type Dict } from "./i18n";

export type SystemPromptKind = "spec_draft" | "spec_review" | "verify" | "fix_checks" | "chat_title" | "tool_allowed" | "resume";

const text: Dict<SystemPromptKind> = {
  en: {
    spec_draft: "Asked the agent to draft the spec",
    spec_review: "Asked the agent to review the spec",
    verify: "Asked the agent to check the work against the spec",
    fix_checks: "Asked the agent to fix the failed checks",
    chat_title: "Asked for a title for this chat",
    tool_allowed: "Allowed a tool and asked the agent to try again",
    resume: "Asked the agent to go on where it stopped",
  },
  ko: {
    spec_draft: "에이전트에게 스펙 초안을 요청했어요",
    spec_review: "에이전트에게 스펙 검토를 요청했어요",
    verify: "에이전트에게 스펙대로 됐는지 점검을 요청했어요",
    fix_checks: "에이전트에게 실패한 점검을 고쳐 달라고 요청했어요",
    chat_title: "이 대화의 제목을 요청했어요",
    tool_allowed: "도구를 허용하고 다시 시도해 달라고 했어요",
    resume: "멈춘 곳부터 이어서 해 달라고 했어요",
  },
};

/**
 * Messages Threadline (or another tool) sends on the person's behalf, by how they start.
 * Keep in step with the `MessageSent` texts in crates/tl-app/src/review, the allow and resume messages in crates/tl-app/src/session and `fixPrompt` in features/qa.
 */
const PATTERNS: [SystemPromptKind, RegExp][] = [
  ["spec_draft", /^Draft the spec from my request\.?$/],
  ["spec_review", /^Review the spec and ask about anything unclear\.?$/],
  ["verify", /^Check the work against each "Done when" item\.?$/],
  ["fix_checks", /^The checks failed when I ran `([^`]+)`\. Fix the failures/],
  ["tool_allowed", /^I allowed `([^`]+)`\. Try that again\.$/],
  ["tool_allowed", /^`([^`]+)` 허용했어요\. 다시 해 주세요\.$/],
  ["resume", /^(?:Go on where you stopped\.|멈춘 곳부터 이어서 해 주세요\.)$/],
  ["chat_title", /^Name this (?:chat|conversation|session) from the user['’]s first (?:request|message)/i],
];

export type SystemPrompt = { kind: SystemPromptKind; label: string; detail?: string };

/**
 * What a message is when the person didn't type it. Such a message is never drawn as their own bubble,
 * a build's "request" or a session title: show `label` as a system line (and `detail`, a command, beside it).
 */
export function classifyPrompt(message: string): SystemPrompt | null {
  const trimmed = message.trim();
  for (const [kind, re] of PATTERNS) {
    const m = re.exec(trimmed);
    if (m) return { kind, label: tr(text)(kind), ...(m[1] ? { detail: m[1] } : {}) };
  }
  return null;
}

export function isSystemPrompt(message: string): boolean {
  return classifyPrompt(message) !== null;
}

/** The first message in `messages` that a person wrote, for a title or a summary. */
export function firstOwnMessage(messages: readonly string[]): string | undefined {
  return messages.find((m) => m.trim() && !isSystemPrompt(m));
}

const sent: Dict<Exclude<SentPrompt, "spec_draft" | "spec_review" | "verify">> = {
  en: {
    spec_answer: "Asked the agent a question about the spec",
    build: "Asked the agent to build the feature",
    carried: "Asked the agent to go on in this feature",
    design: "Asked the agent for design options",
    design_revision: "Asked the agent to revise a design option",
    docs: "Asked the agent to draft docs",
    rules_draft: "Asked the agent to draft AGENTS.md",
    journey_repair: "Asked the agent to fix a journey for a screen that changed",
    merge_main: "Asked the agent to bring in the latest changes and settle the conflicts",
    ci_fix: "Asked the agent to fix the failed remote checks",
    review_fix: "Asked the agent to act on a review comment",
    wrapped: "Instructions Threadline added",
  },
  ko: {
    spec_answer: "에이전트에게 스펙에 대해 물었어요",
    build: "에이전트에게 빌드를 요청했어요",
    carried: "이 기능에서 이어서 하자고 했어요",
    design: "에이전트에게 디자인 시안을 요청했어요",
    design_revision: "에이전트에게 디자인 시안 수정을 요청했어요",
    docs: "에이전트에게 문서 초안을 요청했어요",
    rules_draft: "에이전트에게 AGENTS.md 초안을 요청했어요",
    journey_repair: "바뀐 화면에 맞게 사용 흐름을 고쳐 달라고 했어요",
    merge_main: "최신 변경을 합치고 충돌을 풀어 달라고 했어요",
    ci_fix: "실패한 원격 점검을 고쳐 달라고 했어요",
    review_fix: "리뷰 댓글을 반영해 달라고 했어요",
    wrapped: "Threadline이 덧붙인 지시",
  },
};

/** What a message Threadline built asked for, as the system line that stands in for it. The transcript says which kind (`SessionTurn.sent`). */
export function sentLabel(kind: SentPrompt): string {
  return kind === "spec_draft" || kind === "spec_review" || kind === "verify" ? tr(text)(kind) : tr(sent)(kind);
}
