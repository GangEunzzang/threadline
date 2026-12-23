import { openUrl } from "@tauri-apps/plugin-opener";
import { useQueryClient } from "@tanstack/react-query";
import { call, type ConfluenceConflict, type ConfluenceDoc, type ConfluenceView } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { lazy, Suspense, useMemo, useState } from "react";
import { useConfluencePage } from "../../../shared/confluence";
import { confluenceKeys } from "../../../shared/confluence/api";
import { keys } from "../../../shared/queryKeys";
import { clearDraft, readDraft, writeDraft } from "../editor/drafts";
import { ConfluenceComments } from "./ConfluenceComments";
import { ConflictDialog, NewPageDialog } from "./ConfluenceDialogs";
import { useT, type Dict } from "../../../shared/i18n";
import { Notice } from "../../../shared/Notice";
import { ago } from "../../../shared/time";
import { docClass, tintsClass } from "../DocMarkdown";
import { Crumbs } from "../page/NotionPageView";
import page from "../page/Page.module.css";
import { PageTree } from "../page/NotionTree";
import { adfHeadings, confluenceTree, type Adf } from "./adf";
import { AdfView, type AdfContext } from "./AdfView";
import styles from "./Adf.module.css";

const ConfluenceEditor = lazy(() => import("./ConfluenceEditor"));

const text: Dict<
  | "confluence" | "empty" | "by" | "version" | "edited" | "synced" | "openIn" | "labels" | "readOnly" | "edit" | "save" | "saving" | "cancel" | "saved" | "unsaved" | "draftTitle" | "draftBody" | "continue" | "discard"
  | "copyIn" | "copied" | "newBelow" | "more"
> = {
  en: {
    confluence: "Confluence",
    empty: "This page is empty in Confluence.",
    by: "Last edited by {name}",
    version: "Version {n}",
    edited: "edited {when}",
    synced: "Synced {when}",
    openIn: "Open in Confluence",
    labels: "Labels",
    readOnly: "Read from Confluence. Press Edit to change it here; nothing is sent until you save.",
    edit: "Edit",
    save: "Save to Confluence",
    saving: "Saving…",
    cancel: "Cancel",
    saved: "Saved to Confluence · v{n}",
    unsaved: "Not saved yet",
    draftTitle: "You have an edit of this page that wasn’t saved",
    draftBody: "It was kept on this Mac {when}. Confluence hasn’t seen it.",
    continue: "Continue editing",
    discard: "Discard",
    copyIn: "Copy into the repo",
    copied: "Copied to {path}",
    newBelow: "New page below",
    more: "More",
  },
  ko: {
    confluence: "Confluence",
    empty: "Confluence에서 이 페이지는 비어 있어요.",
    by: "{name} 님이 마지막으로 수정",
    version: "버전 {n}",
    edited: "{when} 수정",
    synced: "{when} 동기화",
    openIn: "Confluence에서 열기",
    labels: "레이블",
    readOnly: "Confluence에서 가져왔어요. 편집을 눌러 여기서 고칠 수 있고, 저장하기 전에는 아무것도 보내지 않아요.",
    edit: "편집",
    save: "Confluence에 저장",
    saving: "저장 중…",
    cancel: "취소",
    saved: "Confluence에 저장됨 · v{n}",
    unsaved: "아직 저장 안 됨",
    draftTitle: "저장하지 않은 이 페이지의 편집이 있어요",
    draftBody: "{when} 이 Mac에 보관했어요. Confluence에는 아직 보내지 않았어요.",
    continue: "계속 편집",
    discard: "버리기",
    copyIn: "저장소로 복사",
    copied: "{path}에 복사했어요",
    newBelow: "아래에 새 페이지",
    more: "더 보기",
  },
};

const initials = (name: string) => name.split(/\s+/).filter(Boolean).slice(0, 2).map((w) => [...w][0]?.toUpperCase() ?? "").join("");
const draftKey = (doc: ConfluenceDoc) => `confluence:${doc.page}`;
type Kept = { base: number; adf: Adf };

