#!/usr/bin/env node
// A stand-in for `idb video-stream --format mjpeg`: writes the JPEGs in <dir> to stdout, one after another, at <fps>.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const [dir, fps = "30"] = process.argv.slice(2);
const frames = readdirSync(dir).filter((f) => f.endsWith(".jpg")).sort().map((f) => readFileSync(join(dir, f)));
let i = 0;
process.stdout.on("error", () => process.exit(0));
setInterval(() => process.stdout.write(frames[i++ % frames.length]), 1000 / Number(fps));
