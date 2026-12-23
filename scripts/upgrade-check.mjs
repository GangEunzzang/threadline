#!/usr/bin/env node
// Opens a data folder a previous release wrote with a newer build and checks nothing is lost.
//   node scripts/upgrade-check.mjs --old <threadline-daemon of the old release> --new <threadline-daemon>
//       The old service writes a record, stops; the new one opens the same folder twice. Run at release.
//   node scripts/upgrade-check.mjs --fixture [--new <threadline-daemon>]
//       The same check from the committed copy of what v0.1.1 wrote (scripts/release/fixtures). Run on pull requests.
//   node scripts/upgrade-check.mjs --write-fixture --old <threadline-daemon of v0.1.1>
//       Regenerates that copy.
import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { pathToFileURL } from "node:url";
import { args, assert, Checks, E2E, git, logTrouble, ROOT, sandbox } from "./release/lib.mjs";
import { lost, seed, snapshot } from "./release/upgrade.mjs";

const { startDaemon, stopDaemon } = await import(pathToFileURL(join(E2E, "lib", "daemon.mjs")).href);
const { makeRepo } = await import(pathToFileURL(join(E2E, "lib", "repo.mjs")).href);

const opt = args();
const FIXTURE = join(ROOT, "scripts", "release", "fixtures", "data-v0.1.1");
// The folder the fixture was written in. It has no person's name in it, and the record keeps it as the place the repositories used to be.
const FIXTURE_ROOT = "/private/tmp/threadline-upgrade-fixture";
const TOKEN = "{{ROOT}}";
const newBin = opt.new ?? process.env.THREADLINE_DAEMON_BIN ?? join(process.env.CARGO_TARGET_DIR ?? join(ROOT, "target"), "debug", "threadline-daemon");

function repos(work, env) {
  const prior = { ...process.env };
  Object.assign(process.env, { HOME: env.HOME, GIT_CONFIG_GLOBAL: env.GIT_CONFIG_GLOBAL, GIT_AUTHOR_DATE: "2026-01-01T00:00:00Z", GIT_COMMITTER_DATE: "2026-01-01T00:00:00Z" });
  try {
    return { shop: makeRepo(join(work, "repos", "shop"), "shop"), pocket: makeRepo(join(work, "repos", "pocket"), "pocket") };
  } finally {
    for (const k of ["HOME", "GIT_CONFIG_GLOBAL", "GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"]) prior[k] === undefined ? delete process.env[k] : (process.env[k] = prior[k]);
  }
}

async function withDaemon(bin, box, name, fn) {
  const log = join(box.work, `${name}.log`);
  const prior = process.env.THREADLINE_DAEMON_BIN;
  process.env.THREADLINE_DAEMON_BIN = bin;
  const daemon = await startDaemon({ dataDir: box.dataDir, env: box.env, log });
  prior === undefined ? delete process.env.THREADLINE_DAEMON_BIN : (process.env.THREADLINE_DAEMON_BIN = prior);
  try {
    return await fn(daemon.client);
  } finally {
    await stopDaemon(daemon);
    const trouble = logTrouble(log);
    if (trouble.length) throw new Error(`${name} logged trouble: ${trouble.slice(0, 3).join(" | ")}`);
  }
}

function files(dir, base = dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? files(join(dir, e.name), base) : e.isFile() ? [relative(base, join(dir, e.name))] : []));
}

function dumpDb(file) {
  const db = new DatabaseSync(file, { readOnly: true });
  const objects = db.prepare("SELECT type, name, tbl_name, sql FROM sqlite_master WHERE sql IS NOT NULL AND name NOT LIKE 'sqlite_%' ORDER BY type = 'table' DESC, name").all();
  const rows = {};
  for (const o of objects.filter((x) => x.type === "table")) rows[o.name] = db.prepare(`SELECT * FROM "${o.name}" ORDER BY rowid`).all();
  db.close();
  return { schema: objects.map((o) => o.sql), rows };
}

