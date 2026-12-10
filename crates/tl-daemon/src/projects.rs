use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tl_core::project::{self, Project};

/// Projects of this Mac, kept in the app data so every window shares them.
pub struct Projects {
    file: PathBuf,
    lock: Mutex<()>,
}

impl Projects {
    pub fn new(data_dir: &Path) -> Self {
        Self { file: data_dir.join("projects.json"), lock: Mutex::new(()) }
    }

    pub fn list(&self) -> Vec<Project> {
        std::fs::read_to_string(&self.file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn change<T>(&self, f: impl FnOnce(&mut Vec<Project>) -> Result<T, String>) -> Result<T, String> {
        let _held = self.lock.lock().map_err(|_| "projects lock poisoned".to_string())?;
        let mut projects = self.list();
        let out = f(&mut projects)?;
        let text = serde_json::to_string_pretty(&projects).map_err(|e| e.to_string())?;
        std::fs::write(&self.file, text).map_err(|e| e.to_string())?;
        Ok(out)
    }

    pub fn create(&self, name: &str, repos: &[String]) -> Result<Project, String> {
        self.change(|p| project::create(p, name, repos))
    }

    pub fn rename(&self, id: &str, name: &str) -> Result<Vec<Project>, String> {
        self.change(|p| project::rename(p, id, name).map(|_| p.clone()))
    }

    pub fn add_repo(&self, id: &str, repo: &str) -> Result<Vec<Project>, String> {
        self.change(|p| project::add_repo(p, id, repo).map(|_| p.clone()))
    }

    pub fn remove_repo(&self, id: &str, repo: &str) -> Result<Vec<Project>, String> {
        self.change(|p| project::remove_repo(p, id, repo).map(|_| p.clone()))
    }

    pub fn delete(&self, id: &str) -> Result<Vec<Project>, String> {
        self.change(|p| {
            p.retain(|x| x.id != id);
            Ok(p.clone())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_are_kept_on_disk() {
        let dir = std::env::temp_dir().join(format!("tl-projects-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("test dir");
        let projects = Projects::new(&dir);
        assert!(projects.list().is_empty());
        let shop = projects.create("Shop", &["/c/api".into()]).expect("created");
        projects.add_repo(&shop.id, "/c/web").expect("added");
        let again = Projects::new(&dir).list();
        assert_eq!(again[0].repos, vec!["/c/api", "/c/web"]);
        projects.delete(&shop.id).expect("deleted");
        assert!(projects.list().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
