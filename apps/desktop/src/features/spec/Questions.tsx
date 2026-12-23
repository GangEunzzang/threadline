import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureView, type QuestionView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./Spec.module.css";

const text: Dict<"suggested" | "ownPh" | "yourAnswer" | "answer" | "label" | "openOne" | "open" | "allAnswered" | "decisions"> = {
  en: {
    suggested: "Suggested",
    ownPh: "Or write your own answer",
    yourAnswer: "Your answer to: {q}",
    answer: "Answer",
    label: "Questions from the agent",
    openOne: "{n} question from the agent",
    open: "{n} questions from the agent",
    allAnswered: "All questions answered",
    decisions: "Answers are added to the spec under Decisions.",
  },
  ko: {
    suggested: "추천",
    ownPh: "또는 직접 답을 적어 주세요",
    yourAnswer: "내 답: {q}",
    answer: "답하기",
    label: "에이전트의 질문",
    openOne: "에이전트의 질문 {n}개",
    open: "에이전트의 질문 {n}개",
    allAnswered: "질문에 모두 답했어요",
    decisions: "답은 스펙의 결정 항목에 들어가요.",
  },
};

function Card({ repo, feature, q, settled }: { repo: string; feature: FeatureView; q: QuestionView; settled: boolean }) {
  const t = useT(text);
  const client = useQueryClient();
  const [other, setOther] = useState("");
  const answer = useMutation({
    mutationFn: (text: string) => call("spec.answer", { repo, id: feature.id, question: q.id, answer: text }),
    onSuccess: (view) => client.setQueryData(keys.feature(repo, feature.id), view),
  });
  if (q.answer && !settled) {
    const own = !q.options.includes(q.answer);
    return (
      <li className={styles.question} data-answered>
        <span className={styles.questionText}>{q.question}</span>
        <span className={styles.options}>
          {q.options.map((o) => (
            <span key={o} className={o === q.answer ? styles.optionPicked : styles.optionPassed} aria-current={o === q.answer || undefined}>
              {o === q.answer && <Icon name="check" size={12} />}
              {o}
            </span>
          ))}
        </span>
        <span className={own ? styles.ownAnswer : styles.ownEmpty}>
          {own && <Icon name="check" size={12} />}
          {own ? q.answer : ""}
        </span>
      </li>
    );
  }
  if (q.answer) {
    return (
      <li className={styles.answered}>
        <Icon name="check" size={12} />
        <span>
          {q.question} <strong>{q.answer}</strong>
        </span>
      </li>
    );
  }
  return (
    <li className={styles.question}>
      <span className={styles.questionText}>{q.question}</span>
      <span className={styles.options}>
        {q.options.map((o, i) => (
          <button key={o} className={i === 0 ? styles.optionFirst : styles.option} disabled={answer.isPending} onClick={() => answer.mutate(o)}>
            {o}
            {i === 0 && <span className={styles.recommended}>{t("suggested")}</span>}
          </button>
        ))}
      </span>
      <form
        className={styles.other}
        onSubmit={(e) => {
          e.preventDefault();
          if (other.trim()) answer.mutate(other);
        }}
      >
        <input className={styles.otherInput} value={other} onChange={(e) => setOther(e.target.value)} placeholder={t("ownPh")} aria-label={t("yourAnswer", { q: q.question })} />
        {other.trim() && (
          <Button type="submit" disabled={answer.isPending}>
            {t("answer")}
          </Button>
        )}
      </form>
      {answer.error && <Notice onDismiss={() => answer.reset()}>{answer.error.message}</Notice>}
    </li>
  );
}

export function Questions({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const open = feature.questions.filter((q) => !q.answer).length;
  const [settled] = useState(() => new Set(feature.questions.filter((q) => q.answer).map((q) => q.id)));
  if (feature.questions.length === 0) return null;
  return (
    <section className={styles.questions} aria-label={t("label")}>
      <h3 className={styles.questionsTitle} data-open={open > 0}>{open > 0 ? t.plural(open, "openOne", "open") : t("allAnswered")}</h3>
      <ul className={styles.questionList} data-quoted>
        {feature.questions.map((q) => (
          <Card key={q.id} repo={repo} feature={feature} q={q} settled={settled.has(q.id)} />
        ))}
      </ul>
      {open > 0 && <p className={styles.help}>{t("decisions")}</p>}
    </section>
  );
}
