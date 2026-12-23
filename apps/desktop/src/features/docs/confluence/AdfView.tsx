import { openUrl } from "@tauri-apps/plugin-opener";
import type { ConfluenceChild, ConfluenceFile, ConfluencePage } from "@threadline/api-client";
import { Icon, type IconName } from "@threadline/ui";
import { createContext, Fragment, useContext, type ReactNode } from "react";
import { useConfluenceFile } from "../../../shared/confluence";
import { useLang, useT, type Dict } from "../../../shared/i18n";
import { ScrollX } from "../../../shared/ui";
import { Callout, CodeBlock, Toggle } from "../DocMarkdown";
import page from "../page/Page.module.css";
import type { Heading } from "../page/notion";
import { attr, dayOf, fileSize, jiraKey, macroParam, num, pageIdOf, share, statusTone, textOf, toneOf, type Adf } from "./adf";
import styles from "./Adf.module.css";

const text: Dict<
  | "info" | "note" | "tip" | "warning" | "error" | "success" | "decision" | "macro" | "openIn" | "noToc" | "noChildren" | "attachment" | "loading" | "missing" | "untitled" | "task" | "someone" | "expand" | "table"
> = {
  en: {
    info: "Info",
    note: "Note",
    tip: "Tip",
    warning: "Warning",
    error: "Error",
    success: "Success",
    decision: "Decision",
    macro: "“{name}” macro",
    openIn: "Open in Confluence",
    noToc: "This page has no headings yet.",
    noChildren: "No pages below this one are read here.",
    attachment: "Attachment",
    loading: "Loading {name}…",
    missing: "This file isn’t attached to the page any more.",
    untitled: "Click to expand",
    task: "Done",
    someone: "someone",
    expand: "Details",
    table: "Table",
  },
  ko: {
    info: "정보",
    note: "참고",
    tip: "팁",
    warning: "주의",
    error: "오류",
    success: "성공",
    decision: "결정",
    macro: "“{name}” 매크로",
    openIn: "Confluence에서 열기",
    noToc: "이 페이지에는 아직 제목이 없어요.",
    noChildren: "이 페이지 아래에 여기로 읽어 온 페이지가 없어요.",
    attachment: "첨부 파일",
    loading: "{name} 불러오는 중…",
    missing: "이 파일은 더 이상 페이지에 첨부되어 있지 않아요.",
    untitled: "펼치려면 클릭",
    task: "완료",
    someone: "누군가",
    expand: "자세히",
    table: "표",
  },
};

export type AdfContext = {
  repo: string;
  page: Pick<ConfluencePage, "page" | "url" | "pages" | "below" | "files">;
  heads: Map<Adf, Heading>;
  openPath: (path: string) => void;
  scrollTo: (id: string) => void;
};

const Ctx = createContext<AdfContext | null>(null);
const useCtx = () => {
  const ctx = useContext(Ctx);
  if (!ctx) throw new Error("AdfView is missing its context");
  return ctx;
};

const PANELS: Record<string, { icon: IconName; tone: string; label: "info" | "note" | "tip" | "warning" | "error" | "success" }> = {
  info: { icon: "info", tone: "blue", label: "info" },
  note: { icon: "edit", tone: "purple", label: "note" },
  tip: { icon: "check", tone: "green", label: "tip" },
  success: { icon: "check", tone: "green", label: "success" },
  warning: { icon: "alert", tone: "yellow", label: "warning" },
  error: { icon: "x", tone: "red", label: "error" },
};

const open = (url: string) => void openUrl(url).catch(() => undefined);

/** A link: to a page read here it opens that doc, to a Jira issue it is a chip, anything else opens in the browser. */
function Link({ href, children }: { href: string; children: ReactNode }) {
  const ctx = useCtx();
  if (href.startsWith("#")) {
    return (
      <a className={page.link} href={href} onClick={(e) => (e.preventDefault(), ctx.scrollTo(decodeURIComponent(href.slice(1))))}>
        {children}
      </a>
    );
  }
  const id = pageIdOf(href);
  const path = id ? ctx.page.pages[id] : undefined;
  return (
    <a className={page.link} href={href} onClick={(e) => (e.preventDefault(), path ? ctx.openPath(path) : open(href))}>
      {children}
    </a>
  );
}

