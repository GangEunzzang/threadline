// The "click everything" crawler: visits every sidebar page and every tree item, tab, segment and filter option it finds,
// and checks each state for blank panes, page errors, stuck spinners and a selection that doesn't follow the click.
//   await crawl(t, "pocket", [["Every sidebar page", (c) => c.run()], …])   →  findings, also in <evidence>/crawl-pocket/crawl.json
// CRAWL_SHOTS=all keeps a screenshot of every state; otherwise only of the states with a finding.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { E2E } from "./paths.mjs";

/** Layout violations that were there when the guard was added, by fixture. It may only shrink (scripts/ratchets.mjs → layout-baseline). */
export const LAYOUT_BASELINE = join(E2E, "layout-baseline.json");

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const slug = (s) => s.toLowerCase().replace(/[^a-z0-9가-힣]+/g, "-").replace(/^-|-$/g, "").slice(0, 60);

const STUCK_MS = 10_000;
const PER_PAGE = 70;
const PER_GROUP = 24;
const OPTIONS = 6;

/** Runs in the page: every control the crawler may press, in DOM order, with a stable key. */
function controls() {
  const CONTROLS = "button[aria-current], [role=tab], [role=radio], select";
  const visible = (el) => {
    const r = el.getBoundingClientRect();
    return r.width > 0 && r.height > 0 && el.checkVisibility({ opacityProperty: true, visibilityProperty: true });
  };
  const name = (el) => (el.getAttribute("aria-label") || el.textContent || "").replace(/\s+/g, " ").trim().slice(0, 80);
  const groupOf = (el) => el.closest("nav, [role=tablist], [role=listbox], [role=radiogroup]") ?? el.closest("[role=toolbar], [role=group], section, ul, dialog, [role=dialog]") ?? document.body;
  const groupName = (g) => (g === document.body ? "page" : `${g.getAttribute("role") ?? g.tagName.toLowerCase()}:${g.getAttribute("aria-label") ?? ""}`);
  const dialog = document.querySelector("dialog[open], [role=dialog]");
  const root = dialog ?? document.querySelector("main");
  if (!root) return [];
  const out = [];
  const els = new Map();
  const seen = new Map();
  const groups = new Map();
  const groupKey = (g) => {
    if (!groups.has(g)) groups.set(g, `${groupName(g)}#${[...groups.values()].filter((k) => k.startsWith(groupName(g))).length}`);
    return groups.get(g);
  };
  for (const el of root.querySelectorAll(CONTROLS)) {
    if (!visible(el) || el.disabled || el.closest("[aria-hidden=true], [inert], header")) continue;
    const kind = el.tagName === "SELECT" ? "select" : (el.getAttribute("role") ?? "item");
    const g = groupOf(el);
    const base = `${kind}|${groupKey(g)}|${kind === "select" ? el.getAttribute("aria-label") ?? "" : name(el)}`;
    const n = seen.get(base) ?? 0;
    seen.set(base, n + 1);
    const options = kind === "select" ? [...el.options].filter((o) => !o.disabled).map((o) => o.value) : [];
    els.set(`${base}|${n}`, el);
    out.push({ key: `${base}|${n}`, kind, group: kind === "select" ? `${base}|${n}` : groupKey(g), label: kind === "select" ? (el.getAttribute("aria-label") ?? "select") : name(el), options });
  }
  window.__crawlEls = els;
  return out;
}

