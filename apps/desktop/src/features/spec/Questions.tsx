import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureView, type QuestionView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import styles from "./Spec.module.css";

function Card({ repo, feature, q }: { repo: string; feature: FeatureView; q: QuestionView }) {
  const client = useQueryClient();
  const [other, setOther] = useState("");
  const answer = useMutation({
    mutationFn: (text: string) => call("spec.answer", { repo, id: feature.id, question: q.id, answer: text }),
    onSuccess: (view) => client.setQueryData(keys.feature(repo, feature.id), view),
  });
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
            {i === 0 && <span className={styles.recommended}>Suggested</span>}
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
        <input className={styles.otherInput} value={other} onChange={(e) => setOther(e.target.value)} placeholder="Or write your own answer" aria-label={`Your answer to: ${q.question}`} />
        {other.trim() && (
          <Button type="submit" disabled={answer.isPending}>
            Answer
          </Button>
        )}
      </form>
      {answer.error && <Notice onDismiss={() => answer.reset()}>{answer.error.message}</Notice>}
    </li>
  );
}

export function Questions({ repo, feature }: { repo: string; feature: FeatureView }) {
  const open = feature.questions.filter((q) => !q.answer).length;
  if (feature.questions.length === 0) return null;
  return (
    <section className={styles.questions} aria-label="Questions from the agent">
      <h3 className={styles.questionsTitle}>{open > 0 ? `${open} question${open === 1 ? "" : "s"} from the agent` : "All questions answered"}</h3>
      <ul className={styles.questionList}>
        {feature.questions.map((q) => (
          <Card key={q.id} repo={repo} feature={feature} q={q} />
        ))}
      </ul>
      {open > 0 && <p className={styles.help}>Answers are added to the spec under Decisions.</p>}
    </section>
  );
}
