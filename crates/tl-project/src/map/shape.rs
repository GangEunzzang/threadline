use super::routes::Found;
use std::collections::{BTreeMap, BTreeSet};
use tl_core::map::ScreenKind;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Seg {
    Static(String),
    Param { name: String, rest: bool },
}

/// `/t/:teamUrl/docs/[[...slug]]` → static t, param teamUrl, static docs, rest param slug. Groups and `.html` drop out.
pub(crate) fn segments(route: &str) -> Vec<Seg> {
    let route = route.strip_suffix(".html").unwrap_or(route);
    route
        .split('/')
        .filter(|p| !p.is_empty() && !(p.starts_with('(') && p.ends_with(')')))
        .map(|p| {
            if let Some(inner) = p.strip_prefix('[').and_then(|x| x.strip_suffix(']')) {
                let inner = inner.trim_start_matches('[').trim_end_matches(']');
                match inner.strip_prefix("...") {
                    Some(name) => Seg::Param { name: name.into(), rest: true },
                    None => Seg::Param { name: inner.into(), rest: false },
                }
            } else if let Some(name) = p.strip_prefix(':') {
                Seg::Param { name: name.trim_end_matches('?').into(), rest: false }
            } else if let Some(name) = p.strip_prefix('{').and_then(|x| x.strip_suffix('}')) {
                Seg::Param { name: name.into(), rest: false }
            } else if p == "*" || p == "$" {
                Seg::Param { name: "*".into(), rest: true }
            } else {
                Seg::Static(p.into())
            }
        })
        .collect()
}

fn is_param(s: &Seg) -> bool {
    matches!(s, Seg::Param { .. })
}

/// Leading parameters and short scope prefixes (`/t/:teamUrl`, `/[accountId]`) say whose page it is, not which page.
fn scope_len(segs: &[Seg]) -> usize {
    let mut i = 0;
    while i < segs.len() {
        match &segs[i] {
            Seg::Param { .. } if i + 1 < segs.len() => i += 1,
            Seg::Static(s) if s.len() <= 2 && segs.get(i + 1).is_some_and(is_param) && i + 2 < segs.len() => i += 2,
            _ => break,
        }
    }
    i
}