/** A link Confluence shows as a card: an issue key for Jira, the page's title for a page read here, the address otherwise. */
function SmartLink({ url }: { url: string }) {
  const ctx = useCtx();
  const key = jiraKey(url);
  if (key) {
    return (
      <a className={styles.chip} data-kind="jira" href={url} onClick={(e) => (e.preventDefault(), open(url))}>
        <span className={styles.jiraMark} aria-hidden />
        {key}
      </a>
    );
  }
  const id = pageIdOf(url);
  const child = id ? ctx.page.pages[id] : undefined;
  const title = id ? ctx.page.below.find((b) => b.page === id)?.title : undefined;
  let label = url;
  try {
    const u = new URL(url);
    label = title ?? (id ? decodeURIComponent(u.pathname.split("/").pop() ?? "").replace(/\+/g, " ") : "") ?? "";
    if (!label) label = u.hostname.replace(/^www\./, "") + (u.pathname.length > 1 ? u.pathname : "");
  } catch {
    // An address that doesn't parse shows as it was written.
  }
  return (
    <a className={styles.chip} href={url} onClick={(e) => (e.preventDefault(), child ? ctx.openPath(child) : open(url))}>
      <Icon name={id ? "docs" : "globe"} size={12} />
      {label}
    </a>
  );
}

function Inline({ nodes }: { nodes?: Adf[] }) {
  const t = useT(text);
  const locale = useLang((s) => s.lang);
  return (
    <>
      {(nodes ?? []).map((n, i) => {
        switch (n.type) {
          case "text": {
            let out: ReactNode = n.text ?? "";
            const marks = n.marks ?? [];
            const mark = (type: string) => marks.find((m) => m.type === type);
            if (mark("code")) out = <code>{out}</code>;
            if (mark("strong")) out = <strong>{out}</strong>;
            if (mark("em")) out = <em>{out}</em>;
            if (mark("underline")) out = <u>{out}</u>;
            if (mark("strike")) out = <s>{out}</s>;
            const subsup = mark("subsup")?.attrs?.type;
            if (subsup === "sub") out = <sub>{out}</sub>;
            if (subsup === "sup") out = <sup>{out}</sup>;
            const ink = toneOf(mark("textColor")?.attrs?.color as string | undefined);
            const fill = toneOf(mark("backgroundColor")?.attrs?.color as string | undefined);
            if (ink || fill) out = <span className={`${ink ? (page[`ink_${ink}`] ?? "") : ""} ${fill ? (page[`mark_${fill}`] ?? "") : ""}`}>{out}</span>;
            if (mark("annotation")) out = <mark className={styles.annotation}>{out}</mark>;
            const href = mark("link")?.attrs?.href;
            if (typeof href === "string" && href) out = <Link href={href}>{out}</Link>;
            return <Fragment key={i}>{out}</Fragment>;
          }
          case "hardBreak":
            return <br key={i} />;
          case "mention":
            return (
              <span key={i} className={styles.mention}>
                {attr(n, "text") || `@${t("someone")}`}
              </span>
            );
          case "emoji":
            return (
              <span key={i} className={page.iconEmoji}>
                {attr(n, "text") || attr(n, "shortName")}
              </span>
            );
          case "date":
            return (
              <time key={i} className={styles.date}>
                {dayOf(attr(n, "timestamp"), locale)}
              </time>
            );
          case "status":
            return (
              <span key={i} className={`${styles.status} ${page[`tag_${statusTone(attr(n, "color"))}`] ?? ""}`}>
                {attr(n, "text")}
              </span>
            );
          case "inlineCard":
            return <SmartLink key={i} url={attr(n, "url")} />;
          case "placeholder":
            return (
              <span key={i} className={page.unsupported}>
                {attr(n, "text")}
              </span>
            );
          case "mediaInline":
            return <FileChip key={i} id={attr(n, "id")} />;
          case "inlineExtension":
            return <Macro key={i} node={n} inline />;
          default:
            return <Inline key={i} nodes={n.content} />;
        }
      })}
    </>
  );
}

