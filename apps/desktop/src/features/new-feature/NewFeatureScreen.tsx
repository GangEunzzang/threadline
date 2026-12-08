import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type RepoInfo } from "@threadline/api-client";
import { Button, Icon, Kbd } from "@threadline/ui";
import { useEffect, useRef } from "react";
import { isSendKey } from "../../shared/isSendKey";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { ScreenHeader, screenStyles } from "../../shared/ScreenHeader";
import { useDraft } from "../../shared/useDraft";
import styles from "./NewFeature.module.css";

const STEPS = [
  { name: "Spec", text: "You describe it. Edit the spec, then approve it.", agent: false },
  { name: "Design", text: "Attach mockups. Coming soon — skipped for now.", agent: false },
  { name: "Build", text: "The agent codes on its own branch while you chat.", agent: true },
  { name: "QA", text: "Tests and journeys run. Coming soon.", agent: true },
  { name: "Ship", text: "You approve the merge. Coming soon.", agent: false },
];

export function NewFeatureScreen({ repo }: { repo: RepoInfo }) {
  const go = useRoute((s) => s.go);
  const client = useQueryClient();
  const [text, setText, clear] = useDraft(`new:${repo.path}`);
  const input = useRef<HTMLTextAreaElement>(null);

  useEffect(() => input.current?.focus(), []);

  const create = useMutation({
    mutationFn: () => call("feature.create", { repo: repo.path, description: text }),
    onSuccess: (feature) => {
      clear();
      void client.invalidateQueries({ queryKey: keys.features(repo.path) });
      go({ name: "feature", id: feature.id });
    },
  });

  const submit = () => {
    if (text.trim() && !create.isPending) create.mutate();
  };

  return (
    <>
      <ScreenHeader crumbs={[{ label: "Features", to: { name: "features" } }, { label: "New feature" }]} />
      <div className={screenStyles.body}>
        <div className={styles.wrap}>
          <div className={styles.column}>
            <div className={styles.heading}>
              <h1 className={styles.title}>What do you want to build?</h1>
              <p className={styles.lead}>Describe it like you would to a teammate. The first line becomes the title.</p>
            </div>
            <div className={styles.box}>
              <label htmlFor="idea" style={{ position: "absolute", width: 1, height: 1, overflow: "hidden" }}>
                Describe the feature
              </label>
              <textarea
                id="idea"
                ref={input}
                className={styles.input}
                value={text}
                placeholder={"Let customers pick a reason when they cancel an order\nOps should see which reasons come up most"}
                onChange={(e) => setText(e.target.value)}
                onKeyDown={(e) => {
                  if (isSendKey(e) && (e.metaKey || e.ctrlKey)) {
                    e.preventDefault();
                    submit();
                  }
                }}
              />
              <div className={styles.actions}>
                <span className={styles.hint}>
                  {text ? "Draft saved · " : ""}
                  <Kbd>⌘</Kbd> <Kbd>Enter</Kbd> to start
                </span>
                <Button kind="primary" icon={<Icon name="send" size={14} />} disabled={!text.trim() || create.isPending} onClick={submit}>
                  {create.isPending ? "Starting…" : "Start spec"}
                </Button>
              </div>
            </div>
            {create.error && <Notice onDismiss={() => create.reset()}>{create.error.message}</Notice>}
            <ol className={styles.steps} aria-label="How a feature moves">
              {STEPS.map((s, i) => (
                <li key={s.name} className={styles.step}>
                  <span
                    className={styles.num}
                    style={{
                      background: s.agent ? "var(--tl-accent-soft)" : "var(--tl-you-soft)",
                      color: s.agent ? "var(--tl-accent)" : "var(--tl-you)",
                    }}
                  >
                    {i + 1}
                  </span>
                  <span className={styles.stepName}>{s.name}</span>
                  <span className={styles.stepText}>{s.text}</span>
                  <span className={styles.who} style={{ color: s.agent ? "var(--tl-accent)" : "var(--tl-you)" }}>
                    {s.agent ? "Agent does it" : "You decide"}
                  </span>
                </li>
              ))}
            </ol>
          </div>
        </div>
      </div>
    </>
  );
}
