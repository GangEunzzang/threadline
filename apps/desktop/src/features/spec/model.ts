import type { Event } from "@threadline/api-client";

export type SpecSection = { heading: string; body: string };

/** The first line is the title; every `## ` heading starts a section. */
export function parseSpec(spec: string): { title: string; intro: string; sections: SpecSection[] } {
  const lines = spec.replace(/\r/g, "").split("\n");
  const title = (lines.shift() ?? "").replace(/^#\s+/, "").trim();
  const intro: string[] = [];
  const sections: SpecSection[] = [];
  for (const line of lines) {
    if (line.startsWith("## ")) sections.push({ heading: line.slice(3).trim(), body: "" });
    else if (sections.length) sections[sections.length - 1]!.body += `${line}\n`;
    else intro.push(line);
  }
  const clean = sections.map((s) => ({ heading: s.heading, body: s.body.trim() })).filter((s) => s.body && s.body !== "-");
  return { title, intro: intro.join("\n").trim(), sections: clean };
}

export type SpecVersion = { n: number; at: number; body: string; by: "request" | "agent" | "person"; approved: boolean };

const MERGE_MS = 10 * 60_000;

/** Every version of the spec: the request, the agent's draft, the person's edits (a burst of typing is one version), and which one was approved. */
export function specVersions(events: Event[]): SpecVersion[] {
  const out: SpecVersion[] = [];
  let drafting = false;
  for (const e of events) {
    const k = e.kind;
    if (k.type === "run_started") drafting = k.purpose === "spec_review";
    else if (k.type === "run_finished") drafting = false;
    else if (k.type === "feature_created") out.push({ n: 0, at: e.at_ms, body: k.description, by: "request", approved: false });
    else if (k.type === "spec_edited") {
      const by = drafting ? "agent" : "person";
      const last = out[out.length - 1];
      if (last?.body === k.body) continue;
      if (last && by === "person" && last.by === "person" && !last.approved && e.at_ms - last.at < MERGE_MS) Object.assign(last, { at: e.at_ms, body: k.body });
      else out.push({ n: 0, at: e.at_ms, body: k.body, by, approved: false });
    } else if (k.type === "spec_approved" && out.length) out[out.length - 1]!.approved = true;
  }
  return out.map((v, i) => ({ ...v, n: i + 1 }));
}

export type DiffLine = { kind: "same" | "add" | "remove"; text: string };

/** Lines of `before` and `after` lined up, so each line reads as kept, removed or added. */
export function diffLines(before: string, after: string): DiffLine[] {
  const a = before.trimEnd().split("\n");
  const b = after.trimEnd().split("\n");
  const lcs = Array.from({ length: a.length + 1 }, () => new Array<number>(b.length + 1).fill(0));
  for (let i = a.length - 1; i >= 0; i--) for (let j = b.length - 1; j >= 0; j--) lcs[i]![j] = a[i] === b[j] ? lcs[i + 1]![j + 1]! + 1 : Math.max(lcs[i + 1]![j]!, lcs[i]![j + 1]!);
  const out: DiffLine[] = [];
  let i = 0;
  let j = 0;
  while (i < a.length || j < b.length) {
    if (i < a.length && j < b.length && a[i] === b[j]) {
      out.push({ kind: "same", text: a[i]! });
      i++;
      j++;
    } else if (i < a.length && (j === b.length || lcs[i + 1]![j]! >= lcs[i]![j + 1]!)) out.push({ kind: "remove", text: a[i++]! });
    else out.push({ kind: "add", text: b[j++]! });
  }
  return out;
}
