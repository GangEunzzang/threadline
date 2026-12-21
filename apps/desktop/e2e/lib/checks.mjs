import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const SLUG = "acme/orders-api";

/** A failed pytest job the way `gh run view --log-failed` prints it. */
export const FAILED_LOG = [
  "unit\tSet up job\t2026-03-02T10:00:00.1000000Z Current runner version: '2.321.0'",
  "unit\tRun tests\t\ufeff2026-03-02T10:01:00.1000000Z ##[group]Run pytest -q",
  "unit\tRun tests\t2026-03-02T10:01:00.2000000Z \u001b[36;1mpytest -q\u001b[0m",
  "unit\tRun tests\t2026-03-02T10:01:00.3000000Z shell: /usr/bin/bash -e {0}",
  "unit\tRun tests\t2026-03-02T10:01:00.4000000Z ##[endgroup]",
  "unit\tRun tests\t2026-03-02T10:01:02.0000000Z ....F.                                                                   [100%]",
  "unit\tRun tests\t2026-03-02T10:01:02.1000000Z =================================== FAILURES ===================================",
  "unit\tRun tests\t2026-03-02T10:01:02.3000000Z     def test_gives_up_after_three_tries():",
  "unit\tRun tests\t2026-03-02T10:01:02.4000000Z >       assert calls == 3",
  "unit\tRun tests\t2026-03-02T10:01:02.5000000Z E       assert 4 == 3",
  "unit\tRun tests\t2026-03-02T10:01:02.6000000Z tests/orders/test_retry.py:14: AssertionError",
  "unit\tRun tests\t2026-03-02T10:01:02.8000000Z FAILED tests/orders/test_retry.py::test_gives_up_after_three_tries - assert 4 == 3",
  "unit\tRun tests\t2026-03-02T10:01:02.9000000Z 1 failed, 5 passed in 0.41s",
  "unit\tRun tests\t2026-03-02T10:01:03.0000000Z ##[error]Process completed with exit code 1.",
  "unit\tPost Run actions/checkout@v4\t2026-03-02T10:01:04.0000000Z Post job cleanup.",
].join("\n");

const run = (id, name, status, conclusion = null) => ({ id, name, status, conclusion, html_url: `https://github.com/${SLUG}/actions/runs/7/job/${id}`, app: { slug: "github-actions" }, output: { title: null, summary: null } });

/** Check runs for a state: `failed`, `running` or `passed`. */
export function runsFor(state) {
  const unit = state === "failed" ? ["completed", "failure"] : state === "running" ? ["in_progress", null] : ["completed", "success"];
  return [run(9, "unit", ...unit), run(10, "lint", "completed", "success"), run(11, "docs", "completed", "skipped")];
}

/**
 * Scripts the stand-in `gh` with your open pull requests and their checks, next to whatever is scripted already.
 * Each pull request: { number, title, branch, sha, state: "failed" | "running" | "passed", mergeable, reviews, author, draft }.
 * The ETag of every answer follows its content, so an unchanged one is answered with a 304.
 */
export function watchedPrs(t, prs, { auth = true, methods = { allow_squash_merge: true, allow_merge_commit: true, allow_rebase_merge: false, allow_auto_merge: false } } = {}) {
  const file = join(t.fakeDir, "gh.json");
  const before = existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : {};
  const etag = (body) => `"${createHash("sha1").update(JSON.stringify(body)).digest("hex").slice(0, 20)}"`;
  const api = (args, body) => ({ args, api: { etag: etag(body), body }, checks: true });
  const pull = (p) => ({
    number: p.number,
    title: p.title,
    html_url: `https://github.com/${SLUG}/pull/${p.number}`,
    draft: !!p.draft,
    auto_merge: null,
    mergeable_state: p.mergeable ?? (p.state === "passed" ? "clean" : "unstable"),
    user: { login: p.author ?? "e2e" },
    head: { ref: p.branch, sha: p.sha ?? `c0ffee${p.number}` },
    base: { ref: "main" },
  });
  const replies = [
    api(`api -i repos/${SLUG}/pulls?state=open`, prs.map(pull)),
    ...prs.flatMap((p) => {
      const sha = p.sha ?? `c0ffee${p.number}`;
      return [
        api(`api -i repos/${SLUG}/pulls/${p.number}/reviews`, p.reviews ?? []),
        api(`api -i repos/${SLUG}/pulls/${p.number}`, pull(p)),
        api(`api -i repos/${SLUG}/commits/${sha}/check-runs`, { total_count: 3, check_runs: p.runs ?? runsFor(p.state) }),
        api(`api -i repos/${SLUG}/commits/${sha}/status`, { state: "pending", statuses: [] }),
      ];
    }),
    { args: "--log-failed", stdout: FAILED_LOG, checks: true },
    { args: `api repos/${SLUG}`, stdout: JSON.stringify(methods), checks: true },
    { args: "pr merge", stdout: "", checks: true },
  ];
  writeFileSync(file, JSON.stringify({ ...before, auth, replies: [...replies, ...(before.replies ?? []).filter((r) => !r.checks)] }, null, 2));
}

/** Asks the background service to look at the checks now, the way its timer would. */
export async function lookAtChecks(t, repo = t.repo) {
  return t.rpc("ci.list", { repo, refresh: true });
}

/** Notifications the app sent while its window wasn't the one in front. */
export async function notifications(t) {
  return t.page.evaluate(() => window.__tl.notifications.map((n) => ({ title: n.title, body: n.body })));
}

/** From here on the window counts as not in front, and what the app notifies is kept in `window.__tl.notifications`. */
export async function lookAway(t) {
  await t.page.evaluate(() => {
    document.hasFocus = () => false;
    window.__tl.notifications.length = 0;
    window.Notification = class {
      static permission = "granted";
      constructor(title, options = {}) {
        window.__tl.notifications.push({ ...options, title });
      }
    };
  });
}
