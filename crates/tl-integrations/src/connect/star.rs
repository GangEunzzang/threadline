use super::Connections;

const REPO: &str = "GangEunzzang/threadline";

impl Connections {
    /// Whether the person already starred Threadline on GitHub; None when gh can't say.
    pub fn starred(&self) -> Option<bool> {
        let (owner, name) = REPO.split_once('/')?;
        let query = format!("query={{repository(owner:\"{owner}\",name:\"{name}\"){{viewerHasStarred}}}}");
        match self.inner.tools.run("gh", &["api", "graphql", "--hostname", "github.com", "-f", &query, "--jq", ".data.repository.viewerHasStarred"])?.as_str() {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }

    /// Stars Threadline with the person's own gh sign-in; false when gh couldn't.
    pub fn star(&self) -> bool {
        self.inner.tools.run("gh", &["api", "--method", "PUT", "--hostname", "github.com", "--silent", &format!("user/starred/{REPO}")]).is_some()
    }
}
