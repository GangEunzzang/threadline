import { openUrl } from "@tauri-apps/plugin-opener";
import type { NotionKindView, NotionView, PublishKind } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../i18n";
import { Notice } from "../Notice";
import { ago } from "../time";
import { useNotionActions } from "./api";
import { NotionDiffDialog } from "./NotionDiffDialog";
import { NotionPicker } from "./NotionPicker";
import { PublishPreview } from "./PublishPreview";
import styles from "./Notion.module.css";

const text: Dict<
  | "title" | "help" | "needKind" | "review" | "publishing" | "off" | "noPlace" | "choose" | "change" | "counts" | "countsOne" | "switch" | "pickTitle" | "sync" | "syncOn" | "syncOff"
  | "waitTitle" | "waitTitleOne" | "waitBody" | "waitReview" | "last" | "lastFailed" | "look" | "inNotion" | "here" | "gone" | "see" | "update" | "forget" | "open"
  | `kind_${PublishKind}` | `about_${PublishKind}`
> = {
  en: {
    title: "Publish to Notion",
    help: "Each kind of doc is off until you switch it on. Nothing is written before you review the plan and confirm, and pages Threadline didn’t create are never touched.",
    needKind: "Switch on a kind of doc first.",
    review: "Review and publish",
    publishing: "Publishing…",
    off: "Off",
    noPlace: "No destination yet",
    choose: "Choose destination",
    change: "Change destination",
    counts: "{n} docs · {published} in Notion",
    countsOne: "{n} doc · {published} in Notion",
    switch: "Publish {kind}",
    pickTitle: "Where {kind} go",
    sync: "Keep published pages in sync",
    syncOn: "When a published doc changes, its update waits here for one click.",
    syncOff: "Off: published pages change only when you publish again.",
    waitTitle: "{n} updates are waiting",
    waitTitleOne: "1 update is waiting",
    waitBody: "These docs changed since they were published. Review the plan to send them.",
    waitReview: "Review updates",
    last: "Last publish {when}: {created} created, {updated} updated.",
    lastFailed: "Couldn’t publish: {what}",
    look: "Needs a look",
    inNotion: "Changed in Notion",
    here: "Changed here since it was published",
    gone: "Its page is gone from Notion",
    see: "See the difference",
    update: "Publish update",
    forget: "Forget the page",
    open: "Open {title} in Notion",
    kind_docs: "Docs",
    kind_reference: "Generated reference",
    kind_decisions: "Decisions",
    kind_reports: "Reports",
    kind_wiki: "Wiki",
    about_docs: "Guides, how-tos and explanations in the repository",
    about_reference: "API, database, environment and command pages written from the code",
    about_decisions: "What was decided, and why",
    about_reports: "This week’s report",
    about_wiki: "The overview, the tour and a page per area",
  },
  ko: {
    title: "Notion에 게시",
    help: "문서 종류마다 켜기 전에는 꺼져 있어요. 계획을 검토하고 확인하기 전에는 아무것도 쓰지 않고, Threadline이 만들지 않은 문서는 건드리지 않아요.",
    needKind: "문서 종류를 먼저 켜 주세요.",
    review: "검토 후 게시",
    publishing: "게시 중…",
    off: "꺼짐",
    noPlace: "보낼 곳 없음",
    choose: "보낼 곳 고르기",
    change: "보낼 곳 바꾸기",
    counts: "문서 {n}개 · Notion에 {published}개",
    countsOne: "문서 {n}개 · Notion에 {published}개",
    switch: "{kind} 게시",
    pickTitle: "{kind} 보낼 곳",
    sync: "게시한 문서를 최신으로 유지",
    syncOn: "게시한 문서가 바뀌면 수정이 여기서 클릭 한 번을 기다려요.",
    syncOff: "꺼짐: 다시 게시할 때만 Notion 문서가 바뀌어요.",
    waitTitle: "수정 {n}개 대기 중",
    waitTitleOne: "수정 1개 대기 중",
    waitBody: "게시한 뒤 바뀐 문서예요. 계획을 검토하고 보내 주세요.",
    waitReview: "수정 검토",
    last: "마지막 게시 {when}: {created}개 생성, {updated}개 수정",
    lastFailed: "게시하지 못함: {what}",
    look: "확인 필요",
    inNotion: "Notion에서 바뀜",
    here: "게시한 뒤 여기서 바뀜",
    gone: "Notion에서 문서가 사라짐",
    see: "차이 보기",
    update: "수정 게시",
    forget: "문서 잊기",
    open: "Notion에서 {title} 열기",
    kind_docs: "문서",
    kind_reference: "생성된 레퍼런스",
    kind_decisions: "결정 기록",
    kind_reports: "리포트",
    kind_wiki: "위키",
    about_docs: "저장소의 가이드, 사용법, 설명 문서",
    about_reference: "코드에서 만든 API, 데이터베이스, 환경 변수, 명령어 문서",
    about_decisions: "무엇을 왜 그렇게 정했는지",
    about_reports: "이번 주 리포트",
    about_wiki: "개요, 둘러보기, 영역별 문서",
  },
};