function loadDb(file, dump, swap) {
  mkdirSync(dirname(file), { recursive: true });
  const db = new DatabaseSync(file);
  for (const sql of dump.schema) db.exec(sql);
  for (const [table, rows] of Object.entries(dump.rows)) {
    for (const row of rows) {
      const cols = Object.keys(row);
      db.prepare(`INSERT INTO "${table}" (${cols.map((c) => `"${c}"`).join(", ")}) VALUES (${cols.map(() => "?").join(", ")})`).run(...cols.map((c) => (typeof row[c] === "string" ? swap(row[c]) : row[c])));
    }
  }
  db.close();
}

const SKIP = /^(daemon\.sock|bin\/|cli\/|logs\/|processes\.json$)|\.db-(wal|shm)$/;

async function writeFixture() {
  assert(opt.old, "--write-fixture needs --old <the v0.1.1 threadline-daemon>");
  rmSync(FIXTURE_ROOT, { recursive: true, force: true });
  const box = sandbox(FIXTURE_ROOT);
  assert(box.work === FIXTURE_ROOT, `the fixture is written in ${FIXTURE_ROOT}, got ${box.work}`);
  const at = repos(box.work, box.env);
  let ids;
  let expected;
  await withDaemon(opt.old, box, "old", async (client) => {
    ids = await seed(client, at);
    expected = await snapshot(client, at);
  });
  rmSync(FIXTURE, { recursive: true, force: true });
  const tokens = (s) => s.split(FIXTURE_ROOT).join(TOKEN);
  for (const f of files(box.dataDir)) {
    if (SKIP.test(f)) continue;
    const from = join(box.dataDir, f);
    const to = join(FIXTURE, "data", f);
    mkdirSync(dirname(to), { recursive: true });
    if (f.endsWith(".db")) writeFileSync(`${to}.json`, tokens(JSON.stringify(dumpDb(from), null, 1)) + "\n");
    else writeFileSync(to, tokens(readFileSync(from, "utf8")));
  }
  const worktrees = {};
  for (const [name, repo] of Object.entries(at)) {
    git(repo, box.env, "bundle", "create", join(FIXTURE, `${name}.bundle`), "--all");
    worktrees[name] = [];
    const list = git(repo, box.env, "worktree", "list", "--porcelain").split("\n\n").map((b) => Object.fromEntries(b.split("\n").map((l) => l.split(/ (.*)/s).slice(0, 2))));
    for (const w of list) {
      const rel = relative(repo, w.worktree);
      const dirty = execFileSync("git", ["status", "--porcelain", "-uall"], { cwd: w.worktree, env: box.env, encoding: "utf8" }).split("\n").filter(Boolean).map((l) => l.slice(3));
      for (const p of dirty) {
        if (!existsSync(join(w.worktree, p)) || statSync(join(w.worktree, p)).isDirectory() || p.startsWith(".threadline/worktrees/")) continue;
        const to = join(FIXTURE, "files", name, rel || ".", p);
        mkdirSync(dirname(to), { recursive: true });
        writeFileSync(to, tokens(readFileSync(join(w.worktree, p), "utf8")));
      }
      if (rel) worktrees[name].push({ path: rel, branch: w.branch.replace("refs/heads/", "") });
    }
  }
  writeFileSync(join(FIXTURE, "expected.json"), tokens(JSON.stringify({ release: "v0.1.1", ids, worktrees, snapshot: expected }, null, 1)) + "\n");
  const leaked = files(FIXTURE).filter((f) => !f.endsWith(".bundle") && /\/Users\/|\/home\/[a-z]/.test(readFileSync(join(FIXTURE, f), "utf8")));
  assert(!leaked.length, `a home folder path is in ${leaked.join(", ")}`);
  rmSync(FIXTURE_ROOT, { recursive: true, force: true });
  console.log(`wrote ${relative(ROOT, FIXTURE)}: ${files(FIXTURE).length} files`);
}

