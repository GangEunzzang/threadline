import type { FeatureView, FileTrashed } from "@threadline/api-client";
import { Button, Icon, Kbd } from "@threadline/ui";
import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { showKeys, useBinding } from "../../shared/keymap";
import { Notice } from "../../shared/Notice";
import { useFileDir, useFileOps } from "./api";
import { Explorer } from "./Explorer";
import { FileView, type MarkdownRenderer } from "./FileView";
import { baseName, dirtyKey, featureKey, useFeatureFiles, useFiles } from "./model";
import { QuickOpen } from "./QuickOpen";
import styles from "./Files.module.css";

const UNDO_MS = 10_000;
const TREE_KEY = "threadline.files.tree";
const TREE_DEFAULT = 260;
const TREE_MIN = 200;

function savedTree(): number {
  const n = Number(localStorage.getItem(TREE_KEY));
  return Number.isFinite(n) && n >= TREE_MIN ? n : TREE_DEFAULT;
}

const text: Dict<"tabs" | "close" | "unsaved" | "empty" | "emptyHint" | "noFolder" | "deleted" | "undo" | "resize"> = {
  en: {
    tabs: "Open files",
    close: "Close {name}",
    unsaved: "Not saved",
    empty: "Open a file from the list",
    emptyHint: "or press {key} to find one by name.",
    noFolder: "No feature folder yet. Showing the repository, read-only.",
    deleted: "Deleted {name}.",
    undo: "Undo",
    resize: "Drag to resize the file list",
  },
  ko: {
    tabs: "열린 파일",
    close: "{name} 닫기",
    unsaved: "저장 안 됨",
    empty: "목록에서 파일 열기",
    emptyHint: "또는 {key}(으)로 이름 검색",
    noFolder: "아직 기능 폴더가 없어서 저장소를 읽기 전용으로 보여 줘요.",
    deleted: "{name} 삭제됨",
    undo: "되돌리기",
    resize: "끌어서 파일 목록 너비 조절",
  },
};

export function FilesPanel({ repo, repoName, feature, renderMarkdown }: { repo: string; repoName: string; feature: FeatureView; renderMarkdown: MarkdownRenderer }) {
  const t = useT(text);
  const quickKeys = showKeys(useBinding("quickOpen"));
  const fkey = featureKey(repo, feature.id);
  const files = useFeatureFiles(fkey);
  const dirty = useFiles((s) => s.dirty);
  const quick = useFiles((s) => s.quickOpen === fkey);
  const { open, close, activate, showQuickOpen } = useFiles.getState();
  const root = useFileDir(repo, feature.id, "");
  const openFile = (path: string, line?: number) => open(fkey, path, line);
  const [before, after] = t("emptyHint", { key: "\u0000" }).split("\u0000");
  const ops = useFileOps(repo, feature.id);
  const [trashed, setTrashed] = useState<FileTrashed | null>(null);
  const [opError, setOpError] = useState<string | null>(null);
  const split = useRef<HTMLDivElement>(null);
  const [tree, setTree] = useState(savedTree);
  useEffect(() => {
    split.current?.style.setProperty("--tree-w", `${tree}px`);
  }, [tree]);
  const keepTree = (px: number) => {
    const max = Math.max(TREE_MIN, (split.current?.clientWidth ?? 0) * 0.6);
    const next = Math.round(Math.min(max, Math.max(TREE_MIN, px)));
    setTree(next);
    localStorage.setItem(TREE_KEY, String(next));
  };
  const dragTree = (e: PointerEvent<HTMLDivElement>) => {
    const left = split.current?.getBoundingClientRect().left;
    if (left === undefined) return;
    e.preventDefault();
    const move = (ev: globalThis.PointerEvent) => keepTree(ev.clientX - left);
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };
  const stepTree = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    keepTree(tree + (e.key === "ArrowRight" ? 16 : -16));
  };
  useEffect(() => {
    if (!trashed) return;
    const timer = window.setTimeout(() => setTrashed(null), UNDO_MS);
    return () => window.clearTimeout(timer);
  }, [trashed]);
  const undo = (gone: FileTrashed) =>
    ops.restore.mutate(gone.token, {
      onSuccess: () => setTrashed(null),
      onError: (e) => {
        setTrashed(null);
        setOpError(e.message);
      },
    });

  return (
    <div className={styles.panel}>
      {opError && (
        <div className={styles.banner}>
          <Notice onDismiss={() => setOpError(null)}>{opError}</Notice>
        </div>
      )}
      {root.data && !root.data.root.editable && (
        <div className={styles.banner}>
          <Notice tone="info">{t("noFolder")}</Notice>
        </div>
      )}
      <div ref={split} className={styles.split} data-open={files.active ? "" : undefined}>
        <Explorer
          repo={repo}
          id={feature.id}
          fkey={fkey}
          title={repoName}
          onOpen={openFile}
          onSearch={() => showQuickOpen(fkey)}
          onDeleted={(gone) => {
            setOpError(null);
            setTrashed(gone);
          }}
          onError={setOpError}
          onRestore={undo}
        />
        <div className={styles.resizer} role="separator" aria-orientation="vertical" aria-label={t("resize")} aria-valuenow={tree} aria-valuemin={TREE_MIN} title={t("resize")} tabIndex={0} onPointerDown={dragTree} onKeyDown={stepTree} />
        <section className={styles.main}>
          {files.tabs.length > 0 && (
            <div className={styles.tabs} role="tablist" aria-label={t("tabs")}>
              {files.tabs.map((p) => {
                const on = p === files.active;
                const isDirty = !!dirty[dirtyKey(fkey, p)];
                return (
                  <div key={p} className={`${styles.tab} ${on ? styles.tabOn : ""}`}>
                    <button
                      role="tab"
                      aria-selected={on}
                      className={styles.tabName}
                      title={p}
                      onClick={() => activate(fkey, p)}
                      onAuxClick={(e) => {
                        if (e.button === 1) close(fkey, p);
                      }}
                    >
                      {baseName(p)}
                    </button>
                    {isDirty && <span className={styles.dot} title={t("unsaved")} aria-label={t("unsaved")} />}
                    <button className={styles.tabClose} aria-label={t("close", { name: baseName(p) })} onClick={() => close(fkey, p)}>
                      <Icon name="x" size={11} />
                    </button>
                  </div>
                );
              })}
            </div>
          )}
          {files.active ? (
            <FileView
              key={files.active}
              repo={repo}
              id={feature.id}
              fileKey={fkey}
              path={files.active}
              renderMarkdown={renderMarkdown}
              onOpen={(p) => openFile(p)}
            />
          ) : (
            <div className={styles.emptyMain}>
              <Icon name="docs" size={18} />
              <span className={styles.emptyTitle}>{t("empty")}</span>
              <span className={styles.emptySub}>
                {before}
                {quickKeys && <Kbd>{quickKeys}</Kbd>}
                {after}
              </span>
            </div>
          )}
        </section>
      </div>
      {quick && (
        <QuickOpen
          repo={repo}
          id={feature.id}
          active={files.active}
          recent={[...files.tabs].reverse()}
          onOpen={openFile}
          onClose={() => showQuickOpen(null)}
        />
      )}
      {trashed && (
        <div className={styles.undo} role="status">
          <span>{t("deleted", { name: baseName(trashed.path) })}</span>
          <Button kind="ghost" disabled={ops.restore.isPending} onClick={() => undo(trashed)}>
            {t("undo")}
          </Button>
        </div>
      )}
    </div>
  );
}
