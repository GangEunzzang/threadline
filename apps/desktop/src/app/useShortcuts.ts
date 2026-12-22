import type { FeatureView } from "@threadline/api-client";
import { needOf } from "../entities/feature";
import { useCommandHandlers } from "../shared/keymap";
import { useRoute } from "../shared/route";

/** The feature after `current` that waits on you, wrapping around; null when none does. */
export function nextNeedingYou(features: FeatureView[], current: string | null): string | null {
  const waiting = features.filter((f) => needOf(f) !== null).map((f) => f.id);
  if (waiting.length === 0) return null;
  const at = current ? waiting.indexOf(current) : -1;
  return waiting[(at + 1) % waiting.length] ?? null;
}

export function useShortcuts(features: FeatureView[]) {
  const go = useRoute((s) => s.go);
  const back = useRoute((s) => s.back);
  const hasRepo = useRoute((s) => !!s.repo);
  const view = useRoute((s) => s.view);
  const here = view.name === "feature" ? view.id : null;
  useCommandHandlers(
    hasRepo
      ? {
          newFeature: () => go({ name: "new" }),
          allWork: () => go({ name: "work" }),
          allFeatures: () => go({ name: "features" }),
          back,
          settings: () => go({ name: "settings" }),
          agentTools: () => go({ name: "agent-tools" }),
          ports: () => go({ name: "ports" }),
          nextNeedsYou: () => {
            const next = nextNeedingYou(features, here);
            if (next) go({ name: "feature", id: next });
          },
        }
      : {},
  );
}
