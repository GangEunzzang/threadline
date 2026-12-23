use tl_core::t;
use crate::{design_sources_at, scan_files, walk_files};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tl_core::design_system::{export_tokens, group_of, import_tokens, set_slug, ImportedSet};
use tl_core::ports::{DesignSystems, PortError, PortResult, Records};
use tl_core::{ComponentInfo, DesignSetsView, DesignSystemView, OffSystem, PresetInfo, ScanScope, SetFrom, SetInfo, SetKind, SetMap, SystemSource, ThemeValues, Token, TokenKind, TokenValue};

/// Where a repository's one design system was kept before it could have several.
const LEGACY: &str = "threadline/design-system";
pub(crate) const SETS: &str = "threadline/design-sets";
const SOURCE_EXT: &[&str] = &["css", "scss", "tsx", "jsx", "ts", "js", "vue", "svelte", "html"];
const MAX_FILES: usize = 3000;
const MAX_BYTES: u64 = 512 * 1024;

pub struct LocalDesignSystems {
    records: Arc<dyn Records>,
}

impl LocalDesignSystems {
    pub fn new(records: Arc<dyn Records>) -> Self {
        Self { records }
    }
}

impl Default for LocalDesignSystems {
    fn default() -> Self {
        Self::new(tl_core::ports::in_repo())
    }
}

fn err(e: impl std::fmt::Display) -> PortError {
    PortError::new(e.to_string())
}

fn preset(id: &str, name: &str, org: &str, license: &str, url: &str, tokens: &[(&str, &str)]) -> PresetInfo {
    PresetInfo {
        id: id.into(),
        name: name.into(),
        org: org.into(),
        license: license.into(),
        url: url.into(),
        tokens: tokens.iter().map(|(n, v)| TokenValue { name: (*n).into(), value: (*v).into() }).collect(),
    }
}

/// Token values only, taken from each system's published open-source tokens; no logos, icons or components.
pub fn presets() -> Vec<PresetInfo> {
    vec![
        preset("material", "Material 3", "Google", "Apache-2.0", "https://github.com/material-foundation/material-tokens", &[
            ("--color-brand", "#6750A4"), ("--color-brand-hover", "#5B4497"), ("--color-on-brand", "#FFFFFF"), ("--color-text", "#1C1B1F"),
            ("--color-text-muted", "#49454F"), ("--color-border", "#79747E"), ("--color-surface", "#FFFBFE"), ("--color-surface-alt", "#F3EDF7"),
            ("--color-danger", "#B3261E"), ("--color-success", "#386A20"), ("--color-warning", "#7D5700"),
            ("--font-sans", "Roboto, system-ui, sans-serif"), ("--text-body", "14px"), ("--text-title", "22px"), ("--radius", "12px"), ("--radius-control", "20px"), ("--space", "8px"),
        ]),
        preset("carbon", "Carbon", "IBM", "Apache-2.0", "https://github.com/carbon-design-system/carbon", &[
            ("--color-brand", "#0F62FE"), ("--color-brand-hover", "#0353E9"), ("--color-on-brand", "#FFFFFF"), ("--color-text", "#161616"),
            ("--color-text-muted", "#525252"), ("--color-border", "#C6C6C6"), ("--color-surface", "#FFFFFF"), ("--color-surface-alt", "#F4F4F4"),
            ("--color-danger", "#DA1E28"), ("--color-success", "#24A148"), ("--color-warning", "#F1C21B"),
            ("--font-sans", "'IBM Plex Sans', system-ui, sans-serif"), ("--text-body", "14px"), ("--text-title", "20px"), ("--radius", "0px"), ("--radius-control", "0px"), ("--space", "8px"),
        ]),
        preset("primer", "Primer", "GitHub", "MIT", "https://github.com/primer/primitives", &[
            ("--color-brand", "#1F883D"), ("--color-brand-hover", "#1C8139"), ("--color-on-brand", "#FFFFFF"), ("--color-text", "#1F2328"),
            ("--color-text-muted", "#59636E"), ("--color-border", "#D1D9E0"), ("--color-surface", "#FFFFFF"), ("--color-surface-alt", "#F6F8FA"),
            ("--color-danger", "#D1242F"), ("--color-success", "#1A7F37"), ("--color-warning", "#9A6700"),
            ("--font-sans", "-apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif"), ("--text-body", "14px"), ("--text-title", "20px"), ("--radius", "6px"), ("--radius-control", "6px"), ("--space", "8px"),
        ]),
        preset("fluent", "Fluent 2", "Microsoft", "MIT", "https://github.com/microsoft/fluentui", &[
            ("--color-brand", "#0F6CBD"), ("--color-brand-hover", "#115EA3"), ("--color-on-brand", "#FFFFFF"), ("--color-text", "#242424"),
            ("--color-text-muted", "#616161"), ("--color-border", "#D1D1D1"), ("--color-surface", "#FFFFFF"), ("--color-surface-alt", "#FAFAFA"),
            ("--color-danger", "#C50F1F"), ("--color-success", "#107C10"), ("--color-warning", "#BC4B09"),
            ("--font-sans", "'Segoe UI', system-ui, sans-serif"), ("--text-body", "14px"), ("--text-title", "20px"), ("--radius", "4px"), ("--radius-control", "4px"), ("--space", "8px"),
        ]),
        preset("ant", "Ant Design", "Ant Group", "MIT", "https://github.com/ant-design/ant-design", &[
            ("--color-brand", "#1677FF"), ("--color-brand-hover", "#4096FF"), ("--color-on-brand", "#FFFFFF"), ("--color-text", "#1F1F1F"),
            ("--color-text-muted", "#595959"), ("--color-border", "#D9D9D9"), ("--color-surface", "#FFFFFF"), ("--color-surface-alt", "#F5F5F5"),
            ("--color-danger", "#FF4D4F"), ("--color-success", "#52C41A"), ("--color-warning", "#FAAD14"),
            ("--font-sans", "-apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif"), ("--text-body", "14px"), ("--text-title", "20px"), ("--radius", "8px"), ("--radius-control", "6px"), ("--space", "8px"),
        ]),
    ]
}

pub fn kind_of(name: &str, value: &str) -> TokenKind {
    let v = value.trim().to_lowercase();
    if v.starts_with('#') || v.starts_with("rgb") || v.starts_with("hsl") || v.starts_with("oklch") {
        TokenKind::Color
    } else if name.contains("font") && !name.contains("size") && !v.ends_with("px") && !v.ends_with("rem") {
        TokenKind::Font
    } else if ["px", "rem", "em", "%"].iter().any(|u| v.ends_with(u)) || v.parse::<f64>().is_ok() {
        TokenKind::Size
    } else {
        TokenKind::Other
    }
}

/// Every custom property in a stylesheet, with the theme its block is for: `None` for the set's own values, `dark` under a dark selector or media query.
pub fn parse_token_blocks(css: &str) -> Vec<(Option<String>, String, String)> {
    let mut out = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    let mut buf = String::new();
    let mut parens = 0usize;
    let mut chars = css.chars().peekable();
    let flush = |buf: &mut String, stack: &[String], out: &mut Vec<(Option<String>, String, String)>| {
        let text = std::mem::take(buf);
        let Some((name, value)) = text.trim().strip_prefix("--").and_then(|rest| rest.split_once(':')) else { return };
        let value = value.trim().trim_end_matches("!important").trim();
        if !value.is_empty() && !name.trim().is_empty() {
            out.push((theme_of(stack), format!("--{}", name.trim()), value.to_string()));
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut last = ' ';
                for d in chars.by_ref() {
                    if last == '*' && d == '/' {
                        break;
                    }
                    last = d;
                }
            }
            '(' => {
                parens += 1;
                buf.push(c);
            }
            ')' => {
                parens = parens.saturating_sub(1);
                buf.push(c);
            }
            '{' if parens == 0 => stack.push(std::mem::take(&mut buf).trim().to_lowercase()),
            '}' if parens == 0 => {
                flush(&mut buf, &stack, &mut out);
                stack.pop();
            }
            ';' if parens == 0 => flush(&mut buf, &stack, &mut out),
            _ => buf.push(c),
        }
    }
    out
}

