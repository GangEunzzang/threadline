import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type ConfluenceConflict, type ConfluenceDoc } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useId, useMemo, useRef, useState } from "react";
import { useT, type Dict } from "../../../shared/i18n";
import { Notice } from "../../../shared/Notice";
import { sideBySide } from "../../../shared/notion/diff";
import { Side } from "../../../shared/notion/NotionDiffDialog";
import styles from "../../../shared/notion/Notion.module.css";
import { relativeTime } from "../../../shared/time";
import { parseMarkdown } from "../editor/markdown";
import { toAdf } from "./adfDoc";

const text: Dict<
  | "conflictTitle" | "conflictHelp" | "conflictBy" | "mine" | "theirs" | "open" | "keep" | "take" | "close" | "keepHelp"
  | "newTitle" | "copyTitle" | "newHelp" | "copyHelp" | "title" | "under" | "search" | "create" | "creating" | "cancel" | "none" | "copy"
> = {
  en: {
    conflictTitle: "“{title}” was saved by someone else",
    conflictHelp: "Confluence is at version {n} now, saved by {name} {when}. Nothing of yours was written. Pick which one stays.",
    conflictBy: "someone",
    mine: "Your edit",
    theirs: "In Confluence · v{n}",
    open: "Open in Confluence",
    keep: "Save mine as v{n}",
    take: "Take their version",
    close: "Keep editing",
    keepHelp: "Saving yours replaces their text in the next version; theirs stays in the page history.",
    newTitle: "New Confluence page",
    copyTitle: "Copy “{title}” to Confluence",
    newHelp: "The page is created in Confluence below the page you pick, and opens here to write in.",
    copyHelp: "A new page is created in Confluence with this doc’s text. The doc in the repository stays as it is.",
    title: "Title",
    under: "Put it under",
    search: "Find a page",
    create: "Create page",
    creating: "Creating…",
    cancel: "Cancel",
    none: "No page matches.",
    copy: "Copy to Confluence",
  },
  ko: {
    conflictTitle: "“{title}”을(를) 다른 사람이 저장했어요",
    conflictHelp: "Confluence는 지금 버전 {n}이에요. {name} 님이 {when} 저장했어요. 내 편집은 아직 기록되지 않았어요. 어느 쪽을 남길지 골라 주세요.",
    conflictBy: "누군가",
    mine: "내 편집",
    theirs: "Confluence · v{n}",
    open: "Confluence에서 열기",
    keep: "내 것을 v{n}으로 저장",
    take: "상대 버전 가져오기",
    close: "계속 편집",
    keepHelp: "내 것을 저장하면 다음 버전에서 상대의 글을 대체해요. 상대 버전은 페이지 기록에 남아요.",
    newTitle: "새 Confluence 페이지",
    copyTitle: "“{title}”을(를) Confluence로 복사",
    newHelp: "고른 페이지 아래에 Confluence 페이지를 만들고, 여기서 열어 바로 쓸 수 있어요.",
    copyHelp: "이 문서의 내용으로 Confluence에 새 페이지를 만들어요. 저장소의 문서는 그대로예요.",
    title: "제목",
    under: "상위 페이지",
    search: "페이지 찾기",
    create: "페이지 만들기",
    creating: "만드는 중…",
    cancel: "취소",
    none: "맞는 페이지가 없어요.",
    copy: "Confluence로 복사",
  },
};

