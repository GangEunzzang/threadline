//! Linear's GraphQL API as Threadline uses it: the workspace, a team's issues since a cursor, one issue as a page, and every write.
//! `THREADLINE_LINEAR_API` points every request at a stand-in server; tests never reach a real workspace.

use crate::connect::tools::Vault;
use crate::http::{parse_time, Http, Request};
use serde_json::{json, Value};
use std::sync::Arc;
use tl_core::linear::{
    LinearAttachment, LinearChange, LinearComment, LinearCycle, LinearDraft, LinearEvent, LinearIssue, LinearIssuePage, LinearLabel, LinearPatch, LinearPerson, LinearProblem, LinearProblemKind, LinearProject, LinearRead, LinearRelation,
    LinearRelationKind, LinearState, LinearStateKind, LinearTeam, LinearTemplate, LinearWorkspace,
};
use tl_core::t;

#[cfg(test)]
pub(crate) mod fake;
#[cfg(test)]
mod tests;

const DOCUMENT: &str = include_str!("queries.graphql");
/// The keychain item the key is kept in, shared with the trackers and the bot.
pub const SLOT: &str = "linear";
pub const API: &str = "https://api.linear.app/graphql";
/// How far back the first read looks for closed issues.
const FIRST_READ_BACK: &str = "-P3M";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fail {
    NotConnected,
    /// Linear no longer takes the key.
    Revoked,
    /// Seconds to wait, when Linear said.
    RateLimited(Option<u32>),
    Offline(String),
    Other(String),
}

pub type Res<T> = Result<T, Fail>;

impl Fail {
    pub fn problem(&self) -> LinearProblem {
        let (kind, message, retry_after) = match self {
            Fail::NotConnected => (LinearProblemKind::NotConnected, t!("Linear isn't connected.", "Linear가 연결되지 않았어요."), None),
            Fail::Revoked => (LinearProblemKind::Revoked, t!("Linear no longer accepts the saved key.", "Linear가 저장된 키를 더 이상 받지 않아요."), None),
            Fail::RateLimited(wait) => (LinearProblemKind::RateLimited, t!("Linear asked Threadline to slow down.", "Linear가 요청을 잠시 줄여 달라고 했어요."), *wait),
            Fail::Offline(m) => (LinearProblemKind::Offline, t!("Couldn't reach Linear: {m}", "Linear에 연결하지 못했어요: {m}"), None),
            Fail::Other(m) => (LinearProblemKind::Other, m.clone(), None),
        };
        LinearProblem { kind, message, retry_after }
    }

    pub fn message(&self) -> String {
        self.problem().message
    }
}

/// One operation out of the document, with the fragments it spreads.
fn operation(name: &str) -> String {
    let blocks: Vec<&str> = DOCUMENT.split("\n\n").map(str::trim).filter(|b| !b.is_empty()).collect();
    let head = |b: &str| b.split(['(', '{', ' ']).filter(|w| !w.is_empty()).nth(1).unwrap_or_default().to_string();
    let Some(op) = blocks.iter().find(|b| !b.starts_with("fragment") && head(b) == name) else { return String::new() };
    let mut out = op.to_string();
    loop {
        let more: Vec<&&str> = blocks.iter().filter(|b| b.starts_with("fragment") && out.contains(&format!("...{}", head(b))) && !out.contains(&format!("fragment {} ", head(b)))).collect();
        if more.is_empty() {
            return out;
        }
        for f in more {
            out.push_str("\n\n");
            out.push_str(f);
        }
    }
}

#[derive(Clone)]
pub struct Linear {
    http: Arc<dyn Http>,
    vault: Arc<dyn Vault>,
    api: String,
}

/// Teams, people, labels and projects that every list needs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shared {
    pub people: Vec<LinearPerson>,
    pub labels: Vec<LinearLabel>,
    pub projects: Vec<LinearProject>,
    pub github: bool,
}

/// The workspace, its teams and what every list shares, read together.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meta {
    pub workspace: LinearWorkspace,
    pub teams: Vec<LinearTeam>,
    pub shared: Shared,
}

/// Pages read from one team in one go; the rest comes with the next read.
const MAX_PAGES: usize = 40;

