import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { FAKES, ROOT } from "./paths.mjs";

export const CLI = process.env.THREADLINE_CLI_BIN ?? join(process.env.CARGO_TARGET_DIR ?? join(ROOT, "target"), "debug", "threadline");

/** Phone-shaped JPEGs, each a different colour with its number, drawn in the page: what the stand-in app shows. */
export async function makeFrames(t, n = 8) {
  const dir = join(t.work, `frames-${Math.random().toString(36).slice(2, 8)}`);
  if (existsSync(dir)) return dir;
  mkdirSync(dir, { recursive: true });
  const jpegs = await t.page.evaluate((n) => {
    const out = [];
    for (let i = 0; i < n; i++) {
      const c = document.createElement("canvas");
      c.width = 390;
      c.height = 844;
      const g = c.getContext("2d");
      g.fillStyle = `hsl(${(i * 360) / n}, 55%, 92%)`;
      g.fillRect(0, 0, c.width, c.height);
      g.fillStyle = `hsl(${(i * 360) / n}, 60%, 40%)`;
      g.fillRect(24, 80, 342, 56);
      g.fillRect(24, 160 + i * 40, 200, 28);
      g.font = "bold 48px sans-serif";
      g.fillText(`Shop ${i + 1}`, 24, 260 + i * 40);
      out.push(c.toDataURL("image/jpeg", 0.8).split(",")[1]);
    }
    return out;
  }, n);
  jpegs.forEach((b64, i) => writeFileSync(join(dir, `${String(i).padStart(2, "0")}.jpg`), Buffer.from(b64, "base64")));
  return dir;
}

/**
 * A repository whose map has these screens, each run by the stand-in journey command (fakes/journey.mjs).
 * `screens`: [{ id, name, result: "pass" | "fail", steps, ms, stream, device }].
 */
export function fleet(t, screens, frames) {
  const command = (s) => [`node ${JSON.stringify(join(FAKES, "journey.mjs"))} ${s.result ?? "pass"} ${s.steps ?? 3} ${s.ms ?? 500}`, frames && `--frames ${JSON.stringify(frames)}`, s.stream && `--stream ${JSON.stringify(CLI)}`, s.device && `--device ${s.device}`].filter(Boolean).join(" ");
  const map = {
    areas: [
      {
        name: "Shop",
        screens: screens.map((s) => ({ id: s.id, name: s.name, route: `/${s.id}`, files: [`src/${s.id}.js`], journeys: [{ name: "Fake", steps: ["Open it"], pass_when: "It opens", watch_out: "", command: command(s) }] })),
      },
    ],
  };
  return t.fixture("shop", { files: { "threadline/map.json": map } });
}

/** Waits until the map's Run all has ended. */
export async function batchDone(t, timeout = 60_000) {
  return t.until(async () => {
    const m = await t.rpc("map.get", { repo: t.repo });
    return m.queue.batch?.finished_ms ? m.queue.batch : null;
  }, { timeout, what: "Run all to finish" });
}
