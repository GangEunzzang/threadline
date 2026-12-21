import { tr, type Dict } from "../../../../shared/i18n";
import type { EditRecord } from "./history";
import { attrOf, bodyOf, el, elements, parentOf, place, plainText, serialiseNode, type Doc, type ElNode } from "./source";
import { tokenLabel } from "./tokens";

export const NAME_ATTR = "data-tl-name";
export const LOCK_ATTR = "data-tl-locked";

type Noun =
  | "page" | "button" | "link" | "image" | "input" | "select" | "heading" | "text" | "label" | "list" | "item" | "nav" | "header" | "footer" | "main" | "section"
  | "sidebar" | "form" | "table" | "row" | "cell" | "vector" | "divider" | "box" | "video" | "details" | "summary" | "article" | "quote" | "code";

const text: Dict<
  | Noun | "textEdit" | "style" | "moveBefore" | "moveEnd" | "moveInto" | "deleted" | "duplicated" | "grouped" | "ungrouped" | "pasted" | "hid" | "showed" | "restored"
  | "position" | "none" | "copy" | "sidePadding" | "endPadding" | "sideMargin" | "endMargin"
> = {
  en: {
    page: "Page", button: "Button", link: "Link", image: "Image", input: "Input", select: "Select", heading: "Heading", text: "Text", label: "Label", list: "List", item: "List item",
    nav: "Nav", header: "Header", footer: "Footer", main: "Main", section: "Section", sidebar: "Sidebar", form: "Form", table: "Table", row: "Row", cell: "Cell", vector: "Vector",
    divider: "Divider", box: "Box", video: "Video", details: "Details", summary: "Summary", article: "Article", quote: "Quote", code: "Code",
    textEdit: "{name} text “{before}” → “{after}”",
    style: "{name} {prop} {before} → {after}",
    moveBefore: "Moved {name} before {other}",
    moveEnd: "Moved {name} to the end of {parent}",
    moveInto: "Moved {name} into {parent}",
    deleted: "Deleted {name}",
    duplicated: "Duplicated {name}",
    grouped: "Grouped {n} layers",
    ungrouped: "Ungrouped {name}",
    pasted: "Pasted {name} into {parent}",
    hid: "Hid {name}",
    showed: "Showed {name}",
    restored: "Restored version {n}",
    position: "child {i} of {n} in {parent}",
    none: "none",
    copy: "{name} copy",
    sidePadding: "side padding",
    endPadding: "top and bottom padding",
    sideMargin: "side margin",
    endMargin: "top and bottom margin",
  },
  ko: {
    page: "페이지", button: "버튼", link: "링크", image: "이미지", input: "입력", select: "선택", heading: "제목", text: "글자", label: "레이블", list: "목록", item: "목록 항목",
    nav: "내비게이션", header: "헤더", footer: "푸터", main: "본문", section: "섹션", sidebar: "사이드바", form: "폼", table: "표", row: "행", cell: "셀", vector: "벡터",
    divider: "구분선", box: "상자", video: "동영상", details: "펼침", summary: "요약", article: "글", quote: "인용", code: "코드",
    textEdit: "{name} 글자 「{before}」 → 「{after}」",
    style: "{name} {prop} {before} → {after}",
    moveBefore: "{name}을(를) {other} 앞으로 이동",
    moveEnd: "{name}을(를) {parent} 맨 끝으로 이동",
    moveInto: "{name}을(를) {parent} 안으로 이동",
    deleted: "{name} 삭제",
    duplicated: "{name} 복제",
    grouped: "레이어 {n}개 묶기",
    ungrouped: "{name} 묶음 풀기",
    pasted: "{name}을(를) {parent}에 붙여넣기",
    hid: "{name} 숨기기",
    showed: "{name} 보이기",
    restored: "버전 {n} 복원",
    position: "{parent}의 {n}개 중 {i}번째",
    none: "없음",
    copy: "{name} 복사본",
    sidePadding: "좌우 안쪽 여백",
    endPadding: "상하 안쪽 여백",
    sideMargin: "좌우 바깥 여백",
    endMargin: "상하 바깥 여백",
  },
};

