//! Rails: `config/routes.rb` with its namespaces, scopes and resources, the controllers behind them, ActiveRecord
//! models with `db/schema.rb`, jobs and outside calls.

use super::python::guards;
use super::text::*;
use super::{file_name, Found, Sources};
use std::collections::HashMap;
use tl_core::domains::{CallKind, Endpoint, ExternalCall, Job, JobKind, Relation, RelationKind, Table};

#[derive(Clone, Debug, Default)]
struct Frame {
    path: String,
    /// Controller namespace, with a trailing slash: `admin/`.
    module: String,
    /// The controller routes without `to:` belong to, inside `resources`.
    controller: Option<String>,
    /// The path of one member, inside `resources`: `/orders/:id`.
    member: Option<String>,
    /// The path nested resources start from: `/orders/:order_id`.
    nested: Option<String>,
    /// The namespaces and scopes above, without the resources: where shallow member routes start.
    scope: String,
    shallow: bool,
}

fn singular(s: &str) -> String {
    if let Some(stem) = s.strip_suffix("ies") {
        format!("{stem}y")
    } else if ["sses", "xes", "ches", "shes"].iter().any(|e| s.ends_with(e)) {
        s[..s.len() - 2].to_string()
    } else {
        s.strip_suffix('s').filter(|_| !s.ends_with("ss")).unwrap_or(s).to_string()
    }
}

fn camelize(s: &str) -> String {
    s.split('_').map(|w| {
        let mut c = w.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    }).collect()
}

/// `:orders`, `'orders'` or `"orders"` as text.
fn sym(s: &str) -> Option<String> {
    let s = s.trim();
    s.strip_prefix(':').map(|r| r.trim_matches('"').to_string()).filter(|r| !r.is_empty() && r.chars().all(|c| is_ident(c) || c == '!' || c == '?')).or_else(|| str_lit(s))
}

/// `key: value` among a call's arguments.
fn option<'a>(args: &[&'a str], key: &str) -> Option<&'a str> {
    args.iter().find_map(|a| a.trim().strip_prefix(key).and_then(|r| r.trim_start().strip_prefix(':').filter(|r| !r.starts_with(':'))).or_else(|| a.trim().strip_prefix(&format!(":{key}")).and_then(|r| r.trim_start().strip_prefix("=>"))).map(str::trim))
}

fn sym_list(value: &str) -> Vec<String> {
    let inner = value.trim().trim_start_matches("%i[").trim_start_matches("%w[").trim_start_matches('[').trim_end_matches(']');
    if value.trim().starts_with('%') { inner.split_whitespace().map(String::from).collect() } else { split_top(inner, b',').iter().filter_map(|s| sym(s)).collect() }
}

struct Controllers<'a> {
    src: &'a Sources,
    root: String,
    cache: HashMap<String, Option<String>>,
}

impl Controllers<'_> {
    fn file(&mut self, controller: &str) -> Option<String> {
        let rel = if self.root.is_empty() { format!("app/controllers/{controller}_controller.rb") } else { format!("{}/app/controllers/{controller}_controller.rb", self.root) };
        self.cache.entry(controller.to_string()).or_insert_with(|| self.src.get(&rel).map(|_| rel.clone())).clone()
    }

    /// Guard-like `before_action`s that run for an action, from the controller and its application controller.
    fn auth(&mut self, controller: &str, action: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let base = controller.rsplit_once('/').map(|(ns, _)| format!("{ns}/application")).unwrap_or_default();
        for name in ["application".to_string(), base, controller.to_string()].iter().filter(|n| !n.is_empty()) {
            let Some(text) = self.file(name).and_then(|f| self.src.get(&f)) else { continue };
            for line in text.lines().map(str::trim) {
                let (skip, rest) = match line.strip_prefix("skip_before_action ").map(|r| (true, r)).or_else(|| line.strip_prefix("before_action ").map(|r| (false, r))) {
                    Some(found) => found,
                    None => continue,
                };
                let args = split_top(rest, b',');
                let Some(what) = args.first().and_then(|a| sym(a)).filter(|w| guards(w)) else { continue };
                let applies = match (option(&args, "only"), option(&args, "except")) {
                    (Some(only), _) => sym_list(only).iter().any(|a| a == action) || sym(only).is_some_and(|a| a == action),
                    (_, Some(except)) => !(sym_list(except).iter().any(|a| a == action) || sym(except).is_some_and(|a| a == action)),
                    _ => true,
                };
                if applies && skip {
                    out.retain(|o| *o != what);
                } else if applies && !out.contains(&what) {
                    out.push(what);
                }
            }
        }
        out
    }
}