fn theme_of(stack: &[String]) -> Option<String> {
    for sel in stack.iter().rev() {
        for marker in ["data-theme=", "data-mode=", "data-color-scheme=", ".theme-"] {
            if let Some(at) = sel.find(marker) {
                let name: String = sel[at + marker.len()..].trim_start_matches(['"', '\'']).chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
                if !name.is_empty() && name != "light" && name != "default" {
                    return Some(name);
                }
                if !name.is_empty() {
                    return None;
                }
            }
        }
        if sel.contains("prefers-color-scheme: dark") || sel.contains("prefers-color-scheme:dark") || sel.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w == "dark") {
            return Some("dark".into());
        }
    }
    None
}

fn hex_rgb(hex: &str) -> Option<(i32, i32, i32)> {
    let h = hex.trim().trim_start_matches('#');
    let full: String = match h.len() {
        3 => h.chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => h[..6].to_string(),
        _ => return None,
    };
    let n = u32::from_str_radix(&full, 16).ok()?;
    Some(((n >> 16) as i32 & 255, (n >> 8) as i32 & 255, n as i32 & 255))
}

fn hex_values(line: &str) -> Vec<String> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let start = i + 1;
            let mut j = start;
            while j < bytes.len() && bytes[j].is_ascii_hexdigit() {
                j += 1;
            }
            let len = j - start;
            let boundary = j == bytes.len() || !(bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_');
            let before_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'&');
            if (len == 3 || len == 6 || len == 8) && boundary && before_ok {
                out.push(line[i..j].to_uppercase());
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    out
}

const NOT_UI_DIRS: &[&str] = &[
    "docs", "doc", "documentation", "apidoc", "apidocs", "api-docs", "openapi", "swagger", "redoc", "javadoc", "htmlcov", "storybook-static", "_build", "_site", "out", "generated", "__generated__",
    "third_party", "third-party", "bower_components", "vendors",
];
const NOT_UI_NAMES: &[&str] = &[".min.", ".bundle.", ".chunk.", ".generated."];
const NOT_UI_PREFIXES: &[&str] = &["swagger", "redoc", "openapi"];
const GENERATED_MARKS: &[&str] = &["@generated", "auto-generated", "autogenerated", "do not edit", "name=\"generator\"", "swagger-ui", "<redoc", "redoc.standalone"];
const MINIFIED_LINE: usize = 2000;

/// Documentation, generated pages and bundled or minified output hold colours nobody designed with.
fn not_ui_code(file: &str, text: &str) -> bool {
    let lower = file.to_ascii_lowercase();
    let mut parts: Vec<&str> = lower.split('/').collect();
    let name = parts.pop().unwrap_or_default();
    if parts.iter().any(|p| NOT_UI_DIRS.contains(p)) || NOT_UI_NAMES.iter().any(|n| name.contains(n)) || NOT_UI_PREFIXES.iter().any(|n| name.starts_with(n)) {
        return true;
    }
    let head: String = text.chars().take(2048).collect::<String>().to_ascii_lowercase();
    GENERATED_MARKS.iter().any(|m| head.contains(m)) || text.lines().any(|l| l.len() > MINIFIED_LINE)
}

fn nearest_color(value: &str, tokens: &[Token]) -> Option<String> {
    let (r, g, b) = hex_rgb(value)?;
    tokens
        .iter()
        .filter(|t| t.kind == TokenKind::Color)
        .filter_map(|t| hex_rgb(&t.value).map(|(tr, tg, tb)| ((tr - r).pow(2) + (tg - g).pow(2) + (tb - b).pow(2), t.name.clone())))
        .min_by_key(|(d, _)| *d)
        .map(|(_, n)| n)
}

