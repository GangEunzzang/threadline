//! Your open pull requests and their checks through `gh api`. Every answer is asked for again with its ETag, so one that didn't change costs nothing against the rate limit.

use super::{pull_parts, text, GhState, Github};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tl_core::ci::{CiCheck, CiProblem, PrWatch, ReviewState};
use tl_core::ports::{PortError, PortResult};
use tl_core::CheckState;

const SUMMARY_CHARS: usize = 2000;
/// A pull request whose checks have finished is taken as read this long before it is asked about again.
const SETTLED_FOR: Duration = Duration::from_secs(100);
/// A commit with no commit statuses is asked for them again only this often; check runs are asked for every time.
const STATUSES_FOR: Duration = Duration::from_secs(300);
/// Pull requests asked about at the same time.
const AT_ONCE: usize = 6;

#[derive(Default)]
pub(crate) struct Cache {
    /// The last answer per API path, with the ETag it came with.
    answers: Mutex<HashMap<String, (String, Value)>>,
    me: Mutex<Option<String>>,
    state: Mutex<Option<(Instant, GhState)>>,
    /// What was last read per pull request, so a look only asks for what can have changed.
    kept: Mutex<HashMap<(String, u64), Kept>>,
}

#[derive(Clone)]
struct Kept {
    sha: String,
    updated: String,
    at: Instant,
    runs: Value,
    statuses: Value,
    statuses_at: Instant,
    pull: Value,
    reviews: Value,
    watch: PrWatch,
}

/// One answer of `gh api -i`: the status line, the headers that matter and the body.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Answer {
    pub status: u16,
    pub etag: Option<String>,
    pub remaining: Option<i64>,
    pub reset_s: Option<i64>,
    pub retry_after_s: Option<i64>,
    pub body: String,
}

pub(crate) fn parse_answer(out: &str) -> Option<Answer> {
    let out = out.trim_start();
    let (head, body) = out.split_once("\r\n\r\n").or_else(|| out.split_once("\n\n")).unwrap_or((out, ""));
    let mut lines = head.lines();
    let status = lines.next()?.strip_prefix("HTTP/")?.split_whitespace().nth(1)?.parse().ok()?;
    let mut answer = Answer { status, body: body.to_string(), ..Answer::default() };
    for line in lines {
        let Some((name, value)) = line.split_once(':') else { continue };
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "etag" => answer.etag = Some(value.to_string()),
            "x-ratelimit-remaining" => answer.remaining = value.parse().ok(),
            "x-ratelimit-reset" => answer.reset_s = value.parse().ok(),
            "retry-after" => answer.retry_after_s = value.parse().ok(),
            _ => {}
        }
    }
    Some(answer)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn failed(message: impl Into<String>) -> CiProblem {
    CiProblem::Failed { message: message.into() }
}

/// What a refused answer means for the watcher.
pub(crate) fn refusal(a: &Answer, now_ms: i64) -> CiProblem {
    let message = serde_json::from_str::<Value>(&a.body).ok().and_then(|v| v["message"].as_str().map(str::to_string)).unwrap_or_else(|| format!("HTTP {}", a.status));
    let limited = a.remaining == Some(0) || a.retry_after_s.is_some() || message.to_ascii_lowercase().contains("rate limit");
    match a.status {
        401 => CiProblem::SignedOut,
        403 | 429 if limited => {
            let until_ms = a.retry_after_s.map(|s| now_ms + s * 1000).or(a.reset_s.map(|s| s * 1000)).unwrap_or(now_ms + 10 * 60_000);
            CiProblem::RateLimited { until_ms }
        }
        _ => failed(message),
    }
}

fn check_state(status: &str, conclusion: &str) -> CheckState {
    if !status.eq_ignore_ascii_case("completed") {
        return CheckState::Pending;
    }
    match conclusion.to_ascii_lowercase().as_str() {
        "success" | "neutral" => CheckState::Pass,
        "skipped" => CheckState::Skipped,
        _ => CheckState::Fail,
    }
}

fn job_of(url: &str) -> Option<u64> {
    url.split("/job/").nth(1)?.split(['?', '#', '/']).next()?.parse().ok()
}

fn clip(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| if s.chars().count() > SUMMARY_CHARS { format!("{}…", s.chars().take(SUMMARY_CHARS).collect::<String>()) } else { s.to_string() })
}

