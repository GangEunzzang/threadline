import { openUrl } from "@tauri-apps/plugin-opener";
import { Lexer, type Token, type Tokens } from "marked";
import { Icon } from "@threadline/ui";
import { Fragment, memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { flushSync } from "react-dom";
import { useMermaid } from "../../shared/mermaid";
import { useT, type Dict } from "../../shared/i18n";
import { useDocImage } from "./api";
import { highlightCode, type CodePart } from "../../shared/highlight";
import { ScrollX } from "../../shared/ui";
import { Endpoints } from "./Endpoints";
import { findHeading, headingText, resolveLink, uniqueSlugger, type DiffBlock } from "./model";
import { Fields } from "./Fields";
import { fieldsOf, routesOf } from "./tableLayout";
import styles from "./DocMarkdown.module.css";

const text: Dict<"added" | "removed" | "notDoc" | "outside" | "noImage" | "copy" | "copied" | "drawing" | "diagram" | "note" | "tip" | "important" | "warning" | "caution" | "moreRows" | "rowsShown" | "bigDiagram" | "draw" | "allLines" | "fewerLines" | "table" | "code"> = {
  en: {
    bigDiagram: "A large diagram", allLines: "Show all {n} lines", fewerLines: "Show fewer lines", table: "Table", code: "Code", draw: "Draw it", moreRows: "Show {n} more rows", rowsShown: "{shown} of {total} rows",
    added: "Added", removed: "Removed", notDoc: "Only Markdown docs open here", outside: "This link points outside the repository", noImage: "Image not found: {path}", copy: "Copy", copied: "Copied", drawing: "Drawing…", diagram: "Diagram",
    note: "Note", tip: "Tip", important: "Important", warning: "Warning", caution: "Caution",
  },
  ko: {
    bigDiagram: "큰 다이어그램", allLines: "{n}줄 모두 보기", fewerLines: "접기", table: "표", code: "코드", draw: "그리기", moreRows: "{n}행 더 보기", rowsShown: "{total}행 중 {shown}행",
    added: "추가", removed: "삭제", notDoc: "여기서는 마크다운 문서만 열려요", outside: "저장소 밖을 가리키는 링크예요", noImage: "이미지를 찾지 못했어요: {path}", copy: "복사", copied: "복사함", drawing: "그리는 중…", diagram: "다이어그램",
    note: "참고", tip: "팁", important: "중요", warning: "경고", caution: "주의",
  },
};

const METHOD = /^(GET|POST|PUT|PATCH|DELETE|HEAD|OPTIONS|ANY)\s+(\S.*)$/;
const METHODS = new Set(["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS", "ANY"]);

function MethodChip({ method }: { method: string }) {
  return <span className={`${styles.method} ${styles[`method_${method.toLowerCase()}`] ?? ""}`}>{method}</span>;
}

const FOLD_FROM = 32;

/** Code with its language and a copy button above it. A long one shows its first lines until asked for the rest. */
export function CodeBlock({ code, lang, label = lang?.split(/\s/)[0] }: { code: string; lang?: string; label?: string }) {
  const t = useT(text);
  const [copied, setCopied] = useState(false);
  const lines = useMemo(() => code.replace(/\n+$/, "").split("\n").length, [code]);
  const [open, setOpen] = useState(false);
  const long = lines > FOLD_FROM;
  return (
    <div className={styles.codeBlock} data-labelled={label ? true : undefined} data-folded={long ? !open : undefined}>
      {label && <span className={styles.lang}>{label}</span>}
      <ScrollX className={styles.codeScroll} fade="none" label={label ? `${t("code")} · ${label}` : t("code")}>
        <pre className={styles.pre}>
          <Code text={code} lang={lang} />
        </pre>
      </ScrollX>
      {long && (
        <button type="button" className={styles.unfold} data-unfold aria-expanded={open} onClick={() => setOpen(!open)}>
          {open ? t("fewerLines") : t("allLines", { n: lines.toLocaleString() })}
        </button>
      )}
      <button
        className={styles.copy}
        aria-label={copied ? t("copied") : t("copy")}
        title={copied ? t("copied") : t("copy")}
        onClick={() =>
          void navigator.clipboard.writeText(code).then(() => {
            setCopied(true);
            window.setTimeout(() => setCopied(false), 1500);
          })
        }
      >
        <Icon name={copied ? "check" : "copy"} size={12} />
      </button>
    </div>
  );
}

const DRAW_ASKED_FROM = 1_800;

function Drawn({ source }: { source: string }) {
  const t = useT(text);
  const drawn = useMermaid(source);
  if (drawn && "error" in drawn) return <CodeBlock code={source} lang="mermaid" />;
  if (!drawn) return <p className={styles.drawing}>{t("drawing")}</p>;
  return <div className={styles.diagram} role="img" aria-label={t("diagram")} dangerouslySetInnerHTML={{ __html: drawn.svg }} />;
}

/** A Mermaid block as a picture. A big one takes a moment to lay out, so it is drawn when asked for. */
export function Diagram({ source }: { source: string }) {
  const t = useT(text);
  const [asked, setAsked] = useState(false);
  if (source.length < DRAW_ASKED_FROM || asked) return <Drawn source={source} />;
  return (
    <div className={styles.diagramAsk}>
      <Icon name="stack" size={14} />
      <span className={styles.diagramAskText}>{t("bigDiagram")}</span>
      <button type="button" className={styles.tableMoreButton} onClick={() => setAsked(true)}>
        {t("draw")}
      </button>
    </div>
  );
}

const plainText = (tokens: Token[]): string => tokens.map((t) => ("tokens" in t && t.tokens ? plainText(t.tokens) : "text" in t ? String(t.text) : "")).join("");

export type DocContext = {
  repo: string;
  path: string;
  openDoc: (path: string, anchor: string | null) => void;
  scrollTo: (id: string) => void;
  /** Reads images and opens other files from somewhere other than the repository's docs, e.g. a feature folder. */
  files?: { image: (path: string) => Promise<string>; open: (path: string) => void };
  /** Shows a file of the repository that isn't a doc, at a line. */
  openFile?: (path: string, line: number) => void;
};

const ENTITIES: Record<string, string> = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: " ", "#39": "'" };

