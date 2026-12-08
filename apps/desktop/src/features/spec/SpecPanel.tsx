import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import styles from "./Spec.module.css";
import { Questions } from "./Questions";
import { useApproveSpec } from "./useApproveSpec";

export function SpecPanel({ repo, feature }: { repo: string; feature: FeatureView }) {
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
        <h2 className={styles.title}>Spec</h2>
        {!feature.spec_approved && (
          <span className={styles.saved} aria-live="polite">
            {state === "saved" ? "Saved" : state === "saving" ? "Saving…" : "Editing"}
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
            {feature.reviewing ? "Reviewing…" : feature.questions.length > 0 ? "Review again" : "Ask the agent to review"}
          </Button>
        )}
        {!feature.spec_approved && (
          <Button kind="primary" icon={<Icon name="check" size={14} />} onClick={() => void flushAndApprove()} disabled={approve.isPending || !body.trim() || blocked}>
            {approve.isPending ? "Approving…" : "Approve spec"}
          </Button>
        )}
      </div>
      {feature.spec_approved ? (
        <div className={styles.approved}>
          <Icon name="check" size={14} />
          Approved. Designs and the build follow this, and it is committed as threadline/specs/{feature.id}.md when you ship.
        </div>
      ) : feature.reviewing ? (
        <span className={styles.reviewing} role="status">
          <span className={styles.pulse} />
          The agent is reading the spec and the code. Its questions appear here.
        </span>
      ) : (
        <span className={styles.help}>
          {openQuestions > 0
            ? "Answer the questions below to approve."
            : "Write what it should do and how you’ll know it’s done. Ask the agent to review it for gaps, then approve to let it start."}
        </span>
      )}
      {!feature.spec_approved && <Questions repo={repo} feature={feature} />}
      {feature.questions.length > 0 && openQuestions === 0 && !feature.spec_approved && !feature.reviewing && feature.last_run && (
        <span className={styles.help}>The agent had no more questions.</span>
      )}
      <label htmlFor="spec-body" className="tl-sr-only">
        Spec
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
