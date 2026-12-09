import type { Compartment, EditorState } from "@codemirror/state";
import type { ViewUpdate } from "@codemirror/view";

export type Hooks = { save: () => void; update: (u: ViewUpdate) => void };
/** One per open file; the state (with its undo history) outlives the view, so switching tabs keeps it. */
export type Session = { state: EditorState; base: string; baseText: string; editable: Compartment; hooks: Hooks };

export const sessions = new Map<string, Session>();

/** Follows a renamed or deleted file or folder: `to` null forgets what was under `from`. */
export function moveSessions(fkey: string, from: string, to: string | null) {
  for (const key of [...sessions.keys()]) {
    if (!key.startsWith(`${fkey}\n`)) continue;
    const path = key.slice(fkey.length + 1);
    if (path !== from && !path.startsWith(`${from}/`)) continue;
    const s = sessions.get(key);
    sessions.delete(key);
    if (s && to !== null) sessions.set(`${fkey}\n${to}${path.slice(from.length)}`, s);
  }
}
