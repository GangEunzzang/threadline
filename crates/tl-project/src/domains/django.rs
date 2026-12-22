//! Django and Django REST framework: `urls.py` files, what they include, and the views and viewsets behind them.

use super::python::{angle_params, guards, imports, positional, Import, Modules};
use super::text::*;
use super::{dir_of, Found, Sources};
use std::collections::HashMap;
use tl_core::domains::Endpoint;

#[derive(Clone, Debug)]
enum Target {
    /// `include("polls.urls")` or `include(module.urls)`: another URL file.
    Module(String),
    /// `include(router.urls)`: a DRF router of this file.
    Router(String),
    View(String),
}

#[derive(Clone, Debug)]
struct Pattern {
    route: String,
    target: Target,
    line: u32,
}

#[derive(Clone, Debug)]
struct Registered {
    router: String,
    prefix: String,
    viewset: String,
    line: u32,
}

#[derive(Default)]
struct UrlFile {
    imports: HashMap<String, Import>,
    patterns: Vec<Pattern>,
    registered: Vec<Registered>,
    /// Routers added to `urlpatterns` whole: `urlpatterns += router.urls`.
    spread: Vec<String>,
}

/// `<int:pk>` and `(?P<pk>\d+)` as `{pk}`, without the regex anchors.
fn route_path(route: &str) -> String {
    let mut out = String::new();
    let mut rest = route.trim_start_matches('^').trim_end_matches('$');
    while let Some(open) = rest.find("(?P<") {
        out.push_str(&rest[..open]);
        let Some((_, end)) = balanced(rest, open) else { break };
        let name: String = rest[open + 4..].chars().take_while(|c| *c != '>').collect();
        out.push_str(&format!("{{{name}}}"));
        rest = &rest[end..];
    }
    out.push_str(rest);
    angle_params(&out.replace("/?", "/"))
}

