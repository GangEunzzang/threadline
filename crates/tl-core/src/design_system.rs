use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TokenKind {
    Color,
    Size,
    Font,
    Other,
}

/// What a token is for, which is how a set is laid out and what a property's picker offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TokenGroup {
    Color,
    Type,
    Space,
    Radius,
    Shadow,
    Size,
    #[default]
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Token {
    pub name: String,
    pub value: String,
    pub kind: TokenKind,
    #[serde(default)]
    pub group: TokenGroup,
    pub uses: u32,
    pub file: String,
}

pub fn group_of(name: &str, value: &str) -> TokenGroup {
    let n = name.to_lowercase();
    let v = value.trim().to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    let colour = v.starts_with('#') || v.starts_with("rgb") || v.starts_with("hsl") || v.starts_with("oklch");
    if has(&["shadow", "elevation"]) {
        TokenGroup::Shadow
    } else if colour {
        TokenGroup::Color
    } else if has(&["radius", "round", "corner"]) {
        TokenGroup::Radius
    } else if has(&["font", "text", "type", "leading", "line-height", "tracking", "weight"]) {
        TokenGroup::Type
    } else if has(&["space", "spacing", "gap", "pad", "margin", "gutter", "inset"]) {
        TokenGroup::Space
    } else if ["px", "rem", "em", "%"].iter().any(|u| v.ends_with(u)) {
        TokenGroup::Size
    } else {
        TokenGroup::Other
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ComponentInfo {
    pub name: String,
    pub file: String,
    pub uses: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct OffSystem {
    pub value: String,
    pub file: String,
    pub line: u32,
    pub nearest: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PresetInfo {
    pub id: String,
    pub name: String,
    pub org: String,
    pub license: String,
    pub url: String,
    pub tokens: Vec<TokenValue>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TokenValue {
    pub name: String,
    pub value: String,
}

/// Where the tokens agents design with come from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SystemSource {
    pub managed: bool,
    pub name: String,
    pub base: Option<PresetInfo>,
}

/// A set's values for one theme, where they differ from its own.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ThemeValues {
    pub name: String,
    pub tokens: Vec<TokenValue>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum SetKind {
    /// Its tokens are kept in Threadline's record and edited in the app.
    #[default]
    Managed,
    /// Its tokens are read from the code of an app folder, as they are now.
    Code,
}

/// One of a repository's design systems, as the list shows it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SetInfo {
    pub id: String,
    pub name: String,
    pub kind: SetKind,
    /// The app folder it belongs to; features that work there use it.
    pub app: Option<String>,
    /// The open-source system it was forked from.
    pub base: Option<String>,
    pub tokens: u32,
    pub themes: Vec<String>,
    /// Its first few colours, for a glance.
    pub colors: Vec<String>,
}

/// Which token of `to` stands in for a variable a design drawn with `from` uses.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SetMap {
    pub from: String,
    pub to: String,
    pub pairs: std::collections::BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DesignSetsView {
    pub default: String,
    pub sets: Vec<SetInfo>,
    pub maps: Vec<SetMap>,
    /// Folders that hold an app of their own, to learn a set from.
    pub apps: Vec<String>,
    /// The set the asked-about feature designs with.
    pub for_feature: Option<String>,
}

/// A change to the repository's sets, with the set it was about.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SetChanged {
    pub id: String,
    pub sets: DesignSetsView,
}

/// What a new set starts from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "from", rename_all = "snake_case")]
pub enum SetFrom {
    Blank,
    Code { app: Option<String> },
    Preset { preset: String },
    Copy { set: String },
    File { file: String },
}

/// A name as a folder: lowercase letters, digits and dashes.
pub fn set_slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() { "set".into() } else { out }
}

/// The set a feature designs with unless someone picked one: the set whose app folder holds most of the feature's files, else the repository's default.
pub fn set_for_paths(sets: &[SetInfo], default: &str, paths: &[String]) -> String {
    let under = |app: &str, path: &str| path.strip_prefix(app.trim_end_matches('/')).is_some_and(|rest| rest.starts_with('/'));
    sets.iter()
        .filter_map(|s| s.app.as_deref().filter(|a| !a.is_empty()).map(|a| (paths.iter().filter(|p| under(a, p)).count(), a.len(), &s.id)))
        .filter(|(n, _, _)| *n > 0)
        .max_by_key(|(n, len, _)| (*n, *len))
        .map_or_else(|| default.to_string(), |(_, _, id)| id.clone())
}

fn w3c_type(group: TokenGroup, kind: TokenKind) -> Option<&'static str> {
    match (group, kind) {
        (TokenGroup::Shadow, _) => Some("shadow"),
        (_, TokenKind::Color) => Some("color"),
        (_, TokenKind::Font) => Some("fontFamily"),
        (_, TokenKind::Size) => Some("dimension"),
        _ => None,
    }
}

