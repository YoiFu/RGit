//! Merge / pull requests on GitLab and GitHub ("forges").
//!
//! The server and project come from the git remote URL. The personal access token is kept in the
//! system keychain (macOS Keychain, Windows Credential Manager), never in RGit's config file.
//! GitLab endpoints address the project by its URL-encoded path, so no numeric id is needed.

use std::collections::HashMap;
use std::time::Duration;

use reqwest::header::HeaderMap;
use reqwest::{Method, RequestBuilder, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::repo;

const KEYCHAIN_SERVICE: &str = "RGit";

// ---------- remote detection ----------

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ForgeRemote {
    pub remote: String,
    pub url: String,
    /// Host, with the port for http(s) remotes (git.company.vn:8443).
    pub host: String,
    pub scheme: String,
    /// Project path, e.g. "group/subgroup/repo" or "owner/repo".
    pub project: String,
    /// "gitlab", "github", "bitbucket", "unsupported" or "unknown" (self-hosted, type not known).
    pub kind: String,
    pub web_url: String,
    pub has_token: bool,
}

/// Splits a remote URL into (scheme, host, project path). Handles https, ssh:// and scp-like
/// (git@host:group/repo.git) URLs. Returns None for local paths.
pub fn parse_remote_url(url: &str) -> Option<(String, String, String)> {
    let u = url.trim();
    // Drops "user@" / "user:token@" before the host.
    let strip_user = |rest: &str| -> String {
        match rest.split_once('@') {
            Some((user, after)) if !user.contains('/') => after.to_string(),
            _ => rest.to_string(),
        }
    };
    let (scheme, host, path) = if let Some(rest) = u.strip_prefix("https://") {
        let rest = strip_user(rest);
        let (h, p) = rest.split_once('/')?;
        ("https", h.to_string(), p.to_string())
    } else if let Some(rest) = u.strip_prefix("http://") {
        let rest = strip_user(rest);
        let (h, p) = rest.split_once('/')?;
        ("http", h.to_string(), p.to_string())
    } else if let Some(rest) = u.strip_prefix("ssh://") {
        let rest = strip_user(rest);
        let (h, p) = rest.split_once('/')?;
        // The ssh port says nothing about the web/API port.
        ("https", h.split(':').next()?.to_string(), p.to_string())
    } else if !u.contains("://") {
        let rest = strip_user(u);
        let (h, p) = rest.split_once(':')?;
        // "C:\repo" or "/srv/repo:x" are local paths, not scp-like URLs.
        if h.len() <= 1 || h.contains('/') || h.contains('\\') {
            return None;
        }
        ("https", h.to_string(), p.to_string())
    } else {
        return None;
    };
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path).trim_matches('/').to_string();
    if host.is_empty() || !path.contains('/') {
        return None;
    }
    Some((scheme.to_string(), host.to_ascii_lowercase(), path))
}

/// Provider type of a host. `overrides` holds the user's answer for self-hosted servers.
pub fn detect_kind(host: &str, overrides: &HashMap<String, String>) -> String {
    if let Some(k) = overrides.get(host) {
        return k.clone();
    }
    let h = host.split(':').next().unwrap_or(host);
    let kind = match h {
        "github.com" => "github",
        "gitlab.com" => "gitlab",
        "bitbucket.org" => "bitbucket",
        _ if h.contains("azure") || h.ends_with("visualstudio.com") => "unsupported",
        _ if h.contains("gitlab") => "gitlab",
        _ if h.contains("github") => "github",
        _ if h.contains("bitbucket") => "bitbucket",
        _ => "unknown",
    };
    kind.to_string()
}

