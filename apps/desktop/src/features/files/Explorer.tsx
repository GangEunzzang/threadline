import type { ChangedPath, FeatureId, FileNode, FileStatus, FileTrashed } from "@threadline/api-client";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { Button, Icon, Kbd } from "@threadline/ui";
import { createContext, useContext, useEffect, useRef, useState } from "react";
import { ago } from "../../shared/time";
import { useT, type Dict } from "../../shared/i18n";
import { showKeys, useBinding } from "../../shared/keymap";
import { Notice } from "../../shared/Notice";
import { useFileDir, useFileOps, useTrashed } from "./api";
import { moveSessions } from "./sessions";
import { baseName, dirName, DRAG_TYPE, dropDirOf, moveTarget, nameProblem, useFeatureFiles, useFiles } from "./model";
import styles from "./Files.module.css";

const text: Dict<
  | "files" | "search" | "changedOnly" | "allFiles" | "loading" | "empty" | "noChanges" | "added" | "modified" | "deleted" | "folder" | "more"
  | "newFile" | "newFolder" | "rename" | "delete" | "renameItem" | "deleteItem" | "nameFile" | "nameFolder" | "badName"
  | "recent" | "restore" | "restoreItem" | "dropHere"
> = {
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
    newFile: "New file",
    newFolder: "New folder",
    rename: "Rename",
    delete: "Delete",
    renameItem: "Rename {name}",
    deleteItem: "Delete {name}",
    nameFile: "File name",
    nameFolder: "Folder name",
    badName: "Use a name without “/”.",
    recent: "Recently deleted",
    restore: "Restore",
    restoreItem: "Restore {name}",
    dropHere: "Drop to copy into {dir}",
  },
  ko: {
    files: "파일",
    search: "파일 찾기",
    changedOnly: "변경",
    allFiles: "전체",
    loading: "불러오는 중…",
    empty: "파일이 없어요.",
    noChanges: "아직 변경이 없어요.",
    added: "추가됨",
    modified: "변경됨",
    deleted: "삭제됨",
    folder: "변경 있음",
    more: "외 {n}개 · ⌘P로 찾기",
    newFile: "새 파일",
    newFolder: "새 폴더",
    rename: "이름 바꾸기",
    delete: "삭제",
    renameItem: "{name} 이름 바꾸기",
    deleteItem: "{name} 삭제",
    nameFile: "파일 이름",
    nameFolder: "폴더 이름",
    badName: "“/” 없는 이름 사용",
    recent: "최근 삭제",
    restore: "복원",
    restoreItem: "{name} 복원",
    dropHere: "{dir}에 놓아 복사",
  },
};

const MAX_CHANGED = 500;

const LETTER: Record<FileStatus, string> = { added: "A", modified: "M", deleted: "D" };

type Editing = { kind: "file" | "folder"; dir: string } | { kind: "rename"; path: string; dir: boolean } | null;

type Tree = {
  repo: string;
  id: FeatureId;
  fkey: string;
  editable: boolean;
  editing: Editing;
  setEditing: (e: Editing) => void;
  select: (dir: string) => void;
  onOpen: (path: string) => void;
  onRename: (from: string, to: string) => Promise<void>;
  onCreate: (dir: string, name: string, folder: boolean) => Promise<void>;
  onDelete: (path: string) => void;
  dropDir: string | null;
};

const TreeContext = createContext<Tree | null>(null);

function useTree(): Tree {
  const tree = useContext(TreeContext);
  if (!tree) throw new Error("Explorer tree is missing");
  return tree;
}


function Mark({ status, dir }: { status: FileStatus; dir?: boolean }) {
  const t = useT(text);
  if (dir) return <span className={styles.dirMark} title={t("folder")} aria-label={t("folder")} />;
  return (
    <span className={`${styles.mark} ${styles[`mark_${status}`]}`} title={t(status)} aria-label={t(status)}>
      {LETTER[status]}
    </span>
  );
}