/** Both versions of a page someone else saved first, side by side, with the three ways on. */
export function ConflictDialog({ conflict, busy, error, onKeep, onTake, onClose }: { conflict: ConfluenceConflict; busy: boolean; error: string | null; onKeep: () => void; onTake: () => void; onClose: () => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  const sides = useMemo(() => sideBySide(conflict.mine, conflict.theirs), [conflict]);
  const when = Date.parse(conflict.edited);
  return (
    <dialog ref={ref} className={`${styles.dialog} ${styles.dialogWide}`} onClose={(e) => e.target === e.currentTarget && onClose()} aria-labelledby={id} data-confluence-conflict={conflict.version}>
      <div className={styles.dialogHead}>
        <h2 id={id} className={styles.dialogTitle}>
          {t("conflictTitle", { title: conflict.title })}
        </h2>
        <p className={styles.help}>{t("conflictHelp", { n: conflict.version, name: conflict.editor || t("conflictBy"), when: Number.isFinite(when) ? relativeTime(when) : "" })}</p>
      </div>
      <div className={styles.dialogBody}>
        {error && <Notice>{error}</Notice>}
        <div className={styles.diff}>
          <Side label={t("mine")} lines={sides.mine} />
          <Side label={t("theirs", { n: conflict.version })} lines={sides.theirs} />
        </div>
        <p className={styles.help}>{t("keepHelp")}</p>
      </div>
      <div className={styles.dialogFoot}>
        <Button kind="ghost" onClick={() => void openUrl(conflict.url).catch(() => undefined)}>
          {t("open")}
        </Button>
        <span className={styles.grow} />
        <Button kind="ghost" onClick={() => ref.current?.close()}>
          {t("close")}
        </Button>
        <Button disabled={busy} onClick={onTake}>
          {t("take")}
        </Button>
        <Button kind="primary" disabled={busy} onClick={onKeep}>
          {t("keep", { n: conflict.version + 1 })}
        </Button>
      </div>
    </dialog>
  );
}

/** Makes a page in Confluence below a page read here: empty to write in, or holding a repository doc's text. */
export function NewPageDialog({ repo, docs, under, from, onMade, onClose }: { repo: string; docs: ConfluenceDoc[]; under?: string; from?: { title: string; markdown: string }; onMade: (doc: ConfluenceDoc) => void; onClose: () => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  const [title, setTitle] = useState(from?.title ?? "");
  const [parent, setParent] = useState(under ?? docs[0]?.page ?? "");
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  const shown = useMemo(() => docs.filter((d) => !query.trim() || d.title.toLowerCase().includes(query.trim().toLowerCase())).slice(0, 40), [docs, query]);
  const create = async () => {
    setBusy(true);
    setError(null);
    try {
      const parsed = from ? parseMarkdown(from.markdown.replace(/^#\s+.*\n+/, "")) : null;
      const adf = parsed ? toAdf(parsed.doc) : { version: 1, type: "doc", content: [] };
      const made = await call("confluence.create", { repo, parent, title, adf, confirm: true });
      onMade(made);
      ref.current?.close();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <dialog ref={ref} className={styles.dialog} onClose={(e) => e.target === e.currentTarget && onClose()} aria-labelledby={id}>
      <div className={styles.dialogHead}>
        <h2 id={id} className={styles.dialogTitle}>
          {from ? t("copyTitle", { title: from.title }) : t("newTitle")}
        </h2>
        <p className={styles.help}>{from ? t("copyHelp") : t("newHelp")}</p>
      </div>
      <div className={styles.dialogBody}>
        <label className={styles.field}>
          <span>{t("title")}</span>
          <input className={styles.input} autoFocus value={title} onChange={(e) => setTitle(e.target.value)} />
        </label>
        <span className={styles.field}>
          <span>{t("under")}</span>
        </span>
        <label className={styles.searchBox}>
          <Icon name="search" size={14} />
          <input className={styles.searchInput} type="search" value={query} placeholder={t("search")} aria-label={t("search")} onChange={(e) => setQuery(e.target.value)} />
        </label>
        {shown.length === 0 && <p className={styles.empty}>{t("none")}</p>}
        <ul className={styles.picks} role="radiogroup" aria-label={t("under")}>
          {shown.map((d) => (
            <li key={d.page}>
              <button type="button" role="radio" aria-checked={parent === d.page} className={styles.pick} onClick={() => setParent(d.page)}>
                <span className={styles.box}>{parent === d.page && <Icon name="check" size={12} />}</span>
                <Icon name="docs" size={14} />
                <span className={styles.pickText}>
                  <span className={styles.pickTitle}>{d.title}</span>
                  <span className={styles.pickMeta}>{d.space}</span>
                </span>
              </button>
            </li>
          ))}
        </ul>
        {error && <Notice onDismiss={() => setError(null)}>{error}</Notice>}
      </div>
      <div className={styles.dialogFoot}>
        <span className={styles.grow} />
        <Button kind="ghost" onClick={() => ref.current?.close()}>
          {t("cancel")}
        </Button>
        <Button kind="primary" disabled={busy || !title.trim() || !parent} onClick={() => void create()}>
          {busy ? t("creating") : t("create")}
        </Button>
      </div>
    </dialog>
  );
}

/** On a repository doc: copies it to Confluence as a new page, once Confluence pages are read here. */
export function CopyToConfluence({ repo, docs, title, markdown, onMade }: { repo: string; docs: ConfluenceDoc[]; title: string; markdown: string; onMade: (doc: ConfluenceDoc) => void }) {
  const t = useT(text);
  const [open, setOpen] = useState(false);
  if (docs.length === 0) return null;
  return (
    <>
      <Button kind="ghost" icon={<Icon name="globe" size={14} />} onClick={() => setOpen(true)}>
        {t("copy")}
      </Button>
      {open && <NewPageDialog repo={repo} docs={docs} from={{ title, markdown }} onMade={onMade} onClose={() => setOpen(false)} />}
    </>
  );
}
