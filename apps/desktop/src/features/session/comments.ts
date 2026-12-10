import { create } from "zustand";

/** `side` is "old" for a removed line, numbered as it was before the change. */
export type LineComment = { path: string; line: number; code: string; text: string; side?: "old" | "new" };

const same = (a: LineComment, path: string, line: number, side: "old" | "new") => a.path === path && a.line === line && (a.side ?? "new") === side;

type State = {
  byFeature: Record<string, LineComment[]>;
  add: (feature: string, c: LineComment) => void;
  remove: (feature: string, path: string, line: number, side?: "old" | "new") => void;
  clear: (feature: string) => void;
};

export const useComments = create<State>((set) => ({
  byFeature: {},
  add: (feature, c) =>
    set((s) => ({ byFeature: { ...s.byFeature, [feature]: [...(s.byFeature[feature] ?? []).filter((x) => !same(x, c.path, c.line, c.side ?? "new")), c] } })),
  remove: (feature, path, line, side = "new") =>
    set((s) => ({ byFeature: { ...s.byFeature, [feature]: (s.byFeature[feature] ?? []).filter((x) => !same(x, path, line, side)) } })),
  clear: (feature) => set((s) => ({ byFeature: { ...s.byFeature, [feature]: [] } })),
}));

/** All line comments as one message for the agent. */
export function commentsMessage(list: LineComment[]): string {
  const items = [...list]
    .sort((a, b) => a.path.localeCompare(b.path) || a.line - b.line)
    .map((c) => `- ${c.path}:${c.line}${c.side === "old" ? " (removed line)" : ""}\n  \`${c.code.trim()}\`\n  ${c.text.trim()}`);
  return `Please address these review comments on your changes:\n\n${items.join("\n")}`;
}
