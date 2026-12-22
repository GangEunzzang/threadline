//! A stand-in Linear for tests: one workspace in memory, answered by operation name.

use crate::http::{Http, Request, Response};
use serde_json::{json, Value};
use std::sync::Mutex;
use tl_core::ports::PortResult;

pub const KEY: &str = "lin_api_test";

#[derive(Default)]
pub struct World {
    pub teams: Vec<Value>,
    pub issues: Vec<Value>,
    pub comments: Vec<Value>,
    pub minute: u32,
    pub seq: u32,
    /// The next this many requests are refused as too many.
    pub limit_next: u32,
    /// Refuses one request after this many more have been answered.
    pub limit_after: Option<u32>,
    pub revoked: bool,
    pub github: bool,
    /// Every request, as `Operation variables`.
    pub log: Vec<String>,
}

#[derive(Default)]
pub struct FakeLinear(pub Mutex<World>);

impl World {
    pub fn tick(&mut self) -> String {
        self.minute += 1;
        format!("2026-12-01T{:02}:{:02}:00.000Z", 9 + self.minute / 60, self.minute % 60)
    }

    pub fn add(&mut self, team: &str, title: &str, state: &str) -> String {
        self.seq += 1;
        let (n, at) = (self.seq, self.tick());
        let id = format!("i{n}");
        self.issues.push(json!({
            "id": id, "identifier": format!("ABC-{n}"), "number": n, "title": title, "description": "", "url": format!("https://linear.app/acme/issue/ABC-{n}"),
            "priority": 0, "estimate": null, "sortOrder": -(n as f64), "branchName": format!("ada/abc-{n}"), "dueDate": null, "labelIds": [],
            "createdAt": at, "updatedAt": at, "completedAt": null, "canceledAt": null, "archivedAt": null, "trashed": false,
            "state": { "id": state }, "team": { "id": team }, "assignee": null, "creator": { "id": "u1" }, "cycle": null, "project": null, "parent": null,
        }));
        id
    }

    pub fn touch(&mut self, id: &str, f: impl FnOnce(&mut Value)) {
        let at = self.tick();
        if let Some(i) = self.issues.iter_mut().find(|i| i["id"] == id) {
            f(i);
            i["updatedAt"] = at.into();
        }
    }
}

impl FakeLinear {
    pub fn acme() -> Self {
        let me = Self::default();
        {
            let mut w = me.0.lock().expect("world");
            w.teams = vec![json!({ "id": "t1", "key": "ABC", "name": "Product", "cyclesEnabled": true, "issueEstimationType": "fibonacci", "activeCycle": { "id": "c1" } })];
        }
        me
    }

    pub fn with<T>(&self, f: impl FnOnce(&mut World) -> T) -> T {
        f(&mut self.0.lock().expect("world"))
    }

    pub fn asked(&self, op: &str) -> usize {
        self.with(|w| w.log.iter().filter(|l| l.starts_with(op)).count())
    }
}

fn apply(issue: &mut Value, input: &Value) {
    for (k, v) in input.as_object().into_iter().flatten() {
        match k.as_str() {
            "stateId" => issue["state"] = json!({ "id": v }),
            "assigneeId" => issue["assignee"] = if v.is_null() { Value::Null } else { json!({ "id": v }) },
            "cycleId" => issue["cycle"] = if v.is_null() { Value::Null } else { json!({ "id": v }) },
            "projectId" => issue["project"] = if v.is_null() { Value::Null } else { json!({ "id": v }) },
            "parentId" => issue["parent"] = if v.is_null() { Value::Null } else { json!({ "id": v }) },
            "teamId" | "templateId" => {}
            other => issue[other] = v.clone(),
        }
    }
}

