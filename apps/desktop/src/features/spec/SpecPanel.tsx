import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import styles from "./Spec.module.css";
import { useApproveSpec } from "./useApproveSpec";

export function SpecPanel({ repo, feature }: { repo: string; feature: FeatureView }) {
  const client = useQueryClient();
  const [body, setBody] = useState(feature.spec);
  const [state, setState] = useState<"saved" | "editing" | "saving">("saved");
  const timer = useRef<number | undefined>(undefined);
  const approve = useApproveSpec(repo, feature.id);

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
          <Button kind="primary" icon={<Icon name="check" size={14} />} onClick={() => void flushAndApprove()} disabled={approve.isPending || !body.trim()}>
            {approve.isPending ? "Approving…" : "Approve spec"}
          </Button>
        )}
      </div>
      {feature.spec_approved ? (
        <div className={styles.approved}>
          <Icon name="check" size={14} />
          Approved — the agent builds against this. Saved to threadline/specs/{feature.id}.md
        </div>
      ) : (
        <span className={styles.help}>
          Write what it should do and how you’ll know it works. Approving locks the spec and lets the agent start.
        </span>
      )}
      <label htmlFor="spec-body" style={{ position: "absolute", width: 1, height: 1, overflow: "hidden" }}>
        Spec
      </label>
      <textarea
        id="spec-body"
        className={styles.editor}
        value={body}
        readOnly={feature.spec_approved}
        onChange={(e) => onChange(e.target.value)}
      />
      {(save.error || approve.error) && <Notice>{(save.error ?? approve.error)?.message ?? ""}</Notice>}
    </div>
  );
}
