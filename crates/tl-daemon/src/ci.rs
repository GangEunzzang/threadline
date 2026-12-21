use crate::repos::Repos;
use tl_core::ci::{CiSent, CiSentHow};
use tl_core::t;
use tl_core::term_agent::TermAgentState;

impl Repos {
    /// Gets a pull request's failing log to the session that can fix it. A feature that shipped the pull request gets it as a message
    /// to its agent; an agent the hooks report in a Threadline terminal on the pull request's branch gets it typed in; anything else
    /// gets the message back to copy.
    pub fn ci_send(&self, repo: &str, pr: &str) -> Result<CiSent, String> {
        let app = self.get(repo)?;
        let detail = app.ci_detail(pr).map_err(|e| e.to_string())?;
        if detail.prompt.is_empty() {
            return Err(t!("Nothing failed on #{}.", "#{}에는 실패한 점검이 없어요.", detail.pr.number));
        }
        let prompt = detail.prompt;
        if let Some(feature) = detail.pr.feature.clone() {
            app.send_message(&feature, &prompt, tl_app::session::SendOptions::default()).map_err(|e| e.to_string())?;
            return Ok(CiSent { how: CiSentHow::Feature, feature: Some(feature), pane: None, agent: None, prompt });
        }
        let in_terminal = app.ci_branch_feature(&detail.pr).and_then(|feature| self.term_agents_list().into_iter().find(|s| s.repo == repo && s.feature == feature && s.state != TermAgentState::Error));
        if let Some(agent) = in_terminal {
            self.paste(&app, &agent.pane, &prompt)?;
            return Ok(CiSent { how: CiSentHow::Terminal, feature: Some(agent.feature), pane: Some(agent.pane), agent: Some(agent.agent), prompt });
        }
        Ok(CiSent { how: CiSentHow::Copy, feature: None, pane: None, agent: None, prompt })
    }

    /// Types text into a terminal as one paste, so its line breaks don't send it early, then presses Enter.
    fn paste(&self, app: &tl_app::App, pane: &str, text: &str) -> Result<(), String> {
        app.write_pane(pane, &format!("\x1b[200~{}\x1b[201~", text.replace('\x1b', ""))).map_err(|e| e.to_string())?;
        std::thread::sleep(std::time::Duration::from_millis(150));
        app.write_pane(pane, "\r").map_err(|e| e.to_string())
    }
}