/// Check runs and commit statuses of one commit, the failing ones first.
pub(crate) fn parse_checks(runs: &Value, statuses: &Value) -> Vec<CiCheck> {
    let mut out: Vec<CiCheck> = runs["check_runs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            let url = [text(r, "html_url"), text(r, "details_url")].into_iter().find(|u| !u.is_empty());
            let actions = r["app"]["slug"].as_str() == Some("github-actions");
            let job = url.as_deref().and_then(job_of).or_else(|| r["id"].as_u64().filter(|_| actions));
            let said = [text(&r["output"], "summary"), text(&r["output"], "title")].into_iter().find_map(|s| clip(&s));
            CiCheck { name: text(r, "name"), state: check_state(&text(r, "status"), &text(r, "conclusion")), url, job, summary: said.filter(|_| job.is_none()) }
        })
        .collect();
    for s in statuses["statuses"].as_array().into_iter().flatten() {
        let name = text(s, "context");
        if out.iter().any(|c| c.name == name) {
            continue;
        }
        let state = match text(s, "state").as_str() {
            "success" => CheckState::Pass,
            "pending" => CheckState::Pending,
            _ => CheckState::Fail,
        };
        out.push(CiCheck { name, state, url: Some(text(s, "target_url")).filter(|u| !u.is_empty()), job: None, summary: clip(&text(s, "description")).filter(|_| state == CheckState::Fail) });
    }
    let rank = |c: &CiCheck| match c.state {
        CheckState::Fail => 0,
        CheckState::Pending => 1,
        CheckState::Pass => 2,
        CheckState::Skipped => 3,
    };
    out.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.name.cmp(&b.name)));
    out
}

/// Each reviewer's latest verdict: one asking for changes wins, then an approval.
pub(crate) fn parse_review(reviews: &Value) -> ReviewState {
    let mut latest: HashMap<String, String> = HashMap::new();
    for r in reviews.as_array().into_iter().flatten() {
        let state = text(r, "state");
        if matches!(state.as_str(), "APPROVED" | "CHANGES_REQUESTED" | "DISMISSED") {
            latest.insert(text(&r["user"], "login"), state);
        }
    }
    if latest.values().any(|s| s == "CHANGES_REQUESTED") {
        ReviewState::ChangesRequested
    } else if latest.values().any(|s| s == "APPROVED") {
        ReviewState::Approved
    } else {
        ReviewState::None
    }
}

pub(crate) fn parse_watch(pull: &Value, checks: Vec<CiCheck>, review: ReviewState) -> Option<PrWatch> {
    let merge_state = text(pull, "mergeable_state").to_ascii_lowercase();
    let settled = !checks.is_empty() && checks.iter().all(|c| matches!(c.state, CheckState::Pass | CheckState::Skipped));
    let review = if review == ReviewState::None && merge_state == "blocked" && settled { ReviewState::Required } else { review };
    Some(
        PrWatch {
            number: pull.get("number")?.as_u64()?,
            title: text(pull, "title"),
            url: text(pull, "html_url"),
            branch: text(&pull["head"], "ref"),
            base: text(&pull["base"], "ref"),
            head: text(&pull["head"], "sha"),
            draft: pull["draft"].as_bool().unwrap_or(false),
            checks,
            review,
            merge_state: if merge_state.is_empty() { "unknown".into() } else { merge_state },
            host_auto_merge: !pull["auto_merge"].is_null(),
            ..PrWatch::default()
        }
        .settle(),
    )
}

impl Github {
    fn state(&self) -> GhState {
        if let Some((at, state)) = self.watch.state.lock().ok().and_then(|s| *s)
            && at.elapsed() < Duration::from_secs(60)
            && state == GhState::Ready
        {
            return state;
        }
        let state = self.gh.state();
        if let Ok(mut s) = self.watch.state.lock() {
            *s = Some((Instant::now(), state));
        }
        state
    }

    fn ready(&self) -> Result<(), CiProblem> {
        match self.state() {
            GhState::Ready => Ok(()),
            GhState::Missing => Err(CiProblem::NoCli),
            GhState::SignedOut => Err(CiProblem::SignedOut),
        }
    }

