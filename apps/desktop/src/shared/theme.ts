import { getCurrentWindow } from "@tauri-apps/api/window";
import { create } from "zustand";

export type Theme = "system" | "light" | "dark";
const KEY = "threadline.theme";

function apply(theme: Theme) {
  if (theme === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme;
  void getCurrentWindow()
    .setTheme(theme === "system" ? null : theme)
    .catch(() => undefined);
}

const saved = (localStorage.getItem(KEY) as Theme | null) ?? "system";
apply(saved);

export const useTheme = create<{ theme: Theme; setTheme: (t: Theme) => void }>((set) => ({
  theme: saved,
  setTheme: (theme) => {
    localStorage.setItem(KEY, theme);
    apply(theme);
    set({ theme });
  },
}));
