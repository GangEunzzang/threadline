//! Source files are text people wrote: Korean comments, emoji in strings, combining marks. Every reader in this
//! crate works on byte offsets, so each must land on a character boundary wherever such text sits.

use std::fs;
use std::path::{Path, PathBuf};
use tl_core::ScanScope;
use tl_core::ports::{DesignSystems, DocFiles, FeatureMaps, Project};

/// Three bytes, four bytes, and a letter with a combining accent: a cut one byte off lands inside one of them.
const NOISE: &str = "요😀e\u{301}한";
const TEXT: &[&str] = &[
    "py", "ts", "tsx", "js", "jsx", "mjs", "md", "json", "html", "css", "yaml", "yml", "toml",
    "txt", "java", "go", "rb", "kt",
];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/e2e/fixtures")
}

fn copy_with_noise(from: &Path, to: &Path, stride: usize, phase: usize) {
    fs::create_dir_all(to).expect("folder");
    for entry in fs::read_dir(from).expect("fixture").flatten() {
        let (path, name) = (entry.path(), entry.file_name());
        let target = to.join(&name);
        if path.is_dir() {
            if name != "node_modules" && name != ".git" {
                copy_with_noise(&path, &target, stride, phase);
            }
            continue;
        }
        let is_text = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| TEXT.contains(&e));
        match fs::read_to_string(&path).ok().filter(|_| is_text) {
            Some(text) => {
                let mut out = String::with_capacity(text.len() * 2);
                for (i, c) in text.chars().enumerate() {
                    if i % stride == phase {
                        out.push_str(NOISE);
                    }
                    out.push(c);
                }
                fs::write(target, out).expect("write");
            }
            None => {
                fs::copy(&path, target).expect("copy");
            }
        }
    }
}

fn read_everything(repo: &Path) {
    let scope = ScanScope::default();
    let maps = tl_project::LocalMaps::default();
    let map = maps.draft(repo, None, &scope);
    let _ = maps.scan_calls(repo, &scope, &map);
    let _ = maps.scan_domains(repo, &scope);
    let docs = tl_project::LocalDocs::default();
    let _ = docs.list(repo, &scope);
    let _ = docs.reference(repo, &scope);
    let _ = tl_project::LocalDesignSystems::default().read(repo, &scope);
    let project = tl_project::LocalProject::default();
    let _ = project.design_sources(repo, &scope);
    let _ = project.stacks(repo, &scope);
}

#[test]
fn readers_keep_to_character_boundaries_whatever_the_text() {
    let work = std::env::temp_dir().join(format!("tl-multibyte-{}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    // Dense noise breaks every token, so sparse strides are what reach the readers' windows of 200 to 800 bytes.
    for (stride, phases) in [
        (7, vec![0, 3]),
        (61, vec![0, 20, 41]),
        (211, vec![0, 70, 140]),
        (797, vec![0, 400]),
    ] {
        for phase in phases {
            for fixture in [
                "ledger",
                "ledger-web",
                "shop",
                "pocket",
                "parcel",
                "api",
                "messy",
            ] {
                let repo = work.join(format!("{fixture}-{stride}-{phase}"));
                copy_with_noise(&fixtures().join(fixture), &repo, stride, phase);
                read_everything(&repo);
            }
        }
    }
    let _ = fs::remove_dir_all(&work);
}

#[test]
fn a_call_followed_by_korean_text_within_its_window_is_read() {
    let work = std::env::temp_dir().join(format!("tl-multibyte-call-{}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(work.join("src")).expect("folder");
    fs::write(
        work.join("package.json"),
        "{\"name\":\"web\",\"dependencies\":{\"react\":\"19\"}}",
    )
    .expect("package");
    // The member's use is followed by 199 ASCII bytes and then Korean, so a 200-byte window ends inside a character.
    for pad in 190..204 {
        let filler = "x".repeat(pad);
        let api = "export const api = {\n  refund: (id) => fetch(`/api/orders/${id}/refund`, { method: \"POST\" }),\n};\n";
        let screen = format!(
            "import {{ api }} from \"./api\";\n\nexport function Orders() {{\n  const go = () => api; // {filler}요청을 보내요 😀 e\u{301}\n  return <button onClick={{() => go().refund(1)}}>환불</button>;\n}}\n"
        );
        fs::write(work.join("src/api.js"), api).expect("api");
        fs::write(work.join("src/Orders.jsx"), screen).expect("screen");
        read_everything(&work);
    }
    let _ = fs::remove_dir_all(&work);
}
