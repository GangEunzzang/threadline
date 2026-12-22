use tl_core::t;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use tl_core::ports::{IssueTrackers, PortError, PortResult};
use tl_core::{Issue, IssueSource, TrackerStatus};

pub struct Trackers;

fn service(source: IssueSource) -> String {
    crate::vault::keychain_service(&source.label().to_lowercase())
}

fn secret(source: IssueSource) -> Option<String> {
    tl_keychain::get(&service(source), "threadline").filter(|s| !s.is_empty())
}

/// Runs curl with secrets passed through a config on stdin, so they never show up in the process list.
fn curl(config: &str, body: Option<&str>) -> PortResult<serde_json::Value> {
    let mut args: Vec<String> = ["-sS", "--fail-with-body", "-K", "-"].iter().map(|s| s.to_string()).collect();
    if let Some(b) = body {
        let file = std::env::temp_dir().join(format!("threadline-req-{}.json", std::process::id()));
        std::fs::write(&file, b).map_err(|e| PortError(e.to_string()))?;
        args.push("--data-binary".into());
        args.push(format!("@{}", file.display()));
    }
    let mut child = Command::new("curl").args(&args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| PortError(format!("curl: {e}")))?;
    child.stdin.take().map(|mut s| s.write_all(config.as_bytes()));
    let out = child.wait_with_output().map_err(|e| PortError(e.to_string()))?;
    if !out.status.success() {
        let text = String::from_utf8_lossy(&out.stdout);
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(PortError(format!("{} {}", err.trim(), text.chars().take(200).collect::<String>()).trim().to_string()));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| PortError(format!("Unexpected answer: {e}")))
}

fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn matches(issue: &Issue, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || issue.title.to_lowercase().contains(&q) || issue.key.to_lowercase().contains(&q)
}

pub(crate) fn parse_github(v: &serde_json::Value) -> Vec<Issue> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|i| Issue {
            source: IssueSource::Github,
            key: format!("#{}", i["number"].as_u64().unwrap_or_default()),
            title: i["title"].as_str().unwrap_or_default().into(),
            body: i["body"].as_str().unwrap_or_default().into(),
            url: i["url"].as_str().unwrap_or_default().into(),
            labels: i["labels"].as_array().into_iter().flatten().filter_map(|l| l["name"].as_str().map(String::from)).collect(),
        })
        .collect()
}

pub(crate) fn parse_linear(v: &serde_json::Value) -> Vec<Issue> {
    v["data"]["issues"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|i| Issue {
            source: IssueSource::Linear,
            key: i["identifier"].as_str().unwrap_or_default().into(),
            title: i["title"].as_str().unwrap_or_default().into(),
            body: i["description"].as_str().unwrap_or_default().into(),
            url: i["url"].as_str().unwrap_or_default().into(),
            labels: i["labels"]["nodes"].as_array().into_iter().flatten().filter_map(|l| l["name"].as_str().map(String::from)).collect(),
        })
        .collect()
}

/// Jira descriptions are rich-text documents; agents only need the words.
fn adf_text(v: &serde_json::Value, out: &mut String) {
    if let Some(t) = v["text"].as_str() {
        out.push_str(t);
    }
    for child in v["content"].as_array().into_iter().flatten() {
        adf_text(child, out);
    }
    if matches!(v["type"].as_str(), Some("paragraph" | "heading" | "listItem")) {
        out.push('\n');
    }
}

pub(crate) fn parse_jira(site: &str, v: &serde_json::Value) -> Vec<Issue> {
    v["issues"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|i| {
            let key = i["key"].as_str().unwrap_or_default().to_string();
            let mut body = String::new();
            adf_text(&i["fields"]["description"], &mut body);
            Issue {
                source: IssueSource::Jira,
                url: format!("https://{site}/browse/{key}"),
                key,
                title: i["fields"]["summary"].as_str().unwrap_or_default().into(),
                body: body.trim().into(),
                labels: i["fields"]["labels"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(String::from)).collect(),
            }
        })
        .collect()
}

/// Where Linear is asked; `THREADLINE_LINEAR_API` names a stand-in for tests.
fn linear_api() -> String {
    std::env::var("THREADLINE_LINEAR_API").ok().filter(|a| !a.is_empty()).unwrap_or_else(|| "https://api.linear.app/graphql".into())
}

