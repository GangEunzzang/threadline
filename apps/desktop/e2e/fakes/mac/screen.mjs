// The pretend app on the pretend phone: a budget screen with an amount field and an Add button, kept in mac.json under `app`.
// Taps, typing and buttons change it; pictures and the element tree are drawn from it, so a journey can see its own actions land.
import { deflateSync, crc32 } from "node:zlib";
import { read, write } from "./state.mjs";

export const POINTS = { w: 393, h: 852 };
export const PIXELS = { w: 1080, h: 2400 };

const START = { screen: "home", typed: "", focused: false, landscape: false, url: null, taps: 0 };

export const app = () => ({ ...START, ...(read().app ?? {}) });
const save = (patch) => write({ app: { ...app(), ...patch } });

/** The screen's elements in iOS points. */
export function elements(s = app()) {
  const list = [
    { type: "Application", label: "Pocket", frame: { x: 0, y: 0, width: 393, height: 852 } },
    { type: "StaticText", label: s.url ? `Opened ${s.url}` : "This month", frame: { x: 24, y: 80, width: 345, height: 40 } },
    { type: "TextField", label: "Amount", value: s.typed, frame: { x: 24, y: 200, width: 345, height: 44 } },
    { type: "Button", label: "Add expense", frame: { x: 24, y: 600, width: 345, height: 48 } },
  ];
  if (s.screen === "saved") list.push({ type: "StaticText", label: `Saved ${s.typed || "0"}`, frame: { x: 24, y: 300, width: 345, height: 30 } });
  return list;
}

const inside = (f, x, y) => x >= f.x && x <= f.x + f.width && y >= f.y && y <= f.y + f.height;

/** A tap at a position in iOS points. */
export function tap(x, y) {
  const s = app();
  const hit = elements(s).reverse().find((e) => e.type !== "Application" && inside(e.frame, x, y));
  if (hit?.type === "Button") save({ screen: "saved", taps: s.taps + 1 });
  else if (hit?.type === "TextField") save({ focused: true, taps: s.taps + 1 });
  else save({ taps: s.taps + 1 });
}

export const type = (text) => save({ typed: app().typed + text });
export const key = (name) => {
  if (name === "backspace") save({ typed: app().typed.slice(0, -1) });
  if (name === "home") save({ ...START });
};
export const openUrl = (url) => save({ url });
export const rotate = (landscape) => save({ landscape });

function png(w, h, at) {
  const chunk = (kind, data) => {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const body = Buffer.concat([Buffer.from(kind), data]);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(body));
    return Buffer.concat([len, body, crc]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(w, 0);
  head.writeUInt32BE(h, 4);
  head[8] = 8;
  head[9] = 2;
  const rows = [];
  for (let y = 0; y < h; y++) {
    const row = Buffer.alloc(1 + w * 3);
    for (let x = 0; x < w; x++) row.set(at(x, y), 1 + x * 3);
    rows.push(row);
  }
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", head), chunk("IDAT", deflateSync(Buffer.concat(rows))), chunk("IEND", Buffer.alloc(0))]);
}

const COLORS = { StaticText: [70, 72, 84], TextField: [255, 255, 255], Button: [91, 86, 214] };

/** The screen as a PNG `width` pixels wide when upright; turned on its side when the app is in landscape. */
export function picture(width = 262) {
  const s = app();
  const height = Math.round((width * POINTS.h) / POINTS.w);
  const scale = width / POINTS.w;
  const els = elements(s).filter((e) => e.type !== "Application");
  const upright = (x, y) => {
    const px = x / scale;
    const py = y / scale;
    const hit = els.find((e) => inside(e.frame, px, py));
    if (!hit) return s.screen === "saved" ? [226, 244, 234] : [244, 244, 247];
    if (hit.type === "TextField" && s.typed) return px < hit.frame.x + 12 + s.typed.length * 9 && px > hit.frame.x + 12 && py > hit.frame.y + 14 && py < hit.frame.y + 30 ? [30, 30, 36] : [255, 255, 255];
    if (hit.label.startsWith("Saved")) return [23, 116, 74];
    return COLORS[hit.type];
  };
  return s.landscape ? png(height, width, (x, y) => upright(width - 1 - y, x)) : png(width, height, upright);
}

/** The elements as `uiautomator dump` prints them, in Android pixels. */
export function hierarchy() {
  const s = app();
  const sx = PIXELS.w / POINTS.w;
  const sy = PIXELS.h / POINTS.h;
  const esc = (t) => t.replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;");
  const cls = { Application: "android.widget.FrameLayout", StaticText: "android.widget.TextView", TextField: "android.widget.EditText", Button: "android.widget.Button" };
  const nodes = elements(s)
    .map((e, i) => {
      const f = e.frame;
      const b = `[${Math.round(f.x * sx)},${Math.round(f.y * sy)}][${Math.round((f.x + f.width) * sx)},${Math.round((f.y + f.height) * sy)}]`;
      const text = e.type === "TextField" ? e.value : e.type === "Application" ? "" : e.label;
      const desc = e.type === "TextField" ? e.label : "";
      return `<node index="${i}" text="${esc(text)}" class="${cls[e.type]}" content-desc="${esc(desc)}" clickable="${e.type === "Button" || e.type === "TextField"}" enabled="true" bounds="${b}" />`;
    })
    .join("");
  return `<?xml version='1.0' encoding='UTF-8' standalone='yes' ?><hierarchy rotation="${s.landscape ? 1 : 0}">${nodes}</hierarchy>`;
}

/** An Android tap in pixels of the screen as it is turned now. */
export function tapPixels(x, y) {
  const s = app();
  const [ux, uy] = s.landscape ? [PIXELS.w - 1 - y, x] : [x, y];
  tap((ux * POINTS.w) / PIXELS.w, (uy * POINTS.h) / PIXELS.h);
}
