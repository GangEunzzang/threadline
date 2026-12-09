import type { FeatureView } from "@threadline/api-client";
import { Icon, Kbd } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useFileDir } from "./api";
import { Explorer } from "./Explorer";
import { FileView, type MarkdownRenderer } from "./FileView";
import { baseName, dirtyKey, featureKey, useFeatureFiles, useFiles } from "./model";
import { QuickOpen } from "./QuickOpen";
import styles from "./Files.module.css";

const text: Dict<"tabs" | "close" | "unsaved" | "empty" | "emptyHint" | "noFolder"> = {
  en: {
    tabs: "Open files",
    close: "Close {name}",
    unsaved: "Not saved",
    empty: "Open a file from the list",
    emptyHint: "or press {key} to find one by name.",
    noFolder: "No feature folder yet. Showing the repository, read-only.",
  },
  ko: {
    tabs: "열린 파일",
    close: "{name} 닫기",
    unsaved: "저장 안 됨",
    empty: "목록에서 파일 열기",
    emptyHint: "또는 {key}로 이름 검색",
    noFolder: "기능 폴더 없음 · 저장소 읽기 전용",
  },
};

export function FilesPanel({ repo, repoName, feature, renderMarkdown }: { repo: string; repoName: string; feature: FeatureView; renderMarkdown: MarkdownRenderer }) {
  const t = useT(text);
  const fkey = featureKey(repo, feature.id);
  const files = useFeatureFiles(fkey);
  const dirty = useFiles((s) => s.dirty);
  const quick = useFiles((s) => s.quickOpen === fkey);
  const { open, close, activate, showQuickOpen } = useFiles.getState();
  const root = useFileDir(repo, feature.id, "");
  const openFile = (path: string, line?: number) => open(fkey, path, line);
  const [before, after] = t("emptyHint", { key: "\u0000" }).split("\u0000");

  return (
    <div className={styles.panel}>
      {root.data && !root.data.root.editable && (
        <div className={styles.banner}>
          <Notice tone="info">{t("noFolder")}</Notice>
        </div>
      )}
      <div className={styles.split}>
        <Explorer repo={repo} id={feature.id} fkey={fkey} title={repoName} onOpen={openFile} onSearch={() => showQuickOpen(fkey)} />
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
              <Icon name="docs" size={22} />
              <span className={styles.emptyTitle}>{t("empty")}</span>
              <span className={styles.emptySub}>
                {before}
                <Kbd>⌘P</Kbd>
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
    </div>
  );
}
