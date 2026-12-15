// The pretend Android SDK's shared bits: where it lives, its virtual devices and the emulator's state in mac.json.
import { existsSync, mkdirSync, readdirSync, symlinkSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { read, write } from "./state.mjs";

export const here = dirname(fileURLToPath(import.meta.url));
export const SERIAL = "emulator-5554";
export const sdk = () => process.env.TL_ANDROID_SDK;
export const avdHome = () => process.env.ANDROID_AVD_HOME;

export function avds() {
  try {
    return readdirSync(avdHome()).filter((f) => f.endsWith(".ini")).map((f) => f.slice(0, -4)).sort();
  } catch {
    return [];
  }
}

/** Links a stand-in tool into the SDK, as installing its package would. */
export function place(rel, tool) {
  const target = join(sdk(), rel);
  mkdirSync(dirname(target), { recursive: true });
  if (!existsSync(target)) symlinkSync(join(here, tool), target);
}

/** `off`, `booting` (adb sees it, not yet booted) or `booted`. */
export function emulator() {
  const s = read();
  if (s.android === "booting" && Date.now() - (s.android_at ?? 0) >= (s.android_boot_ms ?? 2000)) {
    write({ android: "booted" });
    return "booted";
  }
  return s.android ?? "off";
}
