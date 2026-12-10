use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::RwLock;

/// Where a variable's value comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum EnvSource {
    /// A secret kept in the macOS keychain.
    Keychain,
    /// A value that isn't secret, kept in Threadline's app data.
    Plain,
    /// An `op://` reference read with the 1Password CLI when a command starts.
    OnePassword,
    /// A `doppler://project/config/NAME` reference read with the Doppler CLI when a command starts.
    Doppler,
    /// A line in one of the chosen `.env` files.
    File,
}

/// One variable set for commands Threadline runs in a repository. Keychain values are never stored here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvVar {
    pub name: String,
    pub source: EnvSource,
    /// The plain value or the `op://` or `doppler://` reference; empty for keychain secrets.
    #[serde(default)]
    pub value: String,
}

/// A repository's environment settings, kept in Threadline's app data on this Mac.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvSettings {
    #[serde(default)]
    pub vars: Vec<EnvVar>,
    /// `.env` files loaded for every feature that hasn't picked its own.
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub feature_files: BTreeMap<String, Vec<String>>,
    /// Names from `.env` files marked secret or not by hand, over the guess from the name.
    #[serde(default)]
    pub marked: BTreeMap<String, bool>,
    /// Names given to agent runs or kept from them by hand; by default only values that aren't secret go.
    #[serde(default)]
    pub agents: BTreeMap<String, bool>,
}

impl EnvSettings {
    pub fn files_for(&self, feature: Option<&str>) -> &[String] {
        feature.and_then(|f| self.feature_files.get(f)).unwrap_or(&self.files)
    }

    pub fn file_secret(&self, name: &str) -> bool {
        self.marked.get(name).copied().unwrap_or_else(|| looks_secret(name))
    }

    pub fn secret(&self, var: &EnvVar) -> bool {
        var.source != EnvSource::Plain
    }

    pub fn to_agents(&self, name: &str, secret: bool) -> bool {
        self.agents.get(name).copied().unwrap_or(!secret)
    }
}

/// `doppler://project/config/NAME` as its three parts.
pub fn doppler_ref(reference: &str) -> Option<(&str, &str, &str)> {
    let mut parts = reference.strip_prefix("doppler://")?.split('/');
    let (project, config, name) = (parts.next()?, parts.next()?, parts.next()?);
    (parts.next().is_none() && !project.is_empty() && !config.is_empty() && valid_name(name)).then_some((project, config, name))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ProviderStatus {
    Missing,
    SignedOut,
    Ready,
}

/// One variable as the screen may show it: secret values never leave the daemon.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EnvRow {
    pub name: String,
    pub source: EnvSource,
    /// The plain value or the 1Password or Doppler reference; None for secrets.
    pub shown: Option<String>,
    pub secret: bool,
    /// The `.env` file the value comes from.
    pub file: Option<String>,
    /// A variable set here replaces the same name from a file.
    pub replaced: bool,
    /// A keychain secret with nothing stored under it any more.
    pub missing: bool,
    /// Agent runs get this variable too.
    pub agents: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EnvFileView {
    pub name: String,
    pub vars: u32,
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RunEnvView {
    pub rows: Vec<EnvRow>,
    pub files: Vec<EnvFileView>,
    /// The feature picked its own files instead of the repository's.
    pub own_files: bool,
    pub one_password: ProviderStatus,
    pub doppler: ProviderStatus,
}

/// What a repository on an SSH host needs from this Mac before its commands can get their secrets:
/// keychain names, and 1Password or Doppler references.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EnvNeeds {
    pub keychain: Vec<String>,
    pub refs: Vec<String>,
}

impl EnvSettings {
    pub fn needs(&self) -> EnvNeeds {
        let mut needs = EnvNeeds::default();
        for v in &self.vars {
            match v.source {
                EnvSource::Keychain => needs.keychain.push(v.name.clone()),
                EnvSource::OnePassword | EnvSource::Doppler => needs.refs.push(v.value.clone()),
                EnvSource::Plain | EnvSource::File => {}
            }
        }
        needs
    }
}

/// Reads `KEY=value` lines the way dotenv does: comments, `export`, and single or double quotes.
pub fn parse_dotenv(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line).trim_start();
        let Some((key, rest)) = line.split_once('=') else { continue };
        let key = key.trim();
        if !valid_name(key) {
            continue;
        }
        let rest = rest.trim_start();
        let value = match rest.chars().next() {
            Some(q @ ('"' | '\'')) => {
                let mut body = rest[1..].to_string();
                while !body.contains(q) {
                    match lines.next() {
                        Some(next) => {
                            body.push('\n');
                            body.push_str(next);
                        }
                        None => break,
                    }
                }
                let body = body.split(q).next().unwrap_or("").to_string();
                if q == '"' { body.replace("\\n", "\n") } else { body }
            }
            _ => rest.split(" #").next().unwrap_or("").trim().to_string(),
        };
        out.retain(|(k, _)| k != key);
        out.push((key.to_string(), value));
    }
    out
}

