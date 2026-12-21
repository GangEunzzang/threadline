import { ASSEMBLY_ATTR } from "../editor/dom/mirror";

const NOW = `${ASSEMBLY_ATTR}-now`;

const css = (accent: string, z: number) => {
  const line = Math.min(8, 1.25 / z).toFixed(2);
  const rise = Math.min(16, 4 / z).toFixed(2);
  return `
[${ASSEMBLY_ATTR}="wait"] { opacity: 0 !important; }
[${ASSEMBLY_ATTR}="in"] { animation: tl-asm-in 200ms cubic-bezier(0, 0, 0.2, 1) backwards; outline: ${line}px solid transparent; outline-offset: ${line}px; transition: outline-color 120ms cubic-bezier(0.2, 0, 0, 1); }
[${ASSEMBLY_ATTR}="in"][${NOW}] { outline-color: color-mix(in srgb, ${accent} 80%, transparent); transition-duration: 0ms; }
@keyframes tl-asm-in { from { opacity: 0; translate: 0 ${rise}px; } }
@media (prefers-reduced-motion: reduce) { [${ASSEMBLY_ATTR}="in"] { animation: none; transition: none; } }
`;
};

type Sheets = Document & { adoptedStyleSheets?: CSSStyleSheet[] };

/** Holds back the layers of a page that have not appeared yet and brings them in one by one. It writes only its own attribute, which the mirror never touches. */
export class Revealer {
  private ids: number[] = [];
  private shown = 0;
  private sheet: CSSStyleSheet | null = null;
  private tag: HTMLStyleElement | null = null;
  private z = 1;
  private current: Element | null = null;

  constructor(private page: Document, private el: (id: number) => Element | null, private accent: string) {
    this.style();
  }

  private style() {
    const text = css(this.accent, this.z);
    const view = this.page.defaultView as (Window & { CSSStyleSheet?: typeof CSSStyleSheet }) | null;
    const page = this.page as Sheets;
    if (view?.CSSStyleSheet && "adoptedStyleSheets" in page && typeof view.CSSStyleSheet.prototype.replaceSync === "function") {
      this.sheet ??= new view.CSSStyleSheet();
      this.sheet.replaceSync(text);
      if (!page.adoptedStyleSheets?.includes(this.sheet)) page.adoptedStyleSheets = [...(page.adoptedStyleSheets ?? []), this.sheet];
      return;
    }
    this.tag ??= this.page.createElement("style");
    this.tag.textContent = text;
    this.keep();
  }

  /** Where a style element stands in for a constructed sheet, a sync of the page takes it out; this puts it back. */
  keep() {
    if (this.tag && !this.tag.isConnected) this.page.head?.appendChild(this.tag);
  }

  /** Line widths and the rise are in screen pixels, whatever the zoom. */
  scale(z: number) {
    if (Math.abs(z - this.z) < 0.01) return;
    this.z = z;
    this.style();
  }

  get count() {
    return this.shown;
  }

  /** The page's layers in order, after the page changed. Layers not shown yet are held back before the next paint. */
  layers(ids: number[]) {
    this.ids = ids;
    this.shown = Math.min(this.shown, ids.length);
    this.keep();
    for (let i = this.shown; i < ids.length; i++) {
      const e = this.el(ids[i]!);
      if (e && e.getAttribute(ASSEMBLY_ATTR) !== "wait") e.setAttribute(ASSEMBLY_ATTR, "wait");
    }
  }

  /** Shows the first `count` layers. `enter` plays the entrance on the ones that appear; without it they are simply there. */
  show(count: number, enter: boolean) {
    const to = Math.max(0, Math.min(this.ids.length, count));
    for (let i = this.shown; i < to; i++) {
      const e = this.el(this.ids[i]!);
      if (!e) continue;
      if (enter) e.setAttribute(ASSEMBLY_ATTR, "in");
      else e.removeAttribute(ASSEMBLY_ATTR);
    }
    for (let i = to; i < this.shown; i++) this.el(this.ids[i]!)?.setAttribute(ASSEMBLY_ATTR, "wait");
    this.shown = to;
    this.mark(enter && to > 0 ? this.el(this.ids[to - 1]!) : null);
  }

  private mark(e: Element | null) {
    if (this.current === e) return;
    this.current?.removeAttribute(NOW);
    this.current = e;
    e?.setAttribute(NOW, "");
  }

  /** Everything is shown as the design is; nothing of the assembly is left on the page. */
  clear() {
    this.mark(null);
    for (const id of this.ids) this.el(id)?.removeAttribute(ASSEMBLY_ATTR);
    this.shown = this.ids.length;
  }
}

export function reducedMotion(): boolean {
  return typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/** The app's accent as the page inside a frame can use it. */
export function accentColor(): string {
  return getComputedStyle(document.documentElement).getPropertyValue("--tl-accent").trim() || "#5b56d6";
}