fn parse(text: &str) -> UrlFile {
    let mut file = UrlFile { imports: imports(text), ..UrlFile::default() };
    let starts = line_starts(text);
    for at in words(text, ".register(") {
        let Some((inner, _)) = balanced(text, at + 9) else { continue };
        let args = split_top(inner, b',');
        let (Some(prefix), Some(viewset)) = (args.first().and_then(|p| str_lit(p)), args.get(1).filter(|v| positional(v))) else { continue };
        file.registered.push(Registered { router: last_ident(name_before(text, at)).to_string(), prefix, viewset: viewset.to_string(), line: line_at(&starts, at) });
    }
    // Lists of patterns kept in a variable and included by name: `api_urls = [...]`, `include(api_urls)`.
    let lists: Vec<(String, usize, usize)> = starts
        .iter()
        .filter_map(|start| {
            let line = text[*start..].lines().next()?;
            let name = ident(line);
            let rest = line[name.len()..].trim_start().strip_prefix('=')?.trim_start();
            let open = start + (line.len() - rest.len());
            (rest.starts_with('[') && !name.is_empty() && name != "urlpatterns").then(|| balanced(text, open).map(|(_, end)| (name.to_string(), open, end))).flatten()
        })
        .collect();
    struct Call {
        at: usize,
        end: usize,
        route: String,
        /// What the call includes: a list by name, or its own inline list.
        list: Option<String>,
        inline: bool,
        target: Option<Target>,
    }
    let mut calls: Vec<Call> = Vec::new();
    let mut found: Vec<(usize, &str)> = ["path(", "re_path(", "url("].iter().flat_map(|m| words(text, m).map(move |at| (at, *m))).collect();
    found.sort();
    for (at, marker) in found {
        let Some((inner, end)) = balanced(text, at + marker.len() - 1) else { continue };
        let args = split_top(inner, b',');
        let Some(route) = args.first().and_then(|r| str_lit(r)) else { continue };
        let Some(view) = args.get(1).copied() else { continue };
        let mut call = Call { at, end, route, list: None, inline: false, target: None };
        if let Some(open) = view.strip_prefix("include").map(str::trim_start).filter(|r| r.starts_with('(')).and_then(|_| view.find('(')) {
            let Some((included, _)) = balanced(view, open) else { continue };
            let first = split_top(included, b',').first().copied().unwrap_or_default().trim();
            let first = first.strip_prefix('(').map(|f| split_top(f.trim_end_matches(')'), b',').first().copied().unwrap_or(f)).unwrap_or(first).trim();
            if first.starts_with('[') {
                call.inline = true;
            } else if lists.iter().any(|(name, _, _)| name == first) {
                call.list = Some(first.to_string());
            } else {
                call.target = Some(match str_lit(first) {
                    Some(module) => Target::Module(module),
                    None => match first.strip_suffix(".urls") {
                        Some(name) if file.registered.iter().any(|r| r.router == name) => Target::Router(name.to_string()),
                        Some(name) => Target::Module(format!("{name}.urls")),
                        None => Target::Module(first.to_string()),
                    },
                });
            }
        } else {
            call.target = Some(Target::View(view.to_string()));
        }
        calls.push(call);
    }
    /// Every prefix the place at `at` is reached under inside its file.
    fn above(at: usize, calls: &[Call], lists: &[(String, usize, usize)], depth: u8) -> Vec<String> {
        if depth > 6 {
            return vec![String::new()];
        }
        if let Some(parent) = calls.iter().filter(|c| c.inline && c.at < at && at < c.end).max_by_key(|c| c.at) {
            return above(parent.at, calls, lists, depth + 1).into_iter().map(|p| format!("{p}{}", parent.route)).collect();
        }
        let Some((name, _, _)) = lists.iter().find(|(_, start, end)| *start < at && at < *end) else { return vec![String::new()] };
        let mut out: Vec<String> = Vec::new();
        for includer in calls.iter().filter(|c| c.list.as_deref() == Some(name.as_str())) {
            for p in above(includer.at, calls, lists, depth + 1) {
                let full = format!("{p}{}", includer.route);
                if !out.contains(&full) && out.len() < 8 {
                    out.push(full);
                }
            }
        }
        if out.is_empty() { vec![String::new()] } else { out }
    }
    for call in &calls {
        let Some(target) = &call.target else { continue };
        for prefix in above(call.at, &calls, &lists, 0) {
            file.patterns.push(Pattern { route: format!("{prefix}{}", call.route), target: target.clone(), line: line_at(&starts, call.at) });
        }
    }
    for line in text.lines().filter(|l| l.contains("urlpatterns") && l.contains(".urls")) {
        for (i, _) in line.match_indices(".urls") {
            let name = last_ident(name_before(line, i));
            if file.registered.iter().any(|r| r.router == name) && !line.contains("include(") {
                file.spread.push(name.to_string());
            }
        }
    }
    file
}

/// A class or function as its file defines it.
struct Defined<'a> {
    file: usize,
    line: u32,
    /// The line it starts on and the lines of its body.
    head: &'a str,
    body: Vec<&'a str>,
    /// Decorator lines right above it.
    above: Vec<&'a str>,
}

fn define<'a>(text: &'a str, name: &str, file: usize) -> Option<Defined<'a>> {
    let lines: Vec<&str> = text.lines().collect();
    let at = lines.iter().position(|l| {
        let t = l.trim_start();
        ["class ", "def ", "async def "].iter().any(|k| t.strip_prefix(k).is_some_and(|rest| ident(rest) == name))
    })?;
    let indent = lines[at].len() - lines[at].trim_start().len();
    let body: Vec<&str> = lines[at + 1..].iter().take_while(|l| l.trim().is_empty() || l.len() - l.trim_start().len() > indent).copied().collect();
    let above: Vec<&str> = lines[..at].iter().rev().take_while(|l| l.trim_start().starts_with('@') || l.trim_start().starts_with(')') || l.trim().ends_with(',')).copied().collect();
    Some(Defined { file, line: at as u32 + 1, head: lines[at], body, above })
}

