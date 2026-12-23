import { openUrl } from "@tauri-apps/plugin-opener";
import type { NotionSkipped } from "@threadline/api-client";
import { Icon, type IconName } from "@threadline/ui";
import { Fragment, type ReactNode } from "react";
import { useT, type Dict } from "../../../shared/i18n";
import { useSkipReason } from "../../../shared/notion";
import { ScrollX } from "../../../shared/ui";
import { Callout, CodeBlock, columnFit, Diagram, fitClass, Toggle } from "../DocMarkdown";
import { DatabaseView } from "./DatabaseView";
import { bodyOf, fileUrl, host, isImageIcon, kidsOf, pageIdOf, plain, runs, tint, type Block, type Heading, type Rich } from "./notion";
import styles from "./Page.module.css";

const text: Dict<"unsupported" | "untitled" | "database" | "notRead" | "inNotion" | "aPage" | "aDatabase" | "contents" | "file" | "video" | "audio" | "pdf" | "embed" | "bookmark" | "table"> = {
  en: { unsupported: "Notion has a {kind} block here that can’t be shown yet.", untitled: "Untitled", database: "Database", notRead: "Not read here: it isn’t among the pages chosen to read, or it isn’t shared with the integration. Opens in Notion.", inNotion: "Open in Notion", aPage: "A page in Notion", aDatabase: "A database in Notion", contents: "On this page", file: "File", video: "Video", audio: "Audio", pdf: "PDF", embed: "Embed", bookmark: "Link", table: "Table" },
  ko: { unsupported: "여기에 아직 보여 줄 수 없는 Notion {kind} 블록이 있어요.", untitled: "제목 없음", database: "데이터베이스", notRead: "여기로 읽지 않은 문서예요. 읽기로 고른 문서가 아니거나 통합과 공유되지 않았어요. Notion에서 열려요.", inNotion: "Notion에서 열기", aPage: "Notion 문서", aDatabase: "Notion 데이터베이스", contents: "이 문서의 내용", file: "파일", video: "동영상", audio: "오디오", pdf: "PDF", embed: "임베드", bookmark: "링크", table: "표" },
};

/** What the blocks need from the screen around them. */
export type PageContext = {
  repo: string;
  /** The doc a Notion page is kept as here, by page id. */
  pathOf: (page: string) => string | undefined;
  /** The data source read for a database inside the page, by the database's id. */
  databaseOf: (database: string) => string | undefined;
  /** The title of a page or database read here, for a link that carries none. */
  titleOf?: (id: string) => string | undefined;
  /** A page or database found in this page that the last sync didn't read, with why. */
  skipOf?: (id: string) => NotionSkipped | undefined;
  integration?: string | null;
  openPath: (path: string) => void;
  openDatabase: (id: string) => void;
  scrollTo: (id: string) => void;
  /** Ticks or clears a to-do; without it the boxes only show. */
  check?: (block: string, checked: boolean) => void;
};

function open(ctx: PageContext, href: string) {
  const page = pageIdOf(href);
  const path = page ? ctx.pathOf(page) : undefined;
  const db = page ? ctx.databaseOf(page) : undefined;
  if (path) ctx.openPath(path);
  else if (db) ctx.openDatabase(db);
  else void openUrl(href.startsWith("/") ? `https://www.notion.so${href}` : href).catch(() => undefined);
}

