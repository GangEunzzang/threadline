import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

type Options = {
  count: number;
  keyOf: (index: number) => string;
  estimate: (index: number) => number;
  overscan?: number;
};

/** The first index whose row ends below `y`. */
function indexAt(offsets: Float64Array, y: number): number {
  let lo = 0;
  let hi = offsets.length - 2;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (offsets[mid + 1]! <= y) lo = mid + 1;
    else hi = mid;
  }
  return Math.max(0, lo);
}

/** Renders only the rows near the viewport; rows are measured as they appear, so wrapped lines and comment boxes get their real height. */
export function useVirtual({ count, keyOf, estimate, overscan = 600 }: Options) {
  const [el, setEl] = useState<HTMLElement | null>(null);
  const [sizes, setSizes] = useState<ReadonlyMap<string, number>>(() => new Map());
  const [view, setView] = useState({ top: 0, height: 800 });

  const offsets = useMemo(() => {
    const out = new Float64Array(count + 1);
    for (let i = 0; i < count; i++) out[i + 1] = out[i]! + (sizes.get(keyOf(i)) ?? estimate(i));
    return out;
  }, [count, keyOf, estimate, sizes]);

  const latest = useRef({ offsets, keyOf, count, el });
  useLayoutEffect(() => {
    latest.current = { offsets, keyOf, count, el };
  });

  useEffect(() => {
    if (!el) return;
    let frame = 0;
    const read = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => setView({ top: el.scrollTop, height: el.clientHeight }));
    };
    read();
    el.addEventListener("scroll", read, { passive: true });
    const ro = new ResizeObserver(read);
    ro.observe(el);
    return () => {
      cancelAnimationFrame(frame);
      el.removeEventListener("scroll", read);
      ro.disconnect();
    };
  }, [el]);

  const observer = useRef<ResizeObserver | null>(null);
  useEffect(() => () => observer.current?.disconnect(), []);

  const onSizes = useCallback((entries: ResizeObserverEntry[]) => {
    const { offsets: at, keyOf: key, count: n, el: box } = latest.current;
    const changes = new Map<string, number>();
    let shift = 0;
    const top = box?.scrollTop ?? 0;
    for (const entry of entries) {
      const target = entry.target as HTMLElement;
      const k = target.dataset.vkey;
      if (!k) continue;
      const h = entry.borderBoxSize?.[0]?.blockSize ?? target.getBoundingClientRect().height;
      const index = Number(target.dataset.vindex);
      const was = index < n && key(index) === k ? at[index + 1]! - at[index]! : null;
      if (was === h) continue;
      changes.set(k, h);
      if (was !== null && at[index + 1]! <= top) shift += h - was;
    }
    if (changes.size === 0) return;
    if (box && shift !== 0) box.scrollBy(0, shift);
    setSizes((prev) => new Map([...prev, ...changes]));
  }, []);

  const measure = useCallback(
    (node: HTMLElement | null) => {
      if (!node || typeof ResizeObserver === "undefined") return;
      observer.current ??= new ResizeObserver(onSizes);
      const ro = observer.current;
      ro.observe(node);
      return () => ro.unobserve(node);
    },
    [onSizes],
  );

  const start = count === 0 ? 0 : indexAt(offsets, Math.max(0, view.top - overscan));
  const end = count === 0 ? 0 : Math.min(count, indexAt(offsets, view.top + view.height + overscan) + 1);
  const total = offsets[count] ?? 0;

  const scrollTo = useCallback((index: number, align: "start" | "third" = "start") => {
    const { offsets: at, el: box } = latest.current;
    const y = at[index];
    if (!box || y === undefined) return;
    box.scrollTo({ top: Math.max(0, align === "third" ? y - box.clientHeight / 3 : y) });
  }, []);

  /** The row at the top edge of the viewport. */
  const topIndex = count === 0 ? 0 : indexAt(offsets, view.top + 1);

  return { scrollRef: setEl, start, end, before: offsets[start] ?? 0, after: total - (offsets[end] ?? total), measure, scrollTo, topIndex };
}
