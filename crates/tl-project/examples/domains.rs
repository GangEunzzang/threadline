//! Drafts the domain map of a repository and prints it: `cargo run -p tl-project --example domains -- <repo> [--endpoints] [--tables]`,
//! or as JSON for `apps/desktop/e2e/realuse/crosscheck.mjs` with `--json`.

use tl_core::domains::assemble;
use tl_core::ports::FeatureMaps;
use tl_core::ScanScope;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(repo) = args.iter().find(|a| !a.starts_with("--")) else {
        eprintln!("usage: domains <repo> [--endpoints] [--tables] [--json]");
        std::process::exit(2);
    };
    let started = std::time::Instant::now();
    let scan = tl_project::LocalMaps::default().scan_domains(std::path::Path::new(repo), &ScanScope::default());
    let found = assemble(None, &scan);
    if args.iter().any(|a| a == "--json") {
        println!("{}", serde_json::json!({ "endpoints": scan.endpoints, "tables": scan.tables, "areas": found.map.areas, "took_ms": scan.took_ms, "truncated": scan.truncated }));
        return;
    }
    println!("read and grouped in {} ms · {} screens", started.elapsed().as_millis(), scan.screens);
    println!("{} · {} ms · {} endpoints · {} tables · {} jobs · {} calls · {} tests{}", scan.frameworks.join(", "), scan.took_ms, scan.endpoints.len(), scan.tables.len(), scan.jobs.len(), scan.calls.len(), scan.tests.len(), if scan.truncated { " · truncated" } else { "" });
    for area in &found.map.areas {
        println!("\n{}", area.name);
        for d in &area.domains {
            let Some(detail) = found.detail(&d.id) else { continue };
            println!("  {:<28} {:>4} endpoints {:>4} tables {:>3} jobs {:>3} calls {:>5} files {:>4} tests  {}", d.name, detail.endpoints.len(), detail.tables.len(), detail.jobs.len(), detail.calls.len(), detail.files, detail.tests_total, d.dirs.join(" "));
            if args.iter().any(|a| a == "--endpoints") {
                for e in &detail.endpoints {
                    println!("      {:<7} {}  {}:{}  {}", e.method, e.path, e.file, e.line, e.handler);
                }
            }
            if args.iter().any(|a| a == "--tables") {
                for t in &detail.tables {
                    println!("      {} ({}) {}:{} → {}", t.name, t.entity, t.file, t.line, t.relations.iter().map(|r| r.to.as_str()).collect::<Vec<_>>().join(", "));
                }
            }
        }
    }
    println!("\n{} bytes as threadline/domains.json", serde_json::to_string_pretty(&found.map).map(|s| s.len()).unwrap_or(0));
}
