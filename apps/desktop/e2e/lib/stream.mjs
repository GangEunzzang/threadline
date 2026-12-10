import { createServer } from "node:http";

const BOUNDARY = "frame";

function send(res, jpeg) {
  res.write(`--${BOUNDARY}\r\nContent-Type: image/jpeg\r\nContent-Length: ${jpeg.length}\r\n\r\n`);
  res.write(jpeg);
  res.write("\r\n");
}

/** Serves JPEG frames as a multipart MJPEG stream on this Mac, the `stream` a journey command can name in manifest.json. */
export async function mjpegServer() {
  let last = null;
  const clients = new Set();
  const server = createServer((req, res) => {
    res.writeHead(200, { "Content-Type": `multipart/x-mixed-replace; boundary=${BOUNDARY}`, "Cache-Control": "no-store", "Access-Control-Allow-Origin": "*", Connection: "close" });
    clients.add(res);
    if (last) send(res, last);
    req.on("close", () => clients.delete(res));
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  // Browsers drop a multipart stream that goes quiet, and CDP only sends frames when the page repaints.
  const keepAlive = setInterval(() => last && clients.forEach((c) => send(c, last)), 500);
  return {
    url: `http://127.0.0.1:${server.address().port}/stream`,
    push(jpeg) {
      last = jpeg;
      for (const c of clients) send(c, jpeg);
    },
    async close() {
      clearInterval(keepAlive);
      for (const c of clients) c.end();
      await new Promise((resolve) => server.close(resolve));
    },
  };
}

/** The page as a live MJPEG stream, from Chromium's screencast. */
export async function screencast(context, page) {
  const out = await mjpegServer();
  const cdp = await context.newCDPSession(page);
  cdp.on("Page.screencastFrame", ({ data, sessionId }) => {
    out.push(Buffer.from(data, "base64"));
    cdp.send("Page.screencastFrameAck", { sessionId }).catch(() => undefined);
  });
  await cdp.send("Page.startScreencast", { format: "jpeg", quality: 70, maxWidth: 1440, maxHeight: 900, everyNthFrame: 1 });
  return {
    url: out.url,
    async close() {
      await cdp.send("Page.stopScreencast").catch(() => undefined);
      await out.close();
    },
  };
}

/** Pictures a second Threadline’s device video delivers (4-byte length, key flag, H.264), read for `ms` by a plain client; the first second, which replays from the last key frame, doesn’t count. */
export async function measureUnits(url, ms = 2000) {
  const res = await fetch(url);
  const reader = res.body.getReader();
  let buf = Buffer.alloc(0);
  let units = 0;
  let keys = 0;
  const end = Date.now() + ms;
  while (Date.now() < end) {
    const { value, done } = await Promise.race([reader.read(), new Promise((r) => setTimeout(() => r({ value: null, done: false }), Math.max(1, end - Date.now())))]);
    if (done) break;
    if (!value) continue;
    buf = Buffer.concat([buf, Buffer.from(value)]);
    while (buf.length >= 5 && buf.length - 5 >= buf.readUInt32BE(0)) {
      if (Date.now() > end - ms + 1000) units += 1;
      keys += buf[4] === 1 ? 1 : 0;
      buf = buf.subarray(5 + buf.readUInt32BE(0));
    }
  }
  await reader.cancel().catch(() => undefined);
  return { fps: units / ((ms - 1000) / 1000), keys };
}

/** Frames per second a stream delivers, read for `ms` by a plain client. */
export async function measureFps(url, ms = 2000) {
  const res = await fetch(url);
  const reader = res.body.getReader();
  const marker = Buffer.from(`--${BOUNDARY}\r\n`);
  let frames = 0;
  let carry = Buffer.alloc(0);
  const end = Date.now() + ms;
  while (Date.now() < end) {
    const { value, done } = await Promise.race([reader.read(), new Promise((r) => setTimeout(() => r({ value: null, done: false }), Math.max(1, end - Date.now())))]);
    if (done) break;
    if (!value) continue;
    const buf = Buffer.concat([carry, Buffer.from(value)]);
    let i = 0;
    while ((i = buf.indexOf(marker, i)) >= 0) {
      frames += 1;
      i += marker.length;
    }
    carry = buf.subarray(Math.max(0, buf.length - marker.length));
  }
  await reader.cancel().catch(() => undefined);
  return frames / (ms / 1000);
}
