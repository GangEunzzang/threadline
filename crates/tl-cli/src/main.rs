mod args;
mod attempts;
mod browser;
mod check_git;
mod check_rules;
mod client;
mod context_hook;
mod device;
mod fail;
mod hook;
mod linear;
mod live;
mod mailbox;
mod mcp;
mod place;
mod reference;
mod show;
mod terminal;
mod tools;

use args::Args;
use client::Client;
use fail::Fail;
use serde_json::{json, Value};
use std::process::ExitCode;
use std::time::{Duration, Instant};
use tl_api::Request;
use tl_core::orchestration::{WorkState, WorkersView};
use tl_core::{FeatureId, FeatureView, ShipMethod};


struct Ctx {
    args: Args,
    client: Option<Client>,
}

impl Ctx {
    fn client(&mut self) -> Result<&mut Client, Fail> {
        if self.client.is_none() {
            self.client = Some(Client::connect()?);
        }
        self.client.as_mut().ok_or_else(|| Fail::unreachable("no connection".into()))
    }

    fn call(&mut self, req: Request) -> Result<Value, Fail> {
        self.client()?.call(&req)
    }

    fn repo(&self) -> Result<String, Fail> {
        place::repo(self.args.value("repo")).map_err(not_a_repo)
    }

    fn word(&self, i: usize) -> Option<&str> {
        self.args.words.get(i).map(String::as_str)
    }

    /// The feature named at word `i`, else the current one; also says whether the word was used.
    fn feature_at(&self, i: usize) -> Result<(FeatureId, bool), Fail> {
        match self.word(i).and_then(place::feature_id) {
            Some(id) => Ok((id, true)),
            None => place::feature(None).map(|id| (id, false)).map_err(no_feature),
        }
    }

    fn feature(&mut self, id: &FeatureId) -> Result<FeatureView, Fail> {
        let repo = self.repo()?;
        parse(self.call(Request::FeatureGet { repo, id: id.clone() })?)
    }

    fn workers(&mut self, id: &FeatureId) -> Result<WorkersView, Fail> {
        let repo = self.repo()?;
        parse(self.call(Request::WorkersGet { repo, id: id.clone() })?)
    }
}

pub(crate) fn parse<T: serde::de::DeserializeOwned>(v: Value) -> Result<T, Fail> {
    serde_json::from_value(v).map_err(|e| {
        Fail::new("failed", format!("Unexpected reply from the background service: {e}.")).with_fix("Update Threadline so the app and this command match.")
    })
}

pub(crate) fn not_a_repo(message: String) -> Fail {
    Fail::new("not_a_repo", message).with_fix("Run it inside a repository, or pass --repo <path>.")
}

pub(crate) fn no_feature(message: String) -> Fail {
    Fail::new("no_feature", message).with_fix("Name one like FEAT-3; threadline status lists them.")
}

/// What a command printed: JSON for `--json`, otherwise text. `code` is the exit code.
struct Out {
    result: Value,
    text: String,
    code: u8,
}

impl Out {
    fn new(result: Value, text: impl Into<String>) -> Self {
        Self { result, text: text.into(), code: 0 }
    }
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    if raw.first().map(String::as_str) == Some("agent-hook") {
        hook::run(raw.get(1).map(String::as_str).unwrap_or("agent"));
        return ExitCode::SUCCESS;
    }
    if raw.first().map(String::as_str) == Some("mcp-env") {
        return tools::launch(&raw[1..]);
    }
    if raw.first().map(String::as_str) == Some("context-hook") {
        context_hook::run();
        return ExitCode::SUCCESS;
    }
    let json = raw.iter().any(|a| a == "--json");
    let args = match Args::parse(raw) {
        Ok(a) => a,
        Err(e) => return fail(json, &Fail::usage(e)),
    };
    if let Some(out) = help(&args) {
        return out;
    }
    if args.words.first().map(String::as_str) == Some("mcp") {
        return match mcp::serve() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("threadline mcp: {e}");
                ExitCode::from(1)
            }
        };
    }
    let mut ctx = Ctx { args, client: None };
    match run(&mut ctx) {
        Ok(out) => {
            if json {
                println!("{}", json!({ "ok": out.code == 0, "result": out.result }));
            } else if !out.text.is_empty() {
                println!("{}", out.text.trim_end());
            }
            ExitCode::from(out.code)
        }
        Err(e) => fail(json, &e),
    }
}

fn fail(json: bool, e: &Fail) -> ExitCode {
    if json {
        println!("{}", json!({ "ok": false, "error": e.json() }));
    } else {
        eprintln!("threadline: {}", e.text());
    }
    ExitCode::from(e.exit_code())
}

/// `--help`, `help` and no command at all print help and never run anything.
fn help(args: &Args) -> Option<ExitCode> {
    let words: &[String] = match args.words.first().map(String::as_str) {
        None => &[],
        Some("help") => &args.words[1..],
        Some(_) if args.flag("help") => &args.words,
        Some(_) => return None,
    };
    let json = args.flag("json");
    if words.is_empty() {
        if json {
            println!("{}", json!({ "ok": true, "result": reference::all_json() }));
        } else {
            print!("{}", reference::help_text());
        }
        return Some(ExitCode::SUCCESS);
    }
    let Some(cmd) = reference::find(words) else {
        return Some(fail(json, &Fail::usage(format!("Unknown command: {}.", words.join(" ")))));
    };
    if json {
        println!("{}", json!({ "ok": true, "result": reference::command_json(cmd) }));
    } else {
        print!("{}", reference::command_text(cmd));
    }
    Some(ExitCode::SUCCESS)
}

