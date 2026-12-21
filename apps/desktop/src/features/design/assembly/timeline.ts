import type { EditStep, Timeline, Wrote } from "@threadline/api-client";
import { layerName } from "../editor/model/describe";
import { layerChildren } from "../editor/model/layers";
import { bodyOf, type Doc, type ElNode, type Node } from "../editor/model/source";

/** One layer in the order the page is put together. `at` is how much of the source must exist before it can be shown. */
export type Layer = { id: number; name: string; depth: number; at: number };

/** The shortest and longest pause between two layers when a build is played back, and how long a whole build may take. */
export const STAGGER = 45;
export const MAX_GAP = 420;
export const MAX_BUILD = 14_000;
const LEAD = 160;
const EDIT_GAP = [360, 900] as const;
const AFTER_BUILD = 500;

const clamp = (n: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, n));

/** Layers of a design in document order, each with the point in its source where it is first whole. */
export function layersOf(doc: Doc): Layer[] {
  const ends = new Map<number, number>();
  let at = 0;
  const measure = (n: Node) => {
    if (n.kind !== "el") {
      at += n.raw.length;
      return;
    }
    at += n.lead.length + n.trail.length;
    if (n.lead) for (const a of n.attrs) at += a.pre.length + a.raw.length;
    const opened = at;
    if (n.opaque != null) at += n.opaque.length;
    else n.children.forEach(measure);
    at += n.close.length;
    ends.set(n.id, n.opaque != null ? at : opened);
  };
  doc.children.forEach(measure);
  const out: Layer[] = [];
  const walk = (n: ElNode, depth: number) => {
    for (const c of layerChildren(n)) {
      out.push({ id: c.id, name: layerName(c), depth, at: ends.get(c.id) ?? 0 });
      walk(c, depth + 1);
    }
  };
  const body = bodyOf(doc);
  if (body) walk(body, 0);
  return out;
}

/** When each offset of the final file was last written, from the moments the file was seen growing. */
export function writeTimes(ats: number[], writes: Wrote[]): number[] {
  if (!writes.length) return ats.map(() => 0);
  return ats.map((a) => {
    let from = 0;
    for (let j = writes.length - 1; j > 0; j--) {
      if (writes[j]![2] < a) {
        from = j;
        break;
      }
    }
    for (let k = from; k < writes.length; k++) if (writes[k]![1] >= a) return writes[k]![0];
    return writes[writes.length - 1]![0];
  });
}

/** A rhythm for a design nobody watched being made: document order, with a breath before each new section. */
export function synthTimes(layers: { depth: number }[]): number[] {
  let at = 0;
  return layers.map((l, i) => (at += i === 0 ? 0 : l.depth === 0 ? 260 : l.depth === 1 ? 150 : 70));
}

/** Real time made watchable: a burst is spread out, a long think is cut short, and a huge build is fitted into a few seconds. */
export function pace(times: number[]): number[] {
  let at = 0;
  const out = times.map((t, i) => (at += i === 0 ? LEAD : clamp(t - times[i - 1]!, STAGGER, MAX_GAP)));
  const scale = at > MAX_BUILD ? MAX_BUILD / at : 1;
  return out.map((t) => Math.round(t * scale));
}

/** A recording is worth following when it saw the file grow; one write of the whole file says nothing about order. */
export function recorded(writes: Wrote[] | undefined, layers: number): boolean {
  return !!writes && writes.length >= Math.min(4, Math.max(2, layers));
}

/** The paced moment each layer appears. `length` is the source's length when it was rewritten in standard form. */
export function buildTimes(layers: Layer[], timeline: Timeline | null, sourceLength: number, modelLength: number): { times: number[]; recorded: boolean } {
  const real = recorded(timeline?.writes, layers.length);
  if (!real) return { times: pace(synthTimes(layers)), recorded: false };
  const k = modelLength > 0 ? sourceLength / modelLength : 1;
  return { times: pace(writeTimes(layers.map((l) => Math.ceil(l.at * k)), timeline!.writes)), recorded: true };
}

/** The smallest splice that turns `before` into `after`. */
export function spliceOf(before: string, after: string): { at: number; cut: number; put: string } {
  const max = Math.min(before.length, after.length);
  let head = 0;
  while (head < max && before.charCodeAt(head) === after.charCodeAt(head)) head++;
  let tail = 0;
  while (tail < max - head && before.charCodeAt(before.length - 1 - tail) === after.charCodeAt(after.length - 1 - tail)) tail++;
  return { at: head, cut: before.length - head - tail, put: after.slice(head, after.length - tail) };
}

export function applySplice(text: string, s: { at: number; cut: number; put: string }): string {
  return text.slice(0, s.at) + s.put + text.slice(s.at + s.cut);
}

/** Hand edits as splices, from the HTML each one left behind. */
export function stepsOf(base: string, states: { html: string; label: string; at: number }[]): EditStep[] {
  const out: EditStep[] = [];
  let prev = base;
  const t0 = states[0]?.at ?? 0;
  for (const s of states) {
    if (s.html === prev) continue;
    out.push({ t: Math.max(0, Math.round(s.at - t0)), label: s.label, ...spliceOf(prev, s.html) });
    prev = s.html;
  }
  return out;
}

/** The HTML after each hand edit, or `null` when the steps don't fit the base they claim to start from. */
export function statesOf(base: string, steps: EditStep[]): { html: string; label: string; t: number }[] | null {
  const out: { html: string; label: string; t: number }[] = [];
  let html = base;
  for (const s of steps) {
    if (s.at + s.cut > html.length) return null;
    html = applySplice(html, s);
    out.push({ html, label: s.label, t: s.t });
  }
  return out;
}

/** When each hand edit plays, after the build is done. */
export function editTimes(buildEnd: number, ts: number[]): number[] {
  let at = buildEnd + AFTER_BUILD - EDIT_GAP[0];
  return ts.map((t, i) => (at += i === 0 ? EDIT_GAP[0] : clamp(t - ts[i - 1]!, EDIT_GAP[0], EDIT_GAP[1])));
}

/** How many of the sorted `times` have passed at `ms`. */
export function passed(times: number[], ms: number): number {
  let lo = 0;
  let hi = times.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (times[mid]! <= ms) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

export const clock = (ms: number) => {
  const s = Math.max(0, Math.round(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
};
