import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";

export type UpdateMode = "auto" | "ask" | "off";
export type UpdateChannel = "stable" | "beta";
export type UpdatePrefs = { mode: UpdateMode; channel: UpdateChannel };
export type UpdateInfo = { available: boolean; version: string; notes: string | null; from_source: boolean; behind: number };
type UpdateStateDto = { version: string; prefs: UpdatePrefs; source: string | null };

/** What stopped an install, read from the shell's error string. */
export type Blocker = { kind: "busy"; running: number } | { kind: "dirty" } | { kind: "branch" } | { kind: "build"; log: string } | { kind: "other"; message: string };

export function readBlocker(error: unknown): Blocker {
  const message = typeof error === "string" ? error : error instanceof Error ? error.message : String(error);
  if (message.startsWith("busy:")) return { kind: "busy", running: Number(message.slice(5)) || 1 };
  if (message === "dirty") return { kind: "dirty" };
  if (message === "branch") return { kind: "branch" };
  if (message.startsWith("build:")) return { kind: "build", log: message.slice(6) };
  return { kind: "other", message };
}

export type Phase = "idle" | "checking" | "available" | "waiting" | "installing" | "error";

/** Automatic installs right away (and waits if work is running); Ask shows the notice; Off never checks on its own. */
export function afterCheck(mode: UpdateMode, info: UpdateInfo): "install" | "notify" | "none" {
  if (!info.available) return "none";
  return mode === "auto" ? "install" : "notify";
}

export const CHECK_EVERY_MS = 6 * 60 * 60 * 1000;
export const WAIT_RETRY_MS = 15 * 1000;

type Store = {
  version: string;
  source: string | null;
  prefs: UpdatePrefs;
  phase: Phase;
  info: UpdateInfo | null;
  blocker: Blocker | null;
  step: string | null;
  dismissed: boolean;
  checkedAt: number | null;
  load: () => Promise<void>;
  setPrefs: (p: Partial<UpdatePrefs>) => Promise<void>;
  check: (manual?: boolean) => Promise<void>;
  install: () => Promise<void>;
  cancelWait: () => void;
  dismiss: () => void;
};

let retry: ReturnType<typeof setTimeout> | null = null;

export const useUpdate = create<Store>((set, get) => ({
  version: "",
  source: null,
  prefs: { mode: "ask", channel: "stable" },
  phase: "idle",
  info: null,
  blocker: null,
  step: null,
  dismissed: false,
  checkedAt: null,
  load: async () => {
    const s = await invoke<UpdateStateDto>("update_state");
    set({ version: s.version, source: s.source, prefs: s.prefs });
  },
  setPrefs: async (p) => {
    const prefs = { ...get().prefs, ...p };
    await invoke("update_prefs", { prefs });
    set({ prefs });
  },
  check: async (manual = false) => {
    if (get().phase === "installing" || get().phase === "waiting") return;
    set({ phase: "checking", blocker: null });
    try {
      const info = await invoke<UpdateInfo>("update_check");
      set({ info, checkedAt: Date.now(), phase: info.available ? "available" : "idle", dismissed: manual ? false : get().dismissed });
      if (afterCheck(get().prefs.mode, info) === "install") await get().install();
    } catch (e) {
      set({ phase: manual ? "error" : "idle", blocker: manual ? readBlocker(e) : null });
    }
  },
  install: async () => {
    if (retry) clearTimeout(retry);
    set({ phase: "installing", blocker: null, step: null });
    try {
      await invoke("update_install");
    } catch (e) {
      const blocker = readBlocker(e);
      if (blocker.kind === "busy") {
        set({ phase: "waiting", blocker });
        retry = setTimeout(() => void get().install(), WAIT_RETRY_MS);
      } else {
        set({ phase: "error", blocker });
      }
    }
  },
  cancelWait: () => {
    if (retry) clearTimeout(retry);
    set({ phase: get().info?.available ? "available" : "idle", blocker: null, dismissed: true });
  },
  dismiss: () => set((s) => ({ dismissed: true, phase: s.phase === "error" ? "idle" : s.phase, blocker: s.phase === "error" ? null : s.blocker })),
}));

/** Loads the prefs, checks on launch and every few hours unless updates are off, and follows install progress. */
let started = false;

export function startUpdates() {
  if (started) return;
  started = true;
  const store = useUpdate.getState();
  void listen<string>("update://progress", (e) => useUpdate.setState({ step: e.payload }));
  void store
    .load()
    .then(() => {
      if (useUpdate.getState().prefs.mode !== "off") void useUpdate.getState().check();
    })
    .catch(() => undefined);
  setInterval(() => {
    if (useUpdate.getState().prefs.mode !== "off") void useUpdate.getState().check();
  }, CHECK_EVERY_MS);
}
