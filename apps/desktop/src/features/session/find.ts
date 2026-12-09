/** Every place `query` appears in the text under `root`, ignoring case, in reading order. */
export function findRanges(root: HTMLElement, query: string): Range[] {
  const q = query.trim().toLowerCase();
  if (!q) return [];
  const ranges: Range[] = [];
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
    acceptNode: (n) => (n.parentElement?.closest("[data-find-skip]") ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT),
  });
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const text = (node.textContent ?? "").toLowerCase();
    for (let at = text.indexOf(q); at >= 0; at = text.indexOf(q, at + q.length)) {
      const range = document.createRange();
      range.setStart(node, at);
      range.setEnd(node, at + q.length);
      ranges.push(range);
    }
  }
  return ranges;
}

type Highlights = { set: (name: string, h: unknown) => void; delete: (name: string) => void };
type HighlightCtor = new (...ranges: Range[]) => unknown;

function registry(): { highlights: Highlights; Highlight: HighlightCtor } | null {
  const css = globalThis.CSS as unknown as { highlights?: Highlights } | undefined;
  const Highlight = (globalThis as unknown as { Highlight?: HighlightCtor }).Highlight;
  return css?.highlights && Highlight ? { highlights: css.highlights, Highlight } : null;
}

/** Marks the matches with the CSS highlights `tl-find` and `tl-find-current`; without them, selects the current one. */
export function paint(ranges: Range[], current: number) {
  const r = registry();
  const at = ranges[current];
  if (!r) {
    const sel = window.getSelection();
    sel?.removeAllRanges();
    if (at) sel?.addRange(at);
    return;
  }
  r.highlights.set("tl-find", new r.Highlight(...ranges.filter((_, i) => i !== current)));
  if (at) r.highlights.set("tl-find-current", new r.Highlight(at));
  else r.highlights.delete("tl-find-current");
}

export function clearPaint() {
  const r = registry();
  r?.highlights.delete("tl-find");
  r?.highlights.delete("tl-find-current");
}
