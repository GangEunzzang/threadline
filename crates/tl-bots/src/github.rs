use crate::time::{iso, now_secs};
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use tl_core::bot::{addressed, BotConfig, BotHealth, BotInbound, BotKind, BotMessage, BotPerson, BotPlace, BotTopic, HANDLE};
use tl_core::ports::{BotChannel, PortError, PortResult};
use tl_core::t;

/// Hidden in every reply, so the bot never answers itself: replies are posted as the person signed in to `gh`.
const MARK: &str = "<!-- threadline-bot -->";
const EVERY_SECS: i64 = 15;

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Cursor {
    since: String,
    seen: Vec<u64>,
}

/// Comments that mention the bot on issues and pull requests in the repositories it may work in, read with the GitHub CLI.
pub struct GithubBot {
    gh: PathBuf,
    file: PathBuf,
    last: Mutex<i64>,
    login: Mutex<Option<(i64, Option<String>)>>,
}

impl GithubBot {
    pub fn new(data_dir: &Path) -> Self {
        Self::with_gh(data_dir, PathBuf::from("gh"))
    }

    pub fn with_gh(data_dir: &Path, gh: PathBuf) -> Self {
        Self { gh, file: data_dir.join("bots").join("github.json"), last: Mutex::new(0), login: Mutex::new(None) }
    }

