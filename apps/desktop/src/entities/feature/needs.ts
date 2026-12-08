import type { FeatureView } from "@threadline/api-client";

export type NeedTab = "spec" | "design" | "changes" | "checks" | "ship";
export type Need = { kind: "approve" | "decide" | "failed" | "ready"; text: string; action: string; tab: NeedTab; chat?: boolean };

const status = (f: FeatureView, id: string) => f.stages.find((s) => s.id === id);

/** What a feature is waiting on from you right now, if anything. */
export function needOf(f: FeatureView): Need | null {
  const spec = status(f, "spec");
  const design = status(f, "design");
  const build = status(f, "build");
  const qa = status(f, "qa");
  const ship = status(f, "ship");
  if (spec?.status === "needs_you") return { kind: "approve", text: "Spec waiting for your approval", action: "Review spec", tab: "spec" };
  if (design?.status === "failed") return { kind: "failed", text: "No designs came back", action: "Open design", tab: "design" };
  if (design?.status === "needs_you") {
    return f.design ? { kind: "decide", text: "Designs ready to pick", action: "Pick a design", tab: "design" } : { kind: "decide", text: "Design it, or skip to build", action: "Decide", tab: "design" };
  }
  if (build?.status === "failed") return { kind: "failed", text: "The agent’s last run failed", action: "Reply in chat", tab: "changes", chat: true };
  if (build?.status === "needs_you") {
    return { kind: "decide", text: build.note.startsWith("Ready") ? "Tell the agent what to build" : build.note, action: "Write in chat", tab: "changes", chat: true };
  }
  if (qa?.status === "failed") return { kind: "failed", text: "Checks failed", action: "See checks", tab: "checks" };
  if (qa?.status === "needs_you") return { kind: "decide", text: "Run checks on the changes", action: "Run checks", tab: "checks" };
  if (ship?.status === "needs_you") return { kind: "ready", text: "Ready to ship", action: "Ship it", tab: "ship" };
  return null;
}
