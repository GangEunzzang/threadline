import { tr, type Dict } from "./i18n";

export type SystemPromptKind = "spec_draft" | "spec_review" | "verify" | "fix_checks" | "chat_title";

const text: Dict<SystemPromptKind> = {
  en: {
    spec_draft: "Asked the agent to draft the spec",
    spec_review: "Asked the agent to review the spec",
    verify: "Asked the agent to check the work against the spec",
    fix_checks: "Asked the agent to fix the failed checks",
    chat_title: "Asked for a title for this chat",
  },
  ko: {
    spec_draft: "에이전트에게 스펙 초안을 요청했어요",
    spec_review: "에이전트에게 스펙 검토를 요청했어요",
    verify: "에이전트에게 스펙대로 됐는지 점검을 요청했어요",
    fix_checks: "에이전트에게 실패한 점검을 고쳐 달라고 요청했어요",
    chat_title: "이 대화의 제목을 요청했어요",
  },
};

/**
 * Messages Threadline (or another tool) sends on the person's behalf, by how they start.
 * Keep in step with the `MessageSent` texts in crates/tl-app/src/review and `fixPrompt` in features/qa.
 */
const PATTERNS: [SystemPromptKind, RegExp][] = [
  ["spec_draft", /^Draft the spec from my request\.?$/],
  ["spec_review", /^Review the spec and ask about anything unclear\.?$/],
  ["verify", /^Check the work against each "Done when" item\.?$/],
  ["fix_checks", /^The checks failed when I ran `([^`]+)`\. Fix the failures/],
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
