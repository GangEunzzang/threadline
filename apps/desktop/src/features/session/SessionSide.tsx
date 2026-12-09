import type { FeatureView } from "@threadline/api-client";
import { useMemo } from "react";
import { useLang } from "../../shared/i18n";
import { useThread } from "./api";
import { HelpersPanel } from "./Helpers";
import { useSessionPanel } from "./panel";
import { RewindPanel } from "./RewindPanel";
import { buildTimeline, tasksWith } from "./timeline";

/** The right-hand panel the chat opens: a rewind to confirm, or the agent's helpers. */
export function useSessionSide(featureId: string) {
  return useSessionPanel((s) => s.byFeature[featureId]);
}

export function SessionSide({ repo, feature }: { repo: string; feature: FeatureView }) {
  const panel = useSessionPanel((s) => s.byFeature[feature.id]);
  const thread = useThread(repo, feature.id);
  const lang = useLang((s) => s.lang);
  // eslint-disable-next-line react-hooks/exhaustive-deps -- buildTimeline reads the language through tr()
  const items = useMemo(() => buildTimeline(thread.data ?? []), [thread.data, lang]);
  const helpers = tasksWith(items, panel?.kind === "helpers" ? panel.task : null);
  if (!panel) return null;
  if (panel.kind === "rewind") return <RewindPanel key={`${panel.seq}-${panel.mode}`} repo={repo} feature={feature} seq={panel.seq} message={panel.text} mode={panel.mode} />;
  if (!helpers) return null;
  return <HelpersPanel repo={repo} feature={feature} tasks={helpers.tasks} agent={helpers.agent} taskId={panel.task} />;
}