/** Runs in the page: what's wrong with the screen as it is now. */
function inspect({ clicked }) {
  const problems = [];
  const visible = (el) => {
    const r = el.getBoundingClientRect();
    return r.width > 0 && r.height > 0 && el.checkVisibility({ opacityProperty: true, visibilityProperty: true });
  };
  const view = { left: 0, top: 0, right: innerWidth, bottom: innerHeight };
  const clip = (r, c) => ({ left: Math.max(r.left, c.left), top: Math.max(r.top, c.top), right: Math.min(r.right, c.right), bottom: Math.min(r.bottom, c.bottom) });
  const area = (r) => Math.max(0, r.right - r.left) * Math.max(0, r.bottom - r.top);
  const CHROME = "select, option, input, textarea, [role=toolbar], [role=tablist], [aria-hidden=true], header";
  const MEDIA = "img, canvas, video, iframe, picture, object";
  const content = (el, box) => {
    const walk = document.createTreeWalker(el, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, {
      acceptNode: (n) => (n.nodeType === 1 && n.matches(CHROME) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT),
    });
    for (let n = walk.nextNode(); n; n = walk.nextNode()) {
      if (n.nodeType === 3) {
        if (!n.textContent.trim() || !n.parentElement || !visible(n.parentElement)) continue;
        const range = document.createRange();
        range.selectNodeContents(n);
        if (area(clip(range.getBoundingClientRect(), box)) > 0) return true;
      } else if (n.matches(MEDIA) || (n.matches("svg") && n.getBoundingClientRect().width >= 32)) {
        if (visible(n) && area(clip(n.getBoundingClientRect(), box)) > 0) return true;
      }
    }
    return false;
  };
  const describe = (el) => {
    const label = el.getAttribute("aria-label");
    const cls = /^_?([a-zA-Z]+)_/.exec(typeof el.className === "string" ? el.className : "")?.[1] ?? "";
    return `${el.tagName.toLowerCase()}${label ? `[aria-label="${label}"]` : ""}${cls ? `.${cls}` : ""}`;
  };
  const dialog = [...document.querySelectorAll("dialog[open], [role=dialog]")].find(visible);
  const root = dialog ?? document.querySelector("main");
  if (!root) return { problems: ["no main region"], busy: 0 };
  const rootBox = clip(root.getBoundingClientRect(), view);
  const panes = [root, ...root.querySelectorAll("*")].filter((el) => {
    if (el.matches(CHROME) || el.closest(CHROME) || !visible(el)) return false;
    const box = clip(el.getBoundingClientRect(), rootBox);
    if (box.right - box.left < 120 || box.bottom - box.top < 120) return false;
    const cs = getComputedStyle(el);
    if (/(auto|scroll)/.test(cs.overflowY) || el.matches("main, aside, nav, article, section, [role=region], [role=tabpanel], dialog, [role=dialog], [role=list], ul, ol")) return true;
    return Number(cs.flexGrow) > 0 && el.children.length > 0;
  });
  for (const p of panes) {
    const box = clip(p.getBoundingClientRect(), rootBox);
    // A pane the window cuts off may show only the top of its first card; its words are just below the fold.
    const cut = p.getBoundingClientRect().bottom > rootBox.bottom ? { ...box, bottom: box.bottom + 120 } : box;
    if (!content(p, cut)) problems.push(`blank pane ${describe(p)} (${Math.round(box.right - box.left)}×${Math.round(box.bottom - box.top)} with no text, image or message)`);
  }
  for (const el of root.querySelectorAll("*")) {
    if (el.scrollWidth > el.clientWidth + 1 && /(auto|scroll)/.test(getComputedStyle(el).overflowX) && el.matches("nav, aside, [role=tree], [role=list], ul")) {
      problems.push(`sideways scroll in ${describe(el)} (${el.scrollWidth}px of content in ${el.clientWidth}px)`);
    }
  }

  if (clicked) {
    const el = window.__crawlTarget;
    if (el && el.isConnected) {
      if (el.tagName === "SELECT") {
        if (el.value !== clicked.value) problems.push(`select "${clicked.label}" shows ${JSON.stringify(el.value)} after picking ${JSON.stringify(clicked.value)}`);
      } else {
        const on = (x) => ["true", "page", "step", "location"].includes(x.getAttribute("aria-current") ?? "") || x.getAttribute("aria-selected") === "true" || x.getAttribute("aria-checked") === "true";
        if (!on(el)) problems.push(`"${clicked.label}" isn't marked selected after clicking it`);
        const group = el.closest("nav, [role=tablist], [role=radiogroup]");
        if (group) {
          const items = [...group.querySelectorAll("button[aria-current], [role=tab], [role=radio]")].filter((x) => visible(x) && x.closest("nav, [role=tablist], [role=radiogroup]") === group);
          const others = items.filter((x) => x !== el && on(x));
          if (others.length) problems.push(`"${clicked.label}" was clicked but ${others.map((x) => `"${(x.textContent ?? "").trim().slice(0, 40)}"`).join(", ")} still shows selected`);
          const bg = (x) => getComputedStyle(x).backgroundColor;
          const clear = (c) => /rgba\(0, 0, 0, 0\)|transparent/.test(c);
          const rest = items.filter((x) => x !== el).map(bg);
          const usual = rest.sort((p, q) => rest.filter((c) => c === q).length - rest.filter((c) => c === p).length)[0];
          const name = (x) => `"${(x.textContent ?? "").trim().slice(0, 40)}"`;
          const lit = items.filter((x) => x !== el && bg(x) !== usual);
          if (bg(el) !== usual && lit.some((x) => bg(x) === bg(el))) problems.push(`"${clicked.label}" was clicked but ${lit.filter((x) => bg(x) === bg(el)).map(name).join(", ")} still looks selected`);
          if (bg(el) === usual && clear(usual) && lit.length) problems.push(`"${clicked.label}" has no highlight but ${lit.map(name).join(", ")} still has one`);
        }
      }
    }
  }
  const busy = [...document.querySelectorAll("[aria-busy=true], [role=progressbar]:not([aria-valuenow])")].filter(visible).length;
  return { problems, busy };
}


/**
 * Runs in the page: what is wrong with how the screen is laid out, whatever it shows.
 * Each violation is `{ rule, key, detail }`; `key` names the elements by tag and CSS-module class, never by their text, so it is stable across runs.
 */
