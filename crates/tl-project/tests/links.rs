//! Calls of one repository on the endpoints of another, both read from code: who calls an endpoint, what a screen uses,
//! and what a change to the backend breaks, against `links/two-repositories.txtar` written by hand.

mod support;

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use support::{Case, read, repo};
use tl_core::api_links::{BackendSide, ClientSide, ImpactKind, UseState, backend_impact, callers, screen_uses};
use tl_core::domains::assemble;

fn half(case: &Case, folder: &str) -> Vec<(String, String)> {
    case.files.iter().filter_map(|(p, t)| p.strip_prefix(folder).map(|p| (p.to_string(), t.clone()))).collect()
}

#[test]
fn both_sides_of_a_call_agree_with_the_source_and_with_each_other() {
    let case = Case::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/links/two-repositories.txtar"));
    let web = read(&repo(&half(&case, "web/")));
    let mut api = read(&repo(&half(&case, "api/")));
    let found = assemble(None, &api.domains);
    let screens: Vec<_> = web.map.areas.iter().flat_map(|a| &a.screens).collect();
    let route = |id: &str| screens.iter().find(|s| s.id == id).map(|s| s.route.clone()).unwrap_or_else(|| panic!("no screen {id}"));
    let names: HashMap<String, String> = screens.iter().map(|s| (s.id.clone(), s.name.clone())).collect();
    let client = ClientSide { name: "web", path: "/web", scan: &web.calls, screens: &names };
    let backend = BackendSide { name: "api", path: "/api", found: &found };

    let by = callers(&found, std::slice::from_ref(&client));
    let mut got: BTreeSet<(String, String)> = BTreeSet::new();
    for e in &api.domains.endpoints {
        let on: BTreeSet<String> = by.get(&e.key()).into_iter().flatten().map(|c| c.screen.as_deref().map_or_else(|| c.name.clone(), route)).collect();
        got.insert((e.key(), on.into_iter().collect::<Vec<_>>().join(", ")));
    }
    let mut used: BTreeSet<(String, String)> = BTreeSet::new();
    for s in &screens {
        for u in screen_uses(&s.id, &web.calls.calls, std::slice::from_ref(&backend)) {
            let key = format!("{} {}", u.method, u.path);
            match u.state {
                UseState::Known => used.insert((key, s.route.clone())),
                UseState::Missing => got.insert((format!("missing {key}"), s.route.clone())),
                UseState::Elsewhere => got.insert((format!("elsewhere {key}"), s.route.clone())),
            };
        }
    }
    let want: BTreeSet<(String, String)> = case.expect.iter().map(|e| (e.key.clone(), e.columns.first().cloned().unwrap_or_default())).collect();
    assert_eq!(got, want);
    let called: BTreeSet<(String, String)> = got.iter().filter(|(k, on)| !on.is_empty() && !k.starts_with("missing") && !k.starts_with("elsewhere")).cloned().collect();
    assert_eq!(used, called, "an endpoint's callers and a screen's uses are one list read from two ends");

    let before = api.domains.endpoints.clone();
    api.domains.endpoints.retain(|e| !e.path.ends_with("/refund") && e.method != "DELETE");
    let (changes, broken) = backend_impact(&before, &assemble(None, &api.domains), "api", std::slice::from_ref(&client));
    let removed: Vec<(String, Vec<String>)> = changes.iter().filter(|c| c.kind == ImpactKind::Removed).map(|c| (format!("{} {}", c.method, c.path), c.callers.iter().filter_map(|x| x.screen.as_deref()).map(route).collect())).collect();
    assert_eq!(removed, [("DELETE /api/v1/orders/{order_id}".to_string(), vec![]), ("POST /api/v1/orders/{order_id}/refund".to_string(), vec!["/orders/[orderId]".to_string()])]);
    let already: Vec<String> = broken.iter().map(|b| format!("{} {}", b.method, b.path)).collect();
    assert_eq!(already, ["POST /api/v1/orders/{id}/notes"], "a call that reached nothing before the change is told apart from what the change takes away");
}
