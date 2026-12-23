import type { NotionCrumb, NotionPage, NotionProp } from "@threadline/api-client";
import { Fragment, useMemo, type ReactNode } from "react";
import { useT, type Dict } from "../../../shared/i18n";
import { useNotion } from "../../../shared/notion";
import { docClass, docLang, tintsClass } from "../DocMarkdown";
import { DatabaseView } from "./DatabaseView";
import { NotionBlocks, PageIcon, type PageContext } from "./NotionBlocks";
import { bodyOf, headings, isImageIcon, plain, tint, type Block } from "./notion";
import styles from "./Page.module.css";

const text: Dict<"crumbs" | "empty" | "props" | "yes" | "no" | "workspace"> = {
  en: { crumbs: "Where this page is in Notion", empty: "This page is empty in Notion.", props: "Properties", yes: "Yes", no: "No", workspace: "Notion" },
  ko: { crumbs: "Notion에서 이 문서의 위치", empty: "Notion에서 이 문서는 비어 있어요.", props: "속성", yes: "예", no: "아니요", workspace: "Notion" },
};

export type Opener = { openPath: (path: string) => void; openDatabase: (id: string) => void };

/** Workspace → pages above → this one. The last step is where you are, so it isn't a link. */
export function Crumbs({ workspace, crumbs, title, icon, open, right }: { workspace?: string | null; crumbs: NotionCrumb[]; title: string; icon?: string | null; open: Opener; right?: ReactNode }) {
  const t = useT(text);
  return (
    <div className={styles.crumbRow}>
      <nav className={styles.crumbs} aria-label={t("crumbs")}>
        <span className={styles.crumb}>{workspace || t("workspace")}</span>
        {crumbs.map((c, i) => (
          <Fragment key={i}>
            <span className={styles.crumbSep} aria-hidden>/</span>
            <button className={styles.crumbLink} onClick={() => (c.path ? open.openPath(c.path) : c.database ? open.openDatabase(c.database) : undefined)}>
              {c.icon && !isImageIcon(c.icon) && <span className={styles.iconEmoji}>{c.icon}</span>}
              <span className={styles.crumbText}>{c.title}</span>
            </button>
          </Fragment>
        ))}
        <span className={styles.crumbSep} aria-hidden>/</span>
        <span className={styles.crumbHere} aria-current="page">
          {icon && !isImageIcon(icon) && <span className={styles.iconEmoji}>{icon}</span>}
          <span className={styles.crumbText}>{title}</span>
        </span>
      </nav>
      {right && <div className={styles.crumbRight}>{right}</div>}
    </div>
  );
}

function Head({ title, icon, cover, fallback }: { title: string; icon?: string | null; cover?: string | null; fallback: "docs" | "stack" }) {
  return (
    <header className={styles.head} data-cover={cover ? true : undefined}>
      {cover && <img className={styles.cover} src={cover} alt="" />}
      {(icon || cover) && (
        <span className={styles.bigIcon} aria-hidden>
          <PageIcon icon={icon} fallback={fallback} size={40} />
        </span>
      )}
      <h1 className={styles.title}>{title}</h1>
    </header>
  );
}

function Props({ props }: { props: NotionProp[] }) {
  const t = useT(text);
  if (props.length === 0) return null;
  return (
    <dl className={styles.props} aria-label={t("props")}>
      {props.map((p) => (
        <div key={p.name} className={styles.prop}>
          <dt>{p.name}</dt>
          <dd>
            {p.cell.checked != null ? (
              t(p.cell.checked ? "yes" : "no")
            ) : p.cell.tags.length > 0 ? (
              <span className={styles.tags}>
                {p.cell.tags.map((tag) => (
                  <span key={tag.name} className={`${styles.tag} ${styles[`tag_${tint(tag.color).ink ?? ""}`] ?? ""}`}>
                    {tag.name}
                  </span>
                ))}
              </span>
            ) : (
              p.cell.text
            )}
          </dd>
        </div>
      ))}
    </dl>
  );
}

/** An empty line, which people leave under a page's title. */
const isBlank = (b: Block) => b.type === "paragraph" && blockText(b).trim() === "" && !b.has_children;

const blockText = (b: Block) => plain(bodyOf(b).rich_text);

/** A page read from Notion, laid out as it is there: cover, icon, title, a row's properties, then its blocks. */
export function NotionPageView({ repo, page, workspace, open, scrollTo, right, check, body, onBodyClick }: { repo: string; page: NotionPage; workspace?: string | null; open: Opener; scrollTo: (id: string) => void; right?: ReactNode; check?: (block: string, checked: boolean) => void; /** Shown in place of the blocks: the editor, while the page is being edited. */ body?: (ctx: PageContext) => ReactNode; onBodyClick?: (e: React.MouseEvent) => void }) {
  const t = useT(text);
  const blocks = page.blocks as Block[];
  const heads = useMemo(() => headings(blocks), [blocks]);
  const read = useNotion(repo).data;
  const ctx: PageContext = useMemo(
    () => ({
      repo,
      pathOf: (id) => page.pages[id],
      databaseOf: (id) => page.databases[id],
      titleOf: (id) => read?.docs.find((d) => d.page === id)?.title ?? read?.databases.find((d) => d.database === id)?.title,
      integration: read?.connection.integration,
      skipOf: (id) => read?.skipped.find((s) => s.id === id || s.id === `db:${id}`),
      openPath: open.openPath,
      openDatabase: open.openDatabase,
      scrollTo,
      check,
    }),
    [repo, page.pages, page.databases, read, open.openPath, open.openDatabase, scrollTo, check],
  );
  return (
    <div className={`${styles.notion} ${tintsClass}`}>
      <Crumbs workspace={workspace} crumbs={page.crumbs} title={page.title} icon={page.icon} open={open} right={right} />
      <Head title={page.title} icon={page.icon} cover={page.cover} fallback="docs" />
      <Props props={page.props} />
      {body ? (
        body(ctx)
      ) : (
        <div className={`${docClass("page")} ${onBodyClick ? styles.editable : ""}`} lang={docLang(blocks.map(blockText).join(" "))} data-selectable data-doc-body onClick={onBodyClick}>
          {blocks.length === 0 ? <p className={styles.unsupported}>{t("empty")}</p> : <NotionBlocks blocks={blocks.slice(Math.max(0, blocks.findIndex((b) => !isBlank(b))))} ctx={ctx} heads={heads} />}
        </div>
      )}
    </div>
  );
}

/** A database read from Notion, opened as a page of its own. */
export function NotionDatabasePage({ repo, id, title, icon, crumbs, workspace, open, right }: { repo: string; id: string; title: string; icon?: string | null; crumbs: NotionCrumb[]; workspace?: string | null; open: Opener; right?: ReactNode }) {
  return (
    <div className={`${styles.notion} ${tintsClass}`}>
      <Crumbs workspace={workspace} crumbs={crumbs} title={title} icon={icon} open={open} right={right} />
      <Head title={title} icon={icon} fallback="stack" />
      <div className={docClass("page")}>
        <DatabaseView repo={repo} id={id} onOpenRow={open.openPath} />
      </div>
    </div>
  );
}