fn count(haystack: &str, needle: &str) -> u32 {
    haystack.matches(needle).count() as u32
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Entry {
    id: String,
    name: String,
    #[serde(default)]
    kind: SetKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    app: Option<String>,
    /// Notes of a set read from code; a managed set keeps its own beside its tokens.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    notes: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Index {
    v: u32,
    default: String,
    sets: Vec<Entry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    maps: Vec<SetMap>,
}

/// A repository's sets and where each managed one is kept. `saved` is false for a repository from before sets: its one system is read where it always was, and nothing moves until a set changes.
struct Sets {
    index: Index,
    saved: bool,
    home: PathBuf,
    legacy: PathBuf,
}

impl Sets {
    fn entry(&self, id: &str) -> Option<&Entry> {
        self.index.sets.iter().find(|e| e.id == id)
    }

    fn dir(&self, id: &str) -> PathBuf {
        if self.saved { self.home.join(id) } else { self.legacy.clone() }
    }

    /// The path an agent or a person is shown for a set's token file.
    fn shown(&self, id: &str) -> String {
        if self.saved { format!("{SETS}/{id}/tokens.css") } else { format!("{LEGACY}/tokens.css") }
    }

    fn fresh_id(&self, name: &str) -> String {
        let base = set_slug(name);
        let mut id = base.clone();
        let mut n = 2;
        while self.entry(&id).is_some() || self.home.join(&id).exists() {
            id = format!("{base}-{n}");
            n += 1;
        }
        id
    }
}

fn repo_name(repo: &Path) -> String {
    repo.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Design system".into())
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Managed {
    #[serde(default)]
    name: String,
    #[serde(default)]
    base: Option<String>,
    #[serde(default)]
    tokens: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    themes: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    notes: String,
}

fn read_managed(dir: &Path) -> Option<Managed> {
    serde_json::from_str(&fs::read_to_string(dir.join("tokens.json")).ok()?).ok()
}

fn base_of(m: &Managed) -> Option<PresetInfo> {
    m.base.as_deref().and_then(|id| presets().into_iter().find(|p| p.id == id))
}

fn valid(t: &TokenValue) -> bool {
    t.name.starts_with("--")
        && t.name.len() > 2
        && t.name[2..].chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && !t.value.is_empty()
        && !t.value.contains([';', '{', '}', '\n'])
}

fn check(tokens: &[TokenValue]) -> PortResult<()> {
    match tokens.iter().find(|t| !valid(t)) {
        Some(bad) => Err(err(format!("{} isn't a valid token. Names start with -- and values can't contain ; {{ }}.", bad.name))),
        None => Ok(()),
    }
}

fn theme_name(name: &str) -> PortResult<String> {
    if !name.chars().any(|c| c.is_ascii_alphanumeric()) {
        return Err(err(t!("Give the theme a name in letters or digits.", "테마 이름을 글자나 숫자로 적어 주세요.")));
    }
    Ok(set_slug(name))
}

struct ManagedSet<'a> {
    name: &'a str,
    base: Option<&'a PresetInfo>,
    tokens: &'a [TokenValue],
    themes: &'a [ThemeValues],
    notes: &'a str,
}

fn write_managed(dir: &Path, set: &ManagedSet) -> PortResult<()> {
    fs::create_dir_all(dir).map_err(err)?;
    let pairs = |list: &[TokenValue]| list.iter().map(|t| (t.name.clone(), t.value.clone())).collect::<BTreeMap<_, _>>();
    let managed = Managed {
        name: set.name.to_string(),
        base: set.base.map(|b| b.id.clone()),
        tokens: pairs(set.tokens),
        themes: set.themes.iter().filter(|t| !t.tokens.is_empty()).map(|t| (t.name.clone(), pairs(&t.tokens))).collect(),
        notes: set.notes.to_string(),
    };
    fs::write(dir.join("tokens.json"), format!("{}\n", serde_json::to_string_pretty(&managed).map_err(err)?)).map_err(err)?;
    let mut css = format!("/* {} — generated by Threadline from tokens.json. Edit tokens there or in the app. */\n:root {{\n", set.name);
    for t in set.tokens {
        css.push_str(&format!("  {}: {};\n", t.name, t.value));
    }
    css.push_str("}\n");
    for theme in set.themes.iter().filter(|t| !t.tokens.is_empty()) {
        css.push_str(&format!("\n[data-theme=\"{}\"] {{\n", theme.name));
        for t in &theme.tokens {
            css.push_str(&format!("  {}: {};\n", t.name, t.value));
        }
        css.push_str("}\n");
    }
    fs::write(dir.join("tokens.css"), css).map_err(err)?;
    if let Some(b) = set.base {
        let notice = format!(
            "{name} starts from token values published by {org} in {pname} ({url}), licensed under {lic}.\n\
             Only token values (colors, type, sizes) were copied. {pname} is a trademark of {org}; this design system is not affiliated with or endorsed by {org}.\n",
            name = set.name,
            org = b.org,
            pname = b.name,
            url = b.url,
            lic = b.license
        );
        fs::write(dir.join("NOTICE"), notice).map_err(err)?;
    }
    Ok(())
}

/// A set's tokens as its files say: its own values in order, and the values that differ per theme.
fn read_css(text: &str) -> (Vec<(String, String)>, Vec<ThemeValues>) {
    let mut own: Vec<(String, String)> = Vec::new();
    let mut themes: Vec<ThemeValues> = Vec::new();
    for (theme, name, value) in parse_token_blocks(text) {
        match theme {
            None if !own.iter().any(|(n, _)| *n == name) => own.push((name, value)),
            None => {}
            Some(theme) => {
                let at = themes.iter().position(|t| t.name == theme).unwrap_or_else(|| {
                    themes.push(ThemeValues { name: theme, tokens: Vec::new() });
                    themes.len() - 1
                });
                if !themes[at].tokens.iter().any(|t| t.name == name) {
                    themes[at].tokens.push(TokenValue { name, value });
                }
            }
        }
    }
    (own, themes)
}

fn in_record(path: &str) -> bool {
    path.starts_with(&format!("{SETS}/")) || path.starts_with(&format!("{LEGACY}/"))
}

/// Token files a set learned from code reads: the app folder's own, never another set's.
fn code_files(repo: &Path, scope: &ScanScope) -> Vec<String> {
    design_sources_at(repo, scope, Path::new("")).tokens.into_iter().filter(|t| !in_record(t)).collect()
}

/// Folders one or two levels down that hold an app of their own.
fn app_folders(repo: &Path) -> Vec<String> {
    let is_app = |dir: &Path| ["package.json", "pubspec.yaml", "app.json"].iter().any(|f| dir.join(f).is_file());
    let folders = |dir: &Path| -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .filter(|p| p.file_name().is_some_and(|n| {
                let n = n.to_string_lossy();
                !n.starts_with('.') && !["node_modules", "target", "dist", "build", "threadline", "vendor", "coverage", "docs"].contains(&n.as_ref())
            }))
            .collect();
        out.sort();
        out
    };
    let mut out = Vec::new();
    for top in folders(repo) {
        if is_app(&top) {
            out.push(top.clone());
        }
        out.extend(folders(&top).into_iter().filter(|p| is_app(p)));
    }
    out.into_iter().filter_map(|p| p.strip_prefix(repo).ok().map(|r| r.to_string_lossy().into_owned())).take(16).collect()
}

impl LocalDesignSystems {
    fn sets_of(&self, repo: &Path, scope: &ScanScope) -> Sets {
        let home = self.records.path(repo, SETS);
        let legacy = self.records.path(repo, LEGACY);
        let saved: Option<Index> = fs::read_to_string(home.join("index.json")).ok().and_then(|t| serde_json::from_str(&t).ok());
        if let Some(mut index) = saved.filter(|i| !i.sets.is_empty()) {
            if !index.sets.iter().any(|e| e.id == index.default) {
                index.default = index.sets[0].id.clone();
            }
            return Sets { index, saved: true, home, legacy };
        }
        let name = repo_name(repo);
        let kind = if read_managed(&legacy).is_some() { SetKind::Managed } else { SetKind::Code };
        let entry = Entry { id: set_slug(&name), name, kind, app: scope.app.clone().filter(|_| kind == SetKind::Code), notes: String::new() };
        Sets { index: Index { v: 1, default: entry.id.clone(), sets: vec![entry], maps: Vec::new() }, saved: false, home, legacy }
    }

    /// Makes the sets real on disk the first time one changes: the system from before sets moves into its own folder, whole.
    fn persist(&self, repo: &Path, scope: &ScanScope) -> PortResult<Sets> {
        let mut sets = self.sets_of(repo, scope);
        if sets.saved {
            return Ok(sets);
        }
        fs::create_dir_all(&sets.home).map_err(err)?;
        let first = sets.index.sets[0].clone();
        if first.kind == SetKind::Managed && sets.legacy.is_dir() {
            let to = sets.home.join(&first.id);
            if fs::rename(&sets.legacy, &to).is_err() {
                fs::create_dir_all(&to).map_err(err)?;
                for file in fs::read_dir(&sets.legacy).map_err(err)?.flatten() {
                    fs::copy(file.path(), to.join(file.file_name())).map_err(err)?;
                }
                fs::remove_dir_all(&sets.legacy).map_err(err)?;
            }
        }
        sets.saved = true;
        self.write_index(&sets)?;
        Ok(sets)
    }

    fn write_index(&self, sets: &Sets) -> PortResult<()> {
        fs::create_dir_all(&sets.home).map_err(err)?;
        let text = serde_json::to_string_pretty(&sets.index).map_err(err)?;
        fs::write(sets.home.join("index.json"), format!("{text}\n")).map_err(err)
    }

    fn info(&self, repo: &Path, scope: &ScanScope, sets: &Sets, e: &Entry) -> SetInfo {
        let (tokens, themes, base) = match e.kind {
            SetKind::Managed => {
                let dir = sets.dir(&e.id);
                let (own, themes) = read_css(&fs::read_to_string(dir.join("tokens.css")).unwrap_or_default());
                (own, themes, read_managed(&dir).as_ref().and_then(base_of).map(|b| b.name))
            }
            SetKind::Code => {
                let inner = ScanScope { app: e.app.clone().or_else(|| scope.app.clone()), ..scope.clone() };
                let text: String = code_files(repo, &inner).iter().filter_map(|f| fs::read_to_string(repo.join(f)).ok()).collect::<Vec<_>>().join("\n");
                let (own, themes) = read_css(&text);
                (own, themes, None)
            }
        };
        SetInfo {
            id: e.id.clone(),
            name: e.name.clone(),
            kind: e.kind,
            app: e.app.clone(),
            base,
            tokens: tokens.len() as u32,
            themes: themes.into_iter().map(|t| t.name).collect(),
            colors: tokens.iter().filter(|(n, v)| kind_of(n, v) == TokenKind::Color).take(6).map(|(_, v)| v.clone()).collect(),
        }
    }