    fn gh(&self, args: &[&str], input: Option<&str>) -> PortResult<serde_json::Value> {
        let mut child = Command::new(&self.gh)
            .args(args)
            .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| PortError(format!("gh: {e}")))?;
        if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
            let _ = stdin.write_all(text.as_bytes());
        }
        let out = child.wait_with_output().map_err(|e| PortError(e.to_string()))?;
        if !out.status.success() {
            return Err(PortError(String::from_utf8_lossy(&out.stderr).trim().to_string()));
        }
        if out.stdout.iter().all(u8::is_ascii_whitespace) {
            return Ok(serde_json::Value::Null);
        }
        serde_json::from_slice(&out.stdout).map_err(|e| PortError(format!("gh: {e}")))
    }

    fn me(&self) -> Option<String> {
        let now = now_secs();
        if let Some((at, login)) = self.login.lock().ok().and_then(|l| l.clone())
            && now - at < 120
        {
            return login;
        }
        let login = self.gh(&["api", "user"], None).ok().and_then(|v| v["login"].as_str().map(String::from));
        if let Ok(mut l) = self.login.lock() {
            *l = Some((now, login.clone()));
        }
        login
    }

    fn cursors(&self) -> HashMap<String, Cursor> {
        std::fs::read_to_string(&self.file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn save_cursors(&self, cursors: &HashMap<String, Cursor>) {
        if let Some(dir) = self.file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string(cursors) {
            let _ = std::fs::write(&self.file, json);
        }
    }

    fn look(&self, slug: &str, repo: &str, cursor: &mut Cursor) -> PortResult<Vec<BotInbound>> {
        let path = format!("repos/{slug}/issues/comments?since={}&sort=updated&direction=asc&per_page=100", cursor.since);
        let comments = self.gh(&["api", &path], None)?;
        let mut out = Vec::new();
        for c in comments.as_array().into_iter().flatten() {
            let id = c["id"].as_u64().unwrap_or_default();
            if let Some(updated) = c["updated_at"].as_str()
                && updated > cursor.since.as_str()
            {
                cursor.since = updated.to_string();
            }
            if cursor.seen.contains(&id) {
                continue;
            }
            cursor.seen.push(id);
            let body = c["body"].as_str().unwrap_or_default();
            if body.contains(MARK) {
                continue;
            }
            let Some(text) = addressed(body, HANDLE) else { continue };
            let number = c["issue_url"].as_str().and_then(|u| u.rsplit('/').next()).unwrap_or_default().to_string();
            let issue = self.gh(&["api", &format!("repos/{slug}/issues/{number}")], None).unwrap_or_default();
            let branch = if issue["pull_request"].is_null() { None } else { self.gh(&["api", &format!("repos/{slug}/pulls/{number}")], None).ok().and_then(|pr| same_repo_head(&pr, slug)) };
            let login = c["user"]["login"].as_str().unwrap_or_default().to_string();
            out.push(BotInbound {
                place: BotPlace {
                    kind: BotKind::Github,
                    key: format!("{slug}#{number}"),
                    channel: slug.to_string(),
                    direct: false,
                    label: format!("{slug}#{number}"),
                    url: c["html_url"].as_str().map(String::from),
                    reply_to: None,
                },
                who: BotPerson { id: login.clone(), name: login.clone(), handle: login },
                text,
                action: None,
                topic: Some(BotTopic {
                    key: format!("#{number}"),
                    title: issue["title"].as_str().unwrap_or_default().to_string(),
                    body: issue["body"].as_str().unwrap_or_default().to_string(),
                    url: issue["html_url"].as_str().unwrap_or_default().to_string(),
                }),
                repo: Some(repo.to_string()),
                branch,
            });
        }
        let excess = cursor.seen.len().saturating_sub(500);
        cursor.seen.drain(..excess);
        Ok(out)
    }
}

/// A pull request's branch, when it lives in the same repository; a fork's branch can't be built on here.
pub(crate) fn same_repo_head(pr: &serde_json::Value, slug: &str) -> Option<String> {
    let head = &pr["head"];
    (head["repo"]["full_name"].as_str()?.eq_ignore_ascii_case(slug)).then(|| head["ref"].as_str().map(String::from)).flatten()
}

/// `owner/name` of a GitHub remote URL.
pub(crate) fn slug_of(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches('/').trim_end_matches(".git");
    let rest = url.strip_prefix("https://github.com/").or_else(|| url.strip_prefix("git@github.com:")).or_else(|| url.strip_prefix("ssh://git@github.com/"))?;
    let mut parts = rest.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    (!owner.is_empty() && !name.is_empty() && parts.next().is_none()).then(|| format!("{owner}/{name}"))
}

/// Each chosen repository with a GitHub remote, as `owner/name` and its local path.
fn watched(config: &BotConfig) -> Vec<(String, String)> {
    config
        .repos
        .iter()
        .filter_map(|repo| {
            let out = Command::new("git").args(["remote", "get-url", "origin"]).current_dir(repo).output().ok()?;
            let slug = slug_of(&String::from_utf8_lossy(&out.stdout))?;
            Some((slug, repo.clone()))
        })
        .collect()
}

impl BotChannel for GithubBot {
    fn kind(&self) -> BotKind {
        BotKind::Github
    }

    fn health(&self, config: &BotConfig) -> BotHealth {
        let me = self.me();
        let watching: Vec<String> = watched(config).into_iter().map(|(s, _)| s).collect();
        let detail = match (&me, watching.is_empty()) {
            (None, _) => t!("Sign in to the GitHub CLI: run gh auth login in a terminal.", "GitHub CLI 로그인 필요: 터미널에서 gh auth login 실행"),
            (Some(login), true) => t!("Signed in as {login}. Pick a repository with a GitHub remote.", "{login} 로그인됨. GitHub 원격 저장소가 있는 저장소 선택 필요"),
            (Some(login), false) => t!("Signed in as {login}", "{login} 로그인됨"),
        };
        BotHealth { kind: BotKind::Github, ready: me.is_some(), connected: me.is_some() && !watching.is_empty(), detail, handle: HANDLE.into(), watching, me }
    }

    fn receive(&self, config: &BotConfig) -> PortResult<Vec<BotInbound>> {
        let now = now_secs();
        {
            let Ok(mut last) = self.last.lock() else { return Ok(Vec::new()) };
            if now - *last < EVERY_SECS {
                return Ok(Vec::new());
            }
            *last = now;
        }
        let mut cursors = self.cursors();
        let mut out = Vec::new();
        let mut error = None;
        for (slug, repo) in watched(config) {
            let cursor = cursors.entry(slug.clone()).or_insert_with(|| Cursor { since: iso(now), seen: Vec::new() });
            match self.look(&slug, &repo, cursor) {
                Ok(found) => out.extend(found),
                Err(e) => error = Some(e),
            }
        }
        self.save_cursors(&cursors);
        match error {
            Some(e) if out.is_empty() => Err(e),
            _ => Ok(out),
        }
    }

    fn post(&self, place: &BotPlace, message: &BotMessage) -> PortResult<()> {
        let (slug, number) = place.key.rsplit_once('#').ok_or_else(|| PortError::new("not a GitHub issue"))?;
        let body = serde_json::json!({ "body": format!("**Threadline**\n\n{}\n\n{MARK}", message.as_text()) }).to_string();
        self.gh(&["api", "--method", "POST", &format!("repos/{slug}/issues/{number}/comments"), "--input", "-"], Some(&body))?;
        Ok(())
    }

    fn connect(&self, _fields: &BTreeMap<String, String>) -> PortResult<()> {
        Err(PortError(t!("GitHub uses the GitHub CLI: run gh auth login in a terminal.", "GitHub은 GitHub CLI를 써요: 터미널에서 gh auth login을 실행해 주세요.")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_remote_urls() {
        assert_eq!(slug_of("https://github.com/o/r.git\n").as_deref(), Some("o/r"));
        assert_eq!(slug_of("git@github.com:o/r.git").as_deref(), Some("o/r"));
        assert_eq!(slug_of("https://gitlab.com/o/r"), None);
        let pr = |owner: &str| serde_json::json!({ "head": { "ref": "feat/coupons", "repo": { "full_name": format!("{owner}/r") } } });
        assert_eq!(same_repo_head(&pr("o"), "o/r").as_deref(), Some("feat/coupons"));
        assert_eq!(same_repo_head(&pr("fork"), "o/r"), None);
    }
}
