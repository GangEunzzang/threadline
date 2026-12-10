import { mkdirSync, renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const slug = (s) => s.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 40);

/** The `manifest.json` a map run reads (docs/guide.md → Map), rewritten after every step so the run can be watched live. */
export class Evidence {
  constructor(dir, target) {
    this.dir = dir;
    this.target = target;
    this.steps = [];
    this.current = null;
    this.pending = [];
    this.n = 0;
    mkdirSync(dir, { recursive: true });
    this.write();
  }

  file(name, ext = "png") {
    this.n += 1;
    return `${String(this.n).padStart(3, "0")}-${slug(name) || "step"}.${ext}`;
  }

  plan(journeys) {
    this.pending = journeys.map((journey) => ({ journey, name: journey, status: "skip" }));
    this.write();
  }

  begin(journey, name) {
    this.pending = this.pending.filter((p) => !(p.journey === journey && p.name === journey));
    this.current = { journey, name, status: "pass" };
    this.write();
  }

  add(step) {
    this.steps.push(step);
    this.current = null;
    this.write();
  }

  setLive(file) {
    this.live = file;
    this.write();
  }

  setStream(stream) {
    this.stream = stream;
    this.write();
  }

  finish() {
    this.current = null;
    this.pending = [];
    this.live = undefined;
    this.stream = undefined;
    this.write();
  }

  write() {
    const body = { target: this.target, steps: this.steps, current: this.current ?? undefined, pending: this.pending, live: this.live, stream: this.stream };
    const tmp = join(this.dir, ".manifest.json.tmp");
    writeFileSync(tmp, JSON.stringify(body, null, 2));
    renameSync(tmp, join(this.dir, "manifest.json"));
  }
}
