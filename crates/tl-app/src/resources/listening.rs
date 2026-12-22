//! Listening ports of what features run, across every open repository.
use crate::{App, AppError, AppResult};
use tl_core::listening::{attribute, conflicts, local_port, refused, refused_port, unowned, Folder, PortClaim, PortsView, Starter, Want};
use tl_core::workspace::ProcessKind;
use tl_core::{t, FeatureId};

impl App {
    pub fn repo_name(&self) -> String {
        self.repo().file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }

    fn port_starters(&self) -> Vec<Starter> {
        let (repo, repo_name) = (self.repo().to_string_lossy().into_owned(), self.repo_name());
        self.resource_owners()
            .into_iter()
            .map(|o| Starter { pid: o.pid, repo: repo.clone(), repo_name: repo_name.clone(), feature: o.feature, title: o.title, kind: o.kind, label: o.label, id: o.id })
            .collect()
    }

    fn port_folders(&self) -> Vec<Folder> {
        let (repo, repo_name) = (self.repo().to_string_lossy().into_owned(), self.repo_name());
        self.worktrees()
            .unwrap_or_default()
            .into_iter()
            .filter(|w| w.exists)
            .map(|w| Folder { path: std::fs::canonicalize(&w.path).map(|p| p.to_string_lossy().into_owned()).unwrap_or(w.path), repo: repo.clone(), repo_name: repo_name.clone(), feature: w.feature, title: w.title })
            .collect()
    }

    /// Ports features want without holding them: a running preview's address, and what a preview or command found taken.
    fn port_wants(&self) -> Vec<Want> {
        let processes = &self.inner.ports.processes;
        let preview_port = self.inner.ports.config.read(self.repo()).ok().flatten().and_then(|c| c.preview).and_then(|p| local_port(&p.url));
        let (repo, repo_name) = (self.repo().to_string_lossy().into_owned(), self.repo_name());
        let mut out = Vec::new();
        for id in self.inner.ports.store.feature_ids().unwrap_or_default() {
            let mut found: Vec<(u16, PortClaim)> = Vec::new();
            if let Some(v) = processes.view(&self.process_key(&id, ProcessKind::Preview)) {
                if v.running {
                    found.extend(preview_port.map(|p| (p, PortClaim::Preview)));
                } else if refused(&v.output) {
                    found.extend(refused_port(&v.output).or(preview_port).map(|p| (p, PortClaim::Refused)));
                }
            }
            if let Some(v) = processes.view(&self.process_key(&id, ProcessKind::Terminal))
                && !v.running
            {
                found.extend(refused_port(&v.output).map(|p| (p, PortClaim::Refused)));
            }
            if found.is_empty() {
                continue;
            }
            let title = self.load(&id).ok().map(|f| f.title);
            out.extend(found.into_iter().map(|(port, claim)| Want { repo: repo.clone(), repo_name: repo_name.clone(), feature: Some(id.clone()), title: title.clone(), port, claim }));
        }
        out
    }
}

/// Every feature's listening ports on this Mac, with the ports two features want at once. `own` is this process.
pub fn ports_view(apps: &[App], own: u32) -> PortsView {
    let Some(first) = apps.first() else { return PortsView { available: true, ..PortsView::default() } };
    let probes = &first.inner.ports.probes;
    let sampled_ms = first.inner.ports.clock.now_ms();
    let Some(reading) = probes.listening() else { return PortsView { available: false, sampled_ms, ..PortsView::default() } };
    let starters: Vec<Starter> = apps.iter().flat_map(App::port_starters).collect();
    let loose = unowned(&reading, &starters, own);
    let (folders, dirs) = if loose.is_empty() { (Vec::new(), Default::default()) } else { (apps.iter().flat_map(App::port_folders).collect(), probes.working_dirs(&loose)) };
    let mut items = attribute(&reading, &starters, &folders, &dirs, own);
    for item in &mut items {
        item.command = first.inner.ports.redactor.mask(&item.command);
    }
    let wants: Vec<Want> = apps.iter().flat_map(App::port_wants).collect();
    let conflicts = conflicts(&items, &wants);
    PortsView { items, conflicts, available: true, sampled_ms }
}

/// Stops what listens on `port`: the preview or command that owns it, else the listening process itself.
pub fn stop_port(apps: &[App], own: u32, repo: &str, feature: Option<&FeatureId>, pid: u32, port: u16) -> AppResult<()> {
    let gone = || AppError::Rejected(t!("Nothing listens on port {port} any more.", "{port}번 포트는 이미 닫혔어요."));
    let view = ports_view(apps, own);
    let item = view.items.iter().find(|i| i.repo == repo && i.feature.as_ref() == feature && i.pid == pid && i.port == port).ok_or_else(gone)?;
    let app = apps.iter().find(|a| a.repo().to_string_lossy() == repo).ok_or_else(gone)?;
    match &item.owner {
        Some(owner) => app.stop_resource(owner),
        None => Ok(app.inner.ports.processes.terminate(pid)?),
    }
}
