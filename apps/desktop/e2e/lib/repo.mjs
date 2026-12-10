import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { FIXTURES } from "./paths.mjs";

const git = (cwd, ...args) => execFileSync("git", args, { cwd, stdio: ["ignore", "pipe", "pipe"], encoding: "utf8" }).trim();

/**
 * A fresh git repository made from `fixtures/<name>`, committed on `main`.
 * `drop` leaves files out (e.g. `threadline/config.json` for a repository not set up yet); `files` adds or replaces some.
 */
export function makeRepo(into, name = "shop", { drop = [], files = {}, commits = [] } = {}) {
  const src = join(FIXTURES, name);
  if (!existsSync(src)) throw new Error(`no fixture named ${name}`);
  rmSync(into, { recursive: true, force: true });
  mkdirSync(dirname(into), { recursive: true });
  cpSync(src, into, { recursive: true });
  for (const p of drop) rmSync(join(into, p), { recursive: true, force: true });
  for (const [p, content] of Object.entries(files)) {
    mkdirSync(dirname(join(into, p)), { recursive: true });
    writeFileSync(join(into, p), typeof content === "string" ? content : JSON.stringify(content, null, 2) + "\n");
  }
  git(into, "init", "-q", "-b", "main");
  git(into, "add", "-A");
  git(into, "commit", "-q", "-m", "Start the shop");
  for (const c of commits) {
    for (const [p, content] of Object.entries(c.files)) {
      mkdirSync(dirname(join(into, p)), { recursive: true });
      writeFileSync(join(into, p), content);
    }
    git(into, "add", "-A");
    git(into, "commit", "-q", "-m", c.message);
  }
  return into;
}

export { git };
