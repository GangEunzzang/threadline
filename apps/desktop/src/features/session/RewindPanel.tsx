import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { call, type FeatureView, type SnapshotChangeKind } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { useT, type Dict } from "../../shared/i18n";
import { useRewind, useRewindPreview } from "./api";
import { useSessionPanel, type RewindMode } from "./panel";
import styles from "./Session.module.css";

const text: Dict<
  | "kicker_chat" | "kicker_both" | "kicker_files" | "title_chat" | "title_both" | "title_files" | "chatBack" | "filesBack" | "keepFiles" | "keepChat"
  | "changed" | "added" | "deleted" | "noChanges" | "notSaved" | "fresh" | "undo" | "cancel" | "rewind" | "loading" | "forks" | "forksNote"
  | "main" | "fromStart" | "from" | "working" | "idle" | "shipped"
> = {
  en: {
    kicker_chat: "Rewind · chat only",
    kicker_both: "Rewind · chat and files",
    kicker_files: "Rewind · files only",
    title_chat: "Rewind the chat?",
    title_both: "Rewind chat and files?",
    title_files: "Rewind the files?",
    chatBack: "The chat goes back to before “{text}”. The message returns to the box so you can change it.",
    filesBack: "These changes are undone:",
    keepFiles: "The files stay as they are now.",
    keepChat: "The chat stays as it is.",
    changed: "back to before this message",
    added: "removed · it was new",
    deleted: "comes back · it was deleted",
    noChanges: "The files are already as they were then.",
    notSaved: "The files from before this message weren’t saved, so only the chat can go back.",
    fresh: "The agent starts a new session and is told the chat up to this message.",
    undo: "You can undo this for 10 minutes from the chat.",
    cancel: "Cancel",
    rewind: "Rewind",
    loading: "Checking the files…",
    forks: "Forks of this chat",
    forksNote: "a fork keeps its own folder and branch",
    main: "Main",
    fromStart: "from the start",
    from: "from {time}",
    working: "Working",
    idle: "Idle",
    shipped: "Shipped",
  },
  ko: {
    kicker_chat: "되감기 · 대화만",
    kicker_both: "되감기 · 대화와 파일",
    kicker_files: "되감기 · 파일만",
    title_chat: "대화를 되감을까요?",
    title_both: "대화와 파일을 되감을까요?",
    title_files: "파일을 되감을까요?",
    chatBack: "“{text}” 전으로 대화가 돌아가요. 메시지는 입력창으로 돌아와서 고쳐 보낼 수 있어요.",
    filesBack: "이 변경을 되돌려요:",
    keepFiles: "파일은 지금 그대로 둬요.",
    keepChat: "대화는 그대로 둬요.",
    changed: "이 메시지 전으로",
    added: "삭제 · 새로 만든 파일",
    deleted: "복원 · 지운 파일",
    noChanges: "파일은 이미 그때와 같아요.",
    notSaved: "이 메시지 전의 파일은 저장되지 않아서 대화만 되돌릴 수 있어요.",
    fresh: "에이전트가 새 세션을 시작하고 이 메시지 전까지의 대화를 전달받아요.",
    undo: "10분 동안 채팅에서 취소할 수 있어요.",
    cancel: "취소",
    rewind: "되감기",
    loading: "파일 확인 중…",
    forks: "이 대화의 포크",
    forksNote: "포크마다 자기 폴더와 브랜치",
    main: "메인",
    fromStart: "처음부터",
    from: "{time}부터",
    working: "작업 중",
    idle: "대기",
    shipped: "출시됨",
  },
};

const KIND: Record<SnapshotChangeKind, "changed" | "added" | "deleted"> = { changed: "changed", added: "added", deleted: "deleted" };

function clock(ms: number): string {
  return new Date(ms).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
}