pub fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A guess from the variable's name; people can mark it either way.
pub fn looks_secret(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    const WORDS: &[&str] = &["KEY", "SECRET", "TOKEN", "PASSWORD", "PASSWD", "PWD", "DSN", "PRIVATE", "CREDENTIAL", "AUTH", "SESSION", "COOKIE", "SALT", "SIGNATURE", "CERT"];
    WORDS.iter().any(|w| n.contains(w)) || (n.ends_with("_URL") && ["DATABASE", "DB_", "REDIS", "MONGO", "POSTGRES", "MYSQL", "AMQP"].iter().any(|w| n.contains(w)))
}

/// Moves every keychain item Threadline owns to another prefix, so a test copy of the app never touches the real ones.
pub const KEYCHAIN_ENV: &str = "THREADLINE_KEYCHAIN";

/// `prefix` is the value of [`KEYCHAIN_ENV`]; blank means the real `dev.threadline` items.
pub fn keychain_service(prefix: Option<&str>, name: &str) -> String {
    let prefix = prefix.map(str::trim).filter(|p| !p.is_empty()).unwrap_or("dev.threadline");
    format!("{prefix}.{name}")
}

pub const HIDDEN: &str = "••••••••";
/// Shorter values would hide ordinary words and numbers everywhere.
const SHORTEST: usize = 4;
/// A terminal holds back a chunk's end only when this much of a secret might be starting there.
const HOLD_FROM: usize = 4;

/// Secret values seen by the daemon, masked out of everything it stores or shows.
#[derive(Default)]
pub struct Redactor {
    values: RwLock<Vec<String>>,
}

impl Redactor {
    pub fn add<I: IntoIterator<Item = String>>(&self, values: I) {
        let Ok(mut list) = self.values.write() else { return };
        let before = list.len();
        for value in values {
            let lines: Vec<String> = if value.contains('\n') { value.lines().map(str::trim).filter(|l| l.len() >= 8).map(str::to_string).collect() } else { Vec::new() };
            for v in std::iter::once(value.trim().to_string()).chain(lines) {
                if v.chars().count() >= SHORTEST && !list.contains(&v) {
                    list.push(v);
                }
            }
        }
        if list.len() != before {
            list.sort_by_key(|v| std::cmp::Reverse(v.len()));
        }
    }

    pub fn is_empty(&self) -> bool {
        self.values.read().map(|v| v.is_empty()).unwrap_or(true)
    }

    pub fn mask(&self, text: &str) -> String {
        let Ok(list) = self.values.read() else { return text.to_string() };
        let mut out = text.to_string();
        for v in list.iter() {
            if out.contains(v.as_str()) {
                out = out.replace(v.as_str(), HIDDEN);
            }
        }
        out
    }

    /// Masks in place with `*`, keeping the byte count, for streams whose positions are counted in bytes.
    pub fn mask_bytes(&self, bytes: &mut [u8]) {
        let Ok(list) = self.values.read() else { return };
        for v in list.iter() {
            let needle = v.as_bytes();
            let mut i = 0;
            while i + needle.len() <= bytes.len() {
                if &bytes[i..i + needle.len()] == needle {
                    bytes[i..i + needle.len()].fill(b'*');
                    i += needle.len();
                } else {
                    i += 1;
                }
            }
        }
    }

    /// How many bytes at the end of `bytes` could be the start of a secret, to keep until more arrives.
    pub fn hold(&self, bytes: &[u8]) -> usize {
        let Ok(list) = self.values.read() else { return 0 };
        let longest = list.iter().map(String::len).max().unwrap_or(0);
        (HOLD_FROM..longest.min(bytes.len() + 1))
            .rev()
            .find(|&n| list.iter().any(|v| v.len() > n && v.as_bytes().starts_with(&bytes[bytes.len() - n..])))
            .unwrap_or(0)
    }

