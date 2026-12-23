import { execFile } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { collectWithHooks } from "../lib/outside.mjs";
import { snapHere } from "../lib/showcase.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "..");
const BIN = process.env.THREADLINE_CLI_BIN ?? join(process.env.CARGO_TARGET_DIR ?? join(ROOT, "target"), "debug", "threadline");
const SESSION = "dec15100-0000-4000-8000-000000000012";

const ADR = {
  ".adr-dir": "doc/adr\n",
  "doc/adr/0001-record-architecture-decisions.md": "# 1. Record architecture decisions\n\nDate: 2025-10-01\n\n## Status\n\nAccepted\n\n## Context\n\nWe need to record the architectural decisions made on this project.\n\n## Decision\n\nWe will use Architecture Decision Records.\n\n## Consequences\n\nSee Michael Nygard's article.\n",
  "doc/adr/0002-retry-failed-exports-in-process.md": "# 2. Retry failed exports in process\n\nDate: 2025-11-14\n\n## Status\n\nAccepted\n\n## Context\n\nExports sometimes fail when the storage is slow.\n\n## Decision\n\nThe export job retries three times in process before giving up.\n\n## Consequences\n\nA crash in the middle loses the export.\n",
};

/** A Claude Code session saved on disk in which the person settles how failed exports are retried. */
function decidingSession(t, cwd) {
  const dir = join(t.home, ".claude", "projects", cwd.replace(/[^A-Za-z0-9]/g, "-"));
  mkdirSync(dir, { recursive: true });
  const at = (min) => new Date(Date.now() - min * 60_000).toISOString();
  const line = (v) => JSON.stringify({ sessionId: SESSION, cwd, gitBranch: "mina/abc-12-export-retries", entrypoint: "cli", ...v });
  const user = (min, content) => line({ type: "user", timestamp: at(min), message: { role: "user", content } });
  const said = (min, text) => line({ type: "assistant", timestamp: at(min), message: { role: "assistant", model: "claude-fable-5", content: [{ type: "text", text }] } });
  writeFileSync(
    join(dir, `${SESSION}.jsonl`),
    [
      user(40, "How should failed exports be retried? A crash in the middle loses them today."),
      said(39, "Two options: a retry table the worker polls, or retrying in process with backoff."),
      user(35, "Let's go with a retry table for failed exports, because a crash must not lose an export."),
      said(34, "I'll add the table and the worker."),
    ].join("\n") + "\n",
  );
}

function tl(t, ...args) {
  return new Promise((resolve, reject) => {
    const env = { ...process.env, THREADLINE_SOCKET: t.client.sock };
    for (const k of ["THREADLINE_FEATURE", "THREADLINE_REPO", "THREADLINE_PANE"]) delete env[k];
    execFile(BIN, args, { cwd: t.repo, env, timeout: 60_000 }, (err, stdout, stderr) => (err ? reject(new Error(`threadline ${args.join(" ")}: ${stderr || stdout || err.message}`.slice(0, 600))) : resolve(stdout)));
  });
}

const card = (t) => t.page.getByRole("region", { name: "Use a retry table for failed exports" });

