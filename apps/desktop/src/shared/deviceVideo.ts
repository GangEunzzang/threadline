/** One H.264 picture from the daemon's device video: Annex B bytes, with SPS and PPS in front of each key frame. */
export type Unit = { key: boolean; data: Uint8Array };

/** Reads the daemon's framing: a 4-byte big-endian length, a key flag byte, then that many bytes. */
export class UnitReader {
  private buf = new Uint8Array(0);

  push(chunk: Uint8Array): Unit[] {
    const joined = new Uint8Array(this.buf.length + chunk.length);
    joined.set(this.buf);
    joined.set(chunk, this.buf.length);
    const out: Unit[] = [];
    let at = 0;
    while (joined.length - at >= 5) {
      const size = new DataView(joined.buffer, joined.byteOffset + at, 4).getUint32(0);
      if (joined.length - at - 5 < size) break;
      out.push({
        key: joined[at + 4] === 1,
        data: joined.slice(at + 5, at + 5 + size),
      });
      at += 5 + size;
    }
    this.buf = joined.slice(at);
    return out;
  }
}

const hex = (n: number) => n.toString(16).padStart(2, "0");

/** The WebCodecs codec string (avc1.PPCCLL) from the SPS in a key frame, or null when there is none. */
export function codecOf(data: Uint8Array): string | null {
  for (let i = 0; i + 7 < data.length; i++) {
    if (data[i] === 0 && data[i + 1] === 0 && data[i + 2] === 1 && ((data[i + 3] ?? 0) & 0x1f) === 7) {
      return `avc1.${hex(data[i + 4] ?? 0)}${hex(data[i + 5] ?? 0)}${hex(data[i + 6] ?? 0)}`;
    }
  }
  return null;
}

/** How long the first picture may take before the run’s screenshots take over. */
const FIRST_FRAME_MS = 6000;
/** Decoder failures within this long that hand over to the screenshots; fewer wait for the next key frame. */
const ERRORS_WINDOW_MS = 20_000;
const MAX_ERRORS = 3;

export type Playback = { stop: () => void };

/**
 * Plays the daemon's device video into `canvas` with WebCodecs, drawing each picture as it is decoded.
 * A decoder error keeps the last good picture up and starts again at the next key frame.
 * Calls `onBroken` when this webview can't decode H.264, the stream ends, decoding keeps failing, or no picture comes in time.
 */
export function playDeviceVideo(url: string, canvas: HTMLCanvasElement, on: { frame: (width: number, height: number) => void; broken: () => void }): Playback {
  const abort = new AbortController();
  let ended = false;
  const fail = () => {
    if (ended) return;
    ended = true;
    abort.abort();
    on.broken();
  };
  if (typeof VideoDecoder === "undefined") {
    queueMicrotask(fail);
    return { stop: () => undefined };
  }
  const g = canvas.getContext("2d");
  let painted = false;
  const late = window.setTimeout(() => !painted && fail(), FIRST_FRAME_MS);
  let codec: string | null = null;
  let n = 0;
  let errors: number[] = [];
  const output = (frame: VideoFrame) => {
    // A viewer joining mid-stream gets every picture since the last key frame at once; only the newest is worth drawing.
    if (painted && decoder.decodeQueueSize > 1) {
      frame.close();
      return;
    }
    if (canvas.width !== frame.displayWidth || canvas.height !== frame.displayHeight) {
      canvas.width = frame.displayWidth;
      canvas.height = frame.displayHeight;
    }
    g?.drawImage(frame, 0, 0);
    frame.close();
    painted = true;
    on.frame(canvas.width, canvas.height);
  };
  const make = (): VideoDecoder =>
    new VideoDecoder({
      output,
      error: () => {
        const now = performance.now();
        errors = [...errors.filter((t) => now - t < ERRORS_WINDOW_MS), now];
        if (errors.length >= MAX_ERRORS) return fail();
        codec = null;
        decoder = make();
      },
    });
  let decoder = make();
  const feed = (u: Unit) => {
    if (u.key) {
      const c = codecOf(u.data);
      if (c && (c !== codec || decoder.state !== "configured")) {
        codec = c;
        decoder.configure({ codec: c, optimizeForLatency: true });
      }
    }
    if (!codec || decoder.state !== "configured") return;
    decoder.decode(
      new EncodedVideoChunk({
        type: u.key ? "key" : "delta",
        timestamp: (n++ * 1e6) / 30,
        data: u.data,
      }),
    );
  };
  void (async () => {
    try {
      const res = await fetch(url, { signal: abort.signal, cache: "no-store" });
      if (!res.ok || !res.body) return fail();
      const reader = res.body.getReader();
      const units = new UnitReader();
      for (;;) {
        const { value, done } = await reader.read();
        if (done) return fail();
        units.push(value).forEach(feed);
      }
    } catch {
      fail();
    }
  })();
  return {
    stop: () => {
      ended = true;
      window.clearTimeout(late);
      abort.abort();
      if (decoder.state !== "closed") decoder.close();
    },
  };
}