const REST: &[(&str, &str, &str)] = &[("index", "GET", ""), ("create", "POST", ""), ("new", "GET", "/new"), ("edit", "GET", "/:id/edit"), ("show", "GET", "/:id"), ("update", "PATCH", "/:id"), ("update", "PUT", "/:id"), ("destroy", "DELETE", "/:id")];
const VERBS: &[&str] = &["get", "post", "put", "patch", "delete", "match", "root", "mount"];

struct Routes<'a> {
    src: &'a Sources,
    root: String,
    api_only: bool,
    controllers: Controllers<'a>,
    out: Vec<Endpoint>,
    /// `concern :commentable do … end`: its lines, read again under every resource that names it.
    concerns: HashMap<String, Vec<(u32, String)>>,
}

fn opens(line: &str) -> bool {
    line.ends_with(" do") || line.contains(" do |") || line.ends_with('{') && !line.contains('}')
}

fn closes(line: &str) -> bool {
    line == "end" || line.starts_with("end ") || line == "}"
}

impl Routes<'_> {
    fn emit(&mut self, method: &str, path: &str, controller: &str, action: &str, routes_file: &str, line: u32) {
        let (file, at) = match self.controllers.file(controller) {
            Some(file) => {
                let at = self.src.get(&file).and_then(|t| t.lines().position(|l| l.trim().strip_prefix("def ").is_some_and(|r| ident(r) == action))).map(|i| i as u32 + 1).unwrap_or(1);
                (file, at)
            }
            None => (routes_file.to_string(), line),
        };
        let auth = self.controllers.auth(controller, action);
        self.out.push(Endpoint { method: method.to_string(), path: join("", path), file, line: at, handler: format!("{controller}#{action}"), auth, ..Endpoint::default() });
    }

    fn read(&mut self, file: &str, stack: &mut Vec<Frame>) {
        let Some(text) = self.src.get(file) else { return };
        let lines: Vec<(u32, String)> = text.lines().enumerate().map(|(n, raw)| (n as u32 + 1, raw.split(" #").next().unwrap_or(raw).trim().to_string())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#')).collect();
        self.lines(file, &lines, stack);
    }

    /// The routes of concerns a resource names, under its frame.
    fn concerned(&mut self, names: &str, frame: &Frame, file: &str) {
        let names = if names.trim().starts_with(['[', '%']) { sym_list(names) } else { split_top(names, b',').iter().filter_map(|n| sym(n)).collect() };
        for name in names {
            if let Some(lines) = self.concerns.get(&name).cloned() {
                self.lines(file, &lines, &mut vec![Frame::default(), frame.clone()]);
            }
        }
    }

    fn lines(&mut self, file: &str, lines: &[(u32, String)], stack: &mut Vec<Frame>) {
        let mut skip_to = 0;
        for (i, (at, line)) in lines.iter().enumerate() {
            let (at, line) = (*at, line.as_str());
            if i < skip_to {
                continue;
            }
            if closes(line) {
                if stack.len() > 1 {
                    stack.pop();
                }
                continue;
            }
            let opens = opens(line);
            let top = stack.last().cloned().unwrap_or_default();
            let (word, rest) = line.split_once([' ', '(']).map(|(w, r)| (w, r.trim().trim_end_matches(')'))).unwrap_or((line, ""));
            let rest = rest.strip_suffix(" do").unwrap_or(rest);
            let rest = rest.split(" do |").next().unwrap_or(rest).trim();
            let args = split_top(rest, b',');
            let mut frame = top.clone();
            match word {
                "concern" => {
                    let mut depth = 0;
                    let end = lines[i..].iter().position(|(_, l)| {
                        depth += i32::from(self::opens(l)) - i32::from(closes(l));
                        depth <= 0
                    });
                    let end = end.map_or(lines.len(), |n| i + n);
                    if let Some(name) = args.first().and_then(|a| sym(a)) {
                        self.concerns.insert(name, lines.get(i + 1..end).unwrap_or_default().to_vec());
                    }
                    skip_to = end + 1;
                    continue;
                }
                "concerns" => {
                    self.concerned(rest, &top, file);
                    continue;
                }
                "shallow" => frame.shallow = true,
                "draw" => {
                    if let Some(name) = args.first().and_then(|a| sym(a)) {
                        let dir = if self.root.is_empty() { "config/routes".to_string() } else { format!("{}/config/routes", self.root) };
                        self.read(&format!("{dir}/{name}.rb"), stack);
                    }
                    continue;
                }
                "namespace" => {
                    let Some(name) = args.first().and_then(|a| sym(a)) else { continue };
                    let path = option(&args, "path").and_then(sym).unwrap_or_else(|| name.clone());
                    frame.path = join(top.nested.as_deref().unwrap_or(&top.path), &path);
                    frame.module = format!("{}{}/", top.module, option(&args, "module").and_then(sym).unwrap_or(name));
                    frame.scope = frame.path.clone();
                    frame.controller = None;
                    frame.member = None;
                    frame.nested = None;
                }
                "scope" => {
                    let positional = args.first().filter(|a| !a.contains(": ") && !a.contains("=>")).and_then(|a| sym(a));
                    if let Some(path) = option(&args, "path").and_then(sym).or(positional) {
                        frame.path = join(top.nested.as_deref().unwrap_or(&top.path), &path);
                        frame.scope = frame.path.clone();
                        frame.nested = None;
                    }
                    if let Some(module) = option(&args, "module").and_then(sym) {
                        frame.module = format!("{}{module}/", top.module);
                    }
                }
                "resources" | "resource" => {
                    let plural_form = word == "resources";
                    let names: Vec<String> = args.iter().take_while(|a| !a.contains(": ") && !a.contains("=>")).filter_map(|a| sym(a)).collect();
                    let only = option(&args, "only").map(sym_list);
                    let except = option(&args, "except").map(sym_list).unwrap_or_default();
                    let param = option(&args, "param").and_then(sym).unwrap_or_else(|| "id".to_string());
                    let shallow = top.shallow || option(&args, "shallow") == Some("true");
                    for name in &names {
                        let segment = option(&args, "path").and_then(sym).unwrap_or_else(|| name.clone());
                        let base = join(top.nested.as_deref().unwrap_or(&top.path), &segment);
                        // A shallow member doesn't repeat what it is nested in.
                        let own = if shallow && top.nested.is_some() && plural_form { join(&top.scope, &segment) } else { base.clone() };
                        let controller = format!("{}{}", top.module, option(&args, "controller").and_then(sym).unwrap_or_else(|| if plural_form { name.clone() } else { plural(name) }));
                        for (action, method, suffix) in REST {
                            let wanted = only.as_ref().is_none_or(|o| o.iter().any(|a| a == action)) && !except.iter().any(|a| a == action);
                            if !wanted || (!plural_form && *action == "index") || (self.api_only && ["new", "edit"].contains(action)) {
                                continue;
                            }
                            let suffix = if plural_form { suffix.replace(":id", &format!(":{param}")) } else { suffix.replace("/:id", "") };
                            let on = if suffix.starts_with("/:") { &own } else { &base };
                            self.emit(method, &format!("{on}{suffix}"), &controller, action, file, at);
                        }
                        frame.path = base.clone();
                        frame.controller = Some(controller);
                        frame.member = Some(if plural_form { format!("{own}/:{param}") } else { base.clone() });
                        frame.nested = Some(if plural_form { format!("{own}/:{}_{param}", singular(name)) } else { base });
                        frame.shallow = shallow;
                        if let Some(named) = option(&args, "concerns") {
                            self.concerned(named, &frame, file);
                        }
                    }
                }
                "member" => {
                    frame.path = top.member.clone().unwrap_or(top.path.clone());
                    frame.nested = None;
                }
                "collection" => frame.nested = None,
                w if VERBS.contains(&w) => {
                    self.verb(w, &args, &top, file, at);
                }
                _ => {}
            }
            if opens {
                stack.push(frame);
            }
        }
    }

    fn verb(&mut self, word: &str, args: &[&str], top: &Frame, file: &str, at: u32) {
        let Some(first) = args.first() else { return };
        if word == "mount" {
            let (app, path) = match first.split_once("=>") {
                Some((app, path)) => (app.trim(), str_lit(path.trim())),
                None => (first.trim(), option(args, "at").and_then(str_lit)),
            };
            if let Some(path) = path {
                self.out.push(Endpoint { method: "ANY".to_string(), path: join(&top.path, &path), file: file.to_string(), line: at, handler: app.to_string(), ..Endpoint::default() });
            }
            return;
        }
        let (name, arrow) = match first.split_once("=>") {
            Some((n, target)) => (n.trim(), str_lit(target.trim())),
            None => (first.trim(), None),
        };
        let target = option(args, "to").and_then(str_lit).or(arrow).or_else(|| (word == "root").then(|| str_lit(name)).flatten());
        let named = if word == "root" { Some(String::new()) } else { sym(name) };
        let Some(named) = named.filter(|n| !n.contains('#') || word == "root") else { return };
        let base = match option(args, "on").and_then(sym).as_deref() {
            Some("member") => top.member.clone().unwrap_or(top.path.clone()),
            Some("collection") => top.path.clone(),
            _ => top.nested.clone().unwrap_or(top.path.clone()),
        };
        let path = if word == "root" { top.path.clone() } else { join(&base, &named) };
        let (controller, action) = match &target {
            Some(t) => match t.split_once('#') {
                Some((c, a)) => (format!("{}{c}", top.module), a.to_string()),
                None => return,
            },
            None => match (&top.controller, named.trim_matches('/').rsplit_once('/')) {
                (Some(c), _) => (c.clone(), named.trim_matches('/').replace('/', "_")),
                (None, Some((c, a))) => (format!("{}{c}", top.module), a.to_string()),
                (None, None) => return,
            },
        };
        let methods: Vec<String> = match word {
            "match" => option(args, "via").map(|v| if v.trim().starts_with(['[', '%']) { sym_list(v) } else { sym(v).into_iter().collect() }).unwrap_or_default().iter().map(|m| if m == "all" { "ANY".to_string() } else { m.to_uppercase() }).collect(),
            "root" => vec!["GET".to_string()],
            w => vec![w.to_uppercase()],
        };
        for m in methods {
            self.emit(&m, &path, &controller, &action, file, at);
        }
    }
}