export function decodeEntities(s: string): string {
  return s.replace(/&(#x[0-9a-f]+|#\d+|[a-z]+\d*);/gi, (m, name: string) => {
    if (name.startsWith("#x") || name.startsWith("#X")) return String.fromCodePoint(parseInt(name.slice(2), 16));
    if (name.startsWith("#") && name !== "#39") return String.fromCodePoint(parseInt(name.slice(1), 10));
    return ENTITIES[name.toLowerCase()] ?? m;
  });
}

const tagText = (html: string) => decodeEntities(html.replace(/<[^>]*>/g, "")).trim();
const imgSources = (html: string) => [...html.matchAll(/<img\b[^>]*?\bsrc\s*=\s*["']([^"']+)["'][^>]*>/gi)].map((m) => ({ src: m[1] ?? "", alt: /\balt\s*=\s*["']([^"']*)["']/i.exec(m[0])?.[1] ?? "" }));

function Image({ ctx, href, alt }: { ctx: DocContext; href: string; alt: string }) {
  const t = useT(text);
  const target = resolveLink(ctx.path, href);
  const local = target.kind === "file" || target.kind === "doc" ? target.path : null;
  const data = useDocImage(ctx.repo, local, ctx.files?.image);
  if (target.kind === "external") return <img className={styles.img} src={target.url} alt={alt} />;
  if (!local) return null;
  if (data.isError) return <span className={styles.missing}>{t("noImage", { path: local })}</span>;
  if (!data.data) return <span className={styles.imgLoading} aria-busy="true" />;
  return <img className={styles.img} src={data.data} alt={alt} />;
}

function Link({ ctx, href, title, label, children }: { ctx: DocContext; href: string; title?: string | null; /** The whole name, when `children` shows it cut in two. */ label?: string; children: ReactNode }) {
  const t = useT(text);
  const target = resolveLink(ctx.path, href);
  if (target.kind === "file" && ctx.files) {
    const open = ctx.files.open;
    return (
      <a className={styles.link} aria-label={label} href={href} title={title ?? target.path} onClick={(e) => (e.preventDefault(), open(target.path))}>
        {children}
      </a>
    );
  }
  if (target.kind === "file" && ctx.openFile) {
    const peek = ctx.openFile;
    return (
      <a className={styles.link} aria-label={label} href={href} title={title ?? target.path} onClick={(e) => (e.preventDefault(), peek(target.path, target.line))}>
        {children}
      </a>
    );
  }
  if (target.kind === "file" || target.kind === "outside") {
    return (
      <span className={styles.deadLink} title={target.kind === "file" ? t("notDoc") : t("outside")}>
        {children}
      </span>
    );
  }
  const go = (e: React.MouseEvent) => {
    e.preventDefault();
    if (target.kind === "external") void openUrl(target.url);
    else if (target.kind === "anchor") ctx.scrollTo(target.id);
    else ctx.openDoc(target.path, target.anchor);
  };
  return (
    <a className={styles.link} aria-label={label} href={href} title={title ?? (target.kind === "external" ? target.url : undefined)} onClick={go}>
      {children}
    </a>
  );
}

const scopeClass = (scope: string | null) =>
  scope
    ?.split(" ")
    .map((s) => styles[`hl_${s.replace(/[^a-z_]/gi, "_")}`])
    .filter(Boolean)
    .join(" ") || undefined;

function Parts({ parts }: { parts: CodePart[] }) {
  return (
    <>
      {parts.map((p, i) =>
        p.parts ? (
          <span key={i} className={scopeClass(p.scope)}>
            <Parts parts={p.parts} />
          </span>
        ) : (
          <Fragment key={i}>{p.text}</Fragment>
        ),
      )}
    </>
  );
}

function Code({ text, lang }: { text: string; lang?: string }) {
  const parts = useMemo(() => highlightCode(text, lang), [text, lang]);
  return <code>{parts ? <Parts parts={parts} /> : text}</code>;
}

/** A long name with places it may break when its table has no room: after `_`, `.`, `/` and a space and between the words of a CamelCase name, never inside a word. */
function Name({ children }: { children: string }) {
  const parts = children.split(/(?<=[_./])(?=\w)|(?<=\s)|(?<=[a-z])(?=[A-Z][a-z])/);
  return parts.map((p, i) => (
    <Fragment key={i}>
      {i > 0 && <wbr />}
      <span className={styles.part}>{p}</span>
    </Fragment>
  ));
}

