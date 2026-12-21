import type { QueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type Timeline } from "@threadline/api-client";
import { keys } from "../../../shared/queryKeys";
import type { Editor } from "./editor";

export type Saved = { state: "idle" | "saving" | "saved" | "error"; revision: number | null; path: string; error: string | null };

type Target = { repo: string; id: FeatureId; round: number; key: string };

const WAIT_MS = 600;

/** Saves the design a moment after every change, one save at a time, as one revision of the option for as long as the editor stays open. */
export class Saver {
  private timer = 0;
  private busy: Promise<void> | null = null;
  private again = false;
  private html: string;
  private stop: (() => void) | null = null;
  state: Saved;
  private timeline: (() => Timeline | null) | null = null;

  constructor(private editor: Editor, private target: Target, private client: QueryClient, opened: { html: string; revision: number | null; path: string }, private onState: (s: Saved) => void) {
    this.html = opened.html;
    this.state = { state: opened.revision != null ? "saved" : "idle", revision: opened.revision, path: opened.path, error: null };
  }

  /** How the design got here is saved beside it so it can be played back; `null` until that is known. */
  follow(timeline: (() => Timeline | null) | null) {
    this.timeline = timeline;
  }

  /** Starts following the editor's changes. */
  open() {
    this.stop ??= this.editor.store.subscribe((now, before) => {
      if (now.history === before.history) return;
      window.clearTimeout(this.timer);
      if (this.editor.html() !== this.html) this.set({ state: "saving" });
      this.timer = window.setTimeout(() => void this.flush(), WAIT_MS);
    });
  }

  private set(next: Partial<Saved>) {
    this.state = { ...this.state, ...next };
    this.onState(this.state);
  }

  /** Saves now if anything differs from the last save. Resolves when nothing is waiting to be saved. */
  flush(): Promise<void> {
    window.clearTimeout(this.timer);
    if (this.busy) {
      this.again = true;
      return this.busy;
    }
    const next = this.editor.html();
    if (next === this.html || (!this.editor.changed() && this.state.revision == null)) {
      if (this.state.state === "saving") this.set({ state: this.state.revision != null ? "saved" : "idle" });
      return Promise.resolve();
    }
    this.set({ state: "saving", error: null });
    const { repo, id, round, key } = this.target;
    this.busy = call("design.edit_save", { repo, id, round, key, revision: this.state.revision, html: next, edits: this.editor.edits(), timeline: this.timeline?.() ?? null })
      .then((view) => {
        const mine = view.design?.rounds.find((r) => r.round === round)?.versions.filter((v) => v.key === key && v.by === "person").pop();
        this.html = next;
        this.state = { state: "saved", revision: mine?.revision ?? this.state.revision, path: mine?.variant.path ?? this.state.path, error: null };
        this.client.setQueryData(keys.feature(repo, id), view);
        this.onState(this.state);
      })
      .catch((e: unknown) => this.set({ state: "error", error: e instanceof Error ? e.message : String(e) }))
      .then(() => {
        this.busy = null;
        if (!this.again) return;
        this.again = false;
        return this.flush();
      });
    return this.busy;
  }

  /** The edits went to the agent, so the next change starts a new revision. */
  startOver() {
    this.set({ state: "idle", revision: null });
  }

  /** Saves what is left and stops listening. */
  close() {
    this.stop?.();
    this.stop = null;
    void this.flush();
  }
}