function fileOf(files: ConfluenceFile[], id: string): ConfluenceFile | undefined {
  return files.find((f) => f.id === id);
}

function FileChip({ id }: { id: string }) {
  const ctx = useCtx();
  const t = useT(text);
  const file = fileOf(ctx.page.files, id);
  return (
    <button className={styles.chip} onClick={() => open(ctx.page.url)} title={t("openIn")}>
      <Icon name="files" size={12} />
      <span className={styles.chipText}>{file?.title ?? t("attachment")}</span>
      {file && file.size > 0 && <span className={styles.chipMeta}>{fileSize(file.size)}</span>}
    </button>
  );
}

function Picture({ node }: { node: Adf }) {
  const ctx = useCtx();
  const t = useT(text);
  const external = attr(node, "url");
  const id = external ? "" : attr(node, "id");
  const file = id ? fileOf(ctx.page.files, id) : undefined;
  const isImage = !!file && file.media_type.startsWith("image/");
  const got = useConfluenceFile(ctx.repo, ctx.page.page, isImage ? id : null);
  const alt = attr(node, "alt") || file?.title || "";
  const width = num(node, "width");
  if (external) return <img className={page.image} src={external} alt={alt} width={width} loading="lazy" />;
  if (!file) return <p className={page.unsupported}>{t("missing")}</p>;
  if (!isImage) return <FileChip id={id} />;
  if (got.data) return <img className={page.image} src={got.data} alt={alt} width={width} />;
  return (
    <p className={page.unsupported} role={got.isError ? "alert" : "status"}>
      {got.isError ? (got.error as Error).message : t("loading", { name: file.title })}
    </p>
  );
}

function Media({ node }: { node: Adf }) {
  const kids = node.content ?? [];
  const caption = kids.find((k) => k.type === "caption");
  return (
    <figure className={page.figure} data-layout={attr(node, "layout") || undefined}>
      <div className={node.type === "mediaGroup" ? styles.mediaGroup : undefined}>
        {kids.filter((k) => k.type === "media").map((m, i) => (
          <Picture key={i} node={m} />
        ))}
      </div>
      {caption && (
        <figcaption className={page.caption}>
          <Inline nodes={caption.content} />
        </figcaption>
      )}
    </figure>
  );
}

function ChildList({ kids, all }: { kids: ConfluenceChild[]; all: ConfluenceChild[] }) {
  const ctx = useCtx();
  return (
    <ul className={styles.children}>
      {kids.map((k) => {
        const below = all.filter((b) => b.parent === k.page);
        return (
          <li key={k.page}>
            <button className={page.pageLink} onClick={() => ctx.openPath(k.path)}>
              <span className={page.pageLinkIcon} aria-hidden>
                <Icon name="docs" size={14} />
              </span>
              <span className={page.pageLinkTitle}>{k.title}</span>
            </button>
            {below.length > 0 && <ChildList kids={below} all={all} />}
          </li>
        );
      })}
    </ul>
  );
}