function Inline({ tokens, ctx }: { tokens: Token[]; ctx: DocContext }) {
  return (
    <>
      {tokens.map((tok, i) => {
        switch (tok.type) {
          case "text":
            return "tokens" in tok && tok.tokens ? <Inline key={i} tokens={tok.tokens} ctx={ctx} /> : <Fragment key={i}>{decodeEntities(tok.text)}</Fragment>;
          case "escape":
            return <Fragment key={i}>{tok.text}</Fragment>;
          case "strong":
            return <strong key={i}><Inline tokens={(tok as Tokens.Strong).tokens} ctx={ctx} /></strong>;
          case "em":
            return <em key={i}><Inline tokens={(tok as Tokens.Em).tokens} ctx={ctx} /></em>;
          case "del":
            return <del key={i}><Inline tokens={(tok as Tokens.Del).tokens} ctx={ctx} /></del>;
          case "codespan": {
            const route = METHOD.exec(decodeEntities(tok.text));
            if (!route) return tok.text.length > 16 ? <code key={i} className={styles.parts}><Name>{decodeEntities(tok.text)}</Name></code> : <code key={i}>{decodeEntities(tok.text)}</code>;
            return (
              <span key={i} className={styles.routeCode}>
                <MethodChip method={route[1] ?? ""} />
                <code>{route[2]}</code>
              </span>
            );
          }
          case "br":
            return <br key={i} />;
          case "link": {
            const l = tok as Tokens.Link;
            return (
              <Link key={i} ctx={ctx} href={l.href} title={l.title}>
                <Inline tokens={l.tokens} ctx={ctx} />
              </Link>
            );
          }
          case "image": {
            const im = tok as Tokens.Image;
            return <Image key={i} ctx={ctx} href={im.href} alt={im.text} />;
          }
          case "html":
            if (/^<br\s*\/?>$/i.test(tok.text.trim())) return <br key={i} />;
            return imgSources(tok.text).map((s, j) => <Image key={`${i}-${j}`} ctx={ctx} href={s.src} alt={s.alt} />);
          case "checkbox":
            return <input key={i} type="checkbox" checked={(tok as Tokens.Checkbox).checked} readOnly disabled className={styles.check} />;
          default:
            return "text" in tok && typeof tok.text === "string" ? <Fragment key={i}>{decodeEntities(tok.text)}</Fragment> : null;
        }
      })}
    </>
  );
}

const collapse = (s: string) => s.split(/\s+/).filter(Boolean).join(" ");

/** A block that opens and closes on its first line, the way a Notion toggle does. */
export function Toggle({ summary, children, open: initially = false }: { summary: ReactNode; children: ReactNode; open?: boolean }) {
  const [open, setOpen] = useState(initially);
  return (
    <div className={styles.toggle} data-open={open}>
      <button className={styles.toggleHead} aria-expanded={open} onClick={() => setOpen(!open)}>
        <span className={styles.toggleMark} aria-hidden>
          <Icon name="chev" size={12} />
        </span>
        <span className={styles.toggleSummary}>{summary}</span>
      </button>
      {open && <div className={styles.toggleBody}>{children}</div>}
    </div>
  );
}

export function Callout({ icon, tone, children }: { icon: ReactNode; tone?: string; children: ReactNode }) {
  return (
    <div className={`${styles.calloutBox} ${tone ? (styles[`fill_${tone}`] ?? "") : ""}`} role="note">
      <span className={styles.calloutMark} aria-hidden>
        {icon}
      </span>
      <div className={styles.calloutBody}>{children}</div>
    </div>
  );
}

const ALERTS: Record<string, { icon: string; tone: string }> = { note: { icon: "ℹ️", tone: "blue" }, tip: { icon: "💡", tone: "green" }, important: { icon: "❗", tone: "purple" }, warning: { icon: "⚠️", tone: "yellow" }, caution: { icon: "🚨", tone: "red" } };
const EMOJI = /^(\p{Extended_Pictographic}(?:\uFE0F|\u200D\p{Extended_Pictographic})*)\s+/u;

/** A quote that opens with `[!NOTE]` or an emoji reads as a callout: its icon, its tone and what is left of the quote. */
function calloutOf(quote: Tokens.Blockquote): { icon: string; tone?: string; label?: keyof typeof ALERTS; source: string } | null {
  const inner = quote.raw.split("\n").map((l) => l.replace(/^\s*>\s?/, ""));
  const alert = /^\[!(\w+)\]\s*$/.exec(inner[0] ?? "");
  const kind = alert?.[1]?.toLowerCase();
  if (kind && ALERTS[kind]) return { ...ALERTS[kind], label: kind, source: inner.slice(1).join("\n") };
  const emoji = EMOJI.exec(inner[0] ?? "");
  if (emoji) return { icon: emoji[1] ?? "", source: [(inner[0] ?? "").slice(emoji[0].length), ...inner.slice(1)].join("\n") };
  return null;
}

const TASK = /^\s*(?:>\s*)*(?:[-*+]|\d+[.)])\s+\[[ xX]\]\s/;

