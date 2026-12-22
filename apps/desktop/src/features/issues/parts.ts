import { createContext, useContext, type ComponentType } from "react";

/** The editor the app hands in: the docs block editor over a piece of Markdown. */
export type EditorProps = { repo: string; source: string; label: string; onChange: (markdown: string) => void; onEscape?: () => void };
export type RenderedProps = { repo: string; source: string };
/** What the Issues screen borrows from Docs, handed in by the app so features keep to their own folders. */
export type Parts = { Editor: ComponentType<EditorProps>; Rendered: ComponentType<RenderedProps> };

export const PartsContext = createContext<Parts | null>(null);

export function useParts(): Parts {
  const parts = useContext(PartsContext);
  if (!parts) throw new Error("the Issues screen was drawn without its editor");
  return parts;
}
