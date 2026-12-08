import { Icon } from "./Icon";

export type KnotState = "done" | "active" | "needs_you" | "failed" | "waiting" | "skipped";

const color: Record<KnotState, string> = {
  done: "var(--tl-ok)",
  active: "var(--tl-accent)",
  needs_you: "var(--tl-you)",
  failed: "var(--tl-bad)",
  waiting: "var(--tl-line-strong)",
  skipped: "var(--tl-line-strong)",
};

export function Knot({ state, size = 20 }: { state: KnotState; size?: number }) {
  const c = color[state];
  if (state === "done") {
    return (
      <span style={{ width: size, height: size, borderRadius: "50%", background: c, display: "grid", placeItems: "center", flex: "none" }}>
        <Icon name="check" size={size * 0.6} color="var(--tl-panel)" />
      </span>
    );
  }
  if (state === "failed") {
    return (
      <span style={{ width: size, height: size, borderRadius: "50%", background: c, display: "grid", placeItems: "center", flex: "none" }}>
        <Icon name="x" size={size * 0.6} color="var(--tl-panel)" />
      </span>
    );
  }
  const filled = state === "active" || state === "needs_you";
  return (
    <span
      style={{
        width: size,
        height: size,
        borderRadius: "50%",
        border: `2px ${state === "skipped" ? "dashed" : "solid"} ${c}`,
        background: "var(--tl-panel)",
        display: "grid",
        placeItems: "center",
        flex: "none",
      }}
    >
      {filled && <span style={{ width: size * 0.4, height: size * 0.4, borderRadius: "50%", background: c }} />}
    </span>
  );
}

export function MiniThread({ states, label }: { states: KnotState[]; label: string }) {
  return (
    <span role="img" aria-label={label} style={{ display: "inline-flex", alignItems: "center" }}>
      {states.map((s, i) => (
        <span key={i} style={{ display: "inline-flex", alignItems: "center" }}>
          {i > 0 && <span style={{ width: 12, height: 2, background: states[i - 1] === "done" ? "var(--tl-ok)" : "var(--tl-line-strong)" }} />}
          <span
            style={{
              width: 7,
              height: 7,
              borderRadius: "50%",
              background: s === "waiting" || s === "skipped" ? "var(--tl-panel)" : color[s],
              border: s === "waiting" || s === "skipped" ? "1.5px solid var(--tl-line-strong)" : "none",
            }}
          />
        </span>
      ))}
    </span>
  );
}