const props: Dict<string> = {
  en: {
    "background-color": "fill", color: "text colour", padding: "padding", "padding-top": "top padding", "padding-right": "right padding", "padding-bottom": "bottom padding", "padding-left": "left padding",
    margin: "margin", "margin-top": "top margin", "margin-right": "right margin", "margin-bottom": "bottom margin", "margin-left": "left margin", gap: "gap", "border-radius": "radius",
    "font-size": "font size", "font-weight": "weight", "font-family": "font", "line-height": "line height", "letter-spacing": "letter spacing", width: "width", height: "height", "flex-basis": "width in its row",
    "box-shadow": "shadow", display: "layout", "flex-direction": "direction", "align-items": "alignment", "justify-content": "distribution", "flex-wrap": "wrapping", "text-align": "text alignment",
    "border-width": "border width", "border-style": "border style", "border-color": "border colour", left: "left", top: "top", right: "right", bottom: "bottom", "align-self": "alignment",
    opacity: "opacity", flex: "flex",
  },
  ko: {
    "background-color": "배경", color: "글자 색", padding: "안쪽 여백", "padding-top": "위 안쪽 여백", "padding-right": "오른쪽 안쪽 여백", "padding-bottom": "아래 안쪽 여백", "padding-left": "왼쪽 안쪽 여백",
    margin: "바깥 여백", "margin-top": "위 바깥 여백", "margin-right": "오른쪽 바깥 여백", "margin-bottom": "아래 바깥 여백", "margin-left": "왼쪽 바깥 여백", gap: "간격", "border-radius": "모서리",
    "font-size": "글자 크기", "font-weight": "굵기", "font-family": "글꼴", "line-height": "줄 높이", "letter-spacing": "자간", width: "너비", height: "높이", "flex-basis": "줄 안 너비",
    "box-shadow": "그림자", display: "레이아웃", "flex-direction": "방향", "align-items": "정렬", "justify-content": "분배", "flex-wrap": "줄바꿈", "text-align": "글자 정렬",
    "border-width": "테두리 두께", "border-style": "테두리 모양", "border-color": "테두리 색", left: "왼쪽", top: "위", right: "오른쪽", bottom: "아래", "align-self": "정렬",
    opacity: "불투명도", flex: "flex",
  },
};

const TAG_NOUN: Record<string, Noun> = {
  body: "page", button: "button", a: "link", img: "image", input: "input", textarea: "input", select: "select", h1: "heading", h2: "heading", h3: "heading", h4: "heading", h5: "heading", h6: "heading",
  p: "text", span: "text", b: "text", strong: "text", em: "text", i: "text", small: "text", label: "label", ul: "list", ol: "list", li: "item", nav: "nav", header: "header", footer: "footer",
  main: "main", section: "section", aside: "sidebar", form: "form", table: "table", tr: "row", td: "cell", th: "cell", svg: "vector", hr: "divider", video: "video", details: "details",
  summary: "summary", article: "article", blockquote: "quote", code: "code", pre: "code", picture: "image", canvas: "image",
};

const CLASS_NOUN: [RegExp, Noun][] = [[/^(btn|button)$/i, "button"], [/^nav(bar)?$/i, "nav"], [/^(img|image|photo|thumb|avatar)$/i, "image"]];

const GENERIC = new Set(["div", "span", "section", "article", "aside", "a", "i", "b", "li", "ul", "label", "header", "footer", "main", "nav", "p"]);

const classesOf = (n: ElNode) => (attrOf(n, "class") ?? "").split(/\s+/).filter(Boolean);

function humanise(cls: string): string {
  const words = cls.replace(/([a-z0-9])([A-Z])/g, "$1 $2").replace(/[-_]+/g, " ").trim().toLowerCase();
  return words ? words[0]!.toUpperCase() + words.slice(1) : "";
}

/** What a layer is, without its text: a name someone gave it, a role its class suggests, or its tag in plain words. */
export function baseName(n: ElNode): string {
  const t = tr(text);
  const given = attrOf(n, NAME_ATTR)?.trim() || attrOf(n, "aria-label")?.trim();
  if (given) return given;
  const classes = classesOf(n);
  for (const c of classes) {
    const hit = CLASS_NOUN.find(([re]) => re.test(c));
    if (hit) return t(hit[1]);
  }
  const first = classes.find((c) => /^[A-Za-z][\w-]{1,}$/.test(c) && !/^(small|muted|on|off|active|selected|disabled|open|between|center|ghost|primary|secondary)$/i.test(c));
  if (first && GENERIC.has(n.tag) && !["a", "p", "li", "label", "i", "b"].includes(n.tag)) return humanise(first);
  const noun = TAG_NOUN[n.tag];
  if (noun && !(noun === "text" && first)) return t(noun);
  if (first) return humanise(first);
  return noun ? t(noun) : n.tag === "div" ? t("box") : n.tag;
}

/** The first words an element says: its own text, or else the first text found inside it. */
export function snippetText(n: ElNode, max = 28): string {
  const own = (e: ElNode) => (plainText(e) ?? e.children.map((c) => (c.kind === "text" ? c.value : " ")).join("")).replace(/\s+/g, " ").trim();
  const first = (e: ElNode, depth: number): string => {
    const said = own(e);
    if (said || depth > 4 || e.opaque != null) return said;
    for (const c of e.children) {
      const inner = c.kind === "el" ? first(c, depth + 1) : "";
      if (inner) return inner;
    }
    return "";
  };
  const flat = first(n, 0);
  return flat.length > max ? `${flat.slice(0, max - 1).trimEnd()}…` : flat;
}

