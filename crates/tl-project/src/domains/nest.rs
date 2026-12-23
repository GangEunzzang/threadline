//! NestJS: controllers and their methods, under the global prefix, URI versions and `RouterModule` paths.

use super::node::JS;
use super::text::*;
use super::{dir_of, Found, Sources};
use std::collections::HashMap;
use tl_core::domains::Endpoint;

const METHODS: &[(&str, &str)] = &[("@Get(", "GET"), ("@Post(", "POST"), ("@Put(", "PUT"), ("@Patch(", "PATCH"), ("@Delete(", "DELETE"), ("@Head(", "HEAD"), ("@Options(", "OPTIONS"), ("@All(", "ANY"), ("@Sse(", "GET")];

/// Decorators in a stretch of code, as (name, arguments).
fn decorators(text: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let quoted = Quoted::of(text);
    for (at, _) in text.match_indices('@').filter(|(at, _)| !quoted.holds(*at)) {
        let name = ident(&text[at + 1..]);
        if name.is_empty() || !name.starts_with(|c: char| c.is_uppercase()) {
            continue;
        }
        let open = at + 1 + name.len();
        let args = if text[open..].starts_with('(') { balanced(text, open).map(|(inner, _)| inner).unwrap_or_default() } else { "" };
        out.push((name, args));
    }
    out
}

#[derive(Default, Clone)]
struct Marks {
    auth: Vec<String>,
    tags: Vec<String>,
    version: Option<String>,
    public: bool,
    response: Option<String>,
}

fn marks(found: &[(&str, &str)]) -> Marks {
    let mut m = Marks::default();
    let mut push = |a: String| {
        if !m.auth.contains(&a) {
            m.auth.push(a);
        }
    };
    for (name, args) in found {
        match *name {
            "UseGuards" => split_top(args, b',').iter().for_each(|g| push(g.split_whitespace().collect::<String>().chars().take(40).collect())),
            "Roles" | "Permissions" | "RequirePermissions" | "Scopes" | "Auth" | "Authorized" => push(format!("{name}({})", args.split_whitespace().collect::<String>().chars().take(40).collect::<String>())),
            "ApiBearerAuth" | "ApiSecurity" | "ApiBasicAuth" | "ApiCookieAuth" => push(name.to_string()),
            "Public" | "SkipAuth" | "AllowAnonymous" => m.public = true,
            "ApiTags" => m.tags.extend(strings(args)),
            "Version" => m.version = strings(args).into_iter().next(),
            "ApiResponse" | "ApiOkResponse" | "ApiCreatedResponse" => {
                m.response = m.response.take().or_else(|| args.trim().strip_prefix('{').and_then(|o| prop(o.trim_end_matches('}'), "type")).map(|t| t.trim_matches(['[', ']', ' ']).to_string()).filter(|t| camel(t)));
            }
            _ => {}
        }
    }
    m
}

/// The routes `setGlobalPrefix("api", { exclude: [...] })` leaves without the prefix, each a path or `{ path, method }`.
fn excluded(args: &str) -> Vec<String> {
    let Some(list) = split_top(args, b',').get(1).and_then(|o| prop(o.trim().trim_start_matches('{').trim_end_matches('}'), "exclude")).and_then(|l| balanced(l, 0)).map(|(inner, _)| inner) else { return Vec::new() };
    split_top(list, b',').into_iter().filter_map(|item| str_lit(item).or_else(|| prop(item.trim_start_matches('{').trim_end_matches('}'), "path").and_then(str_lit))).map(|p| p.trim_matches('/').to_string()).collect()
}

fn leaves_out(excluded: &[String], path: &str) -> bool {
    let path = path.trim_matches('/');
    excluded.iter().any(|e| {
        let open = e.trim_end_matches("(.*)").trim_end_matches('*').trim_end_matches("*splat").trim_end_matches("{");
        path == e || open.len() < e.len() && path.starts_with(open.trim_end_matches('/'))
    })
}

