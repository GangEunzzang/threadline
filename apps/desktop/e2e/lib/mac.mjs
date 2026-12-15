import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { FAKES } from "./paths.mjs";

const MAC = join(FAKES, "mac");
export const SIM_UDID = "E2E00000-1111-2222-3333-444455556666";

/**
 * A daemon environment where the Mac is pretend: only `tools` from fakes/mac (plus node, npm and git) are on the PATH,
 * the usual install folders aren't searched, and `/Applications` has only what `apps` names. `state` seeds mac.json.
 */
export function pretendMac({ fakeDir, tools = [], apps = [], state = {} }) {
  const bin = join(fakeDir, "bin");
  mkdirSync(bin, { recursive: true });
  for (const tool of ["node", "npm", "git"]) {
    try {
      symlinkSync(execFileSync("/usr/bin/which", [tool], { encoding: "utf8" }).trim(), join(bin, tool));
    } catch {
      /* already linked */
    }
  }
  for (const tool of ["open", "xcrun", ...tools]) {
    try {
      symlinkSync(join(MAC, tool), join(bin, tool));
    } catch {
      /* already linked */
    }
  }
  const applications = join(fakeDir, "Applications");
  for (const app of apps) mkdirSync(join(applications, `${app}.app`), { recursive: true });
  // A Unix socket path must stay under 104 bytes, so the companions' folder can't live in the long temp folder.
  const idb = mkdtempSync("/tmp/tl-idb-");
  process.once("exit", () => rmSync(idb, { recursive: true, force: true }));
  writeFileSync(join(fakeDir, "mac.json"), JSON.stringify({ ...state, idb }, null, 2));
  return {
    PATH: `${bin}:${FAKES}:/usr/bin:/bin:/usr/sbin:/sbin`,
    TL_BIN: bin,
    THREADLINE_TOOL_DIRS: "",
    THREADLINE_APPS_DIR: applications,
    THREADLINE_IDB_DIR: idb,
  };
}

/** Every call the pretend Mac got, oldest first. */
export function macCalls(fakeDir, tool) {
  try {
    return readFileSync(join(fakeDir, "mac-calls.jsonl"), "utf8")
      .trim()
      .split("\n")
      .filter(Boolean)
      .map((l) => JSON.parse(l))
      .filter((c) => !tool || c.tool === tool);
  } catch {
    return [];
  }
}

/**
 * A pretend Mac with a pretend Android SDK (fakes/mac/adb, emulator, sdkmanager, avdmanager) under `$fakeDir/android-sdk`.
 * `has` lists what is installed already: "sdk" (cmdline-tools), "adb", "emulator", "image", "avd". `state.android` is the emulator: off, booting or booted.
 */
export function pretendAndroid({ fakeDir, has = [], tools = [], state = {} }) {
  const sdk = join(fakeDir, "android-sdk");
  const avd = join(fakeDir, "avd");
  const link = (rel, tool) => {
    mkdirSync(join(sdk, rel, ".."), { recursive: true });
    try {
      symlinkSync(join(MAC, tool), join(sdk, rel));
    } catch {
      /* already linked */
    }
  };
  if (has.length) mkdirSync(sdk, { recursive: true });
  if (has.includes("sdk")) {
    link("cmdline-tools/latest/bin/sdkmanager", "sdkmanager");
    link("cmdline-tools/latest/bin/avdmanager", "avdmanager");
  }
  if (has.includes("adb")) link("platform-tools/adb", "adb");
  if (has.includes("emulator")) link("emulator/emulator", "emulator");
  if (has.includes("image")) mkdirSync(join(sdk, "system-images", "android-35", "google_apis", "arm64-v8a"), { recursive: true });
  if (has.includes("avd")) {
    mkdirSync(avd, { recursive: true });
    writeFileSync(join(avd, "Pixel_7.ini"), "avd.ini.encoding=UTF-8\ntarget=android-35\n");
  }
  return { ...pretendMac({ fakeDir, tools, state }), THREADLINE_ANDROID_SDK_DIRS: sdk, TL_ANDROID_SDK: sdk, ANDROID_AVD_HOME: avd, ANDROID_SERIAL: "" };
}
