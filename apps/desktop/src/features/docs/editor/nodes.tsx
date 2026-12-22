import { Extension, Mark, Node, type Extensions } from "@tiptap/core";
import { Image } from "@tiptap/extension-image";
import { TaskItem, TaskList } from "@tiptap/extension-list";
import { TableKit } from "@tiptap/extension-table";
import { Placeholder } from "@tiptap/extensions";
import { Plugin, TextSelection } from "@tiptap/pm/state";
import { NodeViewWrapper, ReactNodeViewRenderer, type NodeViewProps } from "@tiptap/react";
import { StarterKit } from "@tiptap/starter-kit";
import type { ReactNode } from "react";
import doc from "../DocMarkdown.module.css";
import page from "../page/Page.module.css";
import { tint } from "../page/notion";
import styles from "./Editor.module.css";

/** Block types that remember which block of the file they came from. */
const KEYED = ["paragraph", "heading", "bulletList", "orderedList", "taskList", "blockquote", "codeBlock", "horizontalRule", "table", "image", "callout", "toggle", "rawBlock", "listItem", "taskItem", "tableRow"];
/** In a Notion page, the nodes that are blocks of their own there. A list is only its items. */
const NOTION_BLOCKS = new Set(KEYED.filter((t) => !t.endsWith("List")));

const BlockKey = Extension.create({
  name: "blockKey",
  addGlobalAttributes() {
    return [
      { types: KEYED, attributes: { key: { default: null, rendered: false, keepOnSplit: false } } },
      { types: ["table"], attributes: { aligns: { default: null, rendered: false }, rowHeader: { default: false, rendered: false }, columnHeader: { default: true, rendered: false } } },
      // What Notion holds for a block that the editor shows but has no control for; it goes back as it came.
      { types: ["paragraph", "heading", "listItem", "taskItem", "blockquote", "toggle", "callout"], attributes: { ncolor: { default: null, rendered: false } } },
      { types: ["codeBlock", "image"], attributes: { caption: { default: null, rendered: false } } },
      { types: ["image"], attributes: { hosted: { default: false, rendered: false } } },
    ];
  },
});

let made = 0;
const newKey = () => `new:${Date.now().toString(36)}${(made++).toString(36)}${Math.random().toString(36).slice(2, 8)}`;

/** Gives every block made here a name of its own, so the service can tell it from the next one when it sends them to Notion. */
const UniqueKeys = Extension.create({
  name: "uniqueKeys",
  addProseMirrorPlugins() {
    return [
      new Plugin({
        appendTransaction: (trs, _old, state) => {
          if (!trs.some((tr) => tr.docChanged)) return null;
          const seen = new Set<string>();
          const tr = state.tr;
          state.doc.descendants((node, pos) => {
            if (!NOTION_BLOCKS.has(node.type.name)) return;
            const key = typeof node.attrs.key === "string" ? node.attrs.key : null;
            if (key && !seen.has(key)) seen.add(key);
            else tr.setNodeMarkup(pos, undefined, { ...node.attrs, key: newKey() });
          });
          return tr.docChanged ? tr.setMeta("addToHistory", false) : null;
        },
      }),
    ];
  },
});

/** A colour Notion gave a run of text. */
const Tint = Mark.create({
  name: "tint",
  addAttributes() {
    return { color: { default: "default" } };
  },
  parseHTML() {
    return [{ tag: "span[data-tint]", getAttrs: (el) => ({ color: (el as HTMLElement).getAttribute("data-tint") }) }];
  },
  renderHTML({ mark }) {
    const { ink, fill } = tint(String(mark.attrs.color));
    return ["span", { "data-tint": String(mark.attrs.color), class: [ink ? page[`ink_${ink}`] : "", fill ? page[`mark_${fill}`] : ""].filter(Boolean).join(" ") }, 0];
  },
});

