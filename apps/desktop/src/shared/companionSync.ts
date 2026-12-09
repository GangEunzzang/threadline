import { call } from "@threadline/api-client";
import { useNotifyPrefs } from "./notifyPrefs";

export const ALLOW_COMMANDS_KEY = "threadline.allowCommands";

/** What a paired phone follows from this Mac: the composer's command permission, the notifications switch and mutes. */
export function companionPrefs() {
  const notify = useNotifyPrefs.getState();
  return { allow_commands: localStorage.getItem(ALLOW_COMMANDS_KEY) !== "false", notify: notify.enabled, muted: notify.muted };
}

export function syncCompanion(): void {
  void call("companion.set", companionPrefs()).catch(() => undefined);
}

/** Sends the prefs now and whenever the notification settings change; returns the unsubscribe. */
export function keepCompanionInSync(): () => void {
  syncCompanion();
  return useNotifyPrefs.subscribe((now, before) => {
    if (now.enabled !== before.enabled || now.muted !== before.muted) syncCompanion();
  });
}
