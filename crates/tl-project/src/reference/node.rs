//! JavaScript and TypeScript: Express-style routers and where they are mounted, Prisma models, environment reads,
//! zod env schemas and commander commands.

use super::text::*;
use super::Found;
use std::collections::HashMap;
use tl_core::reference::{ApiOp, CliCommand, Column, DbTable, EnvVar, Field};

const METHODS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "options", "all"];
const JS: &[&str] = &[".ts", ".tsx", ".js", ".mjs", ".cjs"];

fn is_js(p: &str) -> bool {
    JS.iter().any(|e| p.ends_with(e)) && !p.ends_with(".d.ts")
}

/// `name -> file` for default and named imports and requires of relative modules.
fn imports(path: &str, text: &str, files: &[&str]) -> HashMap<String, String> {
    let dir = path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let resolve = |spec: &str| -> Option<String> {
        if !spec.starts_with('.') {
            return None;
        }
        let mut parts: Vec<&str> = if dir.is_empty() { Vec::new() } else { dir.split('/').collect() };
        for seg in spec.split('/') {
            match seg {
                "." | "" => {}
                ".." => {
                    parts.pop();
                }
                s => parts.push(s),
            }
        }
        let base = parts.join("/");
        let base = base.trim_end_matches(".js").to_string();
        JS.iter().map(|e| format!("{base}{e}")).chain(JS.iter().map(|e| format!("{base}/index{e}"))).find(|cand| files.contains(&cand.as_str()))
    };
    let mut out = HashMap::new();
    for l in text.lines() {
        let t = l.trim();
        if let Some(rest) = t.strip_prefix("import ") {
            let Some((names, from)) = rest.split_once(" from ") else { continue };
            let Some(file) = strings(from).first().and_then(|s| resolve(s)) else { continue };
            let names = names.trim();
            let default = names.split([',', '{']).next().unwrap_or("").trim();
            if !default.is_empty() && default != "*" && !default.starts_with('{') {
                out.insert(default.to_string(), file.clone());
            }
            if let Some(o) = names.find('{') {
                for n in balanced(names, o).split(',') {
                    let alias = n.split(" as ").last().unwrap_or(n).trim();
                    if !alias.is_empty() {
                        out.insert(alias.to_string(), file.clone());
                    }
                }
            }
        } else if let Some(at) = t.find("require(") {
            let var = t.trim_start_matches("const ").trim_start_matches("let ").trim_start_matches("var ");
            let name = ident(var);
            if let Some(file) = strings(&t[at..]).first().and_then(|s| resolve(s)).filter(|_| !name.is_empty()) {
                out.insert(name.to_string(), file);
            }
        }
    }
    out
}

