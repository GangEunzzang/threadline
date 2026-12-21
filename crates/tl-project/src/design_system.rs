use tl_core::t;
use crate::{design_sources_at, scan_files, walk_files};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use tl_core::ports::{DesignSystems, PortError, PortResult, Records};
use tl_core::{ComponentInfo, DesignSystemView, OffSystem, PresetInfo, ScanScope, SystemSource, Token, TokenKind, TokenValue};

const DIR: &str = "threadline/design-system";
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

    fn home(&self, repo: &Path) -> std::path::PathBuf {
        self.records.path(repo, DIR)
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

pub fn parse_tokens(css: &str) -> Vec<(String, String)> {
    css.lines()
        .filter_map(|l| {
            let l = l.trim();
            let rest = l.strip_prefix("--")?;
            let (name, value) = rest.split_once(':')?;
            let value = value.trim().trim_end_matches(';').trim();
            (!value.is_empty()).then(|| (format!("--{}", name.trim()), value.to_string()))
        })
        .collect()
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

fn read_managed(home: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(home.join("tokens.json")).ok()?).ok()
}

#[cfg(test)]
pub fn scan(repo: &Path, scope: &ScanScope) -> DesignSystemView {
    scan_at(repo, scope, &repo.join(DIR))
}

/// `home` is where the repository's own design system is kept, in it or on this Mac.
fn scan_at(repo: &Path, scope: &ScanScope, home: &Path) -> DesignSystemView {
    let managed = read_managed(home);
    let sources = design_sources_at(repo, scope, &home.join("tokens.css"));
    let managed_css = format!("{DIR}/tokens.css");
    let token_files: Vec<String> = if managed.is_some() { vec![managed_css.clone()] } else { sources.tokens.clone() };

    let files = scan_files(repo, scope, 7);
    let sources_text: Vec<(String, String)> = files
        .iter()
        .filter(|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| SOURCE_EXT.contains(&e)))
        .filter(|p| fs::metadata(p).is_ok_and(|m| m.len() <= MAX_BYTES))
        .take(MAX_FILES)
        .filter_map(|p| Some((p.strip_prefix(repo).ok()?.to_string_lossy().into_owned(), fs::read_to_string(p).ok()?)))
        .collect();

    let mut tokens: Vec<Token> = Vec::new();
    for file in &token_files {
        let path = if *file == managed_css { home.join("tokens.css") } else { repo.join(file) };
        let Ok(css) = fs::read_to_string(path) else { continue };
        for (name, value) in parse_tokens(&css) {
            if tokens.iter().any(|t| t.name == name) {
                continue;
            }
            let needle = format!("var({name})");
            let uses = sources_text.iter().map(|(_, text)| count(text, &needle)).sum();
            tokens.push(Token { kind: kind_of(&name, &value), name, value, uses, file: file.clone() });
        }
    }

    let components_dir = sources.components.clone();
    let mut components: Vec<ComponentInfo> = Vec::new();
    if let Some(dir) = &components_dir {
        let mut found = Vec::new();
        walk_files(&repo.join(dir), 3, &mut found);
        for p in found {
            let ext_ok = p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["tsx", "jsx", "vue", "svelte"].contains(&e));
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
        if token_files.contains(file) || file.starts_with("threadline/") {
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

    let (name, base) = match &managed {
        Some(m) => (
            m.get("name").and_then(Value::as_str).unwrap_or("My design system").to_string(),
            m.get("base").and_then(Value::as_str).and_then(|id| presets().into_iter().find(|p| p.id == id)),
        ),
        None => (t!("Found in this repository", "이 저장소에서 찾았어요"), None),
    };
    DesignSystemView {
        source: SystemSource { managed: managed.is_some(), name, base },
        files: token_files,
        components_dir,
        tokens,
        components,
        off_system,
    }
}

fn write_managed(dir: &Path, name: &str, base: Option<&PresetInfo>, tokens: &[TokenValue]) -> PortResult<()> {
    fs::create_dir_all(dir).map_err(err)?;
    let map: BTreeMap<&str, &str> = tokens.iter().map(|t| (t.name.as_str(), t.value.as_str())).collect();
    let json = json!({ "name": name, "base": base.map(|b| b.id.clone()), "tokens": map });
    fs::write(dir.join("tokens.json"), format!("{}\n", serde_json::to_string_pretty(&json).map_err(err)?)).map_err(err)?;
    let mut css = format!("/* {name} — generated by Threadline from tokens.json. Edit tokens there or in the app. */\n:root {{\n");
    for t in tokens {
        css.push_str(&format!("  {}: {};\n", t.name, t.value));
    }
    css.push_str("}\n");
    fs::write(dir.join("tokens.css"), css).map_err(err)?;
    if let Some(b) = base {
        let notice = format!(
            "{name} starts from token values published by {org} in {pname} ({url}), licensed under {lic}.\n\
             Only token values (colors, type, sizes) were copied. {pname} is a trademark of {org}; this design system is not affiliated with or endorsed by {org}.\n",
            org = b.org,
            pname = b.name,
            url = b.url,
            lic = b.license
        );
        fs::write(dir.join("NOTICE"), notice).map_err(err)?;
    }
    Ok(())
}

fn valid(t: &TokenValue) -> bool {
    t.name.starts_with("--")
        && t.name[2..].chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && !t.value.is_empty()
        && !t.value.contains([';', '{', '}', '\n'])
}

impl DesignSystems for LocalDesignSystems {
    fn read(&self, repo: &Path, scope: &ScanScope) -> DesignSystemView {
        scan_at(repo, scope, &self.home(repo))
    }

    fn presets(&self) -> Vec<PresetInfo> {
        presets()
    }

    fn fork(&self, repo: &Path, preset: &str, name: &str) -> PortResult<()> {
        let p = presets().into_iter().find(|p| p.id == preset).ok_or_else(|| err(format!("Unknown preset: {preset}")))?;
        let name = if name.trim().is_empty() { p.name.clone() } else { name.trim().to_string() };
        write_managed(&self.home(repo), &name, Some(&p), &p.tokens)
    }

    fn save(&self, repo: &Path, tokens: &[TokenValue]) -> PortResult<()> {
        if let Some(bad) = tokens.iter().find(|t| !valid(t)) {
            return Err(err(format!("{} isn't a valid token. Names start with -- and values can't contain ; {{ }}.", bad.name)));
        }
        let managed = read_managed(&self.home(repo));
        let name = managed.as_ref().and_then(|m| m.get("name")).and_then(Value::as_str).unwrap_or("My design system").to_string();
        let base = managed.as_ref().and_then(|m| m.get("base")).and_then(Value::as_str).and_then(|id| presets().into_iter().find(|p| p.id == id));
        write_managed(&self.home(repo), &name, base.as_ref(), tokens)
    }

    fn import(&self, repo: &Path, file: &Path) -> PortResult<()> {
        let text = fs::read_to_string(file).map_err(err)?;
        let tokens: Vec<TokenValue> = if file.extension().is_some_and(|e| e == "json") {
            let v: Value = serde_json::from_str(&text).map_err(|e| err(t!("That JSON file couldn't be read: {e}", "그 JSON 파일을 읽지 못했어요: {e}")))?;
            let mut out = Vec::new();
            flatten(&v, String::new(), &mut out);
            out
        } else {
            parse_tokens(&text).into_iter().map(|(name, value)| TokenValue { name, value }).collect()
        };
        if tokens.is_empty() {
            return Err(err(t!("No tokens found. Use a CSS file with --custom-properties or a design tokens JSON file.", "토큰을 찾지 못했어요. --custom-properties가 있는 CSS 파일이나 디자인 토큰 JSON 파일을 써 주세요.")));
        }
        let name = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Imported".into());
        write_managed(&self.home(repo), &name, None, &tokens)
    }
}

/// Reads W3C design-token JSON ({"color": {"brand": {"$value": "#..."}}}) and plain nested JSON.
fn flatten(v: &Value, prefix: String, out: &mut Vec<TokenValue>) {
    match v {
        Value::Object(map) => {
            if let Some(value) = map.get("$value").or_else(|| map.get("value")).filter(|x| !x.is_object()) {
                let value = value.as_str().map(str::to_string).unwrap_or_else(|| value.to_string());
                out.push(TokenValue { name: format!("--{}", prefix.trim_start_matches('-')), value });
                return;
            }
            for (k, child) in map {
                if k.starts_with('$') {
                    continue;
                }
                let key: String = k.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c.to_ascii_lowercase() } else { '-' }).collect();
                flatten(child, format!("{prefix}-{key}"), out);
            }
        }
        Value::String(s) if !prefix.is_empty() => out.push(TokenValue { name: format!("--{}", prefix.trim_start_matches('-')), value: s.clone() }),
        Value::Number(n) if !prefix.is_empty() => out.push(TokenValue { name: format!("--{}", prefix.trim_start_matches('-')), value: n.to_string() }),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(fs::read_to_string(repo.join(DIR).join("NOTICE")).expect("notice").contains("IBM"));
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

    #[test]
    fn finds_hex_values_but_not_ids_or_entities() {
        assert_eq!(hex_values("color: #fff; background:#AABBCC"), vec!["#FFF", "#AABBCC"]);
        assert!(hex_values("href=\"#section-1\" &#123; issue #1234").is_empty());
    }
}