const GENERIC: &[(&str, &[&str])] = &[
    ("ListCreateAPIView", &["GET", "POST"]),
    ("RetrieveUpdateDestroyAPIView", &["GET", "PUT", "PATCH", "DELETE"]),
    ("RetrieveUpdateAPIView", &["GET", "PUT", "PATCH"]),
    ("RetrieveDestroyAPIView", &["GET", "DELETE"]),
    ("ListAPIView", &["GET"]),
    ("RetrieveAPIView", &["GET"]),
    ("CreateAPIView", &["POST"]),
    ("UpdateAPIView", &["PUT", "PATCH"]),
    ("DestroyAPIView", &["DELETE"]),
    ("ListView", &["GET"]),
    ("DetailView", &["GET"]),
    ("TemplateView", &["GET"]),
    ("CreateView", &["GET", "POST"]),
    ("UpdateView", &["GET", "POST"]),
    ("DeleteView", &["GET", "POST"]),
    ("FormView", &["GET", "POST"]),
    ("RedirectView", &["GET"]),
];

/// Who may call a view and the serializer it uses, from its decorators and class attributes.
fn hints(d: &Defined) -> (Vec<String>, Option<String>) {
    let mut auth: Vec<String> = Vec::new();
    let mut push = |a: String| {
        if !a.is_empty() && !auth.contains(&a) {
            auth.push(a);
        }
    };
    for line in &d.above {
        let name = line.trim_start().trim_start_matches('@').split('(').next().unwrap_or_default().trim();
        if name == "permission_classes" {
            split_top(line.split_once('(').map(|(_, r)| r).unwrap_or_default().trim_matches(['(', ')', '[', ']', ' ']), b',').iter().for_each(|p| push(last_ident(p).to_string()));
        } else if guards(last_ident(name)) && !["require_http_methods", "require_GET", "require_POST", "require_safe"].contains(&name) {
            push(name.to_string());
        }
    }
    let bases = d.head.split_once('(').map(|(_, b)| b).unwrap_or_default();
    for base in bases.split(',').map(|b| last_ident(b.trim_end_matches([')', ':']))) {
        if base.ends_with("RequiredMixin") {
            push(base.to_string());
        }
    }
    let mut serializer = None;
    for line in d.body.iter().map(|l| l.trim()) {
        if let Some(rest) = line.strip_prefix("permission_classes") {
            rest.trim_start_matches([' ', '=']).trim_matches(['(', ')', '[', ']', ' ']).split(',').for_each(|p| push(last_ident(p).to_string()));
        } else if let Some(rest) = line.strip_prefix("serializer_class") {
            serializer = Some(last_ident(rest.trim_start_matches([' ', '='])).to_string()).filter(|s| !s.is_empty());
        }
    }
    (auth, serializer)
}

fn defined_methods(d: &Defined) -> Vec<String> {
    let indent = d.body.iter().find(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).unwrap_or(4);
    let mut out = Vec::new();
    for l in d.body.iter().filter(|l| l.len() - l.trim_start().len() == indent) {
        let t = l.trim_start();
        let name = t.strip_prefix("async def ").or_else(|| t.strip_prefix("def ")).map(ident).unwrap_or_default();
        if ["get", "post", "put", "patch", "delete", "head", "options"].contains(&name) {
            out.push(name.to_uppercase());
        }
    }
    out
}

/// The methods a view answers: a function's decorators, or a class's own methods and generic bases.
fn view_methods(d: &Defined) -> Vec<String> {
    if !d.head.trim_start().starts_with("class ") {
        for line in &d.above {
            let t = line.trim_start();
            if t.starts_with("@api_view") || t.starts_with("@require_http_methods") {
                let found: Vec<String> = strings(t).iter().map(|s| s.to_uppercase()).collect();
                if !found.is_empty() {
                    return found;
                }
            }
            for (decorator, method) in [("@require_GET", "GET"), ("@require_POST", "POST"), ("@require_safe", "GET")] {
                if t.starts_with(decorator) {
                    return vec![method.to_string()];
                }
            }
        }
        return vec![if d.above.iter().any(|l| l.contains("@api_view")) { "GET".to_string() } else { "ANY".to_string() }];
    }
    let mut out = defined_methods(d);
    let bases = d.head.split_once('(').map(|(_, b)| b).unwrap_or_default();
    for base in bases.split(',').map(|b| last_ident(b.trim_end_matches([')', ':']))) {
        if let Some((_, methods)) = GENERIC.iter().find(|(name, _)| *name == base) {
            for m in *methods {
                if !out.iter().any(|o| o == m) {
                    out.push(m.to_string());
                }
            }
        }
    }
    if out.is_empty() {
        out.push("ANY".to_string());
    }
    out.sort_by_key(|m| tl_core::domains::method_rank(m));
    out
}

