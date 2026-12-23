import { NodeSelection, Selection, TextSelection } from "@tiptap/pm/state";
import type { Extensions } from "@tiptap/core";
import { EditorContent, useEditor, type Editor } from "@tiptap/react";
import { Icon, type IconName } from "@threadline/ui";
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { useT, type Dict } from "../../../shared/i18n";
import { docClass } from "../DocMarkdown";
import { latest } from "./drafts";
import type { PMNode } from "./markdown";
import { editorExtensions } from "./nodes";
import styles from "./Editor.module.css";

const text: Dict<
  | "placeholder" | "heading" | "summary" | "locked" | "kept" | "lockedNotion" | "keptNotion" | "blocks" | "noBlock" | "text" | "textHint" | "h1" | "h2" | "h3" | "hHint" | "todo" | "todoHint" | "bullet" | "bulletHint" | "number" | "numberHint"
  | "toggle" | "toggleHint" | "quote" | "quoteHint" | "callout" | "calloutHint" | "divider" | "dividerHint" | "code" | "codeHint" | "table" | "tableHint" | "image" | "imageHint" | "page" | "pageHint"
  | "imageAsk" | "pageAsk" | "linkAsk" | "noPage" | "format" | "bold" | "italic" | "strike" | "inlineCode" | "link" | "handle" | "turnInto" | "duplicate" | "delete" | "tableTools" | "rowAdd" | "colAdd" | "rowDel" | "colDel" | "tableDel" | "blockMenu"
> = {
  en: {
    placeholder: "Type “/” for blocks", heading: "Heading", summary: "Toggle", locked: "Generated · kept current from the code", kept: "Kept as written", lockedNotion: "A page of its own in Notion", keptNotion: "Shown as in Notion", blocks: "Blocks", noBlock: "No block matches.",
    text: "Text", textHint: "Plain writing", h1: "Heading 1", h2: "Heading 2", h3: "Heading 3", hHint: "A section title", todo: "To-do list", todoHint: "Boxes to tick", bullet: "Bulleted list", bulletHint: "A simple list", number: "Numbered list", numberHint: "A list in order",
    toggle: "Toggle", toggleHint: "Hide and show what is inside", quote: "Quote", quoteHint: "Someone’s words", callout: "Callout", calloutHint: "Make it stand out", divider: "Divider", dividerHint: "A line between parts", code: "Code", codeHint: "A block of code",
    table: "Table", tableHint: "Rows and columns", image: "Image", imageHint: "From an address", page: "Page link", pageHint: "Link to another doc",
    imageAsk: "Paste the image’s address and press Enter", pageAsk: "Find a doc to link", linkAsk: "Paste a link and press Enter; leave empty to remove it", noPage: "No doc matches.",
    format: "Formatting", bold: "Bold", italic: "Italic", strike: "Strikethrough", inlineCode: "Code", link: "Link",
    handle: "Drag to move, click for more", turnInto: "Turn into", duplicate: "Duplicate", delete: "Delete", blockMenu: "Block",
    tableTools: "Table", rowAdd: "Add row", colAdd: "Add column", rowDel: "Delete row", colDel: "Delete column", tableDel: "Delete table",
  },
  ko: {
    placeholder: "“/”를 눌러 블록 넣기", heading: "제목", summary: "토글", locked: "자동 생성 · 코드에 맞춰 유지돼요", kept: "쓴 그대로 유지", lockedNotion: "Notion의 별도 문서", keptNotion: "Notion과 같게 표시", blocks: "블록", noBlock: "맞는 블록이 없어요.",
    text: "텍스트", textHint: "일반 글", h1: "제목 1", h2: "제목 2", h3: "제목 3", hHint: "섹션 제목", todo: "할 일 목록", todoHint: "체크할 상자", bullet: "글머리 기호 목록", bulletHint: "간단한 목록", number: "번호 목록", numberHint: "순서가 있는 목록",
    toggle: "토글", toggleHint: "안의 내용을 접고 펼치기", quote: "인용", quoteHint: "누군가의 말", callout: "콜아웃", calloutHint: "눈에 띄게", divider: "구분선", dividerHint: "부분 사이의 선", code: "코드", codeHint: "코드 블록",
    table: "표", tableHint: "행과 열", image: "이미지", imageHint: "주소로 넣기", page: "문서 링크", pageHint: "다른 문서로 연결",
    imageAsk: "이미지 주소를 붙여 넣고 Enter", pageAsk: "연결할 문서 찾기", linkAsk: "링크를 붙여 넣고 Enter. 비우면 링크를 지워요", noPage: "맞는 문서가 없어요.",
    format: "서식", bold: "굵게", italic: "기울임", strike: "취소선", inlineCode: "코드", link: "링크",
    handle: "끌어서 옮기고, 눌러서 더 보기", turnInto: "바꾸기", duplicate: "복제", delete: "삭제", blockMenu: "블록",
    tableTools: "표", rowAdd: "행 추가", colAdd: "열 추가", rowDel: "행 삭제", colDel: "열 삭제", tableDel: "표 삭제",
  },
};