/** A macro: the ones a reader needs are drawn (contents, child pages, Jira issues); the rest keep their place with a way to the real thing. */
function Macro({ node, inline }: { node: Adf; inline?: boolean }) {
  const ctx = useCtx();
  const t = useT(text);
  const key = attr(node, "extensionKey");
  if (key === "toc") {
    const heads = [...ctx.heads.values()];
    if (heads.length === 0) return <p className={page.unsupported}>{t("noToc")}</p>;
    const top = Math.min(...heads.map((h) => h.level));
    return (
      <nav className={page.toc}>
        {heads.map((h) => (
          <button key={h.id} className={page.tocItem} data-level={h.level - top + 1} onClick={() => ctx.scrollTo(h.id)}>
            {h.text}
          </button>
        ))}
      </nav>
    );
  }
  if (key === "children") {
    const kids = ctx.page.below.filter((b) => b.parent === ctx.page.page);
    return kids.length === 0 ? <p className={page.unsupported}>{t("noChildren")}</p> : <ChildList kids={kids} all={ctx.page.below} />;
  }
  if (key === "jira") {
    const issue = macroParam(node, "key");
    if (issue) {
      return (
        <button className={styles.chip} data-kind="jira" onClick={() => open(ctx.page.url)} title={t("openIn")}>
          <span className={styles.jiraMark} aria-hidden />
          {issue}
        </button>
      );
    }
  }
  if (key === "status") {
    return <span className={`${styles.status} ${page[`tag_${statusTone(macroParam(node, "colour").toLowerCase())}`] ?? ""}`}>{macroParam(node, "title")}</span>;
  }
  const name = attr(node, "text") || macroParam(node, "title") || key || "?";
  if (inline) {
    return (
      <button className={styles.chip} onClick={() => open(ctx.page.url)} title={t("openIn")}>
        <Icon name="box" size={12} />
        {name}
      </button>
    );
  }
  return (
    <div className={styles.macro} data-macro={key}>
      <div className={styles.macroHead}>
        <Icon name="box" size={14} />
        <span className={styles.macroName}>{t("macro", { name })}</span>
        <button className={styles.macroOpen} onClick={() => open(ctx.page.url)}>
          {t("openIn")}
        </button>
      </div>
      {(node.content ?? []).length > 0 && (
        <div className={styles.macroBody}>
          <Blocks nodes={node.content} />
        </div>
      )}
    </div>
  );
}

function Table({ node }: { node: Adf }) {
  const t = useT(text);
  const rows = node.content ?? [];
  const numbered = node.attrs?.isNumberColumnEnabled === true;
  const widths = (rows[0]?.content ?? []).flatMap((c) => {
    const w = c.attrs?.colwidth;
    const span = num(c, "colspan") ?? 1;
    return Array.isArray(w) && w.length === span ? (w as number[]) : Array.from({ length: span }, () => 0);
  });
  const sized = widths.length > 0 && widths.every((w) => w > 0);
  const isHead = (row: Adf) => (row.content ?? []).length > 0 && (row.content ?? []).every((c) => c.type === "tableHeader");
  const numbers = rows.map((row, r) => (isHead(row) ? "" : String(rows.slice(0, r + 1).filter((x) => !isHead(x)).length)));
  return (
    <ScrollX className={page.tableWrap} label={t("table")}>
      <table className={styles.table} data-layout={attr(node, "layout") || undefined}>
        {sized && (
          <colgroup>
            {numbered && <col width={42} />}
            {widths.map((w, i) => (
              <col key={i} width={w} />
            ))}
          </colgroup>
        )}
        <tbody>
          {rows.map((row, r) => {
            const cells = row.content ?? [];
            return (
              <tr key={r}>
                {numbered && <td className={styles.rowNumber}>{numbers[r]}</td>}
                {cells.map((c, i) => {
                  const Cell = c.type === "tableHeader" ? "th" : "td";
                  const tone = toneOf(attr(c, "background"));
                  return (
                    <Cell key={i} colSpan={num(c, "colspan")} rowSpan={num(c, "rowspan")} className={tone ? (page[`mark_${tone}`] ?? "") + " " + styles.filled : undefined}>
                      <Blocks nodes={c.content} />
                    </Cell>
                  );
                })}
              </tr>
            );
          })}
        </tbody>
      </table>
    </ScrollX>
  );
}

function Tasks({ node }: { node: Adf }) {
  const t = useT(text);
  return (
    <ul className={page.todos}>
      {(node.content ?? []).map((item, i) =>
        item.type === "taskList" ? (
          <li key={i}>
            <Tasks node={item} />
          </li>
        ) : (
          <li key={i} data-checked={attr(item, "state") === "DONE"}>
            <label className={page.todo}>
              <input className={page.todoBox} type="checkbox" checked={attr(item, "state") === "DONE"} readOnly disabled aria-label={t("task")} />
              <span className={page.todoText}>
                <Inline nodes={item.content} />
              </span>
            </label>
          </li>
        ),
      )}
    </ul>
  );
}

