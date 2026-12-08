import type { FeatureView } from "@threadline/api-client";

export type GuideStep = { key: string; title: string; body: string; tab?: "spec" | "design" | "changes" | "checks" | "ship" };
export type StepState = "done" | "current" | "todo";

export const STEPS: GuideStep[] = [
  { key: "describe", title: "Describe a feature", body: "Write it like you’d tell a teammate. The first line becomes the title." },
  { key: "approve", title: "Approve the spec", body: "Check what will be built on the Spec tab. Nothing starts until you approve it.", tab: "spec" },
  { key: "design", title: "See it first (optional)", body: "The agent drafts 3 designs from your design system. Pick one, ask for changes, or skip.", tab: "design" },
  { key: "build", title: "Let the agent build it", body: "Tell it what to build in the chat. It works on its own branch, so your main checkout stays untouched.", tab: "changes" },
  { key: "check", title: "Check it", body: "Run your tests on the Checks tab. If something fails, send it back to the agent in one click.", tab: "checks" },
  { key: "ship", title: "Ship it", body: "Merge it on this machine or open a pull request on the Ship tab.", tab: "ship" },
];

export function stepStates(feature: FeatureView | null): StepState[] {
  const status = (id: string) => feature?.stages.find((s) => s.id === id)?.status;
  const done = [
    !!feature,
    !!feature?.spec_approved,
    status("design") === "done" || status("design") === "skipped",
    status("build") === "done",
    status("qa") === "done",
    status("ship") === "done",
  ];
  const current = done.findIndex((d) => !d);
  return done.map((d, i) => (d ? "done" : i === current ? "current" : "todo"));
}