export type PageRef = { path: string; title: string };
type Rect = { left: number; top: number; bottom: number };
type ItemId = "text" | "h1" | "h2" | "h3" | "todo" | "bullet" | "number" | "toggle" | "quote" | "callout" | "divider" | "code" | "table" | "image" | "page";
type Item = { id: ItemId; glyph: string; words: string };

const ITEMS: Item[] = [
  { id: "text", glyph: "Aa", words: "text paragraph plain" },
  { id: "h1", glyph: "H1", words: "heading 1 title h1 #" },
  { id: "h2", glyph: "H2", words: "heading 2 subtitle h2 ##" },
  { id: "h3", glyph: "H3", words: "heading 3 h3 ###" },
  { id: "todo", glyph: "☑", words: "todo to-do task checkbox check" },
  { id: "bullet", glyph: "•", words: "bullet bulleted list unordered" },
  { id: "number", glyph: "1.", words: "number numbered list ordered" },
  { id: "toggle", glyph: "▸", words: "toggle details collapse" },
  { id: "quote", glyph: "”", words: "quote blockquote" },
  { id: "callout", glyph: "!", words: "callout note tip warning" },
  { id: "divider", glyph: "—", words: "divider rule line hr" },
  { id: "code", glyph: "{}", words: "code snippet block" },
  { id: "table", glyph: "▦", words: "table grid rows columns" },
  { id: "image", glyph: "▣", words: "image picture photo" },
  { id: "page", glyph: "↗", words: "page link doc mention" },
];
const HINT: Record<ItemId, "textHint" | "hHint" | "todoHint" | "bulletHint" | "numberHint" | "toggleHint" | "quoteHint" | "calloutHint" | "dividerHint" | "codeHint" | "tableHint" | "imageHint" | "pageHint"> = {
  text: "textHint", h1: "hHint", h2: "hHint", h3: "hHint", todo: "todoHint", bullet: "bulletHint", number: "numberHint", toggle: "toggleHint", quote: "quoteHint", callout: "calloutHint", divider: "dividerHint", code: "codeHint", table: "tableHint", image: "imageHint", page: "pageHint",
};
/** What a block can be turned into from its handle. */
const TURN: ItemId[] = ["text", "h1", "h2", "h3", "bullet", "number", "todo", "quote", "callout", "code", "toggle"];
const TURNABLE = new Set(["paragraph", "heading", "codeBlock", "blockquote", "bulletList", "orderedList", "taskList"]);

function toToggle(editor: Editor): boolean {
  return editor
    .chain()
    .focus()
    .command(({ tr, state }) => {
      const { $from } = state.selection;
      const block = $from.parent;
      const s = state.schema.nodes;
      if (!block.isTextblock || block.type.spec.code || $from.depth < 1 || !s.toggle || !s.toggleSummary || !s.paragraph) return false;
      const index = $from.index(-1);
      if (!$from.node(-1).canReplaceWith(index, index + 1, s.toggle)) return false;
      const at = $from.before();
      tr.replaceWith(at, at + block.nodeSize, s.toggle.create(null, [s.toggleSummary.create(null, block.content), s.paragraph.create()]));
      tr.setSelection(TextSelection.create(tr.doc, at + 2 + block.content.size));
      return true;
    })
    .run();
}