export default {
  "Decisions caught in work become records": async (t) => {
    await t.open(t.fixture("api", { files: ADR }), { name: "features" });
    decidingSession(t, t.repo);
    await collectWithHooks(t, { on: true, issue_pattern: "[A-Z][A-Z0-9]+-\\d+", backfill_days: 30 });
    await t.rpc("capture.collect", { repo: t.repo });
    await t.until(async () => {
      const v = await t.rpc("capture.get", { repo: t.repo });
      return !v.collecting && v.transcripts >= 1;
    }, { what: "the saved session to be read" });
    await t.step("Decisions shows what was decided in a session", async () => {
      await t.nav("Decisions");
      await t.see(card(t).getByText(/Let's go with a retry table for failed exports/));
      await t.see(card(t).getByText(/How should failed exports be retried/));
      await t.see(card(t).getByRole("heading", { name: "Decided in a session" }));
      await t.see(card(t).getByRole("group", { name: "From the session, as it was said" }).getByText(/retry table for failed exports/).first());
      await t.see(/One you keep is written to doc\/adr/);
      await t.see(t.page.getByRole("button", { name: /Retry failed exports in process/ }));
    });
    await t.step("Dark mode shows the proposal", async () => {
      await t.theme("dark");
      await t.see(card(t).getByText(/Let's go with a retry table for failed exports/));
    });
    const here = () => t.page.getByRole("region", { name: "Decisions caught here" });
    await t.step("The thread it came from shows it too", async () => {
      await t.theme("light");
      await t.tap(card(t).getByRole("button", { name: /^Claude Code/ }));
      await t.see(here().getByText("Use a retry table for failed exports"));
    });
    await t.step("Review opens it on Decisions", async () => {
      await t.tap(here().getByRole("button", { name: "Review: Use a retry table for failed exports" }));
      await t.see(card(t).getByLabel("Title"));
    });
    await t.step("Keep it, replacing the old decision", async () => {
      await card(t).getByLabel("Replaces").selectOption({ label: "2. Retry failed exports in process" });
      await t.tap(card(t).getByRole("button", { name: "Keep as a decision" }));
      await card(t).waitFor({ state: "detached" });
      const path = join(t.repo, "doc/adr/0003-use-a-retry-table-for-failed-exports.md");
      if (!existsSync(path)) throw new Error("the record wasn't written in the repository's adr-tools style");
      const text = readFileSync(path, "utf8");
      for (const want of ["# 3. Use a retry table for failed exports", "## Status\n\nAccepted\n\nSupersedes [Retry failed exports in process](0002-retry-failed-exports-in-process.md)", "## Context", "## Consequences\n\nBecause a crash must not lose an export."]) if (!text.includes(want)) throw new Error(`the record lacks ${JSON.stringify(want)}:\n${text}`);
      const old = readFileSync(join(t.repo, "doc/adr/0002-retry-failed-exports-in-process.md"), "utf8");
      if (!old.includes("## Status\n\nSuperseded by [3. Use a retry table for failed exports](0003-use-a-retry-table-for-failed-exports.md)")) throw new Error(`the old record wasn't marked superseded:\n${old}`);
    });
    await t.step("The timeline filters by status and finds by words", async () => {
      const timeline = t.page.getByRole("region", { name: "Decisions", exact: true });
      await t.tap(timeline.getByRole("tab", { name: /Superseded/ }));
      await t.see(timeline.getByRole("button", { name: /Retry failed exports in process/ }));
      if (await timeline.getByRole("button", { name: /Use a retry table/ }).count()) throw new Error("an accepted decision shows under Superseded");
      await t.tap(timeline.getByRole("tab", { name: /^All/ }));
      await timeline.getByLabel("Search decisions").fill("retry table");
      await t.tap(timeline.getByRole("button", { name: /Use a retry table for failed exports/ }));
      await t.see(timeline.getByRole("button", { name: "Retry failed exports in process" }));
    });
    await t.step("Agents get it in their briefing", async () => {
      const brief = await tl(t, "context", "retry table");
      if (!brief.includes("## Decisions") || !brief.includes("3. Use a retry table for failed exports (accepted)")) throw new Error(`the briefing has no decision:\n${brief}`);
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.page.getByRole("region", { name: "Decisions", exact: true }).getByLabel("Search decisions").fill("");
      await t.see(t.page.getByRole("button", { name: /Record architecture decisions/ }));
    });
  },

  "A spec answer becomes a decision with a short title": async (t) => {
    const QUESTION = "Should the old import paths keep working through re-exports from the root module, or should every caller be changed to import from the new modules directly?";
    const ANSWER = "Change every caller and leave no re-exports behind, so there is exactly one place each helper is imported from";
    await t.open(t.fixture("api", { files: ADR }), { name: "features" });
    let f;
    await t.step("Answer a long question the agent asked about the spec", async () => {
      t.scenario([{ mode: "plan", match: "Review the spec", text: "One gap.", result: `One gap.\n\`\`\`questions\n${JSON.stringify([{ id: "q1", question: QUESTION, options: [ANSWER, "Keep re-exports"] }])}\n\`\`\`` }]);
      f = await t.feature("Split the order helpers into modules\nOne long file.\n\n## Done when\n- Totals and tax each have a module\n", { approve: false });
      await t.rpc("spec.review", { repo: t.repo, id: f.id });
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).questions.length === 1, { what: "the question" });
      await t.rpc("spec.answer", { repo: t.repo, id: f.id, question: "q1", answer: ANSWER });
    });
    const TITLE = "Change every caller and leave no re-exports behind";
    await t.step("Decisions proposes it under a title that reads as the decision", async () => {
      await t.nav("Decisions");
      await t.see(t.page.getByText(/Should the old import paths keep working/).first());
      await snapHere(t, "decision-title");
      const proposal = t.page.getByRole("region", { name: TITLE });
      await t.see(proposal.getByRole("heading", { name: "An answer picked for a spec question" }));
      const quoted = proposal.getByRole("group", { name: "From the spec, as it was written" });
      await t.see(quoted.getByText(/Should the old import paths keep working/));
      await t.see(quoted.getByText(new RegExp(TITLE)));
      if (await proposal.getByRole("heading", { name: new RegExp(TITLE) }).count()) throw new Error("the answer the agent offered is the card's own title");
      const view = await t.rpc("decisions.get", { repo: t.repo });
      const draft = view.proposals.find((p) => p.title === TITLE);
      if (!draft) throw new Error(`titles: ${view.proposals.map((p) => p.title).join(" | ")}`);
    });
    await t.step("In Korean the card asks once and says where the question came from", async () => {
      await t.lang("ko");
      const proposal = t.page.getByRole("region", { name: TITLE });
      await t.see(proposal.getByText("질문", { exact: true }));
      await t.see(proposal.getByRole("button", { name: "남기지 않기" }));
      const words = await proposal.innerText();
      if (/The spec for/.test(words)) throw new Error(`an English template is in the card:\n${words}`);
      if (words.split(TITLE).length !== 2) throw new Error(`the decision should show once:\n${words}`);
      await t.see(proposal.getByRole("heading", { name: "스펙 질문에 고른 답" }));
      await t.see(proposal.getByRole("group", { name: "스펙에 적힌 그대로" }));
    });
    await t.step("Keeping it writes a file with a short name", async () => {
      await t.lang("en");
      await t.tap(t.page.getByRole("region", { name: TITLE }).getByRole("button", { name: "Keep as a decision" }));
      await t.until(() => existsSync(join(t.repo, "doc/adr/0003-change-every-caller-and-leave-no-re-exports-behind.md")), { what: "the record file" });
      await t.see(t.page.getByRole("region", { name: "Decisions", exact: true }).getByRole("button", { name: new RegExp(TITLE) }));
    });
  },

  "Decisions on a sparse repository": async (t) => {
    await t.open(t.fixture("pocket"), { name: "decisions" });
    await t.step("Nothing recorded yet says how decisions arrive", async () => {
      await t.see(t.page.getByRole("heading", { name: "No decisions recorded yet" }));
      await t.see(/shows here as a draft to keep/);
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(t.page.getByRole("heading", { name: "No decisions recorded yet" }));
    });
  },
};
