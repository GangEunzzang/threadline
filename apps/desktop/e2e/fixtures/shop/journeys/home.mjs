import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const dir = process.env.THREADLINE_RUN_DIR ?? "run";
mkdirSync(dir, { recursive: true });
const png = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==", "base64");
writeFileSync(join(dir, "step-1.png"), png);
writeFileSync(join(dir, "manifest.json"), JSON.stringify({ target: "Shop", steps: [{ journey: "Add to cart", name: "Open the page", status: "pass", ms: 40, screenshot: "step-1.png" }] }));
console.log("home: 1 step passed");