/// The remote merge requests are created on: the current branch's upstream remote, else
/// "origin", else the first remote.
pub fn detect(path: &str, overrides: &HashMap<String, String>) -> Result<Option<ForgeRemote>, String> {
    let remotes = repo::remotes(path)?;
    let upstream_remote = repo::status(path)
        .ok()
        .and_then(|s| s.upstream)
        .and_then(|u| remotes.iter().map(|r| r.name.clone()).find(|n| u.starts_with(&format!("{n}/"))));
    let chosen = upstream_remote
        .and_then(|n| remotes.iter().find(|r| r.name == n))
        .or_else(|| remotes.iter().find(|r| r.name == "origin"))
        .or_else(|| remotes.first());
    let Some(r) = chosen else { return Ok(None) };
    let url = r.url.clone().unwrap_or_default();
    let Some((scheme, host, project)) = parse_remote_url(&url) else {
        return Ok(Some(ForgeRemote {
            remote: r.name.clone(),
            url,
            host: String::new(),
            scheme: "https".into(),
            project: String::new(),
            kind: "unsupported".into(),
            web_url: String::new(),
            has_token: false,
        }));
    };
    let kind = detect_kind(&host, overrides);
    Ok(Some(ForgeRemote {
        remote: r.name.clone(),
        web_url: format!("{scheme}://{host}/{project}"),
        has_token: token_get(&host).is_some(),
        url,
        host,
        scheme,
        project,
        kind,
    }))
}

// ---------- tokens ----------

fn entry(host: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYCHAIN_SERVICE, host).map_err(|e| e.to_string())
}

pub fn token_get(host: &str) -> Option<String> {
    entry(host).ok()?.get_password().ok().filter(|t| !t.is_empty())
}

fn token_set(host: &str, token: &str) -> Result<(), String> {
    entry(host)?.set_password(token).map_err(|e| format!("Could not save the token in the system keychain: {e}"))
}

