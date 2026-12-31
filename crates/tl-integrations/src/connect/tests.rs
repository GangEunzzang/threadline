use super::tools::{CodeLogin, MemoryVault, Tools, Vault};
use super::*;
use crate::http::{Request, Response};
use std::io::{Read, Write};
use std::net::TcpStream;

/// A stand-in OAuth server: hands out tokens for the one code it issued, renews them once, and says who signed in.
#[derive(Default)]
struct FakeOauth {
    seen: Mutex<Vec<Request>>,
    refuse_refresh: AtomicBool,
}

impl Http for FakeOauth {
    fn send(&self, req: &Request) -> PortResult<Response> {
        self.seen.lock().expect("seen").push(req.clone());
        let form = req.form.clone().unwrap_or_default();
        let ok = |body: serde_json::Value| Ok(Response { status: 200, body });
        let auth = req.headers.iter().find(|(k, _)| k == "Authorization").map(|(_, v)| v.clone()).unwrap_or_default();
        if req.url.ends_with("/oauth/token") {
            if form.contains("grant_type=authorization_code") {
                assert!(form.contains("code=good-code") && form.contains("code_verifier="), "{form}");
                return ok(serde_json::json!({ "access_token": "at-1", "refresh_token": "rt-1", "expires_in": 7200, "token_type": "Bearer" }));
            }
            if self.refuse_refresh.load(Ordering::SeqCst) {
                return Ok(Response { status: 400, body: serde_json::json!({ "error": "invalid_grant" }) });
            }
            assert!(form.contains("refresh_token=rt-1"), "{form}");
            return ok(serde_json::json!({ "access_token": "at-2", "refresh_token": "rt-2", "expires_in": 86400 }));
        }
        if req.url.ends_with("/linear/api") {
            if !auth.starts_with("Bearer at-") && auth != "lin_api_env" {
                return Ok(Response { status: 401, body: serde_json::json!({ "message": "bad token" }) });
            }
            return ok(serde_json::json!({ "data": { "viewer": { "name": "Ada Lovelace", "email": "ada@acme.dev", "avatarUrl": "https://img.example/ada.png" }, "organization": { "name": "Acme" } } }));
        }
        if req.url.ends_with("/gitlab/api/user") {
            return ok(serde_json::json!({ "name": "Grace", "username": "grace", "avatar_url": "https://img.example/g.png" }));
        }
        Ok(Response { status: 404, body: serde_json::json!({ "message": format!("no route {}", req.url) }) })
    }
}

#[derive(Default)]
struct FakeTools {
    env: BTreeMap<String, String>,
    runs: BTreeMap<String, String>,
}

impl Tools for FakeTools {
    fn env(&self, name: &str) -> Option<String> {
        self.env.get(name).cloned()
    }
    fn run(&self, program: &str, args: &[&str]) -> Option<String> {
        self.runs.get(&format!("{program} {}", args.join(" "))).cloned()
    }
    fn home_file(&self, _path: &str) -> Option<String> {
        None
    }
    fn github_login(&self) -> PortResult<CodeLogin> {
        Ok(CodeLogin { code: "ABCD-1234".into(), url: "https://github.com/login/device".into(), wait: Box::new(|| Ok(())), cancel: Box::new(|| {}) })
    }
}

fn setup(tools: FakeTools) -> (Connections, Arc<FakeOauth>, Arc<MemoryVault>) {
    let http = Arc::new(FakeOauth::default());
    let vault = Arc::new(MemoryVault::default());
    let c = Connections::new(http.clone(), vault.clone(), Arc::new(tools), Some("http://oauth.test".into()), 0);
    (c, http, vault)
}

/// What the browser does after the person approves: follow the redirect back to the loopback address.
fn approve(url: &str, code: &str) -> String {
    let q = oauth::query(url);
    let get = |k: &str| q.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone()).expect(k);
    let redirect = get("redirect_uri");
    let addr = redirect.trim_start_matches("http://").trim_end_matches("/callback").to_string();
    let mut s = TcpStream::connect(addr).expect("loopback");
    write!(s, "GET /callback?code={code}&state={} HTTP/1.1\r\nHost: x\r\n\r\n", get("state")).expect("write");
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    out
}

/// Moves the sign-in's end to now, as if a day had passed.
fn age(vault: &MemoryVault) {
    let mut rec: serde_json::Value = serde_json::from_str(&vault.get("connect.linear").expect("record")).expect("json");
    rec["expires_at"] = oauth::now_ms().into();
    vault.set("connect.linear", Some(&rec.to_string())).expect("save");
}