pub fn scan(files: &[(String, String)], found: &mut Found) {
    let js: Vec<(&str, &str)> = files.iter().filter(|(p, _)| is_js(p)).map(|(p, t)| (p.as_str(), t.as_str())).collect();
    let names: Vec<&str> = js.iter().map(|(p, _)| *p).collect();
    let mut mounts: HashMap<String, (String, String)> = HashMap::new();
    let mut routers: Vec<(String, String)> = Vec::new();
    for (path, text) in &js {
        let imp = imports(path, text, &names);
        for l in text.lines() {
            let t = l.trim().trim_start_matches("export ").trim_start_matches("const ").trim_start_matches("let ");
            let var = ident(t);
            let rhs = t[var.len()..].trim_start().strip_prefix('=').map(str::trim_start).unwrap_or("");
            if !var.is_empty() && (rhs.starts_with("express.Router(") || rhs.starts_with("Router(") || rhs.starts_with("express()") || rhs.starts_with("new Hono(") || rhs.starts_with("new Router(")) {
                routers.push((path.to_string(), var.to_string()));
            }
        }
        for at in find_all(text, ".use(") {
            let parts = args(balanced(text, at + 4));
            let (Some(prefix), Some(target)) = (parts.first().filter(|p| p.starts_with(['"', '\'', '`'])).map(|p| unquote(p)), parts.get(1)) else { continue };
            let target = ident(target.trim());
            if let Some(file) = imp.get(target) {
                mounts.entry(file.clone()).or_insert((prefix, path.to_string()));
            }
        }
    }
    let prefix_of = |file: &str| -> String {
        let mut out = String::new();
        let mut at = file.to_string();
        for _ in 0..6 {
            let Some((p, parent)) = mounts.get(&at) else { break };
            out = format!("{}{out}", p.trim_end_matches('/'));
            at = parent.clone();
        }
        out
    };
    for (path, text) in &js {
        let vars: Vec<&str> = routers.iter().filter(|(p, _)| p == path).map(|(_, v)| v.as_str()).collect();
        if vars.is_empty() {
            env_reads(path, text, found);
            continue;
        }
        let prefix = prefix_of(path);
        for var in &vars {
            for m in METHODS {
                for at in find_all(text, &format!("{var}.{m}(")) {
                    if text[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.') {
                        continue;
                    }
                    let open = at + var.len() + 1 + m.len();
                    let parts = args(balanced(text, open));
                    let Some(route) = parts.first().filter(|p| p.starts_with(['"', '\'', '`'])).map(|p| unquote(p)) else { continue };
                    let full = format!("{prefix}{}", if route == "/" && !prefix.is_empty() { "" } else { &route });
                    let params = full.split('/').filter_map(|s| s.strip_prefix(':')).map(|p| Field { name: p.trim_end_matches('?').to_string(), kind: "string".into(), required: !p.ends_with('?'), place: Some("path".into()), ..Field::default() }).collect();
                    let line = line_of(text, at);
                    let above = text.lines().nth(line.saturating_sub(2) as usize).map(str::trim).unwrap_or("");
                    let summary = above.strip_prefix("//").or_else(|| above.strip_prefix("*").filter(|s| !s.starts_with('/'))).map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && !s.starts_with('@'));
                    let auth: Vec<String> = parts[1..parts.len().saturating_sub(1)].iter().map(|p| ident(p.trim()).to_string()).filter(|p| {
                        let l = p.to_ascii_lowercase();
                        ["auth", "login", "session", "token", "guard", "admin", "require"].iter().any(|w| l.contains(w))
                    }).collect();
                    found.api.push(ApiOp { method: if *m == "all" { "ANY".into() } else { m.to_ascii_uppercase() }, path: if full.is_empty() { "/".into() } else { full }, summary, params, auth, file: path.to_string(), line, ..ApiOp::default() });
                    found.api_from.insert("Express routers".into());
                }
            }
        }
        env_reads(path, text, found);
    }
    for (path, text) in files.iter().filter(|(p, _)| p.ends_with(".prisma")) {
        prisma(path, text, found);
    }
    for (path, text) in &js {
        zod_env(path, text, found);
        commander(path, text, found, files);
    }
}

fn env_reads(path: &str, text: &str, found: &mut Found) {
    for call in ["process.env.", "import.meta.env.", "process.env[", "Deno.env.get("] {
        for at in find_all(text, call) {
            let rest = &text[at + call.len()..];
            let name = if call.ends_with('[') || call.ends_with('(') { strings(rest.split([']', ')']).next().unwrap_or("")).into_iter().next().unwrap_or_default() } else { ident(rest).to_string() };
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') {
                continue;
            }
            let after = rest[name.len().min(rest.len())..].trim_start().trim_start_matches([']', ')']).trim_start();
            let default = after.strip_prefix("??").or_else(|| after.strip_prefix("||")).map(|d| d.trim_start()).and_then(|d| strings(d.split([',', ';', ')', '\n']).next().unwrap_or("")).into_iter().next().map(|s| format!("\"{s}\"")).or_else(|| Some(ident(d).to_string()).filter(|n| n.chars().next().is_some_and(|c| c.is_ascii_digit()))));
            found.add_env(EnvVar { name, default, used_in: vec![path.to_string()], ..EnvVar::default() });
        }
    }
}

fn zod_env(path: &str, text: &str, found: &mut Found) {
    let name = path.rsplit('/').next().unwrap_or(path);
    if !(name.starts_with("env.") || name.starts_with("config.") || text.contains("createEnv(")) {
        return;
    }
    for l in text.lines() {
        let t = l.trim();
        let key = ident(t);
        if key.len() < 2 || !key.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') {
            continue;
        }
        let Some(rest) = t[key.len()..].trim_start().strip_prefix(':').map(str::trim_start) else { continue };
        let Some(z) = rest.strip_prefix("z.") else { continue };
        let kind = ident(z).to_string();
        let default = rest.find(".default(").map(|o| balanced(rest, o + ".default".len()).trim().to_string());
        let optional = rest.contains(".optional()");
        found.add_env(EnvVar { name: key.to_string(), kind: Some(kind), required: default.is_none() && !optional, default, defined_in: vec![path.to_string()], ..EnvVar::default() });
    }
}