    /// Masks every string inside a value that serializes to JSON, such as an event.
    pub fn mask_value<T: Serialize + serde::de::DeserializeOwned>(&self, value: T) -> T {
        if self.is_empty() {
            return value;
        }
        let Ok(mut json) = serde_json::to_value(&value) else { return value };
        let mut changed = false;
        self.walk(&mut json, &mut changed);
        if !changed {
            return value;
        }
        serde_json::from_value(json).unwrap_or(value)
    }

    fn walk(&self, json: &mut serde_json::Value, changed: &mut bool) {
        match json {
            serde_json::Value::String(s) => {
                let masked = self.mask(s);
                if masked != *s {
                    *s = masked;
                    *changed = true;
                }
            }
            serde_json::Value::Array(items) => items.iter_mut().for_each(|v| self.walk(v, changed)),
            serde_json::Value::Object(map) => map.values_mut().for_each(|v| self.walk(v, changed)),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keychain_items_move_with_the_prefix() {
        assert_eq!(keychain_service(None, "env"), "dev.threadline.env");
        assert_eq!(keychain_service(Some(""), "host.github"), "dev.threadline.host.github");
        assert_eq!(keychain_service(Some("  "), "linear"), "dev.threadline.linear");
        assert_eq!(keychain_service(Some("dev.threadline.e2e"), "env"), "dev.threadline.e2e.env");
    }

    #[test]
    fn reads_dotenv_lines() {
        let vars = parse_dotenv("# c\nexport A=1\nB = \"two words\" \nC='x # y'\nD=plain # note\nbad-key=1\nE=\"multi\nline\"\nA=3\n");
        assert_eq!(
            vars,
            vec![("B".into(), "two words".into()), ("C".into(), "x # y".into()), ("D".into(), "plain".into()), ("E".into(), "multi\nline".into()), ("A".into(), "3".into())]
        );
    }

    #[test]
    fn reads_doppler_references_and_agent_defaults() {
        assert_eq!(doppler_ref("doppler://shop/dev/STRIPE_KEY"), Some(("shop", "dev", "STRIPE_KEY")));
        assert!(doppler_ref("doppler://shop/STRIPE_KEY").is_none() && doppler_ref("op://a/b/c").is_none());
        let mut s = EnvSettings::default();
        assert!(s.to_agents("API_BASE_URL", false) && !s.to_agents("STRIPE_KEY", true));
        s.agents.insert("STRIPE_KEY".into(), true);
        assert!(s.to_agents("STRIPE_KEY", true));
    }

    #[test]
    fn lists_what_a_host_needs_from_this_mac() {
        let mut s = EnvSettings::default();
        for (name, source, value) in [("A", EnvSource::Plain, "1"), ("STRIPE_KEY", EnvSource::Keychain, ""), ("DB", EnvSource::OnePassword, "op://dev/db/url"), ("SENTRY", EnvSource::Doppler, "doppler://shop/dev/SENTRY")] {
            s.vars.push(EnvVar { name: name.into(), source, value: value.into() });
        }
        assert_eq!(s.needs(), EnvNeeds { keychain: vec!["STRIPE_KEY".into()], refs: vec!["op://dev/db/url".into(), "doppler://shop/dev/SENTRY".into()] });
    }

    #[test]
    fn guesses_secrets_from_names() {
        assert!(looks_secret("STRIPE_SECRET_KEY") && looks_secret("DATABASE_URL") && looks_secret("SENTRY_DSN"));
        assert!(!looks_secret("API_BASE_URL") && !looks_secret("PORT"));
        let mut s = EnvSettings::default();
        s.marked.insert("PORT".into(), true);
        assert!(s.file_secret("PORT"));
    }

    #[test]
    fn masks_secrets_in_text_bytes_and_events() {
        let r = Redactor::default();
        r.add(["sk_test_FAKE123".to_string(), "abc".to_string(), "-----BEGIN-----\nline-of-key-material\n-----END-----".to_string()]);
        assert_eq!(r.mask("key=sk_test_FAKE123 abc"), format!("key={HIDDEN} abc"));
        assert_eq!(r.mask("x line-of-key-material"), format!("x {HIDDEN}"));
        let mut bytes = b"[sk_test_FAKE123]".to_vec();
        r.mask_bytes(&mut bytes);
        assert_eq!(bytes, b"[***************]");
        assert_eq!(r.hold(b"echo sk_te"), 5);
        assert_eq!(r.hold(b"echo sk"), 0);
        let v: Vec<String> = r.mask_value(vec!["sk_test_FAKE123".to_string()]);
        assert_eq!(v, vec![HIDDEN.to_string()]);
    }
}