/** A mention or an equation inside a line: kept as Notion gave it, shown as its text. */
export const InlineRaw = Node.create({
  name: "inlineRaw",
  group: "inline",
  inline: true,
  atom: true,
  addAttributes() {
    return { json: { default: "{}", rendered: false }, text: { default: "" } };
  },
  parseHTML() {
    return [{ tag: "span[data-inline-raw]" }];
  },
  renderHTML({ node }) {
    return ["span", { "data-inline-raw": "", class: page.mention }, String(node.attrs.text ?? "")];
  },
});

const Callout = Node.create({
  name: "callout",
  group: "block",
  content: "block+",
  defining: true,
  addAttributes() {
    return { icon: { default: "💡" }, iconRaw: { default: null, rendered: false }, tone: { default: null }, alert: { default: null } };
  },
  parseHTML() {
    return [{ tag: "div[data-callout]" }];
  },
  renderHTML({ node }) {
    const tone = typeof node.attrs.tone === "string" ? (doc[`fill_${node.attrs.tone}`] ?? "") : "";
    return ["div", { "data-callout": "", class: `${doc.calloutBox} ${tone}` }, ["span", { class: doc.calloutMark, contenteditable: "false" }, String(node.attrs.icon ?? "💡")], ["div", { class: doc.calloutBody }, 0]];
  },
});

const ToggleSummary = Node.create({
  name: "toggleSummary",
  content: "inline*",
  defining: true,
  selectable: false,
  parseHTML() {
    return [{ tag: "div[data-toggle-summary]" }];
  },
  renderHTML() {
    return ["div", { "data-toggle-summary": "", class: styles.toggleSummary }, 0];
  },
});

const Toggle = Node.create({
  name: "toggle",
  group: "block",
  content: "toggleSummary block+",
  defining: true,
  addAttributes() {
    return { open: { default: true, rendered: false } };
  },
  parseHTML() {
    return [{ tag: "div[data-toggle]" }];
  },
  renderHTML({ node }) {
    return ["div", { "data-toggle": "", "data-open": String(node.attrs.open !== false), class: styles.toggle }, 0];
  },
  addKeyboardShortcuts() {
    return {
      // Enter on the first line goes into the toggle instead of cutting its title in two.
      Enter: ({ editor }) => {
        const { $from, empty } = editor.state.selection;
        if (!empty || $from.parent.type.name !== "toggleSummary") return false;
        const toggle = $from.node(-1);
        const at = $from.before(-1);
        const inside = at + 1 + $from.parent.nodeSize;
        const tr = editor.state.tr;
        if (toggle.attrs.open === false) tr.setNodeMarkup(at, undefined, { ...toggle.attrs, open: true });
        const first = toggle.child(1);
        if (first.type.name !== "paragraph" || first.content.size > 0) tr.insert(inside, editor.schema.nodes.paragraph!.create());
        tr.setSelection(TextSelection.create(tr.doc, inside + 1));
        editor.view.dispatch(tr.scrollIntoView());
        return true;
      },
      Backspace: ({ editor }) => {
        const { $from, empty } = editor.state.selection;
        if (!empty || $from.parent.type.name !== "toggleSummary" || $from.parentOffset > 0) return false;
        const toggle = $from.node(-1);
        const at = $from.before(-1);
        const kept = [editor.schema.nodes.paragraph!.create(null, $from.parent.content), ...Array.from({ length: toggle.childCount - 1 }, (_, i) => toggle.child(i + 1))];
        const tr = editor.state.tr.replaceWith(at, at + toggle.nodeSize, kept);
        tr.setSelection(TextSelection.create(tr.doc, at + 1));
        editor.view.dispatch(tr);
        return true;
      },
    };
  },
  addProseMirrorPlugins() {
    return [
      new Plugin({
        props: {
          handleDOMEvents: {
            mousedown: (view, event) => {
              const el = event.target instanceof HTMLElement ? event.target.closest("[data-toggle-summary]") : null;
              if (!el || !(event.target instanceof HTMLElement) || event.target !== el) return false;
              if (event.clientX - el.getBoundingClientRect().left > 24) return false;
              const $pos = view.state.doc.resolve(view.posAtDOM(el, 0));
              const at = $pos.before($pos.depth - 1);
              const toggle = view.state.doc.nodeAt(at);
              if (toggle?.type.name !== "toggle") return false;
              event.preventDefault();
              view.dispatch(view.state.tr.setNodeMarkup(at, undefined, { ...toggle.attrs, open: toggle.attrs.open === false }));
              return true;
            },
          },
        },
      }),
    ];
  },
});

