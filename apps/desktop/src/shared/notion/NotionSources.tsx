import { openUrl } from "@tauri-apps/plugin-opener";
import type { NotionView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../i18n";
import { Notice } from "../Notice";
import { relativeTime } from "../time";
import { useNotionActions } from "./api";
import { NotionPicker } from "./NotionPicker";
import styles from "./Notion.module.css";

const text: Dict<
  | "title" | "help" | "add" | "none" | "page" | "database" | "pagesOne" | "pages" | "reading" | "openIn" | "remove" | "sync" | "syncing" | "never" | "synced" | "total" | "totalOne"
  | "keep" | "keepOn" | "keepOff" | "pickTitle"
> = {
  en: {
    title: "Read from Notion",
    help: "Pages your team keeps in Notion join the docs here: search, areas, the health score and what agents are briefed with.",
    add: "Add pages",
    none: "No pages picked yet. Add the pages and databases this repository’s docs live in.",
    page: "Page and its sub-pages",
    database: "Database",
    pagesOne: "{n} page read",
    pages: "{n} pages read",
    reading: "Reading…",
    openIn: "Open {title} in Notion",
    remove: "Stop reading {title}",
    sync: "Sync now",
    syncing: "Syncing…",
    never: "Not synced yet",
    synced: "Synced {when}",
    total: "{n} pages",
    totalOne: "{n} page",
    keep: "Keep these pages in the repository",
    keepOn: "Written to threadline/notion/, so they can be committed.",
    keepOff: "Off: they stay on this Mac and are never committed.",
    pickTitle: "Pick pages and databases to read",
  },
  ko: {
    title: "Notion에서 읽기",
    help: "팀이 Notion에 둔 문서가 여기 문서에 합쳐져요. 검색, 영역, 문서 상태 점수, 에이전트 브리핑에 포함돼요.",
    add: "문서 추가",
    none: "아직 고른 문서가 없어요. 이 저장소의 문서가 있는 문서와 데이터베이스를 추가해 주세요.",
    page: "문서와 하위 문서",
    database: "데이터베이스",
    pagesOne: "문서 {n}개 읽음",
    pages: "문서 {n}개 읽음",
    reading: "읽는 중…",
    openIn: "Notion에서 {title} 열기",
    remove: "{title} 그만 읽기",
    sync: "지금 동기화",
    syncing: "동기화 중…",
    never: "아직 동기화 안 됨",
    synced: "{when} 동기화",
    total: "문서 {n}개",
    totalOne: "문서 {n}개",
    keep: "이 문서를 저장소에 보관",
    keepOn: "threadline/notion/에 저장돼서 커밋할 수 있어요.",
    keepOff: "꺼짐: 이 Mac에만 있고 커밋되지 않아요.",
    pickTitle: "읽을 문서와 데이터베이스 고르기",
  },
};

/** The pages and databases a repository reads from Notion, with when they were last read. */
export function NotionSources({ repo, view }: { repo: string; view: NotionView }) {
  const t = useT(text);
  const actions = useNotionActions(repo);
  const [picking, setPicking] = useState(false);
  const busy = view.syncing || actions.sync.isPending || actions.sources.isPending;
  const error = actions.sources.error ?? actions.sync.error ?? actions.settings.error;
  const clear = () => {
    actions.sources.reset();
    actions.sync.reset();
    actions.settings.reset();
  };
  return (
    <section className={styles.section} aria-label={t("title")}>
      <div className={styles.sectionHead}>
        <h2 className={styles.sectionTitle}>{t("title")}</h2>
        {view.sources.length > 0 && (
          <Button icon={<Icon name="reload" size={14} />} disabled={busy} onClick={() => actions.sync.mutate()}>
            {busy ? t("syncing") : t("sync")}
          </Button>
        )}
        <Button kind={view.sources.length === 0 ? "primary" : "secondary"} icon={<Icon name="plus" size={14} />} onClick={() => setPicking(true)}>
          {t("add")}
        </Button>
      </div>
      <p className={styles.help}>{t("help")}</p>
      {error && <Notice onDismiss={clear}>{error.message}</Notice>}
      <div className={styles.card}>
        {view.sources.length === 0 && <p className={styles.empty}>{t("none")}</p>}
        {view.sources.map((s) => {
          const read = view.docs.filter((d) => d.source === s.id).length;
          return (
            <div key={s.id} className={styles.row} data-source={s.title}>
              <span className={styles.mark} aria-hidden="true">
                <Icon name={s.kind === "database" ? "stack" : "docs"} size={14} />
              </span>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>{s.title}</span>
                <span className={styles.rowMeta}>
                  {s.kind === "database" ? t("database") : t("page")} · {read === 0 && view.syncing ? t("reading") : t.plural(read, "pagesOne", "pages")}
                </span>
              </span>
              <span className={styles.actions}>
                {s.url && (
                  <button className={styles.iconButton} aria-label={t("openIn", { title: s.title })} title={t("openIn", { title: s.title })} onClick={() => void openUrl(s.url).catch(() => undefined)}>
                    <Icon name="globe" size={14} />
                  </button>
                )}
                <button className={styles.iconButton} aria-label={t("remove", { title: s.title })} title={t("remove", { title: s.title })} disabled={busy} onClick={() => actions.sources.mutate(view.sources.filter((x) => x.id !== s.id))}>
                  <Icon name="x" size={14} />
                </button>
              </span>
            </div>
          );
        })}
        {view.sources.length > 0 && (
          <div className={styles.row}>
            <span className={styles.rowText}>
              <span className={styles.rowTitle}>{t("keep")}</span>
              <span className={styles.rowMeta}>{view.in_repo ? t("keepOn") : t("keepOff")}</span>
            </span>
            <button role="switch" aria-checked={view.in_repo} aria-label={t("keep")} className={view.in_repo ? styles.switchOn : styles.switch} disabled={actions.settings.isPending || view.syncing} onClick={() => actions.settings.mutate({ in_repo: !view.in_repo })} />
          </div>
        )}
      </div>
      {view.sources.length > 0 && (
        <p className={styles.help} role="status">
          {t.plural(view.docs.length, "totalOne", "total")} · {view.syncing ? t("syncing") : view.synced_ms ? t("synced", { when: relativeTime(view.synced_ms) }) : t("never")}
        </p>
      )}
      {picking && <NotionPicker title={t("pickTitle")} multiple taken={view.sources.map((s) => s.id)} onClose={() => setPicking(false)} onPick={(places) => actions.sources.mutate([...view.sources, ...places])} />}
    </section>
  );
}