    /// One GET of the REST API, answered from memory when the host says nothing changed.
    fn get(&self, dir: &Path, path: &str) -> Result<Value, CiProblem> {
        let known = self.watch.answers.lock().ok().and_then(|a| a.get(path).cloned());
        let header = known.as_ref().map(|(etag, _)| format!("If-None-Match: {etag}"));
        let mut args = vec!["api", "-i", path];
        if let Some(h) = header.as_deref() {
            args.extend(["-H", h]);
        }
        let (ok, out) = self.gh.fetch(dir, &args).map_err(|e| failed(e.0))?;
        let Some(answer) = parse_answer(&out) else {
            return if ok { serde_json::from_str(&out).map_err(|e| failed(format!("gh returned something unexpected: {e}"))) } else { Err(failed(out.trim().to_string())) };
        };
        match (answer.status, known) {
            (304, Some((_, body))) => Ok(body),
            (200..=299, _) => {
                let body: Value = serde_json::from_str(&answer.body).map_err(|e| failed(format!("gh returned something unexpected: {e}")))?;
                if let (Some(etag), Ok(mut answers)) = (answer.etag, self.watch.answers.lock()) {
                    answers.insert(path.to_string(), (etag, body.clone()));
                }
                Ok(body)
            }
            _ => {
                let problem = refusal(&answer, now_ms());
                if problem == CiProblem::SignedOut
                    && let Ok(mut s) = self.watch.state.lock()
                {
                    *s = None;
                }
                Err(problem)
            }
        }
    }

    fn me(&self, dir: &Path) -> Result<String, CiProblem> {
        if let Some(login) = self.watch.me.lock().ok().and_then(|m| m.clone()) {
            return Ok(login);
        }
        let login = text(&self.get(dir, "user")?, "login");
        if login.is_empty() {
            return Err(CiProblem::SignedOut);
        }
        if let Ok(mut me) = self.watch.me.lock() {
            *me = Some(login.clone());
        }
        Ok(login)
    }

    fn watch_of(&self, dir: &Path, slug: &str, number: u64) -> Result<PrWatch, CiProblem> {
        let pull = self.get(dir, &format!("repos/{slug}/pulls/{number}"))?;
        let sha = text(&pull["head"], "sha");
        let runs = self.get(dir, &format!("repos/{slug}/commits/{sha}/check-runs?per_page=100"))?;
        let statuses = self.get(dir, &format!("repos/{slug}/commits/{sha}/status")).unwrap_or_default();
        let reviews = self.get(dir, &format!("repos/{slug}/pulls/{number}/reviews?per_page=100")).unwrap_or_default();
        parse_watch(&pull, parse_checks(&runs, &statuses), parse_review(&reviews)).ok_or_else(|| failed(format!("#{number} isn't a pull request of {slug}")))
    }

    /// One of your open pull requests as the list shows it, asking only for what can have changed since the last look:
    /// nothing while its finished checks are fresh, its check runs otherwise, and the pull request itself and its reviews
    /// when it was updated, its checks moved, or the host hadn't worked out yet whether it can merge.
    fn refreshed(&self, dir: &Path, slug: &str, listed: &Value, number: u64) -> Result<PrWatch, CiProblem> {
        let sha = text(&listed["head"], "sha");
        let updated = text(listed, "updated_at");
        let key = (slug.to_string(), number);
        let kept = self.watch.kept.lock().ok().and_then(|k| k.get(&key).cloned()).filter(|k| k.sha == sha && k.updated == updated);
        if let Some(k) = &kept
            && k.watch.state != tl_core::ci::CiState::Running
            && k.at.elapsed() < SETTLED_FOR
        {
            return Ok(k.watch.clone());
        }
        let runs = self.get(dir, &format!("repos/{slug}/commits/{sha}/check-runs?per_page=100"))?;
        let quiet = |k: &&Kept| k.statuses["statuses"].as_array().is_none_or(Vec::is_empty) && k.statuses_at.elapsed() < STATUSES_FOR;
        let (statuses, statuses_at) = match kept.as_ref().filter(quiet) {
            Some(k) => (k.statuses.clone(), k.statuses_at),
            None => (self.get(dir, &format!("repos/{slug}/commits/{sha}/status")).unwrap_or_default(), Instant::now()),
        };
        let checks = parse_checks(&runs, &statuses);
        let passed = !checks.iter().any(|c| matches!(c.state, CheckState::Fail | CheckState::Pending));
        let decided = |k: &&Kept| {
            let merge = text(&k.pull, "mergeable_state");
            k.runs == runs && !matches!(merge.as_str(), "" | "unknown") && !(passed && merge == "unstable")
        };
        let (pull, reviews) = match kept.as_ref().filter(decided) {
            Some(k) => (k.pull.clone(), k.reviews.clone()),
            None => (self.get(dir, &format!("repos/{slug}/pulls/{number}"))?, self.get(dir, &format!("repos/{slug}/pulls/{number}/reviews?per_page=100")).unwrap_or_default()),
        };
        let watch = parse_watch(&pull, checks, parse_review(&reviews)).ok_or_else(|| failed(format!("#{number} isn't a pull request of {slug}")))?;
        if let Ok(mut k) = self.watch.kept.lock() {
            k.insert(key, Kept { sha, updated, at: Instant::now(), runs, statuses, statuses_at, pull, reviews, watch: watch.clone() });
        }
        Ok(watch)
    }