pub const EXTENSION: &str = "dev.threadline";

/// A set as a design-tokens file: one group per first word of a name (`--color-brand-hover` is `color` → `brand-hover`), with themes and notes under `$extensions`.
pub fn export_tokens(view: &DesignSystemView) -> serde_json::Value {
    use serde_json::{json, Map, Value};
    let mut root = Map::new();
    root.insert("$description".into(), json!(view.source.name));
    let whole: std::collections::HashSet<&str> = view.tokens.iter().map(|t| t.name.trim_start_matches('-')).filter(|n| !n.contains('-')).collect();
    for t in &view.tokens {
        let bare = t.name.trim_start_matches('-');
        let mut leaf = Map::new();
        leaf.insert("$value".into(), json!(t.value));
        if let Some(ty) = w3c_type(t.group, t.kind) {
            leaf.insert("$type".into(), json!(ty));
        }
        match bare.split_once('-') {
            Some((group, rest)) if !whole.contains(group) => {
                let entry = root.entry(group.to_string()).or_insert_with(|| Value::Object(Map::new()));
                if let Value::Object(g) = entry {
                    g.insert(rest.to_string(), Value::Object(leaf));
                }
            }
            _ => {
                root.insert(bare.to_string(), Value::Object(leaf));
            }
        }
    }
    let themes: Map<String, Value> = view.themes.iter().map(|th| (th.name.clone(), Value::Object(th.tokens.iter().map(|t| (t.name.clone(), json!(t.value))).collect()))).collect();
    root.insert("$extensions".into(), json!({ EXTENSION: { "name": view.source.name, "themes": themes, "notes": view.notes } }));
    Value::Object(root)
}

/// What a tokens file holds: W3C design tokens (`$value`), plain nested JSON, and Threadline's own themes and notes when it wrote the file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportedSet {
    pub name: Option<String>,
    pub tokens: Vec<TokenValue>,
    pub themes: Vec<ThemeValues>,
    pub notes: String,
}