/** How many to-do boxes a piece of Markdown holds, counted the way `toggleTask` finds them. */
export function countTasks(raw: string): number {
  let fence: string | null = null;
  let n = 0;
  for (const line of raw.split("\n")) {
    const mark = /^\s*(?:>\s*)*(```+|~~~+)/.exec(line)?.[1];
    if (mark && (!fence || mark.startsWith(fence))) {
      fence = fence ? null : mark.slice(0, 3);
      continue;
    }
    if (!fence && TASK.test(line)) n++;
  }
  return n;
}

/** Lets the reader's to-do boxes be ticked: `base` is how many boxes come before these blocks in the doc. */
type Tasks = { base: number; toggle: (n: number) => void };

type Group = { kind: "token"; tok: Token } | { kind: "toggle"; summary: string; open: boolean; inner: Token[] };

/** `<details>` and what it holds, down to its `</details>`, as one toggle; everything else as it came. */
function grouped(tokens: Token[]): Group[] {
  const out: Group[] = [];
  for (let i = 0; i < tokens.length; i++) {
    const tok = tokens[i];
    if (!tok) continue;
    const opens = tok.type === "html" && /^\s*<details[\s>]/i.test(tok.raw);
    if (!opens) {
      out.push({ kind: "token", tok });
      continue;
    }
    let depth = 0;
    let end = i;
    for (let k = i; k < tokens.length; k++) {
      const raw = tokens[k]?.raw ?? "";
      if (tokens[k]?.type === "html") depth += (raw.match(/<details[\s>]/gi)?.length ?? 0) - (raw.match(/<\/details>/gi)?.length ?? 0);
      end = k;
      if (depth <= 0) break;
    }
    const first = tok.raw.replace(/^\s*<details([^>]*)>/i, "");
    const summary = /<summary>([\s\S]*?)<\/summary>/i.exec(first);
    const rest = (summary ? first.replace(summary[0], "") : first).replace(/<\/details>\s*$/i, "");
    const tail = end > i ? (tokens[end]?.raw ?? "").replace(/<\/details>\s*$/i, "") : "";
    const inner = [...(Lexer.lex(rest.trim()) as Token[]), ...tokens.slice(i + 1, Math.max(i + 1, end)), ...(tail.trim() ? (Lexer.lex(tail.trim()) as Token[]) : [])];
    out.push({ kind: "toggle", summary: summary ? tagText(summary[1] ?? "") : "", open: /^\s*<details[^>]*\bopen\b/i.test(tok.raw), inner });
    i = end;
  }
  return out;
}

const sum = (list: { raw: string }[]) => list.reduce((n, x) => n + countTasks(x.raw), 0);

/** How many to-do boxes come before each group, starting from `base`. */
function taskStarts(groups: Group[], base: number): number[] {
  const out: number[] = [];
  let n = base;
  for (const g of groups) {
    out.push(n);
    n += g.kind === "toggle" ? sum(g.inner) : countTasks(g.tok.raw);
  }
  return out;
}

const ROWS_FIRST = 60;
const ROWS_STEP = 300;

const HANGUL = /[\u1100-\u11ff\u3040-\u30ff\u3130-\u318f\u3400-\u9fff\uac00-\ud7af\uff00-\uffef]/g;
/** About how wide a line of text is, in ems: a Korean, Japanese or Chinese letter is nearly twice as wide as a Latin one. */
const emsOf = (s: string) => s.length * 0.55 + (s.match(HANGUL)?.length ?? 0) * 0.35;
/** A cell of names in code: `BRANCH_READ_ENABLED`, `app/orders.py`, `cursor_pk · upper_pk`. */
const names = (s: string) => s.split(/[\s·,]+/).every((w) => /^[\w@./:()<>-]*[_./@:][\w@./:()<>-]*$|^[A-Z][a-z]\w*[A-Z]\w*$|^$/.test(w));
/** The longest names that stay on one line, by how many columns the table has; a more crowded one lets them break. */
const WHOLE_NAME = [0, 38, 38, 26];

export type ColumnFit = "tight" | "name" | "narrow" | "medium" | "roomy";
/** How each column of a table takes its room: short values and, with few columns, names stay on one line; a text column is never so narrow that its longest cell needs more than about four lines. */
export function columnFit(rows: string[][]): ColumnFit[] {
  const n = rows.reduce((max, r) => Math.max(max, r.length), 0);
  return Array.from({ length: n }, (_, c) => {
    const cells = rows.map((r) => r[c] ?? "");
    const widest = cells.reduce((max, s) => Math.max(max, emsOf(s)), 0);
    if (widest <= 9) return "tight";
    if (cells.every((s) => emsOf(s) <= 9 || names(s))) return cells.every((s) => s.length <= (WHOLE_NAME[n] ?? 0)) ? "tight" : "name";
    // More than four columns scroll whatever the widths are, so long text there gets short rows rather than a narrow column.
    if (n > 4) return widest <= 16 ? "narrow" : "roomy";
    return widest <= 28 ? "narrow" : widest <= 40 || n <= 3 ? "medium" : "roomy";
  });
}
export const fitClass = (fit: ColumnFit | undefined) => (fit ? (styles[`col_${fit}`] ?? "") : "");

/** A table shows its first rows; a long one is never mounted whole until asked for. */
function Table({ table, ctx, rows }: { table: Tokens.Table; ctx: DocContext; rows?: number }) {
  const t = useT(text);
  const [asked, setShown] = useState(ROWS_FIRST);
  const shown = rows ?? asked;
  const align = (a: string | null) => (a === "center" ? styles.center : a === "right" ? styles.right : undefined);
  const rest = table.rows.length - shown;
  const fit = useMemo(() => columnFit([table.header, ...table.rows.slice(0, ROWS_FIRST)].map((r) => r.map((c) => plainText(c.tokens).trim()))), [table]);
  const cls = (j: number, a: string | null) => `${fitClass(fit[j])} ${align(a) ?? ""}`;
  return (
    <ScrollX className={styles.tableWrap} label={t("table")}>
      <table>
        <thead>
          <tr>
            {table.header.map((c, j) => (
              <th key={j} className={cls(j, c.align)}>
                <Inline tokens={c.tokens} ctx={ctx} />
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {table.rows.slice(0, shown).map((row, r) => (
            <tr key={r}>
              {row.map((c, j) => {
                const cellText = plainText(c.tokens).trim();
                return (
                  <td key={j} className={cls(j, c.align)}>
                    {METHODS.has(cellText) ? <MethodChip method={cellText} /> : <Inline tokens={c.tokens} ctx={ctx} />}
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
      {rest > 0 && (
        <div className={styles.tableMore}>
          <span>{t("rowsShown", { shown: shown.toLocaleString(), total: table.rows.length.toLocaleString() })}</span>
          <button type="button" className={styles.tableMoreButton} onClick={() => setShown(shown + ROWS_STEP)}>
            {t("moreRows", { n: Math.min(ROWS_STEP, rest).toLocaleString() })}
          </button>
        </div>
      )}
    </ScrollX>
  );
}

/** A table that lists endpoints reads as a list of them; any other table is a table. */
function TableOrEndpoints({ table, ctx, rows }: { table: Tokens.Table; ctx: DocContext; rows?: number }) {
  const routes = useMemo(() => routesOf(table), [table]);
  const fields = useMemo(() => (routes ? null : fieldsOf(table)), [table, routes]);
  if (fields) return <Fields fields={fields} rows={rows} label={table.header.map((c) => plainText(c.tokens)).join(", ")} inline={(tokens) => <Inline tokens={tokens} ctx={ctx} />} />;
  if (!routes) return <Table table={table} ctx={ctx} rows={rows} />;
  return <Endpoints routes={routes} rows={rows} label={table.header.map((c) => plainText(c.tokens)).join(", ")} inline={(tokens) => <Inline tokens={tokens} ctx={ctx} />} link={(href, title, children) => <Link ctx={ctx} href={href} title={title} label={title ?? undefined}>{children}</Link>} />;
}

function Blocks({ tokens, ctx, ids, marks, tasks, rows }: { tokens: Token[]; ctx: DocContext; ids: Map<Token, string>; marks?: (raw: string) => ReactNode; tasks?: Tasks; rows?: number }) {
  const t = useT(text);
  const groups = useMemo(() => grouped(tokens), [tokens]);
  const base = tasks?.base;
  const starts = useMemo(() => (base === undefined ? [] : taskStarts(groups, base)), [groups, base]);
  return (
    <>
      {groups.map((g, i) => {
        const before = starts[i] ?? 0;
        const here = tasks && { base: before, toggle: tasks.toggle };
        if (g.kind === "toggle") {
          return (
            <Toggle key={i} summary={g.summary} open={g.open}>
              <Blocks tokens={g.inner} ctx={ctx} ids={ids} tasks={here} />
            </Toggle>
          );
        }
        const tok = g.tok;
        const mark = marks && tok.type !== "space" && tok.type !== "def" ? marks(collapse(tok.raw)) : null;
        if (mark) {
          return (
            <div key={i} className={styles.marked}>
              <Blocks tokens={[tok]} ctx={ctx} ids={ids} tasks={here} />
              {mark}
            </div>
          );
        }
        switch (tok.type) {
          case "space":
          case "def":
            return null;
          case "heading": {
            const h = tok as Tokens.Heading;
            const Tag = `h${Math.min(Math.max(h.depth, 1), 6)}` as "h1";
            const route = h.depth >= 2 ? METHOD.exec(h.text.trim()) : null;
            return (
              <Tag key={i} id={ids.get(tok)} className={route ? styles.endpoint : undefined}>
                {route ? (
                  <>
                    <MethodChip method={route[1] ?? ""} />{" "}
                    <span className={styles.route}>{route[2]}</span>
                  </>
                ) : (
                  <Inline tokens={h.tokens} ctx={ctx} />
                )}
              </Tag>
            );
          }
          case "paragraph": {
            const inside = (tok as Tokens.Paragraph).tokens;
            return <p key={i} data-figure={(inside.length === 1 && inside[0]?.type === "image") || undefined}><Inline tokens={inside} ctx={ctx} /></p>;
          }
          case "text":
            return <p key={i}>{"tokens" in tok && tok.tokens ? <Inline tokens={tok.tokens} ctx={ctx} /> : decodeEntities(tok.text)}</p>;
          case "code": {
            const c = tok as Tokens.Code;
            return c.lang === "mermaid" ? <Diagram key={i} source={c.text} /> : <CodeBlock key={i} code={c.text} lang={c.lang} />;
          }
          case "hr":
            return <hr key={i} />;
          case "checkbox":
            return <Inline key={i} tokens={[tok]} ctx={ctx} />;
          case "blockquote": {
            const callout = calloutOf(tok as Tokens.Blockquote);
            if (callout) {
              return (
                <Callout key={i} icon={callout.icon} tone={callout.tone}>
                  {callout.label && <p className={styles.calloutLabel}>{t(callout.label as "note")}</p>}
                  <Blocks tokens={Lexer.lex(callout.source) as Token[]} ctx={ctx} ids={ids} tasks={here} />
                </Callout>
              );
            }
            return (
              <blockquote key={i}>
                <Blocks tokens={(tok as Tokens.Blockquote).tokens} ctx={ctx} ids={ids} tasks={here} />
              </blockquote>
            );
          }
          case "list": {
            const l = tok as Tokens.List;
            const List = l.ordered ? "ol" : "ul";
            return (
              <List key={i} start={l.ordered && typeof l.start === "number" && l.start !== 1 ? l.start : undefined} className={l.items.some((it) => it.task) ? styles.tasks : undefined}>
                {l.items.map((it, j) => {
                  // The item's own box is the first one in its text; boxes of nested lists follow it.
                  const own = before + sum(l.items.slice(0, j));
                  const inner = here && { base: own + (it.task ? 1 : 0), toggle: here.toggle };
                  const box = (k: number, x: Token) =>
                    here ? (
                      <input key={k} type="checkbox" checked={(x as Tokens.Checkbox).checked} className={`${styles.check} ${styles.checkLive}`} onChange={() => here.toggle(own)} />
                    ) : (
                      <Inline key={k} tokens={[x]} ctx={ctx} />
                    );
                  // Only nested blocks hold further boxes; the item's own line was counted above.
                  const nested = (k: number) => (inner?.base ?? 0) + sum(it.tokens.slice(0, k).filter((x) => x.type !== "checkbox" && x.type !== "text"));
                  return (
                    <li key={j} data-checked={it.task ? !!it.checked : undefined}>
                      {it.tokens.map((x, k) => {
                        if (x.type === "checkbox") return box(k, x);
                        if (!l.loose && x.type === "text") return <Inline key={k} tokens={[x]} ctx={ctx} />;
                        return <Blocks key={k} tokens={[x]} ctx={ctx} ids={ids} tasks={inner && { base: nested(k), toggle: inner.toggle }} />;
                      })}
                    </li>
                  );
                })}
              </List>
            );
          }
          case "table":
            return <TableOrEndpoints key={i} table={tok as Tokens.Table} ctx={ctx} rows={rows} />;
          case "html": {
            const images = imgSources(tok.text);
            const words = tagText(tok.text);
            if (images.length === 0 && !words) return null;
            return (
              <p key={i}>
                {images.map((s, j) => (
                  <Image key={j} ctx={ctx} href={s.src} alt={s.alt} />
                ))}
                {words}
              </p>
            );
          }
          default:
            return null;
        }
      })}
    </>
  );
}

function headingIds(parts: { kind: DiffBlock["kind"]; tokens: Token[] }[]): Map<Token, string> {
  const ids = new Map<Token, string>();
  const slug = uniqueSlugger();
  const walk = (tokens: Token[]) => {
    for (const tok of tokens) {
      if (tok.type === "heading") ids.set(tok, slug(tok as Tokens.Heading));
      else if (tok.type === "blockquote") walk((tok as Tokens.Blockquote).tokens);
    }
  };
  for (const p of parts) if (p.kind !== "remove") walk(p.tokens);
  return ids;
}

/** Gives what is inside the colours Notion names (gray, blue, …), mixed from the theme's tokens. */
export const tintsClass = styles.tints ?? "";

/** The classes a doc's text sits in; `page` reads like a page: a large title, roomy blocks. */
export const docClass = (variant?: "page") => (variant === "page" ? `${styles.doc} ${styles.page}` : (styles.doc ?? ""));

/** The language a text is mostly in, where it changes how lines break: Korean breaks between words, Japanese and Chinese anywhere. */
export function docLang(source: string): "ko" | "ja" | "zh" | undefined {
  const head = source.slice(0, 6_000);
  const count = (re: RegExp) => head.match(re)?.length ?? 0;
  const [hangul, kana, han] = [count(/[\uac00-\ud7af]/g), count(/[\u3040-\u30ff]/g), count(/[\u4e00-\u9fff]/g)];
  if (hangul + kana + han < 8) return undefined;
  return hangul >= kana + han ? "ko" : kana > 0 ? "ja" : "zh";
}

const CHUNKED_FROM = 20_000;
const CHUNK = 6_000;
const FIRST = 7_000;
const STEP = 16_000;
const NEED = "tl-doc-need";
const FENCE = /^\s*(?:>\s*)*(```+|~~~+)/;
const HEADING = /^(?:>\s*)*#{1,6}\s/;

const TABLE_RULE = /^\s*\|?\s*:?-{1,}:?\s*(\|\s*:?-{1,}:?\s*)*\|?\s*$/;

/** `rows` is the rest of a long table whose first rows are in `raw`: they are parsed when asked for. */
type Chunk = { raw: string; headings: string[]; /** The headings a reader sees without opening a toggle. */ outline?: DocHeading[]; tasksBefore: number; rows?: string[] };

/**
 * A long doc in pieces that each parse on their own: cut at headings, and at paragraph breaks once a piece is long,
 * never inside a code fence or a `<details>`. Heading ids are worked out up front so links land before the text is parsed.
 */
export function chunksOf(source: string): Chunk[] {
  if (source.length < CHUNKED_FROM) return [{ raw: source, headings: [], tasksBefore: 0 }];
  const slug = uniqueSlugger();
  const out: Chunk[] = [];
  let lines: string[] = [];
  let size = 0;
  let headings: string[] = [];
  let outline: DocHeading[] = [];
  let fence: string | null = null;
  let details = 0;
  let tasks = 0;
  let tasksBefore = 0;
  const flush = () => {
    if (lines.every((l) => l.trim() === "")) {
      lines = [];
      return;
    }
    out.push({ raw: lines.join("\n"), headings, outline, tasksBefore });
    tasksBefore = tasks;
    lines = [];
    headings = [];
    outline = [];
    size = 0;
  };
  const all = source.split("\n");
  for (let i = 0; i < all.length; i++) {
    const line = all[i] ?? "";
    if (!fence && details <= 0 && line.includes("|") && /^\s*\|?[^|]/.test(line) && TABLE_RULE.test(all[i + 1] ?? "") && (all[i + 1] ?? "").includes("-")) {
      let end = i + 2;
      while (end < all.length && (all[end] ?? "").trim() !== "" && (all[end] ?? "").includes("|")) end++;
      if (end - (i + 2) > ROWS_FIRST) {
        flush();
        out.push({ raw: all.slice(i, i + 2 + ROWS_FIRST).join("\n"), headings: [], tasksBefore, rows: all.slice(i + 2 + ROWS_FIRST, end) });
        i = end - 1;
        continue;
      }
    }
    const mark = FENCE.exec(line)?.[1];
    if (mark && (!fence || mark.startsWith(fence))) fence = fence ? null : mark.slice(0, 3);
    else if (!fence) {
      details += (line.match(/<details[\s>]/gi)?.length ?? 0) - (line.match(/<\/details>/gi)?.length ?? 0);
      const open = details > 0 || /<details[\s>]/i.test(line);
      if (HEADING.test(line)) {
        if (!open && line.startsWith("#")) flush();
        const tok = Lexer.lex(line.replace(/^(?:>\s*)+/, ""))[0];
        if (tok?.type === "heading") {
          const id = slug(tok as Tokens.Heading);
          headings.push(id);
          if (!open) outline.push({ id, level: (tok as Tokens.Heading).depth, text: headingText((tok as Tokens.Heading).tokens) });
        }
      } else if (!open && size > CHUNK && line.trim() === "" && /^\S/.test(all[i + 1] ?? "") && !/^\s*([-*+>|]|\d+[.)])/.test(all[i + 1] ?? "")) {
        lines.push(line);
        flush();
        continue;
      }
      if (TASK.test(line)) tasks++;
    }
    lines.push(line);
    size += line.length + 1;
  }
  flush();
  return out;
}

let lastCut: { source: string; chunks: Chunk[] } | null = null;
/** `chunksOf`, kept for the doc on screen: the page and its outline both ask for it. */
function cut(source: string): Chunk[] {
  if (lastCut?.source !== source) lastCut = { source, chunks: chunksOf(source) };
  return lastCut.chunks;
}

export type DocHeading = { id: string; level: number; text: string };
/** Every heading of a doc long enough to mount in pieces, before any of it is parsed; null for a doc that is mounted whole. */
export function longDocHeadings(source: string): DocHeading[] | null {
  return source.length < CHUNKED_FROM ? null : cut(source).flatMap((c) => c.outline ?? []);
}

function assignIds(tokens: Token[], given: string[], ids: Map<Token, string>) {
  let n = 0;
  const walk = (list: Token[]) => {
    for (const tok of list) {
      if (tok.type === "heading") ids.set(tok, given[n++] ?? slugOf(tok as Tokens.Heading));
      else if (tok.type === "blockquote") walk((tok as Tokens.Blockquote).tokens);
    }
  };
  walk(tokens);
}

const slugOf = (h: Tokens.Heading) => uniqueSlugger()(h);

const Piece = memo(function Piece({ chunk, ctx, marks, toggle }: { chunk: Chunk; ctx: DocContext; marks?: (raw: string) => ReactNode; toggle?: (n: number) => void }) {
  const t = useT(text);
  const [more, setMore] = useState(0);
  const rest = (chunk.rows?.length ?? 0) - more;
  const { tokens, ids } = useMemo(() => {
    const tokens = Lexer.lex(more > 0 && chunk.rows ? `${chunk.raw}\n${chunk.rows.slice(0, more).join("\n")}` : chunk.raw) as Token[];
    const ids = new Map<Token, string>();
    assignIds(tokens, chunk.headings, ids);
    return { tokens, ids };
  }, [chunk, more]);
  const tasks = useMemo(() => (toggle ? { base: chunk.tasksBefore, toggle } : undefined), [toggle, chunk.tasksBefore]);
  return (
    <>
      <Blocks tokens={tokens} ctx={ctx} ids={ids} marks={marks} tasks={tasks} rows={chunk.rows ? ROWS_FIRST + more : undefined} />
      {chunk.rows && rest > 0 && (
        <div className={styles.tableMore}>
          <span>{t("rowsShown", { shown: (ROWS_FIRST + more).toLocaleString(), total: (ROWS_FIRST + chunk.rows.length).toLocaleString() })}</span>
          <button type="button" className={styles.tableMoreButton} onClick={() => setMore(more + ROWS_STEP)}>
            {t("moreRows", { n: Math.min(ROWS_STEP, rest).toLocaleString() })}
          </button>
        </div>
      )}
    </>
  );
});

/** Asks the doc under `root` to mount the piece that holds a heading or some text. Long docs mount as they are scrolled. */
export function needInDoc(root: Element | null, want: { anchor?: string; text?: string }) {
  root?.querySelector("[data-doc-long]")?.dispatchEvent(new CustomEvent(NEED, { detail: want }));
}

function scroller(el: HTMLElement | null): HTMLElement | null {
  for (let p = el?.parentElement ?? null; p; p = p.parentElement) if (/(auto|scroll)/.test(getComputedStyle(p).overflowY)) return p;
  return null;
}

/** How many chunks from `at` make up `budget` characters, going forward or back. */
function span(chunks: Chunk[], at: number, budget: number, dir: 1 | -1): number {
  let used = 0;
  let i = at;
  while (i >= 0 && i < chunks.length && used < budget) {
    used += chunks[i]?.raw.length ?? 0;
    i += dir;
  }
  return i;
}

/** A long doc, mounted a few screens at a time around where the reader is. */
function LongDoc({ source, ctx, marks, toggle }: { source: string; ctx: DocContext; marks?: (raw: string) => ReactNode; toggle?: (n: number) => void }) {
  const chunks = useMemo(() => cut(source), [source]);
  const paged = typeof IntersectionObserver !== "undefined";
  const [state, setState] = useState({ chunks, from: 0, to: span(chunks, 0, FIRST, 1) });
  const win = state.chunks === chunks ? state : { chunks, from: 0, to: span(chunks, 0, FIRST, 1) };
  const from = paged ? win.from : 0;
  const to = paged ? Math.min(win.to, chunks.length) : chunks.length;
  const host = useRef<HTMLDivElement>(null);
  const top = useRef<HTMLSpanElement>(null);
  const bottom = useRef<HTMLSpanElement>(null);
  const grewUp = useRef<number | null>(null);

  useEffect(() => {
    const io = new IntersectionObserver((entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        if (e.target === bottom.current) setState({ chunks, from, to: span(chunks, to, STEP, 1) });
        else {
          grewUp.current = host.current?.scrollHeight ?? null;
          setState({ chunks, from: Math.max(0, span(chunks, from - 1, STEP / 2, -1) + 1), to });
        }
      }
    });
    if (bottom.current) io.observe(bottom.current);
    if (top.current) io.observe(top.current);
    return () => io.disconnect();
  }, [chunks, from, to]);

  // What was mounted above pushes the text down; the reader stays where they were.
  useLayoutEffect(() => {
    const before = grewUp.current;
    grewUp.current = null;
    const el = host.current;
    if (before === null || !el) return;
    const pane = scroller(el);
    if (pane) pane.scrollTop += el.scrollHeight - before;
  }, [from]);

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const onNeed = (e: Event) => {
      const want = (e as CustomEvent<{ anchor?: string; text?: string }>).detail;
      let at = -1;
      if (want.anchor) {
        const id = findHeading(chunks.flatMap((c) => c.headings), want.anchor);
        if (id) at = chunks.findIndex((c) => c.headings.includes(id));
      } else if (want.text) {
        const q = want.text.toLowerCase();
        at = chunks.findIndex((c) => c.raw.toLowerCase().includes(q));
      }
      if (at < 0 || (at >= from && at < to)) return;
      flushSync(() => setState({ chunks, from: at, to: span(chunks, at, FIRST, 1) }));
    };
    el.addEventListener(NEED, onNeed);
    return () => el.removeEventListener(NEED, onNeed);
  }, [chunks, from, to]);

  return (
    <div ref={host} className={styles.long} data-doc-long data-doc-from={from} data-doc-to={to} data-doc-chunks={chunks.length}>
      {from > 0 && <span ref={top} className={styles.sentinelTop} aria-hidden />}
      {chunks.slice(from, to).map((c, i) => (
        <div key={from + i} className={styles.piece} data-first={from + i === 0 || undefined}>
          <Piece chunk={c} ctx={ctx} marks={marks} toggle={toggle} />
        </div>
      ))}
      {to < chunks.length && <span ref={bottom} className={styles.sentinel} aria-hidden />}
    </div>
  );
}