type Row = { path: string; title: string; url: string; state: "changed_in_notion" | "changed_here" | "gone"; imported: boolean };

/** Docs that differ from their page in Notion, published or read in. */
export function notionRows(view: NotionView): Row[] {
  const rows: Row[] = [];
  for (const p of view.published) if (p.state !== "current" && p.published_ms > 0) rows.push({ path: p.path, title: p.title, url: p.url, state: p.state, imported: false });
  for (const d of view.docs) if (d.state !== "current") rows.push({ path: d.path, title: d.title, url: d.url, state: d.state, imported: true });
  return rows;
}

/** Where each kind of doc goes in Notion, the switch for each, and everything that waits for a decision before it is written. */
export function NotionPublish({ repo, view }: { repo: string; view: NotionView }) {
  const t = useT(text);
  const actions = useNotionActions(repo);
  const [picking, setPicking] = useState<NotionKindView | null>(null);
  const [preview, setPreview] = useState<{ paths: string[] | null } | null>(null);
  const [diff, setDiff] = useState<string | null>(null);
  const anyOn = view.kinds.some((k) => k.on);
  const rows = notionRows(view);
  const error = actions.kind.error ?? actions.settings.error ?? actions.unlink.error;
  const clear = () => {
    actions.kind.reset();
    actions.settings.reset();
    actions.unlink.reset();
  };
  const toggle = (k: NotionKindView) => {
    if (!k.on && !k.place) return setPicking(k);
    actions.kind.mutate({ kind: k.kind, on: !k.on });
  };
  return (
    <section className={styles.section} aria-label={t("title")}>
      <div className={styles.sectionHead}>
        <h2 className={styles.sectionTitle}>{t("title")}</h2>
        {!anyOn && <span className={styles.help}>{t("needKind")}</span>}
        <Button disabled={!anyOn || view.publishing || view.syncing} title={anyOn ? undefined : t("needKind")} onClick={() => setPreview({ paths: null })}>
          {view.publishing ? t("publishing") : t("review")}
        </Button>
      </div>
      <p className={styles.help}>{t("help")}</p>
      {error && <Notice onDismiss={clear}>{error.message}</Notice>}
      {view.waiting.length > 0 && (
        <StateCard
          size="inline"
          icon="clock"
          tone="you"
          title={t.plural(view.waiting.length, "waitTitleOne", "waitTitle")}
          actions={
            <Button disabled={view.publishing} onClick={() => setPreview({ paths: view.waiting })}>
              {t("waitReview")}
            </Button>
          }
        >
          {t("waitBody")}
        </StateCard>
      )}
      <div className={styles.card}>
        {view.kinds.map((k) => (
          <div key={k.kind} className={styles.row} data-kind={k.kind}>
            <span className={styles.rowText}>
              <span className={styles.rowTitle}>{t(`kind_${k.kind}`)}</span>
              <span className={styles.rowMeta}>
                {k.on ? `${t.plural(k.docs, "countsOne", "counts", { published: k.published })} → ${k.place?.title ?? t("noPlace")}` : `${t("off")} · ${t(`about_${k.kind}`)}`}
              </span>
            </span>
            <span className={styles.actions}>
              {(k.on || k.place) && (
                <Button kind="ghost" onClick={() => setPicking(k)}>
                  {k.place ? t("change") : t("choose")}
                </Button>
              )}
              <button role="switch" aria-checked={k.on} aria-label={t("switch", { kind: t(`kind_${k.kind}`) })} className={k.on ? styles.switchOn : styles.switch} disabled={actions.kind.isPending} onClick={() => toggle(k)} />
            </span>
          </div>
        ))}
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("sync")}</span>
            <span className={styles.rowMeta}>{view.keep_in_sync ? t("syncOn") : t("syncOff")}</span>
          </span>
          <button role="switch" aria-checked={view.keep_in_sync} aria-label={t("sync")} className={view.keep_in_sync ? styles.switchOn : styles.switch} disabled={actions.settings.isPending} onClick={() => actions.settings.mutate({ keep_in_sync: !view.keep_in_sync })} />
        </div>
      </div>
      {view.last_publish && (
        <p className={styles.help} role="status">
          {t("last", { when: ago(view.last_publish.at_ms), created: view.last_publish.created, updated: view.last_publish.updated })}
        </p>
      )}
      {(view.last_publish?.failed ?? []).map((f) => (
        <Notice key={f}>{t("lastFailed", { what: f })}</Notice>
      ))}
      {rows.length > 0 && (
        <>
          <h3 className={styles.sectionTitle}>{t("look")}</h3>
          <div className={styles.card}>
            {rows.map((r) => (
              <div key={r.path} className={styles.row} data-doc={r.path}>
                <span className={styles.rowText}>
                  <span className={styles.rowTitle}>{r.title}</span>
                  <span className={`${styles.rowMeta} ${styles.you}`}>{r.state === "changed_in_notion" ? t("inNotion") : r.state === "gone" ? t("gone") : t("here")}</span>
                </span>
                <span className={styles.actions}>
                  {r.url && r.state !== "gone" && (
                    <button className={styles.iconButton} aria-label={t("open", { title: r.title })} title={t("open", { title: r.title })} onClick={() => void openUrl(r.url).catch(() => undefined)}>
                      <Icon name="globe" size={14} />
                    </button>
                  )}
                  {r.state === "changed_in_notion" && <Button onClick={() => setDiff(r.path)}>{t("see")}</Button>}
                  {r.state === "changed_here" && (
                    <Button disabled={view.publishing} onClick={() => setPreview({ paths: [r.path] })}>
                      {t("update")}
                    </Button>
                  )}
                  {r.state === "gone" && !r.imported && (
                    <Button kind="ghost" disabled={actions.unlink.isPending} onClick={() => actions.unlink.mutate(r.path)}>
                      {t("forget")}
                    </Button>
                  )}
                </span>
              </div>
            ))}
          </div>
        </>
      )}
      {picking && (
        <NotionPicker
          title={t("pickTitle", { kind: t(`kind_${picking.kind}`) })}
          onClose={() => setPicking(null)}
          onPick={([place]) => {
            if (place) actions.kind.mutate({ kind: picking.kind, on: true, place });
          }}
        />
      )}
      {preview && <PublishPreview repo={repo} paths={preview.paths} onClose={() => setPreview(null)} />}
      {diff && <NotionDiffDialog repo={repo} path={diff} onClose={() => setDiff(null)} />}
    </section>
  );
}
