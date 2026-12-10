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
