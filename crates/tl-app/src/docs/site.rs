use crate::{App, AppError, AppResult};
use std::path::{Path, PathBuf};
use tl_core::doc_site::{self, Site, SiteDoc, SiteExported, SitePlan, SiteTool};
use tl_core::t;

impl App {
    fn site(&self, tool: SiteTool) -> AppResult<Site> {
        let built = self.doc_index()?;
        let mut docs: Vec<SiteDoc> = built
            .docs
            .iter()
            .zip(built.texts.iter())
            .filter(|(d, _)| !d.obsolete)
            .map(|(d, (_, text))| SiteDoc { path: d.path.clone(), title: d.title.clone(), summary: d.summary.clone(), kind: Some(d.kind), purpose: d.purpose, generated: d.generated, text: text.clone() })
            .collect();
        for (path, title, text) in self.unsaved_wiki() {
            if !docs.iter().any(|d| d.path == path) {
                docs.push(SiteDoc { path, title, summary: String::new(), kind: None, purpose: Some(tl_core::doc_health::Purpose::Explanation), generated: true, text });
            }
        }
        if docs.is_empty() {
            return Err(AppError::Rejected(t!("There are no docs to export yet.", "아직 내보낼 문서가 없어요.")));
        }
        Ok(doc_site::export(&self.repo_title(), &docs, tool))
    }

    fn repo_title(&self) -> String {
        self.repo().file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "docs".into())
    }

    /// What exporting the docs as a site would write: the sidebar, the files and a preview. Nothing is written.
    pub fn site_plan(&self, tool: SiteTool) -> AppResult<SitePlan> {
        let site = self.site(tool)?;
        let preview = site.files.iter().find(|f| f.path == "preview.html").map(|f| f.text.clone()).unwrap_or_default();
        Ok(SitePlan { tool, pages: site.pages, groups: site.groups, files: site.files.iter().map(|f| f.path.clone()).chain(site.assets.iter().map(|(_, to)| to.clone())).collect(), preview, commands: tool.commands() })
    }

    /// Writes the docs as a site for `tool` into `dir`. The folder is only written to; nothing is built, published or deployed.
    pub fn export_site(&self, tool: SiteTool, dir: &str) -> AppResult<SiteExported> {
        let dir = dir.trim();
        if dir.is_empty() {
            return Err(AppError::Rejected(t!("Choose a folder to export to.", "내보낼 폴더를 골라 주세요.")));
        }
        let target = if let Some(rest) = dir.strip_prefix("~/") { std::env::var_os("HOME").map(|h| PathBuf::from(h).join(rest)).unwrap_or_else(|| PathBuf::from(dir)) } else { PathBuf::from(dir) };
        let target = if target.is_absolute() { target } else { self.repo().join(target) };
        if same_folder(&target, self.repo()) {
            return Err(AppError::Rejected(t!("Choose a folder of its own for the site, not the repository's root.", "저장소 루트 말고 사이트만 둘 폴더를 골라 주세요.")));
        }
        let site = self.site(tool)?;
        let bytes = self.inner.ports.docs.export_site(self.repo(), &target, &site.files, &site.assets)?;
        Ok(SiteExported { tool, dir: target.to_string_lossy().into_owned(), files: (site.files.len() + site.assets.len()) as u32, pages: site.pages, bytes, commands: tool.commands() })
    }
}

fn same_folder(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
}
