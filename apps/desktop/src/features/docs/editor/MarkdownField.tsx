import { useMemo, useState } from "react";
import { DocMarkdown, type DocContext } from "../DocMarkdown";
import { BlockEditor } from "./BlockEditor";
import { parseMarkdown, serializeMarkdown, snapshot } from "./markdown";

export type MarkdownFieldProps = {
  repo: string;
  /** The Markdown the field opens with; give the field a new `key` to replace it. */
  source: string;
  label: string;
  onChange: (markdown: string) => void;
  onEscape?: () => void;
};

/** The block editor over a piece of Markdown that isn't a file: an issue's description, say. The owner saves what `onChange` hands it. */
export default function MarkdownField({ repo, source, label, onChange, onEscape }: MarkdownFieldProps) {
  const [parsed] = useState(() => parseMarkdown(source));
  const ctx = useMemo<DocContext>(() => ({ repo, path: "", openDoc: () => undefined, scrollTo: () => undefined }), [repo]);
  if (!parsed) return <DocMarkdown source={source} ctx={ctx} variant="page" />;
  return (
    <BlockEditor
      doc={parsed.doc}
      label={label}
      renderRaw={(raw) => <DocMarkdown source={raw} ctx={ctx} variant="page" />}
      pages={[]}
      linkTo={(p) => p.path}
      onReady={(doc) => snapshot(parsed, doc)}
      onChange={(doc) => onChange(serializeMarkdown(doc, parsed))}
      onEscape={onEscape ?? (() => undefined)}
    />
  );
}
