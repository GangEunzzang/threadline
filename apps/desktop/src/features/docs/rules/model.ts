import type { RuleFile, RuleFinding, RulesView, UserTools } from "@threadline/api-client";

export type GroupKey = "global" | "team" | "personal" | "skills" | "agents" | "commands";
export type Group = { key: GroupKey; files: RuleFile[]; linked: RuleFile[] };

const ORDER: GroupKey[] = ["global", "team", "personal", "skills", "agents", "commands"];

function groupOf(f: RuleFile): GroupKey {
  if (f.kind === "skill") return "skills";
  if (f.kind === "agent") return "agents";
  if (f.kind === "command") return "commands";
  return f.layer;
}

/** Layers first (Global → Team → Personal), then skills, subagents and commands; the docs a layer points to stay with that layer. */
export function groups(files: RuleFile[]): Group[] {
  const out = new Map<GroupKey, Group>(ORDER.map((key) => [key, { key, files: [], linked: [] }]));
  for (const f of files) {
    const g = out.get(groupOf(f));
    if (!g) continue;
    if (f.kind === "linked") g.linked.push(f);
    else g.files.push(f);
  }
  return ORDER.map((k) => out.get(k)).filter((g): g is Group => !!g && (g.files.length > 0 || g.linked.length > 0));
}

/** A file's declared scope, then the areas that scope covers. A skill, subagent or command is found by the areas it names. An instruction file with no scope applies everywhere, whatever it mentions. */
export function appliesTo(f: RuleFile, max = 3): { shown: { label: string; path: boolean }[]; more: number } {
  const areas = f.areas.map((label) => ({ label, path: false }));
  const paths = f.applies.map((label) => ({ label, path: true }));
  const all = f.scoped ? [...paths, ...areas] : f.kind === "instructions" || f.kind === "linked" ? [] : areas;
  return { shown: all.slice(0, max), more: Math.max(0, all.length - max) };
}

/** Whether agents Threadline starts load a file from the person's own Claude Code folder. Instruction files load only when every user setting does; skills, subagents and commands unless tools are off. */
export function loadedInRuns(f: RuleFile, userTools: UserTools | undefined): boolean {
  if (f.place !== "home" || !f.path.startsWith("~/.claude/")) return true;
  if (userTools === undefined || userTools === "all") return true;
  if (f.kind === "skill" || f.kind === "agent" || f.kind === "command") return userTools === "tools";
  return false;
}

/** No instruction file of the repository's own: the moment to offer a first AGENTS.md. */
export function needsStarter(view: RulesView): boolean {
  return !view.files.some((f) => f.place === "repo" && f.kind === "instructions");
}

/** A finding can be settled in a feature only when one of its files is in the repository. */
export function inRepo(f: RuleFinding): boolean {
  return f.files.some((p) => !p.startsWith("~") && !p.startsWith("/"));
}

/** Lines of a conflict or a repeat come in pairs: one from each file. */
export function pairs(f: RuleFinding): [RuleFinding["lines"][number], RuleFinding["lines"][number]][] {
  const out: [RuleFinding["lines"][number], RuleFinding["lines"][number]][] = [];
  for (let i = 0; i + 1 < f.lines.length; i += 2) {
    const [a, b] = [f.lines[i], f.lines[i + 1]];
    if (a && b) out.push([a, b]);
  }
  return out;
}

export function fileName(path: string): string {
  const parts = path.split("/");
  const name = parts[parts.length - 1] ?? path;
  return /^skill\.md$/i.test(name) && parts.length > 1 ? `${parts[parts.length - 2]}/${name}` : name;
}