/// A viewset's routes below its prefix: (method, path suffix, action).
fn viewset_routes(d: &Defined) -> Vec<(String, String, String)> {
    let bases = d.head.split_once('(').map(|(_, b)| b).unwrap_or_default();
    let has = |word: &str| bases.contains(word);
    let own: Vec<&str> = d.body.iter().filter_map(|l| l.trim_start().strip_prefix("def ").or_else(|| l.trim_start().strip_prefix("async def ")).map(ident)).collect();
    let lookup = d.body.iter().find_map(|l| l.trim().strip_prefix("lookup_field").map(|r| strings(r).first().cloned().unwrap_or_default())).filter(|l| !l.is_empty()).unwrap_or_else(|| "pk".to_string());
    let detail = format!("{{{lookup}}}/");
    let mut out: Vec<(String, String, String)> = Vec::new();
    let model = has("ModelViewSet") && !has("ReadOnlyModelViewSet");
    let read = has("ReadOnlyModelViewSet");
    let all = [("list", "GET", ""), ("create", "POST", ""), ("retrieve", "GET", detail.as_str()), ("update", "PUT", detail.as_str()), ("partial_update", "PATCH", detail.as_str()), ("destroy", "DELETE", detail.as_str())];
    for (action, method, suffix) in all {
        let mixin = match action {
            "list" => "ListModelMixin",
            "create" => "CreateModelMixin",
            "retrieve" => "RetrieveModelMixin",
            "update" | "partial_update" => "UpdateModelMixin",
            _ => "DestroyModelMixin",
        };
        if model || (read && ["list", "retrieve"].contains(&action)) || has(mixin) || own.contains(&action) {
            out.push((method.to_string(), suffix.to_string(), action.to_string()));
        }
    }
    for (i, line) in d.body.iter().enumerate() {
        let t = line.trim_start();
        let Some(args) = t.strip_prefix("@action").and_then(|r| r.find('(').and_then(|open| balanced(r, open))).map(|(inner, _)| inner) else { continue };
        let args = split_top(args, b',');
        let Some(name) = d.body[i + 1..].iter().find_map(|l| l.trim_start().strip_prefix("def ").or_else(|| l.trim_start().strip_prefix("async def ")).map(ident)) else { continue };
        let on_one = kwarg(&args, "detail").is_some_and(|v| v.trim() == "True");
        let url = kwarg(&args, "url_path").and_then(str_lit).unwrap_or_else(|| name.to_string());
        let methods: Vec<String> = kwarg(&args, "methods").map(|m| strings(m).iter().map(|s| s.to_uppercase()).collect()).unwrap_or_else(|| vec!["GET".to_string()]);
        for m in methods {
            out.push((m, format!("{}{url}/", if on_one { detail.as_str() } else { "" }), name.to_string()));
        }
    }
    out
}

struct Project<'a> {
    files: Vec<&'a str>,
    texts: Vec<&'a str>,
    modules: Modules,
    urls: HashMap<usize, UrlFile>,
}