function NameInput({ initial, label, folder, onDone, onCancel }: { initial: string; label: string; folder: boolean; onDone: (name: string) => Promise<void>; onCancel: () => void }) {
  const t = useT(text);
  const [name, setName] = useState(initial);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const commit = async () => {
    if (busy) return;
    if (name.trim() === initial || name.trim() === "") return onCancel();
    if (nameProblem(name)) return setError(t("badName"));
    setBusy(true);
    try {
      await onDone(name.trim());
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setBusy(false);
    }
  };
  return (
    <div className={styles.nameRow}>
      <span className={styles.twist} />
      <Icon name={folder ? "folder" : "docs"} size={14} />
      <input
        className={styles.nameInput}
        aria-label={label}
        aria-invalid={!!error}
        autoFocus
        spellCheck={false}
        value={name}
        disabled={busy}
        onFocus={(e) => {
          const dot = initial.lastIndexOf(".");
          e.currentTarget.setSelectionRange(0, !folder && dot > 0 ? dot : initial.length);
        }}
        onChange={(e) => {
          setName(e.target.value);
          setError(null);
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !e.nativeEvent.isComposing) {
            e.preventDefault();
            void commit();
          } else if (e.key === "Escape") {
            e.preventDefault();
            onCancel();
          }
        }}
        onBlur={() => void commit()}
      />
      {error && (
        <span className={styles.nameError} role="alert">
          {error}
        </span>
      )}
    </div>
  );
}

function NewEntry({ dir }: { dir: string }) {
  const t = useT(text);
  const tree = useTree();
  const e = tree.editing;
  if (!e || e.kind === "rename" || e.dir !== dir) return null;
  const folder = e.kind === "folder";
  return (
    <li>
      <NameInput initial="" label={folder ? t("nameFolder") : t("nameFile")} folder={folder} onCancel={() => tree.setEditing(null)} onDone={(name) => tree.onCreate(dir, name, folder)} />
    </li>
  );
}

function Row({ n, open }: { n: FileNode; open: boolean }) {
  const t = useT(text);
  const tree = useTree();
  const files = useFeatureFiles(tree.fkey);
  const toggle = useFiles((s) => s.toggleDir);
  const e = tree.editing;
  if (e?.kind === "rename" && e.path === n.path)
    return (
      <NameInput
        initial={n.name}
        label={t("renameItem", { name: n.name })}
        folder={n.dir}
        onCancel={() => tree.setEditing(null)}
        onDone={(name) => tree.onRename(n.path, dirName(n.path) ? `${dirName(n.path)}/${name}` : name)}
      />
    );
  return (
    <div className={styles.rowWrap} data-drop-dir={n.dir ? n.path : dirName(n.path)}>
      <button
        className={`${styles.row} ${!n.dir && files.active === n.path ? styles.rowOn : ""} ${n.dir && tree.dropDir === n.path ? styles.rowDrop : ""}`}
        title={n.path}
        draggable={tree.editable}
        onDragStart={(ev) => {
          ev.dataTransfer.setData(DRAG_TYPE, n.path);
          ev.dataTransfer.effectAllowed = "move";
        }}
        onClick={() => {
          tree.select(n.dir ? n.path : dirName(n.path));
          if (n.dir) toggle(tree.fkey, n.path);
          else tree.onOpen(n.path);
        }}
        onKeyDown={(ev) => {
          if (!tree.editable) return;
          if (ev.key === "F2") {
            ev.preventDefault();
            tree.setEditing({ kind: "rename", path: n.path, dir: n.dir });
          } else if (ev.key === "Delete" || (ev.key === "Backspace" && ev.metaKey)) {
            ev.preventDefault();
            tree.onDelete(n.path);
          }
        }}
      >
        <span className={styles.twist}>{n.dir && <Icon name={open ? "down" : "chev"} size={12} />}</span>
        <Icon name={n.dir ? "folder" : "docs"} size={14} />
        <span className={styles.rowName}>{n.name}</span>
        {n.change && <Mark status={n.change} dir={n.dir} />}
      </button>
      {tree.editable && (
        <span className={styles.rowActions}>
          <button className={styles.rowAction} title={t("renameItem", { name: n.name })} aria-label={t("renameItem", { name: n.name })} onClick={() => tree.setEditing({ kind: "rename", path: n.path, dir: n.dir })}>
            <Icon name="edit" size={12} />
          </button>
          <button className={styles.rowAction} title={t("deleteItem", { name: n.name })} aria-label={t("deleteItem", { name: n.name })} onClick={() => tree.onDelete(n.path)}>
            <Icon name="trash" size={12} />
          </button>
        </span>
      )}
    </div>
  );
}

