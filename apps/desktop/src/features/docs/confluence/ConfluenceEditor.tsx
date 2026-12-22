import { Extension } from "@tiptap/core";
import { useEffect, useMemo, useRef, useState } from "react";
import { useT, type Dict } from "../../../shared/i18n";
import { docClass } from "../DocMarkdown";
import { BlockEditor, type PageRef } from "../editor/BlockEditor";
import { latest } from "../editor/drafts";
import { InlineRaw } from "../editor/nodes";
import page from "../page/Page.module.css";
import { adfHeadings, toneOf, type Adf } from "./adf";
import { endsBlank, fromAdf, toAdf } from "./adfDoc";
import { AdfView, type AdfContext } from "./AdfView";

const text: Dict<"editing" | "locked" | "kept"> = {
  en: { editing: "Editing {title}", locked: "Confluence macro · kept as it is", kept: "Kept as Confluence has it" },
  ko: { editing: "{title} 편집", locked: "Confluence 매크로 · 그대로 유지", kept: "Confluence에 있는 그대로 유지" },
};

const BLOCKS = ["paragraph", "heading", "bulletList", "orderedList", "listItem", "taskList", "taskItem", "blockquote", "codeBlock", "horizontalRule", "table", "tableRow", "tableCell", "tableHeader", "image", "callout", "toggle"];

/** What Confluence holds for a block rides along unseen, and a shaded cell keeps its shade while it is edited. */
const AdfKeep = Extension.create({
  name: "adfKeep",
  addGlobalAttributes() {
    return [
      { types: BLOCKS, attributes: { adf: { default: null, rendered: false, keepOnSplit: false } } },
      {
        types: ["tableCell", "tableHeader"],
        attributes: {
          shade: {
            default: null,
            keepOnSplit: false,
            parseHTML: (el) => el.getAttribute("data-shade"),
            renderHTML: (attrs) => (typeof attrs.shade === "string" ? { "data-shade": attrs.shade, class: page[`mark_${attrs.shade}`] ?? "" } : {}),
          },
        },
      },
    ];
  },
});

function shaded(doc: ReturnType<typeof fromAdf>): ReturnType<typeof fromAdf> {
  const walk = (n: ReturnType<typeof fromAdf>): ReturnType<typeof fromAdf> => {
    let attrs = n.attrs;
    if ((n.type === "tableCell" || n.type === "tableHeader") && typeof attrs?.adf === "string") {
      try {
        const tone = toneOf((JSON.parse(attrs.adf) as { attrs?: { background?: string } }).attrs?.background);
        if (tone) attrs = { ...attrs, shade: tone };
      } catch {
        // A cell whose kept attributes don't parse is simply not shaded.
      }
    }
    return { ...n, ...(attrs ? { attrs } : {}), ...(n.content ? { content: n.content.map(walk) } : {}) };
  };
  return walk(doc);
}

function Raw({ raw, ctx }: { raw: string; ctx: AdfContext }) {
  const doc = useMemo((): Adf | null => {
    try {
      return { type: "doc", content: [JSON.parse(raw) as Adf] };
    } catch {
      return null;
    }
  }, [raw]);
  const inner = useMemo(() => (doc ? { ...ctx, heads: adfHeadings(doc) } : ctx), [doc, ctx]);
  return <div className={docClass("page")}>{doc && <AdfView doc={doc} ctx={inner} />}</div>;
}

export type ConfluenceEditorProps = {
  title: string;
  /** The page's document, or an unsaved edit of it being picked up again. */
  adf: Adf;
  ctx: AdfContext;
  pages: PageRef[];
  /** The document as it would be saved, and whether it differs from what the editor opened with. */
  onChange: (adf: Adf, dirty: boolean) => void;
  onEscape: () => void;
};

/** A Confluence page in the block editor. Nothing reaches Confluence from here: the page view saves when asked to. */
export default function ConfluenceEditor({ title, adf, ctx, pages, onChange, onEscape }: ConfluenceEditorProps) {
  const t = useT(text);
  const [doc] = useState(() => shaded(fromAdf(adf)));
  const [tail] = useState(() => endsBlank(adf));
  // What the editor makes of the page before anyone types is what "unchanged" means.
  const first = useRef<string | null>(null);
  const [live] = useState(() => latest({ onChange }));
  useEffect(() => live.set({ onChange }));
  const [more] = useState(() => ({ extensions: [AdfKeep, InlineRaw], locked: t("locked"), kept: t("kept") }));
  return (
    <BlockEditor
      doc={doc}
      label={t("editing", { title })}
      renderRaw={(raw) => <Raw raw={raw} ctx={ctx} />}
      pages={pages}
      linkTo={(p) => p.path}
      more={more}
      onReady={(pm) => {
        first.current = JSON.stringify(toAdf(pm, tail));
      }}
      onChange={(pm) => {
        const next = toAdf(pm, tail);
        const json = JSON.stringify(next);
        if (first.current === null) first.current = json;
        live.get().onChange(next, json !== first.current);
      }}
      onEscape={onEscape}
    />
  );
}
