import { existsSync, readdirSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

/** Playwright's headless Chromium, so a journey never starts the Chrome on this machine. */
export function headlessChromium() {
  const roots = [process.env.PLAYWRIGHT_BROWSERS_PATH, join(homedir(), "Library", "Caches", "ms-playwright"), join(homedir(), ".cache", "ms-playwright")].filter(Boolean);
  for (const root of roots) {
    if (!existsSync(root)) continue;
    for (const d of readdirSync(root).filter((d) => d.startsWith("chromium_headless_shell-")).sort().reverse()) {
      for (const sub of readdirSync(join(root, d))) {
        for (const name of ["chrome-headless-shell", "headless_shell"]) {
          const p = join(root, d, sub, name);
          if (existsSync(p)) return p;
        }
      }
    }
  }
  return "";
}