/** Read-only rendering of a doc. With `diff`, each block is marked kept, added or removed. `marks` adds something after a top-level block, keyed by its Markdown with whitespace collapsed. */
export const DocMarkdown = memo(function DocMarkdown({ source, diff, ctx, marks, variant, onToggleTask }: { source?: string; diff?: DiffBlock[]; ctx: DocContext; marks?: (raw: string) => ReactNode; variant?: "page"; onToggleTask?: (n: number) => void }) {
  if (!diff && (source ?? "").length >= CHUNKED_FROM) {
    return (
      <div className={docClass(variant)} lang={docLang(source ?? "")} data-selectable data-doc-body={variant} data-doc>
        <LongDoc source={source ?? ""} ctx={ctx} marks={marks} toggle={onToggleTask} />
      </div>
    );
  }
  return <Whole source={source} diff={diff} ctx={ctx} marks={marks} variant={variant} onToggleTask={onToggleTask} />;
});

function Whole({ source, diff, ctx, marks, variant, onToggleTask }: { source?: string; diff?: DiffBlock[]; ctx: DocContext; marks?: (raw: string) => ReactNode; variant?: "page"; onToggleTask?: (n: number) => void }) {
  const t = useT(text);
  const parts = useMemo(
    () => (diff ?? [{ kind: "same" as const, raw: source ?? "" }]).map((d) => ({ kind: d.kind, tokens: Lexer.lex(d.raw) as Token[] })),
    [diff, source],
  );
  const ids = useMemo(() => headingIds(parts), [parts]);
  const tasks = useMemo(() => (onToggleTask && !diff ? { base: 0, toggle: onToggleTask } : undefined), [onToggleTask, diff]);
  return (
    <div className={docClass(variant)} lang={source === undefined ? undefined : docLang(source)} data-selectable data-doc-body={variant} data-doc>
      {parts.map((p, i) =>
        p.kind === "same" ? (
          <Blocks key={i} tokens={p.tokens} ctx={ctx} ids={ids} marks={marks} tasks={tasks} />
        ) : (
          <div key={i} className={p.kind === "add" ? styles.add : styles.remove}>
            <span className={styles.srOnly}>{p.kind === "add" ? t("added") : t("removed")}</span>
            <Blocks tokens={p.tokens} ctx={ctx} ids={ids} />
          </div>
        ),
      )}
    </div>
  );
}
