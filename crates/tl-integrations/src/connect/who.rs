use super::Inner;
use super::oauth::Endpoints;
use crate::http::{basic, call, Request};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use tl_core::ports::{PortError, PortResult};
use tl_core::{LinkedAccount, Service};

pub enum Auth {
    Bearer(String),
    /// Sent as is, like a Linear personal API key.
    Raw(String),
    Basic(String, String),
}

impl Auth {
    fn header(&self) -> String {
        match self {
            Auth::Bearer(t) => format!("Bearer {t}"),
            Auth::Raw(t) => t.clone(),
            Auth::Basic(user, t) => basic(user, t),
        }
    }
}

pub struct Who {
    pub account: LinkedAccount,
    /// The site or organization the token works in.
    pub place: Option<String>,
    pub extra: BTreeMap<String, String>,
}

pub fn account(name: Option<&str>, login: Option<&str>, avatar: Option<&str>) -> Option<LinkedAccount> {
    let login = login.filter(|l| !l.is_empty()).or(name)?.to_string();
    let name = name.filter(|n| !n.is_empty()).map(String::from).unwrap_or_else(|| login.clone());
    Some(LinkedAccount { name, login, avatar: avatar.filter(|a| a.starts_with("https://") || a.starts_with("http://")).map(String::from) })
}

fn nobody(service: Service) -> PortError {
    PortError::new(tl_core::t!("{} didn't say who signed in.", "{}에서 누가 로그인했는지 알 수 없어요.", service.label()))
}

/// Who the token belongs to, and where it works.
pub fn whoami(inner: &Inner, service: Service, ends: &Endpoints, auth: &Auth, server: Option<&str>) -> PortResult<Who> {
    let http = inner.http.as_ref();
    let get = |url: String| call(http, Request::new("GET", url).header("Authorization", auth.header()).header("Accept", "application/json"));
    let one = |account: Option<LinkedAccount>| -> PortResult<Who> { Ok(Who { account: account.ok_or_else(|| nobody(service))?, place: None, extra: BTreeMap::new() }) };
    match service {
        Service::Linear => {
            let v = call(http, Request::new("POST", ends.api.clone()).header("Authorization", auth.header()).json(json!({ "query": "{ viewer { name displayName email avatarUrl } organization { name urlKey } }" })))?;
            if let Some(err) = v["errors"][0]["message"].as_str() {
                return Err(PortError::new(err.to_string()));
            }
            let me = &v["data"]["viewer"];
            let mut who = one(account(me["name"].as_str(), me["email"].as_str(), me["avatarUrl"].as_str()))?;
            who.place = v["data"]["organization"]["name"].as_str().map(String::from);
            Ok(who)
        }
        Service::Gitlab => {
            let me = get(format!("{}/user", ends.api))?;
            let mut who = one(account(me["name"].as_str(), me["username"].as_str(), me["avatar_url"].as_str()))?;
            who.place = server.map(String::from).or(Some("https://gitlab.com".into()));
            Ok(who)
        }
        Service::Gitea => {
            let me = get(format!("{}/user", ends.api))?;
            let mut who = one(account(me["full_name"].as_str(), me["login"].as_str(), me["avatar_url"].as_str()))?;
            who.place = server.map(String::from);
            Ok(who)
        }
        Service::Bitbucket => {
            let me = get(format!("{}/user", ends.api))?;
            one(account(me["display_name"].as_str(), me["username"].as_str().or(me["nickname"].as_str()), me["links"]["avatar"]["href"].as_str()))
        }
        Service::Azure => {
            let me = get(format!("{}/_apis/profile/profiles/me?api-version=7.1", ends.api))?;
            let mut who = one(account(me["displayName"].as_str(), me["emailAddress"].as_str(), None))?;
            let id = me["id"].as_str().unwrap_or_default();
            let orgs = get(format!("{}/_apis/accounts?memberId={id}&api-version=7.1", ends.api)).unwrap_or(Value::Null);
            who.place = orgs["value"][0]["accountName"].as_str().map(|n| format!("https://dev.azure.com/{n}"));
            if who.place.is_none() {
                return Err(PortError::new(tl_core::t!("That account isn't in any Azure DevOps organization.", "그 계정은 어느 Azure DevOps 조직에도 속해 있지 않아요.")));
            }
            Ok(who)
        }
        Service::Jira => match auth {
            Auth::Bearer(_) => {
                let sites = get(format!("{}/oauth/token/accessible-resources", ends.api))?;
                let site = &sites[0];
                let cloud = site["id"].as_str().ok_or_else(|| PortError::new(tl_core::t!("That account can't open any Jira site.", "그 계정으로 열 수 있는 Jira 사이트가 없어요.")))?;
                let me = get(format!("{}/me", ends.api))?;
                let mut who = one(account(me["name"].as_str(), me["email"].as_str(), me["picture"].as_str()))?;
                who.place = site["url"].as_str().map(|u| u.trim_start_matches("https://").trim_end_matches('/').to_string());
                who.extra.insert("cloud".into(), cloud.into());
                Ok(who)
            }
            _ => {
                let site = server.unwrap_or_default().trim_start_matches("https://").to_string();
                let base = if inner.base.is_some() { ends.api.clone() } else { format!("https://{site}") };
                let me = get(format!("{base}/rest/api/3/myself"))?;
                let mut who = one(account(me["displayName"].as_str(), me["emailAddress"].as_str(), me["avatarUrls"]["48x48"].as_str()))?;
                who.place = Some(site);
                Ok(who)
            }
        },
        Service::Github => {
            let me = get(format!("{}/user", ends.api))?;
            one(account(me["name"].as_str(), me["login"].as_str(), me["avatar_url"].as_str()))
        }
    }
}
