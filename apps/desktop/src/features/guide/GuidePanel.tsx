import type { FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useGuide } from "../../shared/guide";
import { GUIDE_URL, ISSUES_URL } from "../../shared/links";
import styles from "./Guide.module.css";
import { STEPS, stepStates, type GuideStep } from "./steps";

type Props = { feature: FeatureView | null; onShow?: (tab: NonNullable<GuideStep["tab"]>) => void; onShortcuts: () => void };

export function GuidePanel({ feature, onShow, onShortcuts }: Props) {
  const setOpen = useGuide((s) => s.setOpen);
  const states = stepStates(feature);
  const done = states.filter((s) => s === "done").length;
  return (
    <aside className={styles.panel} aria-label="Getting started">
      <div className={styles.head}>
        <h2 className={styles.title}>Getting started</h2>
        <button className={styles.close} aria-label="Close the guide" onClick={() => setOpen(false)}>
          <Icon name="x" size={14} />
        </button>
      </div>
      <div className={styles.progress}>
        <span className={styles.track} role="progressbar" aria-valuenow={done} aria-valuemin={0} aria-valuemax={STEPS.length} aria-label="Guide progress">
          <span className={`${styles.fill} ${styles[`fill${done}`]}`} />
        </span>
        <span className={styles.count}>
          {done} of {STEPS.length}
        </span>
      </div>
      <ol className={styles.steps}>
        {STEPS.map((step, i) => {
          const state = states[i];
          return (
            <li key={step.key} className={`${styles.step} ${state === "current" ? styles.current : ""}`} aria-current={state === "current" ? "step" : undefined}>
              <span className={`${styles.mark} ${styles[state ?? "todo"]}`}>{state === "done" ? <Icon name="check" size={12} /> : i + 1}</span>
              <span className={styles.text}>
                <span className={styles.stepTitle}>{step.title}</span>
                <span className={styles.body}>{step.body}</span>
                {state === "current" && step.tab && onShow && (
                  <span>
                    <Button kind="primary" onClick={() => step.tab && onShow(step.tab)}>
                      Show me where
                    </Button>
                  </span>
                )}
              </span>
            </li>
          );
        })}
      </ol>
      <div className={styles.links}>
        <a href={GUIDE_URL} target="_blank" rel="noreferrer">
          <Icon name="docs" size={14} />
          Read the full guide
        </a>
        <button onClick={onShortcuts}>
          <Icon name="agents" size={14} />
          Keyboard shortcuts
        </button>
        <a href={ISSUES_URL} target="_blank" rel="noreferrer">
          <Icon name="branch" size={14} />
          Ask a question or report a problem
        </a>
      </div>
    </aside>
  );
}
