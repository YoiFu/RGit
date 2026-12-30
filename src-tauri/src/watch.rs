//! Merge request tracker: my open MRs and the ones waiting for my review, on one account.
//! The app compares each answer with the previous one to find what is new.

use std::collections::{HashMap, HashSet};

use serde::Serialize;
use serde_json::Value;
use tokio::task::JoinSet;

use crate::forge::{enc, str_of, Api, ForgeTarget};

/// Most MRs looked at in detail per account and check.
const MAX_MRS: usize = 40;

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct WatchedMr {
    pub key: String,
    pub kind: String,
    pub host: String,
    pub project: String,
    pub number: u64,
    pub title: String,
    pub url: String,
    pub author: String,
    pub target: String,
    /// "mine" or "review".
    pub role: String,
    /// "open", "merged" or "closed".
    pub state: String,
    pub merged_by: Option<String>,
    pub draft: bool,
    pub approved_by: Vec<String>,
    pub approvals_needed: u32,
    pub changes_by: Vec<String>,
    /// Comments by other people (not me, not bots).
    pub comments: u32,
    pub last_commenter: Option<String>,
    /// "passed", "failed", "running" or null.
    pub pipeline: Option<String>,
    pub conflicts: bool,
    /// Latest commit of the MR: a change means new commits were pushed.
    pub head: String,
    pub requested_by: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchResult {
    pub me: String,
    pub items: Vec<WatchedMr>,
}

fn s(v: &Value, path: &[&str]) -> Option<String> {
    let mut cur = v;
    for k in path {
        cur = cur.get(k)?;
    }
    cur.as_str().map(String::from)
}

fn u(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(|x| x.as_u64()).unwrap_or(0)
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(|a| a.as_slice()).unwrap_or(&[])
}

/// Bots: CI helpers, GitLab project/group tokens, GitHub apps.
fn is_bot(user: &Value, name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    user.get("bot").and_then(|b| b.as_bool()).unwrap_or(false)
        || user.get("type").and_then(|t| t.as_str()) == Some("Bot")
        || n.ends_with("[bot]")
        || n.ends_with("-bot")
        || n.ends_with("_bot")
        || n.contains("_bot_")
}

fn gitlab_pipeline(status: Option<String>) -> Option<String> {
    match status.as_deref()? {
        "success" => Some("passed".into()),
        "failed" => Some("failed".into()),
        "running" | "pending" | "created" | "waiting_for_resource" | "preparing" | "scheduled" => Some("running".into()),
        _ => None,
    }
}

/// Checks one account. `since` (ISO time) also returns my MRs merged or closed after it.
pub async fn watch(t: ForgeTarget, since: Option<String>) -> Result<WatchResult, String> {
    let api = Api::new(&t, None)?;
    watch_with(&api, &t, since).await
}

async fn watch_with(api: &Api, t: &ForgeTarget, since: Option<String>) -> Result<WatchResult, String> {
    let (_, me) = api.get("/user", &[]).await?;
    let me = str_of(&me, if api.gitlab { "username" } else { "login" }).unwrap_or_default();
    if me.is_empty() {
        return Err(format!("{}: could not tell who you are", api.host));
    }
    let items = if api.gitlab { gitlab(api, t, &me, since).await? } else { github(api, t, &me, since).await? };
    Ok(WatchResult { me, items })
}

// ---------------------------------------------------------------- GitLab

async fn gitlab(api: &Api, t: &ForgeTarget, me: &str, since: Option<String>) -> Result<Vec<WatchedMr>, String> {
    let list = |extra: Vec<(&'static str, String)>| {
        let mut q: Vec<(&str, String)> = vec![("per_page", "50".into()), ("order_by", "updated_at".into())];
        q.extend(extra);
        async move { api.get("/merge_requests", &q).await.map(|(_, v)| v) }
    };
    let mine = list(vec![("scope", "created_by_me".into()), ("state", "opened".into())]).await?;
    let review = list(vec![("scope", "all".into()), ("state", "opened".into()), ("reviewer_username", me.to_string())]).await?;
    let done = match &since {
        Some(at) => list(vec![("scope", "created_by_me".into()), ("state", "all".into()), ("updated_after", at.clone())]).await?,
        None => Value::Null,
    };

    let mut seen = HashSet::new();
    let mut picked: Vec<(String, Value)> = Vec::new();
    for (role, v) in arr(&mine).iter().map(|v| ("mine", v)).chain(arr(&done).iter().filter(|v| s(v, &["state"]).as_deref() != Some("opened")).map(|v| ("mine", v))) {
        if seen.insert(u(v, "id")) {
            picked.push((role.into(), v.clone()));
        }
    }
    for v in arr(&review) {
        if s(v, &["author", "username"]).as_deref() != Some(me) && seen.insert(u(v, "id")) {
            picked.push(("review".into(), v.clone()));
        }
    }
    picked.truncate(MAX_MRS);

    let mut set = JoinSet::new();
    for (i, (role, v)) in picked.into_iter().enumerate() {
        let (api, host, me) = (api.clone(), t.host.clone(), me.to_string());
        set.spawn(async move { (i, gitlab_one(&api, &host, &me, role, v).await) });
    }
    let mut out = Vec::new();
    while let Some(r) = set.join_next().await {
        if let Ok((i, Some(m))) = r {
            out.push((i, m));
        }
    }
    out.sort_by_key(|(i, _)| *i);
    // Once I approved an MR it no longer waits for me.
    Ok(out.into_iter().map(|(_, m)| m).filter(|m| !(m.role == "review" && m.approved_by.iter().any(|a| a == me))).collect())
}

async fn gitlab_one(api: &Api, host: &str, me: &str, role: String, v: Value) -> Option<WatchedMr> {
    let pid = u(&v, "project_id");
    let iid = u(&v, "iid");
    let base = format!("/projects/{pid}/merge_requests/{iid}");
    let full = s(&v, &["references", "full"]).unwrap_or_default();
    let project = full.rsplit_once('!').map(|(p, _)| p.to_string()).unwrap_or_else(|| pid.to_string());
    let state = match s(&v, &["state"]).as_deref() {
        Some("merged") => "merged",
        Some("closed") | Some("locked") => "closed",
        _ => "open",
    };
    let author = s(&v, &["author", "username"]).unwrap_or_default();
    let mut m = WatchedMr {
        key: format!("{host}/{project}!{iid}"),
        kind: "gitlab".into(),
        host: host.into(),
        project,
        number: iid,
        title: s(&v, &["title"]).unwrap_or_default(),
        url: s(&v, &["web_url"]).unwrap_or_default(),
        author: author.clone(),
        target: s(&v, &["target_branch"]).unwrap_or_default(),
        state: state.into(),
        draft: v.get("draft").or_else(|| v.get("work_in_progress")).and_then(|d| d.as_bool()).unwrap_or(false),
        conflicts: v.get("has_conflicts").and_then(|d| d.as_bool()).unwrap_or(false),
        head: s(&v, &["sha"]).unwrap_or_default(),
        approvals_needed: 1,
        requested_by: (role == "review").then(|| author.clone()),
        role,
        ..Default::default()
    };

    let (p_appr, p_notes, p_rev) = (format!("{base}/approvals"), format!("{base}/notes"), format!("{base}/reviewers"));
    let q_notes = [("sort", "desc".to_string()), ("order_by", "created_at".into()), ("per_page", "100".into())];
    let (one, approvals, notes, reviewers) = tokio::join!(api.get(&base, &[]), api.get(&p_appr, &[]), api.get(&p_notes, &q_notes), api.get(&p_rev, &[]));
    if let Ok((_, one)) = one {
        m.pipeline = gitlab_pipeline(s(&one, &["head_pipeline", "status"]).or_else(|| s(&one, &["pipeline", "status"])));
        m.merged_by = s(&one, &["merge_user", "username"]).or_else(|| s(&one, &["merged_by", "username"]));
        if m.state == "closed" {
            m.merged_by = None;
        }
    }
    if let Ok((_, a)) = approvals {
        m.approved_by = arr(a.get("approved_by").unwrap_or(&Value::Null)).iter().filter_map(|x| s(x, &["user", "username"])).collect();
        let required = u(&a, "approvals_required") as u32;
        m.approvals_needed = required.max(1);
    }
    if let Ok((_, list)) = notes {
        let theirs: Vec<&Value> = arr(&list)
            .iter()
            .filter(|n| !n.get("system").and_then(|x| x.as_bool()).unwrap_or(false))
            .filter(|n| {
                let who = s(n, &["author", "username"]).unwrap_or_default();
                !who.is_empty() && who != me && !is_bot(n.get("author").unwrap_or(&Value::Null), &who)
            })
            .collect();
        m.comments = theirs.len() as u32;
        m.last_commenter = theirs.first().and_then(|n| s(n, &["author", "name"]).or_else(|| s(n, &["author", "username"])));
    }
    if let Ok((_, list)) = reviewers {
        m.changes_by = arr(&list)
            .iter()
            .filter(|r| s(r, &["state"]).as_deref() == Some("requested_changes"))
            .filter_map(|r| s(r, &["user", "username"]))
            .collect();
    }
    Some(m)
}

// ---------------------------------------------------------------- GitHub

async fn github(api: &Api, t: &ForgeTarget, me: &str, since: Option<String>) -> Result<Vec<WatchedMr>, String> {
    let search = |q: String| async move {
        api.get("/search/issues", &[("q", q), ("per_page", "50".into()), ("sort", "updated".into())]).await.map(|(_, v)| v)
    };
    let mine = search(format!("is:pr is:open archived:false author:{me}")).await?;
    let review = search(format!("is:pr is:open archived:false review-requested:{me}")).await?;
    let done = match &since {
        Some(at) => search(format!("is:pr is:closed author:{me} updated:>={at}")).await?,
        None => Value::Null,
    };
    let items = |v: &Value| arr(v.get("items").unwrap_or(&Value::Null)).to_vec();

    let mut seen = HashSet::new();
    let mut picked: Vec<(String, Value)> = Vec::new();
    for v in items(&mine).into_iter().chain(items(&done)) {
        if seen.insert(u(&v, "id")) {
            picked.push(("mine".into(), v));
        }
    }
    for v in items(&review) {
        if seen.insert(u(&v, "id")) {
            picked.push(("review".into(), v));
        }
    }
    picked.truncate(MAX_MRS);

    let mut set = JoinSet::new();
    for (i, (role, v)) in picked.into_iter().enumerate() {
        let (api, host, me) = (api.clone(), t.host.clone(), me.to_string());
        set.spawn(async move { (i, github_one(&api, &host, &me, role, v).await) });
    }
    let mut out = Vec::new();
    while let Some(r) = set.join_next().await {
        if let Ok((i, Some(m))) = r {
            out.push((i, m));
        }
    }
    out.sort_by_key(|(i, _)| *i);
    Ok(out.into_iter().map(|(_, m)| m).collect())
}

async fn github_one(api: &Api, host: &str, me: &str, role: String, v: Value) -> Option<WatchedMr> {
    let project = s(&v, &["repository_url"])?.split("/repos/").nth(1)?.to_string();
    let number = u(&v, "number");
    let base = format!("/repos/{}/{}", project.split('/').map(enc).collect::<Vec<_>>().join("/"), "pulls");
    let state = if s(&v, &["state"]).as_deref() == Some("open") {
        "open"
    } else if v.get("pull_request").and_then(|p| p.get("merged_at")).map(|x| !x.is_null()).unwrap_or(false) {
        "merged"
    } else {
        "closed"
    };
    let author = s(&v, &["user", "login"]).unwrap_or_default();
    let mut m = WatchedMr {
        key: format!("{host}/{project}#{number}"),
        kind: "github".into(),
        host: host.into(),
        project: project.clone(),
        number,
        title: s(&v, &["title"]).unwrap_or_default(),
        url: s(&v, &["html_url"]).unwrap_or_default(),
        author: author.clone(),
        state: state.into(),
        draft: v.get("draft").and_then(|d| d.as_bool()).unwrap_or(false),
        approvals_needed: 1,
        requested_by: (role == "review").then(|| author.clone()),
        role,
        ..Default::default()
    };

    let repo = base.trim_end_matches("/pulls").to_string();
    let (p_pr, p_rev) = (format!("{base}/{number}"), format!("{base}/{number}/reviews"));
    let (p_ic, p_cc) = (format!("{repo}/issues/{number}/comments"), format!("{base}/{number}/comments"));
    let q = [("per_page", "100".to_string())];
    let (pr, reviews, issue_comments, code_comments) = tokio::join!(api.get(&p_pr, &[]), api.get(&p_rev, &q), api.get(&p_ic, &q), api.get(&p_cc, &q));
    if let Ok((_, pr)) = &pr {
        m.target = s(pr, &["base", "ref"]).unwrap_or_default();
        m.head = s(pr, &["head", "sha"]).unwrap_or_default();
        m.conflicts = s(pr, &["mergeable_state"]).as_deref() == Some("dirty");
        m.merged_by = s(pr, &["merged_by", "login"]);
    }
    if let Ok((_, list)) = &reviews {
        // The latest approve / request-changes / dismissal of each person counts.
        let mut last: HashMap<String, String> = HashMap::new();
        for r in arr(list) {
            let who = s(r, &["user", "login"]).unwrap_or_default();
            let st = s(r, &["state"]).unwrap_or_default();
            if !who.is_empty() && who != author && matches!(st.as_str(), "APPROVED" | "CHANGES_REQUESTED" | "DISMISSED") {
                last.insert(who, st);
            }
        }
        let mut people: Vec<_> = last.into_iter().collect();
        people.sort();
        m.approved_by = people.iter().filter(|(_, st)| st == "APPROVED").map(|(w, _)| w.clone()).collect();
        m.changes_by = people.iter().filter(|(_, st)| st == "CHANGES_REQUESTED").map(|(w, _)| w.clone()).collect();
    }
    let mut theirs: Vec<(String, String)> = Vec::new();
    for list in [&issue_comments, &code_comments].into_iter().flatten() {
        for c in arr(&list.1) {
            let who = s(c, &["user", "login"]).unwrap_or_default();
            if !who.is_empty() && who != me && !is_bot(c.get("user").unwrap_or(&Value::Null), &who) {
                theirs.push((s(c, &["created_at"]).unwrap_or_default(), who));
            }
        }
    }
    theirs.sort();
    m.comments = theirs.len() as u32;
    m.last_commenter = theirs.last().map(|(_, w)| w.clone());
    if !m.head.is_empty() && m.state == "open" {
        m.pipeline = github_checks(api, &repo, &m.head).await;
    }
    Some(m)
}

async fn github_checks(api: &Api, repo: &str, sha: &str) -> Option<String> {
    if let Ok((_, v)) = api.get(&format!("{repo}/commits/{sha}/check-runs"), &[("per_page", "100".into())]).await {
        let runs = arr(v.get("check_runs").unwrap_or(&Value::Null));
        if !runs.is_empty() {
            let failed = runs.iter().any(|r| matches!(s(r, &["conclusion"]).as_deref(), Some("failure" | "timed_out" | "action_required" | "startup_failure")));
            let running = runs.iter().any(|r| s(r, &["status"]).as_deref() != Some("completed"));
            return Some(if failed { "failed" } else if running { "running" } else { "passed" }.into());
        }
    }
    let (_, v) = api.get(&format!("{repo}/commits/{sha}/status"), &[]).await.ok()?;
    if u(&v, "total_count") == 0 {
        return None;
    }
    match s(&v, &["state"]).as_deref() {
        Some("success") => Some("passed".into()),
        Some("failure" | "error") => Some("failed".into()),
        Some("pending") => Some("running".into()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn spots_bots() {
        assert!(is_bot(&json!({"type": "Bot"}), "dependabot"));
        assert!(is_bot(&json!({}), "renovate[bot]"));
        assert!(is_bot(&json!({}), "project_42_bot_3f2a"));
        assert!(is_bot(&json!({"bot": true}), "ci"));
        assert!(!is_bot(&json!({"type": "User"}), "anna"));
        assert!(!is_bot(&json!({}), "abbott"));
    }

    /// Real server, read only: RGIT_WATCH_KIND=github RGIT_WATCH_HOST=github.com RGIT_WATCH_TOKEN=… cargo test --lib live_watch -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn live_watch() {
        let (Ok(kind), Ok(host), Ok(token)) = (std::env::var("RGIT_WATCH_KIND"), std::env::var("RGIT_WATCH_HOST"), std::env::var("RGIT_WATCH_TOKEN")) else {
            return;
        };
        let t = ForgeTarget { kind, host, scheme: "https".into(), project: String::new() };
        let api = Api::new(&t, Some(token)).unwrap();
        let since = Some("2026-12-01T00:00:00Z".to_string());
        let res = watch_with(&api, &t, since).await.unwrap();
        println!("{} MRs", res.items.len());
        for m in &res.items {
            println!(
                "{} [{}] {} · {} · approvals {:?}/{} · changes {:?} · comments {} (last {:?}) · pipeline {:?} · conflicts {} · head {}",
                m.key, m.role, m.state, m.title, m.approved_by, m.approvals_needed, m.changes_by, m.comments, m.last_commenter, m.pipeline, m.conflicts, &m.head.get(..7).unwrap_or("")
            );
        }
    }

    #[test]
    fn maps_gitlab_pipelines() {
        assert_eq!(gitlab_pipeline(Some("success".into())).as_deref(), Some("passed"));
        assert_eq!(gitlab_pipeline(Some("pending".into())).as_deref(), Some("running"));
        assert_eq!(gitlab_pipeline(Some("canceled".into())), None);
        assert_eq!(gitlab_pipeline(None), None);
    }
}
