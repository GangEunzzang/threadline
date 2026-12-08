import type { ReactNode } from "react";

export type Tone = "neutral" | "accent" | "ok" | "bad" | "you";

const tones: Record<Tone, [string, string]> = {
  neutral: ["var(--tl-soft)", "var(--tl-sub)"],
  accent: ["var(--tl-accent-soft)", "var(--tl-accent)"],
  ok: ["var(--tl-ok-soft)", "var(--tl-ok)"],
  bad: ["var(--tl-bad-soft)", "var(--tl-bad)"],
  you: ["var(--tl-you-soft)", "var(--tl-you)"],
};

export function Badge({ tone = "neutral", children }: { tone?: Tone; children: ReactNode }) {
  const [bg, fg] = tones[tone];
  return (
    <span style={{ fontSize: 12, lineHeight: "20px", padding: "0 8px", borderRadius: 10, background: bg, color: fg, whiteSpace: "nowrap" }}>
      {children}
    </span>
  );
}