/** The layer's name as the list shows it: `Button · Pay now`. */
export function layerName(n: ElNode): string {
  const base = baseName(n);
  const said = n.tag === "img" ? (attrOf(n, "alt") ?? "") : n.tag === "input" ? (attrOf(n, "placeholder") ?? attrOf(n, "value") ?? "") : snippetText(n);
  return said && !attrOf(n, NAME_ATTR) && said.toLowerCase() !== base.toLowerCase() ? `${base} · ${said}` : base;
}

const ident = (s: string) => /^-?[A-Za-z_][\w-]*$/.test(s);

function segment(doc: Doc, n: ElNode): string {
  const cls = classesOf(n).filter(ident).slice(0, 2);
  const seg = n.tag + cls.map((c) => `.${c}`).join("");
  const parent = parentOf(doc, n.id);
  if (!parent) return seg;
  const sameTag = elements(parent).filter((s) => s.tag === n.tag);
  if (sameTag.length < 2) return seg;
  return `${seg}:nth-of-type(${sameTag.indexOf(n) + 1})`;
}

/** A CSS selector that finds exactly this element in the saved file. */
export function selectorOf(doc: Doc, id: number): string {
  const out: string[] = [];
  for (let n = el(doc, id); n && n.tag !== "html"; n = parentOf(doc, n.id) ?? undefined) {
    if (n.tag === "body") {
      out.unshift("body");
      break;
    }
    const own = attrOf(n, "id");
    if (own && ident(own)) {
      out.unshift(`#${own}`);
      break;
    }
    out.unshift(segment(doc, n));
  }
  return out.join(" > ");
}

export function snippet(n: ElNode, max = 240): string {
  const flat = serialiseNode(n).replace(/\s+/g, " ").trim();
  return flat.length > max ? `${flat.slice(0, max - 1)}…` : flat;
}

const quoted = (n: ElNode) => {
  const said = snippetText(n, 24);
  const base = baseName(n);
  return said && said.toLowerCase() !== base.toLowerCase() ? `${base} “${said}”` : base;
};

/** A value the way the list shows it: `var(--space-5, 24px)` reads as `24px (space-5)`. */
export function shown(value: string): string {
  const v = /^var\(\s*(--[\w-]+)\s*(?:,\s*(.+))?\)$/.exec(value.trim());
  if (!v) return value.trim() || tr(text)("none");
  return v[2] ? `${v[2].trim()} (${tokenLabel(v[1]!)})` : tokenLabel(v[1]!);
}

const valueOf = (decl: string) => decl.slice(decl.indexOf(":") + 1).trim();

export const propLabel = (prop: string) => (prop in props.en ? tr(props)(prop) : prop);

const PAIRS: Record<string, "sidePadding" | "endPadding" | "sideMargin" | "endMargin"> = {
  "padding-left, padding-right": "sidePadding",
  "padding-top, padding-bottom": "endPadding",
  "margin-left, margin-right": "sideMargin",
  "margin-top, margin-bottom": "endMargin",
};

/** One style change in words. `prop` may name several properties that changed together from the same value to the same value. */
export function styleEdit(doc: Doc, id: number, prop: string, before: string, after: string | null, token?: string): EditRecord | null {
  const n = el(doc, id);
  if (!n) return null;
  const name = quoted(n);
  const label = PAIRS[prop] ? tr(text)(PAIRS[prop]) : propLabel(prop);
  const say = (b: string, a: string) => tr(text)("style", { name, prop: label, before: shown(valueOf(b)), after: shown(valueOf(a)) });
  const b = `${prop}: ${before || tr(text)("none")}`;
  const a = `${prop}: ${after ?? tr(text)("none")}`;
  return { key: `${id}:style:${prop}`, target: id, summary: say(b, a), say, selector: selectorOf(doc, id), before: b, after: a, token };
}

/** Style edits for a patch, with properties that changed alike folded into one. */
export function styleEdits(doc: Doc, id: number, before: Record<string, string>, patch: Record<string, string | null>, token?: string): EditRecord[] {
  const groups = new Map<string, string[]>();
  for (const [prop, value] of Object.entries(patch)) {
    const key = `${before[prop] ?? ""}\u0000${value ?? ""}`;
    groups.set(key, [...(groups.get(key) ?? []), prop]);
  }
  const out: EditRecord[] = [];
  for (const props of groups.values()) {
    const joined = props.join(", ");
    const list = PAIRS[joined] ? [joined] : props;
    for (const p of list) {
      const edit = styleEdit(doc, id, p, before[props[0]!] ?? "", patch[props[0]!] ?? null, token);
      if (edit) out.push(edit);
    }
  }
  return out;
}

