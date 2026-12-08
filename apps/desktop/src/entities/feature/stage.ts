import type { FeatureGroup, FeatureView, StageId, StageStatus } from "@threadline/api-client";
import type { KnotState, Tone } from "@threadline/ui";

export const STAGE_LABEL: Record<StageId, string> = { spec: "Spec", design: "Design", build: "Build", qa: "QA", ship: "Ship" };

export const GROUP_LABEL: Record<FeatureGroup, string> = { needs_you: "Needs you", in_progress: "In progress", shipped: "Shipped" };

export const GROUP_ORDER: FeatureGroup[] = ["needs_you", "in_progress", "shipped"];

export const GROUP_TONE: Record<FeatureGroup, Tone> = { needs_you: "you", in_progress: "accent", shipped: "ok" };

export function knot(status: StageStatus): KnotState {
  return status;
}

export function knots(feature: FeatureView): KnotState[] {
  return feature.stages.map((s) => knot(s.status));
}

export function threadLabel(feature: FeatureView): string {
  return feature.stages.map((s) => `${STAGE_LABEL[s.id]}: ${s.status.replace("_", " ")}`).join(", ");
}

export function currentStage(feature: FeatureView) {
  return feature.stages.find((s) => s.status !== "done" && s.status !== "skipped") ?? feature.stages[feature.stages.length - 1];
}

export function headline(feature: FeatureView): { text: string; tone: Tone } {
  const stage = currentStage(feature);
  if (!stage) return { text: "Shipped", tone: "ok" };
  const tone: Tone =
    stage.status === "needs_you" ? "you" : stage.status === "failed" ? "bad" : stage.status === "active" ? "accent" : "neutral";
  return { text: `${STAGE_LABEL[stage.id]} · ${stage.note}`, tone };
}
