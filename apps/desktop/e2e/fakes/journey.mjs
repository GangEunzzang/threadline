#!/usr/bin/env node
// A stand-in journey command for map journeys: writes manifest.json step by step like a real harness.
//   node journey.mjs <pass|fail> <steps> <ms per step> [--frames <dir>] [--stream <threadline cli>] [--device <udid>]
// --frames copies JPEGs from <dir> to live.jpg as it goes; --stream serves them through `threadline live`; --device names the simulator it drives.
import { spawn } from "node:child_process";
import { copyFileSync, readdirSync, renameSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const [result = "pass", count = "3", each = "300", ...rest] = process.argv.slice(2);
const opt = (name) => {
  const i = rest.indexOf(name);
  return i >= 0 ? rest[i + 1] : undefined;
};
const dir = process.env.THREADLINE_RUN_DIR;
const screen = process.env.THREADLINE_SCREEN ?? "screen";
const n = Number(count);
const names = Array.from({ length: n }, (_, i) => `Step ${i + 1}`);
const frames = opt("--frames");
const shots = frames ? readdirSync(frames).filter((f) => f.endsWith(".jpg")).sort().map((f) => join(frames, f)) : [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const write = (body) => {
  if (!dir) return;
  writeFileSync(join(dir, ".m.tmp"), JSON.stringify(body));
  renameSync(join(dir, ".m.tmp"), join(dir, "manifest.json"));
};

let live;
if (frames && dir) {
  let k = 0;
  const copy = () => {
    copyFileSync(shots[k++ % shots.length], join(dir, ".live.jpg"));
    renameSync(join(dir, ".live.jpg"), join(dir, "live.jpg"));
  };
  copy();
  live = setInterval(copy, 150);
}
let streamer;
const cli = opt("--stream");
if (cli && frames) {
  streamer = spawn(cli, ["live", "--", process.execPath, join(dirname(fileURLToPath(import.meta.url)), "frames.mjs"), frames], { stdio: ["ignore", "pipe", "inherit"], env: process.env });
  await new Promise((resolve) => streamer.stdout.once("data", resolve));
}

const steps = [];
for (let i = 0; i < n; i++) {
  write({ target: `Fake · ${screen}`, steps, current: { journey: "Fake", name: names[i], status: "pass" }, pending: names.slice(i + 1).map((name) => ({ journey: "Fake", name, status: "skip" })), live: frames ? "live.jpg" : undefined, device: opt("--device") });
  await sleep(Number(each));
  const failed = result === "fail" && i === n - 1;
  steps.push({ journey: "Fake", name: names[i], status: failed ? "fail" : "pass", detail: failed ? "The total didn’t show" : "", ms: Number(each), screenshot: shots[i % Math.max(1, shots.length)] ? `${i}.jpg` : undefined });
  if (dir && shots.length) copyFileSync(shots[i % shots.length], join(dir, `${i}.jpg`));
}
write({ target: `Fake · ${screen}`, steps, pending: [] });
clearInterval(live);
streamer?.kill();
console.log(`${screen}: ${steps.filter((s) => s.status === "pass").length} of ${n} steps passed`);
process.exit(result === "fail" ? 1 : 0);
