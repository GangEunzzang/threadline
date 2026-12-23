import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, utimesSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { bigHome, correctionSessions, fakeHome, homeOf, rulesRepo } from "../lib/rules.mjs";
import { collectWithHooks } from "../lib/outside.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "..");
const CLI = process.env.THREADLINE_CLI_BIN ?? join(process.env.CARGO_TARGET_DIR ?? join(ROOT, "target"), "debug", "threadline");
const AGENT_ENV = ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "CODEX_SANDBOX", "CODEX_SANDBOX_NETWORK_DISABLED", "CODEX_THREAD_ID", "GEMINI_CLI", "CURSOR_AGENT", "THREADLINE_FEATURE"];

/** Runs a command in the repository the way a person's terminal would: no agent markers in the environment, plus `extra`. */
function sh(t, cmd, args, extra = {}) {
  const env = { ...process.env, HOME: homeOf(t.work, t.name), ...extra };
  for (const k of AGENT_ENV) if (!(k in extra)) delete env[k];
  delete env.THREADLINE_OVERRIDE;
  if (extra.THREADLINE_OVERRIDE) env.THREADLINE_OVERRIDE = extra.THREADLINE_OVERRIDE;
  return spawnSync(cmd, args, { cwd: t.repo, env, encoding: "utf8" });
}

const CHATTY = "# keep the notes here\nNOTES = []\n\n# add one note\ndef add(note):\n    # store it\n    NOTES.append(note)\n    # say how many\n    return len(NOTES)\n\n# read them all\ndef all_notes():\n    # copy so callers can't change ours\n    return list(NOTES)\n";

export { env } from "../lib/rules.mjs";

const docsBlock = (changes) => "Drafted from the code.\n\n```docs\n" + JSON.stringify(changes) + "\n```";
const group = (t, name) => t.page.getByRole("region", { name, exact: true });
const row = (t, name, title) => group(t, name).getByRole("button", { name: title });
const own = (t) => t.page.getByRole("region", { name: "Your agent setup", exact: true });
const consent = (t) => t.page.getByRole("group", { name: "Rule documents outside this repository" });
const consentDialog = (t) => t.page.getByRole("dialog", { name: "Rule documents outside this repository" });
/** The person's own setup is folded until asked for. */
async function openOwn(t) {
  const head = own(t).getByRole("button", { name: /^Your agent setup/ });
  if ((await head.getAttribute("aria-expanded")) !== "true") await t.tap(head);
}