fn prisma(path: &str, text: &str, found: &mut Found) {
    let models: Vec<&str> = text.lines().filter_map(|l| l.trim().strip_prefix("model ")).map(|r| ident(r.trim())).collect();
    let mut maps: HashMap<String, String> = HashMap::new();
    let mut blocks: Vec<(String, u32, Vec<&str>)> = Vec::new();
    let mut cur: Option<(String, u32, Vec<&str>)> = None;
    for (i, l) in text.lines().enumerate() {
        let t = l.trim();
        if let Some(r) = t.strip_prefix("model ") {
            cur = Some((ident(r.trim()).to_string(), i as u32 + 1, Vec::new()));
        } else if t == "}" {
            if let Some(b) = cur.take() {
                blocks.push(b);
            }
        } else if let Some(b) = cur.as_mut() {
            if let Some(m) = t.strip_prefix("@@map(") {
                maps.insert(b.0.clone(), strings(m).into_iter().next().unwrap_or_default());
            } else if !t.is_empty() && !t.starts_with("//") && !t.starts_with("@@") {
                b.2.push(t);
            }
        }
    }
    let table = |m: &str| maps.get(m).cloned().unwrap_or_else(|| m.to_string());
    for (model, line, fields) in &blocks {
        let mut columns: Vec<Column> = Vec::new();
        let mut field_names: Vec<String> = Vec::new();
        let mut fks: Vec<(String, String)> = Vec::new();
        for f in fields {
            let mut words = f.split_whitespace();
            let (Some(name), Some(kind)) = (words.next(), words.next()) else { continue };
            let base = kind.trim_end_matches(['?', ']', '[']);
            if models.contains(&base) {
                if let Some(o) = f.find("@relation(") {
                    let parts = args(balanced(f, o + "@relation".len()));
                    let from = kwarg(&parts, "fields").map(|v| v.trim_matches(['[', ']']).split(',').map(|s| s.trim().to_string()).collect::<Vec<_>>()).unwrap_or_default();
                    let to = kwarg(&parts, "references").map(|v| v.trim_matches(['[', ']']).split(',').next().unwrap_or("id").trim().to_string()).unwrap_or_else(|| "id".into());
                    for c in from {
                        fks.push((c, format!("{}.{to}", table(base))));
                    }
                }
                continue;
            }
            if kind.ends_with("[]") {
                continue;
            }
            field_names.push(name.to_string());
            let column = f.find("@map(").map(|o| strings(balanced(f, o + 4)).into_iter().next().unwrap_or_default()).filter(|s| !s.is_empty()).unwrap_or_else(|| name.to_string());
            columns.push(Column {
                name: column,
                kind: base.to_string(),
                nullable: kind.ends_with('?'),
                primary: f.contains("@id"),
                unique: f.contains("@unique"),
                default: f.find("@default(").map(|o| balanced(f, o + "@default".len()).to_string()),
                references: None,
            });
        }
        for (c, to) in fks {
            if let Some(i) = field_names.iter().position(|x| *x == c) {
                columns[i].references = Some(to);
            }
        }
        found.tables.push(DbTable { name: table(model), entity: model.clone(), columns, file: path.to_string(), line: *line });
        found.db_from.insert("Prisma schema".into());
    }
}

