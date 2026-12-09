import type { AgentModels, ModelChoice, RunState } from "@threadline/api-client";
import { create } from "zustand";
import { persist } from "zustand/middleware";

type Pick = { agent: string; choice: ModelChoice };

/** The model picked in each feature's composer, kept like a draft until the next run records it. */
export const useModelPick = create<{ byFeature: Record<string, Pick>; set: (feature: string, pick: Pick) => void }>()(
  persist(
    (set) => ({
      byFeature: {},
      set: (feature, pick) => set((s) => ({ byFeature: { ...s.byFeature, [feature]: pick } })),
    }),
    { name: "threadline.modelPick" },
  ),
);

export const agentDefault: ModelChoice = { fast: false };

/** What the next run uses: this chat's pick, else its last run's model, else the repository default. */
export function currentChoice(agent: string, picked: Pick | undefined, lastRun: RunState | null, defaults: Partial<Record<string, ModelChoice>>): ModelChoice {
  if (picked?.agent === agent) return picked.choice;
  if (lastRun?.agent === agent && lastRun.model) return lastRun.model;
  return defaults[agent] ?? agentDefault;
}

export function sameChoice(a: ModelChoice | undefined, b: ModelChoice | undefined): boolean {
  return (a?.model ?? null) === (b?.model ?? null) && (a?.effort ?? null) === (b?.effort ?? null) && !!a?.fast === !!b?.fast;
}

/** Effort levels for the chosen model; fast mode only where the model offers it. */
export function optionsFor(models: AgentModels | undefined, choice: ModelChoice): { efforts: string[]; fast: boolean; window: number | null } {
  const model = models?.models.find((m) => m.id === choice.model);
  if (model) return { efforts: model.efforts, fast: model.fast, window: model.context_window };
  return { efforts: models?.efforts ?? [], fast: models?.fast ?? false, window: null };
}

/** Changing the model drops an effort or fast mode the new model doesn't have. */
export function withModel(models: AgentModels | undefined, choice: ModelChoice, model: string | undefined): ModelChoice {
  const next: ModelChoice = { ...choice, model };
  const { efforts, fast } = optionsFor(models, next);
  return { model, effort: next.effort && efforts.includes(next.effort) ? next.effort : undefined, fast: next.fast && fast };
}
