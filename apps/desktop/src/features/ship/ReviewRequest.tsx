import { useMutation } from "@tanstack/react-query";
import { call, type FeatureId, type PrStatus } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import styles from "./Ship.module.css";

const text: Dict<"request" | "reviewer" | "body" | "sent" | "required"> = {
  en: {
    request: "Request review", reviewer: "GitHub username", body: "Request a review of the pushed commit {head}.",
    sent: "Review requested from {reviewer}.", required: "Enter one GitHub username.",
  },
  ko: {
    request: "리뷰 요청", reviewer: "GitHub 사용자 이름", body: "푸시한 커밋 {head}의 리뷰를 요청해요.",
    sent: "{reviewer}에게 리뷰를 요청했어요.", required: "GitHub 사용자 이름 한 개를 입력해 주세요.",
  },
};

export function ReviewRequest({ repo, feature, status, disabled }: { repo: string; feature: FeatureId; status: PrStatus; disabled: boolean }) {
  const t = useT(text);
  const [reviewer, setReviewer] = useState("");
  const [head, setHead] = useState<string | null>(null);
  const [invalid, setInvalid] = useState(false);
  const request = useMutation({
    mutationFn: ({ reviewer, head }: { reviewer: string; head: string }) => call("pr.request_review", { repo, id: feature, reviewer, head }),
    onSuccess: () => setHead(null),
  });

  return (
    <>
      <div className={styles.prAction}>
        {request.isSuccess && <span role="status" className={styles.help}>{t("sent", { reviewer: request.variables.reviewer })}</span>}
        <Button icon={<Icon name="agents" size={14} />} disabled={disabled || request.isPending} onClick={() => {
          request.reset();
          setInvalid(false);
          setHead(status.head);
        }}>{t("request")}</Button>
      </div>
      {head && (
        <ConfirmDialog title={t("request")} action={t("request")} busy={request.isPending} onClose={() => setHead(null)} onConfirm={() => {
          const name = reviewer.trim().replace(/^@/, "");
          if (!/^[a-z\d](?:[a-z\d-]{0,37}[a-z\d])?$/i.test(name)) setInvalid(true);
          else request.mutate({ reviewer: name, head });
        }}>
          <p className={styles.help}>{t("body", { head: head.slice(0, 8) })}</p>
          <label className={styles.reviewLabel}>
            {t("reviewer")}
            <input value={reviewer} spellCheck={false} onChange={(e) => { setReviewer(e.target.value); setInvalid(false); }} />
          </label>
          {invalid && <Notice>{t("required")}</Notice>}
          {request.error && <Notice>{request.error.message}</Notice>}
        </ConfirmDialog>
      )}
    </>
  );
}
