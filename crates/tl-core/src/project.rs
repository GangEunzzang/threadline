use crate::event::{Event, EventKind};
use crate::t;
use serde::{Deserialize, Serialize};

/// Several repositories that are worked on together, such as a web app and its API.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Project {
    pub id: String,
    pub name: String,
    /// Repository keys: a local path, or `ssh://host/path` for one on an SSH host.
    pub repos: Vec<String>,
}

pub const MAX_NAME: usize = 60;

fn clean_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(t!("Give the project a name.", "프로젝트 이름을 입력해 주세요."));
    }
    Ok(name.chars().take(MAX_NAME).collect())
}

fn id_for(name: &str, taken: &[Project]) -> String {
    let base: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let base = base.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    let base = if base.is_empty() { "project".to_string() } else { base };
    let mut id = base.clone();
    let mut n = 2;
    while taken.iter().any(|p| p.id == id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// Creates a project; a repository already in another project moves to the new one.
pub fn create(projects: &mut Vec<Project>, name: &str, repos: &[String]) -> Result<Project, String> {
    let name = clean_name(name)?;
    let project = Project { id: id_for(&name, projects), name, repos: Vec::new() };
    projects.push(project.clone());
    for repo in repos {
        add_repo(projects, &project.id, repo)?;
    }
    Ok(projects.iter().find(|p| p.id == project.id).cloned().unwrap_or(project))
}

pub fn rename(projects: &mut [Project], id: &str, name: &str) -> Result<(), String> {
    let name = clean_name(name)?;
    let project = projects.iter_mut().find(|p| p.id == id).ok_or_else(missing)?;
    project.name = name;
    Ok(())
}

/// A repository belongs to one project at most, so adding it here takes it out of any other.
pub fn add_repo(projects: &mut [Project], id: &str, repo: &str) -> Result<(), String> {
    let repo = repo.trim().trim_end_matches('/');
    if repo.is_empty() {
        return Err(t!("Pick a repository.", "저장소를 골라 주세요."));
    }
    if !projects.iter().any(|p| p.id == id) {
        return Err(missing());
    }
    for p in projects.iter_mut() {
        if p.id == id {
            if !p.repos.iter().any(|r| r == repo) {
                p.repos.push(repo.to_string());
            }
        } else {
            p.repos.retain(|r| r != repo);
        }
    }
    Ok(())
}

pub fn remove_repo(projects: &mut [Project], id: &str, repo: &str) -> Result<(), String> {
    let project = projects.iter_mut().find(|p| p.id == id).ok_or_else(missing)?;
    project.repos.retain(|r| r != repo);
    Ok(())
}

fn missing() -> String {
    t!("That project was removed.", "삭제된 프로젝트예요.")
}

/// The project a repository belongs to.
pub fn of_repo<'a>(projects: &'a [Project], repo: &str) -> Option<&'a Project> {
    projects.iter().find(|p| p.repos.iter().any(|r| r == repo))
}

/// Where two repository keys run: `None` for this Mac, else the SSH host.
pub fn host_of(repo: &str) -> Option<&str> {
    crate::remote::split_key(repo).map(|(host, _)| host)
}

/// A feature can take in another repository of its project only when both live on the same machine.
pub fn can_link(primary: &str, other: &str) -> Result<(), String> {
    if primary == other {
        return Err(t!("That's the feature's own repository.", "이 기능의 저장소예요."));
    }
    if host_of(primary) != host_of(other) {
        return Err(t!(
            "Repositories on different machines can't share a feature folder.",
            "다른 컴퓨터에 있는 저장소는 한 기능에 함께 넣을 수 없어요."
        ));
    }
    Ok(())
}

