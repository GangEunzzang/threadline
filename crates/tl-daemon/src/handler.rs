use crate::repos::Repos;
use serde::Serialize;
use serde_json::Value;
use tl_api::Request;

fn json<T: Serialize>(v: T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

pub fn handle(repos: &Repos, req: Request) -> Result<Value, String> {
    let e = |err: tl_app::AppError| err.to_string();
    match req {
        Request::RepoOpen { path } => json(repos.open(&path)?.1),
        Request::RepoRecent => json(repos.recent()),
        Request::AgentsDetect => json(tl_agents::builtin().iter().map(|a| a.detect()).collect::<Vec<_>>()),
        Request::FeaturesList { repo } => json(repos.get(&repo)?.list_features().map_err(e)?),
        Request::FeatureGet { repo, id } => json(repos.get(&repo)?.feature(&id).map_err(e)?),
        Request::FeatureThread { repo, id } => json(repos.get(&repo)?.thread(&id).map_err(e)?),
        Request::FeatureCreate { repo, description } => json(repos.get(&repo)?.create_feature(&description).map_err(e)?),
        Request::SpecEdit { repo, id, body } => json(repos.get(&repo)?.edit_spec(&id, &body).map_err(e)?),
        Request::SpecApprove { repo, id } => json(repos.get(&repo)?.approve_spec(&id).map_err(e)?),
        Request::MessageSend { repo, id, text, agent } => {
            json(repos.get(&repo)?.send_message(&id, &text, agent.as_deref()).map_err(e)?)
        }
        Request::RunStop { repo, id } => json(repos.get(&repo)?.stop_run(&id).map_err(e)?),
    }
}