/// One page of a team's issues, and where the next page starts.
pub struct Page {
    pub issues: Vec<LinearRead>,
    pub next: Option<String>,
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn opt(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(String::from)
}

fn ms(v: &Value) -> i64 {
    v.as_str().and_then(parse_time).unwrap_or_default()
}

fn nodes(v: &Value) -> impl Iterator<Item = &Value> {
    v["nodes"].as_array().into_iter().flatten()
}

fn person(v: &Value) -> LinearPerson {
    let name = text(&v["name"]);
    LinearPerson {
        id: text(&v["id"]),
        handle: opt(&v["displayName"]).unwrap_or_else(|| name.clone()),
        name,
        email: text(&v["email"]),
        avatar: opt(&v["avatarUrl"]).filter(|a| a.starts_with("https://")),
        active: v["active"].as_bool().unwrap_or(true),
    }
}

fn label(v: &Value) -> LinearLabel {
    LinearLabel { id: text(&v["id"]), name: text(&v["name"]), color: text(&v["color"]) }
}

pub(crate) fn read(v: &Value) -> Option<LinearRead> {
    let id = opt(&v["id"])?;
    let issue = LinearIssue {
        id,
        key: text(&v["identifier"]),
        number: v["number"].as_f64().unwrap_or_default() as u32,
        title: text(&v["title"]),
        url: text(&v["url"]),
        priority: v["priority"].as_f64().unwrap_or_default().clamp(0.0, 4.0) as u8,
        estimate: v["estimate"].as_f64(),
        sort_order: v["sortOrder"].as_f64().unwrap_or_default(),
        branch: text(&v["branchName"]),
        due: opt(&v["dueDate"]),
        labels: v["labelIds"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(String::from)).collect(),
        created_ms: ms(&v["createdAt"]),
        updated_ms: ms(&v["updatedAt"]),
        done_ms: v["completedAt"].as_str().or(v["canceledAt"].as_str()).and_then(parse_time),
        archived: v["archivedAt"].is_string(),
        state: text(&v["state"]["id"]),
        team: text(&v["team"]["id"]),
        assignee: opt(&v["assignee"]["id"]),
        creator: opt(&v["creator"]["id"]),
        cycle: opt(&v["cycle"]["id"]),
        project: opt(&v["project"]["id"]),
        parent: opt(&v["parent"]["id"]),
    };
    Some(LinearRead { issue, updated_at: text(&v["updatedAt"]), trashed: v["trashed"].as_bool().unwrap_or(false) })
}

fn comment(v: &Value) -> LinearComment {
    LinearComment { id: text(&v["id"]), body: text(&v["body"]), user: opt(&v["user"]["id"]), parent: opt(&v["parent"]["id"]), url: text(&v["url"]), created_ms: ms(&v["createdAt"]), edited_ms: v["editedAt"].as_str().and_then(parse_time) }
}

fn relation(v: &Value, inverse: bool) -> Option<LinearRelation> {
    let other = if inverse { &v["issue"] } else { &v["relatedIssue"] };
    let kind = match (v["type"].as_str()?, inverse) {
        ("blocks", false) => LinearRelationKind::Blocks,
        ("blocks", true) => LinearRelationKind::BlockedBy,
        ("duplicate", false) => LinearRelationKind::Duplicate,
        ("duplicate", true) => LinearRelationKind::DuplicatedBy,
        _ => LinearRelationKind::Related,
    };
    Some(LinearRelation { id: opt(&v["id"])?, kind, issue: opt(&other["id"])?, key: text(&other["identifier"]), title: text(&other["title"]) })
}

/// One history entry can carry several changes; each becomes its own line.
fn events(v: &Value) -> Vec<LinearEvent> {
    let id = text(&v["id"]);
    let pair = |a: &str, b: &str| (opt(&v[a]["id"]), opt(&v[b]["id"]));
    let mut changes = Vec::new();
    if let (from, to) = pair("fromState", "toState")
        && (from.is_some() || to.is_some())
    {
        changes.push(LinearChange::State { from, to });
    }
    if let (from, to) = pair("fromAssignee", "toAssignee")
        && (from.is_some() || to.is_some())
    {
        changes.push(LinearChange::Assignee { from, to });
    }
    if v["fromPriority"].is_number() || v["toPriority"].is_number() {
        let n = |k: &str| v[k].as_f64().map(|p| p as u8);
        changes.push(LinearChange::Priority { from: n("fromPriority"), to: n("toPriority") });
    }
    if v["toTitle"].is_string() {
        changes.push(LinearChange::Title { from: opt(&v["fromTitle"]), to: opt(&v["toTitle"]) });
    }
    if v["fromEstimate"].is_number() || v["toEstimate"].is_number() {
        changes.push(LinearChange::Estimate { from: v["fromEstimate"].as_f64(), to: v["toEstimate"].as_f64() });
    }
    if let (from, to) = pair("fromCycle", "toCycle")
        && (from.is_some() || to.is_some())
    {
        changes.push(LinearChange::Cycle { from, to });
    }
    if let (from, to) = pair("fromProject", "toProject")
        && (from.is_some() || to.is_some())
    {
        changes.push(LinearChange::Project { from, to });
    }
    let ids = |k: &str| -> Vec<String> { v[k].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(String::from)).collect() };
    let (added, removed) = (ids("addedLabelIds"), ids("removedLabelIds"));
    if !added.is_empty() || !removed.is_empty() {
        changes.push(LinearChange::Labels { added, removed });
    }
    if v["updatedDescription"].as_bool() == Some(true) {
        changes.push(LinearChange::Description);
    }
    changes.into_iter().enumerate().map(|(n, change)| LinearEvent { id: format!("{id}:{n}"), at_ms: ms(&v["createdAt"]), actor: opt(&v["actor"]["id"]), change }).collect()
}