fn run(ctx: &mut Ctx) -> Result<Out, Fail> {
    let owned = ctx.args.words.clone();
    let words: Vec<&str> = owned.iter().map(String::as_str).collect();
    let known: &[&str] = match words.as_slice() {
        ["feature", "new", ..] => &["approve"],
        ["stop", ..] => &["all"],
        ["checks", ..] => &["no-wait"],
        ["ship", ..] => &["merge", "pr", "draft"],
        ["terminals" | "terminal", "send", ..] => &["no-enter"],
        ["terminals" | "terminal", "wait", ..] => &["exit"],
        ["wait", ..] => &["any", "checks"],
        ["map", ..] => &["wait", "all", "failing", "out-of-date"],
        ["browser", rest @ ..] => browser::flags(rest.first().copied()),
        ["device", rest @ ..] => device::flags(rest.first().copied()),
        ["tidy", ..] => &["wait", "all"],
        ["ports", ..] => &["all"],
        ["feature", "from", ..] => &["new"],
        ["search", ..] => &["all", "no-wait", "rebuild"],
        ["attempts", ..] => &["wait"],
        ["handoff", ..] => &["draft", "keep-running"],
        ["report", ..] => &["all", "plain", "mark"],
        ["docs", "check", ..] => &["strict"],
        ["notion", ..] => &["dry-run", "confirm"],
        ["linear", ..] => &["confirm", "mine", "closed"],
        ["confluence", ..] => &["dry-run", "confirm"],
        ["ask", ..] | ["docs", "ask", ..] => &["passages"],
        ["release-notes", ..] => &["write"],
        ["orchestration", ..] => &["peek"],
        _ => &[],
    };
    if let Some(flag) = ctx.args.unknown_flags(known) {
        return Err(Fail::usage(format!("Unknown option {flag}.")));
    }
    match words.as_slice() {
        ["status"] | ["features"] => status(ctx, true),
        ["features", "list"] => status(ctx, false),
        ["feature", "from", link] => feature_from(ctx, link),
        ["reference" | "references", rest @ ..] => reference(ctx, rest),
        ["feature", "new", ..] => feature_new(ctx),
        ["feature", "show", ..] => feature_show(ctx),
        ["current"] => feature_show(ctx),
        ["spec", "approve", ..] => {
            let (id, _) = ctx.feature_at(2)?;
            let repo = ctx.repo()?;
            let f: FeatureView = parse(ctx.call(Request::SpecApprove { repo, id: id.clone() })?)?;
            Ok(Out::new(serde_json::to_value(&f).unwrap_or_default(), format!("{id} spec approved.")))
        }
        ["run" | "send", ..] => send(ctx),
        ["stop", ..] => stop(ctx),
        ["checks", "run", ..] => checks(ctx),
        ["ship", ..] => ship(ctx),
        ["map", "run"] if ctx.args.flag("all") => map_run_all(ctx),
        ["live", rest @ ..] => {
            let command: Vec<String> = rest.iter().map(|w| w.to_string()).collect();
            live::run(&command).map(|_| Out::new(Value::Null, String::new())).map_err(Fail::from)
        }
        ["map", "run", screen] => {
            let repo = ctx.repo()?;
            ctx.call(Request::MapRun { repo, screen: screen.to_string() })?;
            if ctx.args.flag("wait") {
                let timeout = timeout_secs(ctx)?;
                return wait_map(ctx, screen, timeout);
            }
            Ok(Out::new(json!({ "screen": screen }), format!("Running the journeys of {screen}. Wait for them with: threadline wait --map {screen}")))
        }
        ["search", query @ ..] => search(ctx, &query.join(" ")),
        ["threads"] | ["threads", "list"] => {
            let repo = ctx.repo()?;
            let v = ctx.call(Request::ThreadsList { repo })?;
            Ok(Out::new(v.clone(), show::threads(&v, "Nothing collected yet. Turn it on in Settings → Work outside Threadline.")))
        }
        ["threads", "find", query @ ..] if !query.is_empty() => {
            let repo = ctx.repo()?;
            let v = ctx.call(Request::ThreadsFind { repo, query: query.join(" ") })?;
            Ok(Out::new(v.clone(), show::threads(&v, "No collected thread matches.")))
        }
        ["threads", "show", id] => {
            let repo = ctx.repo()?;
            let found = ctx.call(Request::ThreadsFind { repo: repo.clone(), query: id.to_string() })?;
            let id = match found.as_array().map(Vec::as_slice) {
                Some([one]) => one["id"].as_str().unwrap_or(id).to_string(),
                _ => id.to_string(),
            };
            let v = ctx.call(Request::ThreadsGet { repo, id })?;
            Ok(Out::new(v.clone(), show::thread(&v)))
        }
        ["domains"] | ["domains", "list"] => {
            let repo = ctx.repo()?;
            let v = ctx.call(Request::DomainsGet { repo })?;
            Ok(Out::new(v.clone(), show::domains(&v)))
        }
        ["domains", "show", id] => {
            let repo = ctx.repo()?;
            let offset = ctx.args.value("offset").and_then(|o| o.parse().ok());
            let v = ctx.call(Request::DomainsDomain { repo, id: id.to_string(), query: ctx.args.value("find").map(String::from), method: ctx.args.value("method").map(String::from), offset })?;
            Ok(Out::new(v.clone(), show::domain(&v)))
        }
        ["domains", "find", query @ ..] if !query.is_empty() => {
            let repo = ctx.repo()?;
            let v = ctx.call(Request::DomainsSearch { repo, query: query.join(" "), limit: Some(30) })?;
            Ok(Out::new(v.clone(), show::domain_hits(&v, "Nothing on the domain map matches.")))
        }
        ["endpoint", path] | ["endpoint", _, path] => {
            let repo = ctx.repo()?;
            let method = match ctx.args.words.as_slice() {
                [_, m, _] => Some(m.to_uppercase()),
                _ => ctx.args.value("method").map(|m| m.to_uppercase()),
            };
            let query = match &method {
                Some(m) => format!("{m} {path}"),
                None => path.to_string(),
            };
            let hits = ctx.call(Request::DomainsSearch { repo: repo.clone(), query, limit: Some(30) })?;
            let endpoints: Vec<&Value> = hits.as_array().into_iter().flatten().filter(|h| h["kind"] == "endpoint").collect();
            let exact: Vec<&Value> = endpoints.iter().copied().filter(|h| h["path"].as_str().is_some_and(|p| p.trim_end_matches('/').eq_ignore_ascii_case(path.trim_end_matches('/')))).collect();
            match (exact.as_slice(), endpoints.as_slice()) {
                ([one], _) | ([], [one]) => {
                    let v = ctx.call(Request::DomainsEndpoint { repo, method: one["method"].as_str().unwrap_or_default().to_string(), path: one["path"].as_str().unwrap_or_default().to_string(), domain: one["domain"].as_str().map(str::to_string), file: one["file"].as_str().map(str::to_string) })?;
                    Ok(Out::new(v.clone(), show::endpoint(&v)))
                }
                _ => Ok(Out::new(hits.clone(), show::domain_hits(&json!(endpoints), "No endpoint has that path."))),
            }
        }
        ["impact"] | ["impact", _] => {
            let repo = ctx.repo()?;
            let id = match ctx.args.value("feature") {
                Some(f) => Some(place::feature_id(f).ok_or_else(|| Fail::usage(format!("{f} isn't a feature id.")).with_fix("threadline impact --feature FEAT-3"))?),
                None => None,
            };
            let v = ctx.call(Request::ApiLinksImpact { repo, id, thread: ctx.args.value("thread").map(String::from), reference: ctx.word(1).map(String::from), fresh: Some(true) })?;
            let hit = v["changes"].as_array().is_some_and(|c| c.iter().any(|c| c["callers"].as_array().is_some_and(|l| !l.is_empty()))) || v["broken"].as_array().is_some_and(|b| !b.is_empty());
            Ok(Out { text: show::impact(&v), result: v, code: u8::from(hit) })
        }
        ["ci"] => {
            let repo = ctx.repo()?;
            let view: tl_core::ci::CiView = parse(ctx.call(Request::CiList { repo: repo.clone(), refresh: Some(true) })?)?;
            let here = place::branch();
            match here.and_then(|b| view.prs.iter().find(|p| p.branch == b)) {
                Some(pr) => {
                    let v = ctx.call(Request::CiGet { repo, pr: pr.number.to_string() })?;
                    let detail: tl_core::ci::CiDetail = parse(v.clone())?;
                    Ok(Out { result: v, text: show::ci(&detail), code: u8::from(detail.pr.state == tl_core::ci::CiState::Failed) })
                }
                None => Ok(Out::new(serde_json::to_value(&view).unwrap_or_default(), show::ci_list(&view))),
            }
        }
        ["ci", pr] => {
            let repo = ctx.repo()?;
            let v = ctx.call(Request::CiGet { repo, pr: pr.to_string() })?;
            let detail: tl_core::ci::CiDetail = parse(v.clone())?;
            Ok(Out { result: v, text: show::ci(&detail), code: u8::from(detail.pr.state == tl_core::ci::CiState::Failed) })
        }
        ["report", rest @ ..] if rest.len() <= 1 => {
            let period = match rest.first().copied() {
                None | Some("this-week") => None,
                Some("last-week") => Some(tl_core::report::Period::LastWeek),
                Some("since-last") => Some(tl_core::report::Period::SinceLast),
                Some(other) => return Err(Fail::usage(format!("{other} isn't a period. Use this-week, last-week or since-last, or --from and --to with dates like 2026-03-02."))),
            };
            let repo = ctx.repo()?;
            let (from, to) = (ctx.args.value("from").map(str::to_string), ctx.args.value("to").map(str::to_string));
            let v = ctx.call(Request::ReportGet { repo: repo.clone(), period, all: Some(ctx.args.flag("all")), from, to })?;
            let report: tl_core::report::Report = parse(v.clone())?;
            if ctx.args.flag("mark") {
                ctx.call(Request::ReportMark { repo, to_ms: report.to_ms })?;
            }
            Ok(Out::new(v, if ctx.args.flag("plain") { report.text } else { report.markdown }))
        }
        ["tidy"] => {
            let repo = ctx.repo()?;
            let v = ctx.call(Request::TidyGet { repo })?;
            Ok(Out::new(v.clone(), tidy_text(&v)))
        }
        ["tidy", "run"] => tidy_run(ctx),
        ["context", query @ ..] => {
            let budget = match ctx.args.value("budget") {
                Some(b) => Some(b.parse::<u32>().map_err(|_| Fail::usage("--budget takes a number of tokens.").with_fix("threadline context billing --budget 800"))?),
                None => None,
            };
            let repo = ctx.repo()?;
            let v = ctx.call(Request::ContextGet { repo, query: query.join(" "), budget })?;
            let brief: tl_core::context::Briefing = parse(v.clone())?;
            Ok(Out::new(v, tl_core::context::markdown(&brief).trim_end().to_string()))
        }
        ["linear", rest @ ..] => {
            let repo = ctx.repo()?;
            let confirm = ctx.args.flag("confirm");
            let how = "Run it again with --confirm to do it.";
            let value = |name: &str| ctx.args.value(name).map(str::to_string);
            let ask = tl_core::linear::LinearAsk {
                title: value("title"),
                description: value("description"),
                state: value("state"),
                priority: value("priority"),
                assignee: value("assignee"),
                labels: value("labels").map(|l| l.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()),
                team: value("team"),
                parent: value("parent"),
            };
            let which = linear::Which { mine: ctx.args.flag("mine"), closed: ctx.args.flag("closed"), state: ask.state.clone(), assignee: ask.assignee.clone(), query: rest.iter().skip(1).copied().collect::<Vec<_>>().join(" ") };
            let text = value("text");
            let mut hints: Vec<String> = Vec::new();
            if let Ok(id) = place::feature(None)
                && let Ok(feature) = ctx.feature(&id)
            {
                hints.extend(feature.issue.map(|i| i.key));
            }
            hints.extend(place::branch());
            let rest: Vec<String> = rest.iter().map(|w| w.to_string()).collect();
            let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
            let mut call = |req: Request| ctx.call(req);
            let said = match rest.as_slice() {
                [] | ["status"] => linear::status(&mut call, &repo)?,
                ["list", ..] => linear::list(&mut call, &repo, &which)?,
                ["show"] => linear::show(&mut call, &repo, None, &hints)?,
                ["show", key] => linear::show(&mut call, &repo, Some(key), &hints)?,
                ["create", words @ ..] => {
                    let ask = tl_core::linear::LinearAsk { title: ask.title.clone().or_else(|| (!words.is_empty()).then(|| words.join(" "))), ..ask };
                    linear::create(&mut call, &repo, &ask, confirm, how)?
                }
                ["update"] => linear::update(&mut call, &repo, None, &hints, &ask, confirm, how)?,
                ["update", key] => linear::update(&mut call, &repo, Some(key), &hints, &ask, confirm, how)?,
                ["comment", key, words @ ..] if tl_core::linear::looks_like_key(key) => linear::comment(&mut call, &repo, Some(key), &hints, &text.unwrap_or_else(|| words.join(" ")), confirm, how)?,
                ["comment", words @ ..] => linear::comment(&mut call, &repo, None, &hints, &text.unwrap_or_else(|| words.join(" ")), confirm, how)?,
                _ => return Err(Fail::usage("Use threadline linear status, list, show, create, update or comment.")),
            };
            Ok(Out::new(said.data, said.text))
        }
        ["confluence"] | ["confluence", "status"] => {
            let v = match ctx.repo() {
                Ok(repo) => ctx.call(Request::ConfluenceGet { repo })?,
                Err(_) => serde_json::json!({ "connection": ctx.call(Request::ConfluenceConnection)? }),
            };
            Ok(Out::new(v.clone(), show::confluence_status(&v)))
        }
        ["confluence", "search", words @ ..] => {
            let v = ctx.call(Request::ConfluenceFind { query: words.join(" ") })?;
            if let Some(message) = v["issue"]["message"].as_str() {
                return Err(Fail::from(message.to_string()).with_fix("threadline confluence status"));
            }
            Ok(Out::new(v.clone(), show::confluence_found(&v)))
        }
        ["confluence", "read", target] => {
            let v = ctx.call(Request::ConfluenceRead { repo: ctx.repo().ok(), target: target.to_string() })?;
            Ok(Out::new(v.clone(), v["markdown"].as_str().unwrap_or_default().trim_end().to_string()))
        }
        ["confluence", "publish", path] => {
            let confirm = ctx.args.flag("confirm") && !ctx.args.flag("dry-run");
            let v = ctx.call(Request::ConfluencePublish { repo: ctx.repo()?, path: path.to_string(), parent: ctx.args.value("parent").map(String::from), page: ctx.args.value("to").map(String::from), title: ctx.args.value("title").map(String::from), confirm })?;
            let mut text = show::confluence_publish(&v);
            if !confirm && !ctx.args.flag("dry-run") {
                text.push_str("\n\nNothing was written. Run it again with --confirm to do this.");
            }
            Ok(Out::new(v, text))
        }
        ["notion"] | ["notion", "status"] => {
            let repo = ctx.repo().ok();
            let v = match &repo {
                Some(repo) => ctx.call(Request::NotionGet { repo: repo.clone() })?,
                None => serde_json::json!({ "connection": ctx.call(Request::NotionConnection)? }),
            };
            Ok(Out::new(v.clone(), show::notion_status(&v, repo.as_deref())))
        }
        ["notion", "search", words @ ..] => {
            let v = ctx.call(Request::NotionSearch { query: words.join(" "), cursor: None })?;
            let found: tl_core::notion::NotionFound = parse(v.clone())?;
            if let Some(issue) = found.issue {
                return Err(Fail::from(issue.message).with_fix("threadline notion status"));
            }
            Ok(Out::new(v, show::notion_found(&found.items)))
        }
        ["notion", "read", target] => {
            let v = ctx.call(Request::NotionRead { repo: ctx.repo().ok(), target: target.to_string() })?;
            let page: tl_core::notion::NotionRead = parse(v.clone())?;
            Ok(Out::new(v, page.markdown.trim_end().to_string()))
        }
        ["notion", "publish", paths @ ..] => {
            let repo = ctx.repo()?;
            let only = (!paths.is_empty()).then(|| paths.iter().map(|p| p.to_string()).collect::<Vec<_>>());
            let v = ctx.call(Request::NotionPlan { repo: repo.clone(), paths: only })?;
            let plan: tl_core::notion::PublishPlan = parse(v.clone())?;
            if ctx.args.flag("dry-run") || !ctx.args.flag("confirm") {
                let mut text = show::notion_plan(&plan);
                if !ctx.args.flag("dry-run") {
                    text.push_str("\n\nNothing was published. Run it again with --confirm to publish this plan.");
                }
                return Ok(Out::new(v, text));
            }
            if let Some(issue) = plan.issue {
                return Err(Fail::from(issue.message).with_fix("threadline notion status"));
            }
            let wanted: Vec<String> = plan.items.iter().filter(|i| matches!(i.action, tl_core::notion::PlanAction::Create | tl_core::notion::PlanAction::Update)).map(|i| i.path.clone()).collect();
            if wanted.is_empty() {
                return Ok(Out::new(v, "Nothing to publish: every doc is already in Notion as it is here.".to_string()));
            }
            let done = ctx.call(Request::NotionPublish { repo, paths: wanted, confirm: true, wait: Some(true) })?;
            let mut out = Out::new(done.clone(), show::notion_published(&done));
            out.code = u8::from(done["last_publish"]["failed"].as_array().is_some_and(|f| !f.is_empty()) || !done["issue"].is_null());
            Ok(out)
        }
        ["docs", "ask", words @ ..] => ask_docs(ctx, &words.join(" ")),
        ["docs", "export", dir] => {
            let tool = ctx.args.value("tool").unwrap_or("starlight");
            let tool = tl_core::doc_site::SiteTool::parse(tool).ok_or_else(|| Fail::usage(format!("{tool} isn't a docs-site tool.")).with_fix("Use --tool starlight, docusaurus or mkdocs."))?;
            let repo = ctx.repo()?;
            let dir = std::path::absolute(dir).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| dir.to_string());
            let v = ctx.call(Request::DocsSiteExport { repo, tool, dir })?;
            let done: tl_core::doc_site::SiteExported = parse(v.clone())?;
            Ok(Out::new(v, format!("Wrote {} pages ({} files, {} KB) for {} to {}
Nothing was deployed. To see it:
{}", done.pages, done.files, done.bytes.div_ceil(1024), done.tool.label(), done.dir, done.commands.iter().map(|c| format!("  {c}")).collect::<Vec<_>>().join("\n"))))
        }
        ["release-notes"] => {
            let repo = ctx.repo()?;
            let v = ctx.call(Request::ReleaseNotes { repo: repo.clone(), since: ctx.args.value("since").map(str::to_string) })?;
            let draft: tl_core::release_notes::NotesDraft = parse(v.clone())?;
            if ctx.args.flag("write") && !draft.items.is_empty() {
                ctx.call(Request::ReleaseNotesWrite { repo, notes: draft.text.clone() })?;
                return Ok(Out::new(v, format!("{}\nWritten to {}. Review and commit it.", tl_core::release_notes::compact(&draft).trim_end(), draft.path)));
            }
            Ok(Out::new(v, tl_core::release_notes::compact(&draft).trim_end().to_string()))
        }
        ["docs", "check", rest @ ..] => {
            let repo = ctx.repo()?;
            let v = match rest.first() {
                Some(id) => {
                    let id = tl_core::FeatureId::parse(id).ok_or_else(|| Fail::usage(format!("{id} isn't a feature id.")).with_fix("threadline docs check FEAT-3"))?;
                    ctx.call(Request::DocsCheckFeature { repo, id })?
                }
                None => ctx.call(Request::DocsCheck { repo })?,
            };
            let report: tl_core::doc_check::CheckReport = parse(v.clone())?;
            let mut out = Out::new(v, report.compact().trim_end().to_string());
            out.code = u8::from(report.errors > 0 || ctx.args.flag("strict") && report.warnings > 0);
            Ok(out)
        }
        ["tools", which @ ..] if matches!(which, [] | ["servers"] | ["skills"]) => {
            let repo = ctx.repo().ok();
            let v = ctx.call(Request::ToolsHubGet { repo })?;
            let text = match which {
                ["servers"] => tools::servers_text(&v),
                ["skills"] => tools::skills_text(&v),
                _ => format!("{}\n\n{}", tools::servers_text(&v), tools::skills_text(&v)),
            };
            Ok(Out::new(v, text))
        }
        ["check-rules", ..] => {
            let o = check_rules::run(&ctx.args)?;
            Ok(Out { result: o.result, text: o.text, code: o.code })
        }
        ["rules"] => {
            let repo = ctx.repo()?;
            let v = ctx.call(Request::RulesGet { repo })?;
            Ok(Out::new(v.clone(), rules_text(&v)))
        }
        ["tidy", verb @ ("accept" | "reject"), ids @ ..] => tidy_decide(ctx, *verb == "accept", ids),
        ["folder" | "worktree", ..] => folder(ctx),
        ["ports"] | ["ports", _] => ports(ctx),
        ["diff", ..] => diff(ctx),
        ["terminals" | "terminal", rest @ ..] => terminals(ctx, rest),
        ["browser", "notes", rest @ ..] => browser_notes(ctx, rest),
        ["browser", rest @ ..] => {
            let cmd = browser::parse(rest, &ctx.args)?;
            let id = place::feature(ctx.args.value("feature")).map_err(no_feature)?;
            let repo = ctx.repo()?;
            let reply: tl_core::agent_browser::BrowserReply = parse(ctx.call(Request::AgentBrowserRun { repo, id, cmd, you: None })?)?;
            Ok(Out::new(json!({ "text": reply.text, "data": reply.data }), reply.text))
        }
        ["device", rest @ ..] => {
            let cmd = device::parse(rest, &ctx.args)?;
            let id = place::feature(ctx.args.value("feature")).map_err(no_feature)?;
            let repo = ctx.repo()?;
            let reply: tl_core::device::DeviceReply = parse(ctx.call(Request::DeviceRun { repo, id, cmd, you: None })?)?;
            Ok(Out::new(json!({ "text": reply.text, "data": reply.data }), reply.text))
        }
        ["workers", ..] => workers(ctx),
        ["orchestration", ..] => mailbox::run(ctx),
        ["attempts", ..] => attempts::run(ctx, &words),
        ["handoff" | "hand-off", ..] => attempts::handoff(ctx),
        ["wait", ..] => wait(ctx),
        ["ask", question @ ..] if !question.is_empty() => ask(ctx, &question.join(" ")),
        ["reply" | "answer", ..] => reply(ctx),
        ["note", text @ ..] if !text.is_empty() => {
            let id = place::feature(None).map_err(no_feature)?;
            let repo = ctx.repo()?;
            ctx.call(Request::LeadNote { repo, id, text: text.join(" ") })?;
            Ok(Out::new(Value::Null, "Noted."))
        }
        ["guide"] => Ok(Out::new(Value::String(tl_core::orchestration::AGENT_GUIDE.into()), tl_core::orchestration::AGENT_GUIDE)),
        ["help", ..] | ["mcp"] => Err(Fail::usage("help and mcp don't take these options.")),
        ["daemon", "status"] => {
            let v = ctx.call(Request::DaemonInfo)?;
            let text = format!(
                "Running {} · {} agent runs · socket {}",
                v.get("version").and_then(Value::as_str).unwrap_or("?"),
                v.get("running").and_then(Value::as_u64).unwrap_or(0),
                client::socket_path().display()
            );
            Ok(Out::new(v, text))
        }
        ["daemon", "stop"] => {
            ctx.call(Request::DaemonShutdown)?;
            Ok(Out::new(Value::Null, "Stopped the background service."))
        }
        _ => Err(Fail::usage(format!("Unknown command: {}.", words.join(" ")))),
    }
}

fn status(ctx: &mut Ctx, tree: bool) -> Result<Out, Fail> {
    let repo = ctx.repo()?;
    let list: Vec<FeatureView> = parse(ctx.call(Request::FeaturesList { repo })?)?;
    let rows: Vec<Value> = list
        .iter()
        .map(|f| json!({ "id": f.id, "title": f.title, "state": WorkState::of(f), "step": show::step(f), "agent": f.last_run.as_ref().map(|r| r.agent.clone()), "parent": f.parent, "workers": f.workers, "updated_ms": f.updated_ms }))
        .collect();
    let text = if list.is_empty() { "No features yet. Start one with: threadline feature new \"<description>\"".to_string() } else { show::table(&list, tree) };
    Ok(Out::new(Value::Array(rows), text))
}

fn feature_new(ctx: &mut Ctx) -> Result<Out, Fail> {
    let description = ctx.args.words[2..].join(" ");
    let prompt = ctx.args.value("prompt").map(str::to_string);
    let agent = ctx.args.value("agent").map(place::agent).transpose()?;
    let repo = ctx.repo()?;
    if let Some(parent) = ctx.args.value("parent") {
        let parent = place::feature_id(parent).ok_or_else(|| Fail::usage(format!("{parent} isn't a feature. Use an id like FEAT-3.")))?;
        let (title, task) = match prompt {
            Some(p) => (Some(description).filter(|d| !d.trim().is_empty()), p),
            None => (None, description),
        };
        let from = ctx.args.value("from").map(str::to_string);
        let after = match ctx.args.value("after") {
            Some(list) => Some(list.split(',').map(|w| place::feature_id(w).ok_or_else(|| Fail::usage(format!("{w} isn't a feature. Use ids like FEAT-3,FEAT-4.")))).collect::<Result<Vec<_>, _>>()?),
            None => None,
        };
        let input_from = ctx.args.value("input-from").map(|source| {
            place::feature_id(source).ok_or_else(|| Fail::usage(format!("{source} isn't a worker ID. Use an id like FEAT-3.")))
        }).transpose()?;
        let f: FeatureView = parse(ctx.call(Request::WorkerStart { repo, parent: parent.clone(), task, title, agent, from, after, input_from, read_only: None })?)?;
        let line = match &f.waiting_for {
            Some(after) if !after.is_empty() => format!("Starts after {}", after.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(", ")),
            Some(_) => "Waiting for a free agent slot (Settings → This Mac → Agents at once)".to_string(),
            None => show::agent_line(&f),
        };
        let text = format!("✓ {} · {} · worker of {parent}\n  {line}", f.id, f.title);
        return Ok(Out::new(serde_json::to_value(&f).unwrap_or_default(), text));
    }
    if ctx.args.value("input-from").is_some() {
        return Err(Fail::usage("--input-from requires --parent."));
    }
    if description.trim().is_empty() {
        return Err(Fail::usage("Describe the feature: threadline feature new \"<description>\""));
    }
    let from = ctx.args.value("from").map(str::to_string);
    let only = ctx.args.value("only").map(|list| list.split(',').map(|f| f.trim().to_string()).filter(|f| !f.is_empty()).collect::<Vec<_>>());
    let repos = match ctx.args.value("with") {
        Some(list) => Some(
            list.split(',')
                .map(str::trim)
                .filter(|r| !r.is_empty())
                .map(|r| place::repo(Some(r)).map(|repo| tl_core::project::RepoPick { repo, from: None }).map_err(not_a_repo))
                .collect::<Result<Vec<_>, _>>()?,
        ),
        None => None,
    };
    let mut f: FeatureView = parse(ctx.call(Request::FeatureCreate { repo: repo.clone(), description, from, on: None, only, repos })?)?;
    if prompt.is_some() || ctx.args.flag("approve") {
        f = parse(ctx.call(Request::SpecApprove { repo: repo.clone(), id: f.id.clone() })?)?;
    }
    if let Some(text) = prompt {
        f = parse(ctx.call(Request::MessageSend { repo, id: f.id.clone(), text, agent, allow_commands: None, attachments: Vec::new(), target: None, model: None })?)?;
    }
    let mut text = format!("✓ {} · {}", f.id, f.title);
    if !f.partial_checkout.is_empty() {
        text.push_str(&format!("\n  Checks out only {}", f.partial_checkout.join(", ")));
    }
    if f.last_run.is_some() {
        text.push_str(&format!("\n  {}", show::agent_line(&f)));
    } else if !f.spec_approved {
        text.push_str(&format!("\n  Spec drafted. Approve it with: threadline spec approve {}", f.id));
    }
    Ok(Out::new(serde_json::to_value(&f).unwrap_or_default(), text))
}

fn feature_show(ctx: &mut Ctx) -> Result<Out, Fail> {
    let (id, _) = ctx.feature_at(2)?;
    let f = ctx.feature(&id)?;
    let w = ctx.workers(&id)?;
    let mut v = serde_json::to_value(&f).unwrap_or_default();
    if let Some(obj) = v.as_object_mut() {
        obj.insert("state".into(), json!(w.lead.state));
        obj.insert("said".into(), json!(w.lead.said));
    }
    Ok(Out::new(v, show::feature(&f, &w)))
}

fn send(ctx: &mut Ctx) -> Result<Out, Fail> {
    let (id, named) = ctx.feature_at(1)?;
    let text = ctx.args.words[if named { 2 } else { 1 }..].join(" ");
    if text.trim().is_empty() {
        return Err(Fail::usage("Write the message: threadline run FEAT-3 \"<message>\""));
    }
    let agent = ctx.args.value("agent").map(place::agent).transpose()?;
    let repo = ctx.repo()?;
    let f: FeatureView = parse(ctx.call(Request::MessageSend { repo, id: id.clone(), text, agent, allow_commands: None, attachments: Vec::new(), target: None, model: None })?)?;
    let note = if f.queued.is_empty() { show::agent_line(&f) } else { "Queued; it goes to the agent when its current turn ends.".to_string() };
    Ok(Out::new(serde_json::to_value(&f).unwrap_or_default(), format!("✓ sent to {id} · {note}")))
}

fn stop(ctx: &mut Ctx) -> Result<Out, Fail> {
    let (id, _) = ctx.feature_at(1)?;
    let repo = ctx.repo()?;
    if ctx.args.flag("all") {
        let n = ctx.call(Request::WorkersStop { repo, id: id.clone() })?;
        return Ok(Out::new(n.clone(), format!("Stopped {} agent(s) in {id} and its workers.", n.as_u64().unwrap_or(0))));
    }
    ctx.call(Request::RunStop { repo, id: id.clone() })?;
    Ok(Out::new(Value::Null, format!("Stopped {id}.")))
}

fn checks(ctx: &mut Ctx) -> Result<Out, Fail> {
    let (id, _) = ctx.feature_at(2)?;
    let repo = ctx.repo()?;
    let command = match ctx.args.value("command") {
        Some(c) => c.to_string(),
        None => ctx
            .call(Request::ChecksSuggest { repo: repo.clone(), id: id.clone() })?
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| Fail::new("blocked", "No checks command set for this repository.").with_fix("Pass --command \"npm test\", or set one in the repository's settings."))?,
    };
    let mut f: FeatureView = parse(ctx.call(Request::ChecksRun { repo, id: id.clone(), command: command.clone() })?)?;
    if ctx.args.flag("no-wait") {
        return Ok(Out::new(serde_json::to_value(&f.checks).unwrap_or_default(), format!("Running {command} in {id}.")));
    }
    while f.checks.as_ref().is_some_and(|c| c.running) {
        ctx.client()?.next_event(Duration::from_secs(2))?;
        f = ctx.feature(&id)?;
    }
    let c = f.checks.ok_or("The checks didn't record a result.")?;
    let ok = c.ok == Some(true);
    let tail: Vec<&str> = c.output.lines().rev().take(30).collect();
    let text = format!("{} {} ({} s)\n{}", if ok { "✓ passed:" } else { "✗ failed:" }, c.command, c.duration_ms / 1000, tail.into_iter().rev().collect::<Vec<_>>().join("\n"));
    let mut out = Out::new(serde_json::to_value(&c).unwrap_or_default(), text);
    out.code = if ok { 0 } else { 1 };
    Ok(out)
}

fn ship(ctx: &mut Ctx) -> Result<Out, Fail> {
    let (id, _) = ctx.feature_at(1)?;
    let repo = ctx.repo()?;
    let options: tl_core::ShipOptions = parse(ctx.call(Request::ShipOptions { repo: repo.clone(), id: id.clone() })?)?;
    let method = if ctx.args.flag("merge") { ShipMethod::Merge } else { ShipMethod::PullRequest };
    let blocked = match method {
        ShipMethod::Merge => options.merge_blocked,
        ShipMethod::PullRequest => options.pull_request_blocked,
    };
    if let Some(why) = blocked {
        return Err(Fail::new("blocked", why));
    }
    let f: FeatureView = parse(ctx.call(Request::ShipRun { repo, id: id.clone(), method, text: None, draft: Some(ctx.args.flag("draft")), allow_rules: None })?)?;
    let text = match f.shipped.as_ref() {
        Some(s) => format!("✓ {id} shipped to {}{}", s.target, s.url.as_deref().map(|u| format!(" · {u}")).unwrap_or_default()),
        None => format!("✓ {id} shipped."),
    };
    Ok(Out::new(serde_json::to_value(&f.shipped).unwrap_or_default(), text))
}

fn folder(ctx: &mut Ctx) -> Result<Out, Fail> {
    let (id, _) = ctx.feature_at(1)?;
    let f = ctx.feature(&id)?;
    let repo = ctx.repo()?;
    let v = match &f.last_run {
        Some(r) => json!({ "id": id, "folder": r.worktree, "branch": r.branch, "base": r.base, "exists": std::path::Path::new(&r.worktree).exists(), "kept": f.worktree_kept }),
        None => json!({ "id": id, "folder": format!("{repo}/.threadline/worktrees/{id}"), "branch": null, "base": null, "exists": false, "kept": f.worktree_kept }),
    };
    let text = match &f.last_run {
        Some(r) => format!("{}\nbranch {}\nbase {}", r.worktree, r.branch, r.base),
        None => format!("{id} has no folder yet; it's made when its agent first runs."),
    };
    Ok(Out::new(v, text))
}

fn diff(ctx: &mut Ctx) -> Result<Out, Fail> {
    let (id, _) = ctx.feature_at(1)?;
    let f = ctx.feature(&id)?;
    let run = f.last_run.ok_or_else(|| Fail::new("blocked", format!("{id} has no changes yet.")))?;
    let patch = place::diff(&run.worktree, &run.base)?;
    Ok(Out::new(json!({ "patch": patch }), patch))
}

fn browser_notes(ctx: &mut Ctx, words: &[&str]) -> Result<Out, Fail> {
    let id = place::feature(ctx.args.value("feature")).map_err(no_feature)?;
    let repo = ctx.repo()?;
    let all = ctx.args.flag("all");
    let v = match words {
        [] | ["list"] => ctx.call(Request::AppNotesGet { repo, id })?,
        [verb @ ("resolve" | "reopen"), numbers @ ..] => {
            let mut last = Value::Null;
            for note in browser::note_numbers(numbers)? {
                last = ctx.call(Request::AppNotesResolve { repo: repo.clone(), id: id.clone(), note, resolved: *verb == "resolve" })?;
            }
            last
        }
        [other, ..] => return Err(Fail::usage(format!("browser notes takes resolve <n> or reopen <n>, not {other}."))),
    };
    let view: tl_core::app_notes::AppNotesView = parse(v)?;
    let (data, text) = browser::notes_reply(&view, all);
    Ok(Out::new(data, text))
}

/// Listening ports of the repository's features, of one feature, or with `--all` of every repository.
fn ports(ctx: &mut Ctx) -> Result<Out, Fail> {
    let id = match ctx.word(1) {
        Some(w) => Some(place::feature_id(w).ok_or_else(|| Fail::usage(format!("{w} isn't a feature id. Use one like FEAT-3.")))?),
        None => None,
    };
    let repo = if ctx.args.flag("all") && id.is_none() { None } else { Some(ctx.repo()?) };
    let v = ctx.call(Request::PortsGet { repo, id: id.clone() })?;
    let view: tl_core::PortsView = parse(v.clone())?;
    let none = match &id {
        Some(id) => format!("Nothing of {id} is listening."),
        None => "No ports open. Servers started from a feature's terminals, preview, commands and agent runs show here.".to_string(),
    };
    Ok(Out::new(v, show::ports(&view, &none)))
}

fn terminals(ctx: &mut Ctx, words: &[&str]) -> Result<Out, Fail> {
    let repo = ctx.repo()?;
    let named = ctx.args.value("feature").map(str::to_string);
    let feature = |word: Option<&str>| match word.and_then(place::feature_id) {
        Some(id) => Ok(id),
        None => place::feature(named.as_deref()).map_err(no_feature),
    };
    let agent = ctx.args.value("agent").map(place::agent).transpose()?;
    let title = ctx.args.value("title").map(str::to_string);
    let number = |name: &str| ctx.args.value(name).map(|v| v.parse::<u64>().map_err(|_| Fail::usage(format!("--{name} takes a number, not {v}.")))).transpose();
    let after = number("after")?;
    let keep = terminal::lines(number("lines")?);
    let enter = !ctx.args.flag("no-enter");
    let until = terminal::Until {
        text: ctx.args.value("text").map(str::to_string),
        exit: ctx.args.flag("exit"),
        idle_s: ctx.args.value("idle").map(|v| v.parse::<f64>().map_err(|_| Fail::usage("--idle takes seconds, like 2."))).transpose()?,
        after,
    };
    let timeout = Duration::from_secs(timeout_secs(ctx)?.unwrap_or(60).clamp(1, 3600));
    let mut client = |req: Request| ctx.call(req);
    let call: terminal::Call = &mut client;
    let (data, text) = match words {
        ["list", rest @ ..] => terminal::list(call, &repo, &feature(rest.first().copied())?)?,
        ["create" | "open" | "new", rest @ ..] => terminal::create(call, &repo, &feature(rest.first().copied())?, agent, title.as_deref())?,
        ["read" | "show", pane] => terminal::read(call, &repo, pane, keep, after)?,
        ["send", pane, text @ ..] if !text.is_empty() => terminal::send(call, &repo, pane, &text.join(" "), enter)?,
        ["wait", pane] => {
            let w = terminal::wait(call, &repo, pane, &until, timeout, keep)?;
            let mut out = Out::new(w.data, w.text);
            out.code = match (w.met, out.result["reason"].as_str()) {
                (true, _) => 0,
                (false, Some("timeout")) => 124,
                _ => 1,
            };
            return Ok(out);
        }
        ["split", rest @ ..] if rest.len() <= 2 => {
            let side = rest.iter().copied().find(|w| matches!(*w, "right" | "down" | "vertical" | "horizontal" | "v" | "h"));
            let pane = rest.iter().copied().find(|w| Some(*w) != side);
            terminal::split(call, &repo, &feature(None)?, pane, terminal::dir(side)?, agent)?
        }
        ["close", pane] => terminal::close(call, &repo, &feature(None)?, pane)?,
        ["rename", pane, name @ ..] => terminal::rename(call, &repo, &feature(None)?, pane, Some(name.join(" ")).filter(|n| !n.trim().is_empty()).as_deref())?,
        _ => return Err(Fail::usage("Use: threadline terminal list | create | read <pane> | send <pane> \"<text>\" | wait <pane> | split [pane] [right|down] | rename <pane> \"<title>\" | close <pane>")),
    };
    Ok(Out::new(data, text))
}

fn workers(ctx: &mut Ctx) -> Result<Out, Fail> {
    let (id, _) = ctx.feature_at(1)?;
    let w = ctx.workers(&id)?;
    Ok(Out::new(serde_json::to_value(&w).unwrap_or_default(), show::workers(&w)))
}

pub(crate) fn want(until: &str, s: WorkState) -> Result<bool, Fail> {
    Ok(match until {
        "settled" => s.settled(),
        "done" => s == WorkState::Done,
        "working" => s == WorkState::Working,
        "needs-you" | "needs_you" => s == WorkState::NeedsYou,
        "failed" => s == WorkState::Failed,
        other => return Err(Fail::usage(format!("--until takes settled, done, working, needs-you or failed, not {other}."))),
    })
}

/// The rule files by layer, with what each asks of agents.
pub(crate) fn rules_text(v: &Value) -> String {
    let files: Vec<&Value> = v["files"].as_array().into_iter().flatten().collect();
    if files.is_empty() {
        return "No agent rules here yet: no AGENTS.md, CLAUDE.md, skills or commands.".into();
    }
    let mut out: Vec<String> = Vec::new();
    for (layer, title) in [("global", "Global (this Mac)"), ("team", "Team (committed)"), ("personal", "Personal")] {
        let mine: Vec<&&Value> = files.iter().filter(|f| f["layer"] == layer).collect();
        if mine.is_empty() {
            continue;
        }
        out.push(title.to_string());
        for f in mine {
            let kind = match f["kind"].as_str().unwrap_or("") {
                "instructions" => "",
                "linked" => " (linked doc)",
                "agent" => " (subagent)",
                other => &format!(" ({other})"),
            };
            let applies: Vec<&str> = f["areas"].as_array().into_iter().flatten().chain(f["applies"].as_array().into_iter().flatten()).filter_map(Value::as_str).take(4).collect();
            out.push(format!("  {}{kind} — {}", f["path"].as_str().unwrap_or(""), if applies.is_empty() { "everywhere".to_string() } else { applies.join(", ") }));
            for r in f["rules"].as_array().into_iter().flatten().filter_map(Value::as_str).take(3) {
                out.push(format!("    - {r}"));
            }
        }
    }
    let n = |k: &str| v[k].as_array().map(Vec::len).unwrap_or(0);
    if n("asks") > 0 {
        out.push(format!("{} folder(s) outside the repository wait for an answer on the Rules screen.", n("asks")));
    }
    if n("findings") > 0 {
        out.push(format!("{} conflict(s), repeat(s) or broken pointer(s) to settle on the Rules screen.", n("findings")));
    }
    out.push("One area's rules with its docs and recent changes: threadline context <area>".into());
    out.join("\n")
}

fn tidy_text(v: &Value) -> String {
    let list = v["proposals"].as_array().cloned().unwrap_or_default();
    let mut out = String::new();
    for p in &list {
        let id: String = p["id"].as_str().unwrap_or_default().chars().take(8).collect();
        let op = p.pointer("/change/op").and_then(Value::as_str).unwrap_or_default().replace('_', " ");
        let s = |k: &str| p[k].as_str().unwrap_or_default().to_string();
        out.push_str(&format!("{id}  {} · {op} {}: {} → {}\n", s("group"), s("subject"), s("before"), s("after")));
        if !s("reason").is_empty() {
            out.push_str(&format!("          {}\n", s("reason")));
        }
    }
    if list.is_empty() {
        out.push_str(if v["running"] == true {
            "The agent is looking for clean-ups. Wait with: threadline tidy run --wait"
        } else if let Some(note) = v["note"].as_str() {
            note
        } else if v["ran_ms"].is_null() {
            "Nothing proposed yet. Ask the agent with: threadline tidy run"
        } else {
            "Nothing to tidy."
        });
    } else {
        out.push_str("\nAccept with: threadline tidy accept <id>… (or --all); turn down with: threadline tidy reject <id>…");
    }
    out.trim_end().to_string()
}

fn tidy_run(ctx: &mut Ctx) -> Result<Out, Fail> {
    let repo = ctx.repo()?;
    let mut v = ctx.call(Request::TidyRun { repo })?;
    if ctx.args.flag("wait") {
        let timeout = timeout_secs(ctx)?;
        let started = Instant::now();
        while v["running"] == true {
            if timed_out(timeout, started) {
                return Ok(still_waiting(v.clone(), tidy_text(&v)));
            }
            std::thread::sleep(Duration::from_millis(1500));
            let repo = ctx.repo()?;
            v = ctx.call(Request::TidyGet { repo })?;
        }
    }
    Ok(Out::new(v.clone(), tidy_text(&v)))
}

fn tidy_decide(ctx: &mut Ctx, accept: bool, given: &[&str]) -> Result<Out, Fail> {
    let repo = ctx.repo()?;
    let v = ctx.call(Request::TidyGet { repo: repo.clone() })?;
    let known: Vec<String> = v["proposals"].as_array().into_iter().flatten().filter_map(|p| p["id"].as_str().map(str::to_string)).collect();
    let ids: Vec<String> = if accept && ctx.args.flag("all") {
        known
    } else {
        if given.is_empty() {
            return Err(Fail::usage(if accept { "Name the proposals to accept, or pass --all." } else { "Name the proposals to reject." }).with_fix("threadline tidy lists them with their ids."));
        }
        given
            .iter()
            .map(|g| {
                let hits: Vec<&String> = known.iter().filter(|k| g.len() >= 6 && k.starts_with(*g)).collect();
                match hits.as_slice() {
                    [one] => Ok((*one).clone()),
                    [] => Err(Fail::new("rejected", format!("No proposal waiting has the id {g}.")).with_fix("threadline tidy lists them.")),
                    _ => Err(Fail::usage(format!("{g} fits more than one proposal; give more of its id."))),
                }
            })
            .collect::<Result<_, _>>()?
    };
    if ids.is_empty() {
        return Ok(Out::new(v.clone(), "Nothing to accept."));
    }
    if accept {
        let done = ctx.call(Request::TidyAccept { repo, ids })?;
        let skipped = done["skipped"].as_u64().unwrap_or(0);
        let text = format!("Applied {} and committed them{}.", done["applied"].as_u64().unwrap_or(0), if skipped > 0 { format!("; {skipped} no longer fit and were left out") } else { String::new() });
        return Ok(Out::new(done, text));
    }
    let n = ids.len();
    let v = ctx.call(Request::TidyReject { repo, ids })?;
    Ok(Out::new(v, format!("Turned down {n}; they won't be proposed again.")))
}

fn timeout_secs(ctx: &Ctx) -> Result<Option<u64>, Fail> {
    ctx.args.value("timeout").map(|t| t.parse::<u64>().map_err(|_| Fail::usage("--timeout takes seconds, like 540."))).transpose()
}

fn timed_out(timeout: Option<u64>, started: Instant) -> bool {
    timeout.is_some_and(|t| started.elapsed() >= Duration::from_secs(t))
}

fn still_waiting(result: Value, text: String) -> Out {
    let mut out = Out::new(result, text);
    out.code = 124;
    out
}

/// Until the screen's journeys have run and none of them is queued; exit code 1 when the last run failed.
fn wait_map(ctx: &mut Ctx, screen: &str, timeout: Option<u64>) -> Result<Out, Fail> {
    let started = Instant::now();
    loop {
        let repo = ctx.repo()?;
        let map: tl_core::map::MapView = parse(ctx.call(Request::MapGet { repo })?)?;
        let s = map.screens.iter().find(|s| s.id == screen).ok_or_else(|| Fail::new("rejected", format!("There's no screen {screen} on the map.")))?;
        let busy = s.last_run.as_ref().is_some_and(|r| r.running) || s.latest.as_ref().is_some_and(|r| r.running) || map.queue.has(None, screen);
        if !busy {
            let latest = s.latest.clone();
            let passed = latest.as_ref().is_some_and(|r| r.passed);
            let text = match &latest {
                Some(r) if r.steps == 0 => format!("{} {screen} {}", if r.passed { "✓" } else { "✗" }, if r.passed { "passed" } else { "failed" }),
                Some(r) => format!("{} {screen}: {} of {} steps passed", if r.passed { "✓" } else { "✗" }, r.steps_passed, r.steps),
                None => format!("{screen} has no recorded run."),
            };
            let mut out = Out::new(json!({ "screen": screen, "latest": latest }), text);
            out.code = if passed { 0 } else { 1 };
            return Ok(out);
        }
        if timed_out(timeout, started) {
            return Ok(still_waiting(json!({ "screen": screen, "timed_out": true }), format!("{screen} is still running; run wait again to keep waiting.")));
        }
        ctx.client()?.next_event(Duration::from_secs(2))?;
    }
}

fn map_run_all(ctx: &mut Ctx) -> Result<Out, Fail> {
    let scope = match (ctx.args.flag("failing"), ctx.args.flag("out-of-date")) {
        (true, true) => return Err(Fail::usage("Pick one of --failing and --out-of-date.")),
        (true, false) => tl_core::RunScope::Failing,
        (false, true) => tl_core::RunScope::Stale,
        _ => tl_core::RunScope::All,
    };
    let repo = ctx.repo()?;
    let queue: tl_core::QueueView = parse(ctx.call(Request::MapRunAll { repo, scope })?)?;
    let batch = queue.batch.ok_or("Run all didn't start.")?;
    if !ctx.args.flag("wait") {
        let names: Vec<&str> = batch.items.iter().map(|i| i.screen.as_str()).collect();
        return Ok(Out::new(serde_json::to_value(&batch).unwrap_or_default(), format!("Running {} screens one after another: {}. Watch them on the Map, or wait with --wait.", names.len(), names.join(", "))));
    }
    let timeout = timeout_secs(ctx)?;
    let started = Instant::now();
    loop {
        let repo = ctx.repo()?;
        let map: tl_core::map::MapView = parse(ctx.call(Request::MapGet { repo })?)?;
        let Some(b) = map.queue.batch.filter(|b| b.id == batch.id) else { return Err("Run all was cleared before it finished.".into()) };
        if b.finished_ms.is_some() {
            return Ok(batch_summary(&b));
        }
        if timed_out(timeout, started) {
            return Ok(still_waiting(json!({ "batch": b.id, "timed_out": true }), format!("{} of {} screens done; they keep running.", b.done(), b.items.len())));
        }
        ctx.client()?.next_event(Duration::from_secs(2))?;
    }
}

/// One line per screen, then the totals; exit code 1 when one failed or Run all was stopped.
fn batch_summary(b: &tl_core::RunBatch) -> Out {
    use tl_core::BatchOutcome as O;
    let mut text = String::new();
    for i in &b.items {
        let (mark, word) = match i.outcome {
            Some(O::Passed) => ("✓", "passed"),
            Some(O::Failed) => ("✗", "failed"),
            Some(O::Stopped) => ("-", "stopped"),
            Some(O::Blocked) => ("!", "blocked by the Mac"),
            Some(O::Skipped) | None => ("-", "skipped"),
        };
        let why = i.env.as_deref().filter(|_| i.outcome == Some(O::Blocked)).map(|e| format!(" ({e})")).unwrap_or_default();
        text.push_str(&format!("{mark} {} {word}{why}{}\n", i.screen, i.run.as_deref().map(|r| format!(" · {r}")).unwrap_or_default()));
    }
    let failed = b.count(O::Failed);
    let blocked = b.count(O::Blocked);
    let blocked_text = if blocked > 0 { format!(" · {blocked} blocked by the Mac") } else { String::new() };
    text.push_str(&format!("{} passed · {failed} failed{blocked_text}{}", b.count(O::Passed), if b.stopped { " · stopped" } else { "" }));
    let mut out = Out::new(serde_json::to_value(b).unwrap_or_default(), text);
    out.code = if failed > 0 || blocked > 0 || b.stopped { 1 } else { 0 };
    out
}

/// Until the feature's checks have finished; exit code 1 when they failed.
fn wait_checks(ctx: &mut Ctx, id: &FeatureId, timeout: Option<u64>) -> Result<Out, Fail> {
    let started = Instant::now();
    loop {
        let f = ctx.feature(id)?;
        let c = f.checks.ok_or_else(|| Fail::new("blocked", format!("{id} has no checks yet.")).with_fix(format!("Run them with: threadline checks run {id}")))?;
        if !c.running {
            let ok = c.ok == Some(true);
            let mut out = Out::new(serde_json::to_value(&c).unwrap_or_default(), format!("{id} checks {}: {}", if ok { "passed" } else { "failed" }, c.command));
            out.code = if ok { 0 } else { 1 };
            return Ok(out);
        }
        if timed_out(timeout, started) {
            return Ok(still_waiting(json!({ "id": id, "timed_out": true }), format!("{id} checks are still running; run wait again to keep waiting.")));
        }
        ctx.client()?.next_event(Duration::from_secs(2))?;
    }
}

fn wait(ctx: &mut Ctx) -> Result<Out, Fail> {
    if let Some(screen) = ctx.args.value("map").map(str::to_string) {
        let timeout = timeout_secs(ctx)?;
        return wait_map(ctx, &screen, timeout);
    }
    if ctx.args.flag("checks") {
        let (id, _) = ctx.feature_at(1)?;
        let timeout = timeout_secs(ctx)?;
        return wait_checks(ctx, &id, timeout);
    }
    let mut ids: Vec<FeatureId> = Vec::new();
    for w in &ctx.args.words[1..] {
        ids.push(place::feature_id(w).ok_or_else(|| Fail::usage(format!("{w} isn't a feature. Use an id like FEAT-3.")))?);
    }
    if ids.is_empty() {
        ids.push(place::feature(None).map_err(no_feature)?);
    }
    let until = ctx.args.value("until").unwrap_or("settled").to_string();
    want(&until, WorkState::Done)?;
    let any = ctx.args.flag("any");
    let timeout = timeout_secs(ctx)?;
    let started = Instant::now();
    loop {
        let mut states = Vec::new();
        for id in &ids {
            let f = ctx.feature(id)?;
            states.push((id.clone(), WorkState::of(&f), f.asked.as_ref().map(|a| a.text.clone())));
        }
        let matched: Vec<bool> = states.iter().map(|(_, s, _)| want(&until, *s)).collect::<Result<_, _>>()?;
        let asking = until != "working" && states.iter().any(|(_, s, _)| *s == WorkState::NeedsYou);
        let met = if any { matched.iter().any(|m| *m) } else { matched.iter().all(|m| *m) };
        let timed_out = timeout.is_some_and(|t| started.elapsed() >= Duration::from_secs(t));
        if met || asking || timed_out {
            let rows: Vec<Value> = states.iter().map(|(id, s, q)| json!({ "id": id, "state": s, "question": q })).collect();
            let mut text: String = states
                .iter()
                .map(|(id, s, q)| format!("{id} {}{}\n", show::state_word(*s), q.as_deref().map(|q| format!(" · asked: {q}")).unwrap_or_default()))
                .collect();
            if !met && !asking {
                text.push_str("Still waiting; run wait again to keep waiting.\n");
            }
            let mut out = Out::new(json!({ "met": met, "timed_out": !met && !asking, "features": rows }), text);
            out.code = if met || asking { 0 } else { 124 };
            return Ok(out);
        }
        let left = timeout.map(|t| Duration::from_secs(t).saturating_sub(started.elapsed())).unwrap_or(Duration::from_secs(5));
        ctx.client()?.next_event(left.min(Duration::from_secs(5)))?;
    }
}

fn ask_docs(ctx: &mut Ctx, question: &str) -> Result<Out, Fail> {
    if question.trim().is_empty() {
        return Err(Fail::usage("Ask a question.").with_fix("threadline docs ask \"how are refunds limited?\""));
    }
    let repo = ctx.repo()?;
    let v = ctx.call(Request::DocsAsk { repo, question: question.to_string(), passages_only: Some(ctx.args.flag("passages")) })?;
    let mut view: tl_core::ask::AskView = parse(v)?;
    let timeout = timeout_secs(ctx)?.or(Some(180));
    let started = Instant::now();
    while view.state == tl_core::ask::AskState::Answering {
        if timed_out(timeout, started) {
            let repo = ctx.repo()?;
            view = parse(ctx.call(Request::DocsAskStop { repo, id: view.id.clone() })?)?;
            return Ok(still_waiting(serde_json::to_value(&view).unwrap_or_default(), tl_core::ask::compact(&view).trim_end().to_string()));
        }
        std::thread::sleep(Duration::from_millis(400));
        let repo = ctx.repo()?;
        view = parse(ctx.call(Request::DocsAsked { repo, id: view.id.clone() })?)?;
    }
    let mut out = Out::new(serde_json::to_value(&view).unwrap_or_default(), tl_core::ask::compact(&view).trim_end().to_string());
    out.code = u8::from(view.not_found || view.state == tl_core::ask::AskState::Failed);
    Ok(out)
}

/// Inside a feature this asks its lead or the person; anywhere else it asks the docs.
fn ask(ctx: &mut Ctx, question: &str) -> Result<Out, Fail> {
    let Ok(id) = place::feature(None) else { return ask_docs(ctx, question) };
    let timeout_s = ctx.args.value("timeout").map(|t| t.parse::<u32>().map_err(|_| Fail::usage("--timeout takes seconds, like 600."))).transpose()?;
    let repo = ctx.repo()?;
    let v = ctx.call(Request::WorkerAsk { repo, id, question: question.to_string(), timeout_s })?;
    match v.get("answer").and_then(Value::as_str) {
        Some(answer) => Ok(Out::new(v.clone(), answer.to_string())),
        None => {
            let mut out = Out::new(v, "No answer yet. Finish your turn and say what you're waiting for; the answer comes as your next message.");
            out.code = 3;
            Ok(out)
        }
    }
}

fn reply(ctx: &mut Ctx) -> Result<Out, Fail> {
    let id = ctx.word(1).and_then(place::feature_id).ok_or_else(|| Fail::usage("Name the feature to answer: threadline reply FEAT-4 \"<answer>\""))?;
    let answer = ctx.args.words[2..].join(" ");
    if answer.trim().is_empty() {
        return Err(Fail::usage("Write the answer: threadline reply FEAT-4 \"<answer>\""));
    }
    let repo = ctx.repo()?;
    let f: FeatureView = parse(ctx.call(Request::WorkerReply { repo, id: id.clone(), answer })?)?;
    Ok(Out::new(serde_json::to_value(&f).unwrap_or_default(), format!("✓ sent · {id} continues")))
}

/// What `threadline search` and the `search_sessions` tool ask, from what was typed.
#[derive(Default)]
pub(crate) struct SearchFilters<'a> {
    pub agent: Option<&'a str>,
    pub role: Option<&'a str>,
    pub since: Option<&'a str>,
    pub until: Option<&'a str>,
    pub cursor: Option<&'a str>,
    pub limit: Option<u32>,
}