fn schema_tables(text: &str) -> Vec<(String, u32, u32)> {
    let mut out: Vec<(String, u32, u32)> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let t = line.trim();
        if let Some(name) = t.strip_prefix("create_table ").and_then(|r| split_top(r, b',').first().and_then(|a| str_lit(a))) {
            out.push((name, n as u32 + 1, 0));
        } else if t.starts_with("t.") && !t.starts_with("t.index")
            && let Some(last) = out.last_mut()
        {
            last.2 += 1;
        }
    }
    out
}

fn models(src: &Sources, root: &str, out: &mut Found) {
    let prefix = if root.is_empty() { String::new() } else { format!("{root}/") };
    let schema_file = format!("{prefix}db/schema.rb");
    let schema = src.get(&schema_file).map(schema_tables).unwrap_or_default();
    let mut seen: Vec<String> = Vec::new();
    for (rel, text) in src.of(&["rb"]).filter(|(rel, _)| rel.starts_with(&format!("{prefix}app/models/"))) {
        let Some((n, class)) = text.lines().enumerate().find_map(|(n, l)| {
            let rest = l.trim().strip_prefix("class ")?;
            let (name, parent) = rest.split_once('<')?;
            (parent.contains("Record") || parent.contains("ActiveRecord::Base")).then(|| (n, name.trim().rsplit("::").next().unwrap_or_default().to_string()))
        }) else {
            continue;
        };
        if text.contains("self.abstract_class = true") {
            continue;
        }
        let table = text.lines().find_map(|l| l.trim().strip_prefix("self.table_name").map(|r| r.trim_start_matches([' ', '=']))).and_then(str_lit).unwrap_or_else(|| plural(&snake(&class)));
        let mut relations: Vec<Relation> = Vec::new();
        for line in text.lines().map(str::trim) {
            let Some((kind, rest)) = [("belongs_to ", RelationKind::BelongsTo), ("has_many ", RelationKind::HasMany), ("has_one ", RelationKind::HasOne), ("has_and_belongs_to_many ", RelationKind::ManyToMany)].into_iter().find_map(|(k, kind)| line.strip_prefix(k).map(|r| (kind, r))) else { continue };
            let args = split_top(rest, b',');
            let Some(name) = args.first().and_then(|a| sym(a)) else { continue };
            let target = option(&args, "class_name").and_then(str_lit).map(|c| c.rsplit("::").next().unwrap_or_default().to_string()).unwrap_or_else(|| camelize(&if kind == RelationKind::HasMany || kind == RelationKind::ManyToMany { singular(&name) } else { name }));
            if !relations.iter().any(|r| r.to == target) {
                relations.push(Relation { to: target, kind });
            }
        }
        let columns = schema.iter().find(|(name, _, _)| *name == table).map(|(_, _, c)| *c).unwrap_or(0);
        seen.push(table.clone());
        out.frameworks.insert("ActiveRecord");
        out.tables.push(Table { name: table, entity: class, file: rel.to_string(), line: n as u32 + 1, columns, relations });
    }
    for (name, line, columns) in schema {
        if !seen.contains(&name) && !["schema_migrations", "ar_internal_metadata"].contains(&name.as_str()) {
            out.tables.push(Table { name: name.clone(), entity: name, file: schema_file.clone(), line, columns, relations: Vec::new() });
        }
    }
}