function Block({ node }: { node: Adf }) {
  const ctx = useCtx();
  const t = useT(text);
  const kids = node.content;
  switch (node.type) {
    case "paragraph": {
      const align = node.marks?.find((m) => m.type === "alignment")?.attrs?.align;
      const indent = node.marks?.find((m) => m.type === "indentation")?.attrs?.level;
      if (!kids?.length) return <p className={styles.blank} />;
      return (
        <p data-align={typeof align === "string" ? align : undefined} data-indent={typeof indent === "number" ? Math.min(indent, 6) : undefined} className={styles.para}>
          <Inline nodes={kids} />
        </p>
      );
    }
    case "heading": {
      const H = `h${Math.min(Math.max(num(node, "level") ?? 1, 1), 6)}` as "h1" | "h2" | "h3" | "h4" | "h5" | "h6";
      return (
        <H id={ctx.heads.get(node)?.id}>
          <Inline nodes={kids} />
        </H>
      );
    }
    case "bulletList":
      return (
        <ul>
          <Blocks nodes={kids} />
        </ul>
      );
    case "orderedList":
      return (
        <ol start={num(node, "order")}>
          <Blocks nodes={kids} />
        </ol>
      );
    case "listItem":
      return (
        <li className={styles.item}>
          <Blocks nodes={kids} />
        </li>
      );
    case "taskList":
      return <Tasks node={node} />;
    case "decisionList":
      return (
        <ul className={styles.decisions}>
          {(kids ?? []).map((d, i) => (
            <li key={i} className={styles.decision}>
              <span className={styles.decisionMark} title={t("decision")}>
                <Icon name="decision" size={14} />
              </span>
              <span>
                <Inline nodes={d.content} />
              </span>
            </li>
          ))}
        </ul>
      );
    case "codeBlock":
      return <CodeBlock code={(kids ?? []).map((k) => k.text ?? "").join("")} lang={attr(node, "language") || undefined} />;
    case "blockquote":
      return (
        <blockquote>
          <Blocks nodes={kids} />
        </blockquote>
      );
    case "rule":
      return <hr />;
    case "panel": {
      const kind = attr(node, "panelType");
      const p = PANELS[kind];
      const emoji = attr(node, "panelIconText");
      const tone = p?.tone ?? toneOf(attr(node, "panelColor")) ?? "gray";
      return (
        <div className={styles.panel} data-panel={kind || "info"}>
          <Callout tone={tone} icon={p ? <span className={styles.panelIcon} data-tone={p.tone} title={t(p.label)}><Icon name={p.icon} size={16} /></span> : emoji || <Icon name="info" size={16} />}>
            <Blocks nodes={kids} />
          </Callout>
        </div>
      );
    }
    case "expand":
    case "nestedExpand":
      return (
        <div className={styles.expand}>
          <Toggle summary={<span className={styles.expandTitle}>{attr(node, "title") || t("untitled")}</span>}>
            <Blocks nodes={kids} />
          </Toggle>
        </div>
      );
    case "table":
      return <Table node={node} />;
    case "mediaSingle":
    case "mediaGroup":
      return <Media node={node} />;
    case "layoutSection":
      return (
        <div className={styles.layout}>
          {(kids ?? []).map((col, i) => (
            <div key={i} className={styles.layoutColumn} data-share={share(num(col, "width"))}>
              <Blocks nodes={col.content} />
            </div>
          ))}
        </div>
      );
    case "blockCard":
    case "embedCard": {
      const url = attr(node, "url");
      return url ? (
        <p>
          <SmartLink url={url} />
        </p>
      ) : null;
    }
    case "extension":
    case "bodiedExtension":
    case "multiBodiedExtension":
      return <Macro node={node} />;
    default:
      if (kids?.length) return <Blocks nodes={kids} />;
      return textOf(node) ? <p>{textOf(node)}</p> : null;
  }
}

function Blocks({ nodes }: { nodes?: Adf[] }) {
  return (
    <>
      {(nodes ?? []).map((n, i) => (
        <Block key={i} node={n} />
      ))}
    </>
  );
}

/** A Confluence page's document, drawn node by node the way Confluence lays it out. */
export function AdfView({ doc, ctx }: { doc: Adf; ctx: AdfContext }) {
  return (
    <Ctx.Provider value={ctx}>
      <div className={styles.adf}>
        <Blocks nodes={doc.content} />
      </div>
    </Ctx.Provider>
  );
}