type RawOptions = { render: (raw: string) => ReactNode; lockedLabel: string; keptLabel: string };

function RawView({ node, extension, selected }: NodeViewProps) {
  const o = extension.options as RawOptions;
  const locked = node.attrs.locked === true;
  return (
    <NodeViewWrapper className={`${styles.raw} ${selected ? styles.rawOn : ""}`} data-locked={locked || undefined} contentEditable={false}>
      <span className={styles.rawTag}>{locked ? o.lockedLabel : o.keptLabel}</span>
      <div className={styles.rawBody}>{o.render(String(node.attrs.raw ?? ""))}</div>
    </NodeViewWrapper>
  );
}

/** Markdown the editor has no block for, and sections an agent keeps current: shown as they read, moved as a whole, never typed into. */
const RawBlock = Node.create<RawOptions>({
  name: "rawBlock",
  group: "block",
  atom: true,
  draggable: true,
  addOptions() {
    return { render: (raw) => raw, lockedLabel: "", keptLabel: "" };
  },
  addAttributes() {
    return { raw: { default: "" }, locked: { default: false } };
  },
  parseHTML() {
    return [{ tag: "div[data-raw]" }];
  },
  renderHTML() {
    return ["div", { "data-raw": "" }];
  },
  addNodeView() {
    return ReactNodeViewRenderer(RawView);
  },
  addProseMirrorPlugins() {
    const locked = (d: { descendants: (f: (n: { type: { name: string }; attrs: Record<string, unknown> }) => void) => void }) => {
      const out: string[] = [];
      d.descendants((n) => {
        if (n.type.name === "rawBlock" && n.attrs.locked === true) out.push(String(n.attrs.raw));
      });
      return out.sort().join("\u0000");
    };
    // A generated section can be moved with the text around it, but no edit may drop or change one.
    return [new Plugin({ filterTransaction: (tr, state) => !tr.docChanged || locked(tr.doc) === locked(state.doc) })];
  },
});

export type EditorLabels = { placeholder: string; heading: string; summary: string; locked: string; kept: string };

export function editorExtensions(labels: EditorLabels, renderRaw: (raw: string) => ReactNode, notion = false, more: Extensions = []): Extensions {
  return [
    ...more,
    ...(notion ? [UniqueKeys, Tint, InlineRaw] : []),
    StarterKit.configure({
      link: { openOnClick: false, autolink: true, HTMLAttributes: { class: doc.link } },
      codeBlock: { HTMLAttributes: { class: doc.pre } },
      dropcursor: { class: styles.drop, width: 2 },
    }),
    TaskList.configure({ HTMLAttributes: { class: styles.tasks } }),
    TaskItem.configure({ nested: true }),
    TableKit.configure({ table: { resizable: false, HTMLAttributes: { class: styles.table } } }),
    Image.configure({ HTMLAttributes: { class: doc.img } }),
    Placeholder.configure({
      placeholder: ({ node }) => (node.type.name === "heading" ? labels.heading : node.type.name === "toggleSummary" ? labels.summary : labels.placeholder),
      includeChildren: true,
      showOnlyCurrent: true,
    }),
    BlockKey,
    Callout,
    Toggle,
    ToggleSummary,
    RawBlock.configure({ render: renderRaw, lockedLabel: labels.locked, keptLabel: labels.kept }),
  ];
}