function Dir({ dir }: { dir: string }) {
  const t = useT(text);
  const tree = useTree();
  const list = useFileDir(tree.repo, tree.id, dir);
  const files = useFeatureFiles(tree.fkey);
  if (list.error) return <li className={styles.treeNote}>{list.error.message}</li>;
  if (!list.data) return <li className={styles.treeNote}>{t("loading")}</li>;
  const adding = tree.editing && tree.editing.kind !== "rename" && tree.editing.dir === dir;
  if (list.data.entries.length === 0 && !adding) return <li className={styles.treeNote}>{t("empty")}</li>;
  return (
    <>
      <NewEntry dir={dir} />
      {list.data.entries.map((n: FileNode) => {
        const open = n.dir && files.expanded.includes(n.path);
        return (
          <li key={n.path} role="treeitem" aria-expanded={n.dir ? open : undefined} aria-selected={!n.dir && files.active === n.path}>
            <Row n={n} open={open} />
            {open && (
              <ul role="group" className={styles.tree}>
                <Dir dir={n.path} />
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

function Recent({ repo, id, onRestore }: { repo: string; id: FeatureId; onRestore: (t: FileTrashed) => void }) {
  const t = useT(text);
  const items = useTrashed(repo, id, true).data ?? [];
  const [open, setOpen] = useState(false);
  if (items.length === 0) return null;
  return (
    <div className={styles.recent}>
      <button className={styles.recentHead} aria-expanded={open} onClick={() => setOpen(!open)}>
        <Icon name={open ? "down" : "chev"} size={12} />
        <Icon name="trash" size={13} />
        <span className={styles.rowName}>{t("recent")}</span>
        <span className={styles.segCount}>{items.length}</span>
      </button>
      {open && (
        <ul className={styles.recentList}>
          {items.map((item) => (
            <li key={item.token} className={styles.recentItem}>
              <Icon name={item.dir ? "folder" : "docs"} size={13} />
              <span className={styles.recentText} title={item.path}>
                <span className={styles.rowName}>{baseName(item.path)}</span>
                <span className={styles.rowDir}>{[dirName(item.path), ago(item.at_ms)].filter(Boolean).join(" · ")}</span>
              </span>
              <Button kind="ghost" aria-label={t("restoreItem", { name: baseName(item.path) })} onClick={() => onRestore(item)}>
                {t("restore")}
              </Button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

type Props = { repo: string; id: FeatureId; fkey: string; title: string; onOpen: (path: string) => void; onSearch: () => void; onDeleted: (t: FileTrashed) => void; onError: (message: string) => void };

export function Explorer({ repo, id, fkey, title, onOpen, onSearch, onDeleted, onError, onRestore }: Props & { onRestore: (t: FileTrashed) => void }) {
  const t = useT(text);
  const quickKeys = showKeys(useBinding("quickOpen"));
  const root = useFileDir(repo, id, "");
  const files = useFeatureFiles(fkey);
  const setChangedOnly = useFiles((s) => s.setChangedOnly);
  const ops = useFileOps(repo, id);
  const [editing, setEditing] = useState<Editing>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const changes = root.data?.changes ?? [];
  const editable = !!root.data?.root.editable;
  const targetDir = selected ?? (files.active ? dirName(files.active) : "");
  const scroll = useRef<HTMLDivElement>(null);
  const [dropDir, setDropDir] = useState<string | null>(null);
  const editableRef = useRef(editable);
  const importRef = useRef<(paths: string[], dir: string) => void>(() => undefined);
  useEffect(() => {
    editableRef.current = editable;
    importRef.current = (paths, dir) =>
      ops.importFiles.mutate(
        { paths, dir },
        {
          onSuccess: (added) => {
            if (dir) useFiles.getState().expandTo(fkey, `${dir}/x`);
            if (added.length === 1 && added[0]) onOpen(added[0]);
          },
          onError: (e) => onError(e.message),
        },
      );
  });

  useEffect(() => {
    const unlisten = getCurrentWebview().onDragDropEvent((e) => {
      if (!editableRef.current) return;
      const at = (p: { x: number; y: number }) => dropDirOf(document.elementFromPoint(p.x / devicePixelRatio, p.y / devicePixelRatio), scroll.current);
      if (e.payload.type === "over") setDropDir(at(e.payload.position));
      else if (e.payload.type === "drop") {
        const dir = at(e.payload.position);
        setDropDir(null);
        if (dir !== null && e.payload.paths.length > 0) importRef.current(e.payload.paths, dir);
      } else setDropDir(null);
    });
    return () => {
      void unlisten.then((fn) => fn());
    };
  }, []);

  const startNew = (kind: "file" | "folder") => {
    setChangedOnly(fkey, false);
    if (targetDir) useFiles.getState().expandTo(fkey, `${targetDir}/x`);
    setEditing({ kind, dir: targetDir });
  };

  const tree: Tree = {
    repo,
    id,
    fkey,
    editable,
    editing,
    setEditing,
    select: setSelected,
    onOpen,
    onCreate: async (dir, name, folder) => {
      const path = dir ? `${dir}/${name}` : name;
      await ops.create.mutateAsync({ path, dir: folder });
      setEditing(null);
      if (folder) {
        useFiles.getState().expandTo(fkey, `${path}/x`);
        setSelected(path);
      }
      else onOpen(path);
    },
    onRename: async (from, to) => {
      await ops.rename.mutateAsync({ from, to });
      setEditing(null);
      moveSessions(fkey, from, to);
      useFiles.getState().moved(fkey, from, to);
      if (selected && (selected === from || selected.startsWith(`${from}/`))) setSelected(`${to}${selected.slice(from.length)}`);
    },
    dropDir,
    onDelete: (path) => {
      ops.remove.mutate(path, {
        onSuccess: (trashed) => {
          moveSessions(fkey, path, null);
          useFiles.getState().removed(fkey, path);
          if (selected && (selected === path || selected.startsWith(`${path}/`))) setSelected(null);
          onDeleted(trashed);
        },
        onError: (e) => onError(e.message),
      });
    },
  };

  return (
    <nav className={styles.explorer} aria-label={t("files")}>
      <div className={styles.explorerHead}>
        <span className={styles.explorerTitle} title={root.data?.root.root}>
          {title}
        </span>
        {editable && (
          <>
            <button className={styles.iconButton} title={t("newFile")} aria-label={t("newFile")} onClick={() => startNew("file")}>
              <Icon name="plus" size={14} />
            </button>
            <button className={styles.iconButton} title={t("newFolder")} aria-label={t("newFolder")} onClick={() => startNew("folder")}>
              <Icon name="folder" size={14} />
            </button>
          </>
        )}
      </div>
      <button className={styles.findBar} onClick={onSearch}>
        <Icon name="search" size={13} />
        <span className={styles.findText}>{t("search")}</span>
        {quickKeys && <Kbd>{quickKeys}</Kbd>}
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
      <div
        ref={scroll}
        data-drop-dir=""
        className={`${styles.treeScroll} ${dropDir === "" ? styles.treeDrop : ""}`}
        title={dropDir !== null ? t("dropHere", { dir: dropDir || title }) : undefined}
        onDragOver={(ev) => {
          if (!editable || !ev.dataTransfer.types.includes(DRAG_TYPE)) return;
          ev.preventDefault();
          ev.dataTransfer.dropEffect = "move";
          setDropDir(dropDirOf(ev.target as Element, scroll.current));
        }}
        onDragLeave={(ev) => {
          if (!scroll.current?.contains(ev.relatedTarget as Node | null)) setDropDir(null);
        }}
        onDrop={(ev) => {
          const from = ev.dataTransfer.getData(DRAG_TYPE);
          const dir = dropDirOf(ev.target as Element, scroll.current);
          setDropDir(null);
          if (!from || dir === null) return;
          ev.preventDefault();
          const to = moveTarget(from, dir);
          if (to) tree.onRename(from, to).catch((e: unknown) => onError(e instanceof Error ? e.message : String(e)));
        }}
      >
        {root.error ? (
          <div className={styles.treeError}>
            <Notice>{root.error.message}</Notice>
          </div>
        ) : files.changedOnly ? (
          <Changed changes={changes} active={files.active} onOpen={onOpen} />
        ) : (
          <TreeContext.Provider value={tree}>
            <ul role="tree" aria-label={t("files")} className={`${styles.tree} ${styles.treeRoot}`}>
              <Dir dir="" />
            </ul>
          </TreeContext.Provider>
        )}
      </div>
      {editable && <Recent repo={repo} id={id} onRestore={onRestore} />}
    </nav>
  );
}
