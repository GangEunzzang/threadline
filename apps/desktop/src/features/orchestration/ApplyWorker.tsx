import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import styles from "./Workers.module.css";

const text: Dict<"review" | "apply" | "empty" | "applied" | "body"> = {
  en: {
    review: "Review changes", apply: "Apply to lead", empty: "The worker has no changes.", applied: "Applied to the lead’s worktree.",
    body: "Apply the reviewed diff to the lead’s worktree. Git checks whether it fits before writing.",
  },
  ko: {
    review: "변경 검토", apply: "리드에 적용", empty: "워커가 바꾼 내용이 없어요.", applied: "리드의 작업 폴더에 적용했어요.",
    body: "검토한 변경을 리드의 작업 폴더에 적용해요. Git이 적용 가능한지 확인한 뒤 파일을 반영해요.",
  },
};

export function ApplyWorker({ repo, parent, worker }: { repo: string; parent: FeatureId; worker: FeatureId }) {
  const t = useT(text);
  const client = useQueryClient();
  const [open, setOpen] = useState(false);
  const preview = useMutation({
    mutationFn: () => call("worker.changes", { repo, parent, worker }),
    onSuccess: (data) => setOpen(!!data.diff),
  });
  const apply = useMutation({
    mutationFn: (snapshot: string) => call("worker.apply", { repo, parent, worker, snapshot }),
    onSuccess: (view) => {
      client.setQueryData(keys.feature(repo, parent), view);
      void client.invalidateQueries({ queryKey: keys.thread(repo, parent) });
      void client.invalidateQueries({ queryKey: keys.features(repo) });
      void client.invalidateQueries({ queryKey: keys.workers(repo, parent) });
      setOpen(false);
    },
  });

  return (
    <div className={styles.workerAction}>
      {preview.error && <Notice>{preview.error.message}</Notice>}
      {preview.data && !preview.data.diff && <span className={styles.meta}>{t("empty")}</span>}
      {apply.isSuccess && <span className={styles.meta} role="status">{t("applied")}</span>}
      <Button kind="ghost" disabled={preview.isPending || apply.isPending} onClick={() => { apply.reset(); preview.mutate(); }}>{t("review")}</Button>
      {open && preview.data && (
        <ConfirmDialog title={t("review")} action={t("apply")} busy={apply.isPending} onClose={() => setOpen(false)} onConfirm={() => apply.mutate(preview.data.snapshot)}>
          <p>{t("body")}</p>
          <pre className={styles.patch} data-selectable>{preview.data.diff}</pre>
          {apply.error && <Notice>{apply.error.message}</Notice>}
        </ConfirmDialog>
      )}
    </div>
  );
}