pub fn import_tokens(v: &serde_json::Value) -> ImportedSet {
    use serde_json::Value;
    fn flatten(v: &Value, prefix: String, out: &mut Vec<TokenValue>) {
        let name = |p: &str| format!("--{}", p.trim_start_matches('-'));
        match v {
            Value::Object(map) => {
                if let Some(value) = map.get("$value").or_else(|| map.get("value")).filter(|x| !x.is_object()) {
                    let value = value.as_str().map(str::to_string).unwrap_or_else(|| value.to_string());
                    out.push(TokenValue { name: name(&prefix), value });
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
            Value::String(s) if !prefix.is_empty() => out.push(TokenValue { name: name(&prefix), value: s.clone() }),
            Value::Number(n) if !prefix.is_empty() => out.push(TokenValue { name: name(&prefix), value: n.to_string() }),
            _ => {}
        }
    }
    let mut tokens = Vec::new();
    flatten(v, String::new(), &mut tokens);
    let ours = v.get("$extensions").and_then(|e| e.get(EXTENSION));
    let themes = ours
        .and_then(|o| o.get("themes"))
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .map(|(name, values)| ThemeValues {
                    name: name.clone(),
                    tokens: values.as_object().into_iter().flatten().filter_map(|(k, x)| x.as_str().map(|x| TokenValue { name: k.clone(), value: x.to_string() })).collect(),
                })
                .collect()
        })
        .unwrap_or_default();
    ImportedSet {
        name: ours.and_then(|o| o.get("name")).or_else(|| v.get("$description")).and_then(Value::as_str).map(str::to_string),
        tokens,
        themes,
        notes: ours.and_then(|o| o.get("notes")).and_then(Value::as_str).unwrap_or_default().to_string(),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DesignSystemView {
    /// The set this is.
    #[serde(default)]
    pub id: String,
    pub source: SystemSource,
    #[serde(default)]
    pub themes: Vec<ThemeValues>,
    /// What to know about its components, in the words of whoever keeps it. Agents read it before they design.
    #[serde(default)]
    pub notes: String,
    pub files: Vec<String>,
    pub components_dir: Option<String>,
    pub tokens: Vec<Token>,
    pub components: Vec<ComponentInfo>,
    pub off_system: Vec<OffSystem>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(name: &str, value: &str, kind: TokenKind) -> Token {
        Token { name: name.into(), value: value.into(), kind, group: group_of(name, value), uses: 0, file: String::new() }
    }

    fn view() -> DesignSystemView {
        DesignSystemView {
            id: "web".into(),
            source: SystemSource { managed: true, name: "Web".into(), base: None },
            themes: vec![ThemeValues { name: "dark".into(), tokens: vec![TokenValue { name: "--color-surface".into(), value: "#111111".into() }] }],
            notes: "Buttons are 40px tall.".into(),
            files: Vec::new(),
            components_dir: None,
            tokens: vec![
                token("--color-brand", "#4f46e5", TokenKind::Color),
                token("--color-brand-hover", "#4338ca", TokenKind::Color),
                token("--color-surface", "#ffffff", TokenKind::Color),
                token("--radius", "12px", TokenKind::Size),
                token("--radius-control", "8px", TokenKind::Size),
                token("--font-sans", "Inter, sans-serif", TokenKind::Font),
                token("--shadow-pop", "0 8px 24px rgba(0,0,0,0.2)", TokenKind::Other),
            ],
            components: Vec::new(),
            off_system: Vec::new(),
        }
    }

    #[test]
    fn tokens_fall_into_the_groups_a_set_is_laid_out_in() {
        let group = |n: &str, v: &str| group_of(n, v);
        assert_eq!(group("--color-brand", "#fff"), TokenGroup::Color);
        assert_eq!(group("--ink", "rgb(0 0 0)"), TokenGroup::Color);
        assert_eq!(group("--shadow-pop", "0 8px 24px rgba(0,0,0,.2)"), TokenGroup::Shadow);
        assert_eq!(group("--radius-control", "8px"), TokenGroup::Radius);
        assert_eq!(group("--text-title", "22px"), TokenGroup::Type);
        assert_eq!(group("--font-sans", "Inter"), TokenGroup::Type);
        assert_eq!(group("--space-3", "12px"), TokenGroup::Space);
        assert_eq!(group("--control", "28px"), TokenGroup::Size);
        assert_eq!(group("--z-top", "10"), TokenGroup::Other);
    }

    #[test]
    fn a_set_exports_as_design_tokens_and_reads_back_the_same() {
        let json = export_tokens(&view());
        assert_eq!(json["color"]["brand"]["$value"], "#4f46e5");
        assert_eq!(json["color"]["brand"]["$type"], "color");
        assert_eq!(json["color"]["brand-hover"]["$value"], "#4338ca");
        assert_eq!(json["radius"]["$value"], "12px", "a one-word name is a token at the top");
        assert_eq!(json["radius-control"]["$type"], "dimension", "and its longer sibling stays whole beside it");
        assert_eq!(json["font"]["sans"]["$type"], "fontFamily");
        assert_eq!(json["shadow"]["pop"]["$type"], "shadow");
        let back = import_tokens(&json);
        let mut names: Vec<(String, String)> = back.tokens.iter().map(|t| (t.name.clone(), t.value.clone())).collect();
        let mut want: Vec<(String, String)> = view().tokens.iter().map(|t| (t.name.clone(), t.value.clone())).collect();
        names.sort();
        want.sort();
        assert_eq!(names, want);
        assert_eq!(back.name.as_deref(), Some("Web"));
        assert_eq!(back.themes, view().themes);
        assert_eq!(back.notes, "Buttons are 40px tall.");
    }

    #[test]
    fn a_tokens_file_from_elsewhere_is_read_without_our_extension() {
        let json: serde_json::Value = serde_json::from_str(r##"{"color":{"brand":{"$value":"#FF0000","$type":"color"}},"space":{"sm":{"$value":"4px"}},"size":{"Icon Large":24}}"##).expect("json");
        let got = import_tokens(&json);
        assert_eq!(got.tokens.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), vec!["--color-brand", "--size-icon-large", "--space-sm"]);
        assert!(got.name.is_none() && got.themes.is_empty());
    }

    #[test]
    fn a_feature_gets_the_set_of_the_app_folder_it_works_in() {
        let set = |id: &str, app: Option<&str>| SetInfo { id: id.into(), name: id.into(), app: app.map(str::to_string), ..SetInfo::default() };
        let sets = vec![set("web", Some("apps/web")), set("mobile", Some("apps/mobile")), set("brand", None), set("mobile-admin", Some("apps/mobile-admin"))];
        let paths = |list: &[&str]| list.iter().map(|p| (*p).to_string()).collect::<Vec<_>>();
        assert_eq!(set_for_paths(&sets, "brand", &paths(&["apps/mobile/src/a.tsx", "apps/mobile/src/b.tsx", "apps/web/x.tsx"])), "mobile");
        assert_eq!(set_for_paths(&sets, "brand", &paths(&["apps/mobile-admin/src/a.tsx"])), "mobile-admin", "a folder is not matched by a longer name that starts the same");
        assert_eq!(set_for_paths(&sets, "brand", &paths(&["docs/readme.md"])), "brand");
        assert_eq!(set_for_paths(&sets, "brand", &[]), "brand");
    }

    #[test]
    fn names_become_folder_names() {
        assert_eq!(set_slug("Brand · Dark"), "brand-dark");
        assert_eq!(set_slug("  Web 기본 "), "web");
        assert_eq!(set_slug("···"), "set");
    }
}
