import type { FeatureView } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { savedMethod, usePrAction } from "./api";
import { MergeQueueLine } from "./MergeQueueLine";
import { openLinked } from "./merge";
import styles from "./Ship.module.css";

const text: Dict<"title" | "body" | "merge" | "auto" | "confirm" | "undo"> = {
  en: {
    title: "Pull requests left to merge",
    body: "{names} still have an open pull request.",
    merge: "Merge the rest",
    auto: "Merge when checks pass",
    confirm: "Merge the pull requests that are left?",
    undo: "Merges {names} in this order. This can’t be undone from here.",
  },
  ko: {
    title: "아직 병합하지 않은 PR",
    body: "{names}의 PR이 아직 열려 있어요.",
    merge: "남은 PR 병합",
    auto: "점검 통과 시 병합",
    confirm: "남은 PR을 병합할까요?",
    undo: "{names} 순서로 병합해요. 여기서는 되돌릴 수 없어요.",
  },
};

/** The home repository's pull request has landed, or there never was one, and others are still open. */
export function RestMerge({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const [asking, setAsking] = useState(false);
  const action = usePrAction(repo, feature.id, feature.shipped?.url ?? null);
  const open = openLinked(feature);
  const s = feature.shipped;
  if (open.length === 0 || !s || s.stale || (s.url && s.merged_ms == null)) return null;
  const names = open.map((l) => l.name).join(", ");
  const run = (auto: boolean) => action.mutate({ kind: "merge", method: savedMethod(repo) ?? "squash", auto }, { onSettled: () => setAsking(false) });
  const queued = feature.merge_queue?.running;
  return (
    <section className={styles.card} aria-label={t("title")}>
      <h3 className={styles.cardTitle}>{t("title")}</h3>
      <p className={styles.help}>{t("body", { names })}</p>
      {queued ? (
        <MergeQueueLine feature={feature} busy={action.isPending} onStop={() => action.mutate({ kind: "auto_off" })} />
      ) : (
        <div className={styles.mergeRow}>
          <span className={styles.mergeActions}>
            {open.some((l) => l.shipped?.pending) && (
              <Button disabled={action.isPending} onClick={() => run(true)}>
                {t("auto")}
              </Button>
            )}
            <Button disabled={action.isPending} onClick={() => setAsking(true)}>
              {t("merge")}
            </Button>
          </span>
        </div>
      )}
      {(action.error || feature.merge_queue?.error) && <Notice>{action.error?.message ?? feature.merge_queue?.error ?? ""}</Notice>}
      {asking && (
        <ConfirmDialog title={t("confirm")} action={t("merge")} busy={action.isPending} onConfirm={() => run(false)} onClose={() => setAsking(false)}>
          <p>{t("undo", { names })}</p>
        </ConfirmDialog>
      )}
    </section>
  );
}