fn page(v: &Value) -> Option<LinearIssuePage> {
    let issue = read(v)?.issue;
    let mut relations: Vec<LinearRelation> = nodes(&v["relations"]).filter_map(|r| relation(r, false)).collect();
    relations.extend(nodes(&v["inverseRelations"]).filter_map(|r| relation(r, true)));
    let mut comments: Vec<LinearComment> = nodes(&v["comments"]).map(comment).collect();
    comments.sort_by_key(|c| c.created_ms);
    let mut history: Vec<LinearEvent> = nodes(&v["history"]).flat_map(events).collect();
    history.sort_by_key(|e| e.at_ms);
    Some(LinearIssuePage {
        issue,
        description: text(&v["description"]),
        comments,
        relations,
        attachments: nodes(&v["attachments"]).map(|a| LinearAttachment { id: text(&a["id"]), title: text(&a["title"]), subtitle: opt(&a["subtitle"]), url: text(&a["url"]), source: text(&a["sourceType"]) }).collect(),
        events: history,
    })
}

fn template(v: &Value) -> Option<LinearTemplate> {
    if v["type"].as_str() != Some("issue") {
        return None;
    }
    let data = match &v["templateData"] {
        Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
        other => other.clone(),
    };
    Some(LinearTemplate {
        id: opt(&v["id"])?,
        name: text(&v["name"]),
        team: opt(&v["team"]["id"]),
        title: text(&data["title"]),
        description: text(&data["description"]),
        priority: data["priority"].as_f64().map(|p| p as u8),
        state: opt(&data["stateId"]),
        labels: data["labelIds"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(String::from)).collect(),
    })
}

impl Linear {
    /// The keychain and curl.
    pub fn system() -> Self {
        Self::new(Arc::new(crate::http::Curl), Arc::new(crate::connect::tools::KeychainVault), &api())
    }

    pub fn new(http: Arc<dyn Http>, vault: Arc<dyn Vault>, api: &str) -> Self {
        Self { http, vault, api: api.to_string() }
    }

    fn key(&self) -> Option<String> {
        self.vault.get(SLOT).map(|k| k.trim().to_string()).filter(|k| !k.is_empty())
    }

    pub fn has_key(&self) -> bool {
        self.key().is_some()
    }