impl<'a> Project<'a> {
    /// The file and definition a name means in a file, following imports and `views.Name`.
    fn locate(&self, from: usize, expr: &str, imports: &HashMap<String, Import>) -> Option<Defined<'a>> {
        let expr = expr.split(".as_view").next().unwrap_or(expr).trim();
        let (head, name) = expr.rsplit_once('.').map(|(h, n)| (Some(h), n)).unwrap_or((None, expr));
        let module = match head {
            Some(h) => {
                let base = match imports.get(h.split('.').next().unwrap_or(h)) {
                    Some(Import { module, name: Some(n) }) => format!("{module}{}{n}", if module.ends_with('.') { "" } else { "." }),
                    Some(Import { module, name: None }) => module.clone(),
                    None => h.to_string(),
                };
                self.modules.find(&base, self.files[from], &self.files)
            }
            None => match imports.get(name) {
                Some(Import { module, .. }) => self.modules.find(module, self.files[from], &self.files),
                None => Some(from),
            },
        };
        let original = head.is_none().then(|| imports.get(name).and_then(|i| i.name.clone())).flatten().unwrap_or_else(|| name.to_string());
        if let Some(found) = module.and_then(|m| define(self.texts[m], &original, m)) {
            return Some(found);
        }
        let app = dir_of(self.files[from]);
        (0..self.files.len()).filter(|i| self.files[*i].starts_with(app) && !super::is_test(self.files[*i])).find_map(|i| define(self.texts[i], &original, i))
    }

    /// Every prefix a URL file is reached under.
    fn prefixes(&self, file: usize, seen: &mut Vec<usize>) -> Vec<String> {
        if seen.contains(&file) {
            return vec![String::new()];
        }
        seen.push(file);
        let mut out = Vec::new();
        for (i, urls) in &self.urls {
            for p in &urls.patterns {
                let Target::Module(module) = &p.target else { continue };
                let resolved = self.modules.find(module, self.files[*i], &self.files).or_else(|| {
                    let (head, tail) = module.split_once('.')?;
                    let import = urls.imports.get(head)?;
                    let base = match &import.name {
                        Some(n) => format!("{}{}{n}", import.module, if import.module.ends_with('.') { "" } else { "." }),
                        None => import.module.clone(),
                    };
                    self.modules.find(&format!("{base}.{tail}"), self.files[*i], &self.files)
                });
                if resolved == Some(file) {
                    for above in self.prefixes(*i, seen) {
                        let full = format!("{above}{}", p.route);
                        if !out.contains(&full) && out.len() < 6 {
                            out.push(full);
                        }
                    }
                }
            }
        }
        seen.pop();
        if out.is_empty() {
            out.push(String::new());
        }
        out
    }
}

