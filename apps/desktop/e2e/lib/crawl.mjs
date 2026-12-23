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
    if (!content(p, box)) problems.push(`blank pane ${describe(p)} (${Math.round(box.right - box.left)}×${Math.round(box.bottom - box.top)} with no text, image or message)`);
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
export function layout() {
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

  // (d) More than one primary button to press.
  const primaries = [...root.querySelectorAll("button")].filter((b) => /(^|\s)_?primary_/.test(typeof b.className === "string" ? b.className : "") && shown(b) && clipped(b, b.getBoundingClientRect()));
  if (primaries.length > 1) out.push({ rule: "primaries", key: `primaries ${primaries.length > 3 ? "4+" : primaries.length}`, detail: `${primaries.length} primary buttons: ${primaries.map((b) => `"${say(b)}"`).join(", ")}` });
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
  constructor(t, name, { layout: guard = false, report = false } = {}) {
    this.t = t;
    this.guard = guard;
    this.reportOnly = report;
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

  /** Transitions off, so a highlight is read once, not half-way through fading. */
  async calm() {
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
    const found = await this.page.evaluate(layout).catch(() => []);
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
  async explore() {
    const done = new Set();
    let presses = 0;
    for (;;) {
      const all = await this.page.evaluate(controls);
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
    await this.page.reload();
    await this.calm();
    await this.settle();
  }

  /** Visits every sidebar entry (or the ones `only` names, by position) and explores each. */
  async run({ only, label = "" } = {}) {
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
      await this.explore();
      if (side.dialog) await this.page.keyboard.press("Escape");
      if (side.takeover) {
        await this.page.reload();
        await this.calm();
      }
    }
    if (!only) await this.gearPages(label);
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
    await this.page.reload();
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
  const c = new Crawler(t, name, options);
  for (const [step, fn] of passes) await t.step(step, () => fn(c));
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
  if (c.guard) await t.step("No new layout violation: overlapping text, cut-off text, raw paths or placeholders, more than one primary button", () => holdBaseline(c));
  return r;
}

/**
 * Compares what the crawl measured with `layout-baseline.json`. A violation the file doesn't list fails; one it lists that is gone is reported so it can be removed.
 * `LAYOUT_BASELINE=write` rewrites this fixture's list from the run (for the first baseline, or after fixing violations).
 */
function holdBaseline(c) {
  const all = existsSync(LAYOUT_BASELINE) ? JSON.parse(readFileSync(LAYOUT_BASELINE, "utf8")) : {};
  const known = new Set(all[c.name] ?? []);
  const found = [...c.layout.values()];
  const fresh = found.filter((v) => !known.has(v.key));
  const gone = [...known].filter((k) => !c.layout.has(k));
  console.log(`       layout: ${found.length} violations, ${fresh.length} new, ${gone.length} fixed since the baseline`);
  if (c.reportOnly) {
    for (const v of found) console.log(`       ${v.key}\n           ${v.detail}  (${v.page} › ${v.state})`);
    return;
  }
  if (process.env.LAYOUT_BASELINE === "write") {
    all[c.name] = found.map((v) => v.key).sort();
    writeFileSync(LAYOUT_BASELINE, `${JSON.stringify(Object.fromEntries(Object.entries(all).sort()), null, 2)}\n`);
    return;
  }
  if (gone.length) console.log(`       no longer seen (remove from e2e/layout-baseline.json): ${gone.slice(0, 8).join(" | ")}${gone.length > 8 ? ` (+${gone.length - 8})` : ""}`);
  if (fresh.length) throw new Error(fresh.map((v) => `${v.key}\n    ${v.detail}  (${v.page} › ${v.state})`).join("\n"));
}
