//! What each supported framework's code means, written by hand and compared both ways: a line of `-- expect --` the
//! readers miss is a hole in the map, a line they report that isn't there is an invention.
//!
//! Each `corpus/*.txtar` is a small repository in one file (the format Go's own tools test with): a description, the
//! files after `-- path --` lines, then `-- expect --`. Write `expect` from the source and the framework's docs, never
//! from our output. How to add one: docs/testing.md → "The map's ground truth".

mod support;

use std::collections::BTreeSet;
use support::{Case, Expect, cases, read, rows};

fn check(case: &Case) -> Vec<String> {
    let found = read(&case.write());
    let mut wrong = Vec::new();
    let got_frameworks = found.domains.frameworks.join(", ");
    if let Some(want) = &case.frameworks
        && *want != got_frameworks
    {
        wrong.push(format!("frameworks: expected {want}, read {got_frameworks}"));
    }
    let got = rows(&found);
    let mut matched: BTreeSet<usize> = BTreeSet::new();
    for want in &case.expect {
        let Some(i) = (0..got.len()).find(|i| !matched.contains(i) && got[*i].same(want)) else {
            wrong.push(format!("missing   {want}"));
            continue;
        };
        matched.insert(i);
        for (key, value) in &want.attrs {
            let is = got[i].attr(key);
            if is != *value {
                wrong.push(format!("different {want}\n            read {key}={is}"));
            }
        }
    }
    let asserted: BTreeSet<&str> = case.expect.iter().map(Expect::group).chain(["endpoint", "table", "job", "call"]).collect();
    for (i, row) in got.iter().enumerate() {
        if !matched.contains(&i) && asserted.contains(row.group()) {
            wrong.push(format!("invented  {row}"));
        }
    }
    wrong
}

#[test]
fn every_repository_of_the_corpus_reads_as_its_source_says() {
    let only = std::env::var("CORPUS").ok();
    let cases: Vec<Case> = cases().into_iter().filter(|c| only.as_ref().is_none_or(|o| c.name.contains(o.as_str()))).collect();
    assert!(!cases.is_empty(), "no case of the corpus is called {only:?}");
    let failed: Vec<String> = cases.iter().map(|c| (c, check(c))).filter(|(_, w)| !w.is_empty()).map(|(c, w)| format!("{}\n  {}", c.name, w.join("\n  "))).collect();
    assert!(failed.is_empty(), "\n{}\n", failed.join("\n\n"));
}
