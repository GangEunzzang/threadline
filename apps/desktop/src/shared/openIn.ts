import { useMutation, useQuery } from "@tanstack/react-query";
import { call, type FeatureId, type OpenApp } from "@threadline/api-client";
import { create } from "zustand";

const KEY = "threadline.openIn";

export const APP_LABELS: Record<OpenApp, string> = { vs_code: "VS Code", cursor: "Cursor", zed: "Zed", xcode: "Xcode", finder: "Finder" };

/** The preferred app when it is installed, else the first editor found, else Finder. */
export function pickApp(installed: OpenApp[], preferred: OpenApp | null): OpenApp {
  if (preferred && installed.includes(preferred)) return preferred;
  return installed.find((a) => a !== "finder") ?? "finder";
}

function load(): OpenApp | null {
  try {
    const v = localStorage.getItem(KEY);
    return v && v in APP_LABELS ? (v as OpenApp) : null;
  } catch {
    return null;
  }
}

export const useOpenInPref = create<{ app: OpenApp | null; setApp: (app: OpenApp) => void }>((set) => ({
  app: load(),
  setApp: (app) => {
    try {
      localStorage.setItem(KEY, app);
    } catch {
      /* the choice still holds for this session */
    }
    set({ app });
  },
}));

export function useOpenApps() {
  return useQuery({ queryKey: ["open-apps"], queryFn: () => call("open.apps"), staleTime: 300_000 });
}

export function useOpenIn(repo: string, id: FeatureId) {
  return useMutation({ mutationFn: (app: OpenApp) => call("open.in", { repo, id, app }) });
}