pub(crate) fn draft(src: &Sources, out: &mut Found) {
    let all: Vec<(&str, &str)> = src.of(&["py"]).collect();
    let url_files: Vec<usize> = (0..all.len()).filter(|i| all[*i].1.contains("urlpatterns") && !super::test_code(all[*i].0, all[*i].1)).collect();
    if url_files.is_empty() {
        return;
    }
    let files: Vec<&str> = all.iter().map(|(rel, _)| *rel).collect();
    let project = Project { modules: Modules::new(&files), urls: url_files.iter().map(|i| (*i, parse(all[*i].1))).collect(), texts: all.iter().map(|(_, text)| *text).collect(), files };
    let mut found = false;
    let mut order: Vec<&usize> = project.urls.keys().collect();
    order.sort();
    for i in order {
        let urls = &project.urls[i];
        let prefixes = project.prefixes(*i, &mut Vec::new());
        let mut emit = |methods: Vec<String>, tail: &str, d: &Defined, handler: String, fallback_line: u32| {
            let (auth, serializer) = hints(d);
            for prefix in &prefixes {
                let path = join("", &route_path(&format!("{prefix}{tail}")));
                for method in &methods {
                    let body = ["POST", "PUT", "PATCH"].contains(&method.as_str());
                    out.endpoints.push(Endpoint {
                        method: method.clone(),
                        path: path.clone(),
                        file: project.files[d.file].to_string(),
                        line: if d.line > 0 { d.line } else { fallback_line },
                        handler: handler.clone(),
                        auth: auth.clone(),
                        request: serializer.clone().filter(|_| body),
                        response: serializer.clone(),
                        // The Django app the view lives in names its domain when its folder is called `api` or `core`.
                        tags: vec![super::file_name(dir_of(project.files[d.file])).to_string()].into_iter().filter(|t| !t.is_empty()).collect(),
                        ..Endpoint::default()
                    });
                }
            }
            found = true;
        };
        for p in &urls.patterns {
            match &p.target {
                Target::View(view) => {
                    if let Some(d) = project.locate(*i, view, &urls.imports) {
                        let name = last_ident(view.split(".as_view").next().unwrap_or(view)).to_string();
                        emit(view_methods(&d), &p.route, &d, name, p.line);
                    }
                }
                Target::Router(router) => {
                    for reg in urls.registered.iter().filter(|r| r.router == *router) {
                        if let Some(d) = project.locate(*i, &reg.viewset, &urls.imports) {
                            for (method, suffix, action) in viewset_routes(&d) {
                                emit(vec![method], &format!("{}{}/{suffix}", p.route, reg.prefix.trim_matches('/')), &d, format!("{}.{action}", last_ident(&reg.viewset)), reg.line);
                            }
                        }
                    }
                }
                Target::Module(_) => {}
            }
        }
        for router in &urls.spread {
            for reg in urls.registered.iter().filter(|r| r.router == *router) {
                if let Some(d) = project.locate(*i, &reg.viewset, &urls.imports) {
                    for (method, suffix, action) in viewset_routes(&d) {
                        emit(vec![method], &format!("{}/{suffix}", reg.prefix.trim_matches('/')), &d, format!("{}.{action}", last_ident(&reg.viewset)), reg.line);
                    }
                }
            }
        }
    }
    if found {
        out.frameworks.insert("Django");
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scan;
    use super::*;

    #[test]
    fn reads_django_routes() {
        assert_eq!(route_path(r"^articles/(?P<year>[0-9]{4})/$"), "articles/{year}/");
        assert_eq!(route_path("<int:pk>/results/"), "{pk}/results/");
    }

    #[test]
    fn django_urls_views_and_drf_viewsets() {
        let found = scan(&[
            ("requirements.txt", "django\ndjangorestframework\n"),
            ("mysite/urls.py", "from django.urls import include, path\n\nurlpatterns = [\n    path(\"polls/\", include(\"polls.urls\")),\n    path(\"api/\", include(\"shop.urls\")),\n]\n"),
            ("polls/urls.py", "from django.urls import path\nfrom . import views\n\nurlpatterns = [\n    path(\"\", views.IndexView.as_view(), name=\"index\"),\n    path(\"<int:question_id>/vote/\", views.vote, name=\"vote\"),\n]\n"),
            (
                "polls/views.py",
                "from django.views import generic\n\nclass IndexView(LoginRequiredMixin, generic.ListView):\n    template_name = \"polls/index.html\"\n\n\n@login_required\n@require_http_methods([\"POST\"])\ndef vote(request, question_id):\n    ...\n",
            ),
            ("shop/urls.py", "from django.urls import include, path\nfrom rest_framework import routers\nfrom .views import OrderViewSet, PingView\n\nrouter = routers.DefaultRouter()\nrouter.register(r\"orders\", OrderViewSet, basename=\"order\")\n\nurlpatterns = [\n    path(\"v1/\", include(router.urls)),\n    path(\"ping/\", PingView.as_view()),\n]\n"),
            (
                "shop/views.py",
                "from rest_framework import viewsets\n\nclass OrderViewSet(viewsets.ReadOnlyModelViewSet):\n    serializer_class = OrderSerializer\n    permission_classes = [IsAuthenticated]\n\n    @action(detail=True, methods=[\"post\"])\n    def cancel(self, request, pk=None):\n        ...\n\n\nclass PingView(APIView):\n    def get(self, request):\n        ...\n",
            ),
        ]);
        let mut rows: Vec<String> = found.endpoints.iter().map(|e| format!("{} {} {}:{} {}", e.method, e.path, e.file, e.line, e.handler)).collect();
        rows.sort();
        assert_eq!(
            rows,
            vec![
                "GET /api/ping/ shop/views.py:12 PingView",
                "GET /api/v1/orders/ shop/views.py:3 OrderViewSet.list",
                "GET /api/v1/orders/{pk}/ shop/views.py:3 OrderViewSet.retrieve",
                "GET /polls/ polls/views.py:3 IndexView",
                "POST /api/v1/orders/{pk}/cancel/ shop/views.py:3 OrderViewSet.cancel",
                "POST /polls/{question_id}/vote/ polls/views.py:9 vote",
            ]
        );
        let cancel = found.endpoints.iter().find(|e| e.handler.ends_with("cancel")).expect("cancel");
        assert_eq!((cancel.auth.clone(), cancel.request.as_deref()), (vec!["IsAuthenticated".to_string()], Some("OrderSerializer")));
        let index = found.endpoints.iter().find(|e| e.handler == "IndexView").expect("index");
        assert_eq!(index.auth, vec!["LoginRequiredMixin"]);
        assert_eq!(found.endpoints.iter().find(|e| e.handler == "vote").map(|e| e.auth.clone()), Some(vec!["login_required".to_string()]));
        assert_eq!(found.frameworks, vec!["Django"]);
    }
}