export default {
  "Rules by layer with consent": async (t) => {
    fakeHome(homeOf(t.work, t.name));
    await t.open(rulesRepo(t), { name: "features" });
    await t.step("Sidebar → Rules lists the repository's rules first", async () => {
      await t.tap(t.page.getByRole("complementary", { name: "Main" }).getByRole("button", { name: /^Rules/ }));
      await t.see(t.page.getByRole("heading", { name: "Rules", level: 1 }));
      await t.see(row(t, "Team", "Parcel API guide"));
      await t.see(row(t, "Team", "Agent rules"));
      await t.see(row(t, "Personal", "My local setup"));
      await t.see(row(t, "Skills", "send-message"));
      await t.see(row(t, "Subagents", "reviewer"));
      await t.see(row(t, "Commands", "ship"));
    });
    await t.step("Your own setup is folded and says it is no part of the repository", async () => {
      await t.see(own(t).getByText("Personal · not part of this repository"));
      if (await group(t, "Global").count()) throw new Error("the person's own files show before the section is opened");
      await openOwn(t);
      await t.see(row(t, "Global", "Global bootstrap"));
      await t.see(own(t).getByRole("region", { name: "Skills", exact: true }).getByRole("button", { name: /^ship/ }));
    });
    await t.step("Key rules and where they apply show per file", async () => {
      await t.see(row(t, "Team", "Parcel API guide").getByText(/Layers/));
      await t.see(row(t, "Skills", "send-message").getByText("Notification", { exact: true }));
      await t.see(row(t, "Personal", "My local setup").getByText("Everywhere"));
    });
    await t.step("The vault outside the repository is one quiet line", async () => {
      await t.see(consent(t).getByText("2 documents in 1 folder outside this repository are not read yet."));
      const settle = (await t.rpc("rules.get", { repo: t.repo })).findings.filter((f) => f.files.some((p) => !p.startsWith("~"))).length;
      await t.see(t.page.getByLabel(`${settle} to settle in rules`));
      const view = await t.rpc("rules.get", { repo: t.repo });
      if (view.files.some((f) => f.path.includes("vault"))) throw new Error("a vault file was read before consent");
      const outside = own(t).getByRole("region", { name: "Outside the repository" });
      await t.see(outside.getByText("~/vault/harness/_secrets"));
      await t.see(outside.getByText("Never read", { exact: true }));
    });
    await t.step("Review says what would be read, and Allow reads it", async () => {
      await t.tap(consent(t).getByRole("button", { name: "Review" }));
      await t.see(consentDialog(t).getByText(/never read/));
      await t.see(consentDialog(t).getByText("~/vault", { exact: true }));
      await t.tap(consentDialog(t).getByRole("button", { name: "Allow reading", exact: true }));
      await consentDialog(t).waitFor({ state: "detached" });
      await t.tap(group(t, "Global").getByRole("button", { name: "3 documents these point to" }));
      await t.see(row(t, "Global", /^Bootstrap/));
      await t.see(row(t, "Global", "Notification decisions"));
      const view = await t.rpc("rules.get", { repo: t.repo });
      const read = view.files.map((f) => f.path);
      if (read.some((p) => p.includes("_secrets"))) throw new Error(`a secrets file was read: ${read.join(", ")}`);
      if (!view.secrets.some((s) => s.text === "~/vault/harness/_secrets/connections.md")) throw new Error("the secrets file a vault doc links to isn't listed as never read");
      await t.see(own(t).getByRole("region", { name: "Outside the repository" }).getByRole("button", { name: /^Stop reading/ }));
    });
    await t.step("Open a rule and follow what it points to", async () => {
      await t.tap(row(t, "Team", "Parcel API guide"));
      await t.see(t.page.getByRole("heading", { name: "Parcel API guide" }));
      const about = t.page.getByRole("complementary", { name: "About this rule" });
      await t.see(about.getByText("Team", { exact: true }));
      await t.see(about.getByText("Claude Code"));
      await t.tap(about.getByRole("button", { name: "docs/conventions.md" }));
      await t.see(t.page.getByRole("heading", { name: "Conventions" }));
      await t.see(t.page.getByRole("complementary", { name: "About this rule" }).getByText("Linked document"));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(t.page.getByRole("heading", { name: "Conventions" }));
      await t.tap(t.page.getByRole("navigation", { name: "Breadcrumb" }).getByRole("button", { name: "Rules" }));
      await t.see(row(t, "Team", "Parcel API guide"));
    });
  },

  "Settle what the rule files disagree on": async (t) => {
    fakeHome(homeOf(t.work, t.name));
    await t.open(rulesRepo(t), { name: "rules" });
    await t.rpc("rules.consent", { repo: t.repo, folder: "~/vault", allow: true });
    await t.page.reload();
    const conflict = () => t.page.getByRole("region", { name: /CLAUDE\.md and AGENTS\.md tell agents opposite things/ });
    const broken = () => t.page.getByRole("region", { name: "AGENTS.md points to a file that isn't there" });
    const repeat = () => t.page.getByRole("region", { name: /repeat each other/ });
    await t.step("A conflict between global and team shows both lines", async () => {
      await t.see(conflict().getByText("Always write commit messages in Korean"));
      await t.see(conflict().getByText("Never write commit messages in Korean"));
      await t.see(t.page.getByLabel("3 to settle in rules"));
    });
    await t.step("A broken pointer is fixed where it is written", async () => {
      await t.see(broken().getByText("docs/style.md"));
      await t.tap(broken().getByRole("button", { name: "Point to docs/guides/style.md" }));
      await broken().waitFor({ state: "detached" });
      const text = readFileSync(join(t.repo, "AGENTS.md"), "utf8");
      if (!text.includes("[here](docs/guides/style.md)")) throw new Error(`the pointer wasn't rewritten: ${text}`);
    });
    await t.step("A repeat can be dismissed", async () => {
      await t.see(repeat().getByText(/pytest/).first());
      await t.tap(repeat().getByRole("button", { name: "Dismiss" }));
      await repeat().waitFor({ state: "detached" });
    });
    await t.step("Settle the conflict in a feature", async () => {
      await t.tap(conflict().getByRole("button", { name: "Settle in a feature" }));
      await t.see(/FEAT-1 will settle this/);
      const f = await t.rpc("feature.get", { repo: t.repo, id: "FEAT-1" });
      if (!f.spec.includes("Never write commit messages in Korean") || !f.spec.includes("Only change `AGENTS.md`")) throw new Error(`the feature doesn't quote the lines: ${f.spec}`);
    });
  },

  "A large personal setup stays out of the way": async (t) => {
    bigHome(homeOf(t.work, t.name));
    await t.open(rulesRepo(t), { name: "rules" });
    const waiting = () => t.page.getByRole("region", { name: "To settle", exact: true });
    await t.step("The repository's rules are what the page opens on, and the badge counts what To settle lists", async () => {
      await t.see(waiting().getByRole("heading", { name: "To settle" }));
      await t.see(t.page.getByLabel("3 to settle in rules"));
      const cards = await waiting().getByRole("region").count();
      if (cards !== 3) throw new Error(`the badge says 3 and the page lists ${cards}`);
      await t.see(row(t, "Team", "Parcel API guide"));
      if (await t.page.locator("main, body").first().getByRole("button", { name: "Allow reading" }).count()) throw new Error("the page opens with a button that allows reading");
    });
    await t.step("Folders outside the repository are one quiet line under Your agent setup", async () => {
      await t.see(consent(t).getByText(/^\d+ documents in \d+ folders outside this repository are not read yet\.$/));
      if ((await consent(t).count()) !== 1) throw new Error("more than one line asks about folders outside the repository");
      const above = await own(t).evaluate((el) => el.getBoundingClientRect().top);
      const line = await consent(t).evaluate((el) => el.getBoundingClientRect().top);
      if (line < above) throw new Error("the question sits above the person's own setup, among the repository's rules");
    });
    await t.step("Token and key files and placeholder paths are never offered", async () => {
      const view = await t.rpc("rules.get", { repo: t.repo });
      const asked = view.asks.flatMap((a) => [a.folder, ...a.pointers.map((p) => p.text)]);
      const bad = asked.filter((p) => /token|\.pem|\.json|oauth|pricing|service_account|[<>{}]|\.cache|_secrets/.test(p));
      if (bad.length) throw new Error(`asked to read: ${bad.join(", ")}`);
      if (view.findings.some((f) => /oauth|\.pem|<|pricing/.test(f.target ?? ""))) throw new Error("a pointer that is never followed is reported as broken");
      if (new Set(view.secrets.map((s) => s.text)).size !== view.secrets.length) throw new Error("the never-read list repeats a path");
    });
    await t.step("Review lists five folders and the rest on request", async () => {
      await t.tap(consent(t).getByRole("button", { name: "Review" }));
      await t.see(consentDialog(t).getByText(/Rule files point to \d+ documents in \d+ folders outside this repository\./));
      const rows = await consentDialog(t).getByRole("list", { name: "Folders outside this repository" }).getByRole("listitem").count();
      if (rows !== 6) throw new Error(`${rows} rows: five folders and one "Show more" were expected`);
      await t.see(consentDialog(t).getByRole("button", { name: "Show 20 more" }));
      await t.page.keyboard.press("Escape");
      await consentDialog(t).waitFor({ state: "detached" });
      await t.see(consent(t));
    });
    await t.step("The repository's rules come first and your own stay folded", async () => {
      await t.see(row(t, "Team", "Parcel API guide"));
      if ((await t.page.getByRole("region", { name: "Skills", exact: true }).count()) !== 1) throw new Error("the person's skills are on the page before the section is opened");
      await t.see(own(t).getByText(/Skills 91 · Subagents 30 · Commands 20/));
    });
    await t.step("Opened, each group shows twelve rows and the rest on request", async () => {
      await openOwn(t);
      const skills = own(t).getByRole("region", { name: "Skills", exact: true });
      await t.see(skills.getByRole("button", { name: /^audit-helper-10/ }));
      const rows = await skills.getByRole("listitem").count();
      if (rows !== 13) throw new Error(`${rows} rows in a group of 91: twelve and one "Show more" were expected`);
      await t.see(own(t).getByRole("region", { name: "Between your own files" }).getByRole("button", { name: /^Show \d+ more$/ }));
    });
    await t.step("Korean sentences take the particle the file name needs", async () => {
      await t.lang("ko");
      await t.see(t.page.getByRole("region", { name: "AGENTS.md가 없는 파일을 가리켜요" }));
      await t.see(t.page.getByRole("region", { name: "CLAUDE.md와 AGENTS.md의 지시가 반대예요" }));
      const text = await t.page.locator("body").innerText();
      const raw = text.match(/이\(가\)|을\(를\)|은\(는\)|와\(과\)|\(으\)로/);
      if (raw) throw new Error(`an unresolved particle: ${raw[0]}`);
      await t.lang("en");
    });
    await t.step("Leave them unread: the line goes and the folders can be asked about again", async () => {
      await t.tap(consent(t).getByRole("button", { name: "Review" }));
      await t.tap(consentDialog(t).getByRole("button", { name: "Leave them unread" }));
      await consent(t).waitFor({ state: "detached" });
      await t.see(t.page.getByLabel("3 to settle in rules"));
      await openOwn(t);
      await t.see(own(t).getByRole("region", { name: "Outside the repository" }).getByRole("button", { name: /^Ask again/ }).first());
      const view = await t.rpc("rules.get", { repo: t.repo });
      if (view.asks.length || view.allowed.length || !view.refused.length) throw new Error(JSON.stringify({ asks: view.asks.length, allowed: view.allowed, refused: view.refused.length }));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(row(t, "Team", "Parcel API guide"));
    });
  },

  "Rules reach the map and docs": async (t) => {
    const home = homeOf(t.work, t.name);
    fakeHome(home);
    // The person's own subagent and command name this repository's folders; that doesn't make them rules of those places.
    mkdirSync(join(home, ".claude", "agents"), { recursive: true });
    mkdirSync(join(home, ".claude", "commands"), { recursive: true });
    writeFileSync(join(home, ".claude", "agents", "backend-helper.md"), "---\nname: backend-helper\ndescription: Knows the notification code.\n---\n\n- Start in `app/notification/` and read `docs/notification/usage.md`.\n");
    writeFileSync(join(home, ".claude", "commands", "notify-all.md"), "Send the notification digest from `app/notification/outbox.py`.\n");
    await t.open(rulesRepo(t), { name: "map" });
    await t.step("A map area shows the rules that apply to it", async () => {
      const area = t.page.getByRole("region", { name: "Notification", exact: true });
      await t.tap(area.getByRole("button", { name: /Rules that apply here/ }));
      const here = area.getByRole("region", { name: "Rules that apply here" });
      await t.see(here.getByRole("button", { name: /send-message/ }));
      await t.see(here.getByText("Names files here").first());
      await t.see(here.getByRole("button", { name: /more apply everywhere/ }));
      if (await here.getByRole("button", { name: /backend-helper|notify-all/ }).count()) throw new Error("the person's own subagent or command is listed as a rule of this area");
    });
    await t.step("A doc shows them beside it", async () => {
      await t.nav("Docs");
      await t.tap(t.page.getByRole("button", { name: "Sending messages", exact: true }));
      const here = t.page.getByRole("complementary", { name: "About this doc" }).getByRole("region", { name: "Rules that apply here" });
      await t.see(here.getByRole("button", { name: /send-message/ }));
      if (await here.getByRole("button", { name: /backend-helper|notify-all/ }).count()) throw new Error("the person's own subagent or command is listed as a rule of this doc");
      const list = await t.rpc("rules.here", { repo: t.repo, doc: "docs/notification/usage.md" });
      if (list.some((r) => r.path.startsWith("~") && r.fit !== "everywhere" && r.fit !== "scope")) throw new Error(`a file of the person's own setup fits by a mention: ${JSON.stringify(list.filter((r) => r.path.startsWith("~")))}`);
    });
    await t.step("Agent instructions in Docs lead to Rules", async () => {
      const agents = t.page.getByRole("region", { name: "Agent instructions" });
      await t.see(agents.getByRole("button", { name: "Parcel API guide", exact: true }));
      await t.see(agents.getByRole("button", { name: "Send a message", exact: true }));
      if (await agents.getByRole("button", { name: "My local setup" }).count()) throw new Error("the personal file is in the shared docs index");
      await t.tap(agents.getByRole("button", { name: "Layers, links and where they apply" }));
      await t.see(row(t, "Team", "Parcel API guide"));
    });
    await t.step("From a rule's page, the one it applies to opens", async () => {
      await t.tap(row(t, "Skills", "send-message"));
      await t.see(t.page.getByRole("complementary", { name: "About this rule" }).getByText("Notification", { exact: true }));
    });
  },

  "Draft a first AGENTS.md": async (t) => {
    const reply = docsBlock([{ path: "AGENTS.md", reason: "The repository had no instructions for agents", content: "# Pocket\n\nA budgeting app built with Expo.\n\n## Commands\n\n- `npm test` runs the tests.\n\n## Conventions\n\n- Screens live under `mobile/src/app`.\n" }]);
    t.scenario([{ mode: "plan", match: "write an AGENTS.md at the repository root", text: reply, result: reply }]);
    await t.open(t.fixture("pocket", { drop: ["mobile/AGENTS.md", "mobile/CLAUDE.md"] }), { name: "rules" });
    await t.step("A repository with no rules says so and offers a draft", async () => {
      await t.see(t.page.getByRole("heading", { name: "No rules for agents yet" }));
      await t.see(/drafts? an AGENTS\.md from the conventions/);
    });
    await t.step("Draft AGENTS.md", async () => {
      await t.tap(t.page.getByRole("button", { name: "Draft AGENTS.md" }));
      await t.see(t.page.getByRole("heading", { name: "The AGENTS.md draft is ready" }), 30_000);
      const call = t.calls("claude").find((c) => c.prompt?.includes("write an AGENTS.md"));
      if (!call) throw new Error("the agent wasn't asked for a draft");
    });
    await t.step("Review the draft on Docs", async () => {
      await t.tap(t.page.getByRole("button", { name: "Review the draft" }));
      await t.see(t.page.getByText("A budgeting app built with Expo."), 20_000);
      await t.see(t.page.getByRole("button", { name: /Accept/ }).first());
    });
  },

  "Corrections become an enforced rule": async (t) => {
    await t.open(rulesRepo(t), { name: "features" });
    correctionSessions(homeOf(t.work, t.name), t.repo);
    await collectWithHooks(t, { on: true, issue_pattern: "[A-Z][A-Z0-9]+-\\d+", backfill_days: 30 });
    await t.rpc("capture.collect", { repo: t.repo });
    await t.until(async () => {
      const v = await t.rpc("capture.get", { repo: t.repo });
      return !v.collecting && v.transcripts >= 3;
    }, { what: "the saved sessions to be read" });
    const card = () => t.page.getByRole("region", { name: /You keep telling agents: Don't add comments/ });
    await t.step("Rules shows the correction agents keep getting", async () => {
      await t.tap(t.page.getByRole("complementary", { name: "Main" }).getByRole("button", { name: /^Rules/ }));
      await t.see(card().getByText("Said 3 times in 3 sessions."));
      await t.see(card().getByText(/why did you add comments again/));
      await t.see(card().locator("pre").getByText(/- Don't add comments\.$/));
    });
    await t.step("Add it to AGENTS.md", async () => {
      await t.tap(card().getByRole("button", { name: "Add to AGENTS.md" }));
      await t.see(card().getByText(/AGENTS\.md already says “Don't add comments”/));
      const text = readFileSync(join(t.repo, "AGENTS.md"), "utf8");
      if (!text.includes("- Don't add comments.\n")) throw new Error(`the rule wasn't added to AGENTS.md: ${text}`);
    });
    const dialog = t.page.getByRole("dialog", { name: "Enforce a rule" });
    await t.step("Enforce suggests a check for the rule", async () => {
      await t.tap(card().getByRole("button", { name: "Enforce" }));
      await t.see(dialog.getByLabel("Check"));
      if ((await dialog.getByLabel("Check").inputValue()) !== "comment_density") throw new Error("a rule about comments should suggest a comment-share check");
      await t.see(dialog.getByLabel("At most (%)"));
    });
    await t.step("Save the check", async () => {
      await t.tap(dialog.getByRole("button", { name: "Save check" }));
      const panel = t.page.getByRole("region", { name: "Enforced rules" });
      await t.see(panel.getByText("Don't add comments", { exact: true }));
      await t.see(panel.getByText("Ship and CI"));
      await card().waitFor({ state: "detached" });
      const saved = JSON.parse(readFileSync(join(t.repo, "threadline/checks.json"), "utf8"));
      if (saved.checks[0]?.check?.kind !== "comment_density" || saved.checks[0].file !== "AGENTS.md") throw new Error(`unexpected checks.json: ${JSON.stringify(saved)}`);
    });
    await t.step("Install the git hooks", async () => {
      mkdirSync(join(t.repo, ".git/hooks"), { recursive: true });
      writeFileSync(join(t.repo, ".git/hooks/pre-push"), "#!/bin/sh\necho mine >/dev/null\n", { mode: 0o755 });
      const panel = t.page.getByRole("region", { name: "Enforced rules" });
      await t.tap(panel.getByRole("button", { name: "Install hooks" }));
      await t.see(panel.getByText(/Git hooks run these checks/));
      await t.see(panel.getByText("Hooks, ship, CI"));
      const push = readFileSync(join(t.repo, ".git/hooks/pre-push"), "utf8");
      if (!push.includes("check-rules --hook pre-push") || !push.includes("echo mine")) throw new Error(`the existing pre-push hook wasn't kept: ${push}`);
    });
    await t.step("A commit that breaks it is blocked, an agent can't override, a person can", async () => {
      sh(t, "git", ["checkout", "-q", "-b", "feat/notes"]);
      writeFileSync(join(t.repo, "app/notification/notes.py"), CHATTY);
      sh(t, "git", ["add", "-A"]);
      const blocked = sh(t, "git", ["commit", "-q", "-m", "add notes"]);
      const said = blocked.stdout + blocked.stderr;
      if (blocked.status === 0 || !said.includes(`Blocked by rule "Don't add comments" (AGENTS.md)`)) throw new Error(`the commit wasn't blocked: ${blocked.status} ${said}`);
      const id = JSON.parse(readFileSync(join(t.repo, "threadline/checks.json"), "utf8")).checks[0].id;
      const agent = sh(t, "git", ["commit", "-q", "-m", "add notes"], { THREADLINE_OVERRIDE: id, CLAUDECODE: "1" });
      if (agent.status === 0 || !(agent.stdout + agent.stderr).includes("Agents can't override")) throw new Error(`an agent got through: ${agent.stdout}${agent.stderr}`);
      const person = sh(t, "git", ["commit", "-q", "-m", "add notes"], { THREADLINE_OVERRIDE: id });
      if (person.status !== 0) throw new Error(`a person's override didn't let it through: ${person.stdout}${person.stderr}`);
    });
    await t.step("The rule shows what it blocked", async () => {
      await t.page.reload();
      const row = t.page.getByRole("region", { name: "Enforced rules" }).getByRole("listitem").filter({ hasText: "Don't add comments" });
      await t.see(row.getByText(/^2× · /));
      await t.see(row.getByText("1 let through"));
      await t.see(row.getByRole("img", { name: /in the last 6 weeks/ }));
      await row.scrollIntoViewIfNeeded();
    });
    await t.step("CI runs the same checks", async () => {
      const ci = spawnSync(CLI, ["check-rules", "--from", "main"], { cwd: t.repo, encoding: "utf8", env: { ...process.env, HOME: homeOf(t.work, t.name) } });
      if (ci.status !== 1 || !ci.stdout.includes("Blocked by rule")) throw new Error(`check-rules didn't fail the branch: ${ci.status} ${ci.stdout}${ci.stderr}`);
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.page.getByRole("region", { name: "Enforced rules" }).scrollIntoViewIfNeeded();
      await t.see(t.page.getByRole("region", { name: "Enforced rules" }).getByText("Don't add comments", { exact: true }));
    });
    await t.step("Remove the hooks", async () => {
      await t.theme("light");
      await t.tap(t.page.getByRole("region", { name: "Enforced rules" }).getByRole("button", { name: "Remove hooks" }));
      await t.see(t.page.getByRole("region", { name: "Enforced rules" }).getByText("Git hooks are off"));
      if (existsSync(join(t.repo, ".git/hooks/pre-commit"))) throw new Error("the pre-commit hook Threadline made is still there");
      if (readFileSync(join(t.repo, ".git/hooks/pre-push"), "utf8") !== "#!/bin/sh\necho mine >/dev/null\n") throw new Error("the existing pre-push hook wasn't restored");
    });
  },

  "A rule file shows what it declares": async (t) => {
    fakeHome(homeOf(t.work, t.name));
    const repo = rulesRepo(t, {
      files: {
        ".claude/CLAUDE.md":
          "# Parcel API guide\n\n## Rules\n\n1. **`__init__.py` stays an empty file** - use explicit imports\n2. **Name lookups by what they return**\n   - `find_*`: an optional result (None for a missing row)\n   - `get_*`: the row itself (an error for a missing one)\n3. 주석은 한 줄만 단다\n\n## Details\n\n- **Warehouse sync**: [`docs/conventions.md`](../docs/conventions.md)\n- **Sending**: [`docs/notification/usage.md`](../docs/notification/usage.md) for anything under `app/notification/`\n",
        ".claude/CLAUDE.local.md": "# My local setup\n\n- Always connect to the reports database at db.internal.example:3306 before running the slow tests.\n- Use port 8010 for the local server.\n",
      },
    });
    utimesSync(join(repo, ".claude/commands/ship.md"), new Date("2001-01-01"), new Date("2001-01-01"));
    await t.open(repo, { name: "rules" });
    const file = async (path) => (await t.rpc("rules.get", { repo: t.repo })).files.find((f) => f.path === path);
    await t.step("A file that only mentions a folder applies everywhere", async () => {
      await t.see(row(t, "Team", "Parcel API guide").getByText("Everywhere"));
      const guide = await file(".claude/CLAUDE.md");
      if (guide.applies.length || guide.scoped || !guide.mentions.includes("app/notification/")) throw new Error(JSON.stringify({ applies: guide.applies, mentions: guide.mentions }));
      await t.see(row(t, "Skills", "send-message").getByText("Notification", { exact: true }));
    });
    await t.step("Key rules keep code names and nested definitions and leave link lines out", async () => {
      const guide = await file(".claude/CLAUDE.md");
      for (const want of ["__init__.py stays an empty file", "find_*: an optional result", "get_*: the row itself"]) if (!guide.rules.includes(want)) throw new Error(`no "${want}" in ${JSON.stringify(guide.rules)}`);
      if (guide.rules.some((r) => r.includes("Warehouse"))) throw new Error(`a link line is a key rule: ${JSON.stringify(guide.rules)}`);
      if (!guide.summary.includes("__init__.py")) throw new Error(`summary: ${guide.summary}`);
      await t.see(row(t, "Team", "Parcel API guide").getByText(/__init__\.py stays an empty file/));
    });
    await t.step("Connection details in a personal file are masked", async () => {
      await t.see(row(t, "Personal", "My local setup").getByText(/reports database at •••/));
      const local = await file(".claude/CLAUDE.local.md");
      if (JSON.stringify([local.rules, local.summary]).includes("db.internal.example")) throw new Error(JSON.stringify(local.rules));
    });
    await t.step("Changed is when the file was last committed", async () => {
      const ship = await file(".claude/commands/ship.md");
      if (!ship.changed_ms || ship.changed_ms < Date.now() - 86_400_000) throw new Error(`changed ${new Date(ship.changed_ms ?? 0).toISOString()}, the file's own time, not its commit`);
    });
    await t.step("A user-level file says Threadline runs don't load it", async () => {
      await openOwn(t);
      await t.see(row(t, "Global", "Global bootstrap").getByText("Not in Threadline runs"));
      if (await row(t, "Team", "Parcel API guide").getByText("Not in Threadline runs").count()) throw new Error("a repository file is marked as not loaded");
      await t.tap(row(t, "Global", "Global bootstrap"));
      await t.see(t.page.getByRole("complementary", { name: "About this rule" }).getByText(/starts agents without your user-level Claude Code settings/));
    });
    const dialog = t.page.getByRole("dialog", { name: "Enforce a rule" });
    await t.step("Enforce a Korean rule: a readable id and the smallest change measured", async () => {
      await t.tap(t.page.getByRole("complementary", { name: "Main" }).getByRole("button", { name: /^Rules/ }));
      await t.tap(row(t, "Team", "Parcel API guide"));
      await t.tap(t.page.getByRole("button", { name: "Enforce: 주석은 한 줄만 단다" }));
      await t.see(dialog.getByLabel("Check"));
      if ((await dialog.getByLabel("Check").inputValue()) !== "comment_density") throw new Error("a rule about comments should suggest a comment-share check");
      await t.until(async () => (await dialog.getByLabel("Id").inputValue()) === "juseokeun-han-julman-danda", { what: "the id made from the rule" });
      await t.see(dialog.getByText("Changes that add fewer than 8 lines of code aren’t measured."));
      await dialog.getByLabel("Id").fill("One line comments");
      await t.tap(dialog.getByRole("button", { name: "Save check" }));
      const panel = t.page.getByRole("region", { name: "Enforced rules" });
      await t.tap(t.page.getByRole("complementary", { name: "Main" }).getByRole("button", { name: /^Rules/ }));
      await t.see(panel.getByText("one-line-comments"));
      await t.see(panel.getByText(/8\+ lines/));
      const saved = JSON.parse(readFileSync(join(t.repo, "threadline/checks.json"), "utf8"));
      if (saved.checks[0]?.id !== "one-line-comments") throw new Error(JSON.stringify(saved));
    });
    await t.step("A rule about an empty file suggests its check", async () => {
      await t.tap(row(t, "Team", "Parcel API guide"));
      await t.tap(t.page.getByRole("button", { name: /^Enforce: __init__\.py stays an empty file/ }));
      await t.until(async () => (await dialog.getByLabel("Regular expression").inputValue()) === "\\S", { what: "the suggested pattern" });
      if ((await dialog.getByLabel("Files").inputValue()) !== "**/__init__.py") throw new Error("the files weren't filled in");
      await dialog.getByLabel("Id").fill("one-line-comments");
      await t.see(dialog.getByText(/Another check already has the id one-line-comments/));
      if (!(await dialog.getByRole("button", { name: "Save check" }).isDisabled())) throw new Error("a taken id can still be saved");
      await dialog.getByLabel("Id").fill("empty-init");
      await t.tap(dialog.getByRole("button", { name: "Save check" }));
      await dialog.waitFor({ state: "detached" });
      const ids = JSON.parse(readFileSync(join(t.repo, "threadline/checks.json"), "utf8")).checks.map((c) => c.id);
      if (ids.join() !== "one-line-comments,empty-init") throw new Error(ids.join());
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("complementary", { name: "Main" }).getByRole("button", { name: /^Rules/ }));
      await t.see(row(t, "Global", "Global bootstrap").getByText("Not in Threadline runs"));
      await row(t, "Personal", "My local setup").scrollIntoViewIfNeeded();
    });
    await t.step("Dark mode: the editor", async () => {
      await t.tap(row(t, "Team", "Parcel API guide"));
      await t.see(t.page.getByRole("complementary", { name: "About this rule" }).getByText("Everywhere"));
      await t.tap(t.page.getByRole("button", { name: /^Enforce: Name lookups/ }));
      await t.see(dialog.getByLabel("Id"));
    });
  },

  "Rules on a sparse repository": async (t) => {
    await t.open(t.fixture("pocket"), { name: "rules" });
    await t.step("Nested instruction files apply to their folder", async () => {
      await t.see(group(t, "Team").getByText("mobile/AGENTS.md"));
      await t.see(group(t, "Team").getByText("mobile/CLAUDE.md"));
      await t.see(group(t, "Team").getByText("mobile/", { exact: true }).first());
    });
    await t.step("Nothing is enforced until asked", async () => {
      const panel = t.page.getByRole("region", { name: "Enforced rules" });
      await t.see(panel.getByText(/No rule is enforced yet/));
      if (await panel.getByRole("button", { name: "Install hooks" }).count()) throw new Error("hooks are offered before any rule is enforced");
    });
    await t.step("Context for agents is off until asked", async () => {
      const sw = t.page.getByRole("switch", { name: "Hand it over when a session starts" });
      if ((await sw.getAttribute("aria-checked")) !== "false") throw new Error("the session-start pointer is on by default");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(group(t, "Team").getByText("mobile/AGENTS.md"));
    });
  },
};