    /// Open pull requests of `slug` (`owner/repository`) that the signed-in person opened.
    pub(crate) fn mine(&self, dir: &Path, slug: &str) -> Result<Vec<PrWatch>, CiProblem> {
        self.ready()?;
        let me = self.me(dir)?;
        let pulls = self.get(dir, &format!("repos/{slug}/pulls?state=open&per_page=100"))?;
        let own: Vec<(&Value, u64)> = pulls.as_array().into_iter().flatten().filter(|p| text(&p["user"], "login").eq_ignore_ascii_case(&me)).filter_map(|p| Some((p, p["number"].as_u64()?))).collect();
        let mut out = Vec::new();
        for batch in own.chunks(AT_ONCE) {
            let read: Vec<Result<PrWatch, CiProblem>> = std::thread::scope(|scope| {
                let asked: Vec<_> = batch.iter().map(|(p, number)| scope.spawn(move || self.refreshed(dir, slug, p, *number))).collect();
                asked.into_iter().map(|a| a.join().unwrap_or_else(|_| Err(failed("reading a pull request's checks stopped")))).collect()
            });
            for watch in read {
                out.push(watch?);
            }
        }
        if let Ok(mut kept) = self.watch.kept.lock() {
            kept.retain(|(s, n), _| s != slug || out.iter().any(|p| p.number == *n));
        }
        out.sort_by_key(|p| std::cmp::Reverse(p.number));
        Ok(out)
    }

    pub(crate) fn watch_one(&self, dir: &Path, slug: &str, number: u64) -> Result<PrWatch, CiProblem> {
        self.ready()?;
        self.watch_of(dir, slug, number)
    }

    /// The failed steps of a job as `gh run view --log-failed` prints them, or the job's whole log when that is empty.
    pub(crate) fn job_log(&self, dir: &Path, pr: &PrWatch, check: &CiCheck) -> PortResult<String> {
        let job = check.job.ok_or_else(|| PortError::new("this check has no log to read"))?.to_string();
        let (owner, repo, _) = pull_parts(&pr.url).ok_or_else(|| PortError::new("not a GitHub pull request link"))?;
        let slug = format!("{owner}/{repo}");
        match self.gh.run(dir, &["run", "view", "--job", &job, "--log-failed", "-R", &slug]) {
            Ok(log) if !log.trim().is_empty() => Ok(log),
            first => self.gh.run(dir, &["api", &format!("repos/{slug}/actions/jobs/{job}/logs")]).or(first),
        }
    }

