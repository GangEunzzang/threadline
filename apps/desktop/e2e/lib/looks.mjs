// A stand-in journey command that "captures" a screen as a PNG drawn from the code: a phone-sized page with a header and rows,
// plus a coloured block when the screen's file contains a word. A feature that adds the word changes how that screen looks.

/** The journey script written into a fixture; run as `node <path> ` with THREADLINE_SCREEN and THREADLINE_RUN_DIR set. */
export const LOOKS_SCRIPT = String.raw`import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { deflateSync } from "node:zlib";

const screen = process.env.THREADLINE_SCREEN ?? "home";
const dir = process.env.THREADLINE_RUN_DIR ?? "run";
mkdirSync(dir, { recursive: true });
const looks = JSON.parse(readFileSync(new URL("./looks.json", import.meta.url), "utf8"));
const look = looks[screen] ?? {};
const has = look.file && existsSync(look.file) && readFileSync(look.file, "utf8").includes(look.word ?? "\u0000");

const W = 360, H = 720;
const px = Buffer.alloc(W * H * 4);
const fill = (x, y, w, h, [r, g, b]) => {
  for (let yy = y; yy < Math.min(H, y + h); yy++) for (let xx = x; xx < Math.min(W, x + w); xx++) px.set([r, g, b, 255], (yy * W + xx) * 4);
};
const tint = look.tint ?? [91, 86, 214];
fill(0, 0, W, H, [246, 246, 248]);
fill(0, 0, W, 64, tint);
for (let i = 0; i < 6; i++) fill(20, 96 + i * 64, W - 40, 44, [255, 255, 255]);
for (let i = 0; i < 6; i++) fill(32, 110 + i * 64, 120 + ((i * 37) % 90), 14, [214, 214, 222]);
if (has) {
  const [x, y, w, h] = look.box ?? [200, 560, 140, 72];
  fill(x, y, w, h, look.color ?? [23, 116, 74]);
}

const crc = (buf) => {
  let c = ~0;
  for (const b of buf) {
    c ^= b;
    for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
  }
  return ~c >>> 0;
};
const chunk = (type, data) => {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type), data]);
  const sum = Buffer.alloc(4);
  sum.writeUInt32BE(crc(body));
  return Buffer.concat([len, body, sum]);
};
const raw = Buffer.alloc((W * 4 + 1) * H);
for (let y = 0; y < H; y++) px.copy(raw, y * (W * 4 + 1) + 1, y * W * 4, (y + 1) * W * 4);
const ihdr = Buffer.alloc(13);
ihdr.writeUInt32BE(W, 0);
ihdr.writeUInt32BE(H, 4);
ihdr.set([8, 6, 0, 0, 0], 8);
const png = Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
writeFileSync(join(dir, "open.png"), png);
writeFileSync(join(dir, "manifest.json"), JSON.stringify({ target: "Phone", steps: [{ journey: "Look", name: "Open the screen", status: "pass", ms: 30, screenshot: "open.png" }] }));
console.log(screen + ": captured");
`;

/** A map screen whose journey captures it with the looks script. */
export const lookScreen = (id, name, route, files, command = "node journeys/looks.mjs") => ({
  id,
  name,
  route,
  files,
  journeys: [{ name: "Look", steps: ["Open the screen"], pass_when: "It opens", watch_out: "", command }],
});

/** Runs a screen on the repository and waits for the run to finish. */
export async function captureOnRepo(t, screen) {
  await t.rpc("map.run", { repo: t.repo, screen });
  await t.until(async () => {
    const runs = await t.rpc("map.runs", { repo: t.repo, screen, feature: null });
    return runs[0]?.finished_ms ? runs[0] : null;
  }, { timeout: 30_000, what: `${screen} to be captured on the repository` });
}

/** Runs a feature's screen checks and waits until every runnable screen it changes has a comparison. */
export async function captureFeature(t, id) {
  await t.rpc("qa.run_screens", { repo: t.repo, id });
  return t.until(async () => {
    const s = await t.rpc("qa.screens", { repo: t.repo, id });
    return !s.queue.current && s.queue.waiting.length === 0 && s.screens.filter((x) => x.runnable).every((x) => x.visual) ? s : null;
  }, { timeout: 60_000, what: `${id}'s screens to be captured and compared` });
}
