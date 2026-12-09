import type { FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useBranchStatus, useSendConflicts, useUpdateBranch } from "./api";
import styles from "./BehindBar.module.css";

const text: Dict<
  | "behindOne" | "behind" | "update" | "updating" | "offline" | "busy" | "label" | "conflictsOne" | "conflicts" | "undone" | "sendAgent" | "updated"
> = {
  en: {
    behindOne: "{n} commit behind {from}",
    behind: "{n} commits behind {from}",
    update: "Update",
    updating: "Updating…",
    offline: " · couldn’t reach origin, counted from the last fetch",
    busy: "Wait for the agent to finish first.",
    label: "Branch status",
    conflictsOne: "{n} file conflicts with {from}: {files}.",
    conflicts: "{n} files conflict with {from}: {files}.",
    undone: "Nothing changed; the merge was undone.",
    sendAgent: "Send to the agent",
    updated: "Up to date with {from}.",
  },
  ko: {
    behindOne: "{from}보다 커밋 {n}개 뒤처짐",
    behind: "{from}보다 커밋 {n}개 뒤처짐",
    update: "업데이트",
    updating: "업데이트하는 중…",
    offline: " · origin 연결 실패, 마지막 fetch 기준",
    busy: "에이전트 작업이 끝난 뒤에 할 수 있어요.",
    label: "브랜치 상태",
    conflictsOne: "{from}와 충돌하는 파일 {n}개: {files}.",
    conflicts: "{from}와 충돌하는 파일 {n}개: {files}.",
    undone: "병합을 되돌려서 바뀐 건 없어요.",
    sendAgent: "에이전트에게 보내기",
    updated: "{from}의 최신 상태예요.",
  },
};

/** "N commits behind main · Update" for a feature whose branch fell behind the one it started from. */
export function BehindBar({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const status = useBranchStatus(repo, feature);
  const update = useUpdateBranch(repo, feature.id);
  const send = useSendConflicts(repo, feature.id);
  const s = status.data;
  const conflicts = update.data?.conflicts ?? [];
  const justUpdated = update.isSuccess && conflicts.length === 0;
  if (!s || (s.behind === 0 && conflicts.length === 0 && !justUpdated && !update.error)) return null;
  const busy = !!feature.last_run?.running || !!feature.checks?.running;
  return (
    <section className={styles.bar} aria-label={t("label")}>
      {s.behind > 0 && (
        <div className={styles.row}>
          <Icon name="branch" size={14} color="var(--tl-you)" />
          <span className={styles.text}>
            {t.plural(s.behind, "behindOne", "behind", { from: s.from })}
            {!s.fetched && <span className={styles.muted}>{t("offline")}</span>}
          </span>
          <Button disabled={busy || update.isPending} title={busy ? t("busy") : undefined} onClick={() => update.mutate()}>
            {update.isPending ? t("updating") : t("update")}
          </Button>
        </div>
      )}
      {justUpdated && s.behind === 0 && <p className={styles.ok}>{t("updated", { from: s.from })}</p>}
      {conflicts.length > 0 && (
        <div className={styles.conflicts} role="alert">
          <span className={styles.text}>
            {t.plural(conflicts.length, "conflictsOne", "conflicts", { from: s.from, files: conflicts.join(", ") })} {t("undone")}
          </span>
          <Button
            kind="primary"
            icon={<Icon name="agents" size={13} />}
            disabled={busy || send.isPending}
            onClick={() => send.mutate(conflicts, { onSuccess: () => update.reset() })}
          >
            {t("sendAgent")}
          </Button>
        </div>
      )}
      {update.error && <Notice onDismiss={() => update.reset()}>{update.error.message}</Notice>}
      {send.error && <Notice onDismiss={() => send.reset()}>{send.error.message}</Notice>}
    </section>
  );
}
