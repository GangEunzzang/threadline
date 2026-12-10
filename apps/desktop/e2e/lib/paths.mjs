import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const E2E = resolve(dirname(fileURLToPath(import.meta.url)), "..");
export const DESKTOP = resolve(E2E, "..");
export const ROOT = resolve(DESKTOP, "..", "..");
export const FAKES = join(E2E, "fakes");
export const FIXTURES = join(E2E, "fixtures");
export const JOURNEYS = join(E2E, "journeys");
export const MAP = join(ROOT, "threadline", "map.json");