export function RichText({ rich, ctx }: { rich?: Rich[]; ctx: PageContext }) {
  return (
    <>
      {(rich ?? []).map((r, i) => {
        const a = r.annotations ?? {};
        const { ink, fill } = tint(a.color);
        const href = r.href ?? r.text?.link?.url ?? null;
        const words = r.type === "equation" ? (r.equation?.expression ?? "") : (r.plain_text ?? r.text?.content ?? "");
        if (!words) return null;
        let node: ReactNode = words;
        if (r.type === "equation") node = <code className={styles.math}>{words}</code>;
        else if (a.code) node = <code>{words}</code>;
        if (a.bold) node = <strong>{node}</strong>;
        if (a.italic) node = <em>{node}</em>;
        if (a.strikethrough) node = <del>{node}</del>;
        if (a.underline) node = <u>{node}</u>;
        if (r.type === "mention" && r.mention?.type !== "page" && r.mention?.type !== "database") node = <span className={styles.mention}>{node}</span>;
        if (href) {
          node = (
            <a className={r.type === "mention" ? styles.pageMention : styles.link} href={href} onClick={(e) => (e.preventDefault(), open(ctx, href))}>
              {r.type === "mention" && (
                <span className={styles.mentionIcon} aria-hidden>
                  <Icon name="docs" size={12} />
                </span>
              )}
              {node}
            </a>
          );
        }
        const cls = [ink ? styles[`ink_${ink}`] : "", fill ? styles[`mark_${fill}`] : ""].filter(Boolean).join(" ");
        return cls ? (
          <span key={i} className={cls}>
            {node}
          </span>
        ) : (
          <Fragment key={i}>{node}</Fragment>
        );
      })}
    </>
  );
}

function PageIcon({ icon, fallback = "docs", size = 16 }: { icon?: string | null; fallback?: IconName; size?: number }) {
  if (icon && isImageIcon(icon)) return <img className={styles.iconImg} src={icon} alt="" width={size} height={size} />;
  // An address that can't be drawn is never shown as text.
  if (icon && !/[/.:]/.test(icon)) return <span className={styles.iconEmoji}>{icon}</span>;
  return <Icon name={fallback} size={size} />;
}

/** A sub-page or a page linked to, as the row Notion shows for it. */
function PageLink({ title, icon, onOpen, outside, kind = "docs" }: { title: string; icon?: string | null; onOpen: () => void; /** Not read here: it opens in Notion, and says so. */ outside?: { hint: string; label: string }; kind?: IconName }) {
  return (
    <button className={styles.pageLink} title={outside?.hint ?? title} onClick={onOpen}>
      <span className={styles.pageLinkIcon} aria-hidden>
        <PageIcon icon={icon} fallback={kind} />
      </span>
      <span className={styles.pageLinkTitle}>{title}</span>
      {outside && (
        <span className={styles.pageLinkOut}>
          {outside.label}
          <Icon name="popOut" size={12} />
        </span>
      )}
    </button>
  );
}

function Card({ url, label, kind, icon }: { url: string; label: string; kind: string; icon: IconName }) {
  return (
    <a className={styles.card} href={url} onClick={(e) => (e.preventDefault(), void openUrl(url).catch(() => undefined))}>
      <span className={styles.cardText}>
        <span className={styles.cardTitle}>{label || host(url)}</span>
        <span className={styles.cardUrl}>
          <Icon name={icon} size={12} />
          {kind} · {host(url)}
        </span>
      </span>
    </a>
  );
}

function Kids({ block, ctx, heads }: { block: Block; ctx: PageContext; heads: Map<Block, Heading> }) {
  const kids = kidsOf(block);
  if (kids.length === 0) return null;
  return (
    <div className={styles.kids}>
      <NotionBlocks blocks={kids} ctx={ctx} heads={heads} />
    </div>
  );
}

