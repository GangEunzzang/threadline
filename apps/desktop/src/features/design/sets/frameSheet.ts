type Sheets = Document & { adoptedStyleSheets?: CSSStyleSheet[] };

const sheets = new WeakMap<Document, Map<string, CSSStyleSheet>>();

/** Puts a stylesheet on a frame's page without adding a node to it, so the page still matches its design; an empty one takes it off. Where sheets can't be constructed, a style element at the end of the head stands in. */
export function setFrameCss(page: Document | null | undefined, key: string, css: string) {
  if (!page) return;
  const view = page.defaultView as (Window & { CSSStyleSheet?: typeof CSSStyleSheet }) | null;
  const doc = page as Sheets;
  if (view?.CSSStyleSheet && "adoptedStyleSheets" in doc && typeof view.CSSStyleSheet.prototype.replaceSync === "function") {
    let mine = sheets.get(page);
    if (!mine) sheets.set(page, (mine = new Map()));
    let sheet = mine.get(key);
    if (!sheet) {
      if (!css) return;
      sheet = new view.CSSStyleSheet();
      mine.set(key, sheet);
    }
    sheet.replaceSync(css);
    if (!doc.adoptedStyleSheets?.includes(sheet)) doc.adoptedStyleSheets = [...(doc.adoptedStyleSheets ?? []), sheet];
    return;
  }
  let tag = page.head?.querySelector<HTMLStyleElement>(`style[data-tl-sheet="${key}"]`) ?? null;
  if (!css) {
    tag?.remove();
    return;
  }
  if (!tag) {
    tag = page.createElement("style");
    tag.setAttribute("data-tl-sheet", key);
  }
  tag.textContent = css;
  page.head?.appendChild(tag);
}
