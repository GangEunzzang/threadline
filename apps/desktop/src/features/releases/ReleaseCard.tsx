import { call, type Release, type ReleasesView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Markdown } from "../../shared/Markdown";
import { Notice } from "../../shared/Notice";
import { ago } from "../../shared/time";
import { useReleaseAction } from "./api";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { canRollBack, production, reached } from "./model";
import { Steps } from "./Steps";
import styles from "./Releases.module.css";

const text: Dict<
  | "release" | "preview" | "rollback" | "from" | "started" | "running" | "waiting_for_user" | "done" | "failed" | "cancelled"
  | "reached" | "promote" | "cancel" | "rollBack" | "note" | "edit" | "doneEditing" | "noteLabel" | "saving" | "saved"
  | "promoteTitle" | "promoteBody" | "promoteAction" | "rollTitle" | "rollBody" | "rollAction" | "readyFor" | "noNote"
> = {
  en: {
    release: "Release {n}",
    preview: "Preview of {branch}",
    rollback: "Roll back to release {n}",
    from: "{commit} from {branch}",
    started: "started {when}",
    running: "Running",
    waiting_for_user: "Waiting for approval",
    done: "Done",
    failed: "Failed",
    cancelled: "Cancelled",
    reached: "On {envs}",
    promote: "Promote to {env}",
    cancel: "Cancel release",
    rollBack: "Roll back to this",
    note: "Release note",
    edit: "Edit",
    doneEditing: "Done",
    noteLabel: "Release note, saved as you type",
    saving: "Saving…",
    saved: "Saved",
    promoteTitle: "Promote release {n} to {env}?",
    promoteBody: "Threadline runs your deploy command for {env} with commit {commit}, then its health check and smoke run. People using {env} get this code.",
    promoteAction: "Deploy to {env}",
    rollTitle: "Roll back {env} to release {n}?",
    rollBody: "Threadline runs your deploy command for {env} with commit {commit} from release {n}. It's kept as a new release, so you can move forward again later.",
    rollAction: "Roll back {env}",
    readyFor: "Every step before {env} passed.",
    noNote: "No note.",
  },
  ko: {
    release: "릴리스 {n}",
    preview: "{branch} 미리보기",
    rollback: "릴리스 {n} 시점으로 되돌리기",
    from: "{branch} · {commit}",
    started: "{when} 시작",
    running: "실행 중",
    waiting_for_user: "승인 대기",
    done: "완료",
    failed: "실패",
    cancelled: "취소됨",
    reached: "배포됨: {envs}",
    promote: "{env}에 배포",
    cancel: "릴리스 취소",
    rollBack: "이 릴리스로 되돌리기",
    note: "릴리스 노트",
    edit: "고치기",
    doneEditing: "완료",
    noteLabel: "릴리스 노트, 입력하는 대로 저장",
    saving: "저장하는 중…",
    saved: "저장됨",
    promoteTitle: "{env}에 릴리스 {n} 배포할까요?",
    promoteBody: "커밋 {commit} 기준으로 {env} 배포 명령을 실행하고 상태 확인과 스모크 점검을 해요. {env} 사용자가 이 코드를 쓰게 돼요.",
    promoteAction: "{env}에 배포",
    rollTitle: "릴리스 {n} 시점으로 {env} 되돌릴까요?",
    rollBody: "릴리스 {n}의 커밋 {commit} 기준으로 {env} 배포 명령을 실행해요. 새 릴리스로 남아서 나중에 다시 앞으로 갈 수 있어요.",
    rollAction: "{env} 되돌리기",
    readyFor: "{env} 전 단계를 모두 통과했어요.",
    noNote: "노트가 없어요.",
  },
};

function NoteEditor({ repo, release }: { repo: string; release: Release }) {
  const t = useT(text);
  const [value, setValue] = useState(release.note);
  const save = useReleaseAction(repo, (note: string) => call("release.note", { repo, id: release.id, note }));
  const timer = useRef<number | undefined>(undefined);
  const latest = useRef(value);
  const { mutate } = save;
  useEffect(
    () => () => {
      window.clearTimeout(timer.current);
      if (latest.current !== release.note) mutate(latest.current);
    },
    [mutate, release.note],
  );
  return (
    <>
      <textarea
        className={styles.note}
        value={value}
        spellCheck={false}
        aria-label={t("noteLabel")}
        onChange={(e) => {
          const next = e.target.value;
          setValue(next);
          latest.current = next;
          window.clearTimeout(timer.current);
          timer.current = window.setTimeout(() => mutate(next), 600);
        }}
      />
      <span className={styles.hint}>{save.isPending ? t("saving") : save.isSuccess ? t("saved") : ""}</span>
      {save.error && <Notice onDismiss={() => save.reset()}>{save.error.message}</Notice>}
    </>
  );
}