pub(crate) fn search_query(query: &str, repo: Option<String>, filters: SearchFilters) -> Result<tl_core::session_search::SessionSearchQuery, Fail> {
    use tl_core::session_search as ss;
    let SearchFilters { agent, role, since, until, cursor, limit } = filters;
    if query.trim().is_empty() {
        return Err(Fail::usage("Say what to search for: threadline search \"free shipping\"."));
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    let when = |name: &str, text: Option<&str>| match text {
        None => Ok(None),
        Some(t) => ss::parse_when(t, now).map(Some).ok_or_else(|| Fail::usage(format!("{name} takes 7d, 12h, 2w or a day like 2026-12-01, not {t}."))),
    };
    let role = match role {
        None => None,
        Some(r) => Some(ss::role_from(r).ok_or_else(|| Fail::usage(format!("The role is user (what you asked), agent (what it said) or tool (its tool calls), not {r}.")))?),
    };
    Ok(ss::SessionSearchQuery {
        query: query.trim().to_string(),
        repos: repo.into_iter().collect(),
        agent: agent.map(ss::agent_key),
        role,
        from_ms: when("--since", since)?,
        to_ms: when("--until", until)?,
        cursor: cursor.map(str::to_string),
        limit,
    })
}

fn search(ctx: &mut Ctx, query: &str) -> Result<Out, Fail> {
    if ctx.args.flag("rebuild") {
        ctx.call(Request::SessionsReindex)?;
        if query.trim().is_empty() {
            return Ok(Out::new(Value::Null, "Emptied the session search index. The next search reads the session files again."));
        }
    }
    let repo = if ctx.args.flag("all") { None } else { ctx.repo().ok() };
    let limit = match ctx.args.value("limit") {
        None => None,
        Some(n) => Some(n.parse::<u32>().map_err(|_| Fail::usage(format!("--limit takes a number, not {n}.")))?),
    };
    let filters = SearchFilters { agent: ctx.args.value("agent"), role: ctx.args.value("role"), since: ctx.args.value("since"), until: ctx.args.value("until"), cursor: ctx.args.value("cursor"), limit };
    let q = search_query(query, repo, filters)?;
    let started = std::time::Instant::now();
    loop {
        let v = ctx.call(Request::SessionsSearch { search: q.clone() })?;
        let page: tl_core::session_search::SessionSearchPage = parse(v.clone())?;
        if page.indexing.is_none() || ctx.args.flag("no-wait") || started.elapsed() > std::time::Duration::from_secs(120) {
            return Ok(Out::new(v, tl_core::session_search::compact(&page)));
        }
    }
}

/// Starts a feature from a pull request or issue address; with one already tied to it, says which instead (unless --new).
fn feature_from(ctx: &mut Ctx, link: &str) -> Result<Out, Fail> {
    let repo = ctx.repo()?;
    let found: tl_core::links::LinkFound = parse(ctx.call(Request::LinksFind { repo: repo.clone(), query: link.to_string() })?)?;
    if !ctx.args.flag("new") && !found.features.is_empty() {
        let text = format!("Already here:\n{}\nStart another with --new.", tl_core::links::found_lines(&found));
        return Ok(Out::new(serde_json::to_value(&found).unwrap_or_default(), text));
    }
    let f: FeatureView = parse(ctx.call(Request::FeatureFromLink { repo, url: link.to_string() })?)?;
    let from = f.branch_from.as_ref().map(|b| format!(" on top of {b}")).unwrap_or_default();
    Ok(Out::new(serde_json::to_value(&f).unwrap_or_default(), format!("Started {} · {}{from}.", f.id, f.title)))
}

fn reference(ctx: &mut Ctx, words: &[&str]) -> Result<Out, Fail> {
    let repo = ctx.repo()?;
    let feature = |word: Option<&str>| match word.and_then(place::feature_id) {
        Some(id) => Ok((id, true)),
        None => place::feature(None).map(|id| (id, false)).map_err(no_feature),
    };
    let listed = |f: &FeatureView| Out::new(serde_json::to_value(&f.references).unwrap_or_default(), tl_core::links::reference_lines(&f.references));
    match words {
        ["find", link] => {
            let v = ctx.call(Request::LinksFind { repo, query: link.to_string() })?;
            let found: tl_core::links::LinkFound = parse(v.clone())?;
            Ok(Out::new(v, tl_core::links::found_lines(&found)))
        }
        [] | ["list"] | ["list", _] => {
            let (id, _) = feature(words.get(1).copied())?;
            let f: FeatureView = parse(ctx.call(Request::FeatureGet { repo, id })?)?;
            Ok(listed(&f))
        }
        ["add", rest @ ..] | ["remove", rest @ ..] if !rest.is_empty() && rest.len() <= 2 => {
            let (id, named) = feature(rest.first().copied().filter(|_| rest.len() == 2))?;
            let url = rest[usize::from(named)].to_string();
            let request = if words[0] == "add" { Request::ReferencesAdd { repo, id, url, title: ctx.args.value("title").map(str::to_string) } } else { Request::ReferencesRemove { repo, id, url } };
            let f: FeatureView = parse(ctx.call(request)?)?;
            Ok(listed(&f))
        }
        _ => Err(Fail::usage("Use: threadline reference list [FEAT-n] | add [FEAT-n] <url> [--title …] | remove [FEAT-n] <url> | find <url or key>.")),
    }
}