/** The committed copy laid out in a temp folder: the data folder as v0.1.1 left it, and the repositories at a new place. */
function materialize(box) {
  const meta = JSON.parse(readFileSync(join(FIXTURE, "expected.json"), "utf8"));
  const stay = (s) => s.split(TOKEN).join(FIXTURE_ROOT);
  for (const f of files(join(FIXTURE, "data"))) {
    const from = join(FIXTURE, "data", f);
    const to = join(box.dataDir, f);
    if (f.endsWith(".db.json")) loadDb(to.slice(0, -5), JSON.parse(readFileSync(from, "utf8")), stay);
    else {
      mkdirSync(dirname(to), { recursive: true });
      writeFileSync(to, stay(readFileSync(from, "utf8")));
    }
  }
  const at = {};
  for (const name of Object.keys(meta.worktrees)) {
    const repo = (at[name] = join(box.work, "repos", name));
    mkdirSync(dirname(repo), { recursive: true });
    git(box.work, box.env, "clone", "-q", join(FIXTURE, `${name}.bundle`), repo);
    git(repo, box.env, "remote", "remove", "origin");
    for (const w of meta.worktrees[name]) {
      git(repo, box.env, "fetch", "-q", join(FIXTURE, `${name}.bundle`), `${w.branch}:${w.branch}`);
      git(repo, box.env, "worktree", "add", "-q", w.path, w.branch);
    }
    const extra = join(FIXTURE, "files", name);
    if (existsSync(extra)) cpSync(extra, repo, { recursive: true });
  }
  return { meta, at };
}

async function reopenTwice(checks, box, at, before, map) {
  let first;
  await checks.check("The new build opens the folder and every record is still there", async () => {
    first = await withDaemon(newBin, box, "new-1", async (client) => {
      if (map.relocate) for (const [name, repo] of Object.entries(at)) await client.call("repo.relocate", { from: map.relocate[name], to: repo });
      return snapshot(client, at);
    });
    const problems = lost(before, first, { map: map.value });
    assert(!problems.length, `${problems.length} lost or changed:\n${problems.slice(0, 12).join("\n")}`);
    const features = Object.values(first.repos).reduce((n, r) => n + r.features.length, 0);
    const events = Object.values(first.repos).reduce((n, r) => n + Object.values(r.threads).reduce((m, t) => m + (t.events?.length ?? t.length ?? 0), 0), 0);
    return `${features} features, ${events} events`;
  });
  await checks.check("A second start is clean and reads the same record", async () => {
    assert(first, "the first start failed");
    const second = await withDaemon(newBin, box, "new-2", (client) => snapshot(client, at));
    const problems = lost(first, second, { ignore: [] });
    assert(!problems.length, `${problems.length} lost between the two starts:\n${problems.slice(0, 12).join("\n")}`);
  });
  await checks.check("The new build can still write to it", async () => {
    await withDaemon(newBin, box, "new-3", async (client) => {
      const f = await client.call("feature.create", { repo: at.shop, description: "Made after the upgrade" });
      const list = await client.call("features.list", { repo: at.shop });
      assert(list.some((x) => x.id === f.id), `${f.id} is not listed after it was made`);
      assert(list.length === before.repos.shop.features.length + 1, `expected ${before.repos.shop.features.length + 1} features, got ${list.length}`);
    });
  });
}

/**
 * A run a release from before `end` existed left unfinished: `ok: false` and no reason. It has to open, and it has to read
 * as "ended, nobody recorded why", never as a failure, because that release wrote the same event when somebody pressed Stop.
 */
