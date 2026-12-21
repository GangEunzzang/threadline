import type { Timeline } from "@threadline/api-client";
import { createStore, type StoreApi } from "zustand/vanilla";
import { Editor } from "../editor/editor";
import { parseDesign, serialise, type Doc } from "../editor/model/source";
import { adoptIds } from "./adopt";
import { newProgress, type ProgressStore } from "./progress";
import { accentColor, reducedMotion, Revealer } from "./reveal";
import { buildTimes, editTimes, layersOf, passed, type Layer } from "./timeline";
import type { State } from "./trail";

export type Speed = 1 | 2 | 4;
export const SPEEDS: Speed[] = [1, 2, 4];

export type ReplayState = {
  ms: number;
  total: number;
  playing: boolean;
  speed: Speed;
  /** Layers on the page, of `layers`. */
  shown: number;
  layers: number;
  /** Hand edits applied, of `steps`. */
  step: number;
  steps: number;
  /** The layer that just landed, or the edit that was just made. */
  label: string;
  /** The build follows a recording of the agent writing it; otherwise layers play in document order. */
  recorded: boolean;
  ready: boolean;
};

const END_PAUSE = 400;

/** Plays a design back on a read-only copy of it: first the build, layer by layer, then every hand edit. */
export class Replay {
  readonly store: StoreApi<ReplayState>;
  readonly player: Editor;
  readonly progress: ProgressStore = newProgress();
  private layers: Layer[] = [];
  private layerAt: number[] = [];
  private editAt: number[] = [];
  private beats: number[] = [];
  private docs: Doc[] = [];
  private root: Doc | null = null;
  private revealer: Revealer | null = null;
  private raf = 0;
  private last = 0;
  private stop: (() => void) | null = null;
  private applied = -1;

  constructor(private rootHtml: string, private timeline: Timeline | null, private edits: State[]) {
    this.player = new Editor(rootHtml);
    this.store = createStore<ReplayState>(() => ({ ms: 0, total: 0, playing: false, speed: 1, shown: 0, layers: 0, step: 0, steps: edits.length, label: "", recorded: false, ready: false }));
    this.stop = this.player.store.subscribe((now, before) => {
      if (now.ready && !before.ready) this.attach();
      if (!now.ready && before.ready) this.detach();
    });
  }

  get state() {
    return this.store.getState();
  }

  private attach() {
    const mirror = this.player.mirror;
    if (!mirror) return;
    this.root = this.player.doc;
    this.docs = [];
    this.applied = 0;
    this.layers = layersOf(this.root);
    const { times, recorded } = buildTimes(this.layers, this.timeline, this.rootHtml.length, serialise(this.root).length);
    this.layerAt = times;
    this.editAt = editTimes(times[times.length - 1] ?? 0, this.edits.map((e) => e.t));
    this.beats = [...times, ...this.editAt];
    const total = (this.beats[this.beats.length - 1] ?? 0) + END_PAUSE;
    this.revealer = new Revealer(mirror.page, (id) => mirror.el(id), accentColor());
    this.revealer.layers(this.layers.map((l) => l.id));
    this.progress.setState({ total: this.layers.length, names: this.layers.map((l) => l.name), depths: this.layers.map((l) => l.depth), shown: 0, ended: true, whole: true, done: false });
    this.store.setState({ total, layers: this.layers.length, recorded, ready: true });
    this.apply(this.state.ms, false);
  }

  private detach() {
    this.revealer = null;
    this.store.setState({ ready: false });
  }

  /** The design after `count` hand edits, with the ids of the state before it so the page is patched in place. */
  private docAt(count: number): Doc | null {
    if (count === 0) return this.root;
    for (let i = this.docs.length; i < count; i++) {
      const prev = i === 0 ? this.root : this.docs[i - 1];
      if (!prev) return null;
      try {
        this.docs.push(adoptIds(prev, parseDesign(this.edits[i]!.html)));
      } catch {
        this.docs.push(prev);
      }
    }
    return this.docs[count - 1] ?? null;
  }

  private apply(ms: number, enter: boolean) {
    const revealer = this.revealer;
    if (!revealer) return;
    const step = passed(this.editAt, ms);
    const shown = step > 0 ? this.layers.length : passed(this.layerAt, ms);
    if (step !== this.applied) {
      const doc = this.docAt(step);
      if (doc) this.player.present(doc);
      this.applied = step;
      revealer.keep();
    }
    if (step > 0) revealer.show(this.layers.length, false);
    else {
      if (revealer.count > shown || this.applied !== step) revealer.layers(this.layers.map((l) => l.id));
      revealer.show(shown, enter && !reducedMotion());
    }
    const label = step > 0 ? this.edits[step - 1]!.label : shown > 0 ? this.layers[shown - 1]!.name : "";
    if (this.progress.getState().shown !== shown) this.progress.setState({ shown });
    this.store.setState({ ms, shown, step, label });
  }

  scale(z: number) {
    this.revealer?.scale(z);
  }

  seek(ms: number, enter = false) {
    this.apply(Math.max(0, Math.min(this.state.total, ms)), enter);
  }

  play = () => {
    if (this.state.playing || !this.state.ready) return;
    if (this.state.ms >= this.state.total) this.seek(0);
    this.store.setState({ playing: true });
    this.last = performance.now();
    const tick = (at: number) => {
      if (!this.state.playing) return;
      const next = this.state.ms + (at - this.last) * this.state.speed;
      this.last = at;
      if (next >= this.state.total) {
        this.apply(this.state.total, true);
        this.store.setState({ playing: false });
        return;
      }
      this.apply(next, true);
      this.raf = requestAnimationFrame(tick);
    };
    this.raf = requestAnimationFrame(tick);
  };

  pause = () => {
    cancelAnimationFrame(this.raf);
    this.store.setState({ playing: false });
  };

  toggle = () => (this.state.playing ? this.pause() : this.play());

  setSpeed = (speed: Speed) => this.store.setState({ speed });

  /** One layer, or one edit, forward or back. */
  step = (by: 1 | -1) => {
    this.pause();
    const ms = this.state.ms;
    if (by > 0) {
      const next = this.beats.find((b) => b > ms);
      this.seek(next ?? this.state.total, true);
      return;
    }
    const at = passed(this.beats, ms);
    this.seek(at <= 1 ? 0 : this.beats[at - 2]!);
  };

  dispose() {
    this.pause();
    this.stop?.();
    this.stop = null;
  }
}