fn jobs_and_calls(rel: &str, text: &str, out: &mut Found) {
    let mut class = String::new();
    for (n, line) in text.lines().enumerate() {
        let t = line.trim();
        let at = n as u32 + 1;
        if let Some(rest) = t.strip_prefix("class ") {
            class = rest.split(['<', ' ']).next().unwrap_or_default().to_string();
            if rest.contains("< ApplicationJob") || rest.contains("< ActiveJob::Base") {
                out.jobs.push(Job { name: class.clone(), kind: JobKind::Task, schedule: None, file: rel.to_string(), line: at });
            }
        }
        if (t == "include Sidekiq::Worker" || t == "include Sidekiq::Job") && !class.is_empty() {
            out.jobs.push(Job { name: class.clone(), kind: JobKind::Task, schedule: None, file: rel.to_string(), line: at });
        }
        if let Some(when) = t.strip_prefix("every ").filter(|_| file_name(rel) == "schedule.rb") {
            let what = text.lines().skip(n + 1).take(4).map(str::trim).find(|l| ["runner ", "rake ", "command "].iter().any(|k| l.starts_with(k))).and_then(|l| strings(l).into_iter().next()).unwrap_or_else(|| "schedule".to_string());
            out.jobs.push(Job { name: what, kind: JobKind::Cron, schedule: Some(when.trim_end_matches(" do").to_string()), file: rel.to_string(), line: at });
        }
        for (marker, via, kind) in [("Net::HTTP", "Net::HTTP", CallKind::Http), ("Faraday.", "Faraday", CallKind::Http), ("HTTParty.", "HTTParty", CallKind::Http), ("RestClient.", "RestClient", CallKind::Http), ("Typhoeus.", "Typhoeus", CallKind::Http), ("Aws::SQS::Client.new", "aws sqs", CallKind::Queue), ("Bunny.new", "rabbitmq", CallKind::Queue)] {
            if t.contains(marker) && !t.starts_with('#') && !t.starts_with("require") {
                out.call(ExternalCall { kind, via: via.to_string(), target: host_in(t), file: rel.to_string(), line: at });
            }
        }
    }
}

