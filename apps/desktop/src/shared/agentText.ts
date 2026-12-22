/** The fenced blocks agents write for Threadline to read. Keep in step with `without_blocks` in tl-core's spec.rs. */
const BLOCKS = "questions|criteria|suggestions|pins|notes|spec";
const CLOSED = new RegExp("```(?:" + BLOCKS + ")\\b[\\s\\S]*?```", "g");
const OPEN = new RegExp("```(?:" + BLOCKS + ")\\b[\\s\\S]*$");

/** Agents end some replies with blocks for Threadline; people read the rest. A block still streaming in is hidden too. */
export function withoutBlocks(text: string): string {
  return text.replace(CLOSED, "").replace(OPEN, "").trim();
}

/** The reply carries a whole spec draft, which lives in the Spec tab instead of the chat. */
export function hasSpecDraft(text: string): boolean {
  return /```spec\b/.test(text);
}