    fn run_with(&self, key: &str, name: &str, variables: Value) -> Res<Value> {
        let body = json!({ "query": operation(name), "operationName": name, "variables": variables });
        let resp = self.http.send(&Request::new("POST", self.api.clone()).header("Authorization", key).json(body)).map_err(|e| Fail::Offline(e.0))?;
        let error = &resp.body["errors"][0];
        let code = error["extensions"]["code"].as_str().unwrap_or_default();
        let wait = || resp.body["retry_after"].as_u64().map(|s| s.min(3600) as u32);
        if resp.status == 429 || code == "RATELIMITED" {
            return Err(Fail::RateLimited(wait()));
        }
        if resp.status == 401 || resp.status == 403 || code == "AUTHENTICATION_ERROR" {
            return Err(Fail::Revoked);
        }
        if let Some(message) = error["extensions"]["userPresentableMessage"].as_str().or(error["message"].as_str()) {
            return Err(Fail::Other(message.to_string()));
        }
        if !(200..300).contains(&resp.status) {
            return Err(Fail::Other(t!("Linear answered {}.", "Linear가 {}(으)로 답했어요.", resp.status)));
        }
        Ok(resp.body["data"].clone())
    }

    fn run(&self, name: &str, variables: Value) -> Res<Value> {
        let key = self.key().ok_or(Fail::NotConnected)?;
        self.run_with(&key, name, variables)
    }

    fn workspace_of(v: &Value) -> Res<LinearWorkspace> {
        let me = opt(&v["viewer"]["id"]).ok_or_else(|| Fail::Other(t!("Linear didn't say who the key belongs to.", "Linear가 키의 주인을 알려 주지 않았어요.")))?;
        Ok(LinearWorkspace { name: text(&v["organization"]["name"]), url_key: text(&v["organization"]["urlKey"]), me })
    }

    /// Checks a pasted key with Linear and keeps it only when Linear takes it.
    pub fn connect(&self, key: &str) -> Res<LinearWorkspace> {
        let key = key.trim();
        if key.is_empty() {
            return Err(Fail::Other(t!("Paste a Linear API key first.", "먼저 Linear API 키를 붙여 넣어 주세요.")));
        }
        let ws = Self::workspace_of(&self.run_with(key, "Viewer", json!({})).map_err(|f| match f {
            Fail::Revoked => Fail::Other(t!("Linear didn't accept that key.", "Linear가 그 키를 받지 않았어요.")),
            other => other,
        })?)?;
        self.vault.set(SLOT, Some(key)).map_err(|e| Fail::Other(e.0))?;
        Ok(ws)
    }

    pub fn disconnect(&self) -> Res<()> {
        self.vault.set(SLOT, None).map_err(|e| Fail::Other(e.0))
    }

    pub fn workspace(&self) -> Res<(LinearWorkspace, LinearPerson)> {
        let v = self.run("Viewer", json!({}))?;
        Ok((Self::workspace_of(&v)?, person(&v["viewer"])))
    }

    /// Every team, without its states and people.
    pub fn teams(&self) -> Res<Vec<LinearTeam>> {
        let v = self.run("Teams", json!({}))?;
        Ok(nodes(&v["teams"])
            .map(|t| LinearTeam {
                id: text(&t["id"]),
                key: text(&t["key"]),
                name: text(&t["name"]),
                cycles_enabled: t["cyclesEnabled"].as_bool().unwrap_or(false),
                estimates: t["issueEstimationType"].as_str().is_some_and(|e| e != "notUsed"),
                active_cycle: opt(&t["activeCycle"]["id"]),
                ..Default::default()
            })
            .collect())
    }

