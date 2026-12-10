import { Icon } from "./Icon";
import styles from "./Thread.module.css";

export type KnotState = "done" | "active" | "needs_you" | "failed" | "waiting" | "skipped";

const sizes = { 16: styles.s16, 20: styles.s20, 24: styles.s24 } as const;

export function Knot({ state, size = 20 }: { state: KnotState; size?: 16 | 20 | 24 }) {
  const cls = `${styles.knot} ${sizes[size]} ${styles[state]}`;
  if (state === "done" || state === "failed") {
    return (
      <span className={cls}>
        <Icon name={state === "done" ? "check" : "x"} size={Math.round(size * 0.6)} color="var(--tl-panel)" />
      </span>
    );
  }
  return <span className={cls}>{(state === "active" || state === "needs_you") && <span className={styles.core} />}</span>;
}

export function MiniThread({ states, label }: { states: KnotState[]; label: string }) {
  return (
    <span role="img" aria-label={label} className={styles.mini}>
      {states.map((s, i) => (
        <span key={i} className={styles.mini}>
          {i > 0 && <span className={`${styles.link} ${states[i - 1] === "done" ? styles.linkDone : ""}`} />}
          <span className={`${styles.bead} ${styles[s]}`} />
        </span>
      ))}
    </span>
  );
}