pub fn token_delete(host: &str) -> Result<(), String> {
    match entry(host)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

// ---------- API ----------

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ForgeTarget {
    pub kind: String,
    pub host: String,
    pub scheme: String,
    #[serde(default)]
    pub project: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ForgeUser {
    /// Numeric id as a string (GitLab needs it to assign).
    pub id: String,
    pub username: String,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub user: ForgeUser,
    pub scopes: Option<Vec<String>>,
    pub expires_at: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInfo {
    pub default_branch: Option<String>,
    pub web_url: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MembersPage {
    pub users: Vec<ForgeUser>,
    pub next_page: Option<u32>,
    pub total: Option<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MrInfo {
    pub number: u64,
    pub url: String,
    pub title: String,
    pub target_branch: String,
    pub draft: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMr {
    pub source: String,
    pub target: String,
    pub title: String,
    pub description: String,
    pub draft: bool,
    pub assignees: Vec<ForgeUser>,
    pub reviewers: Vec<ForgeUser>,
    pub remove_source: bool,
    pub squash: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Created {
    pub mr: MrInfo,
    /// Parts that failed after the MR was created (e.g. a reviewer could not be added).
    pub warnings: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewerCheck {
    /// "member", "no_access", "unknown" (found, access not checkable) or "not_found".
    pub status: String,
    pub user: Option<ForgeUser>,
}

/// Error text starting with this marker means the token must be entered again.
pub const TOKEN_INVALID: &str = "TOKEN_INVALID:";
pub const MISSING_SCOPE: &str = "MISSING_SCOPE:";

#[derive(Clone)]
pub(crate) struct Api {
    pub(crate) gitlab: bool,
    pub(crate) host: String,
    base: String,
    token: String,
    client: reqwest::Client,
}

// Same provider the updater installs; ring is what this build ships.
#[allow(deprecated)]
fn ensure_crypto() {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
}

pub(crate) fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub(crate) fn str_of(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(|x| x.as_str()).map(String::from)
}

fn id_of(v: &Value) -> String {
    match v.get("id") {
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

fn user_of(v: &Value, gitlab: bool) -> ForgeUser {
    ForgeUser {
        id: id_of(v),
        username: str_of(v, if gitlab { "username" } else { "login" }).unwrap_or_default(),
        name: str_of(v, "name").filter(|s| !s.is_empty()),
        avatar_url: str_of(v, "avatar_url"),
    }
}

impl Api {
    pub(crate) fn new(t: &ForgeTarget, token: Option<String>) -> Result<Self, String> {
        let token = match token {
            Some(t) => t,
            None => token_get(&t.host).ok_or_else(|| format!("{TOKEN_INVALID} No token saved for {}", t.host))?,
        };
        let scheme = if t.scheme == "http" { "http" } else { "https" };
        let base = match t.kind.as_str() {
            "gitlab" => format!("{scheme}://{}/api/v4", t.host),
            "github" if t.host == "github.com" => "https://api.github.com".into(),
            "github" => format!("{scheme}://{}/api/v3", t.host),
            k => return Err(format!("Merge requests are not supported for {k} servers yet")),
        };
        ensure_crypto();
        let client = reqwest::Client::builder()
            .user_agent("RGit")
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Api { gitlab: t.kind == "gitlab", host: t.host.clone(), base, token, client })
    }

    fn req(&self, method: Method, path: &str) -> RequestBuilder {
        let rb = self.client.request(method, format!("{}{path}", self.base));
        if self.gitlab {
            rb.header("PRIVATE-TOKEN", &self.token)
        } else {
            rb.bearer_auth(&self.token)
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2022-11-28")
        }
    }

    /// Sends a request; returns status, headers and the JSON body (Null when empty).
    async fn send(&self, rb: RequestBuilder) -> Result<(StatusCode, HeaderMap, Value), String> {
        let res = rb.send().await.map_err(|e| {
            if e.is_timeout() {
                format!("{} did not answer in time", self.host)
            } else {
                format!("Could not reach {}: {e}", self.host)
            }
        })?;
        let status = res.status();
        let headers = res.headers().clone();
        let text = res.text().await.unwrap_or_default();
        let body = serde_json::from_str(&text).unwrap_or(Value::Null);
        Ok((status, headers, body))
    }

    fn fail(&self, status: StatusCode, body: &Value) -> String {
        if status == StatusCode::UNAUTHORIZED {
            return format!("{TOKEN_INVALID} The token was not accepted by {}", self.host);
        }
        let msg = body
            .get("message")
            .or_else(|| body.get("error"))
            .map(|m| match m {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .unwrap_or_else(|| status.canonical_reason().unwrap_or("request failed").to_string());
        // GitHub adds details in "errors".
        let extra = body
            .get("errors")
            .and_then(|e| e.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|e| e.get("message").and_then(|m| m.as_str()).map(String::from).or_else(|| e.as_str().map(String::from)))
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .filter(|s| !s.is_empty());
        match extra {
            Some(x) => format!("{} ({}): {msg}. {x}", self.host, status.as_u16()),
            None => format!("{} ({}): {msg}", self.host, status.as_u16()),
        }
    }

    pub(crate) async fn get(&self, path: &str, query: &[(&str, String)]) -> Result<(HeaderMap, Value), String> {
        let (status, headers, body) = self.send(self.req(Method::GET, path).query(query)).await?;
        if status.is_success() {
            Ok((headers, body))
        } else {
            Err(self.fail(status, &body))
        }
    }

    async fn status_of(&self, path: &str) -> Result<StatusCode, String> {
        let (status, _, body) = self.send(self.req(Method::GET, path)).await?;
        if status == StatusCode::UNAUTHORIZED {
            return Err(self.fail(status, &body));
        }
        Ok(status)
    }

    async fn post(&self, path: &str, body: Value) -> Result<Value, String> {
        let (status, _, resp) = self.send(self.req(Method::POST, path).json(&body)).await?;
        if status.is_success() {
            Ok(resp)
        } else {
            Err(self.fail(status, &resp))
        }
    }

    async fn write(&self, method: Method, path: &str, body: Value) -> Result<Value, String> {
        let (status, _, resp) = self.send(self.req(method, path).json(&body)).await?;
        if status.is_success() {
            Ok(resp)
        } else {
            Err(self.fail(status, &resp))
        }
    }

    fn project_path(&self, project: &str) -> String {
        if self.gitlab {
            format!("/projects/{}", enc(project))
        } else {
            format!("/repos/{project}")
        }
    }
}

fn header(h: &HeaderMap, k: &str) -> Option<String> {
    h.get(k).and_then(|v| v.to_str().ok()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

async fn verify(api: &Api) -> Result<Account, String> {
    let (headers, me) = api.get("/user", &[]).await?;
    let user = user_of(&me, api.gitlab);
    let (scopes, expires_at, ok) = if api.gitlab {
        // GitLab 15.5+; older servers simply skip the scope check.
        match api.get("/personal_access_tokens/self", &[]).await {
            Ok((_, t)) => {
                let scopes: Vec<String> = t
                    .get("scopes")
                    .and_then(|s| s.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                let ok = scopes.iter().any(|s| s == "api");
                (Some(scopes), str_of(&t, "expires_at"), ok)
            }
            Err(_) => (None, None, true),
        }
    } else {
        // Classic tokens list their scopes; fine-grained tokens do not send the header.
        let scopes = header(&headers, "x-oauth-scopes").map(|s| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>());
        let ok = scopes.as_ref().map(|s| s.iter().any(|x| x == "repo" || x == "public_repo")).unwrap_or(true);
        (scopes, header(&headers, "github-authentication-token-expiration"), ok)
    };
    if !ok {
        let need = if api.gitlab { "api" } else { "repo" };
        return Err(format!("{MISSING_SCOPE} The token is missing the \"{need}\" scope. Create a new token with \"{need}\" ticked."));
    }
    Ok(Account { user, scopes, expires_at })
}

/// Checks a new token and saves it in the keychain when it works.
pub async fn connect(t: ForgeTarget, token: String) -> Result<Account, String> {
    let token = token.trim().to_string();
    if token.is_empty() {
        return Err("Paste a token first".into());
    }
    let api = Api::new(&t, Some(token.clone()))?;
    let account = verify(&api).await?;
    token_set(&t.host, &token)?;
    Ok(account)
}

/// Verifies the saved token.
pub async fn account(t: ForgeTarget) -> Result<Account, String> {
    verify(&Api::new(&t, None)?).await
}

pub async fn project(t: ForgeTarget) -> Result<ProjectInfo, String> {
    let api = Api::new(&t, None)?;
    let (_, p) = api.get(&api.project_path(&t.project), &[]).await?;
    Ok(ProjectInfo {
        default_branch: str_of(&p, "default_branch"),
        web_url: str_of(&p, if api.gitlab { "web_url" } else { "html_url" }),
    })
}

pub async fn branches(t: ForgeTarget, search: String) -> Result<Vec<String>, String> {
    let api = Api::new(&t, None)?;
    let base = format!("{}{}", api.project_path(&t.project), if api.gitlab { "/repository/branches" } else { "/branches" });
    let mut out = Vec::new();
    if api.gitlab {
        let (_, list) = api.get(&base, &[("per_page", "100".into()), ("search", search.clone())]).await?;
        out.extend(list.as_array().into_iter().flatten().filter_map(|b| str_of(b, "name")));
    } else {
        for page in 1..=3 {
            let (headers, list) = api.get(&base, &[("per_page", "100".into()), ("page", page.to_string())]).await?;
            out.extend(list.as_array().into_iter().flatten().filter_map(|b| str_of(b, "name")));
            if !header(&headers, "link").is_some_and(|l| l.contains("rel=\"next\"")) {
                break;
            }
        }
        let q = search.to_lowercase();
        out.retain(|b| b.to_lowercase().contains(&q));
    }
    Ok(out)
}

pub async fn members(t: ForgeTarget, page: u32) -> Result<MembersPage, String> {
    let api = Api::new(&t, None)?;
    let page = page.max(1);
    let q = [("per_page", "100".to_string()), ("page", page.to_string())];
    if api.gitlab {
        let (headers, list) = api.get(&format!("{}/members/all", api.project_path(&t.project)), &q).await?;
        let users = list
            .as_array()
            .into_iter()
            .flatten()
            .filter(|u| str_of(u, "state").map_or(true, |s| s == "active"))
            .map(|u| user_of(u, true))
            .collect();
        Ok(MembersPage {
            users,
            next_page: header(&headers, "x-next-page").and_then(|s| s.parse().ok()),
            total: header(&headers, "x-total").and_then(|s| s.parse().ok()),
        })
    } else {
        // Collaborators need push access; people who can be assigned is the fallback.
        let base = api.project_path(&t.project);
        let (headers, list) = match api.get(&format!("{base}/collaborators"), &q).await {
            Ok(r) => r,
            Err(e) if e.starts_with(TOKEN_INVALID) => return Err(e),
            Err(_) => api.get(&format!("{base}/assignees"), &q).await?,
        };
        let users = list.as_array().into_iter().flatten().map(|u| user_of(u, false)).collect();
        let next = header(&headers, "link").is_some_and(|l| l.contains("rel=\"next\""));
        Ok(MembersPage { users, next_page: next.then_some(page + 1), total: None })
    }
}

fn mr_of(v: &Value, gitlab: bool) -> MrInfo {
    MrInfo {
        number: v.get(if gitlab { "iid" } else { "number" }).and_then(|n| n.as_u64()).unwrap_or(0),
        url: str_of(v, if gitlab { "web_url" } else { "html_url" }).unwrap_or_default(),
        title: str_of(v, "title").unwrap_or_default(),
        target_branch: if gitlab { str_of(v, "target_branch") } else { v.get("base").and_then(|b| str_of(b, "ref")) }.unwrap_or_default(),
        draft: v.get("draft").and_then(|d| d.as_bool()).unwrap_or(false),
    }
}

pub async fn open_mr(t: ForgeTarget, branch: String) -> Result<Option<MrInfo>, String> {
    let api = Api::new(&t, None)?;
    let base = api.project_path(&t.project);
    let (_, list) = if api.gitlab {
        api.get(
            &format!("{base}/merge_requests"),
            &[("state", "opened".into()), ("source_branch", branch), ("per_page", "1".into())],
        )
        .await?
    } else {
        let owner = t.project.split('/').next().unwrap_or_default();
        api.get(&format!("{base}/pulls"), &[("state", "open".into()), ("head", format!("{owner}:{branch}")), ("per_page", "1".into())]).await?
    };
    Ok(list.as_array().and_then(|a| a.first()).map(|v| mr_of(v, api.gitlab)))
}

pub async fn create_mr(t: ForgeTarget, r: CreateMr) -> Result<Created, String> {
    let api = Api::new(&t, None)?;
    let base = api.project_path(&t.project);
    let mut warnings = Vec::new();
    if api.gitlab {
        let ids = |list: &[ForgeUser]| list.iter().filter_map(|u| u.id.parse::<u64>().ok()).collect::<Vec<_>>();
        let title = if r.draft && !r.title.starts_with("Draft:") { format!("Draft: {}", r.title) } else { r.title.clone() };
        let v = api
            .post(
                &format!("{base}/merge_requests"),
                json!({
                    "source_branch": r.source,
                    "target_branch": r.target,
                    "title": title,
                    "description": r.description,
                    "assignee_ids": ids(&r.assignees),
                    "reviewer_ids": ids(&r.reviewers),
                    "remove_source_branch": r.remove_source,
                    "squash": r.squash,
                }),
            )
            .await?;
        Ok(Created { mr: mr_of(&v, true), warnings })
    } else {
        let v = api
            .post(
                &format!("{base}/pulls"),
                json!({ "title": r.title, "head": r.source, "base": r.target, "body": r.description, "draft": r.draft }),
            )
            .await?;
        let mr = mr_of(&v, false);
        let author = v.get("user").and_then(|u| str_of(u, "login")).unwrap_or_default();
        if !r.assignees.is_empty() {
            let logins: Vec<&str> = r.assignees.iter().map(|u| u.username.as_str()).collect();
            if let Err(e) = api.post(&format!("{base}/issues/{}/assignees", mr.number), json!({ "assignees": logins })).await {
                warnings.push(format!("Assignees: {e}"));
            }
        }
        // GitHub refuses a review request to the pull request's own author.
        let reviewers: Vec<&str> = r.reviewers.iter().map(|u| u.username.as_str()).filter(|l| !l.eq_ignore_ascii_case(&author)).collect();
        if !reviewers.is_empty() {
            if let Err(e) = api.post(&format!("{base}/pulls/{}/requested_reviewers", mr.number), json!({ "reviewers": reviewers })).await {
                warnings.push(format!("Reviewers: {e}"));
            }
        }
        Ok(Created { mr, warnings })
    }
}

/// Changes the target branch of an open merge request / the base of a pull request.
pub async fn retarget_mr(t: ForgeTarget, number: u64, branch: String) -> Result<MrInfo, String> {
    let api = Api::new(&t, None)?;
    let base = api.project_path(&t.project);
    let v = if api.gitlab {
        api.write(Method::PUT, &format!("{base}/merge_requests/{number}"), json!({ "target_branch": branch })).await?
    } else {
        api.write(Method::PATCH, &format!("{base}/pulls/{number}"), json!({ "base": branch })).await?
    };
    Ok(mr_of(&v, api.gitlab))
}

/// Finds a person by email or @username and checks they can access `project`.
/// Email lookups only find public profile emails (or any email for admin tokens).
pub async fn check_reviewer(t: ForgeTarget, query: String) -> Result<ReviewerCheck, String> {
    let api = Api::new(&t, None)?;
    let q = query.trim();
    let is_email = q.contains('@') && !q.starts_with('@');
    let name = q.trim_start_matches('@');
    if name.is_empty() {
        return Err("Enter an email or @username".into());
    }
    let user = if api.gitlab {
        let params = if is_email { [("search", name.to_string())] } else { [("username", name.to_string())] };
        let (_, list) = api.get("/users", &params).await?;
        list.as_array().and_then(|a| a.first()).map(|u| user_of(u, true))
    } else if is_email {
        let (_, res) = api.get("/search/users", &[("q", format!("{name} in:email"))]).await?;
        res.get("items").and_then(|a| a.as_array()).and_then(|a| a.first()).map(|u| user_of(u, false))
    } else {
        match api.get(&format!("/users/{}", enc(name)), &[]).await {
            Ok((_, u)) => Some(user_of(&u, false)),
            Err(e) if e.starts_with(TOKEN_INVALID) => return Err(e),
            Err(_) => None,
        }
    };
    let Some(user) = user else {
        return Ok(ReviewerCheck { status: "not_found".into(), user: None });
    };
    if t.project.is_empty() {
        return Ok(ReviewerCheck { status: "unknown".into(), user: Some(user) });
    }
    let base = api.project_path(&t.project);
    let path = if api.gitlab { format!("{base}/members/all/{}", user.id) } else { format!("{base}/collaborators/{}", enc(&user.username)) };
    let status = match api.status_of(&path).await? {
        s if s.is_success() => "member",
        StatusCode::NOT_FOUND => "no_access",
        _ => "unknown",
    };
    Ok(ReviewerCheck { status: status.into(), user: Some(user) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_remote_urls() {
        let p = |u: &str| parse_remote_url(u).map(|(s, h, p)| format!("{s} {h} {p}"));
        assert_eq!(p("https://github.com/YoiFu/RGit.git").as_deref(), Some("https github.com YoiFu/RGit"));
        assert_eq!(p("https://user:tok@gitlab.com/a/b/c.git/").as_deref(), Some("https gitlab.com a/b/c"));
        assert_eq!(p("http://git.company.vn:8080/web/shop").as_deref(), Some("http git.company.vn:8080 web/shop"));
        assert_eq!(p("git@git.company.vn:web/shop-web.git").as_deref(), Some("https git.company.vn web/shop-web"));
        assert_eq!(p("ssh://git@git.company.vn:2222/web/shop-web.git").as_deref(), Some("https git.company.vn web/shop-web"));
        assert_eq!(p("C:\\repos\\x"), None);
        assert_eq!(p("/srv/git/x.git"), None);
        assert_eq!(p("https://github.com/onlyowner"), None);
    }

    #[test]
    fn detects_kind() {
        let mut o = HashMap::new();
        assert_eq!(detect_kind("github.com", &o), "github");
        assert_eq!(detect_kind("gitlab.company.vn", &o), "gitlab");
        assert_eq!(detect_kind("ssh.dev.azure.com", &o), "unsupported");
        assert_eq!(detect_kind("git.company.vn", &o), "unknown");
        o.insert("git.company.vn".into(), "gitlab".into());
        assert_eq!(detect_kind("git.company.vn", &o), "gitlab");
    }

    #[test]
    fn encodes_project_path() {
        assert_eq!(enc("group/sub/my repo"), "group%2Fsub%2Fmy%20repo");
    }
}
