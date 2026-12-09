import type { VariantTarget } from "@threadline/api-client";
import { create } from "zustand";
import { persist } from "zustand/middleware";

export type Box = { x: number; y: number; width: number; height: number };

export type VariantRef = { kind: "variant"; id: string; round: number; key: string; title: string };
export type ElementRef = {
  kind: "element";
  id: string;
  selector: string;
  tag: string;
  text: string;
  box: Box;
  viewport: { width: number; height: number };
  url: string;
  shot: string | null;
};
/** A file in the feature folder, or lines of it; `text` is the selected code. */
export type FileRef = { kind: "file"; id: string; path: string; from: number | null; to: number | null; text: string | null };
export type ComposerRef = VariantRef | ElementRef | FileRef;

type State = {
  byFeature: Record<string, ComposerRef[]>;
  add: (feature: string, ref: ComposerRef) => void;
  remove: (feature: string, id: string) => void;
  clear: (feature: string) => void;
};

/** Things picked elsewhere on the screen that the next chat message is about; kept like a draft. */
export const useComposerRefs = create<State>()(
  persist(
    (set) => ({
      byFeature: {},
      add: (feature, ref) =>
        set((s) => {
          const list = (s.byFeature[feature] ?? []).filter((r) => r.id !== ref.id && !(ref.kind === "variant" && r.kind === "variant"));
          return { byFeature: { ...s.byFeature, [feature]: [...list, ref].slice(-6) } };
        }),
      remove: (feature, id) => set((s) => ({ byFeature: { ...s.byFeature, [feature]: (s.byFeature[feature] ?? []).filter((r) => r.id !== id) } })),
      clear: (feature) => set((s) => ({ byFeature: { ...s.byFeature, [feature]: [] } })),
    }),
    { name: "threadline.composerRefs", partialize: (s) => ({ byFeature: s.byFeature }) },
  ),
);

export function refTarget(refs: ComposerRef[]): VariantTarget | undefined {
  const v = refs.find((r): r is VariantRef => r.kind === "variant");
  return v ? { round: v.round, key: v.key } : undefined;
}

export function refShots(refs: ComposerRef[]): string[] {
  return refs.flatMap((r) => (r.kind === "element" && r.shot ? [r.shot] : []));
}

export function elementLabel(r: ElementRef): string {
  const last = r.selector.split(" > ").pop() ?? r.tag;
  const words = r.text.length > 24 ? `${r.text.slice(0, 24).trimEnd()}…` : r.text;
  return words ? `${last} “${words}”` : last;
}

export function fileLabel(r: FileRef): string {
  const name = r.path.slice(r.path.lastIndexOf("/") + 1);
  if (r.from === null) return name;
  return r.to !== null && r.to !== r.from ? `${name}:${r.from}–${r.to}` : `${name}:${r.from}`;
}

function fileBlock(r: FileRef): string {
  if (r.from === null) return `About this file in the feature folder: \`${r.path}\``;
  const lines = r.to !== null && r.to !== r.from ? `lines ${r.from}–${r.to}` : `line ${r.from}`;
  const head = `About ${lines} of \`${r.path}\` in the feature folder`;
  if (!r.text) return `${head}.`;
  const fence = r.text.includes("```") ? "~~~~" : "```";
  return `${head}:\n${fence}\n${r.text}\n${fence}`;
}

/** What the agent reads about each picked element or file, after the person's own words. */
export function withRefs(message: string, refs: ComposerRef[]): string {
  const files = refs.filter((r): r is FileRef => r.kind === "file").map(fileBlock);
  const elements = refs.filter((r): r is ElementRef => r.kind === "element");
  if (elements.length === 0 && files.length === 0) return message;
  const blocks = elements.map((r) =>
    [
      `About this element in the running app (${r.url}):`,
      `- selector: \`${r.selector}\``,
      r.text ? `- text: "${r.text}"` : null,
      `- box: x ${r.box.x}, y ${r.box.y}, ${r.box.width}×${r.box.height} px in a ${r.viewport.width}×${r.viewport.height} window`,
      r.shot ? `- screenshot of it: ${r.shot}` : null,
    ]
      .filter(Boolean)
      .join("\n"),
  );
  return `${message}\n\n${[...files, ...blocks].join("\n\n")}`;
}
