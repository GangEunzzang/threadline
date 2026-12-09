import type { ChangedPath, FeatureId, FileNode, FileStatus } from "@threadline/api-client";
import { Icon, Kbd } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useFileDir } from "./api";
import { baseName, dirName, useFeatureFiles, useFiles } from "./model";
import styles from "./Files.module.css";

const text: Dict<"files" | "search" | "changedOnly" | "allFiles" | "loading" | "empty" | "noChanges" | "added" | "modified" | "deleted" | "folder" | "more"> = {
  en: {
    files: "Files",
    search: "Find a file",
    changedOnly: "Changed",
    allFiles: "All",
    loading: "Loading…",
    empty: "No files here.",
    noChanges: "Nothing changed yet.",
    added: "Added",
    modified: "Changed",
    deleted: "Deleted",
    folder: "Has changes",
    more: "{n} more. Use ⌘P to find them.",
  },
  ko: {
    files: "파일",
    search: "파일 찾기",
    changedOnly: "변경",
    allFiles: "전체",
    loading: "불러오는 중…",
    empty: "파일 없음",
    noChanges: "아직 변경 없음",
    added: "추가됨",
    modified: "변경됨",
    deleted: "삭제됨",
    folder: "변경 있음",
    more: "외 {n}개 · ⌘P로 찾기",
  },
};

const MAX_CHANGED = 500;

const LETTER: Record<FileStatus, string> = { added: "A", modified: "M", deleted: "D" };

function Mark({ status, dir }: { status: FileStatus; dir?: boolean }) {
  const t = useT(text);
  if (dir) return <span className={styles.dirMark} title={t("folder")} aria-label={t("folder")} />;
  return (
    <span className={`${styles.mark} ${styles[`mark_${status}`]}`} title={t(status)} aria-label={t(status)}>
      {LETTER[status]}
    </span>
  );
}

type TreeProps = { repo: string; id: FeatureId; fkey: string; onOpen: (path: string) => void };

function Dir({ repo, id, fkey, dir, onOpen }: TreeProps & { dir: string }) {
  const t = useT(text);
  const list = useFileDir(repo, id, dir);
  const files = useFeatureFiles(fkey);
  const toggle = useFiles((s) => s.toggleDir);
  if (list.error) return <li className={styles.treeNote}>{list.error.message}</li>;
  if (!list.data) return <li className={styles.treeNote}>{t("loading")}</li>;
  if (list.data.entries.length === 0) return <li className={styles.treeNote}>{t("empty")}</li>;
  return (
    <>
      {list.data.entries.map((n: FileNode) => {
        const open = n.dir && files.expanded.includes(n.path);
        return (
          <li key={n.path} role="treeitem" aria-expanded={n.dir ? open : undefined} aria-selected={!n.dir && files.active === n.path}>
            <button
              className={`${styles.row} ${!n.dir && files.active === n.path ? styles.rowOn : ""}`}
              title={n.path}
              onClick={() => (n.dir ? toggle(fkey, n.path) : onOpen(n.path))}
            >
              <span className={styles.twist}>{n.dir && <Icon name={open ? "down" : "chev"} size={12} />}</span>
              <Icon name={n.dir ? "folder" : "docs"} size={14} />
              <span className={styles.rowName}>{n.name}</span>
              {n.change && <Mark status={n.change} dir={n.dir} />}
            </button>
            {open && (
              <ul role="group" className={styles.tree}>
                <Dir repo={repo} id={id} fkey={fkey} dir={n.path} onOpen={onOpen} />
              </ul>
            )}
          </li>
        );
      })}
    </>
  );
}

function Changed({ changes, active, onOpen }: { changes: ChangedPath[]; active: string | null; onOpen: (path: string) => void }) {
  const t = useT(text);
  if (changes.length === 0) return <p className={styles.treeNote}>{t("noChanges")}</p>;
  return (
    <ul className={styles.flat}>
      {changes.slice(0, MAX_CHANGED).map((c) => (
        <li key={c.path}>
          <button className={`${styles.row} ${active === c.path ? styles.rowOn : ""}`} title={c.path} disabled={c.status === "deleted"} onClick={() => onOpen(c.path)}>
            <Icon name="docs" size={14} />
            <span className={`${styles.rowName} ${c.status === "deleted" ? styles.gone : ""}`}>{baseName(c.path)}</span>
            <span className={styles.rowDir}>{dirName(c.path)}</span>
            <Mark status={c.status} />
          </button>
        </li>
      ))}
      {changes.length > MAX_CHANGED && <li className={styles.treeNote}>{t("more", { n: (changes.length - MAX_CHANGED).toLocaleString() })}</li>}
    </ul>
  );
}

export function Explorer({ repo, id, fkey, title, onOpen, onSearch }: TreeProps & { title: string; onSearch: () => void }) {
  const t = useT(text);
  const root = useFileDir(repo, id, "");
  const files = useFeatureFiles(fkey);
  const setChangedOnly = useFiles((s) => s.setChangedOnly);
  const changes = root.data?.changes ?? [];
  return (
    <nav className={styles.explorer} aria-label={t("files")}>
      <div className={styles.explorerHead}>
        <span className={styles.explorerTitle} title={root.data?.root.root}>
          {title}
        </span>
      </div>
      <button className={styles.findBar} onClick={onSearch}>
        <Icon name="search" size={13} />
        <span className={styles.findText}>{t("search")}</span>
        <Kbd>⌘P</Kbd>
      </button>
      <div className={styles.segment} role="group">
        <button aria-pressed={!files.changedOnly} className={!files.changedOnly ? styles.segOn : styles.seg} onClick={() => setChangedOnly(fkey, false)}>
          {t("allFiles")}
        </button>
        <button aria-pressed={files.changedOnly} className={files.changedOnly ? styles.segOn : styles.seg} onClick={() => setChangedOnly(fkey, true)}>
          {t("changedOnly")}
          {changes.length > 0 && <span className={styles.segCount}>{changes.length.toLocaleString()}</span>}
        </button>
      </div>
      <div className={styles.treeScroll}>
        {root.error ? (
          <div className={styles.treeError}>
            <Notice>{root.error.message}</Notice>
          </div>
        ) : files.changedOnly ? (
          <Changed changes={changes} active={files.active} onOpen={onOpen} />
        ) : (
          <ul role="tree" aria-label={t("files")} className={`${styles.tree} ${styles.treeRoot}`}>
            <Dir repo={repo} id={id} fkey={fkey} dir="" onOpen={onOpen} />
          </ul>
        )}
      </div>
    </nav>
  );
}
