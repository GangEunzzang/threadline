#!/usr/bin/env node
// Takes what identifies a person or a machine out of recorded agent transcripts, and checks that none is left.
//   node scripts/scrub-transcripts.mjs            scrub every fixture in place
//   node scripts/scrub-transcripts.mjs --check    fail when a fixture still holds a path, address, token or name, or is not in its scrubbed form
//   node scripts/scrub-transcripts.mjs <folder>   the same for one scenario folder
//   node scripts/scrub-transcripts.mjs --self-test  a made-up dirty recording comes out clean
// Placeholders are stable: the same id maps to the same placeholder in every file of a scenario, so parsers still pair things up.
import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { hostname, userInfo } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
export const TRANSCRIPTS = join(ROOT, "crates", "tl-testkit", "transcripts");
/** The files of one scenario, in the order their ids are numbered. */
export const FILES = ["stream.jsonl", "hooks.jsonl", "session.jsonl"];

export const HOME = "/home/dev";
export const REPO = "/work/repo";
const EMAIL = "dev@example.invalid";

const TOKENS = [
  /\bsk-[A-Za-z0-9_-]{20,}/g,
  /\bgh[pousr]_[A-Za-z0-9]{20,}/g,
  /\bgithub_pat_[A-Za-z0-9_]{20,}/g,
  /\bxox[abprs]-[A-Za-z0-9-]{10,}/g,
  /\bAKIA[0-9A-Z]{16}\b/g,
  /\beyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}/g,
  /\bBearer\s+[A-Za-z0-9._~+/-]{20,}=*/g,
];
const UUID = /(?<![0-9a-f])[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}(?![0-9a-f])/gi;
const UUID_DONE = /^00000000-0000-4000-8000-(\d{12})$/;
const PREFIXED = /\b(msg|req|toolu|call|resp|rs|fc|ctc|item|chatcmpl|srvtoolu|ws|ctx|user|org|acct)[_-][A-Za-z0-9]{16,}\b/g;
const EMAILS = /[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g;
const REMOTE = /(?:git@|https?:\/\/(?:[^@\s/"]+@)?)(github\.com|gitlab\.com|bitbucket\.org)[:/][A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+?(?:\.git)?(?=[\s"'\\)]|$)/g;

/** Values that are opaque blobs or account details whatever they hold. */
const BLOBS = new Set(["signature", "encrypted_content", "encryptedContent", "usage_scope", "balance", "account"]);
/** A longer string is a prompt, a listing or a file: its start is enough for a reader of the fixture. */
const LONG = 2000;
const KEPT = 200;
/** The agent's own instructions: long, the vendor's, and nothing a reader of session files looks at. */
const INSTRUCTIONS = new Set(["instructions", "base_instructions", "user_instructions", "developer_instructions", "systemPrompt"]);
/** Lines of a Claude Code session file that carry the conversation; every other kind keeps its place and loses its payload. */
const CONVERSATION = new Set(["user", "assistant", "ai-title", "summary", "system", "queue-operation", "last-prompt"]);
const TRIMMED = "<trimmed>";
/** Lists in a session's first event that name what the recording machine has installed. */
const INSTALLED = new Set(["mcp_servers", "plugins", "slash_commands", "skills", "agents", "plugin_errors", "memory_paths"]);

/** Words that must never be in a fixture, kept as hashes so this file doesn't spell them. */
const DENIED_WORDS = new Set([
  "54a1e85c2c45e5396242ac23b644ff04630a2c0902dc26bd8f02992f5f51534b",
  "f481b70dc5599b9af404d67baff515fc4ac363aefc21cd188778bdf258dc7a40",
  "4f564349cc465f9797f6687bf54aadb2659523c6d6d083b033e6b4b88c23b4de",
  "f59801fc919755e807ff4cd7ce7dc22d6b1530e6c5da1b07f914b813355b76f6",
  "18a484cb7d93344ce5cc2dfb025cc669e493fa1055194a736c8a168bf0dfe3f0",
  "0144042b728679788ea396c844bb16bd6bdd8ff275b5802879f7cb16f884e466",
  "589ebdd888a252353d4ada6b0f02ac2f2f6f029116f8e1d4909313853d2533ba",
]);

const sha = (s) => createHash("sha256").update(s).digest("hex");
const escape = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
/** How Claude Code names a project folder after its path. */
const dashed = (p) => p.replace(/[^A-Za-z0-9]/g, "-");

export class Scrubber {
  /** `known` maps what the recorder knows of this machine to its placeholder: `{ repo, home, tmp, user, host }`. */
  constructor(known = {}) {
    this.ids = new Map();
    this.uuids = 0;
    this.counts = new Map();
    const pairs = [];
    const add = (from, to) => from && from !== to && pairs.push([from, to]);
    for (const [path, to] of [[known.repo, REPO], [known.tmp, "/work/tmp"], [known.home, HOME]]) {
      if (!path) continue;
      add(path, to);
      add(dashed(path), dashed(to));
      if (path.startsWith("/var/")) {
        add(`/private${path}`, to);
        add(dashed(`/private${path}`), dashed(to));
      }
    }
    pairs.sort((a, b) => b[0].length - a[0].length);
    this.pairs = pairs;
    this.user = known.user;
    this.host = known.host;
  }

  /** Numbers that scrubbed files already use are not handed out again. */
  seen(text) {
    for (const m of text.matchAll(UUID)) {
      const done = m[0].match(UUID_DONE);
      if (done) this.uuids = Math.max(this.uuids, Number(done[1]));
    }
    for (const m of text.matchAll(/\b([a-z]+)[_-](\d{4})\b/g)) this.counts.set(m[1], Math.max(this.counts.get(m[1]) ?? 0, Number(m[2])));
  }

  id(kind, value, make) {
    const key = `${kind}:${value}`;
    if (!this.ids.has(key)) this.ids.set(key, make());
    return this.ids.get(key);
  }

  text(s) {
    for (const [from, to] of this.pairs) s = s.split(from).join(to);
    s = s.replace(/(?:\/private)?\/var\/folders\/[A-Za-z0-9_]+\/[A-Za-z0-9_]+\/T(?![A-Za-z0-9_])/g, "/tmp").replace(/<timezone>[^<]*<\/timezone>/g, "<timezone>UTC</timezone>").replace(/\/tmp\/claude-\d+\//g, "/tmp/claude-0/").replace(/-private-var-folders-[A-Za-z0-9]+-[A-Za-z0-9-]+?-T-/g, "-tmp-");
    s = s.replace(/\/Users\/[^/\s"'\\:]+/g, HOME).replace(/\/home\/(?!dev\b)[^/\s"'\\:]+/g, HOME).replace(/-Users-[A-Za-z0-9]+(?:-[a-z0-9]+)?(?=-|\b)/g, dashed(HOME));
    if (this.user) s = s.replace(new RegExp(`(?<![A-Za-z0-9_-])${escape(this.user)}(?![A-Za-z0-9_-])`, "g"), "dev");
    if (this.host) s = s.replace(new RegExp(escape(this.host), "g"), "host").replace(new RegExp(escape(this.host.replace(/\.local$/, "")), "g"), "host");
    s = s.replace(REMOTE, (_, site) => `https://${site}/acme/repo`);
    s = s.replace(EMAILS, (m) => (m.endsWith(".invalid") ? m : EMAIL));
    for (const t of TOKENS) s = s.replace(t, "<token>");
    s = s.replace(UUID, (m) => (UUID_DONE.test(m) ? m : this.id("uuid", m.toLowerCase(), () => `00000000-0000-4000-8000-${String(++this.uuids).padStart(12, "0")}`)));
    s = s.replace(PREFIXED, (m, prefix) =>
      this.id(prefix, m, () => {
        const n = (this.counts.get(prefix) ?? 0) + 1;
        this.counts.set(prefix, n);
        return `${prefix}${m[prefix.length]}${String(n).padStart(4, "0")}`;
      }),
    );
    return s;
  }

  value(v, key) {
    if (typeof v === "string") {
      if (BLOBS.has(key)) return v ? "<scrubbed>" : v;
      if (INSTRUCTIONS.has(key)) return v ? TRIMMED : v;
      if (key === "timezone") return "UTC";
      const text = this.text(v);
      return text.length > LONG ? `${text.slice(0, KEPT)} ${TRIMMED}` : text;
    }
    if (Array.isArray(v)) {
      if (INSTALLED.has(key)) return [];
      if (INSTRUCTIONS.has(key)) return TRIMMED;
      if (key === "commands" && v.every((c) => c && typeof c === "object" && typeof c.name === "string")) return v.map((c) => ({ name: this.text(c.name) }));
      const kept = key === "tools" ? v.filter((t) => typeof t !== "string" || !t.startsWith("mcp__")) : v;
      return kept.map((x) => this.value(x, key));
    }
    if (v && typeof v === "object") {
      if (BLOBS.has(key)) return null;
      if (INSTRUCTIONS.has(key)) return TRIMMED;
      return Object.fromEntries(Object.entries(v).map(([k, x]) => [this.text(k), this.value(x, k)]));
    }
    return v;
  }

  /** What Codex tells its model before the conversation: the vendor's text and a listing of what the recording machine has installed. */
  preamble(v) {
    const p = v.payload;
    if (v.type === "world_state") return { ...v, payload: TRIMMED };
    if (v.type !== "response_item" || !p || typeof p !== "object") return v;
    if (p.type === "additional_tools") return { ...v, payload: { type: p.type, id: p.id, role: p.role } };
    if (p.role === "developer") return { ...v, payload: { ...p, content: TRIMMED } };
    return v;
  }

  /** A line of a Claude Code session file that isn't conversation: its short fields stay, so readers still meet the kind of line. */
  stub(v) {
    return Object.fromEntries(
      Object.entries(v).map(([k, x]) => {
        if (x && typeof x === "object") return [k, k === "attachment" && typeof x.type === "string" ? { type: x.type } : TRIMMED];
        return [k, typeof x === "string" && x.length > 200 ? TRIMMED : x];
      }),
    );
  }

  /** One file: JSON lines keep their shape, anything else is scrubbed as text. */
  file(text, name = "") {
    return text
      .split("\n")
      .map((line) => {
        if (!line.trim()) return line;
        try {
          const v = JSON.parse(line);
          const aside = name === "session.jsonl" && v && typeof v.type === "string" && "sessionId" in v && !CONVERSATION.has(v.type);
          return JSON.stringify(this.value(aside ? this.stub(v) : name === "session.jsonl" && v && "payload" in v ? this.preamble(v) : v));
        } catch {
          return this.text(line);
        }
      })
      .join("\n");
  }
}

/** Scenario folders: the ones that hold a `meta.json`. */
export function scenarios(root = TRANSCRIPTS) {
  const out = [];
  const walk = (dir) => {
    if (!existsSync(dir)) return;
    if (existsSync(join(dir, "meta.json"))) return void out.push(dir);
    for (const name of readdirSync(dir).sort()) if (statSync(join(dir, name)).isDirectory()) walk(join(dir, name));
  };
  walk(root);
  return out;
}

/** The scrubbed text of every file in a scenario folder, by name. */
export function scrubbed(dir, known) {
  const names = [...FILES, "meta.json"].filter((f) => existsSync(join(dir, f)));
  const before = Object.fromEntries(names.map((f) => [f, readFileSync(join(dir, f), "utf8")]));
  const s = new Scrubber(known);
  for (const f of names) s.seen(before[f]);
  const after = {};
  for (const f of names) after[f] = f === "meta.json" ? `${JSON.stringify(s.value(JSON.parse(before[f])), null, 2)}\n` : s.file(before[f], f);
  return { before, after };
}

/** What a fixture must not hold, as `[reason, match]` pairs. */
export function leaks(text) {
  const found = [];
  const each = (reason, re) => {
    for (const m of text.matchAll(re)) found.push([reason, m[0].slice(0, 60)]);
  };
  each("a home folder", /\/Users\/[^\s"'\\]*/g);
  each("a home folder", /\/home\/(?!dev\b)[^\s"'\\]*/g);
  each("a home folder", /-Users-[A-Za-z0-9-]*/g);
  each("a temp folder of the recording machine", /\/var\/folders\/[^\s"'\\]*/g);
  for (const m of text.matchAll(EMAILS)) if (!m[0].endsWith(".invalid")) found.push(["an email address", m[0]]);
  for (const t of TOKENS) each("a token", t);
  each("a session or account id", new RegExp(`(?!00000000-0000-4000-8000-)${UUID.source}`, "gi"));
  each("a request or message id", PREFIXED);
  for (const m of text.toLowerCase().matchAll(/[a-z0-9][a-z0-9-]*/g)) {
    for (const word of new Set([m[0], ...m[0].split("-")])) if (DENIED_WORDS.has(sha(word))) found.push(["a name that must not be published", `${word.slice(0, 2)}…`]);
  }
  for (const m of text.matchAll(/\b([A-Za-z][A-Za-z0-9]{1,9})-\d+\b/g)) if (DENIED_WORDS.has(sha(`key:${m[1].toLowerCase()}`))) found.push(["an issue key that must not be published", `${m[1].slice(0, 1)}…-n`]);
  if (!process.env.CI) {
    const me = userInfo().username;
    const host = hostname().replace(/\.local$/, "");
    if (me.length >= 4 && text.includes(me)) found.push(["this machine's user name", me]);
    if (host.length >= 4 && text.includes(host)) found.push(["this machine's name", host]);
  }
  return found;
}

function check(dirs) {
  const problems = [];
  for (const dir of dirs) {
    const where = relative(ROOT, dir);
    const { before, after } = scrubbed(dir);
    for (const [name, text] of Object.entries(before)) {
      for (const [reason, match] of leaks(text)) problems.push(`${where}/${name}: ${reason} (${match})`);
      if (after[name] !== text) problems.push(`${where}/${name}: not in its scrubbed form; run node scripts/scrub-transcripts.mjs`);
    }
    const meta = JSON.parse(before["meta.json"]);
    for (const k of ["agent", "version", "scenario", "recorded", "command"]) if (!meta[k]) problems.push(`${where}/meta.json: no "${k}"`);
    if (relative(TRANSCRIPTS, dir) !== join(String(meta.agent), String(meta.version), String(meta.scenario))) problems.push(`${where}: the folder must be <agent>/<version>/<scenario> as meta.json names them`);
    if (!FILES.some((f) => before[f])) problems.push(`${where}: no recorded file`);
    for (const name of readdirSync(dir)) if (![...FILES, "meta.json"].includes(name)) problems.push(`${where}/${name}: not a file the scrubber reads`);
  }
  for (const p of problems.slice(0, 80)) console.error(p);
  console.log(problems.length ? `${problems.length} problems in ${dirs.length} recorded scenarios` : `${dirs.length} recorded scenarios are scrubbed`);
  return problems.length === 0;
}

/** A made-up dirty recording goes in and nothing of it comes out; the values are put together here so this file holds none of them. */
function selfTest() {
  const user = ["mi", "na", "park"].join("");
  const home = `/Users/${user}`;
  const repo = `${home}/code/orders-api`;
  const id = ["3f2a9c1e", "7b4d", "4e8a", "9c1f", "0a1b2c3d4e5f"].join("-");
  const key = `sk-${"ant"}-${"a1B2".repeat(8)}`;
  const dirty = [
    { type: "system", subtype: "init", cwd: repo, session_id: id, mcp_servers: [{ name: "mail" }], tools: ["Read", "mcp__mail__send"], memory_paths: { auto: `${home}/.claude/projects/${repo.replace(/[^A-Za-z0-9]/g, "-")}/memory/` } },
    { type: "assistant", message: { id: `msg_${"01Ab".repeat(6)}`, content: [{ type: "thinking", thinking: "", signature: "c2ln".repeat(40) }, { type: "text", text: `Pushed to git@github.com:${user}/orders-api.git as ${user}@corp.example.com with ${key}; temp in /var/folders/ab/cd_12/T/x.` }] } },
  ].map((v) => JSON.stringify(v)).join("\n");
  const before = leaks(dirty).map(([reason]) => reason);
  const s = new Scrubber({ repo, home, user });
  const clean = s.file(dirty, "stream.jsonl");
  const problems = [];
  for (const reason of ["a home folder", "an email address", "a token", "a session or account id", "a request or message id", "a temp folder of the recording machine"]) if (!before.includes(reason)) problems.push(`the check misses ${reason}`);
  for (const [reason, match] of leaks(clean)) problems.push(`the scrubber leaves ${reason} (${match})`);
  for (const gone of [user, "orders-api", "corp.example", "c2ln", "mcp__mail", id]) if (clean.includes(gone)) problems.push(`the scrubber leaves "${gone}"`);
  if (new Scrubber().file(clean, "stream.jsonl") !== clean) problems.push("scrubbing twice changes the result");
  if (!clean.includes(REPO) || !clean.includes("00000000-0000-4000-8000-000000000001") || !clean.includes("msg_0001")) problems.push("placeholders are missing");
  for (const p of problems) console.error(p);
  console.log(problems.length ? `${problems.length} problems` : "the scrubber takes out what the check looks for");
  return problems.length === 0;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  if (args.includes("--self-test")) process.exit(selfTest() ? 0 : 1);
  const picked = args.filter((a) => !a.startsWith("--")).map((a) => resolve(a));
  const dirs = picked.length ? picked.flatMap((p) => scenarios(p)) : scenarios();
  if (args.includes("--check")) process.exit(check(dirs) && dirs.length ? 0 : 1);
  for (const dir of dirs) {
    const { before, after } = scrubbed(dir);
    for (const [name, text] of Object.entries(after)) if (text !== before[name]) writeFileSync(join(dir, name), text);
  }
  console.log(`scrubbed ${dirs.length} recorded scenarios`);
}