function apply(editor: Editor, id: ItemId): boolean {
  const c = editor.chain().focus();
  switch (id) {
    case "text":
      return c.setParagraph().run();
    case "h1":
    case "h2":
    case "h3":
      return c.setHeading({ level: Number(id[1]) as 1 | 2 | 3 }).run();
    case "todo":
      return c.toggleTaskList().run();
    case "bullet":
      return c.toggleBulletList().run();
    case "number":
      return c.toggleOrderedList().run();
    case "toggle":
      return toToggle(editor);
    case "quote":
      return c.setBlockquote().run();
    case "callout":
      return c.wrapIn("callout").run();
    case "divider":
      return c.setHorizontalRule().run();
    case "code":
      return c.setCodeBlock().run();
    case "table":
      return c.insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run();
    default:
      return false;
  }
}

type Slash = { query: string; from: number; to: number; rect: Rect };

/** A `/` at the start of a word, with what was typed after it, while the caret is still at its end. */
function slashAt(editor: Editor): Slash | null {
  const { selection } = editor.state;
  const { $from, empty } = selection;
  if (!empty || !(selection instanceof TextSelection) || !$from.parent.isTextblock || $from.parent.type.spec.code) return null;
  const before = $from.parent.textBetween(0, $from.parentOffset, undefined, "\ufffc");
  const m = /(?:^|\s)\/([^/]{0,24})$/.exec(before);
  if (!m) return null;
  const query = m[1] ?? "";
  const c = editor.view.coordsAtPos($from.pos);
  return { query, from: $from.pos - query.length - 1, to: $from.pos, rect: { left: c.left, top: c.top, bottom: c.bottom } };
}

type Hover = { pos: number; left: number; top: number };

/** The block under the pointer: a list item when the pointer is on one, else the top-level block. */
function blockAt(editor: Editor, y: number): Hover | null {
  const view = editor.view;
  const box = view.dom.getBoundingClientRect();
  const hit = view.posAtCoords({ left: box.left + 40, top: y });
  if (!hit) return null;
  const $pos = view.state.doc.resolve(hit.inside >= 0 ? hit.inside : hit.pos);
  let depth = 0;
  for (let d = $pos.depth; d >= 1; d--) {
    const name = $pos.node(d).type.name;
    if (d === 1 || name === "listItem" || name === "taskItem") {
      depth = d;
      break;
    }
  }
  const pos = depth > 0 ? $pos.before(depth) : hit.inside >= 0 ? hit.inside : -1;
  if (pos < 0 || !view.state.doc.nodeAt(pos)) return null;
  const dom = view.nodeDOM(pos);
  if (!(dom instanceof HTMLElement)) return null;
  const r = dom.getBoundingClientRect();
  if (y < r.top - 4 || y > r.bottom + 4) return null;
  return { pos, left: (depth > 1 ? r.left - 30 : box.left) - 26, top: r.top };
}

/** Hands the block at `pos` to the editor's own drag and drop, as a move. */
function startDrag(editor: Editor, pos: number, data: DataTransfer) {
  const view = editor.view;
  const node = view.state.doc.nodeAt(pos);
  if (!node) return;
  const selection = NodeSelection.create(view.state.doc, pos);
  view.dispatch(view.state.tr.setSelection(selection));
  view.dragging = { slice: selection.content(), move: true };
  data.effectAllowed = "move";
  data.setData("text/plain", node.textContent.slice(0, 200));
  const dom = view.nodeDOM(pos);
  if (dom instanceof HTMLElement) data.setDragImage(dom, 0, 0);
}

function Floating({ rect, children, label, above }: { rect: Rect; children: ReactNode; label: string; above?: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  // Placed after every render: its own size changes with what it lists.
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const { width, height } = el.getBoundingClientRect();
    const up = above || rect.bottom + 8 + height > window.innerHeight - 8;
    el.style.left = `${Math.max(8, Math.min(rect.left, window.innerWidth - width - 8))}px`;
    el.style.top = `${up ? Math.max(8, rect.top - height - 8) : rect.bottom + 8}px`;
    el.style.visibility = "visible";
  });
  return (
    <div ref={ref} className={styles.floating} role="group" aria-label={label} onMouseDown={(e) => !(e.target instanceof HTMLInputElement) && e.preventDefault()}>
      {children}
    </div>
  );
}

type Ask = { kind: "image" | "page" | "link"; rect: Rect; value: string };

