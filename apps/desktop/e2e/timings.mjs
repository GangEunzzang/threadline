#!/usr/bin/env node
// Refreshes timings.json, the seconds each screen's journeys take, which CI uses to cut even shards.
//   node apps/desktop/e2e/timings.mjs <results.json>…    (each e2e run writes one; CI keeps them as the e2e-results artifacts)
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const FILE = join(dirname(fileURLToPath(import.meta.url)), "timings.json");
const timings = JSON.parse(readFileSync(FILE, "utf8"));
const seen = {};
for (const path of process.argv.slice(2)) {
  for (const r of JSON.parse(readFileSync(path, "utf8"))) seen[r.screen] = (seen[r.screen] ?? 0) + r.ms / 1000;
}
if (!Object.keys(seen).length) {
  console.error("Name at least one results.json.");
  process.exit(2);
}
for (const [screen, seconds] of Object.entries(seen)) timings[screen] = Math.round(seconds);
writeFileSync(FILE, `${JSON.stringify(Object.fromEntries(Object.entries(timings).sort(([a], [b]) => a.localeCompare(b))), null, 2)}\n`);
console.log(`timings.json: ${Object.keys(seen).length} screens refreshed`);
