import type { Timeline } from "@threadline/api-client";
import type { History } from "../editor/model/history";
import { serialise, type Doc } from "../editor/model/source";
import { stepsOf } from "./timeline";

export type State = { html: string; label: string; t: number };
/** The version a design's hand edits started from, and how that version was built. */
export type Origin = { path: string; html: string; timeline: Timeline | null };

const SESSION_GAP = 800;

/** Every hand edit of a design since its origin, across editing sessions: what was saved before, then this session's history. */
export class EditTrail {
  private cache = new WeakMap<Doc, string>();
  private carried: State[];

  constructor(readonly origin: Origin, stored: State[]) {
    this.carried = stored;
  }

  private html(doc: Doc): string {
    let out = this.cache.get(doc);
    if (out == null) {
      out = serialise(doc);
      this.cache.set(doc, out);
    }
    return out;
  }

  /** The HTML after each edit that is still in effect, oldest first. */
  states(history: History): State[] {
    const from = (this.carried[this.carried.length - 1]?.t ?? 0) + (this.carried.length ? SESSION_GAP : 0);
    const began = history.entries[0]?.at ?? 0;
    const session = history.entries.slice(1, history.index + 1).map((e) => ({ html: this.html(e.doc), label: e.label, t: from + Math.max(0, e.at - began) }));
    return [...this.carried, ...session];
  }

  /** What is saved beside the design so the edits can be played back later. */
  timeline(history: History): Timeline {
    const states = this.states(history);
    const steps = stepsOf(this.origin.html, states.map((s) => ({ html: s.html, label: s.label, at: s.t })));
    return { v: 1, by: "person", base: this.origin.path, ms: steps[steps.length - 1]?.t ?? 0, writes: [], steps };
  }

  /** The history starts over, as it does once edits are sent; the trail goes on from here. */
  carry(history: History) {
    this.carried = this.states(history);
  }
}