/// Another repository taking part in a feature: its own folder on the feature's branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinkedRepo {
    pub repo: String,
    pub name: String,
    pub folder: String,
    pub branch: String,
    pub base: String,
    pub checks: Option<LinkedChecks>,
    pub shipped: Option<LinkedShip>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinkedChecks {
    pub command: String,
    pub ok: bool,
    pub output: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinkedShip {
    pub commit: String,
    pub url: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at_ms: i64,
    #[serde(default)]
    pub merged: bool,
    #[serde(default)]
    pub closed: bool,
    /// Its checks are still running.
    #[serde(default)]
    pub pending: bool,
    /// Names of its failing checks.
    #[serde(default)]
    pub failing: Vec<String>,
}

impl LinkedShip {
    /// The pull request still waits to be merged.
    pub fn open_pr(&self) -> Option<&str> {
        self.url.as_deref().filter(|_| !self.merged && !self.closed)
    }
}

/// A linked repository with what changed in its folder, read when asked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LinkedStatus {
    pub link: LinkedRepo,
    pub files: Vec<crate::event::FileChange>,
    /// Why the folder couldn't be read, for example after it was removed by hand.
    pub error: Option<String>,
    /// The check command from that repository's setup.
    pub check_command: Option<String>,
}

pub fn linked_repos(events: &[Event]) -> Vec<LinkedRepo> {
    let mut linked: Vec<LinkedRepo> = Vec::new();
    for e in events {
        match &e.kind {
            EventKind::RepoLinked { repo, name, folder, branch, base } => {
                linked.retain(|l| l.repo != *repo);
                linked.push(LinkedRepo { repo: repo.clone(), name: name.clone(), folder: folder.clone(), branch: branch.clone(), base: base.clone(), checks: None, shipped: None });
            }
            EventKind::RepoUnlinked { repo } => linked.retain(|l| l.repo != *repo),
            EventKind::LinkedChecksFinished { repo, command, ok, output } => {
                if let Some(l) = linked.iter_mut().find(|l| l.repo == *repo) {
                    l.checks = Some(LinkedChecks { command: command.clone(), ok: *ok, output: output.clone(), at_ms: e.at_ms });
                }
            }
            EventKind::LinkedShipped { repo, commit, url } => {
                if let Some(l) = linked.iter_mut().find(|l| l.repo == *repo) {
                    let url = url.clone().or_else(|| l.shipped.as_ref().and_then(|s| s.url.clone()));
                    l.shipped = Some(LinkedShip { commit: commit.clone(), url, at_ms: e.at_ms, merged: false, closed: false, pending: false, failing: Vec::new() });
                }
            }
            EventKind::LinkedPrChecked { repo, merged, closed, pending, failing } => {
                if let Some(s) = linked.iter_mut().find(|l| l.repo == *repo).and_then(|l| l.shipped.as_mut()) {
                    s.merged = *merged;
                    s.closed = *closed;
                    s.pending = *pending;
                    s.failing = failing.clone();
                }
            }
            _ => {}
        }
    }
    linked
}

/// The feature's folder inside a linked repository; named after the home repository so it can't clash with that repository's own features.
pub fn linked_folder(linked_root: &std::path::Path, home_name: &str, feature: &str) -> std::path::PathBuf {
    let home: String = home_name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    linked_root.join(".threadline").join("worktrees").join(format!("{home}-{feature}"))
}

/// Told to the agent on every build run, so it knows where the other parts of the feature live.
pub fn agent_note(home_name: &str, linked: &[LinkedRepo]) -> Option<String> {
    if linked.is_empty() {
        return None;
    }
    let mut note = format!(
        "This feature spans {} repositories. You're in {home_name} (the current folder). Make the changes each repository needs in its own folder:",
        linked.len() + 1
    );
    for l in linked {
        note.push_str(&format!("\n- {}: {} (branch {})", l.name, l.folder, l.branch));
    }
    note.push_str("\nKeep each repository's changes inside its own folder.");
    Some(note)
}

