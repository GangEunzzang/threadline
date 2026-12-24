import type { FeatureView, MergeStyle, PrStatus } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { Notice } from "../../shared/Notice";
import { useT, type Dict } from "../../shared/i18n";
import { saveMethod, savedMethod, usePrAction } from "./api";
import { allowedMethods, mergeBlock, offerAutoMerge, openLinked, pickMethod } from "./merge";
import { MergeQueueLine } from "./MergeQueueLine";
import styles from "./Ship.module.css";
import { HOST_LABEL } from "../../shared/hosts";

const text: Dict<
  | "squash" | "merge" | "rebase" | "method" | "mergeNow" | "auto" | "autoOn" | "autoOff" | "confirm" | "cancel" | "draft" | "ready"
  | "stale" | "conflicts" | "working" | "merging" | "confirmAll"
> = {
  en: {
    squash: "Squash and merge",
    merge: "Merge commit",
    rebase: "Rebase and merge",
    method: "How to merge",
    mergeNow: "Merge",
    auto: "Merge when checks pass",
    autoOn: "{host} merges this when checks pass · {method}",
    autoOff: "Turn off",
    confirm: "{method} into {base} on {host}? This can’t be undone from here.",
    cancel: "Cancel",
    draft: "This pull request is a draft. {host} won’t merge it until it’s ready for review.",
    ready: "Ready for review",
    stale: "The feature changed after the last push. Push the changes first.",
    conflicts: "It conflicts with {base}. Update the branch, then push again.",
    working: "Working…",
    merging: "Merging…",
    confirmAll: "{method} {n} pull requests on {host}, one repository after another? This can’t be undone from here.",
  },
  ko: {
    squash: "스쿼시 병합",
    merge: "병합 커밋",
    rebase: "리베이스 병합",
    method: "병합 방식",
    mergeNow: "병합",
    auto: "점검 통과 시 병합",
    autoOn: "점검 통과 시 {host}에서 병합 · {method}",
    autoOff: "끄기",
    confirm: "{host}에서 {base}에 {method}할까요? 여기서는 되돌릴 수 없어요.",
    cancel: "취소",
    draft: "초안 PR이에요. 리뷰 준비 전에는 {host}에서 병합하지 않아요.",
    ready: "리뷰 준비 완료",
    stale: "마지막 푸시 뒤에 기능이 바뀌었어요. 먼저 변경을 푸시해 주세요.",
    conflicts: "{base}와(과) 충돌해요. 브랜치를 업데이트한 뒤 다시 푸시해 주세요.",
    working: "처리하는 중…",
    merging: "병합하는 중…",
    confirmAll: "{host}에서 PR {n}개를 저장소 순서대로 {method}할까요? 여기서는 되돌릴 수 없어요.",
  },
};

export function MergeControls({ repo, feature, status }: { repo: string; feature: FeatureView; status: PrStatus }) {
  const t = useT(text);
  const action = usePrAction(repo, feature.id, feature.shipped?.url ?? null);
  const [chosen, setChosen] = useState<MergeStyle | null>(() => savedMethod(repo));
  const [confirming, setConfirming] = useState(false);
  if (status.state.toUpperCase() !== "OPEN") return null;
  const method = pickMethod(chosen, status);
  const block = mergeBlock(status, feature);
  const others = openLinked(feature);
  const offerAuto = offerAutoMerge(status) || (status.auto_merge_allowed && !status.draft && others.some((l) => l.shipped?.pending));
  const busy = action.isPending;
  const base = status.base || feature.shipped?.target || "main";
  const host = HOST_LABEL[status.host];
  const choose = (m: MergeStyle) => {
    setChosen(m);
    saveMethod(repo, m);
  };
  const run = (auto: boolean) => {
    saveMethod(repo, method);
    action.mutate({ kind: "merge", method, auto }, { onSettled: () => setConfirming(false) });
  };

  return (
    <div className={styles.merge}>
      {status.draft ? (
        <div className={styles.mergeRow}>
          <span className={styles.help}>{t("draft", { host })}</span>
          <Button disabled={busy || block === "stale"} onClick={() => action.mutate({ kind: "ready" })}>
            {busy ? t("working") : t("ready")}
          </Button>
        </div>
      ) : feature.merge_queue?.running ? (
        <MergeQueueLine feature={feature} busy={busy} onStop={() => action.mutate({ kind: "auto_off" })} />
      ) : status.auto_merge ? (
        <div className={styles.mergeRow}>
          <span className={styles.autoOn}>{t("autoOn", { method: t(status.auto_merge), host })}</span>
          <Button kind="ghost" disabled={busy} onClick={() => action.mutate({ kind: "auto_off" })}>
            {busy ? t("working") : t("autoOff")}
          </Button>
        </div>
      ) : confirming ? (
        <div className={styles.mergeRow} role="group" aria-label={t("mergeNow")}>
          <span className={styles.confirmText}>{others.length ? t("confirmAll", { method: t(method), n: others.length + 1, host }) : t("confirm", { method: t(method), base, host })}</span>
          <Button kind="ghost" disabled={busy} onClick={() => setConfirming(false)} autoFocus>
            {t("cancel")}
          </Button>
          <Button kind="primary" disabled={busy} onClick={() => run(false)}>
            {busy ? t("merging") : t("mergeNow")}
          </Button>
        </div>
      ) : (
        <div className={styles.mergeRow}>
          <select className={styles.methodSelect} aria-label={t("method")} value={method} disabled={busy} onChange={(e) => choose(e.target.value as MergeStyle)}>
            {allowedMethods(status).map((m) => (
              <option key={m} value={m}>
                {t(m)}
              </option>
            ))}
          </select>
          <span className={styles.mergeActions}>
            {offerAuto && (
              <Button disabled={busy || !!block} onClick={() => run(true)}>
                {busy && action.variables?.kind === "merge" && action.variables.auto ? t("working") : t("auto")}
              </Button>
            )}
            <Button disabled={busy || !!block} onClick={() => setConfirming(true)}>
              {t("mergeNow")}
            </Button>
          </span>
        </div>
      )}
      {block && block !== "draft" && <p className={styles.blocked}>{t(block, { base })}</p>}
      {!action.error && feature.merge_queue?.error && <Notice>{feature.merge_queue.error}</Notice>}
      {action.error && <Notice onDismiss={() => action.reset()}>{action.error.message}</Notice>}
    </div>
  );
}