function keptDraft(repo: string, doc: ConfluenceDoc): { draft: Kept; at: number } | null {
  const d = readDraft(repo, draftKey(doc));
  if (!d) return null;
  try {
    const draft = JSON.parse(d.text) as Kept;
    return draft.adf?.type === "doc" ? { draft, at: d.at } : null;
  } catch {
    return null;
  }
}

/** A page read from Confluence, laid out as it is there: where it sits, its title, who saved which version, its labels, then its document.
 * Edit opens it in the block editor; Save to Confluence writes the next version, and a newer version saved meanwhile is shown beside yours first. */
export function ConfluencePageView({ repo, doc, docs, open, scrollTo }: { repo: string; doc: ConfluenceDoc; docs: ConfluenceDoc[]; open: (path: string) => void; scrollTo: (id: string) => void }) {
  const t = useT(text);
  const client = useQueryClient();
  const got = useConfluencePage(repo, doc.path, doc.version);
  const data = got.data;
  const adf = (data?.adf ?? null) as Adf | null;
  const heads = useMemo(() => (adf ? adfHeadings(adf) : new Map()), [adf]);
  const ctx: AdfContext | null = useMemo(() => (data ? { repo, page: data, heads, openPath: open, scrollTo } : null), [repo, data, heads, open, scrollTo]);
  const pages = useMemo(() => docs.filter((d) => d.page !== doc.page).map((d) => ({ path: d.url, title: d.title })), [docs, doc.page]);
  const when = Date.parse(doc.edited);

  const [editing, setEditing] = useState<{ page: string; from: Adf } | null>(null);
  const [next, setNext] = useState<{ adf: Adf; dirty: boolean } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [conflict, setConflict] = useState<ConfluenceConflict | null>(null);
  const [saved, setSaved] = useState<{ page: string; version: number } | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [making, setMaking] = useState(false);
  const [draftSeen, setDraftSeen] = useState(0);
  const isEditing = editing?.page === doc.page;
  const waiting = useMemo(() => (draftSeen >= 0 && !isEditing ? keptDraft(repo, doc) : null), [repo, doc, isEditing, draftSeen]);

  const took = (d: ConfluenceDoc) => {
    client.setQueryData<ConfluenceView>(confluenceKeys.view(repo), (v) => (v ? { ...v, docs: v.docs.some((x) => x.page === d.page) ? v.docs.map((x) => (x.page === d.page ? d : x)) : [...v.docs, d] } : v));
    void client.invalidateQueries({ queryKey: confluenceKeys.page(repo, d.path) });
    void client.invalidateQueries({ queryKey: keys.docs(repo) });
    void client.invalidateQueries({ queryKey: ["doc", repo] });
  };
  const stop = () => {
    setEditing(null);
    setNext(null);
    setConflict(null);
    setError(null);
  };
  const save = async (base: number) => {
    if (!next) return;
    setBusy(true);
    setError(null);
    try {
      const out = await call("confluence.save", { repo, path: doc.path, adf: next.adf, base });
      if (out.conflict) return setConflict(out.conflict);
      if (out.doc) {
        clearDraft(repo, draftKey(doc));
        took(out.doc);
        setSaved({ page: out.doc.page, version: out.doc.version });
        stop();
      }
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const takeTheirs = async () => {
    setBusy(true);
    try {
      const d = await call("confluence.refresh", { repo, path: doc.path });
      clearDraft(repo, draftKey(doc));
      took(d);
      stop();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const copyIn = async () => {
    setError(null);
    try {
      const path = await call("confluence.copy_in", { repo, path: doc.path });
      void client.invalidateQueries({ queryKey: keys.docs(repo) });
      setNote(t("copied", { path }));
      open(path);
    } catch (e) {
      setError((e as Error).message);
    }
  };

  return (
    <div className={`${page.notion} ${tintsClass}`} data-confluence-page={doc.page}>
      <Crumbs
        workspace={doc.space || t("confluence")}
        crumbs={data?.crumbs ?? []}
        title={doc.title}
        open={{ openPath: open, openDatabase: () => undefined }}
        right={
          isEditing ? (
            <>
              <span role="status">{next?.dirty ? t("unsaved") : ""}</span>
              <Button kind="ghost" disabled={busy} onClick={() => (next?.dirty ? undefined : clearDraft(repo, draftKey(doc)), stop())}>
                {t("cancel")}
              </Button>
              <Button kind="primary" disabled={busy || !next?.dirty} onClick={() => void save(doc.version)}>
                {busy ? t("saving") : t("save")}
              </Button>
            </>
          ) : (
            <>
              {saved?.page === doc.page && saved.version === doc.version ? (
                <span role="status" className={styles.savedMark} data-saved-version={saved.version}>
                  <Icon name="check" size={12} />
                  {t("saved", { n: saved.version })}
                </span>
              ) : (
                <span title={t("readOnly")}>{t("synced", { when: ago(doc.synced_ms) })}</span>
              )}
              <Button kind="ghost" icon={<Icon name="edit" size={14} />} disabled={!adf} onClick={() => adf && (setSaved(null), setEditing({ page: doc.page, from: adf }))}>
                {t("edit")}
              </Button>
              <Button kind="ghost" icon={<Icon name="popOut" size={14} />} onClick={() => void openUrl(doc.url).catch(() => undefined)}>
                {t("openIn")}
              </Button>
            </>
          )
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
        {Number.isFinite(when) && <span>{t("edited", { when: ago(when) })}</span>}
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
        {!isEditing && (
          <span className={styles.bylineActions}>
            <button className={styles.bylineAction} onClick={() => setMaking(true)}>
              <Icon name="plus" size={12} />
              {t("newBelow")}
            </button>
            <button className={styles.bylineAction} onClick={() => void copyIn()}>
              <Icon name="copy" size={12} />
              {t("copyIn")}
            </button>
          </span>
        )}
      </div>
      {got.isError && <Notice>{(got.error as Error).message}</Notice>}
      {error && !conflict && <Notice onDismiss={() => setError(null)}>{error}</Notice>}
      {note && (
        <Notice tone="info" onDismiss={() => setNote(null)}>
          {note}
        </Notice>
      )}
      {waiting && adf && (
        <StateCard
          size="inline"
          icon="edit"
          tone="you"
          title={t("draftTitle")}
          actions={
            <>
              <Button onClick={() => (clearDraft(repo, draftKey(doc)), setDraftSeen((n) => n + 1))}>{t("discard")}</Button>
              <Button kind="primary" onClick={() => (setNext({ adf: waiting.draft.adf, dirty: true }), setEditing({ page: doc.page, from: waiting.draft.adf }))}>
                {t("continue")}
              </Button>
            </>
          }
        >
          {t("draftBody", { when: ago(waiting.at) })}
        </StateCard>
      )}
      {isEditing && ctx && editing ? (
        <Suspense fallback={<div className={docClass("page")} aria-busy="true" />}>
          <ConfluenceEditor
            key={doc.page}
            title={doc.title}
            adf={editing.from}
            ctx={ctx}
            pages={pages}
            onChange={(a, dirty) => {
              setNext({ adf: a, dirty: dirty || editing.from !== adf });
              if (dirty || editing.from !== adf) writeDraft(repo, draftKey(doc), JSON.stringify({ base: doc.version, adf: a } satisfies Kept));
            }}
            onEscape={() => undefined}
          />
        </Suspense>
      ) : (
        <div className={docClass("page")} data-selectable data-doc-body aria-busy={got.isLoading}>
          {adf && ctx && ((adf.content ?? []).length === 0 ? <p className={page.unsupported}>{t("empty")}</p> : <AdfView doc={adf} ctx={ctx} />)}
        </div>
      )}
      {!isEditing && data && <ConfluenceComments repo={repo} path={doc.path} version={doc.version} />}
      {conflict && <ConflictDialog conflict={conflict} busy={busy} error={error} onKeep={() => (setConflict(null), void save(conflict.version))} onTake={() => void takeTheirs()} onClose={() => setConflict(null)} />}
      {making && <NewPageDialog repo={repo} docs={docs} under={doc.page} onMade={(d) => (took(d), open(d.path))} onClose={() => setMaking(false)} />}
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