function One({ block, ctx, heads }: { block: Block; ctx: PageContext; heads: Map<Block, Heading> }) {
  const t = useT(text);
  const v = bodyOf(block);
  const { ink, fill } = tint(v.color);
  const tone = [ink ? styles[`ink_${ink}`] : "", fill ? styles[`block_${fill}`] : ""].filter(Boolean).join(" ") || undefined;
  const rich = <RichText rich={v.rich_text} ctx={ctx} />;
  const caption = v.caption?.length ? <figcaption className={styles.caption}><RichText rich={v.caption} ctx={ctx} /></figcaption> : null;
  const why = useSkipReason(ctx.integration);
  const outsideOf = (id: string | undefined) => {
    const skipped = id ? ctx.skipOf?.(id) : undefined;
    return { hint: skipped ? why(skipped) : t("notRead"), label: t("inNotion") };
  };
  const inNotion = (id: string | undefined) => void (id && openUrl(`https://www.notion.so/${id.replace(/-/g, "")}`).catch(() => undefined));
  switch (block.type) {
    case "paragraph":
      return (
        <>
          <p className={tone}>{v.rich_text?.length ? rich : <br />}</p>
          <Kids block={block} ctx={ctx} heads={heads} />
        </>
      );
    case "heading_1":
    case "heading_2":
    case "heading_3":
    case "heading_4": {
      const head = heads.get(block);
      // The page's own title is the only h1, so Notion's three heading sizes sit one level down.
      const Tag = `h${Math.min((head?.level ?? 1) + 1, 5)}` as "h2";
      const heading = (
        <Tag id={head?.id} className={tone}>
          {rich}
        </Tag>
      );
      if (!v.is_toggleable) return heading;
      return (
        <Toggle summary={heading}>
          <NotionBlocks blocks={kidsOf(block)} ctx={ctx} heads={heads} />
        </Toggle>
      );
    }
    case "quote":
      return (
        <blockquote className={tone}>
          <p>{rich}</p>
          <NotionBlocks blocks={kidsOf(block)} ctx={ctx} heads={heads} />
        </blockquote>
      );
    case "callout": {
      const img = v.icon?.external?.url ?? v.icon?.file?.url;
      return (
        <Callout icon={img ? <img src={img} alt="" /> : (v.icon?.emoji ?? "💡")} tone={fill ?? (ink ? undefined : "gray")}>
          {!!v.rich_text?.length && <p className={ink ? styles[`ink_${ink}`] : undefined}>{rich}</p>}
          <NotionBlocks blocks={kidsOf(block)} ctx={ctx} heads={heads} />
        </Callout>
      );
    }
    case "toggle":
      return (
        <Toggle summary={<span className={tone}>{rich}</span>}>
          <NotionBlocks blocks={kidsOf(block)} ctx={ctx} heads={heads} />
        </Toggle>
      );
    case "divider":
      return <hr />;
    case "code": {
      const code = plain(v.rich_text);
      const lang = v.language && v.language !== "plain text" ? v.language : undefined;
      return (
        <figure className={styles.figure}>
          {lang === "mermaid" ? <Diagram source={code} /> : <CodeBlock code={code} lang={lang} label={lang} />}
          {caption}
        </figure>
      );
    }
    case "image": {
      const url = fileUrl(v);
      if (!url) return null;
      return (
        <figure className={styles.figure}>
          <img className={styles.image} src={url} alt={plain(v.caption)} loading="lazy" />
          {caption}
        </figure>
      );
    }
    case "bookmark":
    case "embed":
    case "link_preview":
    case "video":
    case "file":
    case "pdf":
    case "audio": {
      const url = fileUrl(v);
      if (!url) return null;
      const kind = (block.type === "link_preview" ? "bookmark" : block.type) as "bookmark" | "embed" | "video" | "file" | "pdf" | "audio";
      const icon: IconName = kind === "video" ? "play" : kind === "file" || kind === "pdf" || kind === "audio" ? "files" : "globe";
      return <Card url={url} label={plain(v.caption) || v.name || ""} kind={t(kind)} icon={icon} />;
    }
    case "equation":
      return <p className={styles.equation}><code className={styles.math}>{v.expression}</code></p>;
    case "table": {
      const rows = kidsOf(block);
      const width = Math.max(v.table_width ?? 0, ...rows.map((r) => bodyOf(r).cells?.length ?? 0));
      const cols = Array.from({ length: width }, (_, c) => c);
      const fit = columnFit(rows.map((r) => (bodyOf(r).cells ?? []).map(plain)));
      return (
        <ScrollX className={styles.tableWrap} label={t("table")}>
          <table>
            <tbody>
              {rows.map((r, i) => (
                <tr key={r.id ?? i}>
                  {cols.map((c) => {
                    const Cell = (v.has_column_header && i === 0) || (v.has_row_header && c === 0) ? "th" : "td";
                    return (
                      <Cell key={c} className={fitClass(fit[c])} scope={Cell === "th" ? (v.has_column_header && i === 0 ? "col" : "row") : undefined}>
                        <RichText rich={bodyOf(r).cells?.[c]} ctx={ctx} />
                      </Cell>
                    );
                  })}
                </tr>
              ))}
            </tbody>
          </table>
        </ScrollX>
      );
    }
    case "column_list":
      return (
        <div className={styles.columns}>
          {kidsOf(block).map((col, i) => (
            <div key={col.id ?? i} className={styles.column}>
              <NotionBlocks blocks={kidsOf(col)} ctx={ctx} heads={heads} />
            </div>
          ))}
        </div>
      );
    case "column":
    case "synced_block":
      return <NotionBlocks blocks={kidsOf(block)} ctx={ctx} heads={heads} />;
    case "child_page": {
      const path = block.id ? ctx.pathOf(block.id) : undefined;
      return <PageLink title={v.title || t("untitled")} onOpen={() => (path ? ctx.openPath(path) : inNotion(block.id))} outside={path ? undefined : outsideOf(block.id)} />;
    }
    case "link_to_page": {
      const id = v.page_id ?? v.database_id ?? "";
      const path = ctx.pathOf(id);
      const db = ctx.databaseOf(id);
      const title = v.title || ctx.titleOf?.(id) || t(v.database_id ? "aDatabase" : "aPage");
      return <PageLink title={title} kind={v.database_id ? "stack" : "docs"} onOpen={() => (path ? ctx.openPath(path) : db ? ctx.openDatabase(db) : inNotion(id))} outside={path || db ? undefined : outsideOf(id)} />;
    }
    case "child_database": {
      const id = block.id ? ctx.databaseOf(block.id) : undefined;
      if (!id) return <PageLink title={v.title || t("database")} kind="stack" onOpen={() => inNotion(block.id)} outside={outsideOf(block.id)} />;
      return <DatabaseView repo={ctx.repo} id={id} onOpenRow={ctx.openPath} onOpen={() => ctx.openDatabase(id)} inline />;
    }
    case "table_of_contents": {
      const list = [...heads.values()];
      if (list.length === 0) return null;
      return (
        <nav className={styles.toc} aria-label={t("contents")}>
          {list.map((h) => (
            <button key={h.id} className={styles.tocItem} data-level={h.level} onClick={() => ctx.scrollTo(h.id)}>
              {h.text}
            </button>
          ))}
        </nav>
      );
    }
    case "breadcrumb":
    case "table_row":
      return null;
    default:
      return <p className={styles.unsupported}>{t("unsupported", { kind: String(block.type).replace(/_/g, " ") })}</p>;
  }
}