    fn scan(&self, repo: &Path, scope: &ScanScope, sets: &Sets, e: &Entry) -> DesignSystemView {
        let inner = ScanScope { app: e.app.clone().or_else(|| scope.app.clone()), ..scope.clone() };
        let dir = sets.dir(&e.id);
        let managed = if e.kind == SetKind::Managed { read_managed(&dir) } else { None };
        let sources = design_sources_at(repo, &inner, Path::new(""));
        let shown = sets.shown(&e.id);
        let token_files: Vec<String> = if e.kind == SetKind::Managed { vec![shown.clone()] } else { sources.tokens.iter().filter(|t| !in_record(t)).cloned().collect() };

        let files = scan_files(repo, &inner, 7);
        let sources_text: Vec<(String, String)> = files
            .iter()
            .filter(|p| p.extension().and_then(|x| x.to_str()).is_some_and(|x| SOURCE_EXT.contains(&x)))
            .filter(|p| fs::metadata(p).is_ok_and(|m| m.len() <= MAX_BYTES))
            .take(MAX_FILES)
            .filter_map(|p| Some((p.strip_prefix(repo).ok()?.to_string_lossy().into_owned(), fs::read_to_string(p).ok()?)))
            .collect();

        let mut tokens: Vec<Token> = Vec::new();
        let mut themes: Vec<ThemeValues> = Vec::new();
        for file in &token_files {
            let path = if *file == shown && e.kind == SetKind::Managed { dir.join("tokens.css") } else { repo.join(file) };
            let Ok(css) = fs::read_to_string(path) else { continue };
            let (own, more) = read_css(&css);
            for (name, value) in own {
                if tokens.iter().any(|t| t.name == name) {
                    continue;
                }
                let needle = format!("var({name})");
                let uses = sources_text.iter().map(|(_, text)| count(text, &needle)).sum();
                tokens.push(Token { kind: kind_of(&name, &value), group: group_of(&name, &value), name, value, uses, file: file.clone() });
            }
            for theme in more {
                match themes.iter_mut().find(|t| t.name == theme.name) {
                    Some(have) => have.tokens.extend(theme.tokens.into_iter().filter(|t| !have.tokens.iter().any(|h| h.name == t.name)).collect::<Vec<_>>()),
                    None => themes.push(theme),
                }
            }
        }

        let components_dir = sources.components.clone();
        let mut components: Vec<ComponentInfo> = Vec::new();
        if let Some(d) = &components_dir {
            let mut found = Vec::new();
            walk_files(&repo.join(d), 3, &mut found);
            for p in found {
                let ext_ok = p.extension().and_then(|x| x.to_str()).is_some_and(|x| ["tsx", "jsx", "vue", "svelte"].contains(&x));
                let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().into_owned()) else { continue };
                if !ext_ok || !stem.chars().next().is_some_and(|c| c.is_ascii_uppercase()) || stem.contains('.') {
                    continue;
                }
                let needle = format!("<{stem}");
                let uses = sources_text.iter().map(|(_, text)| count(text, &needle)).sum();
                let file = p.strip_prefix(repo).map(|r| r.to_string_lossy().into_owned()).unwrap_or_default();
                components.push(ComponentInfo { name: stem, file, uses });
            }
        }
        components.sort_by(|a, b| b.uses.cmp(&a.uses).then(a.name.cmp(&b.name)));
        components.truncate(40);

        let mut off_system = Vec::new();
        'files: for (file, text) in &sources_text {
            // Another set's token file is not a value outside this one.
            if token_files.contains(file) || sources.tokens.contains(file) || file.starts_with("threadline/") || not_ui_code(file, text) {
                continue;
            }
            for (n, line) in text.lines().enumerate() {
                for value in hex_values(line) {
                    if tokens.iter().any(|t| t.value.eq_ignore_ascii_case(&value)) && line.contains("var(") {
                        continue;
                    }
                    off_system.push(OffSystem { nearest: nearest_color(&value, &tokens), value, file: file.clone(), line: n as u32 + 1 });
                    if off_system.len() >= 50 {
                        break 'files;
                    }
                }
            }
        }

        DesignSystemView {
            id: e.id.clone(),
            source: SystemSource { managed: managed.is_some(), name: e.name.clone(), base: managed.as_ref().and_then(base_of) },
            themes,
            notes: managed.as_ref().map_or_else(|| e.notes.clone(), |m| m.notes.clone()),
            files: token_files,
            components_dir,
            tokens,
            components,
            off_system,
        }
    }

    /// A managed set as it is on disk, to change one part of and write back.
    fn load(&self, sets: &Sets, e: &Entry) -> PortResult<(Managed, Vec<TokenValue>, Vec<ThemeValues>)> {
        if e.kind != SetKind::Managed {
            return Err(err(t!(
                "{} follows the code, so it changes when the code does. Duplicate it to get a set you can edit here.",
                "{} 세트는 코드를 따라가서, 코드가 바뀌면 같이 바뀌어요. 여기서 고치려면 복제해 주세요.",
                e.name
            )));
        }
        let dir = sets.dir(&e.id);
        let managed = read_managed(&dir).unwrap_or_default();
        let (own, themes) = read_css(&fs::read_to_string(dir.join("tokens.css")).unwrap_or_default());
        Ok((managed, own.into_iter().map(|(name, value)| TokenValue { name, value }).collect(), themes))
    }

    fn found(sets: &Sets, id: &str) -> PortResult<Entry> {
        sets.entry(id).cloned().ok_or_else(|| err(t!("That design set was not found.", "그 디자인 세트를 찾지 못했어요.")))
    }

    fn add(&self, repo: &Path, scope: &ScanScope, name: &str, kind: SetKind, app: Option<String>, managed: Option<(Option<PresetInfo>, ImportedSet)>) -> PortResult<String> {
        let mut sets = self.persist(repo, scope)?;
        let name = name.trim();
        if name.is_empty() {
            return Err(err(t!("Give the set a name.", "세트 이름을 적어 주세요.")));
        }
        if sets.index.sets.iter().any(|e| e.name.eq_ignore_ascii_case(name)) {
            return Err(err(t!("There is already a set called {name}.", "{name} 세트가 이미 있어요.")));
        }
        let id = sets.fresh_id(name);
        if let Some((base, set)) = &managed {
            check(&set.tokens)?;
            write_managed(&sets.home.join(&id), &ManagedSet { name, base: base.as_ref(), tokens: &set.tokens, themes: &set.themes, notes: &set.notes })?;
        }
        // A repository whose only set has no tokens yet starts using the first real one.
        let empty = sets.index.sets.len() == 1 && self.info(repo, scope, &sets, &sets.index.sets[0]).tokens == 0 && sets.index.sets[0].kind == SetKind::Code;
        sets.index.sets.push(Entry { id: id.clone(), name: name.to_string(), kind, app, notes: String::new() });
        if empty {
            sets.index.sets.remove(0);
            sets.index.default = id.clone();
        }
        self.write_index(&sets)?;
        Ok(id)
    }

    fn read_file(file: &Path) -> PortResult<ImportedSet> {
        let text = fs::read_to_string(file).map_err(err)?;
        let set = if file.extension().is_some_and(|x| x == "json") {
            let v: Value = serde_json::from_str(&text).map_err(|e| err(t!("That JSON file couldn't be read: {e}", "그 JSON 파일을 읽지 못했어요: {e}")))?;
            import_tokens(&v)
        } else {
            let (own, themes) = read_css(&text);
            ImportedSet { name: None, tokens: own.into_iter().map(|(name, value)| TokenValue { name, value }).collect(), themes, notes: String::new() }
        };
        if set.tokens.is_empty() {
            return Err(err(t!("No tokens found. Use a CSS file with --custom-properties or a design tokens JSON file.", "토큰을 찾지 못했어요. --custom-properties가 있는 CSS 파일이나 디자인 토큰 JSON 파일을 써 주세요.")));
        }
        Ok(set)
    }
}

