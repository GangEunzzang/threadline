//! The account Threadline signs in to a repository's own web app with, so photos of its pages show the pages and not the sign-in form.
use serde::{Deserialize, Serialize};

/// The name the account is kept under with the repository's other secrets.
pub const SECRET_NAME: &str = "threadline-test-account";

#[derive(Clone, PartialEq, Eq)]
pub struct TestAccount {
    pub id: String,
    pub password: String,
}

/// What is stored: the account itself, or where in an `.env` file it is, so a changed password is picked up.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum KeptAccount {
    Typed { id: String, password: String },
    File(FileAccount),
}

impl KeptAccount {
    pub fn from_text(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }

    pub fn to_text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileAccount {
    pub file: String,
    pub id_name: String,
    pub password_name: String,
}

/// The account as the app shows it. The password never leaves the background service.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TestAccountView {
    /// The account in use.
    pub id: Option<String>,
    /// The `.env` file the account in use is read from.
    pub file: Option<String>,
    /// An account the repository's own `.env` files hold for its tests.
    pub found: Option<FoundAccount>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FoundAccount {
    pub file: String,
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TestAccountPick {
    /// The one found in the repository's `.env` files.
    Found,
    Typed { id: String, password: String },
}

/// A file people keep test values in, not production's or a template's.
pub fn may_hold(file: &str) -> bool {
    let f = file.to_ascii_lowercase();
    !["prod", "example", "sample", "template"].iter().any(|w| f.contains(w))
}

/// The names of the first test account among an `.env` file's variables: `E2E_LOGIN_ID` with `E2E_LOGIN_PASSWORD`, say.
pub fn find(vars: &[(String, String)]) -> Option<(String, String)> {
    let filled = |name: &str| vars.iter().any(|(n, v)| n == name && !v.trim().is_empty());
    vars.iter().filter(|(_, v)| !v.trim().is_empty()).find_map(|(name, _)| {
        let words: Vec<&str> = name.split('_').collect();
        let for_tests = words.iter().any(|w| ["E2E", "TEST", "PLAYWRIGHT", "CYPRESS"].contains(w));
        let service = words.iter().any(|w| ["DB", "DATABASE", "POSTGRES", "MYSQL", "MONGO", "REDIS", "SMTP"].contains(w));
        if !for_tests || service {
            return None;
        }
        let stem = ["_PASSWORD", "_PASSWD", "_PASS", "_PWD", "_PW"].iter().find_map(|end| name.strip_suffix(end))?;
        ["_ID", "_EMAIL", "_USERNAME", "_USER", "_USER_ID", "_LOGIN", "_LOGIN_ID", ""].iter().map(|end| format!("{stem}{end}")).find(|n| filled(n)).map(|id| (id, name.clone()))
    })
}

/// Whether a page is the sign-in page itself, whose picture is the form.
pub fn is_sign_in_page(path: &str) -> bool {
    let last = path.trim_end_matches('/').rsplit('/').next().unwrap_or_default().to_ascii_lowercase();
    ["login", "log-in", "signin", "sign-in"].contains(&last.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(names: &[&str]) -> Vec<(String, String)> {
        names.iter().map(|n| (n.to_string(), "x".to_string())).collect()
    }

    #[test]
    fn finds_the_account_a_repository_keeps_for_its_tests() {
        let pair = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
        assert_eq!(find(&vars(&["PORT", "E2E_LOGIN_ID", "E2E_LOGIN_PASSWORD", "E2E_ADMIN_ID", "E2E_ADMIN_PASSWORD"])), pair("E2E_LOGIN_ID", "E2E_LOGIN_PASSWORD"));
        assert_eq!(find(&vars(&["TEST_USER_PASSWORD", "TEST_USER_EMAIL"])), pair("TEST_USER_EMAIL", "TEST_USER_PASSWORD"));
        assert_eq!(find(&vars(&["CYPRESS_USER", "CYPRESS_PASSWORD"])), pair("CYPRESS_USER", "CYPRESS_PASSWORD"));
        assert_eq!(find(&vars(&["TEST_DB_USER", "TEST_DB_PASSWORD"])), None);
        assert_eq!(find(&vars(&["ADMIN_ID", "ADMIN_PASSWORD"])), None);
        assert_eq!(find(&vars(&["E2E_LOGIN_PASSWORD"])), None);
        assert_eq!(find(&[("E2E_ID".into(), String::new()), ("E2E_PASSWORD".into(), "x".into())]), None);
        assert!(may_hold(".env.e2e") && !may_hold(".env.production") && !may_hold(".env.example"));
    }

    #[test]
    fn knows_a_sign_in_page_by_its_address() {
        assert!(is_sign_in_page("/m/login") && is_sign_in_page("/sign-in/"));
        assert!(!is_sign_in_page("/") && !is_sign_in_page("/login/history"));
    }
}