export function textEdit(doc: Doc, id: number, before: string, after: string): EditRecord | null {
  const n = el(doc, id);
  if (!n) return null;
  const base = baseName(n);
  const clip = (s: string) => (s.length > 60 ? `${s.slice(0, 59)}…` : s).replace(/\s+/g, " ");
  const say = (b: string, a: string) => tr(text)("textEdit", { name: base, before: clip(b), after: clip(a) });
  return { key: `${id}:text`, target: id, summary: say(before, after), say, selector: selectorOf(doc, id), before, after };
}

/** Where an element sits among its siblings, in words an agent can act on. */
export function positionOf(doc: Doc, id: number): string {
  const parent = parentOf(doc, id);
  const n = el(doc, id);
  if (!parent || !n) return "";
  const list = elements(parent);
  return tr(text)("position", { i: list.indexOf(n) + 1, n: list.length, parent: selectorOf(doc, parent.id) });
}

export function moveEdit(before: Doc, after: Doc, id: number): EditRecord | null {
  const n = el(after, id);
  const parent = parentOf(after, id);
  if (!n || !parent) return null;
  const t = tr(text);
  const name = quoted(n);
  const siblings = elements(parent);
  const next = siblings[siblings.indexOf(n) + 1];
  const moved = parentOf(before, id)?.id !== parent.id;
  const summary = moved && !next ? t("moveInto", { name, parent: baseName(parent) }) : next ? t("moveBefore", { name, other: quoted(next) }) : t("moveEnd", { name, parent: baseName(parent) });
  return { key: `${id}:move`, target: id, summary, selector: selectorOf(after, id), before: positionOf(before, id), after: positionOf(after, id) };
}

export function deleteEdit(doc: Doc, id: number): EditRecord | null {
  const n = el(doc, id);
  if (!n) return null;
  return { key: `${id}:delete`, target: id, removes: true, summary: tr(text)("deleted", { name: quoted(n) }), selector: selectorOf(doc, id), before: snippet(n), after: "" };
}

export function createEdit(doc: Doc, id: number, how: "duplicated" | "pasted"): EditRecord | null {
  const n = el(doc, id);
  const parent = parentOf(doc, id);
  if (!n || !parent) return null;
  const t = tr(text);
  const summary = how === "duplicated" ? t("duplicated", { name: quoted(n) }) : t("pasted", { name: quoted(n), parent: baseName(parent) });
  return { key: `${id}:create`, target: id, created: true, summary, selector: selectorOf(doc, id), before: "", after: `${snippet(n)} (${positionOf(doc, id)})` };
}

export function groupEdit(doc: Doc, id: number, count: number): EditRecord | null {
  const n = el(doc, id);
  if (!n) return null;
  return { key: `${id}:create`, target: id, created: true, summary: tr(text)("grouped", { n: count }), selector: selectorOf(doc, id), before: "", after: `<${n.tag}> ${elements(n).map((c) => selectorOf(doc, c.id).split(" > ").pop()).join(", ")}` };
}

export function ungroupEdit(doc: Doc, id: number): EditRecord | null {
  const n = el(doc, id);
  if (!n) return null;
  return { key: `${id}:delete`, target: id, removes: true, summary: tr(text)("ungrouped", { name: quoted(n) }), selector: selectorOf(doc, id), before: snippet(n, 120), after: elements(n).map((c) => c.tag).join(", ") };
}

export function visibilityEdit(doc: Doc, id: number, hidden: boolean): EditRecord | null {
  const n = el(doc, id);
  if (!n) return null;
  const t = tr(text);
  const say = (_: string, a: string) => (a.endsWith("none") ? t("hid", { name: quoted(n) }) : t("showed", { name: quoted(n) }));
  const b = `display: ${hidden ? "shown" : "none"}`;
  const a = `display: ${hidden ? "none" : "shown"}`;
  return { key: `${id}:style:display`, target: id, summary: say(b, a), say, selector: selectorOf(doc, id), before: b, after: a };
}

/** `original` says the restored version is the one the hand edits started from, so nothing is left to hand over. */
export function restoreEdit(doc: Doc, version: number, from: string, to: string, original: boolean): EditRecord {
  const body = bodyOf(doc);
  return { key: `restore:${body?.id ?? 0}`, target: body?.id ?? 0, resets: true, quiet: original, summary: tr(text)("restored", { n: version }), selector: "body", before: from, after: to };
}

export const copyName = (name: string) => tr(text)("copy", { name });

export function isLocked(doc: Doc, id: number): boolean {
  for (let n = el(doc, id); n; n = parentOf(doc, n.id) ?? undefined) if (attrOf(n, LOCK_ATTR) != null) return true;
  return false;
}

export const isRoot = (doc: Doc, id: number) => place(doc, id)?.node === bodyOf(doc);