/// The paths a decorator names: `'users'`, `['a', 'b']`, `{ path: 'users' }` or nothing.
fn paths(args: &str) -> Vec<String> {
    let a = args.trim();
    let found = if let Some(object) = a.strip_prefix('{') { prop(object.trim_end_matches('}'), "path").map(strings).unwrap_or_default() } else { strings(a) };
    if found.is_empty() { vec![String::new()] } else { found }
}

fn routes_tree(array: &str, above: &str, out: &mut HashMap<String, String>) {
    for item in split_top(array, b',') {
        let Some(object) = item.trim().strip_prefix('{').map(|o| o.trim_end_matches('}')) else { continue };
        let path = prop(object, "path").and_then(str_lit).unwrap_or_default();
        let full = join(above, &path);
        if let Some(module) = prop(object, "module").map(ident).filter(|m| !m.is_empty()) {
            out.insert(module.to_string(), full.clone());
        }
        if let Some(children) = prop(object, "children").and_then(|c| c.find('[').and_then(|open| balanced(c, open))).map(|(inner, _)| inner) {
            routes_tree(children, &full, out);
        }
    }
}

pub(crate) fn draft(src: &Sources, out: &mut Found) {
    let files: Vec<(&str, &str)> = src.of(JS).filter(|(rel, text)| !super::is_test(rel) && (text.contains("@Controller(") || text.contains("setGlobalPrefix") || text.contains("@Module(") || text.contains("APP_GUARD"))).collect();
    if !files.iter().any(|(_, t)| t.contains("@Controller(")) {
        return;
    }
    let mut globals: Vec<(&str, String, Vec<String>)> = Vec::new();
    let mut versioned: Vec<(&str, Option<String>)> = Vec::new();
    let mut module_prefix: HashMap<String, String> = HashMap::new();
    let mut controller_module: HashMap<String, String> = HashMap::new();
    let mut global_guard: Option<String> = None;
    for (rel, text) in &files {
        if let Some(at) = text.find("setGlobalPrefix(")
            && let Some((inner, _)) = balanced(text, at + 15)
            && let Some(prefix) = split_top(inner, b',').first().and_then(|p| str_lit(p))
        {
            globals.push((dir_of(rel), prefix, excluded(inner)));
        }
        if text.contains("enableVersioning(") && !text.contains("VersioningType.HEADER") && !text.contains("VersioningType.MEDIA_TYPE") {
            versioned.push((dir_of(rel), text.find("defaultVersion").and_then(|i| strings(&text[i..]).into_iter().next())));
        }
        for marker in ["RouterModule.register(", "RouterModule.forRoutes("] {
            if let Some(at) = text.find(marker)
                && let Some((inner, _)) = balanced(text, at + marker.len() - 1)
                && let Some((array, _)) = inner.find('[').and_then(|open| balanced(inner, open))
            {
                routes_tree(array, "", &mut module_prefix);
            }
        }
        for (at, _) in text.match_indices("@Module(") {
            let Some((inner, end)) = balanced(text, at + 7) else { continue };
            let Some(module) = text[end..].find("class ").map(|i| ident(&text[end + i + 6..])) else { continue };
            let Some(list) = inner.trim().strip_prefix('{').and_then(|o| prop(o.trim_end_matches('}'), "controllers")) else { continue };
            for c in split_top(list.trim_start_matches('[').trim_end_matches(']'), b',') {
                controller_module.insert(ident(c).to_string(), module.to_string());
            }
        }
        if let Some(at) = text.find("APP_GUARD") {
            global_guard = global_guard.or_else(|| text[at..].find("useClass").map(|i| last_ident(text[at + i + 8..].trim_start_matches([':', ' ']).split([',', '}', '\n']).next().unwrap_or_default()).to_string()).filter(|g| !g.is_empty()));
        }
    }
    let nearest = |rel: &str, dirs: &[&str]| -> Option<usize> {
        let shared = |d: &str| d.split('/').zip(rel.split('/')).take_while(|(a, b)| a == b).count();
        (0..dirs.len()).max_by_key(|i| (shared(dirs[*i]), std::cmp::Reverse(dirs[*i].len())))
    };
    for (rel, text) in &files {
        let starts = line_starts(text);
        for (at, _) in text.match_indices("@Controller(") {
            let Some((args, after)) = balanced(text, at + 11) else { continue };
            let Some(class_at) = text[after..].find("class ").map(|i| after + i + 6) else { continue };
            let class = ident(&text[class_at..]);
            let Some((body, _)) = text[class_at..].find('{').and_then(|i| balanced(text, class_at + i)) else { continue };
            let body_at = text[class_at..].find('{').map(|i| class_at + i + 1).unwrap_or(class_at);
            let head = marks(&decorators(&text[stack_start(text, at)..class_at]));
            let class_version = args.trim().strip_prefix('{').and_then(|o| prop(o.trim_end_matches('}'), "version")).and_then(|v| strings(v).into_iter().next()).or(head.version.clone());
            let global = nearest(rel, &globals.iter().map(|(d, _, _)| *d).collect::<Vec<_>>()).map(|i| (globals[i].1.clone(), globals[i].2.as_slice())).unwrap_or_default();
            let default_version = nearest(rel, &versioned.iter().map(|(d, _)| *d).collect::<Vec<_>>()).map(|i| versioned[i].1.clone());
            let module = controller_module.get(class).and_then(|m| module_prefix.get(m)).cloned().unwrap_or_default();
            for (marker, method) in METHODS {
                for (i, _) in body.match_indices(marker) {
                    let Some((route_args, mut cursor)) = balanced(body, i + marker.len() - 1) else { continue };
                    let before = &body[stack_start(body, i)..i];
                    let mut found = decorators(before);
                    loop {
                        let rest = &body[cursor..];
                        let skipped = rest.len() - rest.trim_start().len();
                        if !rest[skipped..].starts_with('@') {
                            cursor += skipped;
                            break;
                        }
                        let name = ident(&rest[skipped + 1..]);
                        let open = cursor + skipped + 1 + name.len();
                        let (args, end) = match body[open..].starts_with('(').then(|| balanced(body, open)).flatten() {
                            Some((inner, end)) => (inner, end),
                            None => ("", open),
                        };
                        found.push((name, args));
                        cursor = end;
                    }
                    let own = marks(&found);
                    let signature = body[cursor..].trim_start_matches(|c: char| c.is_whitespace());
                    let offset = cursor + (body[cursor..].len() - signature.len());
                    let mut words = signature;
                    for modifier in ["public ", "private ", "protected ", "async ", "static "] {
                        words = words.trim_start().strip_prefix(modifier).unwrap_or(words);
                    }
                    let handler = ident(words.trim_start());
                    let open = offset + (signature.len() - words.trim_start().len()) + handler.len();
                    let (params, close) = balanced(body, open).unwrap_or(("", open));
                    let request = params.find("@Body(").and_then(|b| {
                        let after = &params[b..];
                        let param = split_top(after, b',').into_iter().next()?;
                        param.rsplit_once(':').map(|(_, t)| t.trim().trim_end_matches("[]").to_string())
                    }).filter(|t| camel(t));
                    let returns = body[close..].split('{').next().unwrap_or_default().trim().strip_prefix(':').map(|t| {
                        let t = t.trim();
                        let inner = t.strip_prefix("Promise<").or_else(|| t.strip_prefix("Observable<")).map(|p| p.strip_suffix('>').unwrap_or(p)).unwrap_or(t);
                        inner.trim().to_string()
                    });
                    let response = own.response.clone().or(returns.filter(|t| camel(t.trim_end_matches("[]")) && !["Promise", "Observable"].contains(&t.as_str())));
                    let version = own.version.clone().or(class_version.clone()).or_else(|| default_version.clone().flatten()).filter(|_| default_version.is_some());
                    let mut auth = head.auth.clone();
                    for a in &own.auth {
                        if !auth.contains(a) {
                            auth.push(a.clone());
                        }
                    }
                    if auth.is_empty() && !own.public && !head.public
                        && let Some(g) = &global_guard
                    {
                        auth.push(g.clone());
                    }
                    for controller_path in paths(args) {
                        for route_path in paths(route_args) {
                            let own_path = join(&controller_path, &route_path);
                            let mut path = if leaves_out(global.1, &own_path) { String::new() } else { join("", &global.0) };
                            if let Some(v) = &version {
                                path = join(&path, &format!("v{v}"));
                            }
                            for part in [module.as_str(), controller_path.as_str(), route_path.as_str()] {
                                if !part.trim_matches('/').is_empty() {
                                    path = join(&path, part);
                                }
                            }
                            let path = join("", &path);
                            out.endpoints.push(Endpoint { method: method.to_string(), path, file: rel.to_string(), line: line_at(&starts, body_at + i), handler: format!("{class}.{handler}"), auth: auth.clone(), request: request.clone(), response: response.clone(), tags: head.tags.clone(), ..Endpoint::default() });
                        }
                    }
                }
            }
            out.frameworks.insert("NestJS");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scan;

    #[test]
    fn nest_controllers_with_global_prefix_versions_and_router_modules() {
        let found = scan(&[
            ("package.json", r#"{"dependencies":{"@nestjs/core":"10"}}"#),
            ("src/main.ts", "async function bootstrap() {\n  const app = await NestFactory.create(AppModule);\n  app.setGlobalPrefix('api');\n  app.enableVersioning({ type: VersioningType.URI });\n  await app.listen(3000);\n}\n"),
            ("src/app.module.ts", "@Module({\n  imports: [RouterModule.register([{ path: 'admin', module: AdminModule, children: [{ path: 'audit', module: AuditModule }] }])],\n  providers: [{ provide: APP_GUARD, useClass: JwtAuthGuard }],\n})\nexport class AppModule {}\n"),
            ("src/audit/audit.module.ts", "@Module({ controllers: [AuditController] })\nexport class AuditModule {}\n"),
            ("src/audit/audit.controller.ts", "@Controller('logs')\nexport class AuditController {\n  @Get()\n  list(): Promise<AuditLog[]> {\n    return this.service.list();\n  }\n}\n"),
            (
                "src/users/users.controller.ts",
                "import { Controller, Get } from '@nestjs/common';\n\n@ApiTags('users')\n@Controller({ path: 'users', version: '2' })\n@UseGuards(RolesGuard)\nexport class UsersController {\n  constructor(private readonly users: UsersService) {}\n\n  @Public()\n  @Get(':id')\n  async findOne(@Param('id') id: string): Promise<UserDto> {\n    return this.users.find(id);\n  }\n\n  @Post()\n  @Roles('admin')\n  create(@Body() dto: CreateUserDto) {\n    return this.users.create(dto);\n  }\n}\n",
            ),
            ("src/users/users.controller.spec.ts", "@Controller('nope')\nclass T { @Get() x() {} }\n"),
        ]);
        let mut rows: Vec<String> = found.endpoints.iter().map(|e| format!("{} {} {}:{} {} [{}] {:?} {:?}", e.method, e.path, e.file, e.line, e.handler, e.auth.join(","), e.request, e.response)).collect();
        rows.sort();
        assert_eq!(
            rows,
            vec![
                "GET /api/admin/audit/logs src/audit/audit.controller.ts:3 AuditController.list [JwtAuthGuard] None Some(\"AuditLog[]\")",
                "GET /api/v2/users/:id src/users/users.controller.ts:10 UsersController.findOne [RolesGuard] None Some(\"UserDto\")",
                "POST /api/v2/users src/users/users.controller.ts:15 UsersController.create [RolesGuard,Roles('admin')] Some(\"CreateUserDto\") None",
            ]
        );
        assert_eq!(found.endpoints.iter().find(|e| e.method == "POST").map(|e| e.tags.clone()), Some(vec!["users".to_string()]));
        assert_eq!(found.frameworks, vec!["NestJS"]);
    }
}