    pub(crate) fn methods_of(&self, dir: &Path, slug: &str) -> Vec<tl_core::MergeStyle> {
        self.merge_settings(dir, &format!("https://github.com/{slug}")).map(|(methods, _)| methods).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::Gh;
    use serde_json::json;
    use std::sync::Arc;

    /// Answers `gh api -i` from a table, with a 304 when the request carries the ETag the answer was given with.
    struct EtagGh {
        routes: Mutex<Vec<(&'static str, u16, &'static str, String)>>,
        calls: Mutex<Vec<String>>,
        state: GhState,
    }

    impl EtagGh {
        fn new(routes: Vec<(&'static str, u16, &'static str, String)>) -> Arc<Self> {
            Arc::new(Self { routes: Mutex::new(routes), calls: Mutex::new(Vec::new()), state: GhState::Ready })
        }

        fn set(&self, path: &'static str, etag: &'static str, body: String) {
            let mut routes = self.routes.lock().expect("routes");
            routes.retain(|r| r.0 != path);
            routes.insert(0, (path, 200, etag, body));
        }

        fn calls(&self) -> Vec<String> {
            self.calls.lock().expect("calls").clone()
        }
    }

    impl Gh for EtagGh {
        fn run(&self, _dir: &Path, args: &[&str]) -> PortResult<String> {
            self.calls.lock().expect("calls").push(args.join(" "));
            if args.contains(&"--log-failed") {
                return Ok("unit\tRun tests\t2026-03-02T10:01:03.0000000Z ##[error]Process completed with exit code 1.\n".into());
            }
            Err(PortError::new("no fixture"))
        }

        fn unavailable(&self) -> Option<String> {
            None
        }

        fn fetch(&self, _dir: &Path, args: &[&str]) -> PortResult<(bool, String)> {
            self.calls.lock().expect("calls").push(args.join(" "));
            let path = args[2];
            let routes = self.routes.lock().expect("routes");
            let Some((_, status, etag, body)) = routes.iter().find(|r| path.starts_with(r.0)) else { return Ok((false, "HTTP/2.0 404 Not Found\n\n{\"message\":\"Not Found\"}".into())) };
            if args.iter().any(|a| *a == format!("If-None-Match: {etag}")) {
                return Ok((false, "HTTP/2.0 304 Not Modified\nX-Ratelimit-Remaining: 4999\n".into()));
            }
            Ok((*status < 300, format!("HTTP/2.0 {status} X\r\nEtag: {etag}\r\nX-Ratelimit-Remaining: 0\r\nX-Ratelimit-Reset: 1900000000\r\n\r\n{body}")))
        }

        fn state(&self) -> GhState {
            self.state
        }
    }

    fn pull(number: u64, login: &str, mergeable_state: &str) -> Value {
        json!({ "number": number, "title": "Retry failed exports", "html_url": format!("https://github.com/acme/orders-api/pull/{number}"), "draft": false, "auto_merge": null, "mergeable_state": mergeable_state, "updated_at": "2026-03-02T10:00:00Z",
            "user": { "login": login }, "head": { "ref": "mina/eng-41-retry", "sha": "1a2b3c" }, "base": { "ref": "main" } })
    }

    fn runs(unit: (&str, Option<&str>)) -> String {
        json!({ "total_count": 2, "check_runs": [
            { "id": 9, "name": "unit", "status": unit.0, "conclusion": unit.1, "html_url": "https://github.com/acme/orders-api/actions/runs/7/job/9", "app": { "slug": "github-actions" }, "output": { "title": null, "summary": null } },
            { "id": 10, "name": "lint", "status": "completed", "conclusion": "success", "html_url": "https://github.com/acme/orders-api/actions/runs/7/job/10", "app": { "slug": "github-actions" }, "output": {} }
        ] })
        .to_string()
    }

    fn routes(unit: (&str, Option<&str>), mergeable_state: &str) -> Vec<(&'static str, u16, &'static str, String)> {
        vec![
            ("user", 200, "\"u1\"", json!({ "login": "mina" }).to_string()),
            ("repos/acme/orders-api/pulls?state=open", 200, "\"l1\"", json!([pull(14, "mina", ""), pull(15, "someone-else", "")]).to_string()),
            ("repos/acme/orders-api/pulls/14/reviews", 200, "\"r1\"", json!([{ "user": { "login": "bo" }, "state": "COMMENTED" }]).to_string()),
            ("repos/acme/orders-api/pulls/14", 200, "\"p1\"", pull(14, "mina", mergeable_state).to_string()),
            ("repos/acme/orders-api/commits/1a2b3c/check-runs", 200, "W/\"c1\"", runs(unit)),
            ("repos/acme/orders-api/commits/1a2b3c/status", 200, "\"s1\"", json!({ "state": "pending", "statuses": [] }).to_string()),
        ]
    }

    #[test]
    fn reads_only_my_open_pull_requests_and_asks_again_with_etags() {
        let gh = EtagGh::new(routes(("completed", Some("failure")), "unstable"));
        let github = Github::new(gh.clone());
        let dir = Path::new(".");
        let first = github.mine(dir, "acme/orders-api").expect("reads");
        assert_eq!(first.len(), 1, "someone else's pull request is left out");
        let pr = &first[0];
        assert_eq!((pr.number, pr.state, pr.branch.as_str(), pr.head.as_str()), (14, tl_core::ci::CiState::Failed, "mina/eng-41-retry", "1a2b3c"));
        assert_eq!(pr.failing().iter().map(|c| (c.name.as_str(), c.job)).collect::<Vec<_>>(), vec![("unit", Some(9))]);
        let asked = gh.calls().len();

        let again = github.mine(dir, "acme/orders-api").expect("reads again");
        assert_eq!(again, first, "a pull request whose checks finished is taken as read for a while");
        let second: Vec<String> = gh.calls()[asked..].to_vec();
        assert_eq!(second.len(), 1, "only the list is asked for, with its ETag: {second:?}");
        assert!(second[0].contains("pulls?state=open") && second[0].contains("-H If-None-Match: "), "{second:?}");

        let running = Github::new(gh.clone());
        gh.set("repos/acme/orders-api/commits/1a2b3c/check-runs", "W/\"c2\"", runs(("in_progress", None)));
        assert_eq!(running.mine(dir, "acme/orders-api").expect("reads")[0].state, tl_core::ci::CiState::Running);
        let asked = gh.calls().len();
        running.mine(dir, "acme/orders-api").expect("looks again while checks run");
        let while_running: Vec<String> = gh.calls()[asked..].to_vec();
        assert_eq!(while_running.iter().filter(|c| c.contains("check-runs")).count(), 1, "{while_running:?}");
        assert!(!while_running.iter().any(|c| c.contains("/reviews") || c.contains("/status") || c.ends_with("pulls/14") || c.contains("pulls/14 ")), "nothing else can have changed: {while_running:?}");

        gh.set("repos/acme/orders-api/commits/1a2b3c/check-runs", "W/\"c3\"", runs(("completed", Some("success"))));
        gh.set("repos/acme/orders-api/pulls/14", "\"p2\"", pull(14, "mina", "clean").to_string());
        let passed = running.mine(dir, "acme/orders-api").expect("reads the change");
        assert_eq!(passed[0].state, tl_core::ci::CiState::Ready, "when the checks move, the pull request is asked whether it can merge");

        let log = github.job_log(dir, pr, pr.failing()[0]).expect("log");
        assert!(log.contains("##[error]"));
        assert!(gh.calls().iter().any(|c| c == "run view --job 9 --log-failed -R acme/orders-api"));
    }

    #[test]
    fn says_why_the_checks_cannot_be_read() {
        let dir = Path::new(".");
        let missing = Github::new(Arc::new(EtagGh { routes: Mutex::default(), calls: Mutex::default(), state: GhState::Missing }));
        assert_eq!(missing.mine(dir, "o/r"), Err(CiProblem::NoCli));
        let out = Github::new(Arc::new(EtagGh { routes: Mutex::default(), calls: Mutex::default(), state: GhState::SignedOut }));
        assert_eq!(out.mine(dir, "o/r"), Err(CiProblem::SignedOut));
        let limited = Github::new(EtagGh::new(vec![("user", 403, "\"x\"", json!({ "message": "API rate limit exceeded for user ID 1." }).to_string())]));
        assert_eq!(limited.mine(dir, "o/r"), Err(CiProblem::RateLimited { until_ms: 1_900_000_000_000 }));
        let expired = Github::new(EtagGh::new(vec![("user", 401, "\"x\"", json!({ "message": "Bad credentials" }).to_string())]));
        assert_eq!(expired.mine(dir, "o/r"), Err(CiProblem::SignedOut));
        let gone = Github::new(EtagGh::new(vec![("user", 200, "\"u\"", json!({ "login": "mina" }).to_string())]));
        assert_eq!(gone.mine(dir, "o/r"), Err(CiProblem::Failed { message: "Not Found".into() }));
    }

    #[test]
    fn parses_an_answer_with_its_headers() {
        let a = parse_answer("HTTP/2.0 200 OK\r\nEtag: W/\"abc\"\r\nX-Ratelimit-Remaining: 4908\r\nX-Ratelimit-Reset: 1797873289\r\n\r\n[{\"a\":\"x\\n\\ny\"}]").expect("an answer");
        assert_eq!((a.status, a.etag.as_deref(), a.remaining, a.reset_s, a.body.as_str()), (200, Some("W/\"abc\""), Some(4908), Some(1_797_873_289), "[{\"a\":\"x\\n\\ny\"}]"));
        let not_modified = parse_answer("HTTP/2.0 304 Not Modified\nCache-Control: private\n").expect("an answer");
        assert_eq!((not_modified.status, not_modified.body.as_str()), (304, ""));
        assert_eq!(parse_answer("{\"login\":\"mina\"}"), None);
        let secondary = refusal(&Answer { status: 429, retry_after_s: Some(30), ..Answer::default() }, 1000);
        assert_eq!(secondary, CiProblem::RateLimited { until_ms: 31_000 });
        assert_eq!(refusal(&Answer { status: 403, body: "{\"message\":\"Resource not accessible\"}".into(), ..Answer::default() }, 0), CiProblem::Failed { message: "Resource not accessible".into() });
    }

    #[test]
    fn reads_checks_statuses_and_reviews() {
        let runs = json!({ "check_runs": [
            { "id": 1, "name": "web", "status": "in_progress", "conclusion": null, "html_url": "https://github.com/o/r/actions/runs/5/job/1", "app": { "slug": "github-actions" } },
            { "id": 2, "name": "rust", "status": "completed", "conclusion": "timed_out", "html_url": "https://github.com/o/r/actions/runs/5/job/2", "app": { "slug": "github-actions" } },
            { "id": 3, "name": "docs", "status": "completed", "conclusion": "skipped", "html_url": "", "details_url": "", "app": { "slug": "github-actions" } },
            { "id": 4, "name": "preview", "status": "completed", "conclusion": "failure", "details_url": "https://ci.example.com/b/4", "app": { "slug": "other-ci" }, "output": { "title": "Build failed", "summary": "The build ran out of memory." } }
        ] });
        let statuses = json!({ "statuses": [{ "context": "coverage", "state": "failure", "target_url": "https://cov.example.com/1", "description": "Coverage dropped to 71%" }, { "context": "rust", "state": "success" }] });
        let checks = parse_checks(&runs, &statuses);
        assert_eq!(checks.iter().map(|c| (c.name.as_str(), c.state, c.job)).collect::<Vec<_>>(), vec![
            ("coverage", CheckState::Fail, None),
            ("preview", CheckState::Fail, None),
            ("rust", CheckState::Fail, Some(2)),
            ("web", CheckState::Pending, Some(1)),
            ("docs", CheckState::Skipped, Some(3)),
        ]);
        assert_eq!(checks[0].summary.as_deref(), Some("Coverage dropped to 71%"));
        assert_eq!(checks[1].summary.as_deref(), Some("The build ran out of memory."));
        assert_eq!(checks[1].url.as_deref(), Some("https://ci.example.com/b/4"));

        let review = |list: Value| parse_review(&list);
        assert_eq!(review(json!([{ "user": { "login": "bo" }, "state": "CHANGES_REQUESTED" }, { "user": { "login": "bo" }, "state": "APPROVED" }])), ReviewState::Approved);
        assert_eq!(review(json!([{ "user": { "login": "bo" }, "state": "APPROVED" }, { "user": { "login": "cy" }, "state": "CHANGES_REQUESTED" }, { "user": { "login": "cy" }, "state": "COMMENTED" }])), ReviewState::ChangesRequested);
        assert_eq!(review(json!([{ "user": { "login": "bo" }, "state": "APPROVED" }, { "user": { "login": "bo" }, "state": "DISMISSED" }])), ReviewState::None);

        let passed = vec![CiCheck { name: "unit".into(), state: CheckState::Pass, ..CiCheck::default() }];
        let blocked = parse_watch(&pull(14, "mina", "blocked"), passed.clone(), ReviewState::None).expect("a pull request");
        assert_eq!((blocked.review, blocked.state), (ReviewState::Required, tl_core::ci::CiState::Passed));
        let clean = parse_watch(&pull(14, "mina", "clean"), passed, ReviewState::Approved).expect("a pull request");
        assert_eq!((clean.review, clean.state), (ReviewState::Approved, tl_core::ci::CiState::Ready));
    }
}