/// The token file of the repository's default set when Threadline keeps it, for everything that lists design sources.
pub(crate) fn default_tokens_css(records: &dyn Records, repo: &Path) -> PathBuf {
    let home = records.path(repo, SETS);
    let index: Option<Index> = fs::read_to_string(home.join("index.json")).ok().and_then(|t| serde_json::from_str(&t).ok());
    match index.and_then(|i| i.sets.iter().find(|e| e.id == i.default).or(i.sets.first()).cloned()) {
        Some(e) => home.join(e.id).join("tokens.css"),
        None => records.path(repo, LEGACY).join("tokens.css"),
    }
}

impl DesignSystems for LocalDesignSystems {
    fn read(&self, repo: &Path, scope: &ScanScope) -> DesignSystemView {
        let sets = self.sets_of(repo, scope);
        let entry = sets.entry(&sets.index.default).cloned().unwrap_or_default();
        self.scan(repo, scope, &sets, &entry)
    }

    fn presets(&self) -> Vec<PresetInfo> {
        presets()
    }

    fn sets(&self, repo: &Path, scope: &ScanScope) -> DesignSetsView {
        let sets = self.sets_of(repo, scope);
        DesignSetsView {
            default: sets.index.default.clone(),
            sets: sets.index.sets.iter().map(|e| self.info(repo, scope, &sets, e)).collect(),
            maps: sets.index.maps.clone(),
            apps: app_folders(repo),
            for_feature: None,
        }
    }

    fn read_set(&self, repo: &Path, scope: &ScanScope, set: &str) -> Option<DesignSystemView> {
        let sets = self.sets_of(repo, scope);
        sets.entry(set).map(|e| self.scan(repo, scope, &sets, e))
    }

    fn token_files(&self, repo: &Path, scope: &ScanScope, set: &str) -> Vec<String> {
        let sets = self.sets_of(repo, scope);
        let Some(e) = sets.entry(set) else { return Vec::new() };
        match e.kind {
            SetKind::Managed => {
                let file = sets.dir(&e.id).join("tokens.css");
                vec![file.strip_prefix(repo).map_or_else(|_| file.to_string_lossy().into_owned(), |r| r.to_string_lossy().into_owned())]
            }
            SetKind::Code => code_files(repo, &ScanScope { app: e.app.clone().or_else(|| scope.app.clone()), ..scope.clone() }),
        }
    }

    fn create(&self, repo: &Path, scope: &ScanScope, name: &str, from: &SetFrom) -> PortResult<String> {
        match from {
            SetFrom::Blank => self.add(repo, scope, name, SetKind::Managed, None, Some((None, ImportedSet::default()))),
            SetFrom::Code { app } => {
                let app = app.as_deref().map(|a| a.trim().trim_matches('/').to_string()).filter(|a| !a.is_empty());
                if let Some(a) = &app
                    && (a.contains("..") || !repo.join(a).is_dir())
                {
                    return Err(err(t!("There is no folder {a} in this repository.", "이 저장소에 {a} 폴더가 없어요.")));
                }
                let inner = ScanScope { app: app.clone().or_else(|| scope.app.clone()), ..scope.clone() };
                if code_files(repo, &inner).is_empty() {
                    let place = app.clone().unwrap_or_else(|| repo_name(repo));
                    return Err(err(t!(
                        "No design tokens found in {place}. Tokens are CSS custom properties, three or more in one file.",
                        "{place}에서 디자인 토큰을 찾지 못했어요. 토큰은 한 파일에 3개 이상 있는 CSS 사용자 속성이에요."
                    )));
                }
                self.add(repo, scope, name, SetKind::Code, app, None)
            }
            SetFrom::Preset { preset } => {
                let p = presets().into_iter().find(|p| p.id == *preset).ok_or_else(|| err(format!("Unknown preset: {preset}")))?;
                let name = if name.trim().is_empty() { p.name.clone() } else { name.to_string() };
                let set = ImportedSet { tokens: p.tokens.clone(), ..ImportedSet::default() };
                self.add(repo, scope, &name, SetKind::Managed, None, Some((Some(p), set)))
            }
            SetFrom::Copy { set } => {
                let sets = self.sets_of(repo, scope);
                let e = Self::found(&sets, set)?;
                let view = self.scan(repo, scope, &sets, &e);
                let copy = ImportedSet { name: None, tokens: view.tokens.iter().map(|t| TokenValue { name: t.name.clone(), value: t.value.clone() }).collect(), themes: view.themes.clone(), notes: view.notes.clone() };
                self.add(repo, scope, name, SetKind::Managed, e.app.clone(), Some((view.source.base, copy)))
            }
            SetFrom::File { file } => {
                let path = Path::new(file);
                let set = Self::read_file(path)?;
                let fallback = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Imported".into());
                let name = if name.trim().is_empty() { set.name.clone().unwrap_or(fallback) } else { name.to_string() };
                self.add(repo, scope, &name, SetKind::Managed, None, Some((None, set)))
            }
        }
    }

    fn rename(&self, repo: &Path, scope: &ScanScope, set: &str, name: &str) -> PortResult<()> {
        let mut sets = self.persist(repo, scope)?;
        let e = Self::found(&sets, set)?;
        let name = name.trim();
        if name.is_empty() {
            return Err(err(t!("Give the set a name.", "세트 이름을 적어 주세요.")));
        }
        if sets.index.sets.iter().any(|x| x.id != e.id && x.name.eq_ignore_ascii_case(name)) {
            return Err(err(t!("There is already a set called {name}.", "{name} 세트가 이미 있어요.")));
        }
        if e.kind == SetKind::Managed {
            let (managed, tokens, themes) = self.load(&sets, &e)?;
            write_managed(&sets.dir(&e.id), &ManagedSet { name, base: base_of(&managed).as_ref(), tokens: &tokens, themes: &themes, notes: &managed.notes })?;
        }
        if let Some(x) = sets.index.sets.iter_mut().find(|x| x.id == e.id) {
            x.name = name.to_string();
        }
        self.write_index(&sets)
    }

    fn delete(&self, repo: &Path, scope: &ScanScope, set: &str) -> PortResult<()> {
        let mut sets = self.persist(repo, scope)?;
        let e = Self::found(&sets, set)?;
        if sets.index.sets.len() == 1 {
            return Err(err(t!("This is the repository's only design set. Add another before you delete it.", "저장소에 하나뿐인 디자인 세트예요. 지우기 전에 다른 세트를 추가해 주세요.")));
        }
        if e.kind == SetKind::Managed {
            let _ = fs::remove_dir_all(sets.dir(&e.id));
        }
        sets.index.sets.retain(|x| x.id != e.id);
        sets.index.maps.retain(|m| m.from != e.id && m.to != e.id);
        if sets.index.default == e.id {
            sets.index.default = sets.index.sets[0].id.clone();
        }
        self.write_index(&sets)
    }