export function Forks({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const features = useQuery({ queryKey: keys.features(repo), queryFn: () => call("features.list", { repo }) });
  const forks = feature.session.forks;
  if (forks.length === 0) return null;
  const status = (f: FeatureView | undefined) => (f?.last_run?.running ? "working" : f?.group === "shipped" ? "shipped" : "idle");
  const row = (f: FeatureView | undefined, label: string, from: string, id: string) => (
    <li key={id}>
      <button className={styles.forkRow} onClick={() => id !== feature.id && go({ name: "feature", id })} disabled={id === feature.id}>
        <Icon name="branch" size={13} />
        <span className={styles.forkName}>{label}</span>
        <span className={styles.forkFrom}>{from}</span>
        <span className={`${styles.forkState} ${styles[`fork_${status(f)}`] ?? ""}`}>{t(status(f))}</span>
      </button>
    </li>
  );
  return (
    <section className={styles.card}>
      <div className={styles.cardHead}>
        <span className={styles.cardTitle}>{t("forks")}</span>
        <span className={styles.panelMeta}>{t("forksNote")}</span>
      </div>
      <ul className={styles.forkList}>
        {row(feature, t("main"), t("fromStart"), feature.id)}
        {forks.map((k) => {
          const f = features.data?.find((x) => x.id === k.feature);
          return row(f, `${k.feature} · ${f?.title ?? ""}`, t("from", { time: clock(k.at_ms) }), k.feature);
        })}
      </ul>
    </section>
  );
}

export function RewindPanel({ repo, feature, seq, message, mode }: { repo: string; feature: FeatureView; seq: number; message: string; mode: RewindMode }) {
  const t = useT(text);
  const close = useSessionPanel((s) => s.close);
  const setRefill = useSessionPanel((s) => s.setRefill);
  const preview = useRewindPreview(repo, feature.id, seq);
  const rewind = useRewind(repo, feature.id);
  const chat = mode !== "files";
  const files = mode !== "chat";
  const short = message.length > 80 ? `${message.slice(0, 80).trimEnd()}…` : message;
  const changes = preview.data?.files;
  const [excluded, setExcluded] = useState<string[]>([]);
  const paths = excluded.length > 0 ? changes?.filter((change) => !excluded.includes(change.path)).map((change) => change.path) : undefined;
  const blocked = files && preview.isSuccess && changes == null;
  const confirm = () =>
    rewind.mutate(
      { seq, chat, files, paths },
      {
        onSuccess: () => {
          if (chat) setRefill(feature.id, message);
          close(feature.id);
        },
      },
    );
  return (
    <div className={styles.panel}>
      <span className={styles.kicker}>{t(`kicker_${mode}`)}</span>
      <section className={styles.card}>
        <span className={styles.cardTitle}>{t(`title_${mode}`)}</span>
        <p className={styles.cardText}>{chat ? t("chatBack", { text: short }) : t("keepChat")}</p>
        {files && preview.isPending && <span className={styles.muted}>{t("loading")}</span>}
        {preview.error && <Notice>{preview.error.message}</Notice>}
        {files && blocked && <p className={styles.cardText}>{t("notSaved")}</p>}
        {files && changes && (
          <>
            <p className={styles.cardText}>{changes.length > 0 ? t("filesBack") : t("noChanges")}</p>
            {changes.length > 0 && (
              <ul className={styles.changeList}>
                {changes.map((c) => (
                  <li key={c.path} className={styles.change}>
                    <label className={styles.fileChoice} title={c.path}>
                      <input
                        type="checkbox"
                        checked={!excluded.includes(c.path)}
                        onChange={(e) => setExcluded((current) => e.target.checked ? current.filter((path) => path !== c.path) : [...current, c.path])}
                      />
                      <span className={styles.changePath}>{c.path}</span>
                    </label>
                    <span className={styles.changeKind}>{t(KIND[c.kind])}</span>
                  </li>
                ))}
              </ul>
            )}
          </>
        )}
        {!files && <p className={styles.cardText}>{t("keepFiles")}</p>}
        {chat && preview.data?.fresh && <p className={styles.cardText}>{t("fresh")}</p>}
        <p className={styles.note}>{t("undo")}</p>
        {rewind.error && <Notice onDismiss={() => rewind.reset()}>{rewind.error.message}</Notice>}
        <div className={styles.actions}>
          <Button kind="ghost" onClick={() => close(feature.id)}>
            {t("cancel")}
          </Button>
          <Button kind="primary" icon={<Icon name="back" size={13} />} onClick={confirm} disabled={rewind.isPending || blocked || paths?.length === 0 || (files && !preview.isSuccess) || !!feature.last_run?.running}>
            {t("rewind")}
          </Button>
        </div>
      </section>
      <Forks repo={repo} feature={feature} />
    </div>
  );
}
