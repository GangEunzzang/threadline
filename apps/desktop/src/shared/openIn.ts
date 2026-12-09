import { useMutation, useQuery } from "@tanstack/react-query";
import { call, type FeatureId, type OpenApp } from "@threadline/api-client";
import { create } from "zustand";

const KEY = "threadline.openIn";

export const APP_LABELS: Record<OpenApp, string> = {
  vs_code: "VS Code",
  cursor: "Cursor",
  zed: "Zed",
  xcode: "Xcode",
  intellij: "IntelliJ IDEA",
  webstorm: "WebStorm",
  pycharm: "PyCharm",
  goland: "GoLand",
  rustrover: "RustRover",
  android_studio: "Android Studio",
  terminal: "Terminal",
  iterm: "iTerm",
  ghostty: "Ghostty",
  warp: "Warp",
  finder: "Finder",
};

const TERMINALS: OpenApp[] = ["terminal", "iterm", "ghostty", "warp"];

export type AppKind = "editor" | "terminal" | "finder";

export function appKind(app: OpenApp): AppKind {
  return app === "finder" ? "finder" : TERMINALS.includes(app) ? "terminal" : "editor";
}

/** The preferred app when it is installed, else the first editor found, else Finder. */
export function pickApp(installed: OpenApp[], preferred: OpenApp | null): OpenApp {
  if (preferred && installed.includes(preferred)) return preferred;
  return installed.find((a) => appKind(a) === "editor") ?? (installed.includes("finder") ? "finder" : (installed[0] ?? "finder"));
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