    fn set_default(&self, repo: &Path, scope: &ScanScope, set: &str) -> PortResult<()> {
        let mut sets = self.persist(repo, scope)?;
        sets.index.default = Self::found(&sets, set)?.id;
        self.write_index(&sets)
    }

    fn set_app(&self, repo: &Path, scope: &ScanScope, set: &str, app: Option<&str>) -> PortResult<()> {
        let mut sets = self.persist(repo, scope)?;
        let e = Self::found(&sets, set)?;
        let app = app.map(|a| a.trim().trim_matches('/').to_string()).filter(|a| !a.is_empty());
        if let Some(a) = &app
            && (a.contains("..") || !repo.join(a).is_dir())
        {
            return Err(err(t!("There is no folder {a} in this repository.", "이 저장소에 {a} 폴더가 없어요.")));
        }
        if let Some(x) = sets.index.sets.iter_mut().find(|x| x.id == e.id) {
            x.app = app;
        }
        self.write_index(&sets)
    }

    fn set_notes(&self, repo: &Path, scope: &ScanScope, set: &str, notes: &str) -> PortResult<()> {
        let mut sets = self.persist(repo, scope)?;
        let e = Self::found(&sets, set)?;
        if e.kind == SetKind::Managed {
            let (managed, tokens, themes) = self.load(&sets, &e)?;
            return write_managed(&sets.dir(&e.id), &ManagedSet { name: &e.name, base: base_of(&managed).as_ref(), tokens: &tokens, themes: &themes, notes: notes.trim() });
        }
        if let Some(x) = sets.index.sets.iter_mut().find(|x| x.id == e.id) {
            x.notes = notes.trim().to_string();
        }
        self.write_index(&sets)
    }

    fn save_set(&self, repo: &Path, scope: &ScanScope, set: &str, theme: Option<&str>, tokens: &[TokenValue]) -> PortResult<()> {
        check(tokens)?;
        let sets = self.persist(repo, scope)?;
        let e = Self::found(&sets, set)?;
        let (managed, own, mut themes) = self.load(&sets, &e)?;
        let base = base_of(&managed);
        let own = match theme {
            None => tokens.to_vec(),
            Some(theme) => {
                let name = theme_name(theme)?;
                themes.retain(|t| t.name != name);
                // A theme holds only what differs, and only for tokens the set has.
                let differs: Vec<TokenValue> = tokens.iter().filter(|t| own.iter().any(|o| o.name == t.name && o.value != t.value)).cloned().collect();
                if !differs.is_empty() {
                    themes.push(ThemeValues { name, tokens: differs });
                }
                own
            }
        };
        for theme in &mut themes {
            theme.tokens.retain(|t| own.iter().any(|o| o.name == t.name));
        }
        write_managed(&sets.dir(&e.id), &ManagedSet { name: &e.name, base: base.as_ref(), tokens: &own, themes: &themes, notes: &managed.notes })
    }