export type BlockEditorProps = {
  doc: PMNode;
  label: string;
  renderRaw: (raw: string) => ReactNode;
  pages: PageRef[];
  /** The address a link to `page` gets in this document. */
  linkTo: (page: PageRef) => string;
  /** Where the click that opened the editor landed, so the caret starts there. */
  at?: { x: number; y: number } | null;
  /** The document is a Notion page: its blocks keep their Notion ids and what Notion alone can show. */
  notion?: boolean;
  /** Nodes and attributes another kind of page needs, and what its kept blocks are called. */
  more?: { extensions: Extensions; locked: string; kept: string };
  onReady: (doc: PMNode) => void;
  onChange: (doc: PMNode) => void;
  onEscape: () => void;
};

/** The block editor: type in place, `/` for blocks, Markdown shortcuts, a handle on every block, a toolbar on selected text. */
export function BlockEditor({ doc, label, renderRaw, pages, linkTo, at, notion, more, onReady, onChange, onEscape }: BlockEditorProps) {
  const t = useT(text);
  const [, setTick] = useState(0);
  const [picked, setPicked] = useState(0);
  const [closedAt, setClosedAt] = useState<number | null>(null);
  const [ask, setAsk] = useState<Ask | null>(null);
  const [hover, setHover] = useState<Hover | null>(null);
  const [menu, setMenu] = useState<Hover | null>(null);
  const keys = useRef<(e: KeyboardEvent) => boolean>(() => false);
  const [live] = useState(() => latest({ onChange, onReady, onEscape, renderRaw }));
  useEffect(() => live.set({ onChange, onReady, onEscape, renderRaw }));
  const [extensions] = useState(() => editorExtensions({ placeholder: t("placeholder"), heading: t("heading"), summary: t("summary"), locked: more?.locked ?? t(notion ? "lockedNotion" : "locked"), kept: more?.kept ?? t(notion ? "keptNotion" : "kept") }, (raw) => live.get().renderRaw(raw), notion, more?.extensions));
  const editor = useEditor({
    extensions,
    content: doc,
    editorProps: {
      attributes: { class: `${docClass("page")} ${styles.surface} ${notion ? styles.notionDoc : ""}`, role: "textbox", "aria-multiline": "true", "aria-label": label, spellcheck: "false", "data-doc-body": "edit" },
      handleKeyDown: (_view, e) => keys.current(e),
    },
    onCreate: ({ editor: e }) => live.get().onReady(e.getJSON() as PMNode),
    onUpdate: ({ editor: e }) => live.get().onChange(e.getJSON() as PMNode),
  });

  useEffect(() => {
    if (!editor) return;
    const tick = () => setTick((n) => n + 1);
    const moved = () => {
      setHover(null);
      setMenu(null);
      tick();
    };
    editor.on("transaction", tick);
    editor.on("focus", tick);
    editor.on("blur", tick);
    window.addEventListener("scroll", moved, true);
    window.addEventListener("resize", moved);
    return () => {
      editor.off("transaction", tick);
      editor.off("focus", tick);
      editor.off("blur", tick);
      window.removeEventListener("scroll", moved, true);
      window.removeEventListener("resize", moved);
    };
  }, [editor]);

  // The caret goes where the click landed, once, when the editor's view is on the page.
  const started = useRef(false);
  useEffect(() => {
    if (!editor) return;
    let frame = 0;
    const start = () => {
      if (started.current) return;
      if (!editor.view.dom.isConnected) {
        frame = window.requestAnimationFrame(start);
        return;
      }
      started.current = true;
      // Straight to the view, with a transaction made from its state at this instant: taking focus can itself change the
      // selection (WebKit does), and a transaction prepared before that no longer applies.
      const view = editor.view;
      view.focus();
      const hit = at ? view.posAtCoords({ left: at.x, top: at.y }) : null;
      const doc = view.state.doc;
      view.dispatch(view.state.tr.setSelection(hit ? Selection.near(doc.resolve(Math.min(hit.pos, doc.content.size))) : Selection.atStart(doc)));
    };
    frame = window.requestAnimationFrame(start);
    return () => window.cancelAnimationFrame(frame);
  }, [editor, at]);

  /** The open `/` menu, read from the editor as it is this instant: keys can arrive before the next render. */
  const menuNow = (): { slash: Slash | null; items: Item[] } => {
    const found = editor && editor.isFocused && !ask ? slashAt(editor) : null;
    const q = found?.query.toLowerCase() ?? "";
    const list = ITEMS.filter((i) => !q || i.words.includes(q) || t(i.id).toLowerCase().includes(q));
    // Words after a slash that name no block are just text with a slash in it.
    const open = found && found.from !== closedAt && !(list.length === 0 && /\s/.test(found.query));
    return { slash: open ? found : null, items: list };
  };
  const { slash, items } = menuNow();
  const index = Math.min(picked, Math.max(0, items.length - 1));

  const caret = useCallback((): Rect => {
    if (!editor) return { left: 0, top: 0, bottom: 0 };
    const c = editor.view.coordsAtPos(editor.state.selection.from);
    return { left: c.left, top: c.top, bottom: c.bottom };
  }, [editor]);

  const choose = useCallback(
    (item: Item, s: Slash) => {
      if (!editor) return;
      editor.chain().focus().deleteRange({ from: s.from, to: s.to }).run();
      setPicked(0);
      if (item.id === "image" || item.id === "page") setAsk({ kind: item.id, rect: s.rect, value: "" });
      else apply(editor, item.id);
    },
    [editor],
  );

  const askLink = useCallback(() => {
    if (!editor) return;
    if (editor.state.selection.empty && editor.isActive("link")) editor.chain().extendMarkRange("link").run();
    if (editor.state.selection.empty) return;
    setAsk({ kind: "link", rect: caret(), value: String(editor.getAttributes("link").href ?? "") });
  }, [editor, caret]);

  useLayoutEffect(() => {
    keys.current = (e) => {
      const now = menuNow();
      if (now.slash) {
        const at = Math.min(picked, Math.max(0, now.items.length - 1));
        const item = now.items[at];
        if (e.key === "ArrowDown" || e.key === "ArrowUp") {
          setPicked((at + (e.key === "ArrowDown" ? 1 : now.items.length - 1)) % Math.max(1, now.items.length));
          return true;
        }
        if ((e.key === "Enter" || e.key === "Tab") && item) {
          choose(item, now.slash);
          return true;
        }
        if (e.key === "Escape") {
          setClosedAt(now.slash.from);
          return true;
        }
      }
      if ((e.metaKey || e.ctrlKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "k") {
        askLink();
        return true;
      }
      if (e.key === "Escape") {
        if (menu) setMenu(null);
        else live.get().onEscape();
        return true;
      }
      setHover(null);
      return false;
    };
  });

  const answer = (value: string, page?: PageRef) => {
    if (!editor || !ask) return;
    const v = value.trim();
    if (ask.kind === "image" && v) editor.chain().focus().setImage({ src: v }).run();
    else if (ask.kind === "page" && page) editor.chain().focus().insertContent([{ type: "text", text: page.title, marks: [{ type: "link", attrs: { href: linkTo(page) } }] }, { type: "text", text: " " }]).run();
    else if (ask.kind === "link" && v) editor.chain().focus().extendMarkRange("link").setLink({ href: v }).run();
    else if (ask.kind === "link") editor.chain().focus().extendMarkRange("link").unsetLink().run();
    else editor.commands.focus();
    setAsk(null);
  };

  const sel = editor?.state.selection;
  const inCode = !!editor && (editor.isActive("codeBlock") || !!sel?.$from.parent.type.spec.code);
  const showBar = !!editor && editor.isFocused && !ask && !slash && sel instanceof TextSelection && !sel.empty && !inCode;
  const barRect = (): Rect => {
    if (!editor || !sel) return { left: 0, top: 0, bottom: 0 };
    const a = editor.view.coordsAtPos(sel.from);
    const b = editor.view.coordsAtPos(sel.to);
    return { left: Math.min(a.left, b.left), top: Math.min(a.top, b.top), bottom: Math.max(a.bottom, b.bottom) };
  };

  let table: { rect: Rect } | null = null;
  if (editor && editor.isFocused && sel && !ask && !slash && !showBar) {
    for (let d = sel.$from.depth; d >= 1; d--) {
      if (sel.$from.node(d).type.name !== "table") continue;
      const dom = editor.view.nodeDOM(sel.$from.before(d));
      if (dom instanceof HTMLElement) {
        const r = dom.getBoundingClientRect();
        table = { rect: { left: r.left, top: r.top, bottom: r.bottom } };
      }
      break;
    }
  }

  const blockOf = (h: Hover | null) => (editor && h ? editor.state.doc.nodeAt(h.pos) : null);
  const menuNode = blockOf(menu);
  const act = (what: "duplicate" | "delete" | ItemId) => {
    if (!editor || !menu || !menuNode) return;
    const { pos } = menu;
    setMenu(null);
    setHover(null);
    if (what === "duplicate") editor.chain().focus().insertContentAt(pos + menuNode.nodeSize, menuNode.type.create({ ...menuNode.attrs, key: null }, menuNode.content, menuNode.marks).toJSON()).run();
    else if (what === "delete") editor.chain().focus().deleteRange({ from: pos, to: pos + menuNode.nodeSize }).run();
    else {
      const size = menuNode.nodeSize;
      editor
        .chain()
        .focus()
        .command(({ tr }) => {
          tr.setSelection(TextSelection.between(tr.doc.resolve(pos + 1), tr.doc.resolve(pos + size - 1)));
          return true;
        })
        .clearNodes()
        .run();
      apply(editor, what);
    }
  };

  const drag = (e: React.DragEvent) => {
    if (editor && hover) startDrag(editor, hover.pos, e.dataTransfer);
  };

  const mark = (name: "bold" | "italic" | "strike" | "code", glyph: string, labelKey: "bold" | "italic" | "strike" | "inlineCode") => (
    <button key={name} className={styles.barButton} data-mark={name} aria-pressed={editor?.isActive(name) ?? false} aria-label={t(labelKey)} title={t(labelKey)} onClick={() => editor?.chain().focus().toggleMark(name).run()}>
      {glyph}
    </button>
  );
  const pageHits = ask?.kind === "page" ? pages.filter((p) => !ask.value.trim() || p.title.toLowerCase().includes(ask.value.trim().toLowerCase()) || p.path.toLowerCase().includes(ask.value.trim().toLowerCase())).slice(0, 8) : [];
  const hoverNode = blockOf(hover);

  return (
    <div
      className={styles.editor}
      onMouseMove={(e) => {
        if (!editor || menu || e.buttons) return;
        if (e.target instanceof HTMLElement && e.target.closest(`.${styles.handle}`)) return;
        const next = blockAt(editor, e.clientY);
        setHover((h) => (next && h && h.pos === next.pos && h.top === next.top ? h : next));
      }}
      onMouseLeave={() => !menu && setHover(null)}
    >
      <EditorContent editor={editor} />
      {editor && hover && hoverNode && (
        <button
          className={styles.handle}
          ref={(el) => {
            if (el) {
              el.style.left = `${hover.left}px`;
              el.style.top = `${hover.top}px`;
            }
          }}
          draggable
          aria-label={t("handle")}
          title={t("handle")}
          aria-haspopup="menu"
          aria-expanded={!!menu}
          onDragStart={drag}
          onDragEnd={() => setHover(null)}
          onClick={() => setMenu(menu ? null : hover)}
        >
          <span className={styles.grip} aria-hidden />
        </button>
      )}
      {editor && menu && menuNode && (
        <Floating rect={{ left: menu.left, top: menu.top, bottom: menu.top + 24 }} label={t("blockMenu")}>
          <div className={styles.menu} role="menu">
            {TURNABLE.has(menuNode.type.name) && (
              <>
                <div className={styles.menuHead}>{t("turnInto")}</div>
                {TURN.map((id) => {
                  const item = ITEMS.find((i) => i.id === id);
                  return (
                    <button key={id} role="menuitem" className={styles.menuItem} onClick={() => act(id)}>
                      <span className={styles.glyph} aria-hidden>
                        {item?.glyph}
                      </span>
                      {t(id)}
                    </button>
                  );
                })}
                <div className={styles.menuRule} />
              </>
            )}
            {menuNode.attrs.locked !== true && (
              <>
                <button role="menuitem" className={styles.menuItem} onClick={() => act("duplicate")}>
                  <span className={styles.glyph} aria-hidden>
                    <Icon name="copy" size={12} />
                  </span>
                  {t("duplicate")}
                </button>
                <button role="menuitem" className={styles.menuItem} onClick={() => act("delete")}>
                  <span className={styles.glyph} aria-hidden>
                    <Icon name="trash" size={12} />
                  </span>
                  {t("delete")}
                </button>
              </>
            )}
            {menuNode.attrs.locked === true && <div className={styles.menuHead}>{t("locked")}</div>}
          </div>
        </Floating>
      )}
      {editor && slash && (
        <Floating rect={slash.rect} label={t("blocks")}>
          <div className={styles.menu} role="listbox" aria-label={t("blocks")}>
            {items.length === 0 && <div className={styles.menuHead}>{t("noBlock")}</div>}
            {items.map((item, i) => (
              <button key={item.id} role="option" aria-selected={i === index} className={styles.menuItem} onMouseEnter={() => setPicked(i)} onClick={() => choose(item, slash)}>
                <span className={styles.glyph} aria-hidden>
                  {item.glyph}
                </span>
                <span className={styles.menuText}>
                  <span>{t(item.id)}</span>
                  <span className={styles.menuHint}>{t(HINT[item.id])}</span>
                </span>
              </button>
            ))}
          </div>
        </Floating>
      )}
      {editor && showBar && (
        <Floating rect={barRect()} label={t("format")} above>
          <div className={styles.bar} role="toolbar" aria-label={t("format")}>
            {mark("bold", "B", "bold")}
            {mark("italic", "I", "italic")}
            {mark("strike", "S", "strike")}
            {mark("code", "<>", "inlineCode")}
            <button className={styles.barButton} data-mark="link" aria-pressed={editor.isActive("link")} aria-label={t("link")} title={`${t("link")} ⌘K`} onClick={askLink}>
              <Icon name={"globe" satisfies IconName} size={14} />
            </button>
          </div>
        </Floating>
      )}
      {editor && table && (
        <Floating rect={table.rect} label={t("tableTools")} above>
          <div className={styles.bar} role="toolbar" aria-label={t("tableTools")}>
            {(
              [
                ["rowAdd", () => editor.chain().focus().addRowAfter().run()],
                ["colAdd", () => editor.chain().focus().addColumnAfter().run()],
                ["rowDel", () => editor.chain().focus().deleteRow().run()],
                ["colDel", () => editor.chain().focus().deleteColumn().run()],
                ["tableDel", () => editor.chain().focus().deleteTable().run()],
              ] as const
            ).map(([key, run]) => (
              <button key={key} className={styles.barText} onClick={run}>
                {t(key)}
              </button>
            ))}
          </div>
        </Floating>
      )}
      {editor && ask && (
        <Floating rect={ask.rect} label={t(ask.kind === "image" ? "image" : ask.kind === "page" ? "page" : "link")}>
          <div className={styles.ask}>
            <input
              autoFocus
              className={styles.askInput}
              value={ask.value}
              placeholder={t(ask.kind === "image" ? "imageAsk" : ask.kind === "page" ? "pageAsk" : "linkAsk")}
              aria-label={t(ask.kind === "image" ? "imageAsk" : ask.kind === "page" ? "pageAsk" : "linkAsk")}
              onChange={(e) => setAsk({ ...ask, value: e.target.value })}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  answer(ask.value, pageHits[0]);
                } else if (e.key === "Escape") {
                  e.preventDefault();
                  e.stopPropagation();
                  setAsk(null);
                  editor.commands.focus();
                }
              }}
              onBlur={() => setAsk(null)}
            />
            {ask.kind === "page" && (
              <div className={styles.menu} role="listbox">
                {pageHits.length === 0 && <div className={styles.menuHead}>{t("noPage")}</div>}
                {pageHits.map((p, i) => (
                  <button key={p.path} role="option" aria-selected={i === 0} className={styles.menuItem} onClick={() => answer(ask.value, p)}>
                    <span className={styles.glyph} aria-hidden>
                      <Icon name="docs" size={12} />
                    </span>
                    <span className={styles.menuText}>
                      <span>{p.title}</span>
                      <span className={styles.menuHint}>{p.path}</span>
                    </span>
                  </button>
                ))}
              </div>
            )}
          </div>
        </Floating>
      )}
    </div>
  );
}
