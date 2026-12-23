import type { FeatureGroup, FeatureView, StageId, StageStatus } from "@threadline/api-client";
import type { KnotState, Tone } from "@threadline/ui";
import { tr, type Dict } from "../../shared/i18n";

export const stageText: Dict<StageId> = {
  en: { spec: "Spec", design: "Design", build: "Build", qa: "QA", ship: "Ship" },
  ko: { spec: "스펙", design: "디자인", build: "빌드", qa: "점검", ship: "출시" },
};

const groupText: Dict<FeatureGroup> = {
  en: { needs_you: "Needs you", in_progress: "In progress", shipped: "Shipped" },
  ko: { needs_you: "내 차례", in_progress: "진행 중", shipped: "출시됨" },
};

const statusText: Dict<StageStatus | "shippedHeadline"> = {
  en: { waiting: "waiting", active: "active", needs_you: "needs you", done: "done", failed: "failed", skipped: "skipped", shippedHeadline: "Shipped" },
  ko: { waiting: "대기 중", active: "진행 중", needs_you: "내 차례", done: "완료", failed: "실패", skipped: "건너뜀", shippedHeadline: "출시됨" },
};

/** Reads the current language on every access, so it can stay a plain record. */
function live<K extends string>(dict: Dict<K>): Record<K, string> {
  const out = {} as Record<K, string>;
  for (const k of Object.keys(dict.en) as K[]) Object.defineProperty(out, k, { get: () => tr(dict)(k), enumerable: true });
  return out;
}

export const STAGE_LABEL: Record<StageId, string> = live(stageText);

export const GROUP_LABEL: Record<FeatureGroup, string> = live(groupText);

export const GROUP_ORDER: FeatureGroup[] = ["needs_you", "in_progress", "shipped"];

export const GROUP_TONE: Record<FeatureGroup, Tone> = { needs_you: "you", in_progress: "accent", shipped: "ok" };

export function knot(status: StageStatus): KnotState {
  return status;
}

export function knots(feature: FeatureView): KnotState[] {
  return feature.stages.map((s) => knot(s.status));
}

export function threadLabel(feature: FeatureView): string {
  const t = tr(statusText);
  return feature.stages.map((s) => `${STAGE_LABEL[s.id]}: ${t(s.status)}`).join(", ");
}

export function currentStage(feature: FeatureView) {
  return feature.stages.find((s) => s.status !== "done" && s.status !== "skipped") ?? feature.stages[feature.stages.length - 1];
}

/** The feature as one status glyph: how far through its stages it is, and whose turn it is. */
export function statusOf(feature: FeatureView): { state: KnotState; progress: number } {
  const stages = feature.stages;
  const passed = stages.filter((s) => s.status === "done" || s.status === "skipped").length;
  const progress = stages.length ? passed / stages.length : 0;
  if (feature.group === "shipped" || (stages.length > 0 && passed === stages.length)) return { state: "done", progress: 1 };
  if (stages.some((s) => s.status === "failed")) return { state: "failed", progress };
  if (stages.some((s) => s.status === "needs_you")) return { state: "needs_you", progress: Math.max(progress, 0.125) };
  if (feature.last_run?.running || feature.checks?.running || stages.some((s) => s.status === "active")) return { state: "active", progress: Math.max(progress, 0.125) };
  return { state: passed > 0 ? "active" : "waiting", progress };
}

export function headline(feature: FeatureView): { text: string; tone: Tone } {
  const stage = currentStage(feature);
  if (!stage) return { text: tr(statusText)("shippedHeadline"), tone: "ok" };
  const tone: Tone =
    stage.status === "needs_you" ? "you" : stage.status === "failed" ? "bad" : stage.status === "active" ? "accent" : "neutral";
  const label = STAGE_LABEL[stage.id];
  // "Checks · Checks failed" says the stage twice.
  const text = !stage.note ? label : stage.note.toLowerCase().includes(label.toLowerCase()) ? stage.note : `${label} · ${stage.note}`;
  return { text, tone };
}
