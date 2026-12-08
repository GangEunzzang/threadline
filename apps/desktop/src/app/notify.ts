import { isPermissionGranted, requestPermission, sendNotification } from "@tauri-apps/plugin-notification";
import type { QueryClient } from "@tanstack/react-query";
import type { Event, FeatureView } from "@threadline/api-client";
import { muteKey, useNotifyPrefs } from "../shared/notifyPrefs";
import { keys } from "../shared/queryKeys";

let allowed: boolean | null = null;

async function canNotify(): Promise<boolean> {
  if (allowed !== null) return allowed;
  allowed = (await isPermissionGranted().catch(() => false)) || (await requestPermission().catch(() => "denied")) === "granted";
  return allowed;
}

function message(event: Event): string | null {
  const k = event.kind;
  switch (k.type) {
    case "run_finished":
      return k.ok ? "The agent finished. Take a look." : "The agent’s run failed.";
    case "design_round_finished":
      return k.variants.length > 0 ? `${k.variants.length} designs are ready to pick.` : "No designs came back.";
    case "checks_finished":
      return k.ok ? "Checks passed." : "Checks failed.";
    case "shipped":
      return k.method === "merge" ? `Merged into ${k.target}.` : "Pull request opened.";
    default:
      return null;
  }
}

/** Only when Threadline isn't the window you're looking at. */
export function notifyIfAway(client: QueryClient, repo: string, event: Event) {
  const body = message(event);
  const prefs = useNotifyPrefs.getState();
  if (!body || document.hasFocus() || !prefs.enabled || prefs.muted.includes(muteKey(repo, event.feature_id))) return;
  const title = client.getQueryData<FeatureView[]>(keys.features(repo))?.find((f) => f.id === event.feature_id)?.title ?? event.feature_id;
  void canNotify().then((ok) => ok && sendNotification({ title: `${event.feature_id} · ${title}`, body, ...(prefs.sound ? { sound: "default" } : {}) }));
}