/// Linear's name for the workspace in its addresses, asked once per key.
fn linear_workspace(key: &str) -> Option<String> {
    static KNOWN: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);
    if let Some((_, slug)) = KNOWN.lock().ok()?.as_ref().filter(|(k, _)| k == key) {
        return Some(slug.clone());
    }
    let config = format!("url = {}\nheader = {}\nheader = \"Content-Type: application/json\"\nmax-time = 8\n", quoted(&linear_api()), quoted(&format!("Authorization: {key}")));
    let v = curl(&config, Some(r#"{"query":"{ organization { urlKey } }"}"#)).ok()?;
    let slug = v["data"]["organization"]["urlKey"].as_str().filter(|s| !s.is_empty())?.to_string();
    *KNOWN.lock().ok()? = Some((key.to_string(), slug.clone()));
    Some(slug)
}

/// `https://github.com/o/r/issues/{number}` for a GitHub origin.
fn github_issues(origin: &str) -> Option<String> {
    let origin = origin.trim().trim_end_matches(".git");
    let path = match origin.split_once("://") {
        Some((_, rest)) => rest.split_once('/').filter(|(host, _)| host.ends_with("github.com"))?.1,
        None => origin.strip_prefix("git@github.com:")?,
    };
    (path.split('/').count() == 2).then(|| format!("https://github.com/{path}/issues/{{number}}"))
}

impl IssueTrackers for Trackers {
    fn status(&self, repo: &Path) -> Vec<TrackerStatus> {
        let has_remote = Command::new("git").args(["remote"]).current_dir(repo).output().is_ok_and(|o| !o.stdout.is_empty());
        let gh = Command::new("gh").args(["auth", "status"]).current_dir(repo).output();
        let github = match gh {
            _ if !has_remote => TrackerStatus { source: IssueSource::Github, connected: false, detail: t!("This repository has no GitHub remote.", "이 저장소에는 GitHub 원격이 없어요.") },
            Err(_) => TrackerStatus { source: IssueSource::Github, connected: false, detail: t!("Install the GitHub CLI (gh).", "GitHub CLI(gh)를 설치해 주세요.") },
            Ok(o) if !o.status.success() => TrackerStatus { source: IssueSource::Github, connected: false, detail: t!("Run gh auth login in a terminal.", "터미널에서 gh auth login을 실행해 주세요.") },
            Ok(_) => TrackerStatus { source: IssueSource::Github, connected: true, detail: t!("Through the GitHub CLI.", "GitHub CLI로 연결했어요.") },
        };
        let linear = secret(IssueSource::Linear).is_some();
        let jira = secret(IssueSource::Jira).and_then(|s| serde_json::from_str::<BTreeMap<String, String>>(&s).ok());
        vec![
            github,
            TrackerStatus { source: IssueSource::Linear, connected: linear, detail: if linear { t!("In the keychain.", "키체인에 저장됨") } else { t!("Not connected", "연결 안 됨") } },
            TrackerStatus {
                source: IssueSource::Jira,
                connected: jira.is_some(),
                detail: jira.and_then(|j| j.get("site").cloned()).unwrap_or_else(|| t!("Add your site, email and API token.", "사이트, 이메일, API 토큰을 추가해 주세요.")),
            },
        ]
    }

    fn link(&self, repo: &Path, sample: &str) -> Option<String> {
        if sample.trim_start_matches('#').chars().all(|c| c.is_ascii_digit()) {
            let out = Command::new("git").args(["remote", "get-url", "origin"]).current_dir(repo).output().ok()?;
            return github_issues(&String::from_utf8_lossy(&out.stdout));
        }
        if let Some(key) = secret(IssueSource::Linear) {
            return linear_workspace(&key).map(|slug| format!("https://linear.app/{slug}/issue/{{key}}"));
        }
        let jira: BTreeMap<String, String> = serde_json::from_str(&secret(IssueSource::Jira)?).ok()?;
        jira.get("site").filter(|s| !s.is_empty()).map(|site| format!("https://{site}/browse/{{key}}"))
    }

    fn get(&self, repo: &Path, source: Option<IssueSource>, key: &str) -> PortResult<Issue> {
        let key = key.trim();
        let numbered = key.trim_start_matches('#').chars().all(|c| c.is_ascii_digit()) || key.contains("://github.com/");
        let source = source.unwrap_or(if numbered {
            IssueSource::Github
        } else if secret(IssueSource::Linear).is_some() {
            IssueSource::Linear
        } else {
            IssueSource::Jira
        });
        let missing = || PortError(t!("There is no issue {key} in {}.", "{}에 {key} 이슈가 없어요.", source.label()));
        match source {
            IssueSource::Github => {
                let out = Command::new("gh").args(["issue", "view", key.trim_start_matches('#'), "--json", "number,title,body,labels,url"]).current_dir(repo).output().map_err(|e| PortError(format!("gh: {e}")))?;
                if !out.status.success() {
                    return Err(PortError(String::from_utf8_lossy(&out.stderr).trim().to_string()));
                }
                let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| PortError(e.to_string()))?;
                parse_github(&serde_json::json!([v])).into_iter().next().ok_or_else(missing)
            }
            IssueSource::Linear => {
                let token = secret(source).ok_or_else(|| PortError(t!("Connect Linear in Settings first.", "먼저 설정에서 Linear를 연결해 주세요.")))?;
                let query = format!("{{ issue(id: {}) {{ identifier title description url labels {{ nodes {{ name }} }} }} }}", quoted(key));
                let body = serde_json::json!({ "query": query }).to_string();
                let config = format!("url = {}\nheader = {}\nheader = \"Content-Type: application/json\"\nmax-time = 15\n", quoted(&linear_api()), quoted(&format!("Authorization: {token}")));
                let v = curl(&config, Some(&body))?;
                if let Some(err) = v["errors"][0]["message"].as_str() {
                    return Err(PortError(format!("Linear: {err}")));
                }
                parse_linear(&serde_json::json!({ "data": { "issues": { "nodes": [v["data"]["issue"].clone()] } } })).into_iter().find(|i| !i.key.is_empty()).ok_or_else(missing)
            }
            IssueSource::Jira => {
                let saved = secret(source).ok_or_else(|| PortError(t!("Connect Jira in Settings first.", "먼저 설정에서 Jira를 연결해 주세요.")))?;
                let j: BTreeMap<String, String> = serde_json::from_str(&saved).map_err(|e| PortError(e.to_string()))?;
                let (site, email, token) = (j.get("site").cloned().unwrap_or_default(), j.get("email").cloned().unwrap_or_default(), j.get("token").cloned().unwrap_or_default());
                let safe: String = key.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
                let path = format!("/rest/api/3/issue/{safe}?fields=summary,description,labels");
                let config = match (j.get("cloud"), j.get("bearer")) {
                    (Some(cloud), Some(bearer)) => format!(
                        "url = {}\nheader = {}\nheader = \"Accept: application/json\"\nmax-time = 15\n",
                        quoted(&format!("https://api.atlassian.com/ex/jira/{cloud}{path}")),
                        quoted(&format!("Authorization: Bearer {bearer}"))
                    ),
                    _ => format!("url = {}\nuser = {}\nheader = \"Accept: application/json\"\nmax-time = 15\n", quoted(&format!("https://{site}{path}")), quoted(&format!("{email}:{token}"))),
                };
                parse_jira(&site, &serde_json::json!({ "issues": [curl(&config, None)?] })).into_iter().next().ok_or_else(missing)
            }
        }
    }

    fn list(&self, repo: &Path, source: IssueSource, query: &str) -> PortResult<Vec<Issue>> {
        let issues = match source {
            IssueSource::Github => {
                let mut args = vec!["issue", "list", "--state", "open", "--limit", "50", "--json", "number,title,body,labels,url"];
                if !query.trim().is_empty() {
                    args.extend(["--search", query.trim()]);
                }
                let out = Command::new("gh").args(&args).current_dir(repo).output().map_err(|e| PortError(format!("gh: {e}")))?;
                if !out.status.success() {
                    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    return Err(PortError(if err.contains("no git remotes") { t!("This repository has no GitHub remote, so there are no GitHub issues to show.", "이 저장소에는 GitHub 원격이 없어서 보여 줄 GitHub 이슈가 없어요.") } else { err }));
                }
                parse_github(&serde_json::from_slice(&out.stdout).map_err(|e| PortError(e.to_string()))?)
            }
            IssueSource::Linear => {
                let key = secret(source).ok_or_else(|| PortError(t!("Connect Linear in Settings first.", "먼저 설정에서 Linear를 연결해 주세요.")))?;
                let body = r#"{"query":"{ issues(first: 100, orderBy: updatedAt, filter: { assignee: { isMe: { eq: true } }, state: { type: { nin: [\"completed\", \"canceled\"] } } }) { nodes { identifier title description url labels { nodes { name } } } } }"}"#;
                let config = format!("url = {}\nheader = {}\nheader = \"Content-Type: application/json\"\n", quoted(&linear_api()), quoted(&format!("Authorization: {key}")));
                let v = curl(&config, Some(body))?;
                if let Some(err) = v["errors"][0]["message"].as_str() {
                    return Err(PortError(format!("Linear: {err}")));
                }
                parse_linear(&v).into_iter().filter(|i| matches(i, query)).collect()
            }
            IssueSource::Jira => {
                let saved = secret(source).ok_or_else(|| PortError(t!("Connect Jira in Settings first.", "먼저 설정에서 Jira를 연결해 주세요.")))?;
                let j: BTreeMap<String, String> = serde_json::from_str(&saved).map_err(|e| PortError(e.to_string()))?;
                let (site, email, token) = (j.get("site").cloned().unwrap_or_default(), j.get("email").cloned().unwrap_or_default(), j.get("token").cloned().unwrap_or_default());
                let mut jql = "assignee = currentUser() AND statusCategory != Done ORDER BY updated DESC".to_string();
                if !query.trim().is_empty() {
                    jql = format!("assignee = currentUser() AND statusCategory != Done AND text ~ \"{}\" ORDER BY updated DESC", query.trim().replace('"', ""));
                }
                let enc: String = jql.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
                let path = format!("/rest/api/3/search/jql?jql={enc}&maxResults=50&fields=summary,description,labels");
                let config = match (j.get("cloud"), j.get("bearer")) {
                    (Some(cloud), Some(bearer)) => format!(
                        "url = {}\nheader = {}\nheader = \"Accept: application/json\"\n",
                        quoted(&format!("https://api.atlassian.com/ex/jira/{cloud}{path}")),
                        quoted(&format!("Authorization: Bearer {bearer}"))
                    ),
                    _ => format!("url = {}\nuser = {}\nheader = \"Accept: application/json\"\n", quoted(&format!("https://{site}{path}")), quoted(&format!("{email}:{token}"))),
                };
                parse_jira(&site, &curl(&config, None)?)
            }
        };
        Ok(issues)
    }

    fn connect(&self, source: IssueSource, fields: &BTreeMap<String, String>) -> PortResult<()> {
        if source == IssueSource::Github {
            return Err(PortError("GitHub uses the GitHub CLI: run gh auth login in a terminal.".into()));
        }
        tl_keychain::delete(&service(source), "threadline");
        if fields.values().all(|v| v.trim().is_empty()) {
            return Ok(());
        }
        let value = match source {
            IssueSource::Linear => fields.get("key").cloned().unwrap_or_default().trim().to_string(),
            _ => {
                let site = fields.get("site").map(|s| s.trim().trim_start_matches("https://").trim_end_matches('/').to_string()).unwrap_or_default();
                let mut j = fields.clone();
                j.insert("site".into(), site);
                serde_json::to_string(&j).unwrap_or_default()
            }
        };
        tl_keychain::set(&service(source), "threadline", &value).map_err(PortError)?;
        if let Err(e) = self.list(Path::new("."), source, "") {
            tl_keychain::delete(&service(source), "threadline");
            return Err(PortError(t!("Couldn't sign in with those details: {}", "입력한 정보로 로그인하지 못했어요: {}", e.0)));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_each_tracker() {
        let gh = parse_github(&serde_json::json!([{"number": 12, "title": "Cancel reasons", "body": "Ask why", "url": "u", "labels": [{"name": "ux"}]}]));
        assert_eq!((gh[0].key.as_str(), gh[0].labels[0].as_str()), ("#12", "ux"));
        let lin = parse_linear(&serde_json::json!({"data": {"issues": {"nodes": [{"identifier": "ENG-4", "title": "T", "description": null, "url": "u", "labels": {"nodes": []}}]}}}));
        assert_eq!(lin[0].key, "ENG-4");
        let jira = parse_jira("acme.atlassian.net", &serde_json::json!({"issues": [{"key": "PRJ-3", "fields": {"summary": "S", "labels": ["a"], "description": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Hello"}]}]}}}]}));
        assert_eq!((jira[0].url.as_str(), jira[0].body.as_str()), ("https://acme.atlassian.net/browse/PRJ-3", "Hello"));
        assert!(matches(&gh[0], "cancel") && !matches(&gh[0], "zzz"));
        assert_eq!(github_issues("git@github.com:acme/api.git\n").as_deref(), Some("https://github.com/acme/api/issues/{number}"));
        assert_eq!(github_issues("https://github.com/acme/api").as_deref(), Some("https://github.com/acme/api/issues/{number}"));
        assert_eq!(github_issues("https://gitlab.com/acme/api.git"), None);
    }
}