pub(crate) fn draft(src: &Sources, out: &mut Found) {
    let roots: Vec<String> = src.of(&["rb"]).filter(|(rel, _)| rel.ends_with("config/routes.rb")).map(|(rel, _)| rel.trim_end_matches("config/routes.rb").trim_end_matches('/').to_string()).collect();
    for root in roots {
        let prefix = if root.is_empty() { String::new() } else { format!("{root}/") };
        let api_only = src.get(&format!("{prefix}config/application.rb")).is_some_and(|t| t.contains("api_only = true"));
        let mut routes = Routes { src, root: root.clone(), api_only, controllers: Controllers { src, root: root.clone(), cache: HashMap::new() }, out: Vec::new(), concerns: HashMap::new() };
        routes.read(&format!("{prefix}config/routes.rb"), &mut vec![Frame::default()]);
        if !routes.out.is_empty() {
            out.frameworks.insert("Rails");
        }
        out.endpoints.append(&mut routes.out);
        models(src, &root, out);
    }
    for (rel, text) in src.of(&["rb"]) {
        if !super::is_test(rel) {
            jobs_and_calls(rel, text, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scan;
    use tl_core::domains::{JobKind, Relation, RelationKind};

    #[test]
    fn rails_routes_with_namespaces_resources_and_members() {
        let found = scan(&[
            ("config/application.rb", "module Shop\n  class Application < Rails::Application\n    config.api_only = true\n  end\nend\n"),
            (
                "config/routes.rb",
                "Rails.application.routes.draw do\n  root to: 'home#index'\n  get '/health', to: 'health#show'\n  namespace :api do\n    namespace :v1 do\n      resources :orders, only: [:index, :show, :create] do\n        member do\n          post :cancel\n        end\n        get :recent, on: :collection\n        resources :lines, only: %i[index]\n      end\n      resource :profile, only: [:show, :update]\n    end\n  end\n  scope '/admin', module: 'backoffice' do\n    match 'reports', to: 'reports#index', via: [:get, :post]\n  end\n  mount Sidekiq::Web => '/sidekiq'\n  draw :legacy\nend\n",
            ),
            ("config/routes/legacy.rb", "get 'pages/about'\n"),
            ("app/controllers/application_controller.rb", "class ApplicationController < ActionController::API\n  before_action :authenticate_user!\nend\n"),
            ("app/controllers/api/v1/orders_controller.rb", "class Api::V1::OrdersController < ApplicationController\n  skip_before_action :authenticate_user!, only: [:index]\n  before_action :require_admin, only: :cancel\n\n  def index\n  end\n\n  def show\n  end\n\n  def cancel\n  end\nend\n"),
        ]);
        let mut rows: Vec<String> = found.endpoints.iter().map(|e| format!("{} {} {}:{} {} [{}]", e.method, e.path, e.file, e.line, e.handler, e.auth.join(","))).collect();
        rows.sort();
        assert_eq!(
            rows,
            vec![
                "ANY /sidekiq config/routes.rb:19 Sidekiq::Web []",
                "GET / config/routes.rb:2 home#index [authenticate_user!]",
                "GET /admin/reports config/routes.rb:17 backoffice/reports#index [authenticate_user!]",
                "GET /api/v1/orders app/controllers/api/v1/orders_controller.rb:5 api/v1/orders#index []",
                "GET /api/v1/orders/:id app/controllers/api/v1/orders_controller.rb:8 api/v1/orders#show [authenticate_user!]",
                "GET /api/v1/orders/:order_id/lines config/routes.rb:11 api/v1/lines#index [authenticate_user!]",
                "GET /api/v1/orders/recent app/controllers/api/v1/orders_controller.rb:1 api/v1/orders#recent [authenticate_user!]",
                "GET /api/v1/profile config/routes.rb:13 api/v1/profiles#show [authenticate_user!]",
                "GET /health config/routes.rb:3 health#show [authenticate_user!]",
                "GET /pages/about config/routes/legacy.rb:1 pages#about [authenticate_user!]",
                "PATCH /api/v1/profile config/routes.rb:13 api/v1/profiles#update [authenticate_user!]",
                "POST /admin/reports config/routes.rb:17 backoffice/reports#index [authenticate_user!]",
                "POST /api/v1/orders app/controllers/api/v1/orders_controller.rb:1 api/v1/orders#create [authenticate_user!]",
                "POST /api/v1/orders/:id/cancel app/controllers/api/v1/orders_controller.rb:11 api/v1/orders#cancel [authenticate_user!,require_admin]",
                "PUT /api/v1/profile config/routes.rb:13 api/v1/profiles#update [authenticate_user!]",
            ]
        );
        assert_eq!(found.frameworks, vec!["Rails"]);
    }

    #[test]
    fn active_record_models_schema_and_jobs() {
        let found = scan(&[
            ("config/routes.rb", "Rails.application.routes.draw do\nend\n"),
            ("app/models/order.rb", "class Order < ApplicationRecord\n  belongs_to :customer\n  has_many :order_lines, dependent: :destroy\n  has_one :invoice, class_name: 'Billing::Invoice'\n  has_and_belongs_to_many :tags\nend\n"),
            ("app/models/legacy_user.rb", "class LegacyUser < ApplicationRecord\n  self.table_name = 'users_old'\nend\n"),
            ("db/schema.rb", "ActiveRecord::Schema.define do\n  create_table \"orders\", force: :cascade do |t|\n    t.integer \"customer_id\"\n    t.decimal \"total\"\n    t.index [\"customer_id\"]\n  end\n  create_table \"orders_tags\", id: false do |t|\n    t.integer \"order_id\"\n  end\nend\n"),
            ("app/jobs/digest_job.rb", "class DigestJob < ApplicationJob\n  def perform\n    Faraday.post('https://hooks.partner.example/digest')\n  end\nend\n"),
            ("config/schedule.rb", "every 1.day, at: '4:30 am' do\n  runner \"DigestJob.perform_later\"\nend\n"),
        ]);
        let t = |entity: &str| found.tables.iter().find(|t| t.entity == entity).unwrap_or_else(|| panic!("{entity} in {:?}", found.tables)).clone();
        let rel = |to: &str, kind| Relation { to: to.to_string(), kind };
        assert_eq!((t("Order").name, t("Order").columns), ("orders".to_string(), 2));
        assert_eq!(t("Order").relations, vec![rel("Customer", RelationKind::BelongsTo), rel("OrderLine", RelationKind::HasMany), rel("Invoice", RelationKind::HasOne), rel("Tag", RelationKind::ManyToMany)]);
        assert_eq!(t("LegacyUser").name, "users_old");
        assert_eq!((t("orders_tags").file, t("orders_tags").columns), ("db/schema.rb".to_string(), 1));
        let jobs: Vec<(String, JobKind, Option<String>)> = found.jobs.iter().map(|j| (j.name.clone(), j.kind, j.schedule.clone())).collect();
        assert_eq!(jobs, vec![("DigestJob".to_string(), JobKind::Task, None), ("DigestJob.perform_later".to_string(), JobKind::Cron, Some("1.day, at: '4:30 am'".to_string()))]);
        assert_eq!(found.calls.iter().map(|c| (c.via.as_str(), c.target.as_deref())).collect::<Vec<_>>(), vec![("Faraday", Some("hooks.partner.example"))]);
    }
}