export function layout(options) {
  const { english = true } = options ?? {};
  const out = [];
  const view = { left: 0, top: 0, right: innerWidth, bottom: innerHeight };
  const hit = (r, c) => ({ left: Math.max(r.left, c.left), top: Math.max(r.top, c.top), right: Math.min(r.right, c.right), bottom: Math.min(r.bottom, c.bottom) });
  const wide = (r) => r.right - r.left;
  const tall = (r) => r.bottom - r.top;
  const describe = (el) => {
    const cls = /^_?([a-zA-Z][\w-]*?)_[\w-]+/.exec(typeof el.className === "string" ? el.className : "")?.[1] ?? "";
    const role = el.getAttribute("role");
    return `${el.tagName.toLowerCase()}${cls ? `.${cls}` : role ? `[${role}]` : ""}`;
  };
  const say = (el) => (el.textContent ?? "").replace(/\s+/g, " ").trim().slice(0, 60);
  const dialog = [...document.querySelectorAll("dialog[open], [role=dialog]")].find((d) => d.getBoundingClientRect().height > 0);
  const root = dialog ?? document.body;
  const SKIP = "script, style, noscript, svg, canvas, iframe, video, select, option, textarea, input, [aria-hidden=true], [inert], .tl-sr-only, .xterm, .cm-editor, .ProseMirror";
  const shown = (el) => el.checkVisibility({ opacityProperty: true, visibilityProperty: true });
  /** The part of `rect` that every clipping ancestor and the window lets through. */
  const clipped = (el, rect) => {
    let r = hit(rect, view);
    for (let p = el; p && p !== document.documentElement; p = p.parentElement) {
      const cs = getComputedStyle(p);
      if (cs.overflowX !== "visible" || cs.overflowY !== "visible") r = hit(r, p.getBoundingClientRect());
      if (cs.position === "fixed") break;
      if (wide(r) <= 0 || tall(r) <= 0) return null;
    }
    return wide(r) > 0 && tall(r) > 0 ? r : null;
  };
  const mono = (el) => /mono|menlo|courier|consolas/i.test(getComputedStyle(el).fontFamily.split(",")[0] ?? "");

  // Every run of text on screen, as the boxes its glyphs take.
  const texts = [];
  const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let n = walk.nextNode(); n; n = walk.nextNode()) {
    const el = n.parentElement;
    if (!el || !n.textContent.trim() || el.closest(SKIP) || !shown(el)) continue;
    const range = document.createRange();
    range.selectNodeContents(n);
    const boxes = [...range.getClientRects()].map((r) => clipped(el, r)).filter((r) => r && wide(r) >= 2 && tall(r) >= 6);
    if (boxes.length) texts.push({ el, boxes, text: n.textContent });
  }

  // (a) Two texts drawn on the same pixels, with nothing opaque between them.
  // A menu, a popover, a sticky bar or a toast is meant to cover what is under it: something positioned out of the flow with a fill of its own.
  // A button that sits on overflowing text in the same row is not.
  const layer = (el, stop) => {
    let fill = false;
    let floats = false;
    for (let p = el; p && p !== stop; p = p.parentElement) {
      const cs = getComputedStyle(p);
      const m = /rgba?\(([^)]+)\)/.exec(cs.backgroundColor);
      const parts = m ? m[1].split(/[,/ ]+/).filter(Boolean).map(Number) : [];
      if (m && (parts.length < 4 || parts[3] > 0.6)) fill = true;
      if (/fixed|absolute|sticky/.test(cs.position) || p.tagName === "DIALOG") floats = true;
    }
    return fill && floats;
  };
  const common = (a, b) => {
    for (let p = a; p; p = p.parentElement) if (p.contains(b)) return p;
    return document.body;
  };
  const seenPair = new Set();
  for (let i = 0; i < texts.length; i++) {
    for (let j = i + 1; j < texts.length; j++) {
      const a = texts[i];
      const b = texts[j];
      if (a.el === b.el || a.el.contains(b.el) || b.el.contains(a.el)) continue;
      let over = null;
      for (const x of a.boxes) {
        for (const y of b.boxes) {
          const o = hit(x, y);
          if (wide(o) >= 4 && tall(o) >= 5) over = o;
        }
      }
      if (!over) continue;
      const top = document.elementFromPoint((over.left + over.right) / 2, (over.top + over.bottom) / 2);
      const upper = top && a.el.contains(top) ? a : top && b.el.contains(top) ? b : null;
      if (!upper) continue;
      const lower = upper === a ? b : a;
      if (layer(upper.el, common(upper.el, lower.el))) continue;
      const key = `overlap ${describe(lower.el)} × ${describe(upper.el)}`;
      if (seenPair.has(key)) continue;
      seenPair.add(key);
      out.push({ rule: "overlap", key, detail: `"${say(lower.el)}" under "${say(upper.el)}"` });
    }
  }

  const seen = new Set();
  const once = (rule, el, detail) => {
    const key = `${rule} ${describe(el)}`;
    if (seen.has(key)) return;
    seen.add(key);
    out.push({ rule, key, detail });
  };
  for (const { el, text } of texts) {
    // (b) Text cut off by its own box with no ellipsis and no full text on hover.
    const cs = getComputedStyle(el);
    const cutX = el.scrollWidth > el.clientWidth + 1 && /hidden|clip/.test(cs.overflowX);
    const cutY = el.scrollHeight > el.clientHeight + 3 && /hidden|clip/.test(cs.overflowY) && !cs.webkitLineClamp?.match(/\d/);
    const says = cs.textOverflow === "ellipsis" || !!el.closest("[title]");
    if ((cutX || cutY) && !says && el.clientWidth > 8) once("clipped", el, `"${say(el)}" is cut ${cutX ? `at ${el.clientWidth}px of ${el.scrollWidth}px` : `at ${el.clientHeight}px of ${el.scrollHeight}px tall`} with no ellipsis or title`);
    // (c) Machine values in what a person reads.
    if (/\/Users\/[^/\s]+\//.test(text)) once("raw-path", el, `absolute path in "${say(el)}"`);
    if (!mono(el) && !el.closest("code, pre, kbd")) {
      // `/orders/{order_id}` is an endpoint's path, not a template that leaked.
      if (/(^|[^/\w-])\{[a-z][a-z0-9_]*\}/i.test(text.replace(/\/[\w./{}-]*/g, " "))) once("raw-placeholder", el, `placeholder in "${say(el)}"`);
      if (/(^|[\s"'(])\/?[\w.-]+\/[\w./-]*\.(svg|png|ico)\b/i.test(text)) once("raw-asset-path", el, `asset path in "${say(el)}"`);
    }
  }

  // (d) More than one primary button to press. The two halves of a split button (the action and its menu, touching) are one.
  const filled = [...root.querySelectorAll("button")].filter((b) => /(^|\s)_?primary_/.test(typeof b.className === "string" ? b.className : "") && shown(b) && clipped(b, b.getBoundingClientRect()));
  const touches = (a, b) => {
    const [x, y] = [a.getBoundingClientRect(), b.getBoundingClientRect()];
    return Math.abs(x.top - y.top) <= 1 && Math.abs(x.height - y.height) <= 1 && Math.abs(x.right - y.left) <= 2;
  };
  const primaries = filled.filter((b) => !filled.some((a) => a !== b && a.parentElement === b.parentElement && touches(a, b)));
  if (primaries.length > 1) out.push({ rule: "primaries", key: `primaries ${primaries.length > 3 ? "4+" : primaries.length}`, detail: `${primaries.length} primary buttons: ${primaries.map((b) => `"${say(b)}"`).join(", ")}` });

  // (e) The filled button undoes or removes something. The key holds the word from the list below, never the button's own text.
  const DESTRUCTIVE = /연결 끊기|연결 해제|삭제|지우기|제거|초기화|버리기|폐기|되돌리기|로그아웃|disconnect|delete|remove|clear|reset|discard|erase|sign out|log out|revoke|uninstall/i;
  for (const b of primaries) {
    const word = DESTRUCTIVE.exec(b.getAttribute("aria-label") || b.textContent || "")?.[0];
    if (word && !seen.has(`destructive-primary ${word.toLowerCase()}`)) {
      seen.add(`destructive-primary ${word.toLowerCase()}`);
      out.push({ rule: "destructive-primary", key: `destructive-primary ${word.toLowerCase()}`, detail: `"${say(b)}" is the filled primary button` });
    }
  }

  /** An element with no class of its own is named with the nearest ancestor that has one. */
  const within = (el) => {
    const own = describe(el);
    if (/[.[]/.test(own)) return own;
    for (let p = el.parentElement; p && p !== document.body; p = p.parentElement) if (/[.[]/.test(describe(p))) return `${own} in ${describe(p)}`;
    return own;
  };
  const lineHeight = (el) => {
    const cs = getComputedStyle(el);
    return Number.parseFloat(cs.lineHeight) || Number.parseFloat(cs.fontSize) * 1.5 || 20;
  };
  /** How many lines an element's own text takes. */
  const linesOf = (el) => {
    const range = document.createRange();
    range.selectNodeContents(el);
    const tops = new Set();
    for (const r of range.getClientRects()) if (r.width >= 2 && r.height >= 6) tops.add(Math.round(r.top / 4));
    return tops.size;
  };

  // (f) A squashed column: one cell wraps to many lines in a sliver of the table, so its row is several lines tall and the cells beside it are mostly empty.
  const SQUASH_LINES = 5;
  const SQUASH_WIDTH = 200;
  let rows = 0;
  for (const row of root.querySelectorAll("tr, [role=row]")) {
    if (rows++ > 400) break;
    if (row.closest(SKIP) || !shown(row)) continue;
    const cells = [...row.children].filter((c) => c.matches("td, th, [role=cell], [role=gridcell], [role=columnheader]"));
    if (cells.length < 2) continue;
    const full = row.getBoundingClientRect();
    for (const cell of cells) {
      const box = cell.getBoundingClientRect();
      if (tall(box) < SQUASH_LINES * lineHeight(cell)) continue;
      const narrow = wide(box) < SQUASH_WIDTH || wide(box) < wide(full) * 0.2;
      if (!narrow || linesOf(cell) < SQUASH_LINES) continue;
      const roomy = cells.some((c) => c !== cell && wide(c.getBoundingClientRect()) > wide(box) * 1.5 && linesOf(c) <= 2);
      if (roomy) once("squashed", row.closest("table, [role=table], [role=grid]") ?? row, `a ${Math.round(wide(box))}px column wraps "${say(cell)}" to ${linesOf(cell)} lines (${Math.round(tall(box))}px rows) beside wider columns of one or two lines`);
    }
  }

  // (g) A list that grows with the data and shows all of it: more than 30 of the same row or card, with nothing that cuts it.
  const UNCAPPED = 30;
  const ROWISH = "li, tr, article, [role=row], [role=listitem], [role=option], [role=treeitem], [role=menuitem]";
  const CAP = /더 보기|모두 보기|전체 보기|이전 메시지|show [\d,]+ more|show all|show more|earlier messages/i;
  const capped = (list) => {
    for (let p = list, up = 0; p && up < 3; p = p.parentElement, up++) {
      if (p.querySelector("[data-count-more]")) return true;
      if ([...p.querySelectorAll("button")].some((b) => CAP.test(b.textContent ?? ""))) return true;
    }
    return false;
  };
  for (const list of root.querySelectorAll("*")) {
    // A document's own bullets and tables are its author's; the renderer cuts a table at 60 rows by itself.
    if (list.children.length <= UNCAPPED || list.closest(SKIP) || list.matches("select, datalist, svg, [data-doc] ul, [data-doc] ol, [data-doc] tbody") || !shown(list)) continue;
    const kinds = new Map();
    for (const c of list.children) {
      const classed = /[.[]/.test(describe(c));
      if (!c.matches(ROWISH) && !(classed && c.matches("div, a, button, section, details"))) continue;
      if (c.getBoundingClientRect().height < 12) continue;
      kinds.set(describe(c), (kinds.get(describe(c)) ?? 0) + 1);
    }
    for (const [kind, n] of kinds) {
      if (n <= UNCAPPED || capped(list)) continue;
      const key = `uncapped ${within(list)} > ${kind}`;
      if (seen.has(key)) continue;
      seen.add(key);
      out.push({ rule: "uncapped", key, detail: `${n} ${kind} in a row with no "show more", no group and no window over them` });
    }
  }

  // (h) A Korean particle template that was never resolved: "파일이(가)", "A와(과) B".
  const PARTICLE = /[이을와은]\([가를과는]\)|\((이|을|으|와|은)\)(가|를|로|과|는|나|라)?/;
  for (const { el, text } of texts) {
    if (el.closest("code, pre, kbd, [data-quoted], [data-doc]")) continue;
    const m = PARTICLE.exec(text);
    if (m) once("particle", el, `"${m[0]}" in "${say(el)}"`);
  }

  // (i) A count and the rows it counts: `data-count-of="name"` on the number, `data-count-list="name"` on the list under it.
  const firstNumber = (el) => {
    const raw = el.getAttribute("data-count") ?? /\d[\d,]*/.exec(el.textContent ?? "")?.[0];
    return raw == null ? null : Number(String(raw).replaceAll(",", ""));
  };
  for (const el of root.querySelectorAll("[data-count-of]")) {
    if (!shown(el)) continue;
    const name = el.getAttribute("data-count-of");
    let list = null;
    for (let p = el.parentElement; p && !list; p = p.parentElement) list = [...p.querySelectorAll("[data-count-list]")].find((l) => l.getAttribute("data-count-list") === name) ?? null;
    if (!list) continue;
    const said = firstNumber(el);
    const more = list.querySelector(":scope > [data-count-more]");
    const mounted = [...list.children].filter((c) => !c.hasAttribute("data-count-more")).length;
    const held = list.hasAttribute("data-count-total") ? Number(list.getAttribute("data-count-total")) : mounted + Number(more?.getAttribute("data-count-more") ?? 0);
    const reachable = mounted + Number(more?.getAttribute("data-count-more") ?? 0);
    if (said === null || said !== held || (list.hasAttribute("data-count-total") && more && reachable !== held)) {
      const key = `count-mismatch ${name}`;
      if (seen.has(key)) continue;
      seen.add(key);
      out.push({ rule: "count-mismatch", key, detail: `"${say(el)}" says ${said}, the list under it holds ${held} (${mounted} shown${more ? `, ${more.getAttribute("data-count-more")} behind "show more"` : ""})` });
    }
  }

  // (j) A sentence in English in the Korean interface. Code, quoted material and a document's own text are not the interface's words.
  if (english && (document.documentElement.lang || "").startsWith("ko")) {
    const NOT_OURS = "code, pre, kbd, samp, blockquote, q, [data-quoted], [data-doc], [contenteditable=true], [lang]:not(html)";
    for (const { el, text } of texts) {
      if (el.closest(NOT_OURS) || mono(el)) continue;
      const line = text.replace(/\s+/g, " ").trim();
      const inline = getComputedStyle(el).display.startsWith("inline");
      if (/[\u3131-\uD79D]/.test(line) || (inline && /[\u3131-\uD79D]/.test(el.parentElement?.textContent ?? ""))) continue;
      // Words only: a path, a flag, an identifier or a file name is not part of a sentence ("POST /orders/bulk/archive" is one word).
      const words = line.split(" ").filter((w) => /^[A-Za-z][A-Za-z'’-]*[.,:;!?]?$/.test(w));
      const lower = words.filter((w) => /^[a-z]/.test(w)).length;
      if (words.length >= 4 && lower >= 3) once("english", el, `"${say(el)}"`);
    }
  }
  return out;
}

/** Runs in the page: the sidebar's entries, top to bottom. */
function sidebar() {
  const side = document.querySelector("aside");
  if (!side) return [];
  const items = [...side.querySelectorAll("nav button")].filter((b) => !b.hasAttribute("aria-pressed") && b.getBoundingClientRect().height > 0);
  window.__crawlSide = items;
  return items.map((b) => (b.textContent ?? "").replace(/\s+/g, " ").replace(/\d+$/, "").trim() || (b.getAttribute("aria-label") ?? ""));
}

export class Crawler {
  constructor(t, name, { layout: guard = false, report = false, partial = false, english = true } = {}) {
    this.t = t;
    this.guard = guard;
    this.english = english;
    this.reportOnly = report;
    this.partial = partial;
    this.layout = new Map();
    this.page = t.page;
    this.name = name;
    this.findings = [];
    this.states = [];
    this.where = "start";
    this.inflight = new Set();
    this.dir = join(t.evidence.dir, `crawl-${name}`);
    this.all = process.env.CRAWL_SHOTS === "all";
    mkdirSync(this.dir, { recursive: true });
    const rpc = (r) => r.url().includes("/__tl/rpc");
    // Each request is counted by itself, and a reload forgets the old page's: a request that ends late must not hide a newer one.
    this.page.on("request", (r) => rpc(r) && this.inflight.add(r));
    this.page.on("requestfinished", (r) => this.inflight.delete(r));
    this.page.on("requestfailed", (r) => this.inflight.delete(r));
    this.page.on("framenavigated", (f) => f === this.page.mainFrame() && this.inflight.clear());
    this.page.on("console", (m) => {
      if (m.type() === "error") this.note(`console error: ${m.text().slice(0, 300)}`);
    });
    this.page.on("pageerror", (e) => this.note(`page error: ${String(e?.message ?? e).slice(0, 300)}`));
  }

  /** A page that doesn't load in 45 s is a finding, not the end of the crawl: the rest is still measured. */
  async reload() {
    try {
      await this.page.reload({ timeout: 45_000 }); // why: 300 reloads of a big repository in one run; a slow one on a busy runner is not a stall
    } catch {
      this.note("the page didn't finish loading within 45 s");
      await this.page.goto(this.t.ui.url, { timeout: 45_000 }).catch(() => undefined); // why: the same 45 s for the second try
    }
  }

  /** Transitions off, so a highlight is read once, not half-way through fading. Waits for the app to draw first: a reload on a busy machine can take seconds. */
  async calm() {
    await this.page.locator("aside nav button").first().waitFor({ timeout: 20_000 }).catch(() => undefined);
    await this.page.addStyleTag({ content: "*, *::before, *::after { transition: none !important; }" });
  }

  note(problem) {
    this.pending = [...(this.pending ?? []), problem];
  }

  /** Waits until no RPC is in flight and nothing is busy; a spinner still there after 10 s is a finding. */
  async settle() {
    const started = Date.now();
    let quiet = 0;
    let busy = 0;
    while (Date.now() - started < STUCK_MS) {
      busy = await this.page.evaluate(() => [...document.querySelectorAll("[aria-busy=true], [role=progressbar]:not([aria-valuenow])")].filter((el) => el.getBoundingClientRect().height > 0).length).catch(() => 0);
      quiet = this.inflight.size === 0 && busy === 0 ? quiet + 1 : 0;
      if (quiet >= 3) return null;
      await sleep(60);
    }
    return busy ? `spinner still showing after ${STUCK_MS / 1000}s` : null;
  }

  async check(label, clicked) {
    const size = this.page.viewportSize();
    await this.page.mouse.move((size?.width ?? 1440) - 1, (size?.height ?? 900) - 1);
    const stuck = await this.settle();
    const { problems } = await this.page.evaluate(inspect, { clicked });
    if (stuck) problems.push(stuck);
    problems.push(...(this.pending ?? []));
    this.pending = [];
    const n = this.states.length + 1;
    const state = { n, page: this.where, label, problems };
    this.states.push(state);
    if (process.env.CRAWL_LOG) console.log(`       ${String(n).padStart(3)} ${this.where} › ${label}`);
    const fresh = this.guard ? await this.measure(state) : [];
    if (problems.length || this.all || fresh.length) {
      state.screenshot = `${String(n).padStart(3, "0")}-${slug(`${this.where}-${label}`) || "state"}.png`;
      await this.page.screenshot({ path: join(this.dir, state.screenshot) }).catch(() => undefined);
    }
    for (const p of problems) this.findings.push({ page: this.where, state: label, problem: p, screenshot: state.screenshot });
    return problems;
  }

  /** The route the page is on, for a violation's key: the view's name, never a title or an id. */
  async route() {
    const view = await this.view().catch(() => null);
    try {
      return JSON.parse(view ?? "{}").name ?? "?";
    } catch {
      return "?";
    }
  }

  /** Layout violations of the state on screen; returns the ones not seen before in this crawl. */
  async measure(state) {
    const found = await this.page.evaluate(layout, { english: this.english }).catch(() => []);
    if (!found.length) return [];
    const route = await this.route();
    const fresh = [];
    for (const v of found) {
      const key = `${v.key} @ ${route}`;
      if (this.layout.has(key)) continue;
      const entry = { key, rule: v.rule, detail: v.detail, page: state.page, state: state.label, n: state.n };
      this.layout.set(key, entry);
      fresh.push(entry);
    }
    state.layout = fresh.map((v) => v.key);
    return fresh;
  }

  async press(c, option) {
    const handle = await this.page.evaluateHandle((key) => {
      const el = window.__crawlEls.get(key) ?? null;
      window.__crawlTarget = el;
      return el;
    }, c.key);
    const el = handle.asElement();
    if (!el) return false;
    if (c.kind === "select") await el.selectOption(option);
    else await el.click({ timeout: 3_000 });
    return true;
  }

  /** Every group of controls on the current page, then each new group a click reveals, up to PER_PAGE presses. */
  async explore({ skip } = {}) {
    const done = new Set();
    let presses = 0;
    for (;;) {
      const all = (await this.page.evaluate(controls)).filter((c) => !skip?.(c));
      const next = all.find((c) => !done.has(c.group));
      if (!next || presses >= PER_PAGE) return;
      done.add(next.group);
      const group = all.filter((c) => c.group === next.group).slice(0, PER_GROUP);
      const sequence = [];
      if (next.kind === "select") {
        const sel = group[0];
        for (const o of sel.options.slice(0, OPTIONS)) sequence.push({ c: sel, option: o, label: `${sel.label || "select"} = ${o || "(none)"}` });
        if (sel.options.length > 1) sequence.push({ c: sel, option: sel.options[0], label: `${sel.label || "select"} back to ${sel.options[0] || "(none)"}` });
      } else {
        for (const c of group) sequence.push({ c, label: c.label });
        if (group.length > 1) sequence.push({ c: group[0], label: `${group[0].label} again` });
      }
      let home = await this.view();
      for (const s of sequence) {
        if (presses >= PER_PAGE) return;
        const here = await this.page.evaluate(controls);
        if (!here.some((c) => c.key === s.c.key) && home && (await this.view()) !== home) {
          await this.go(home);
          await this.page.evaluate(controls);
        }
        home = await this.view();
        let ok = false;
        try {
          ok = await this.press(s.c, s.option);
        } catch (e) {
          this.note(`couldn't press "${s.label}": ${String(e?.message ?? e).split("\n")[0]}`);
        }
        presses++;
        if (!ok) continue;
        await this.check(`${s.c.kind} ${s.label}`, s.c.kind === "select" ? { label: s.c.label, value: s.option } : { label: s.c.label });
        if (!this.inDialog && (await this.page.evaluate(() => !!document.querySelector("dialog[open], [role=dialog]")))) {
          await this.check(`${s.c.kind} ${s.label} › dialog`, null);
          await this.page.keyboard.press("Escape");
        }
      }
    }
  }

  view() {
    return this.page.evaluate((repo) => localStorage.getItem(`threadline.view.${repo}`), this.t.repo);
  }

  /** Back to a view a click left, so the rest of its list can still be pressed. */
  async go(view) {
    await this.page.evaluate(([repo, view]) => localStorage.setItem(`threadline.view.${repo}`, view), [this.t.repo, view]);
    await this.reload();
    await this.calm();
    await this.settle();
  }

  /** Another window size and theme for what is visited next. Violations keep one list per fixture, whatever the window. */
  async at({ width, height, theme }) {
    await this.page.setViewportSize({ width, height });
    await this.page.evaluate((name) => localStorage.setItem("threadline.theme", name), theme);
    await this.reload();
    await this.calm();
    await this.settle();
  }

  /** Opens a view by route and checks it as it opens, pressing nothing. */
  async look(where, view) {
    this.where = where;
    this.inDialog = false;
    await this.page.evaluate(([repo, view]) => localStorage.setItem(`threadline.view.${repo}`, JSON.stringify(view)), [this.t.repo, view]);
    await this.reload();
    await this.calm();
    await this.check("opened", null);
  }

  /** Every page of Settings, from its own list, so a page added later is walked too. `explore: false` only opens each. */
  async settings({ label = "", explore = true } = {}) {
    const nav = "main nav [role=group] > div > button:first-child";
    this.where = `${label}settings`;
    this.inDialog = false;
    await this.page.evaluate(([repo, view]) => localStorage.setItem(`threadline.view.${repo}`, JSON.stringify(view)), [this.t.repo, { name: "settings", at: "general" }]);
    await this.reload();
    await this.calm();
    await this.settle();
    const names = await this.page.locator(nav).allTextContents();
    if (names.length < 10) this.findings.push({ page: this.where, state: "opened", problem: `Settings lists ${names.length} pages; the crawler expected its whole list` });
    const look = () => this.page.evaluate(() => [localStorage.getItem("threadline.lang"), localStorage.getItem("threadline.theme")]);
    const before = await look();
    for (let i = 0; i < names.length; i++) {
      this.where = `${label}settings › ${names[i].trim()}`;
      await this.page.locator(nav).nth(i).click();
      await this.check("opened", null);
      if (!explore) continue;
      await this.explore({ skip: (c) => c.group.startsWith("nav:") });
      // Language and Theme are settings too: pressing them must not change what the rest of the crawl measures.
      if ((await look()).join() !== before.join()) {
        await this.page.evaluate(([lang, theme]) => {
          for (const [key, value] of [["threadline.lang", lang], ["threadline.theme", theme]]) {
            if (value === null) localStorage.removeItem(key);
            else localStorage.setItem(key, value);
          }
        }, before);
        await this.reload();
        await this.calm();
        await this.settle();
      }
    }
    return names.length;
  }

  /** Visits every sidebar entry (or the ones `only` names, by position) and explores each. */
  async run({ only, label = "", explore = true } = {}) {
    await this.calm();
    const entries = await this.page.evaluate(sidebar);
    for (let i = 0; i < entries.length; i++) {
      if (only && !only.includes(i)) continue;
      this.where = `${label}${entries[i]}`;
      this.inDialog = false;
      await this.page.evaluate(sidebar);
      await this.page.evaluate((i) => window.__crawlSide[i]?.click(), i);
      await this.check("opened", null);
      const side = await this.page.evaluate((i) => {
        const b = window.__crawlSide[i];
        const others = window.__crawlSide.filter((x) => x !== b && x.isConnected && x.getAttribute("aria-current") === "page");
        return { dialog: !!document.querySelector("dialog[open], [role=dialog]"), takeover: !b?.isConnected, current: b?.getAttribute("aria-current"), others: others.length };
      }, i);
      if (!side.dialog && !side.takeover && side.current !== "page") this.findings.push({ page: this.where, state: "opened", problem: "the sidebar doesn't mark this page as current" });
      if (side.others && !side.dialog) this.findings.push({ page: this.where, state: "opened", problem: `${side.others} other sidebar entries still look current` });
      this.inDialog = side.dialog;
      if (explore) await this.explore();
      if (side.dialog) await this.page.keyboard.press("Escape");
      if (side.takeover) {
        await this.reload();
        await this.calm();
      }
    }
    if (!only && explore) await this.gearPages(label);
    return entries;
  }

  /** The pages behind the gear menu at the bottom of the sidebar: Settings, then Agents. */
  async gearPages(label) {
    for (const i of [0, 1]) {
      const gear = this.page.locator("aside button[aria-haspopup=menu]").last();
      await gear.click();
      const item = this.page.locator("aside [role=menu] button").nth(i);
      this.where = `${label}${((await item.textContent()) ?? "").trim()}`;
      this.inDialog = false;
      await item.click();
      await this.check("opened", null);
      await this.explore();
    }
  }

  /** Opens a view by route (e.g. a feature) and explores it. */
  async visit(where, view) {
    this.where = where;
    this.inDialog = false;
    await this.page.evaluate(([repo, view]) => localStorage.setItem(`threadline.view.${repo}`, JSON.stringify(view)), [this.t.repo, view]);
    await this.reload();
    await this.calm();
    await this.check("opened", null);
    await this.explore();
  }

  report() {
    const body = { fixture: this.name, states: this.states.length, findings: this.findings, layout: [...this.layout.values()], visited: this.states.map((s) => `${s.page} · ${s.label}${s.problems.length ? " ✗" : ""}`) };
    writeFileSync(join(this.dir, "crawl.json"), JSON.stringify(body, null, 2));
    return body;
  }
}

/** One journey's crawl, recorded as steps: one per pass, then a step that fails with every finding. */
export async function crawl(t, name, passes, options) {
  // CRAWL_PASSES=settings,generated runs only the passes whose name holds one of the words, and only reports.
  const only = process.env.CRAWL_PASSES?.toLowerCase().split(",").filter(Boolean);
  const c = new Crawler(t, name, only ? { ...options, partial: true } : options);
  for (const [step, fn] of passes) if (!only || only.some((word) => step.toLowerCase().includes(word))) await t.step(step, () => fn(c));
  const r = c.report();
  const pages = new Set(c.states.map((s) => s.page)).size;
  console.log(`       crawled ${pages} pages, ${r.states} states, ${r.findings.length} findings`);
  await t.step(`${pages} pages and ${r.states} states: no blank pane, error, stuck spinner or wrong selection`, async () => {
    if (r.findings.length) {
      const seen = new Map();
      for (const f of r.findings) seen.set(f.problem, [...(seen.get(f.problem) ?? []), `${f.page} › ${f.state}`]);
      throw new Error([...seen].map(([p, at]) => `${p}  @ ${at.slice(0, 3).join(" | ")}${at.length > 3 ? ` (+${at.length - 3})` : ""}`).join("\n"));
    }
  });
  if (c.guard) await t.step("No new layout violation: overlap, cut-off text, raw paths or placeholders, primaries, squashed columns, uncapped lists, particles, counts, English sentences", () => holdBaseline(c));
  return r;
}

/** Who fixes a violation, from the page it was measured on: the list in the baseline is kept by owner so each can shrink its own. */
const OWNERS = { feature: "feature", workers: "feature", thread: "feature", docs: "knowledge", rules: "knowledge", decisions: "knowledge", sessions: "knowledge", automations: "knowledge" };
export const ownerOf = (key) => OWNERS[/ @ ([\w-]+)$/.exec(key)?.[1] ?? ""] ?? "rest";
/** A fixture's baseline as one list, whether it is kept by owner or (older) as a plain list. */
export const baselineKeys = (entry) => (Array.isArray(entry) ? entry : Object.values(entry ?? {}).flat());

/**
 * Compares what the crawl measured with `layout-baseline.json`. A violation the file doesn't list fails; one it lists that is gone is reported so it can be removed.
 * `LAYOUT_BASELINE=write` rewrites this fixture's lists from the run (for the first baseline, or after fixing violations).
 */
function holdBaseline(c) {
  const all = existsSync(LAYOUT_BASELINE) ? JSON.parse(readFileSync(LAYOUT_BASELINE, "utf8")) : {};
  const known = new Set(baselineKeys(all[c.name]));
  const found = [...c.layout.values()];
  const fresh = found.filter((v) => !known.has(v.key));
  const gone = [...known].filter((k) => !c.layout.has(k));
  const byRule = new Map();
  for (const v of found) byRule.set(v.rule, (byRule.get(v.rule) ?? 0) + 1);
  console.log(`       layout: ${found.length} violations, ${fresh.length} new, ${gone.length} fixed since the baseline${found.length ? ` (${[...byRule].map(([r, n]) => `${r} ${n}`).join(", ")})` : ""}`);
  if (c.reportOnly) {
    for (const v of found) console.log(`       ${v.key}\n           ${v.detail}  (${v.page} › ${v.state})`);
    return;
  }
  if (c.partial && process.env.LAYOUT_BASELINE !== "add") {
    for (const v of fresh) console.log(`       new: ${v.key}\n           ${v.detail}  (${v.page} › ${v.state})`);
    return;
  }
  // `add` keeps what is listed and adds what this run found: for a run of some passes, when a rule is new.
  if (process.env.LAYOUT_BASELINE === "write" || process.env.LAYOUT_BASELINE === "add") {
    const owners = {};
    const keys = process.env.LAYOUT_BASELINE === "add" ? [...new Set([...known, ...found.map((v) => v.key)])] : found.map((v) => v.key);
    for (const key of keys.sort()) (owners[ownerOf(key)] ??= []).push(key);
    all[c.name] = Object.fromEntries(Object.entries(owners).sort());
    writeFileSync(LAYOUT_BASELINE, `${JSON.stringify(Object.fromEntries(Object.entries(all).sort()), null, 2)}\n`);
    return;
  }
  if (gone.length) console.log(`       no longer seen (remove from e2e/layout-baseline.json): ${gone.slice(0, 8).join(" | ")}${gone.length > 8 ? ` (+${gone.length - 8})` : ""}`);
  if (fresh.length) throw new Error(fresh.map((v) => `${v.key}\n    ${v.detail}  (${v.page} › ${v.state})`).join("\n"));
}