async function oldUnfinishedRun(checks, box, at) {
  await checks.check("A run that ended before reasons were recorded opens as ended early, not as failed", async () => {
    const dbs = readdirSync(join(box.dataDir, "repos")).filter((f) => f.endsWith(".db")).map((f) => join(box.dataDir, "repos", f));
    const file = dbs.find((f) => {
      const db = new DatabaseSync(f, { readOnly: true });
      const n = db.prepare("SELECT COUNT(*) AS n FROM events WHERE feature_id = 'FEAT-1' AND kind LIKE '%\"run_started\"%'").get().n;
      db.close();
      return n > 0;
    });
    assert(file, "no repository in the fixture has a build run to repeat");
    const db = new DatabaseSync(file);
    const started = JSON.parse(db.prepare("SELECT kind FROM events WHERE feature_id = 'FEAT-1' AND kind LIKE '%\"run_started\"%' ORDER BY seq DESC LIMIT 1").get().kind);
    const run_id = `FEAT-1-run-${Number(db.prepare("SELECT MAX(seq) AS seq FROM events").get().seq) + 1}`;
    const add = db.prepare("INSERT INTO events (feature_id, at_ms, v, kind) VALUES ('FEAT-1', ?, 1, ?)");
    add.run(Date.now(), JSON.stringify({ ...started, run_id }));
    add.run(Date.now(), JSON.stringify({ type: "run_finished", run_id, ok: false, summary: "Stopped.", duration_ms: 40, cost_usd: null }));
    db.close();
    await withDaemon(newBin, box, "new-4", async (client) => {
      const f = await client.call("feature.get", { repo: at.shop, id: "FEAT-1" });
      const build = f.stages.find((x) => x.id === "build");
      assert(f.last_run?.ok === false && f.last_run.end === "unknown", `the run reads as ${JSON.stringify({ ok: f.last_run?.ok, end: f.last_run?.end })}`);
      assert(build.status !== "failed" && build.say.code === "build_ended" && !/fail|실패/i.test(build.note), `the build stage says ${JSON.stringify(build)}`);
      const thread = await client.call("feature.thread", { repo: at.shop, id: "FEAT-1" });
      const last = (thread.events ?? thread).at(-1);
      assert(last.kind.type === "run_finished" && !("end" in last.kind), `the stored event was rewritten: ${JSON.stringify(last.kind)}`);
      const done = await client.call("work.finished", { repo: at.shop });
      const row = done.filter((d) => d.feature === "FEAT-1" && d.kind === "build").at(-1);
      assert(row && row.ok === false && row.end === "unknown", `Done lists it as ${JSON.stringify(row)}`);
    });
    return "ok false, no reason → unknown";
  });
}

if (opt["write-fixture"]) {
  await writeFixture();
  process.exit(0);
}

assert(existsSync(newBin), `no new daemon at ${newBin}`);
const box = sandbox(opt.work);
let ok;
if (opt.fixture) {
  const checks = new Checks("Upgrade: the data folder v0.1.1 wrote (committed copy), opened by this build");
  const { meta, at } = materialize(box);
  const moved = Object.fromEntries(Object.keys(at).map((n) => [n, join(FIXTURE_ROOT, "repos", n)]));
  const here = (v) => (typeof v === "string" ? v.split(TOKEN).join("<root>").split(FIXTURE_ROOT).join("<root>").split(box.work).join("<root>") : v);
  await reopenTwice(checks, box, at, meta.snapshot, { relocate: moved, value: here });
  await oldUnfinishedRun(checks, box, at);
  ok = checks.done();
} else {
  assert(opt.old && existsSync(opt.old), "name the old release's daemon with --old, or use --fixture");
  const checks = new Checks("Upgrade: a data folder written by the old release, opened by this build");
  const at = repos(box.work, box.env);
  let before;
  await checks.check("The old release writes a record and stops", async () => {
    before = await withDaemon(opt.old, box, "old", async (client) => {
      const info = await client.call("daemon.info");
      await seed(client, at);
      console.log(`       old service ${info.version} at ${info.exe}`);
      return snapshot(client, at);
    });
  });
  if (before) await reopenTwice(checks, box, at, before, { value: (v) => v });
  ok = checks.done();
}
if (!opt.keep) rmSync(box.work, { recursive: true, force: true });
else console.log(`kept ${box.work}`);
process.exit(ok ? 0 : 1);