/** A page's blocks the way Notion lays them out: lists gathered, toggles that open, callouts, columns, tables and inline databases. */
export function NotionBlocks({ blocks, ctx, heads }: { blocks: Block[]; ctx: PageContext; heads: Map<Block, Heading> }) {
  return (
    <>
      {runs(blocks).map((run, i) => {
        if (run.kind === "block") return <One key={run.block.id ?? i} block={run.block} ctx={ctx} heads={heads} />;
        const List = run.type === "numbered_list_item" ? "ol" : "ul";
        return (
          <List key={run.items[0]?.id ?? i} className={run.type === "to_do" ? styles.todos : undefined}>
            {run.items.map((item, j) => {
              const v = bodyOf(item);
              const { ink, fill } = tint(v.color);
              const tone = [ink ? styles[`ink_${ink}`] : "", fill ? styles[`block_${fill}`] : ""].filter(Boolean).join(" ") || undefined;
              return (
                <li key={item.id ?? j} className={tone} data-checked={run.type === "to_do" ? !!v.checked : undefined}>
                  {run.type === "to_do" ? (
                    <label className={styles.todo}>
                      <input type="checkbox" className={styles.todoBox} checked={!!v.checked} readOnly={!ctx.check} disabled={!ctx.check || !item.id} onChange={(e) => item.id && ctx.check?.(item.id, e.target.checked)} />
                      <span className={styles.todoText}>
                        <RichText rich={v.rich_text} ctx={ctx} />
                      </span>
                    </label>
                  ) : (
                    <RichText rich={v.rich_text} ctx={ctx} />
                  )}
                  <NotionBlocks blocks={kidsOf(item)} ctx={ctx} heads={heads} />
                </li>
              );
            })}
          </List>
        );
      })}
    </>
  );
}

export { PageIcon };
