import { deflateSync } from "node:zlib";

const TABLE = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});

function crc(buf) {
  let c = 0xffffffff;
  for (const b of buf) c = TABLE[(c ^ b) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const head = Buffer.alloc(8);
  head.writeUInt32BE(data.length, 0);
  head.write(type, 4, "ascii");
  const tail = Buffer.alloc(4);
  tail.writeUInt32BE(crc(Buffer.concat([head.subarray(4), data])), 0);
  return Buffer.concat([head, data, tail]);
}

/** A PNG of flat rectangles `[x, y, w, h, [r, g, b]]` on a background, so journeys have a real image without a binary fixture. */
export function png(width, height, background, rects) {
  const row = width * 3 + 1;
  const raw = Buffer.alloc(row * height);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      let color = background;
      for (const [rx, ry, rw, rh, c] of rects) if (x >= rx && x < rx + rw && y >= ry && y < ry + rh) color = c;
      raw.set(color, y * row + 1 + x * 3);
    }
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), chunk("IHDR", header), chunk("IDAT", deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
}

const INK = [27, 27, 31];
const LINE = [212, 212, 217];
const SOFT = [241, 241, 243];
const ACCENT = [91, 86, 214];

/** A rough wireframe of a checkout page: a header, two cards of rows and a pay button. */
export function checkoutSketch() {
  const rows = (x, y, n) => Array.from({ length: n }, (_, i) => [x, y + i * 44, 300, 14, LINE]);
  return png(960, 600, [255, 255, 255], [
    [0, 0, 960, 56, SOFT],
    [32, 20, 120, 16, INK],
    [32, 96, 220, 22, INK],
    [32, 148, 560, 400, SOFT],
    ...rows(56, 180, 7),
    [624, 148, 304, 260, SOFT],
    [648, 176, 160, 14, INK],
    [648, 216, 256, 12, LINE],
    [648, 248, 256, 12, LINE],
    [648, 280, 256, 12, LINE],
    [648, 340, 256, 44, ACCENT],
  ]);
}