export function ReleaseCard({ repo, release, view, open: initiallyOpen = false, primary = false }: { repo: string; release: Release; view: ReleasesView; open?: boolean; primary?: boolean }) {
  const t = useT(text);
  const [open, setOpen] = useState(initiallyOpen);
  const [editing, setEditing] = useState(false);
  const [confirm, setConfirm] = useState<"promote" | "rollback" | null>(null);
  const promote = useReleaseAction(repo, () => call("release.promote", { repo, id: release.id }));
  const cancel = useReleaseAction(repo, () => call("release.cancel", { repo, id: release.id }));
  const rollback = useReleaseAction(repo, () => call("release.rollback", { repo, to: release.id }));
  const prod = production(view)?.environment.name ?? "production";
  const commit = release.commit.slice(0, 7);
  const title = release.kind === "preview" ? t("preview", { branch: release.branch }) : release.kind === "rollback" ? t("rollback", { n: release.rollback_to ?? "?" }) : t("release", { n: release.id });
  const envs = reached(release);
  const active = release.state === "running" || release.state === "waiting_for_user";
  const error = promote.error ?? cancel.error ?? rollback.error;
  const tone = release.state === "waiting_for_user" ? styles.you : styles[release.state];

  return (
    <article className={`${styles.release} ${primary ? styles.releaseActive : ""}`}>
      <div className={styles.releaseHead}>
        <button className={styles.releaseMain} aria-expanded={open} onClick={() => setOpen(!open)}>
          <span className={styles.chev} aria-hidden>
            <Icon name="chev" size={12} />
          </span>
          <span className={styles.releaseText}>
            <span className={styles.releaseTitle}>
              {release.kind === "release" ? title : `${t("release", { n: release.id })} · ${title}`}
            </span>
            <span className={styles.meta}>
              {commit ? `${t("from", { commit, branch: release.branch })} · ` : ""}
              {t("started", { when: ago(release.created_ms) })}
              {envs.length > 0 && ` · ${t("reached", { envs: envs.join(", ") })}`}
            </span>
          </span>
        </button>
        <span className={`${styles.state} ${tone}`}>{t(release.state)}</span>
      </div>
      {release.error && <p className={styles.error}>{release.error}</p>}
      {release.state === "waiting_for_user" && <p className={styles.ready}>{t("readyFor", { env: prod })}</p>}
      {(active || canRollBack(release, view)) && (
        <div className={styles.actions}>
          {release.state === "waiting_for_user" && (
            <Button kind="primary" onClick={() => setConfirm("promote")} disabled={promote.isPending}>
              {t("promote", { env: prod })}
            </Button>
          )}
          {active && (
            <Button kind="ghost" onClick={() => cancel.mutate(undefined)} disabled={cancel.isPending}>
              {t("cancel")}
            </Button>
          )}
          {canRollBack(release, view) && (
            <Button onClick={() => setConfirm("rollback")} disabled={rollback.isPending}>
              {t("rollBack")}
            </Button>
          )}
        </div>
      )}
      {error && <Notice onDismiss={() => (promote.reset(), cancel.reset(), rollback.reset())}>{error.message}</Notice>}
      {open && (
        <div className={styles.releaseBody}>
          <Steps release={release} />
          <section className={styles.noteBox}>
            <div className={styles.noteHead}>
              <h3 className={styles.sectionTitle}>{t("note")}</h3>
              <Button kind="ghost" onClick={() => setEditing(!editing)}>
                {editing ? t("doneEditing") : t("edit")}
              </Button>
            </div>
            {editing ? <NoteEditor repo={repo} release={release} /> : release.note.trim() ? <Markdown reading text={release.note} /> : <p className={styles.hint}>{t("noNote")}</p>}
          </section>
        </div>
      )}
      {confirm === "promote" && (
        <ConfirmDialog
          title={t("promoteTitle", { n: release.id, env: prod })}
          action={t("promoteAction", { env: prod })}
          busy={promote.isPending}
          onConfirm={() => promote.mutate(undefined, { onSettled: () => setConfirm(null) })}
          onClose={() => setConfirm(null)}
        >
          {t("promoteBody", { env: prod, commit })}
        </ConfirmDialog>
      )}
      {confirm === "rollback" && (
        <ConfirmDialog
          title={t("rollTitle", { n: release.id, env: prod })}
          action={t("rollAction", { env: prod })}
          danger
          busy={rollback.isPending}
          onConfirm={() => rollback.mutate(undefined, { onSettled: () => setConfirm(null) })}
          onClose={() => setConfirm(null)}
        >
          {t("rollBody", { env: prod, commit, n: release.id })}
        </ConfirmDialog>
      )}
    </article>
  );
}
