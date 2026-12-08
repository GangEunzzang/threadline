import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./Spec.module.css";
import { Questions } from "./Questions";
import { useApproveSpec } from "./useApproveSpec";

const text: Dict<
  | "spec" | "saved" | "saving" | "editing" | "reviewing" | "reviewAgain" | "askReview" | "approving" | "approve"
  | "approved" | "readingSpec" | "answerFirst" | "help" | "noMore"
> = {
  en: {
    spec: "Spec",
    saved: "Saved",
    saving: "Saving…",
    editing: "Editing",
    reviewing: "Reviewing…",
    reviewAgain: "Review again",
    askReview: "Ask the agent to review",
    approving: "Approving…",
    approve: "Approve spec",
    approved: "Approved. Designs and the build follow this, and it is committed as threadline/specs/{id}.md when you ship.",
    readingSpec: "The agent is reading the spec and the code. Its questions appear here.",
    answerFirst: "Answer the questions below to approve.",
    help: "Write what it should do and how you’ll know it’s done. Ask the agent to review it for gaps, then approve to let it start.",
    noMore: "The agent had no more questions.",
  },
  ko: {
    spec: "스펙",
    saved: "저장됨",
    saving: "저장 중…",
    editing: "고치는 중",
    reviewing: "검토 중…",
    reviewAgain: "다시 검토",
    askReview: "에이전트에게 검토 요청",
    approving: "승인 중…",
    approve: "스펙 승인",
    approved: "승인했어요. 디자인과 빌드가 이 스펙을 따르고, 출시할 때 threadline/specs/{id}.md로 커밋돼요.",
    readingSpec: "에이전트가 스펙과 코드를 읽고 있어요. 질문이 생기면 여기에 나와요.",
    answerFirst: "아래 질문에 답하면 승인할 수 있어요.",
    help: "무엇을 해야 하는지, 언제 다 됐다고 볼지 적어 주세요. 에이전트에게 빠진 곳을 검토받은 뒤 승인하면 작업을 시작해요.",
    noMore: "에이전트의 질문이 더 없어요.",
  },
};

export function SpecPanel({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const client = useQueryClient();
  const [body, setBody] = useState(feature.spec);
  const [state, setState] = useState<"saved" | "editing" | "saving">("saved");
  const timer = useRef<number | undefined>(undefined);
  const approve = useApproveSpec(repo, feature.id);
  const [synced, setSynced] = useState(feature.spec);
  if (feature.spec !== synced && state === "saved") {
    setSynced(feature.spec);
    setBody(feature.spec);
  }
  const review = useMutation({
    mutationFn: () => call("spec.review", { repo, id: feature.id }),
    onSuccess: (view) => client.setQueryData(keys.feature(repo, feature.id), view),
  });
  const openQuestions = feature.questions.filter((q) => !q.answer).length;
  const blocked = openQuestions > 0 || feature.reviewing;

  const save = useMutation({
    mutationFn: (text: string) => call("spec.edit", { repo, id: feature.id, body: text }),
    onMutate: () => setState("saving"),
    onSuccess: (view) => {
      client.setQueryData(keys.feature(repo, feature.id), view);
      setState("saved");
    },
    onError: () => setState("editing"),
  });

  useEffect(() => () => window.clearTimeout(timer.current), []);

  const onChange = (text: string) => {
    setBody(text);
    setState("editing");
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => save.mutate(text), 600);
  };

  const flushAndApprove = async () => {
    window.clearTimeout(timer.current);
    if (body !== feature.spec) await save.mutateAsync(body);
    approve.mutate();
  };

  return (
    <div className={styles.panel}>
      <div className={styles.head}>
        <h2 className={styles.title}>{t("spec")}</h2>
        {!feature.spec_approved && (
          <span className={styles.saved} aria-live="polite">
            {state === "saved" ? t("saved") : state === "saving" ? t("saving") : t("editing")}
          </span>
        )}
        {!feature.spec_approved && (
          <Button
            icon={<Icon name="agents" size={13} />}
            disabled={feature.reviewing || review.isPending || !!feature.last_run?.running}
            onClick={() => {
              window.clearTimeout(timer.current);
              const pending = body !== feature.spec ? save.mutateAsync(body) : Promise.resolve(null);
              void pending.then(() => review.mutate());
            }}
          >
            {feature.reviewing ? t("reviewing") : feature.questions.length > 0 ? t("reviewAgain") : t("askReview")}
          </Button>
        )}
        {!feature.spec_approved && (
          <Button kind="primary" icon={<Icon name="check" size={14} />} onClick={() => void flushAndApprove()} disabled={approve.isPending || !body.trim() || blocked}>
            {approve.isPending ? t("approving") : t("approve")}
          </Button>
        )}
      </div>
      {feature.spec_approved ? (
        <div className={styles.approved}>
          <Icon name="check" size={14} />
          {t("approved", { id: feature.id })}
        </div>
      ) : feature.reviewing ? (
        <span className={styles.reviewing} role="status">
          <span className={styles.pulse} />
          {t("readingSpec")}
        </span>
      ) : (
        <span className={styles.help}>
          {openQuestions > 0
            ? t("answerFirst")
            : t("help")}
        </span>
      )}
      {!feature.spec_approved && <Questions repo={repo} feature={feature} />}
      {feature.questions.length > 0 && openQuestions === 0 && !feature.spec_approved && !feature.reviewing && feature.last_run && (
        <span className={styles.help}>{t("noMore")}</span>
      )}
      <label htmlFor="spec-body" className="tl-sr-only">
        {t("spec")}
      </label>
      <textarea
        id="spec-body"
        className={styles.editor}
        value={body}
        readOnly={feature.spec_approved}
        onChange={(e) => onChange(e.target.value)}
      />
      {(save.error || approve.error || review.error) && <Notice>{(save.error ?? approve.error ?? review.error)?.message ?? ""}</Notice>}
    </div>
  );
}