fn words(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = s.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if matches!(c, '-' | '_' | ' ' | '.') {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            continue;
        }
        let boundary = c.is_uppercase() && i > 0 && (chars[i - 1].is_lowercase() || chars.get(i + 1).is_some_and(|n| n.is_lowercase()) && chars[i - 1].is_uppercase());
        if boundary && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        cur.push(c);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// `payment-methods` → `Payment methods`, `emailAccount` → `Email account`; acronyms stay as written.
pub(crate) fn sentence(s: &str) -> String {
    let s = match s.to_lowercase().as_str() {
        "signin" => "sign in".to_string(),
        "signup" => "sign up".to_string(),
        "signout" => "sign out".to_string(),
        _ => s.to_string(),
    };
    let ws: Vec<String> = words(&s)
        .into_iter()
        .enumerate()
        .map(|(i, w)| {
            let acronym = w.len() > 1 && w.chars().all(|c| c.is_uppercase() || c.is_ascii_digit());
            if acronym {
                w
            } else if ACRONYMS.contains(&w.to_lowercase().as_str()) {
                w.to_uppercase()
            } else if i == 0 {
                let mut c = w.chars();
                c.next().map(|f| f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase()).unwrap_or_default()
            } else {
                w.to_lowercase()
            }
        })
        .collect();
    ws.join(" ")
}

const ACRONYMS: &[&str] = &["sso", "api", "faq", "ai", "ui", "pdf", "csv", "sms", "otp", "2fa", "mfa", "seo", "qr", "ios", "url"];

pub(crate) fn singular(word: &str) -> String {
    let w = word.to_string();
    if let Some(b) = w.strip_suffix("ies") {
        format!("{b}y")
    } else if w.ends_with("sses") || w.ends_with("ches") || w.ends_with("shes") || w.ends_with("xes") {
        w[..w.len() - 2].to_string()
    } else if w.ends_with('s') && !w.ends_with("ss") && !w.ends_with("us") && !w.ends_with("is") && w.len() > 3 {
        w[..w.len() - 1].to_string()
    } else {
        w
    }
}

const GENERIC: &[&str] = &["id", "slug", "token", "uuid", "key", "url", "path", "code", "name", "hash", "params", "rest", "all", "catchall", "*", "index", "page", "handle"];
/// `Email domains` → `email domains`, leaving acronyms like `SSO` alone.
fn lower_words(s: &str) -> String {
    s.split(' ').map(|w| if w.len() > 1 && w.chars().all(|c| c.is_uppercase() || c.is_ascii_digit()) { w.to_string() } else { w.to_lowercase() }).collect::<Vec<_>>().join(" ")
}

const COLLECTIONS: &[&str] = &["feed", "inbox", "blog", "history", "gallery", "library", "catalog", "archive", "news", "timeline", "queue", "board", "explore", "discover", "search", "shop", "store", "book"];
const TOKENS: &[&str] = &["token", "code", "hash", "key", "secret", "otp"];
const VERBS: &[&str] = &["edit", "new", "create", "add", "compose", "upload", "import", "invite", "duplicate", "cancel", "reschedule", "preview", "confirm"];

/// `postId` → `post`, `teamUrl` → `team`; none for `id`, `slug` and the like.
fn param_noun(name: &str) -> Option<String> {
    let mut n = name.to_string();
    for suffix in ["Id", "Url", "Slug", "Uuid", "Key", "Code", "_id", "-id", "_slug"] {
        if let Some(b) = n.strip_suffix(suffix).filter(|b| !b.is_empty()) {
            n = b.to_string();
            break;
        }
    }
    (!GENERIC.contains(&n.to_lowercase().as_str())).then_some(n)
}

/// `export default function DocumentEditPage` → `Document edit`.
pub(crate) fn component_name(text: &str) -> Option<String> {
    let name: String = if let Some(i) = text.find("export default function ") {
        text[i + "export default function ".len()..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect()
    } else {
        let i = text.find(" as default }")?;
        text[..i].rsplit(['{', ',', ' ']).next()?.to_string()
    };
    let mut n = name.as_str();
    for suffix in ["Page", "Screen", "Route", "View", "Component", "Details", "Detail"] {
        n = n.strip_suffix(suffix).unwrap_or(n);
    }
    let n = n.trim_matches('_');
    let generic = ["Index", "Default", "App", "Root", "Main", "Component", "Detail", "Details"].contains(&n) || GENERIC.contains(&n.to_lowercase().as_str());
    (n.len() > 1 && !generic && words(n).len() <= 2 && n.chars().next().is_some_and(|c| c.is_uppercase())).then(|| sentence(n))
}

/// A readable screen name from its route; `component` is the page's own name, used for a detail route.
pub(crate) fn screen_name(segs: &[Seg], title: Option<&str>, component: Option<&str>) -> String {
    if let Some(t) = title {
        return t.to_string();
    }
    let own = &segs[scope_len(segs)..];
    let prev_static = |upto: usize| own[..upto].iter().rev().find_map(|s| if let Seg::Static(x) = s { Some(x.clone()) } else { None });
    match own.last() {
        None => match segs.last() {
            Some(Seg::Param { name, .. }) => param_noun(name).map(|n| sentence(&n)).unwrap_or_else(|| "Home".into()),
            _ => "Home".into(),
        },
        Some(Seg::Static(s)) => {
            let n = own.len();
            let verb = VERBS.contains(&s.to_lowercase().as_str());
            match prev_static(n - 1) {
                Some(p) if verb => format!("{} {}", sentence(s), singular(&p).replace(['-', '_'], " ").to_lowercase()),
                Some(p) if n >= 2 && is_param(&own[n - 2]) => format!("{} {}", sentence(&singular(&p)), sentence(s).to_lowercase()),
                _ => sentence(s),
            }
        }
        Some(Seg::Param { name, rest }) => {
            if let Some(c) = component {
                return c.to_string();
            }
            let prev = prev_static(own.len() - 1);
            if let Some(v) = prev.as_ref().filter(|v| VERBS.contains(&v.to_lowercase().as_str())) {
                let k = own.len() - 1;
                let at = own[..k].iter().rposition(|s| matches!(s, Seg::Static(x) if x == v)).unwrap_or(0);
                if let Some(noun) = prev_static(at) {
                    return format!("{} {}", sentence(v), singular(&noun).replace(['-', '_'], " ").to_lowercase());
                }
            }
            let statics: Vec<&String> = own.iter().filter_map(|s| if let Seg::Static(x) = s { Some(x) } else { None }).collect();
            if TOKENS.contains(&name.to_lowercase().as_str()) && !statics.is_empty() {
                let tail: Vec<&str> = statics[statics.len().saturating_sub(2)..].iter().map(|s| s.as_str()).collect();
                return format!("{} link", sentence(&tail.join(" ")));
            }
            match (param_noun(name), prev) {
                (Some(noun), _) => sentence(&noun),
                (None, Some(p)) if *rest => format!("{} page", sentence(&p)),
                (None, Some(p)) if singular(&p) != p => sentence(&singular(&p)),
                (None, Some(p)) if COLLECTIONS.contains(&p.to_lowercase().as_str()) => format!("{} item", sentence(&p)),
                (None, Some(p)) => sentence(&p),
                (None, None) if *rest => "Page".into(),
                (None, None) => "Detail".into(),
            }
        }
    }
}

const ACCESS: &[&str] = &["unauthenticated", "login", "signin", "sign-in", "signup", "sign-up", "register", "logout", "onboarding", "welcome", "forgot-password", "reset-password", "verify-email", "check-email", "auth", "auth-callback", "unverified-account", "connect-mailbox"];
const SETTINGS: &[&str] = &["settings", "profile", "account", "accounts", "preferences", "payment-methods", "billing", "security", "notifications", "legal", "terms", "privacy", "premium", "license", "usage"];

pub(crate) struct Shaped {
    pub area: String,
    pub name: String,
    pub parent: Option<usize>,
    pub kind: ScreenKind,
}

/// Areas, names, parents and kinds for the found screens, in the same order.
pub(crate) fn shape(found: &[Found], components: &[Option<String>]) -> Vec<Shaped> {
    let tab_group_names = |g: &str| found.iter().any(|f| f.tabs && f.group.as_deref() == Some(g));
    let segs: Vec<Vec<Seg>> = found.iter().map(|f| segments(&f.route)).collect();
    let shape_of = |s: &[Seg]| s.iter().map(|x| match x { Seg::Static(v) => v.to_lowercase(), Seg::Param { .. } => ":".into() }).collect::<Vec<_>>();
    let shapes: Vec<Vec<String>> = segs.iter().map(|s| shape_of(s)).collect();
    let parent: Vec<Option<usize>> = (0..found.len())
        .map(|i| {
            let s = &segs[i];
            let last_param = s.last().is_some_and(is_param);
            let verb = matches!(s.last(), Some(Seg::Static(v)) if VERBS.contains(&v.to_lowercase().as_str()));
            let deep = s.iter().take(s.len().saturating_sub(1)).skip(scope_len(s)).any(is_param);
            if !(last_param || verb || deep) || found[i].tabs {
                return None;
            }
            (scope_len(s) + 1..s.len()).rev().find_map(|n| (0..found.len()).find(|&j| j != i && found[j].app == found[i].app && shapes[j] == shapes[i][..n]))
        })
        .collect();
    let root = |mut i: usize| {
        let mut hops = 0;
        while let Some(p) = parent[i] {
            i = p;
            hops += 1;
            if hops > 8 {
                break;
            }
        }
        i
    };
    let mut key: Vec<String> = segs
        .iter()
        .zip(found)
        .map(|(s, f)| {
            let own = &s[scope_len(s)..];
            let group = f.group.as_ref().map(|g| format!("({g})"));
            match own.iter().position(|x| matches!(x, Seg::Static(_))) {
                Some(k) => {
                    let Seg::Static(v) = &own[k] else { unreachable!() };
                    match own.get(k + 1) {
                        Some(Seg::Param { name, .. }) if v.len() <= 2 => param_noun(name).map(|n| n.to_lowercase()).or(group).unwrap_or_else(|| v.to_lowercase()),
                        _ => v.to_lowercase(),
                    }
                }
                None if own.is_empty() && s.is_empty() => "home".into(),
                None => match (f.group.as_deref(), s.iter().find_map(|x| if let Seg::Param { name, .. } = x { param_noun(name) } else { None })) {
                    (Some(g), _) => format!("({g})"),
                    (None, Some(n)) => n.to_lowercase(),
                    (None, None) => "home".into(),
                },
            }
        })
        .collect();
    let count = |key: &[String], k: &str| (0..found.len()).filter(|&i| key[root(i)] == k).count();
    for i in 0..found.len() {
        if parent[i].is_none() && count(&key, &key[i]) == 1
            && let Some(g) = &found[i].group {
                key[i] = format!("({g})");
            }
    }
    for k in key.iter_mut() {
        if ACCESS.contains(&k.trim_matches(['(', ')'])) {
            *k = "(sign-in)".into();
        }
    }
    let keys: Vec<String> = key.clone();
    for i in 0..found.len() {
        if parent[i].is_some() || count(&key, &key[i]) != 1 || key[i].starts_with('(') {
            continue;
        }
        let k = key[i].clone();
        let into = keys.iter().find(|j| **j != k && !j.starts_with('(') && (k.starts_with(&format!("{j}-")) || singular(&k) == **j || singular(j) == k) && count(&key, j) >= 1);
        if let Some(j) = into {
            key[i] = j.clone();
        }
    }
    let loners: Vec<usize> = (0..found.len()).filter(|&i| parent[i].is_none() && key[i] != "home" && count(&key, &key[i]) == 1).collect();
    let distinct = key.iter().collect::<BTreeSet<_>>().len();
    if loners.len() >= 2 && distinct >= 6 {
        for &i in &loners {
            let k = key[i].trim_matches(['(', ')']).to_string();
            key[i] = if k == "sign-in" || ACCESS.contains(&k.as_str()) {
                "(sign-in)".into()
            } else if SETTINGS.contains(&k.as_str()) {
                if keys.contains(&"settings".to_string()) { "settings".into() } else { "(settings)".into() }
            } else {
                "(other)".into()
            };
        }
    }
    let area_name = |k: &str, f: &Found| -> String {
        match k {
            "home" => "Home".into(),
            "(sign-in)" => "Sign in".into(),
            "(settings)" => "Settings".into(),
            "(other)" => "Other".into(),
            _ if k.starts_with('(') => {
                let g = k.trim_matches(['(', ')']);
                if tab_group_names(g) || f.tabs {
                    "Tabs".into()
                } else if ACCESS.contains(&g) {
                    "Sign in".into()
                } else if ["authenticated", "protected", "private", "app", "main", "dashboard"].contains(&g) {
                    "App".into()
                } else {
                    sentence(g)
                }
            }
            _ => sentence(k),
        }
    };
    let mut out: Vec<Shaped> = (0..found.len())
        .map(|i| {
            let r = root(i);
            let s = &segs[i];
            let kind = if found[i].modal || s.iter().any(|x| matches!(x, Seg::Static(v) if v == "modal")) {
                ScreenKind::Modal
            } else if found[i].tabs {
                ScreenKind::Tab
            } else if s.last().is_some_and(is_param) && s.len() > scope_len(s) {
                ScreenKind::Detail
            } else {
                ScreenKind::Page
            };
            Shaped { area: area_name(&key[r], &found[r]), name: screen_name(s, found[i].title.as_deref(), components[i].as_deref()), parent: parent[i], kind }
        })
        .collect();
    let mut by_name: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, s) in out.iter().enumerate() {
        by_name.entry(s.name.to_lowercase()).or_default().push(i);
    }
    for (_, list) in by_name.into_iter().filter(|(_, l)| l.len() > 1) {
        let scopes: Vec<Option<String>> = list.iter().map(|&i| segs[i][..scope_len(&segs[i])].iter().find_map(|x| if let Seg::Param { name, .. } = x { param_noun(name) } else { None })).collect();
        let differ = scopes.iter().collect::<BTreeSet<_>>().len() > 1;
        let home: Vec<bool> = list.iter().map(|&i| out[i].area.to_lowercase().contains(&singular(&out[i].name.to_lowercase()))).collect();
        let homes = home.iter().filter(|h| **h).count();
        let names: Vec<String> = list.iter().map(|&i| out[i].name.clone()).collect();
        let plan: Vec<Option<String>> = list
            .iter()
            .enumerate()
            .map(|(n, &i)| {
                let shared = list.iter().filter(|&&j| out[j].area == out[i].area).count() > 1;
                let scope = scopes[n].as_deref().map(|s| format!("{} ({})", names[n], sentence(s).to_lowercase()));
                let unique = scopes[n].is_some() && scopes.iter().filter(|x| **x == scopes[n]).count() == 1;
                if out[i].parent.is_some_and(|p| out[p].name.eq_ignore_ascii_case(&names[n])) {
                    Some(format!("{} detail", names[n]))
                } else if home[n] && homes == 1 {
                    None
                } else if differ && unique {
                    scope
                } else if !shared && !out[i].area.contains(' ') && !names[n].to_lowercase().starts_with(&out[i].area.to_lowercase()) {
                    Some(format!("{} {}", out[i].area, lower_words(&names[n])))
                } else if !shared {
                    Some(format!("{} ({})", names[n], out[i].area.to_lowercase()))
                } else {
                    scope
                }
            })
            .collect();
        for (n, &i) in list.iter().enumerate() {
            if let Some(name) = &plan[n] {
                out[i].name = name.clone();
            }
        }
    }
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for s in &out {
        *seen.entry(s.name.to_lowercase()).or_default() += 1;
    }
    for (i, s) in out.iter_mut().enumerate() {
        if seen[&s.name.to_lowercase()] > 1 && !(s.kind != ScreenKind::Detail && found[i].route.trim_matches('/').is_empty()) {
            s.name = format!("{} ({})", s.name, found[i].route);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(route: &str) -> String {
        screen_name(&segments(route), None, None)
    }

    #[test]
    fn names_read_like_people_write_them() {
        assert_eq!(name("/"), "Home");
        assert_eq!(name("/payment-methods"), "Payment methods");
        assert_eq!(name("/editor/[postId]"), "Post");
        assert_eq!(name("/documents/:id"), "Document");
        assert_eq!(name("/feed/[id]"), "Feed item");
        assert_eq!(name("/transaction/[id]"), "Transaction");
        assert_eq!(name("/team/verify/email/:token"), "Verify email link");
        assert_eq!(name("/reset-password/:token"), "Reset password link");
        assert_eq!(name("/documents/:id/edit"), "Edit document");
        assert_eq!(name("/documents/:id/logs"), "Document logs");
        assert_eq!(name("/t/:teamUrl/documents"), "Documents");
        assert_eq!(name("/t/:teamUrl"), "Team");
        assert_eq!(name("/[emailAccountId]/bulk-unsubscribe"), "Bulk unsubscribe");
        assert_eq!(name("/assistant/rule/create"), "Create rule");
        assert_eq!(name("/blog/[...slug]"), "Blog page");
        assert_eq!(name("/categories/[id]"), "Category");
        assert_eq!(name("/wishlist.html"), "Wishlist");
        assert_eq!(name("/embed/authoring/document/edit/:id"), "Edit document");
        assert_eq!(name("/signin"), "Sign in");
        assert_eq!(screen_name(&segments("/feed/[id]"), None, Some("Post")), "Post");
        assert_eq!(screen_name(&segments("/"), Some("Feed"), None), "Feed");
    }

    #[test]
    fn component_names_lose_their_suffix() {
        assert_eq!(component_name("export default function DocumentEditPage() {}").as_deref(), Some("Document edit"));
        assert_eq!(component_name("export default function Page() {}"), None);
        assert_eq!(component_name("export default function Post() {}").as_deref(), Some("Post"));
        assert_eq!(component_name("export { PostDetailScreen as default } from '@/features/feed/post-detail-screen';").as_deref(), Some("Post"));
    }
}
