import type { BlockerView, FixAction, MapRun, Probe } from "@threadline/api-client";

export type Phase = "ask" | "fixing" | "failed" | "stuck" | "cleared";

/** Where a card is: asking, a fix under way, the fix failed or never took, or the blocker is gone. */
export function phase(v: BlockerView, now: number): Phase {
  if (v.cleared) return "cleared";
  const f = v.fixing;
  if (!f) return "ask";
  if (f.running) return "fixing";
  if (f.ok === false) return "failed";
  if (!v.blocker.probe) return f.ok === true ? "cleared" : "fixing";
  return now - f.started_ms < v.wait_s * 1000 ? "fixing" : "stuck";
}

export function seconds(from: number, now: number): number {
  return Math.max(0, Math.round((now - from) / 1000));
}

/** What a fix runs or opens, as the card shows it before the person presses it. */
export function shows(a: FixAction): string {
  switch (a.kind) {
    case "command":
    case "copy":
      return a.command;
    case "open_app":
      return `open -a "${a.app}"`;
    case "url":
      return a.url;
  }
}

/** The text a run's cards are found in: its output and what its failed steps said. */
export function runText(run: MapRun): string {
  return [run.output, ...run.steps.filter((s) => s.status === "fail").map((s) => s.detail)].filter(Boolean).join("\n");
}

/** What a cloud provider that isn't ready needs on this Mac, when it is something a card can fix: Docker, which runs here. */
export function providerProbe(p: { id: string; ready: boolean }): Probe | null {
  return !p.ready && p.id === "docker" ? { kind: "docker" } : null;
}
