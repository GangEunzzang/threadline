// How much of a backend the map finds, and how much of what it shows is there, by a second method that shares no code
// with Threadline: truth.mjs finds the route declarations by pattern and follows FastAPI's include_router itself, and
// with --openapi (a file) or --app (`app.main:app`, asked through corpus/oracle.py) what the framework itself serves is
// compared too.
//
//   node apps/desktop/e2e/realuse/crosscheck.mjs                                 the generated big backend, held to 100%
//   node apps/desktop/e2e/realuse/crosscheck.mjs --repo <path> [--openapi <file.json>] [--app <module:app>] [--min 0.99]
//
// The repository is only read. Paths are printed only for the generated one (or with --show), so a private repository
// leaves numbers behind and nothing else.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { BIG, bigRepoFiles } from "../lib/bigrepo.mjs";
import * as truth from "./truth.mjs";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../../..");
const arg = (name) => (process.argv.includes(name) ? process.argv[process.argv.indexOf(name) + 1] : undefined);
const given = arg("--repo");
const min = Number(arg("--min") ?? (given ? 0.99 : 1));
const show = !given || process.argv.includes("--show");

const plain = (p) => `/${p.split("/").filter(Boolean).map((s) => s.replace(/\{[^}]*\}/g, "{}")).join("/")}`;
let failed = false;

/** Precision and recall of what the map shows against what `real` says there is. */
function compare(what, shown, real) {
  const found = [...real].filter((x) => shown.has(x)).length;
  const right = [...shown].filter((x) => real.has(x)).length;
  const precision = shown.size ? right / shown.size : 1;
  const recall = real.size ? found / real.size : 1;
  const ok = real.size > 0 && precision >= min && recall >= min;
  failed ||= !ok;
  console.log(`${ok ? "✓" : "✗"} ${what}: ${real.size} there, ${shown.size} shown, precision ${(precision * 100).toFixed(2)}%, recall ${(recall * 100).toFixed(2)}%`);
  if (show) {
    for (const x of [...real].filter((r) => !shown.has(r)).slice(0, 10)) console.log(`    missing  ${x}`);
    for (const x of [...shown].filter((s) => !real.has(s)).slice(0, 10)) console.log(`    invented ${x}`);
  }
}

let repo = given && resolve(given);
if (!repo) {
  repo = mkdtempSync(join(tmpdir(), "tl-crosscheck-"));
  process.on("exit", () => rmSync(repo, { recursive: true, force: true }));
  cpSync(join(ROOT, "apps/desktop/e2e/fixtures/bigco"), repo, { recursive: true });
  for (const [path, text] of Object.entries(bigRepoFiles())) {
    mkdirSync(dirname(join(repo, path)), { recursive: true });
    writeFileSync(join(repo, path), typeof text === "string" ? text : JSON.stringify(text));
  }
}
const [bin, ...before] = process.env.DOMAINS_BIN ? [process.env.DOMAINS_BIN] : ["cargo", "run", "-q", "-p", "tl-project", "--example", "domains", "--"];
const read = execFileSync(bin, [...before, repo, "--json"], { cwd: ROOT, encoding: "utf8", maxBuffer: 512 * 1024 * 1024 });
const map = JSON.parse(read);
console.log(`${map.endpoints.length} endpoints and ${map.tables.length} tables read in ${map.took_ms} ms`);

const files = truth.sources(repo);
const declared = truth.routeGrep(files);
const at = (e) => `${e.method} ${e.file}:${e.line}`;
const inCode = map.endpoints.filter((e) => !/\.(json|ya?ml)$/.test(e.file));
compare("route declarations, by file and line", new Set(inCode.map(at)), new Set(declared.map(at)));

const resolver = truth.fastapiPrefixes(files);
const full = new Set();
const known = new Set();
for (const d of declared) {
  const above = d.route === null ? null : resolver.prefixes(d.file, d.owner);
  if (!above) continue;
  known.add(at(d));
  for (const p of above) full.add(`${d.method} ${plain(p + d.route)} ${d.file}:${d.line}`);
}
if (full.size) {
  console.log(`  ${known.size} of ${declared.length} declarations have a full path the second resolver could follow`);
  compare("full paths, by a second resolver", new Set(inCode.filter((e) => known.has(at(e))).map((e) => `${e.method} ${plain(e.path)} ${e.file}:${e.line}`)), full);
}

const openapi = arg("--openapi");
if (openapi) {
  const spec = JSON.parse(readFileSync(openapi, "utf8"));
  const said = new Set(Object.entries(spec.paths).flatMap(([path, ops]) => Object.keys(ops).filter((m) => /^(get|post|put|patch|delete|head|options)$/.test(m)).map((m) => `${m.toUpperCase()} ${plain(path)}`)));
  compare("the framework's own OpenAPI", new Set(map.endpoints.filter((e) => e.method !== "WS").map((e) => `${e.method} ${plain(e.path)}`)), said);
}

const app = arg("--app");
if (app) {
  const said = JSON.parse(execFileSync("python3", [join(ROOT, "crates/tl-project/tests/corpus/oracle.py"), "--routes", "fastapi", repo, app], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 }));
  const spell = (line) => `${line.split(" ")[0]} ${plain(line.split(" ")[1])}`;
  compare("the running app's own routes", new Set(map.endpoints.map((e) => `${e.method} ${plain(e.path)}`)), new Set(said.map(spell)));
}

const tables = new Set();
for (const f of files.filter((f) => f.rel.endsWith(".py"))) for (const m of f.text.matchAll(/^\s+__tablename__\s*(?::[^=]*)?=\s*["']([^"']+)["']/gm)) tables.add(`${m[1]} ${f.rel}`);
if (tables.size) compare("tables with a written name", new Set(map.tables.filter((t) => tables.has(`${t.name} ${t.file}`) || new RegExp(`__tablename__.*["']${t.name}["']`).test(files.find((f) => f.rel === t.file)?.text ?? "")).map((t) => `${t.name} ${t.file}`)), tables);

const ids = map.areas.flatMap((a) => a.domains.map((d) => d.id));
const other = map.areas.find((a) => a.name === "Other")?.domains.length ?? 0;
const alone = new Set(ids).size === ids.length;
failed ||= !alone || other * 5 > ids.length;
console.log(`${alone && other * 5 <= ids.length ? "✓" : "✗"} ${ids.length} domains in ${map.areas.length} areas, ${other} in Other`);
if (!given && (map.endpoints.length !== BIG.endpoints || map.tables.length !== BIG.domains * 2)) {
  failed = true;
  console.log(`✗ the generator made ${BIG.endpoints} endpoints and ${BIG.domains * 2} tables`);
}
process.exit(failed ? 1 : 0);