    /// Fills in a team's workflow states, labels, members and its current and coming cycles.
    pub fn team(&self, team: &mut LinearTeam) -> Res<()> {
        let v = self.run("Team", json!({ "id": team.id }))?;
        let t = &v["team"];
        team.states = nodes(&t["states"]).map(|s| LinearState { id: text(&s["id"]), name: text(&s["name"]), kind: LinearStateKind::parse(s["type"].as_str().unwrap_or_default()), color: text(&s["color"]), position: s["position"].as_f64().unwrap_or_default() }).collect();
        team.states.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.position.total_cmp(&b.position)));
        team.labels = nodes(&t["labels"]).map(label).collect();
        team.members = nodes(&t["members"]).filter_map(|m| opt(&m["id"])).collect();
        team.cycles = nodes(&t["cycles"]).map(|c| LinearCycle { id: text(&c["id"]), number: c["number"].as_f64().unwrap_or_default() as u32, name: opt(&c["name"]), starts_ms: ms(&c["startsAt"]), ends_ms: ms(&c["endsAt"]) }).collect();
        team.cycles.sort_by_key(|c| c.starts_ms);
        Ok(())
    }

    pub fn shared(&self) -> Res<Shared> {
        let v = self.run("Shared", json!({}))?;
        Ok(Shared {
            people: nodes(&v["users"]).map(person).collect(),
            labels: nodes(&v["issueLabels"]).map(label).collect(),
            projects: nodes(&v["projects"])
                .map(|p| LinearProject {
                    id: text(&p["id"]),
                    name: text(&p["name"]),
                    color: text(&p["color"]),
                    url: text(&p["url"]),
                    status: opt(&p["status"]["type"]).unwrap_or_else(|| text(&p["status"]["name"])),
                    teams: nodes(&p["teams"]).filter_map(|t| opt(&t["id"])).collect(),
                })
                .collect(),
            github: nodes(&v["integrations"]).any(|i| i["service"].as_str().is_some_and(|s| s.starts_with("github"))),
        })
    }

    /// A page of one team's issues changed since `since`. With no cursor yet: every open issue, and closed ones that changed in the last three months.
    pub fn issues(&self, team: &str, since: Option<&str>, after: Option<&str>, first: u32) -> Res<Page> {
        let mut filter = json!({ "team": { "id": { "eq": team } } });
        match since {
            Some(s) => filter["updatedAt"] = json!({ "gte": s }),
            None => filter["or"] = json!([{ "state": { "type": { "nin": ["completed", "canceled"] } } }, { "updatedAt": { "gt": FIRST_READ_BACK } }]),
        }
        let v = self.run("Issues", json!({ "filter": filter, "after": after, "first": first, "archived": since.is_some() }))?;
        let list = &v["issues"];
        let next = list["pageInfo"]["endCursor"].as_str().filter(|_| list["pageInfo"]["hasNextPage"].as_bool() == Some(true)).map(String::from);
        Ok(Page { issues: nodes(list).filter_map(read).collect(), next })
    }

    /// The workspace, every team, and the `wanted` teams with their states, labels, members and cycles.
    pub fn meta(&self, wanted: &[String]) -> Res<Meta> {
        let (workspace, me) = self.workspace()?;
        let mut teams = self.teams()?;
        let mut shared = self.shared()?;
        if !shared.people.iter().any(|p| p.id == me.id) {
            shared.people.push(me);
        }
        // A workspace with one team needs no picking, so its details are read with it.
        let alone = teams.len() == 1;
        for team in teams.iter_mut().filter(|t| alone || wanted.contains(&t.id)) {
            self.team(team)?;
        }
        Ok(Meta { workspace, teams, shared })
    }

    /// Everything of a team that changed since its cursor, every page of it; the caller moves the cursor only with the whole answer in hand.
    pub fn changes(&self, team: &str, since: Option<&str>) -> Res<Vec<LinearRead>> {
        let first = if since.is_some() { tl_core::linear::PAGE_CHANGES } else { tl_core::linear::PAGE_FULL };
        let mut all = Vec::new();
        let mut after: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let page = self.issues(team, since, after.as_deref(), first)?;
            all.extend(page.issues);
            after = page.next;
            if after.is_none() {
                break;
            }
        }
        Ok(all)
    }

    pub fn issue(&self, id: &str) -> Res<LinearIssuePage> {
        let v = self.run("Issue", json!({ "id": id }))?;
        page(&v["issue"]).ok_or_else(|| Fail::Other(t!("Linear has no issue {id}.", "Linear에 {id} 이슈가 없어요.")))
    }

    fn written(v: &Value, what: &str) -> Res<(LinearIssue, String)> {
        if v[what]["success"].as_bool() != Some(true) {
            return Err(Fail::Other(t!("Linear didn't save the change.", "Linear가 변경을 저장하지 않았어요.")));
        }
        let issue = &v[what]["issue"];
        Ok((read(issue).ok_or_else(|| Fail::Other(t!("Linear didn't return the issue.", "Linear가 이슈를 돌려주지 않았어요.")))?.issue, text(&issue["description"])))
    }

    /// Changes an issue; the answer is the issue as Linear has it now, with its description.
    pub fn update(&self, id: &str, patch: &LinearPatch) -> Res<(LinearIssue, String)> {
        Self::written(&self.run("IssueUpdate", json!({ "id": id, "input": patch.input() }))?, "issueUpdate")
    }

    pub fn create(&self, draft: &LinearDraft) -> Res<(LinearIssue, String)> {
        Self::written(&self.run("IssueCreate", json!({ "input": draft.input() }))?, "issueCreate")
    }

    pub fn comment(&self, issue: &str, body: &str, parent: Option<&str>) -> Res<LinearComment> {
        let mut input = json!({ "issueId": issue, "body": body });
        if let Some(p) = parent {
            input["parentId"] = p.into();
        }
        let v = self.run("CommentCreate", json!({ "input": input }))?;
        Self::ok(&v["commentCreate"])?;
        Ok(comment(&v["commentCreate"]["comment"]))
    }

    pub fn edit_comment(&self, id: &str, body: &str) -> Res<LinearComment> {
        let v = self.run("CommentUpdate", json!({ "id": id, "input": { "body": body } }))?;
        Self::ok(&v["commentUpdate"])?;
        Ok(comment(&v["commentUpdate"]["comment"]))
    }

    pub fn delete_comment(&self, id: &str) -> Res<()> {
        Self::ok(&self.run("CommentDelete", json!({ "id": id }))?["commentDelete"])
    }

    fn ok(v: &Value) -> Res<()> {
        if v["success"].as_bool() == Some(true) { Ok(()) } else { Err(Fail::Other(t!("Linear didn't save the change.", "Linear가 변경을 저장하지 않았어요."))) }
    }

    /// Relates two issues. `BlockedBy` and `DuplicatedBy` are written from the other issue's side, the way Linear keeps them.
    pub fn relate(&self, issue: &str, other: &str, kind: LinearRelationKind) -> Res<()> {
        let (from, to, word) = match kind {
            LinearRelationKind::Blocks => (issue, other, "blocks"),
            LinearRelationKind::BlockedBy => (other, issue, "blocks"),
            LinearRelationKind::Duplicate => (issue, other, "duplicate"),
            LinearRelationKind::DuplicatedBy => (other, issue, "duplicate"),
            LinearRelationKind::Related => (issue, other, "related"),
        };
        Self::ok(&self.run("RelationCreate", json!({ "input": { "issueId": from, "relatedIssueId": to, "type": word } }))?["issueRelationCreate"])
    }

    pub fn unrelate(&self, relation: &str) -> Res<()> {
        Self::ok(&self.run("RelationDelete", json!({ "id": relation }))?["issueRelationDelete"])
    }

    pub fn add_link(&self, issue: &str, url: &str, title: Option<&str>) -> Res<()> {
        Self::ok(&self.run("LinkCreate", json!({ "issueId": issue, "url": url, "title": title }))?["attachmentLinkURL"])
    }

    pub fn remove_link(&self, attachment: &str) -> Res<()> {
        Self::ok(&self.run("LinkDelete", json!({ "id": attachment }))?["attachmentDelete"])
    }

    pub fn templates(&self) -> Res<Vec<LinearTemplate>> {
        let v = self.run("Templates", json!({}))?;
        Ok(v["templates"].as_array().into_iter().flatten().filter_map(template).collect())
    }
}

/// Where Linear is asked: a stand-in named by `THREADLINE_LINEAR_API`, the sign-in stand-in's Linear, or Linear itself.
pub fn api() -> String {
    if let Some(api) = std::env::var("THREADLINE_LINEAR_API").ok().filter(|a| !a.is_empty()) {
        return api;
    }
    match std::env::var("THREADLINE_OAUTH_BASE").ok().filter(|b| !b.is_empty()) {
        Some(base) => format!("{}/linear/api", base.trim_end_matches('/')),
        None => API.to_string(),
    }
}
