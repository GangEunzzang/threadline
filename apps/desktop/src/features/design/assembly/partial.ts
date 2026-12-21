/** Text until their closing tag, never markup. */
const RAW = new Set(["script", "style", "textarea", "title"]);
/** Shown as one piece, so only once they are closed. */
const WHOLE = new Set(["svg", "math", "select", "template", "noscript", "iframe", "object", "canvas", "video", "audio", "picture"]);

const NAME = /^[a-zA-Z][^\s/>]*/;

/** Where a tag that starts at `from` ends, quotes respected; -1 while it is still being written. */
function tagEnd(src: string, from: number): number {
  let quote = "";
  for (let i = from; i < src.length; i++) {
    const c = src[i]!;
    if (quote) {
      if (c === quote) quote = "";
    } else if (c === '"' || c === "'") quote = c;
    else if (c === ">") return i + 1;
  }
  return -1;
}

/** The rules of a stylesheet that are whole, with any block left open around them closed. */
export function completeCss(css: string): string {
  let depth = 0;
  let last = 0;
  let open = 0;
  let quote = "";
  for (let i = 0; i < css.length; i++) {
    const c = css[i]!;
    if (quote) {
      if (c === "\\") i++;
      else if (c === quote) quote = "";
    } else if (c === '"' || c === "'") quote = c;
    else if (c === "/" && css[i + 1] === "*") {
      const end = css.indexOf("*/", i + 2);
      if (end < 0) break;
      i = end + 1;
    } else if (c === "{") depth++;
    else if (c === "}") {
      depth = Math.max(0, depth - 1);
      last = i + 1;
      open = depth;
    }
  }
  return css.slice(0, last) + "}".repeat(open);
}

/** How far a file reads as whole HTML while it is still being written: no half tag, no text cut mid-word, no element that only makes sense closed. Styles apply rule by rule as they arrive. */
export function completePrefix(src: string): string {
  let safe = 0;
  let i = 0;
  let held = "";
  let depth = 0;
  const keep = (to: number) => {
    if (!held) safe = to;
  };
  while (i < src.length) {
    const lt = src.indexOf("<", i);
    if (lt < 0) break;
    const next = src[lt + 1];
    if (next === undefined) break;
    if (next === "!" || next === "?") {
      keep(lt);
      const end = src.startsWith("<!--", lt) ? src.indexOf("-->", lt + 4) : src.indexOf(">", lt + 2);
      if (end < 0) break;
      i = end + (src.startsWith("<!--", lt) ? 3 : 1);
      keep(i);
      continue;
    }
    const closing = next === "/";
    const name = NAME.exec(src.slice(lt + (closing ? 2 : 1), lt + 66))?.[0].toLowerCase();
    if (!name) {
      // A bare `<` in text, such as `a < b`.
      i = lt + 1;
      continue;
    }
    keep(lt);
    const end = tagEnd(src, lt + 1);
    if (end < 0) break;
    if (closing) {
      if (held === name && --depth === 0) held = "";
      i = end;
      keep(i);
      continue;
    }
    if (RAW.has(name)) {
      const close = new RegExp(`</${name}\\s*>`, "i").exec(src.slice(end));
      if (!close) return name === "style" && !held ? `${src.slice(0, end)}${completeCss(src.slice(end))}</style>` : src.slice(0, safe);
      i = end + close.index + close[0].length;
      keep(i);
      continue;
    }
    if (WHOLE.has(name) && !src.slice(lt, end).endsWith("/>")) {
      if (!held) {
        held = name;
        depth = 1;
      } else if (held === name) depth++;
    }
    i = end;
    keep(i);
  }
  return src.slice(0, safe);
}

/** The file ends the way a finished HTML document does. */
export function isWhole(src: string): boolean {
  return /<\/html\s*>\s*$/i.test(src);
}
