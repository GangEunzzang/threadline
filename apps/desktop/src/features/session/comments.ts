import { create } from "zustand";

export type LineComment = { path: string; line: number; code: string; text: string };

type State = {
  byFeature: Record<string, LineComment[]>;
  add: (feature: string, c: LineComment) => void;
  remove: (feature: string, path: string, line: number) => void;
  clear: (feature: string) => void;
};

export const useComments = create<State>((set) => ({
  byFeature: {},
  add: (feature, c) =>
    set((s) => ({ byFeature: { ...s.byFeature, [feature]: [...(s.byFeature[feature] ?? []).filter((x) => !(x.path === c.path && x.line === c.line)), c] } })),
  remove: (feature, path, line) =>
    set((s) => ({ byFeature: { ...s.byFeature, [feature]: (s.byFeature[feature] ?? []).filter((x) => !(x.path === path && x.line === line)) } })),
  clear: (feature) => set((s) => ({ byFeature: { ...s.byFeature, [feature]: [] } })),
}));

/** All line comments as one message for the agent. */
export function commentsMessage(list: LineComment[]): string {
  const items = [...list]
    .sort((a, b) => a.path.localeCompare(b.path) || a.line - b.line)
    .map((c) => `- ${c.path}:${c.line}\n  \`${c.code.trim()}\`\n  ${c.text.trim()}`);
  return `Please address these review comments on your changes:\n\n${items.join("\n")}`;
}
