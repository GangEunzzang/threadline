/** One line of a report as the screen draws it. The report's own Markdown is the source, so polished wording shows the same way. */
export type ReportBlock =
  | { kind: "title"; text: string }
  | { kind: "facts"; parts: string[] }
  | { kind: "section"; text: string }
  | { kind: "group"; text: string }
  | { kind: "entry"; name: string; text: string }
  | { kind: "pr"; number: string; url: string; title: string; state: string }
  | { kind: "commit"; sha: string; text: string }
  | { kind: "note"; text: string };

const ENTRY = /^- \*\*(.+?)\*\*(?:(?: — |: )(.*))?$/;
const PR = /^ {2}- (?:\[#(\d+)\]\(([^)]*)\)|#(\d+)) (.*) \(([^()]+)\)$/;
const COMMIT = /^ {2}- `([0-9a-f]{6,40})` (.*)$/;

/** Reads the Markdown a report is written in: a title, a line of facts, sections, optional groups, entries with their pull requests and commits. */
export function reportBlocks(markdown: string): ReportBlock[] {
  const out: ReportBlock[] = [];
  for (const raw of markdown.split("\n")) {
    const line = raw.trimEnd();
    if (!line.trim()) continue;
    if (line.startsWith("# ")) out.push({ kind: "title", text: line.slice(2) });
    else if (line.startsWith("## ")) out.push({ kind: "section", text: line.slice(3) });
    else if (line.startsWith("### ")) out.push({ kind: "group", text: line.slice(4) });
    else if (line.startsWith("**") && line.endsWith("**") && !out.some((b) => b.kind === "section")) out.push({ kind: "facts", parts: line.split(/\*\* · \*\*/).flatMap((p) => p.replace(/^\*\*|\*\*$/g, "").split(" · ")) });
    else {
      const entry = ENTRY.exec(line);
      const pr = PR.exec(line);
      const commit = COMMIT.exec(line);
      if (entry) out.push({ kind: "entry", name: entry[1] ?? "", text: entry[2] ?? "" });
      else if (pr) out.push({ kind: "pr", number: pr[1] ?? pr[3] ?? "", url: pr[2] ?? "", title: pr[4] ?? "", state: pr[5] ?? "" });
      else if (commit) out.push({ kind: "commit", sha: commit[1] ?? "", text: commit[2] ?? "" });
      else out.push({ kind: "note", text: line.replace(/^\s*- /, "") });
    }
  }
  return out;
}

/** `2026-03-02` for a local day, the form a date field and the report request use. */
export function dayOf(ms: number): string {
  const d = new Date(ms);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

/** Monday of the week `ms` is in, local time. */
export function mondayOf(ms: number): number {
  const d = new Date(ms);
  d.setHours(0, 0, 0, 0);
  d.setDate(d.getDate() - ((d.getDay() + 6) % 7));
  return d.getTime();
}

/** `09:00` ↔ minutes after midnight, for the schedule's time field. */
export function clockOf(minute: number): string {
  return `${String(Math.floor(minute / 60) % 24).padStart(2, "0")}:${String(minute % 60).padStart(2, "0")}`;
}

export function minuteOf(clock: string): number | null {
  const m = /^(\d{1,2}):(\d{2})$/.exec(clock.trim());
  if (!m) return null;
  const minute = Number(m[1]) * 60 + Number(m[2]);
  return minute < 24 * 60 && Number(m[2]) < 60 ? minute : null;
}