impl Http for FakeLinear {
    fn send(&self, req: &Request) -> PortResult<Response> {
        let mut w = self.0.lock().expect("world");
        let body = req.body.clone().unwrap_or_default();
        let (op, vars) = (body["operationName"].as_str().unwrap_or_default().to_string(), body["variables"].clone());
        w.log.push(format!("{op} {vars}"));
        let key = req.headers.iter().find(|(k, _)| k == "Authorization").map(|(_, v)| v.as_str()).unwrap_or_default();
        if w.revoked || key != KEY {
            return Ok(Response { status: 401, body: json!({ "errors": [{ "message": "Authentication required", "extensions": { "code": "AUTHENTICATION_ERROR" } }] }) });
        }
        match w.limit_after {
            Some(0) => {
                w.limit_after = None;
                w.limit_next = 1;
            }
            Some(n) => w.limit_after = Some(n - 1),
            None => {}
        }
        if w.limit_next > 0 {
            w.limit_next -= 1;
            return Ok(Response { status: 400, body: json!({ "errors": [{ "message": "Rate limit exceeded", "extensions": { "code": "RATELIMITED" } }], "retry_after": 30 }) });
        }
        if !body["query"].as_str().is_some_and(|q| q.contains(&op) && !q.contains("...") || q.contains("fragment ")) {
            return Ok(Response { status: 400, body: json!({ "errors": [{ "message": format!("a fragment is spread but not sent in {op}") }] }) });
        }
        let ok = |data: Value| Ok(Response { status: 200, body: json!({ "data": data }) });
        match op.as_str() {
            "Viewer" => ok(json!({ "viewer": { "id": "u1", "name": "Ada Lovelace", "displayName": "ada", "email": "ada@acme.dev", "avatarUrl": null, "active": true }, "organization": { "id": "o1", "name": "Acme", "urlKey": "acme" } })),
            "Teams" => ok(json!({ "teams": { "nodes": w.teams } })),
            "Team" => ok(json!({ "team": {
                "id": vars["id"],
                "states": { "nodes": [
                    { "id": "s-done", "name": "Done", "type": "completed", "color": "#5e6ad2", "position": 3 },
                    { "id": "s-todo", "name": "Todo", "type": "unstarted", "color": "#e2e2e2", "position": 1 },
                    { "id": "s-prog", "name": "In Progress", "type": "started", "color": "#f2c94c", "position": 2 },
                    { "id": "s-back", "name": "Backlog", "type": "backlog", "color": "#bec2c8", "position": 0 },
                ] },
                "labels": { "nodes": [{ "id": "l-bug", "name": "Bug", "color": "#eb5757" }] },
                "members": { "nodes": [{ "id": "u1" }] },
                "cycles": { "nodes": [{ "id": "c1", "number": 7, "name": null, "startsAt": "2026-11-30T00:00:00.000Z", "endsAt": "2026-12-14T00:00:00.000Z" }] },
            } })),
            "Shared" => ok(json!({
                "users": { "nodes": [] },
                "issueLabels": { "nodes": [{ "id": "l-feat", "name": "Feature", "color": "#bb87fc" }] },
                "projects": { "nodes": [{ "id": "p1", "name": "Exports", "color": "#4ea7fc", "url": "https://linear.app/acme/project/exports", "teams": { "nodes": [{ "id": "t1" }] }, "status": { "name": "In Progress", "type": "started" } }] },
                "integrations": { "nodes": if w.github { vec![json!({ "service": "github" })] } else { vec![] } },
            })),
            "Issues" => {
                let team = vars["filter"]["team"]["id"]["eq"].as_str().unwrap_or_default();
                let since = vars["filter"]["updatedAt"]["gte"].as_str();
                let mut list: Vec<Value> = w.issues.iter().filter(|i| i["team"]["id"] == team && since.is_none_or(|s| i["updatedAt"].as_str().unwrap_or_default() >= s)).cloned().collect();
                list.sort_by(|a, b| b["updatedAt"].as_str().cmp(&a["updatedAt"].as_str()));
                let from: usize = vars["after"].as_str().and_then(|a| a.parse().ok()).unwrap_or(0);
                let first = vars["first"].as_u64().unwrap_or(50) as usize;
                let end = (from + first).min(list.len());
                ok(json!({ "issues": { "nodes": list[from.min(end)..end], "pageInfo": { "hasNextPage": end < list.len(), "endCursor": end.to_string() } } }))
            }
            "Issue" => {
                let id = vars["id"].as_str().unwrap_or_default();
                let Some(mut issue) = w.issues.iter().find(|i| i["id"] == id || i["identifier"] == id).cloned() else { return ok(json!({ "issue": null })) };
                let comments: Vec<Value> = w.comments.iter().filter(|c| c["issue"] == issue["id"]).cloned().collect();
                issue["comments"] = json!({ "nodes": comments });
                for k in ["relations", "inverseRelations", "attachments", "history"] {
                    issue[k] = json!({ "nodes": [] });
                }
                ok(json!({ "issue": issue }))
            }
            "IssueUpdate" => {
                let id = vars["id"].as_str().unwrap_or_default().to_string();
                let input = vars["input"].clone();
                w.touch(&id, |i| apply(i, &input));
                let issue = w.issues.iter().find(|i| i["id"] == id.as_str()).cloned();
                ok(json!({ "issueUpdate": { "success": issue.is_some(), "issue": issue } }))
            }
            "IssueCreate" => {
                let input = vars["input"].clone();
                let id = w.add(input["teamId"].as_str().unwrap_or_default(), input["title"].as_str().unwrap_or_default(), input["stateId"].as_str().unwrap_or("s-back"));
                w.touch(&id, |i| apply(i, &input));
                let issue = w.issues.iter().find(|i| i["id"] == id.as_str()).cloned();
                ok(json!({ "issueCreate": { "success": true, "issue": issue } }))
            }
            "CommentCreate" => {
                w.seq += 1;
                let at = w.tick();
                let c = json!({ "id": format!("c{}", w.seq), "body": vars["input"]["body"], "createdAt": at, "editedAt": null, "url": "", "user": { "id": "u1" }, "parent": vars["input"]["parentId"].as_str().map(|p| json!({ "id": p })), "issue": vars["input"]["issueId"] });
                w.comments.push(c.clone());
                ok(json!({ "commentCreate": { "success": true, "comment": c } }))
            }
            "CommentUpdate" => {
                let at = w.tick();
                let c = w.comments.iter_mut().find(|c| c["id"] == vars["id"]).map(|c| {
                    c["body"] = vars["input"]["body"].clone();
                    c["editedAt"] = at.into();
                    c.clone()
                });
                ok(json!({ "commentUpdate": { "success": c.is_some(), "comment": c } }))
            }
            "CommentDelete" => {
                let before = w.comments.len();
                w.comments.retain(|c| c["id"] != vars["id"]);
                ok(json!({ "commentDelete": { "success": w.comments.len() < before } }))
            }
            "Templates" => ok(json!({ "templates": [
                { "id": "tpl1", "name": "Bug report", "type": "issue", "team": { "id": "t1" }, "templateData": json!({ "title": "Bug: ", "description": "## Steps\n", "priority": 2, "labelIds": ["l-bug"] }).to_string() },
                { "id": "tpl2", "name": "Project kickoff", "type": "project", "team": null, "templateData": {} },
            ] })),
            _ => Ok(Response { status: 400, body: json!({ "errors": [{ "message": format!("unknown operation {op}") }] }) }),
        }
    }
}