fn commander(path: &str, text: &str, found: &mut Found, files: &[(String, String)]) {
    if !(text.contains("from 'commander'") || text.contains("from \"commander\"") || text.contains("require('commander')") || text.contains("require(\"commander\")") || text.contains("yargs")) {
        return;
    }
    let prog = files.iter().find(|(p, _)| p.ends_with("package.json")).and_then(|(_, t)| serde_json::from_str::<serde_json::Value>(t).ok()).and_then(|v| {
        v.get("bin").and_then(|b| b.as_object().and_then(|o| o.keys().next().cloned()).or_else(|| v.get("name").and_then(|n| n.as_str()).map(String::from)))
    }).unwrap_or_else(|| "cli".into());
    for at in find_all(text, ".command(") {
        let parts = args(balanced(text, at + ".command".len()));
        let Some(spec) = parts.first().map(|p| unquote(p)) else { continue };
        let name = spec.split_whitespace().next().unwrap_or("").to_string();
        if name.is_empty() {
            continue;
        }
        let chain_end = text[at..].find(";\n").map(|i| at + i).or_else(|| text[at..].find("\n\n").map(|i| at + i)).unwrap_or(text.len());
        let chain = &text[at..chain_end];
        let summary = parts.get(1).filter(|p| p.starts_with(['"', '\'', '`'])).map(|p| unquote(p)).or_else(|| chain.find(".description(").and_then(|o| strings(balanced(chain, o + ".description".len())).into_iter().next()));
        let mut options: Vec<Field> = spec.split_whitespace().skip(1).map(|a| Field { name: a.trim_matches(['<', '>', '[', ']']).to_string(), kind: "string".into(), required: a.starts_with('<'), place: Some("argument".into()), ..Field::default() }).collect();
        for o in find_all(chain, ".option(").chain(find_all(chain, ".requiredOption(")) {
            let required = chain[o..].starts_with(".requiredOption(");
            let open = o + if required { ".requiredOption".len() } else { ".option".len() };
            let p = args(balanced(chain, open));
            let Some(flags) = p.first().map(|f| unquote(f)) else { continue };
            let long = flags.split([',', ' ']).find(|f| f.starts_with("--")).unwrap_or(&flags).to_string();
            options.push(Field { name: long.trim_start_matches('-').to_string(), kind: if flags.contains('<') { "string".into() } else { "boolean".into() }, required, default: p.get(2).map(|d| d.trim().to_string()), note: p.get(1).map(|d| unquote(d)), place: Some(flags.split_whitespace().filter(|w| w.starts_with('-')).map(|w| w.trim_end_matches(',')).collect::<Vec<_>>().join(", ")) });
        }
        found.cli.push(CliCommand { name: format!("{prog} {name}"), summary, options, file: path.to_string(), line: line_of(text, at) });
        found.cli_from.insert("commander".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect()
    }

    #[test]
    fn reads_an_express_and_prisma_service() {
        let f = files(&[
            ("src/app.ts", "import express from 'express';\nimport orders from './routes/orders';\nconst app = express();\napp.use('/api/orders', orders);\napp.get('/health', (req, res) => res.send('ok'));\nconst port = process.env.PORT ?? 3000;\n"),
            ("src/routes/orders.ts", "import { Router } from 'express';\nconst router = Router();\n// List the orders\nrouter.get('/', list);\nrouter.get('/:id', requireAuth, read);\nrouter.post('/', requireAuth, create);\nexport default router;\nconst key = process.env.STRIPE_KEY;\n"),
            ("prisma/schema.prisma", "model Customer {\n  id    Int     @id @default(autoincrement())\n  email String  @unique\n  orders Order[]\n  @@map(\"customers\")\n}\n\nmodel Order {\n  id         Int      @id @default(autoincrement())\n  total      Decimal\n  note       String?\n  customer   Customer @relation(fields: [customerId], references: [id])\n  customerId Int      @map(\"customer_id\")\n}\n"),
            ("src/cli.ts", "import { Command } from 'commander';\nconst program = new Command();\nprogram\n  .command('seed <count>')\n  .description('Fill the database')\n  .option('-r, --region <name>', 'Which region', 'eu');\n"),
            ("src/env.ts", "export const env = createEnv({ server: {\n  DATABASE_URL: z.string().url(),\n  LOG_LEVEL: z.enum(['info']).default('info'),\n}});\n"),
        ]);
        let mut found = Found::default();
        scan(&f, &mut found);
        let mut ops: Vec<(String, String)> = found.api.iter().map(|o| (o.method.clone(), o.path.clone())).collect();
        ops.sort();
        assert_eq!(ops, vec![("GET".into(), "/api/orders".into()), ("GET".into(), "/api/orders/:id".into()), ("GET".into(), "/health".into()), ("POST".into(), "/api/orders".into())]);
        let read = found.api.iter().find(|o| o.path == "/api/orders/:id").expect("read");
        assert_eq!((read.params[0].name.as_str(), read.auth.clone()), ("id", vec!["requireAuth".to_string()]));
        assert_eq!(found.api.iter().find(|o| o.path == "/api/orders" && o.method == "GET").and_then(|o| o.summary.clone()).as_deref(), Some("List the orders"));
        let orders = found.tables.iter().find(|t| t.name == "Order").expect("orders");
        assert_eq!(orders.columns.iter().map(|c| (c.name.as_str(), c.nullable, c.references.as_deref())).collect::<Vec<_>>(), vec![("id", false, None), ("total", false, None), ("note", true, None), ("customer_id", false, Some("customers.id"))]);
        let customers = found.tables.iter().find(|t| t.name == "customers").expect("mapped name");
        assert!(customers.columns.iter().any(|c| c.name == "email" && c.unique));
        let env: Vec<(&str, Option<&str>, bool)> = found.env.iter().map(|v| (v.name.as_str(), v.default.as_deref(), v.required)).collect();
        assert!(env.contains(&("PORT", Some("3000"), false)) && env.contains(&("STRIPE_KEY", None, false)) && env.contains(&("DATABASE_URL", None, true)) && env.contains(&("LOG_LEVEL", Some("'info'"), false)), "{env:?}");
        assert_eq!((found.cli[0].name.as_str(), found.cli[0].summary.as_deref()), ("cli seed", Some("Fill the database")));
        assert_eq!(found.cli[0].options.iter().map(|o| (o.name.as_str(), o.required)).collect::<Vec<_>>(), vec![("count", true), ("region", false)]);
    }
}
