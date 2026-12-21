import { useEffect, useRef, useState } from "react";
import { Mirror } from "../editor/dom/mirror";
import { parseDesign, type Doc } from "../editor/model/source";
import { adoptIds } from "./adopt";
import { completePrefix, isWhole } from "./partial";
import type { ProgressStore } from "./progress";
import { accentColor, reducedMotion, Revealer } from "./reveal";
import { layersOf, STAGGER } from "./timeline";

const BLANK = "<!doctype html><html><head></head><body></body></html>";
/** A backlog, such as a file that landed whole, is on the page within this long. */
const DRAIN_MS = 2200;
const LINGER_MS = 500;

type Live = { mirror: Mirror; revealer: Revealer; doc: Doc; source: string };

/** One design coming together in its frame: what has been written is patched into the page, and its layers appear one after another. */
export function LiveFrame({ html, whole, title, zoom, className, progress, onDone }: { html: string | undefined; whole: boolean; title: string; zoom: number; className?: string; progress: ProgressStore; onDone?: () => void }) {
  const frame = useRef<HTMLIFrameElement>(null);
  const live = useRef<Live | null>(null);
  const [ready, setReady] = useState(0);
  const done = useRef(onDone);
  useEffect(() => {
    done.current = onDone;
  }, [onDone]);

  useEffect(() => {
    const now = live.current;
    if (!now || html == null) return;
    const source = whole ? html : completePrefix(html);
    if (source !== now.source && source.trim()) {
      let next: Doc;
      try {
        next = adoptIds(now.doc, parseDesign(source));
      } catch {
        if (whole) progress.setState({ whole, ended: true });
        return;
      }
      now.mirror.sync(next);
      now.doc = next;
      now.source = source;
      const layers = layersOf(next);
      now.revealer.layers(layers.map((l) => l.id));
      progress.setState({ total: layers.length, names: layers.map((l) => l.name), depths: layers.map((l) => l.depth), shown: Math.min(progress.getState().shown, layers.length), ended: whole || isWhole(html), whole, done: false });
    } else if (whole !== progress.getState().whole) progress.setState({ whole });
  }, [html, whole, ready, progress]);

  useEffect(() => live.current?.revealer.scale(zoom), [zoom, ready]);

  useEffect(() => {
    if (!ready) return;
    let raf = 0;
    let last = performance.now();
    let owed = 0;
    let finished = 0;
    const tick = (at: number) => {
      raf = requestAnimationFrame(tick);
      const now = live.current;
      if (!now) return;
      const state = progress.getState();
      const left = state.total - state.shown;
      if (left <= 0) {
        owed = 0;
        last = at;
        if (state.whole && !state.done) {
          finished ||= at;
          if (at - finished >= LINGER_MS) {
            now.revealer.clear();
            progress.setState({ done: true });
            done.current?.();
          }
        } else finished = 0;
        return;
      }
      finished = 0;
      const every = reducedMotion() ? 0 : Math.max(4, Math.min(STAGGER, DRAIN_MS / left));
      owed += at - last;
      last = at;
      const count = every === 0 ? left : Math.min(left, Math.floor(owed / every));
      if (count <= 0) return;
      owed -= count * every;
      now.revealer.show(state.shown + count, true);
      progress.setState({ shown: state.shown + count });
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [ready, progress]);

  return (
    <iframe
      ref={frame}
      className={className}
      srcDoc={BLANK}
      sandbox="allow-same-origin"
      title={title}
      tabIndex={-1}
      data-assembling
      onLoad={() => {
        const page = frame.current?.contentDocument;
        if (!page || live.current?.mirror.page === page) return;
        const doc = parseDesign(BLANK);
        const mirror = new Mirror(page);
        if (!mirror.attach(doc)) return;
        live.current = { mirror, doc, source: "", revealer: new Revealer(page, (id) => mirror.el(id), accentColor()) };
        setReady((n) => n + 1);
      }}
    />
  );
}