    fn export(&self, repo: &Path, scope: &ScanScope, set: &str, file: &Path) -> PortResult<()> {
        let sets = self.sets_of(repo, scope);
        let e = Self::found(&sets, set)?;
        let view = self.scan(repo, scope, &sets, &e);
        let text = serde_json::to_string_pretty(&export_tokens(&view)).map_err(err)?;
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir).map_err(err)?;
        }
        fs::write(file, format!("{text}\n")).map_err(err)
    }

    fn map_token(&self, repo: &Path, scope: &ScanScope, from: &str, to: &str, token: &str, target: Option<&str>) -> PortResult<()> {
        let mut sets = self.persist(repo, scope)?;
        Self::found(&sets, to)?;
        let at = sets.index.maps.iter().position(|m| m.from == from && m.to == to).unwrap_or_else(|| {
            sets.index.maps.push(SetMap { from: from.to_string(), to: to.to_string(), pairs: BTreeMap::new() });
            sets.index.maps.len() - 1
        });
        match target {
            Some(t) => sets.index.maps[at].pairs.insert(token.to_string(), t.to_string()),
            None => sets.index.maps[at].pairs.remove(token),
        };
        sets.index.maps.retain(|m| !m.pairs.is_empty());
        self.write_index(&sets)
    }

    /// Makes a set from an open-source system and designs with it from now on.
    fn fork(&self, repo: &Path, preset: &str, name: &str) -> PortResult<()> {
        let scope = ScanScope::default();
        let id = self.create(repo, &scope, name, &SetFrom::Preset { preset: preset.to_string() })?;
        self.set_default(repo, &scope, &id)
    }

    fn save(&self, repo: &Path, tokens: &[TokenValue]) -> PortResult<()> {
        let scope = ScanScope::default();
        let default = self.sets_of(repo, &scope).index.default;
        self.save_set(repo, &scope, &default, None, tokens)
    }

    fn import(&self, repo: &Path, file: &Path) -> PortResult<()> {
        let scope = ScanScope::default();
        let id = self.create(repo, &scope, "", &SetFrom::File { file: file.to_string_lossy().into_owned() })?;
        self.set_default(repo, &scope, &id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(repo: &Path, scope: &ScanScope) -> DesignSystemView {
        LocalDesignSystems::default().read(repo, scope)
    }

    fn dir(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("tl-ds-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        for (f, body) in files {
            let p = d.join(f);
            fs::create_dir_all(p.parent().expect("parent")).expect("dir");
            fs::write(p, body).expect("write");
        }
        d
    }

    #[test]
    fn scans_tokens_components_and_off_system_values() {
        let repo = dir(
            "scan",
            &[
                ("src/styles/tokens.css", ":root {\n  --ink: #17181C;\n  --brand: #3A50CF;\n  --radius: 8px;\n}\n"),
                ("src/components/Button.tsx", "export function Button() { return <button style={{ color: 'var(--brand)' }} /> }"),
                ("src/App.tsx", "import { Button } from './components/Button';\nconst x = <Button />;\nconst y = { color: '#222222' };\n"),
            ],
        );
        let view = scan(&repo, &ScanScope::default());
        assert_eq!(view.tokens.len(), 3);
        let brand = view.tokens.iter().find(|t| t.name == "--brand").expect("brand");
        assert_eq!((brand.kind, brand.uses), (TokenKind::Color, 1));
        assert_eq!(view.tokens.iter().find(|t| t.name == "--radius").map(|t| t.kind), Some(TokenKind::Size));
        assert_eq!(view.components[0].name, "Button");
        assert_eq!(view.components[0].uses, 1);
        assert_eq!(view.off_system.len(), 1);
        assert_eq!(view.off_system[0].value, "#222222");
        assert_eq!(view.off_system[0].line, 3);
        assert_eq!(view.off_system[0].nearest.as_deref(), Some("--ink"));
    }

    #[test]
    fn docs_and_generated_files_are_not_off_system() {
        let long = format!("<script>var a='{}';var c='#ABCDEF'</script>\n", "x".repeat(2100));
        let repo = dir(
            "scan-not-ui",
            &[
                ("app/styles/tokens.css", ":root {\n  --ink: #17181C;\n  --line: #EEEEEE;\n  --brand: #3A50CF;\n}\n"),
                ("app/templates/receipt.html", "<p style=\"color: #222222\">Thanks</p>\n"),
                ("docs/openapi/index.html", "<style>body { color: #4C6EF5; background: #FFF; }</style>\n"),
                ("app/static/swagger-ui.css", ".a { color: #3B5BDB; }\n"),
                ("app/static/app.min.js", "var c='#E03131';\n"),
                ("app/static/report.html", "<meta name=\"generator\" content=\"reporter\">\n<i style=\"color:#111111\"></i>\n"),
                ("app/static/inline.html", long.as_str()),
                ("third_party/widget/widget.css", ".w { color: #0A7D55; }\n"),
            ],
        );
        let view = scan(&repo, &ScanScope::default());
        assert_eq!(view.off_system.iter().map(|o| (o.file.as_str(), o.value.as_str())).collect::<Vec<_>>(), vec![("app/templates/receipt.html", "#222222")]);
    }

    #[test]
    fn ignored_paths_leave_the_off_system_list() {
        let repo = dir(
            "scan-scope",
            &[
                ("mobile/theme.css", ":root {\n  --ink: #17181C;\n  --line: #EEEEEE;\n  --brand: #3A50CF;\n}\n"),
                ("mobile/src/App.tsx", "const y = { color: '#222222' };\n"),
                ("frontend/src/App.vue", "<style>.a { color: #141418; }</style>\n"),
            ],
        );
        let whole = scan(&repo, &ScanScope::default());
        assert!(whole.off_system.iter().any(|o| o.file.starts_with("frontend/")));
        let scoped = scan(&repo, &ScanScope { app: None, ignore: vec!["frontend/**".into()], docs_ignore: Vec::new() });
        assert_eq!(scoped.off_system.iter().map(|o| o.file.as_str()).collect::<Vec<_>>(), vec!["mobile/src/App.tsx"]);
        let app = scan(&repo, &ScanScope { app: Some("mobile".into()), ignore: vec![], docs_ignore: Vec::new() });
        assert_eq!(app.off_system.len(), 1);
        assert_eq!(app.files, vec!["mobile/theme.css".to_string()]);
    }

    #[test]
    fn forks_a_preset_then_saves_edits() {
        let repo = dir("fork", &[("index.html", "")]);
        LocalDesignSystems::default().fork(&repo, "carbon", "Acme UI").expect("forks");
        let view = scan(&repo, &ScanScope::default());
        assert!(view.source.managed);
        assert_eq!(view.source.name, "Acme UI");
        assert_eq!(view.source.base.as_ref().map(|b| b.license.as_str()), Some("Apache-2.0"));
        assert!(fs::read_to_string(repo.join(SETS).join("acme-ui/NOTICE")).expect("notice").contains("IBM"));
        let mut tokens: Vec<TokenValue> = view.tokens.iter().map(|t| TokenValue { name: t.name.clone(), value: t.value.clone() }).collect();
        tokens[0].value = "#E8590C".into();
        LocalDesignSystems::default().save(&repo, &tokens).expect("saves");
        assert_eq!(scan(&repo, &ScanScope::default()).tokens[0].value, "#E8590C");
        assert!(LocalDesignSystems::default().save(&repo, &[TokenValue { name: "--x".into(), value: "red; }".into() }]).is_err());
    }

    #[test]
    fn imports_w3c_json_tokens() {
        let repo = dir("import", &[("tokens.json", r##"{"color":{"brand":{"$value":"#FF0000","$type":"color"}},"space":{"sm":{"$value":"4px"}}}"##)]);
        LocalDesignSystems::default().import(&repo, &repo.join("tokens.json")).expect("imports");
        let names: Vec<String> = scan(&repo, &ScanScope::default()).tokens.into_iter().map(|t| t.name).collect();
        assert_eq!(names, vec!["--color-brand".to_string(), "--space-sm".to_string()]);
    }

    /// A repository as Threadline left it before sets: one managed system in `threadline/design-system`.
    fn legacy(name: &str) -> std::path::PathBuf {
        let repo = dir(name, &[("index.html", ""), ("mobile/package.json", "{}"), ("mobile/theme.css", ":root { --ink: #101014; --paper: #FFFFFF; --tap: 44px; }\n@media (prefers-color-scheme: dark) { :root { --ink: #F5F5F7; --paper: #000000; } }\n")]);
        let home = repo.join(LEGACY);
        fs::create_dir_all(&home).expect("dir");
        fs::write(home.join("tokens.json"), r##"{"name":"Acme UI","base":"carbon","tokens":{"--color-brand":"#0F62FE","--radius":"0px"}}"##).expect("json");
        fs::write(home.join("tokens.css"), "/* Acme UI */\n:root {\n  --color-brand: #0F62FE;\n  --radius: 0px;\n}\n").expect("css");
        fs::write(home.join("NOTICE"), "Acme UI starts from token values published by IBM.\n").expect("notice");
        repo
    }

    #[test]
    fn a_system_from_before_sets_is_one_set_named_after_the_repository() {
        let repo = legacy("legacy-read");
        let systems = LocalDesignSystems::default();
        let scope = ScanScope::default();
        let name = repo.file_name().expect("name").to_string_lossy().into_owned();
        let sets = systems.sets(&repo, &scope);
        assert_eq!(sets.sets.len(), 1);
        assert_eq!((sets.sets[0].name.as_str(), sets.sets[0].kind, sets.sets[0].tokens), (name.as_str(), SetKind::Managed, 2));
        assert_eq!(sets.sets[0].base.as_deref(), Some("Carbon"));
        assert_eq!(sets.default, sets.sets[0].id);
        let view = systems.read(&repo, &scope);
        assert_eq!(view.files, vec![format!("{LEGACY}/tokens.css")], "it is read where it always was");
        assert!(view.source.managed && view.tokens.iter().any(|t| t.name == "--color-brand" && t.value == "#0F62FE"));
        assert!(!repo.join(SETS).exists(), "looking writes nothing");
        assert!(crate::design_sources(&repo, &scope).tokens.first().is_some_and(|t| t == &format!("{LEGACY}/tokens.css")));
    }

    #[test]
    fn the_first_change_moves_it_into_its_own_folder_with_nothing_lost() {
        let repo = legacy("legacy-move");
        let systems = LocalDesignSystems::default();
        let scope = ScanScope::default();
        let before: Vec<(String, String)> = ["tokens.json", "tokens.css", "NOTICE"].iter().map(|f| ((*f).to_string(), fs::read_to_string(repo.join(LEGACY).join(f)).expect("read"))).collect();
        let first = systems.sets(&repo, &scope).default;
        let mobile = systems.create(&repo, &scope, "Mobile", &SetFrom::Code { app: Some("mobile".into()) }).expect("learns from code");
        assert!(!repo.join(LEGACY).exists(), "the old folder is gone");
        for (file, text) in &before {
            assert_eq!(&fs::read_to_string(repo.join(SETS).join(&first).join(file)).expect("moved"), text, "{file} moved byte for byte");
        }
        let sets = systems.sets(&repo, &scope);
        assert_eq!(sets.default, first, "the set from before stays the default");
        assert_eq!(sets.sets.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec![first.as_str(), mobile.as_str()]);
        assert_eq!(systems.read(&repo, &scope).files, vec![format!("{SETS}/{first}/tokens.css")]);
        assert!(crate::design_sources(&repo, &scope).tokens.first().is_some_and(|t| t == &format!("{SETS}/{first}/tokens.css")));
        let learned = systems.read_set(&repo, &scope, &mobile).expect("mobile");
        assert_eq!(learned.files, vec!["mobile/theme.css".to_string()]);
        assert!(!learned.source.managed);
        assert_eq!(learned.tokens.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), vec!["--ink", "--paper", "--tap"]);
        assert_eq!(learned.themes.len(), 1);
        assert_eq!((learned.themes[0].name.as_str(), learned.themes[0].tokens.len()), ("dark", 2));
        assert!(systems.save_set(&repo, &scope, &mobile, None, &[]).is_err(), "a set that follows the code is not edited here");
    }

    #[test]
    fn sets_are_made_renamed_made_default_and_deleted() {
        let repo = legacy("sets-crud");
        let systems = LocalDesignSystems::default();
        let scope = ScanScope::default();
        let first = systems.sets(&repo, &scope).default;
        let brand = systems.create(&repo, &scope, "Brand · Dark", &SetFrom::Preset { preset: "primer".into() }).expect("forks");
        assert_eq!(brand, "brand-dark");
        assert!(systems.create(&repo, &scope, "brand · dark", &SetFrom::Blank).is_err(), "names are not reused");
        let copy = systems.create(&repo, &scope, "Brand copy", &SetFrom::Copy { set: brand.clone() }).expect("duplicates");
        let blank = systems.create(&repo, &scope, "Client", &SetFrom::Blank).expect("blank");
        assert_eq!(systems.read_set(&repo, &scope, &blank).expect("blank").tokens.len(), 0);
        let copied = systems.read_set(&repo, &scope, &copy).expect("copy");
        assert_eq!(copied.tokens.len(), systems.read_set(&repo, &scope, &brand).expect("brand").tokens.len());
        assert_eq!(copied.source.base.as_ref().map(|b| b.id.as_str()), Some("primer"), "a copy keeps where its values came from");
        assert!(repo.join(SETS).join(&copy).join("NOTICE").exists());

        systems.rename(&repo, &scope, &brand, "Brand").expect("renames");
        assert_eq!(systems.read_set(&repo, &scope, &brand).expect("brand").source.name, "Brand");
        assert!(fs::read_to_string(repo.join(SETS).join(&brand).join("tokens.css")).expect("css").starts_with("/* Brand —"));
        systems.set_default(&repo, &scope, &brand).expect("default");
        assert_eq!(systems.read(&repo, &scope).id, brand);
        systems.set_app(&repo, &scope, &brand, Some("mobile/")).expect("app");
        assert_eq!(systems.sets(&repo, &scope).sets.iter().find(|s| s.id == brand).and_then(|s| s.app.clone()).as_deref(), Some("mobile"));
        assert!(systems.set_app(&repo, &scope, &brand, Some("nope")).is_err());
        systems.set_notes(&repo, &scope, &brand, "Buttons are 40px tall.").expect("notes");
        assert_eq!(systems.read_set(&repo, &scope, &brand).expect("brand").notes, "Buttons are 40px tall.");

        systems.map_token(&repo, &scope, &first, &brand, "--radius", Some("--radius-control")).expect("maps");
        assert_eq!(systems.sets(&repo, &scope).maps[0].pairs.get("--radius").map(String::as_str), Some("--radius-control"));
        systems.delete(&repo, &scope, &brand).expect("deletes");
        let after = systems.sets(&repo, &scope);
        assert!(after.sets.iter().all(|s| s.id != brand) && after.maps.is_empty() && !repo.join(SETS).join(&brand).exists());
        assert_eq!(after.default, first, "deleting the default falls back to the first set");
        systems.delete(&repo, &scope, &copy).expect("deletes");
        systems.delete(&repo, &scope, &blank).expect("deletes");
        assert!(systems.delete(&repo, &scope, &first).is_err(), "the last set stays");
    }

    #[test]
    fn a_theme_keeps_only_what_differs_and_a_set_round_trips_through_a_file() {
        let repo = dir("sets-themes", &[("index.html", "")]);
        let systems = LocalDesignSystems::default();
        let scope = ScanScope::default();
        let web = systems.create(&repo, &scope, "Web", &SetFrom::Preset { preset: "primer".into() }).expect("forks");
        assert_eq!(systems.sets(&repo, &scope).default, web, "the first real set replaces the empty one");
        assert_eq!(systems.sets(&repo, &scope).sets.len(), 1);
        let own: Vec<TokenValue> = systems.read_set(&repo, &scope, &web).expect("web").tokens.iter().map(|t| TokenValue { name: t.name.clone(), value: t.value.clone() }).collect();
        let mut dark = own.clone();
        dark.iter_mut().find(|t| t.name == "--color-surface").expect("surface").value = "#0D1117".into();
        dark.push(TokenValue { name: "--not-in-set".into(), value: "#000000".into() });
        systems.save_set(&repo, &scope, &web, Some("Dark"), &dark).expect("saves a theme");
        let view = systems.read_set(&repo, &scope, &web).expect("web");
        assert_eq!(view.themes, vec![ThemeValues { name: "dark".into(), tokens: vec![TokenValue { name: "--color-surface".into(), value: "#0D1117".into() }] }]);
        assert!(fs::read_to_string(repo.join(SETS).join(&web).join("tokens.css")).expect("css").contains("[data-theme=\"dark\"] {\n  --color-surface: #0D1117;\n}"));
        assert_eq!(view.tokens.len(), own.len(), "a theme does not change the set's own values");

        let file = repo.join("out/web.tokens.json");
        systems.export(&repo, &scope, &web, &file).expect("exports");
        let again = systems.create(&repo, &scope, "", &SetFrom::File { file: file.to_string_lossy().into_owned() });
        assert!(again.is_err(), "the file names the set Web, which exists");
        let back = systems.create(&repo, &scope, "Web again", &SetFrom::File { file: file.to_string_lossy().into_owned() }).expect("imports");
        let imported = systems.read_set(&repo, &scope, &back).expect("imported");
        let pairs = |v: &DesignSystemView| {
            let mut out: Vec<(String, String)> = v.tokens.iter().map(|t| (t.name.clone(), t.value.clone())).collect();
            out.sort();
            out
        };
        assert_eq!(pairs(&imported), pairs(&view));
        assert_eq!(imported.themes, view.themes);
        systems.save_set(&repo, &scope, &web, Some("dark"), &own).expect("a theme with nothing different goes away");
        assert!(systems.read_set(&repo, &scope, &web).expect("web").themes.is_empty());
    }

    #[test]
    fn themes_are_read_from_the_selectors_code_uses() {
        let css = ":root{--a:#fff;--b:4px}\n[data-theme=\"dark\"]{--a:#000}\n.dark .x{--b:8px}\n@media (prefers-color-scheme: dark){:root{--a:#111}}\n[data-theme='light']{--a:#fefefe}\n.theme-contrast{--a:#00f}\n.card{--c: url(data:image/png;base64,AA==)}";
        let (own, themes) = read_css(css);
        assert_eq!(own, vec![("--a".to_string(), "#fff".to_string()), ("--b".to_string(), "4px".to_string()), ("--c".to_string(), "url(data:image/png;base64,AA==)".to_string())]);
        let dark = themes.iter().find(|t| t.name == "dark").expect("dark");
        assert_eq!(dark.tokens, vec![TokenValue { name: "--a".into(), value: "#000".into() }, TokenValue { name: "--b".into(), value: "8px".into() }]);
        assert_eq!(themes.iter().find(|t| t.name == "contrast").map(|t| t.tokens.len()), Some(1));
    }

    #[test]
    fn finds_hex_values_but_not_ids_or_entities() {
        assert_eq!(hex_values("color: #fff; background:#AABBCC"), vec!["#FFF", "#AABBCC"]);
        assert!(hex_values("href=\"#section-1\" &#123; issue #1234").is_empty());
    }
}