/// The lines added to each pull request of a feature that spans repositories, pointing at the others.
pub fn pr_links(feature: &str, prs: &[(String, String)], own: &str) -> String {
    let others: Vec<&(String, String)> = prs.iter().filter(|(name, _)| name != own).collect();
    if others.is_empty() {
        return String::new();
    }
    let mut text = format!("\n\n### Part of {feature} across repositories\n");
    for (name, url) in others {
        text.push_str(&format!("\n- {name}: {url}"));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::FeatureId;

    fn ev(kind: EventKind, at_ms: i64) -> Event {
        Event { seq: at_ms, feature_id: FeatureId::from_number(1), at_ms, v: 1, kind }
    }

    #[test]
    fn a_repo_lives_in_one_project() {
        let mut projects = Vec::new();
        let shop = create(&mut projects, " Shop ", &["/c/api".into(), "/c/web/".into()]).expect("created");
        assert_eq!(shop.name, "Shop");
        assert_eq!(shop.id, "shop");
        assert_eq!(shop.repos, vec!["/c/api", "/c/web"]);
        let other = create(&mut projects, "Shop", &["/c/web".into()]).expect("created");
        assert_eq!(other.id, "shop-2");
        assert_eq!(projects[0].repos, vec!["/c/api"]);
        assert_eq!(of_repo(&projects, "/c/web").map(|p| p.id.as_str()), Some("shop-2"));
        assert!(create(&mut projects, "  ", &[]).is_err());
        remove_repo(&mut projects, "shop", "/c/api").expect("removed");
        assert!(projects[0].repos.is_empty());
        rename(&mut projects, "shop", "Store").expect("renamed");
        assert_eq!(projects[0].name, "Store");
        assert!(rename(&mut projects, "gone", "x").is_err());
    }

    #[test]
    fn only_repos_on_the_same_machine_link() {
        assert!(can_link("/c/api", "/c/web").is_ok());
        assert!(can_link("/c/api", "/c/api").is_err());
        assert!(can_link("/c/api", "ssh://box/c/web").is_err());
        assert!(can_link("ssh://box/c/api", "ssh://box/c/web").is_ok());
        assert!(can_link("ssh://box/c/api", "ssh://other/c/web").is_err());
    }

    #[test]
    fn linked_repos_follow_the_thread() {
        let link = |repo: &str| EventKind::RepoLinked { repo: repo.into(), name: repo.trim_start_matches("/c/").into(), folder: format!("{repo}/.threadline/worktrees/api-FEAT-1"), branch: "thread/feat-1-x".into(), base: "abc".into() };
        let events = vec![
            ev(link("/c/web"), 1),
            ev(link("/c/infra"), 2),
            ev(EventKind::LinkedChecksFinished { repo: "/c/web".into(), command: "npm test".into(), ok: false, output: "1 failed".into() }, 3),
            ev(EventKind::LinkedShipped { repo: "/c/web".into(), commit: "c1".into(), url: Some("https://x/pr/2".into()) }, 4),
            ev(EventKind::LinkedShipped { repo: "/c/web".into(), commit: "c2".into(), url: None }, 5),
            ev(EventKind::RepoUnlinked { repo: "/c/infra".into() }, 6),
            ev(EventKind::LinkedPrChecked { repo: "/c/web".into(), merged: false, closed: false, pending: false, failing: vec!["web-tests".into()] }, 7),
        ];
        let linked = linked_repos(&events);
        assert_eq!(linked.len(), 1);
        assert_eq!(linked[0].name, "web");
        assert_eq!(linked[0].checks.as_ref().map(|c| c.ok), Some(false));
        let shipped = linked[0].shipped.as_ref().expect("shipped");
        assert_eq!(shipped.commit, "c2");
        assert_eq!(shipped.url.as_deref(), Some("https://x/pr/2"), "a later push keeps the pull request");
        assert_eq!(shipped.failing, vec!["web-tests"]);
        assert_eq!(shipped.open_pr(), Some("https://x/pr/2"));
    }

    #[test]
    fn notes_and_links_name_the_other_repos() {
        assert!(agent_note("api", &[]).is_none());
        let web = LinkedRepo { repo: "/c/web".into(), name: "web".into(), folder: "/c/web/.threadline/worktrees/api-FEAT-1".into(), branch: "thread/feat-1".into(), base: "b".into(), checks: None, shipped: None };
        let note = agent_note("api", &[web]).expect("note");
        assert!(note.contains("2 repositories") && note.contains("/c/web/.threadline/worktrees/api-FEAT-1"));
        let prs = vec![("api".to_string(), "https://x/api/1".to_string()), ("web".to_string(), "https://x/web/2".to_string())];
        let links = pr_links("FEAT-1", &prs, "api");
        assert!(links.contains("web: https://x/web/2") && !links.contains("api/1"));
        assert_eq!(pr_links("FEAT-1", &prs[..1], "api"), "");
        assert_eq!(linked_folder(std::path::Path::new("/c/web"), "my api", "FEAT-1"), std::path::PathBuf::from("/c/web/.threadline/worktrees/my-api-FEAT-1"));
    }
}