fn wait_done(c: &Connections, id: &str) -> SignInStatus {
    for _ in 0..100 {
        let s = c.status(id);
        if s != SignInStatus::Waiting {
            return s;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    SignInStatus::Waiting
}

#[test]
fn without_a_client_id_linear_asks_to_register_once() {
    let (c, _, _) = setup(FakeTools::default());
    let linear = c.get(Service::Linear);
    assert_eq!((linear.state, linear.way), (LinkState::Off, SignInWay::Register));
    let help = linear.register.expect("register help");
    assert_eq!(help.redirect, "http://127.0.0.1:53117/callback");
    assert!(help.url.starts_with("https://linear.app/settings/api/applications") && !help.secret);
    assert!(c.start(Service::Linear, None).is_err());
    assert!(c.register(Service::Jira, "id", None, None).is_err(), "Jira wants the secret too");
    let after = c.register(Service::Linear, " lin-client ", None, None).expect("register");
    assert_eq!(after.way, SignInWay::Browser);
}

#[test]
fn linear_signs_in_through_the_browser_and_renews() {
    let (c, http, vault) = setup(FakeTools::default());
    c.register(Service::Linear, "lin-client", None, None).expect("register");
    let started = c.start(Service::Linear, None).expect("start");
    assert!(started.url.starts_with("http://oauth.test/linear/oauth/authorize?client_id=lin-client") && started.code.is_none());
    let page = approve(&started.url, "good-code");
    assert!(page.contains("Connected"), "{page}");
    let SignInStatus::Done { connection } = wait_done(&c, &started.id) else { panic!("not done: {:?}", c.status(&started.id)) };
    assert_eq!((connection.state, connection.via), (LinkState::Connected, Some(LinkVia::Browser)));
    let account = connection.account.expect("account");
    assert_eq!((account.name.as_str(), account.avatar.as_deref()), ("Ada Lovelace", Some("https://img.example/ada.png")));
    assert_eq!(connection.place.as_deref(), Some("Acme"));
    assert_eq!(vault.get("linear").as_deref(), Some("Bearer at-1"), "issues and the Linear bot read this item");

    c.refresh_due();
    assert_eq!(vault.get("linear").as_deref(), Some("Bearer at-1"), "not due for two hours");
    age(&vault);
    c.refresh_due();
    assert_eq!(vault.get("linear").as_deref(), Some("Bearer at-2"));
    let refreshes = http.seen.lock().expect("seen").iter().filter(|r| r.form.as_deref().is_some_and(|f| f.contains("grant_type=refresh_token"))).count();
    assert_eq!(refreshes, 1);
    c.refresh_due();
    assert_eq!(http.seen.lock().expect("seen").iter().filter(|r| r.form.as_deref().is_some_and(|f| f.contains("grant_type=refresh_token"))).count(), 1, "not due again for a day");
}

#[test]
fn a_refused_renewal_shows_expired_then_reconnects() {
    let (c, http, vault) = setup(FakeTools::default());
    c.register(Service::Linear, "lin-client", None, None).expect("register");
    let started = c.start(Service::Linear, None).expect("start");
    approve(&started.url, "good-code");
    assert!(matches!(wait_done(&c, &started.id), SignInStatus::Done { .. }));
    http.refuse_refresh.store(true, Ordering::SeqCst);
    age(&vault);
    c.refresh_due();
    assert_eq!(c.get(Service::Linear).state, LinkState::Expired);

    http.refuse_refresh.store(false, Ordering::SeqCst);
    let again = c.start(Service::Linear, None).expect("reconnect");
    approve(&again.url, "good-code");
    assert!(matches!(wait_done(&c, &again.id), SignInStatus::Done { .. }));
    assert_eq!(c.get(Service::Linear).state, LinkState::Connected);

    c.disconnect(Service::Linear).expect("disconnect");
    assert_eq!(c.get(Service::Linear).state, LinkState::Off);
    assert!(vault.get("linear").is_none() && vault.get("connect.linear").is_none());
}

#[test]
fn a_wrong_state_or_a_refusal_never_connects() {
    let (c, _, vault) = setup(FakeTools::default());
    c.register(Service::Linear, "lin-client", None, None).expect("register");
    let started = c.start(Service::Linear, None).expect("start");
    let forged = started.url.replace("state=", "state=x");
    assert!(approve(&forged, "good-code").starts_with("HTTP/1.1 400"));
    let q = oauth::query(&started.url);
    let redirect = q.iter().find(|(k, _)| k == "redirect_uri").map(|(_, v)| v.clone()).expect("redirect");
    let state = q.iter().find(|(k, _)| k == "state").map(|(_, v)| v.clone()).expect("state");
    let mut s = TcpStream::connect(redirect.trim_start_matches("http://").trim_end_matches("/callback")).expect("loopback");
    write!(s, "GET /callback?error=access_denied&state={state} HTTP/1.1\r\n\r\n").expect("write");
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    assert!(matches!(wait_done(&c, &started.id), SignInStatus::Failed { message } if message == "access_denied"));
    assert!(vault.get("linear").is_none());
}

#[test]
fn a_pasted_key_replaces_the_sign_in() {
    let (c, _, vault) = setup(FakeTools::default());
    c.register(Service::Linear, "lin-client", None, None).expect("register");
    let started = c.start(Service::Linear, None).expect("start");
    approve(&started.url, "good-code");
    wait_done(&c, &started.id);
    vault.set("linear", Some("lin_api_pasted")).expect("paste");
    let linear = c.get(Service::Linear);
    assert_eq!((linear.state, linear.via, linear.account), (LinkState::Connected, Some(LinkVia::Key), None));
    c.refresh_due();
    assert_eq!(vault.get("linear").as_deref(), Some("lin_api_pasted"), "renewing never overwrites a pasted key");
}

#[test]
fn uses_logins_already_on_this_mac() {
    let mut tools = FakeTools::default();
    tools.env.insert("LINEAR_API_KEY".into(), "lin_api_env".into());
    tools.runs.insert("glab config get token --host gitlab.com".into(), "glpat-from-glab".into());
    tools.runs.insert("gh auth status --hostname github.com".into(), String::new());
    tools.runs.insert("gh api user".into(), r#"{"login":"octo","name":"Octo Cat","avatar_url":"https://img.example/o.png"}"#.into());
    let (c, _, vault) = setup(tools);
    let all = c.list();
    let linear = all.iter().find(|x| x.service == Service::Linear).expect("linear");
    assert_eq!(linear.found, vec![FoundLogin { id: "env:LINEAR_API_KEY".into(), via: LinkVia::Env, source: "LINEAR_API_KEY".into() }]);
    let github = all.iter().find(|x| x.service == Service::Github).expect("github");
    assert_eq!((github.state, github.via, github.account.as_ref().map(|a| a.login.as_str())), (LinkState::Connected, Some(LinkVia::Cli), Some("octo")));

    let linked = c.use_found(Service::Linear, "env:LINEAR_API_KEY").expect("use env");
    assert_eq!((linked.state, linked.via), (LinkState::Connected, Some(LinkVia::Env)));
    assert_eq!(vault.get("linear").as_deref(), Some("lin_api_env"), "a personal key is sent without Bearer");

    let gitlab = c.use_found(Service::Gitlab, "glab").expect("use glab");
    assert_eq!(gitlab.account.map(|a| a.login), Some("grace".into()));
    let fields: BTreeMap<String, String> = serde_json::from_str(&vault.get("host.gitlab").expect("host item")).expect("json");
    assert_eq!(fields.get("auth").map(String::as_str), Some("bearer"));
    assert_eq!(fields.get("url").map(String::as_str), Some("https://gitlab.com"));
    assert!(c.use_found(Service::Gitlab, "env:NOPE").is_err());
}

#[test]
fn github_signs_in_with_a_one_time_code() {
    let (c, _, _) = setup(FakeTools::default());
    assert_eq!(c.get(Service::Github).way, SignInWay::Code);
    let started = c.start(Service::Github, None).expect("start");
    assert_eq!((started.code.as_deref(), started.url.as_str()), (Some("ABCD-1234"), "https://github.com/login/device"));
    assert!(matches!(wait_done(&c, &started.id), SignInStatus::Done { .. }));
    assert!(c.disconnect(Service::Github).is_err());
}

#[test]
fn a_star_is_read_and_given_through_gh() {
    let ask = "gh api graphql --hostname github.com -f query={repository(owner:\"GangEunzzang\",name:\"threadline\"){viewerHasStarred}} --jq .data.repository.viewerHasStarred";
    let give = "gh api --method PUT --hostname github.com --silent user/starred/GangEunzzang/threadline";
    let with = |runs: &[(&str, &str)]| setup(FakeTools { runs: runs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..FakeTools::default() }).0;
    assert_eq!(with(&[(ask, "true")]).starred(), Some(true));
    assert_eq!(with(&[(ask, "false")]).starred(), Some(false));
    assert_eq!(with(&[(ask, "null")]).starred(), None);
    assert_eq!(with(&[]).starred(), None, "no gh, or not signed in");
    assert!(with(&[(give, "")]).star());
    assert!(!with(&[]).star());
}
