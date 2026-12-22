import { openUrl } from "@tauri-apps/plugin-opener";
import type { ConfluenceDoc, ConfluenceView } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useMemo } from "react";
import { useConfluencePage } from "../../../shared/confluence";
import { useT, type Dict } from "../../../shared/i18n";
import { Notice } from "../../../shared/Notice";
import { relativeTime } from "../../../shared/time";
import { docClass, tintsClass } from "../DocMarkdown";
import { Crumbs } from "../page/NotionPageView";
import page from "../page/Page.module.css";
import { PageTree } from "../page/NotionTree";
import { adfHeadings, confluenceTree, type Adf } from "./adf";
import { AdfView, type AdfContext } from "./AdfView";
import styles from "./Adf.module.css";

const text: Dict<"confluence" | "empty" | "by" | "version" | "edited" | "synced" | "openIn" | "labels" | "readOnly"> = {
  en: { confluence: "Confluence", empty: "This page is empty in Confluence.", by: "Last edited by {name}", version: "Version {n}", edited: "edited {when}", synced: "Synced {when}", openIn: "Open in Confluence", labels: "Labels", readOnly: "Read from Confluence. Changes saved there come in with the next sync." },
  ko: { confluence: "Confluence", empty: "Confluence에서 이 페이지는 비어 있어요.", by: "{name} 님이 마지막으로 수정", version: "버전 {n}", edited: "{when} 수정", synced: "{when} 동기화", openIn: "Confluence에서 열기", labels: "레이블", readOnly: "Confluence에서 가져왔어요. Confluence에서 저장한 변경은 다음 동기화 때 반영돼요." },
};

const initials = (name: string) => name.split(/\s+/).filter(Boolean).slice(0, 2).map((w) => [...w][0]?.toUpperCase() ?? "").join("");

/** A page read from Confluence, laid out as it is there: where it sits, its title, who saved which version, its labels, then its document. */
export function ConfluencePageView({ repo, doc, open, scrollTo }: { repo: string; doc: ConfluenceDoc; open: (path: string) => void; scrollTo: (id: string) => void }) {
  const t = useT(text);
  const got = useConfluencePage(repo, doc.path, doc.version);
  const data = got.data;
  const adf = (data?.adf ?? null) as Adf | null;
  const heads = useMemo(() => (adf ? adfHeadings(adf) : new Map()), [adf]);
  const ctx: AdfContext | null = useMemo(() => (data ? { repo, page: data, heads, openPath: open, scrollTo } : null), [repo, data, heads, open, scrollTo]);
  const when = Date.parse(doc.edited);
  return (
    <div className={`${page.notion} ${tintsClass}`} data-confluence-page={doc.page}>
      <Crumbs
        workspace={doc.space || t("confluence")}
        crumbs={data?.crumbs ?? []}
        title={doc.title}
        open={{ openPath: open, openDatabase: () => undefined }}
        right={
          <>
            <span title={t("readOnly")}>{t("synced", { when: relativeTime(doc.synced_ms) })}</span>
            <Button kind="ghost" onClick={() => void openUrl(doc.url).catch(() => undefined)}>
              {t("openIn")}
            </Button>
          </>
        }
      />
      <header className={page.head}>
        <h1 className={page.title}>{doc.title}</h1>
      </header>
      <div className={styles.byline}>
        {doc.editor && (
          <span className={styles.bylineWho}>
            <span className={styles.avatar} aria-hidden>
              {initials(doc.editor)}
            </span>
            {t("by", { name: doc.editor })}
          </span>
        )}
        {Number.isFinite(when) && <span>{t("edited", { when: relativeTime(when) })}</span>}
        <span className={styles.dot} aria-hidden>
          ·
        </span>
        <span data-version={doc.version}>{t("version", { n: doc.version })}</span>
        {doc.labels.length > 0 && (
          <span className={styles.labels} aria-label={t("labels")}>
            {doc.labels.map((l) => (
              <span key={l} className={styles.label}>
                {l}
              </span>
            ))}
          </span>
        )}
      </div>
      {got.isError && <Notice>{(got.error as Error).message}</Notice>}
      <div className={docClass("page")} data-selectable aria-busy={got.isLoading}>
        {adf && ctx && ((adf.content ?? []).length === 0 ? <p className={page.unsupported}>{t("empty")}</p> : <AdfView doc={adf} ctx={ctx} />)}
      </div>
    </div>
  );
}

/** The picked spaces and pages as Confluence nests them, beside the repository's own docs. */
export function ConfluenceTree({ view, selected, onOpen }: { view: ConfluenceView; selected: string | null; onOpen: (path: string) => void }) {
  const t = useT(text);
  const tree = useMemo(() => confluenceTree(view), [view]);
  const site = view.connection.site?.replace(/^https?:\/\//, "").replace(/\.atlassian\.net$/, "");
  return <PageTree label={t("confluence")} name={site ? `${t("confluence")} · ${site}` : t("confluence")} mark={<span className={styles.treeMark} aria-hidden>C</span>} tree={tree} count={view.docs.length} store="threadline.docs.confluence.open" selected={selected} database={null} onOpen={onOpen} onDatabase={() => undefined} />;
}
