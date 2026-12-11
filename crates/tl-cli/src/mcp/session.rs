use crate::client::Client;
use crate::fail::Fail;
use crate::{parse, place};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;
use tl_api::{RepoInfo, Request};
use tl_core::{FeatureId, FeatureView};

/// One MCP client's connection to the background service, opened on the first tool call.
#[derive(Default)]
pub struct Session {
    client: Option<Client>,
}

impl Session {
    pub fn call(&mut self, req: Request) -> Result<Value, Fail> {
        if self.client.is_none() {
            self.client = Some(Client::connect()?);
        }
        let Some(client) = self.client.as_mut() else { return Err(Fail::unreachable("no connection".into())) };
        let out = client.call(&req);
        if out.as_ref().is_err_and(|e| e.code == "service_unreachable") {
            self.client = None;
        }
        out
    }

    /// Waits for the next thread event, at most `timeout`.
    pub fn idle(&mut self, timeout: Duration) -> Result<(), Fail> {
        match self.client.as_mut() {
            Some(c) => c.next_event(timeout).map(|_| ()),
            None => {
                std::thread::sleep(timeout);
                Ok(())
            }
        }
    }

    pub fn recent(&mut self) -> Result<Vec<RepoInfo>, Fail> {
        parse(self.call(Request::RepoRecent)?)
    }

    /// `repo` from the arguments: a path, or the name of a repository Threadline knows; else the folder the client runs in.
    pub fn repo(&mut self, args: &Value) -> Result<String, Fail> {
        let given = args.get("repo").and_then(Value::as_str).map(str::trim).filter(|r| !r.is_empty());
        if let Some(r) = given {
            if Path::new(r).exists() {
                return place::repo(Some(r)).map_err(crate::not_a_repo);
            }
            let recent = self.recent()?;
            return recent
                .iter()
                .find(|i| i.name.eq_ignore_ascii_case(r) || i.path == r)
                .map(|i| i.path.clone())
                .ok_or_else(|| Fail::new("not_a_repo", format!("No repository {r}.")).with_fix(format!("Pass a path, or one of: {}.", names(&recent))));
        }
        if let Ok(r) = place::repo(None) {
            return Ok(r);
        }
        let recent = self.recent()?;
        match recent.as_slice() {
            [only] => Ok(only.path.clone()),
            [] => Err(Fail::new("not_a_repo", "Threadline has no repositories yet.").with_fix("Pass repo: \"/path/to/repo\"; it's added on first use.")),
            _ => Err(Fail::new("not_a_repo", "Which repository?").with_fix(format!("Pass repo: one of {}.", names(&recent)))),
        }
    }

    pub fn feature(&mut self, repo: &str, id: &FeatureId) -> Result<FeatureView, Fail> {
        parse(self.call(Request::FeatureGet { repo: repo.to_string(), id: id.clone() })?)
    }
}

fn names(list: &[RepoInfo]) -> String {
    list.iter().map(|r| format!("{} ({})", r.name, r.path)).collect::<Vec<_>>().join(", ")
}

/// The feature named by `id` in the arguments.
pub fn feature_id(args: &Value) -> Result<FeatureId, Fail> {
    let raw = match args.get("id") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => return Err(Fail::usage("Pass id, the feature, like \"FEAT-3\".").with_fix("all_work lists features with their ids.")),
    };
    place::feature_id(&raw).ok_or_else(|| Fail::usage(format!("{raw} isn't a feature id. Use one like FEAT-3.")))
}
