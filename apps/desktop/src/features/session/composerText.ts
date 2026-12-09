import type { Event } from "@threadline/api-client";

export type Trigger = { kind: "@" | "/"; query: string; start: number; end: number };

/** An `@file` mention being typed at the caret, or a `/prompt` typed at the start of the message. */
export function triggerAt(text: string, caret: number): Trigger | null {
  const before = text.slice(0, caret);
  const slash = /^\/(\S*)$/.exec(before);
  if (slash) return { kind: "/", query: slash[1] ?? "", start: 0, end: caret };
  const at = /(^|\s)@(\S*)$/.exec(before);
  if (!at) return null;
  const query = at[2] ?? "";
  return { kind: "@", query, start: caret - query.length - 1, end: caret };
}

/** Puts `insert` where the trigger was typed and says where the caret goes. */
export function replaceTrigger(text: string, trigger: Trigger, insert: string): { text: string; caret: number } {
  const after = text.slice(trigger.end);
  const spaced = trigger.kind === "@" && !after.startsWith(" ") ? `${insert} ` : insert;
  return { text: text.slice(0, trigger.start) + spaced + after, caret: trigger.start + spaced.length };
}

/** The person's own words in a sent message, without the notes Threadline added for the agent. */
export function ownWords(text: string): string {
  const cut = ["\n\nAttached files (read them as part of this message):", "\n\nAbout this element in the running app", "\n\nAbout this file in the feature folder", "\n\nAbout line"]
    .map((m) => text.indexOf(m))
    .filter((i) => i >= 0);
  return (cut.length ? text.slice(0, Math.min(...cut)) : text).trim();
}

/** Earlier prompts in this chat, oldest first, for ↑ to bring back. */
export function earlierPrompts(events: Event[]): string[] {
  const out: string[] = [];
  for (const e of events) {
    const k = e.kind;
    const said =
      k.type === "message_sent"
        ? k.text
        : k.type === "design_requested" && !k.brief.startsWith("Imported ")
          ? k.brief
          : k.type === "design_revision_requested"
            ? k.brief
            : null;
    const words = said ? ownWords(said) : "";
    if (words && out[out.length - 1] !== words) out.push(words);
  }
  return out;
}

export type Recall = { index: number | null; stash: string };

/** One ↑ or ↓ step through earlier prompts; `null` index means back at the draft. */
export function recallStep(state: Recall, dir: "up" | "down", list: string[], draft: string): { state: Recall; text: string } | null {
  if (dir === "up") {
    if (list.length === 0) return null;
    if (state.index === null) return { state: { index: list.length - 1, stash: draft }, text: list[list.length - 1] ?? "" };
    if (state.index === 0) return null;
    return { state: { ...state, index: state.index - 1 }, text: list[state.index - 1] ?? "" };
  }
  if (state.index === null) return null;
  if (state.index >= list.length - 1) return { state: { index: null, stash: "" }, text: state.stash };
  return { state: { ...state, index: state.index + 1 }, text: list[state.index + 1] ?? "" };
}

/** `12.3k` style token counts. */
export function tokens(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(n % 1_000_000 === 0 ? 0 : 1)}M`;
  if (n >= 1000) return `${Math.round(n / 100) / 10}k`.replace(".0k", "k");
  return String(n);
}
