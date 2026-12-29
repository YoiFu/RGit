use crate::git_cli::{nul_join, run, run_input, run_magic, run_streaming};
use crate::repo;
use serde::{Deserialize, Serialize};
use std::path::Path;

// ---------- log & search ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitInfo {
    pub id: String,
    pub short_id: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    pub time: i64,
    pub summary: String,
    pub body: String,
    pub refs: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LogQuery {
    /// "head" (current branch) or "all"; ignored when `refs` is non-empty.
    pub scope: String,
    pub refs: Vec<String>,
    pub text: Option<String>,
    pub author: Option<String>,
    pub path: Option<String>,
    pub since: Option<String>,
    pub until: Option<String>,
    pub skip: usize,
    pub limit: usize,
}

const LOG_FORMAT: &str = "--format=%H%x1f%h%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%s%x1f%D%x1f%b%x1e";

fn parse_log(out: &str) -> Vec<CommitInfo> {
    out.split('\x1e')
        .filter_map(|rec| {
            let rec = rec.trim_start_matches(['\n', '\r']);
            if rec.is_empty() {
                return None;
            }
            let f: Vec<&str> = rec.splitn(9, '\x1f').collect();
            if f.len() < 9 {
                return None;
            }
            Some(CommitInfo {
                id: f[0].into(),
                short_id: f[1].into(),
                parents: f[2].split_whitespace().map(String::from).collect(),
                author: f[3].into(),
                email: f[4].into(),
                time: f[5].parse().unwrap_or(0),
                summary: f[6].into(),
                refs: f[7]
                    .split(", ")
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect(),
                body: f[8].trim_end().into(),
            })
        })
        .collect()
}


pub fn log(path: &str, q: LogQuery) -> Result<Vec<CommitInfo>, String> {
    let dir = Path::new(path);
    if repo::head_info(&repo::open(path)?)?.2 && q.scope != "all" && q.refs.is_empty() {
        return Ok(vec![]);
    }
    let limit = if q.limit == 0 { 200 } else { q.limit };
    let mut args: Vec<String> = vec![
        "log".into(),
        LOG_FORMAT.into(),
        "--date-order".into(),
        format!("--skip={}", q.skip),
        format!("-n{limit}"),
    ];
    let text = q.text.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if let Some(t) = text {
        args.push("-i".into());
        args.push("--fixed-strings".into());
        args.push(format!("--grep={t}"));
    }
    if let Some(a) = q.author.as_deref().filter(|s| !s.is_empty()) {
        args.push("-i".into());
        args.push(format!("--author={a}"));
    }
    if let Some(s) = q.since.as_deref().filter(|s| !s.is_empty()) {
        args.push(format!("--since={s}"));
    }
    if let Some(u) = q.until.as_deref().filter(|s| !s.is_empty()) {
        args.push(format!("--until={u}"));
    }
    if !q.refs.is_empty() {
        for r in &q.refs {
            if r.starts_with('-') {
                return Err(format!("Invalid ref: {r}"));
            }
            args.push(r.clone());
        }
    } else if q.scope == "all" {
        args.extend(["--branches", "--remotes", "--tags", "HEAD"].map(String::from));
    } else {
        args.push("HEAD".into());
    }
    args.push("--".into());
    if let Some(p) = q.path.as_deref().filter(|s| !s.is_empty()) {
        args.push(p.into());
    }
    Ok(parse_log(&run(dir, &args)?))
}


// ---------- changes & commit ----------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileRef {
    pub path: String,
    pub old_path: Option<String>,
    pub kind: String,
}

pub fn commit(path: &str, message: String, amend: bool) -> Result<(), String> {
    if message.trim().is_empty() {
        return Err("Commit message is empty".into());
    }
    let mut args = vec!["commit", "-F", "-"];
    if amend {
        args.push("--amend");
    }
    run_input(Path::new(path), args, message.into_bytes())?;
    Ok(())
}

/// Stages (`staged == false`) or unstages (`staged == true`) only the selected changed lines.
pub fn stage_lines(path: &str, file: &str, staged: bool, sel_del: Vec<u32>, sel_add: Vec<u32>) -> Result<(), String> {
    let del: std::collections::HashSet<u32> = sel_del.into_iter().collect();
    let add: std::collections::HashSet<u32> = sel_add.into_iter().collect();
    let Some(patch) = repo::lines_patch(path, file, staged, &del, &add)? else {
        return Ok(());
    };
    let mut args = vec!["apply", "--cached", "--recount", "--whitespace=nowarn"];
    if staged {
        args.push("--reverse");
    }
    args.push("-");
    run_input(Path::new(path), args, patch).map(|_| ())
}

pub fn unstage_paths(path: &str, paths: Vec<String>) -> Result<(), String> {
    let dir = Path::new(path);
    if repo::status(path)?.unborn {
        run_input(
            dir,
            ["rm", "--cached", "-q", "-r", "--ignore-unmatch", "--pathspec-from-file=-", "--pathspec-file-nul"],
            nul_join(&paths),
        )
    } else {
        run_input(dir, ["restore", "--staged", "--pathspec-from-file=-", "--pathspec-file-nul"], nul_join(&paths))
    }
    .map(|_| ())
}

/// Throws away unstaged changes only: tracked files go back to their staged version and untracked
/// files are moved to the trash.
pub fn discard_worktree(path: &str, files: Vec<FileRef>) -> Result<(), String> {
    let dir = Path::new(path);
    let mut to_trash = Vec::new();
    let mut to_restore = Vec::new();
    for f in &files {
        match f.kind.as_str() {
            "untracked" => to_trash.push(dir.join(&f.path)),
            "conflicted" => {}
            _ => to_restore.push(f.path.clone()),
        }
    }
    let existing: Vec<_> = to_trash.into_iter().filter(|p| p.exists()).collect();
    if !existing.is_empty() && trash::delete_all(&existing).is_err() {
        for p in &existing {
            let _ = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
        }
    }
    if !to_restore.is_empty() {
        run_input(dir, ["restore", "--worktree", "--pathspec-from-file=-", "--pathspec-file-nul"], nul_join(&to_restore))?;
    }
    Ok(())
}
pub fn discard(path: &str, files: Vec<FileRef>) -> Result<(), String> {
    let dir = Path::new(path);
    let mut to_trash = Vec::new();
    let mut to_restore = Vec::new();
    for f in &files {
        match f.kind.as_str() {
            "untracked" => to_trash.push(dir.join(&f.path)),
            "added" => {
                to_trash.push(dir.join(&f.path));
                to_restore.push(f.path.clone());
            }
            "renamed" => {
                to_trash.push(dir.join(&f.path));
                to_restore.push(f.path.clone());
                if let Some(o) = &f.old_path {
                    to_restore.push(o.clone());
                }
            }
            "conflicted" => {}
            _ => to_restore.push(f.path.clone()),
        }
    }
    let existing: Vec<_> = to_trash.into_iter().filter(|p| p.exists()).collect();
    if !existing.is_empty() && trash::delete_all(&existing).is_err() {
        for p in &existing {
            let _ = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
        }
    }
    if !to_restore.is_empty() {
        let has_head = !repo::status(path)?.unborn;
        if has_head {
            run_input(
                dir,
                ["restore", "--source=HEAD", "--staged", "--worktree", "--pathspec-from-file=-", "--pathspec-file-nul"],
                nul_join(&to_restore),
            )?;
        } else {
            run_input(
                dir,
                ["rm", "--cached", "-q", "-r", "--ignore-unmatch", "--pathspec-from-file=-", "--pathspec-file-nul"],
                nul_join(&to_restore),
            )?;
        }
    }
    Ok(())
}

/// Undoes HEAD but keeps its changes in the working tree. Returns the old message.
pub fn undo_commit(path: &str) -> Result<String, String> {
    let dir = Path::new(path);
    let (msg, root) = repo::head_commit(path)?;
    if root {
        run(dir, ["update-ref", "-d", "HEAD"])?;
    } else {
        run(dir, ["reset", "--soft", "HEAD~1"])?;
    }
    run(dir, ["reset", "-q"]).ok();
    Ok(msg)
}

/// Moves the current branch (or detached HEAD) to `target`.
pub fn reset(path: &str, target: &str, mode: &str) -> Result<(), String> {
    let flag = match mode {
        "soft" => "--soft",
        "mixed" => "--mixed",
        "hard" => "--hard",
        // Like hard, but refuses instead of throwing away uncommitted changes (used by Undo).
        "keep" => "--keep",
        _ => return Err(format!("Unknown reset mode '{mode}'")),
    };
    if target.is_empty() || !target.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("Invalid commit id '{target}'"));
    }
    run(Path::new(path), ["reset", "-q", flag, target, "--"]).map(|_| ())
}

pub fn stage_paths(path: &str, paths: Vec<String>) -> Result<(), String> {
    run_input(
        Path::new(path),
        ["add", "-A", "--pathspec-from-file=-", "--pathspec-file-nul"],
        nul_join(&paths),
    )
    .map(|_| ())
}

pub fn add_to_gitignore(path: &str, pattern: &str) -> Result<(), String> {
    let file = Path::new(path).join(".gitignore");
    let mut content = std::fs::read_to_string(&file).unwrap_or_default();
    if content.lines().any(|l| l.trim() == pattern) {
        return Ok(());
    }
    if !content.is_empty() && !content.ends_with('\n') {
        content.push('\n');
    }
    content.push_str(pattern);
    content.push('\n');
    std::fs::write(&file, content).map_err(|e| e.to_string())
}

// ---------- sync ----------

pub fn fetch(path: &str, on_line: impl FnMut(&str)) -> Result<(), String> {
    let args: Vec<String> = ["fetch", "--all", "--prune", "--progress"].map(String::from).to_vec();
    run_streaming(Some(Path::new(path)), &args, on_line).map(|_| ())
}

/// `mode`: "rebase" replays local commits on top of the upstream (no merge commit), "merge",
/// "ff-only", or "config" to follow the repository's own `pull.rebase` setting.
/// `autostash` sets uncommitted changes aside during the pull and restores them afterwards.
pub fn pull(path: &str, mode: &str, autostash: bool, on_line: impl FnMut(&str)) -> Result<(), String> {
    let dir = Path::new(path);
    let mut args: Vec<String> = vec!["pull".into(), "--progress".into()];
    match mode {
        "rebase" => args.push("--rebase".into()),
        "merge" => args.push("--no-rebase".into()),
        "ff-only" => args.push("--ff-only".into()),
        "config" => {
            if run(dir, ["config", "--get", "pull.rebase"]).map(|s| s.trim().is_empty()).unwrap_or(true) {
                args.push("--no-rebase".into());
            }
        }
        _ => return Err(format!("Unknown pull mode {mode}")),
    }
    if autostash && mode != "ff-only" {
        args.push("--autostash".into());
    }
    run_streaming(Some(dir), &args, on_line).map(|_| ())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetInfo {
    /// Branch the remote's HEAD points to (refs/remotes/<remote>/HEAD), if known locally.
    pub remote_head: Option<String>,
    /// Whether <remote>/<target> exists locally.
    pub target_exists: bool,
    /// Commits in HEAD that are not in <remote>/<target>.
    pub ahead: Option<usize>,
    pub files: Option<usize>,
    pub insertions: Option<usize>,
    pub deletions: Option<usize>,
}

fn valid_ref_part(s: &str) -> bool {
    !s.is_empty() && !s.starts_with('-') && !s.contains("..") && !s.chars().any(|c| c.is_whitespace() || c == ':' || c == '~' || c == '^')
}

fn valid_rev(dir: &Path, rev: &str) -> Result<(), String> {
    if rev.is_empty() || rev.starts_with('-') || rev.chars().any(|c| c.is_whitespace()) {
        return Err(format!("Invalid branch: {rev}"));
    }
    run(dir, ["rev-parse", "--verify", "--quiet", &format!("{rev}^{{commit}}")])
        .map(|_| ())
        .map_err(|_| format!("Branch not found: {rev}"))
}

#[derive(Serialize)]
pub struct MrText {
    pub title: String,
    pub description: String,
}

/// Splits a commit message into the MR title (its first line) and description (everything after it).
pub fn split_message(raw: &str) -> MrText {
    let raw = raw.trim();
    let (first, rest) = raw.split_once('\n').unwrap_or((raw, ""));
    MrText { title: first.trim().to_string(), description: rest.trim().to_string() }
}

/// Title and description for a merge request, from the branch's own work: the oldest commit after
/// `base` written by this repository's user (`git config user.email`), else the newest commit in
/// that range. Without a base only HEAD is used, so other people's history is never picked up.
pub fn mr_text(path: &str, base: Option<String>) -> Result<Option<MrText>, String> {
    let dir = Path::new(path);
    let range = match base.filter(|b| !b.trim().is_empty()) {
        Some(b) => {
            valid_rev(dir, &b)?;
            format!("{b}..HEAD")
        }
        None => "HEAD^!".to_string(),
    };
    let out = run(dir, ["log", "--no-merges", "--reverse", "--format=%H%x1f%ae", "--max-count=500", &range]).unwrap_or_default();
    let commits: Vec<(&str, &str)> = out.lines().filter_map(|l| l.split_once('\x1f')).collect();
    let me = run(dir, ["config", "--get", "user.email"]).map(|s| s.trim().to_lowercase()).unwrap_or_default();
    let pick = commits
        .iter()
        .find(|(_, email)| !me.is_empty() && email.to_lowercase() == me)
        .or(commits.last())
        .map(|(id, _)| id.to_string());
    let Some(id) = pick else { return Ok(None) };
    let raw = run(dir, ["log", "-1", "--format=%B", &id])?;
    Ok(Some(split_message(&raw)))
}

/// Moves the current branch's own commits onto `onto`.
/// With `from` (the branch it was started from): `git rebase --onto <onto> <from>`, so only the
/// commits made after leaving `from` move, and commits that exist only on `from` are left behind.
pub fn rebase_onto(path: &str, onto: &str, from: Option<String>, autostash: bool, on_line: impl FnMut(&str)) -> Result<(), String> {
    let dir = Path::new(path);
    valid_rev(dir, onto)?;
    let mut args: Vec<String> = vec!["-c".into(), "core.editor=true".into(), "rebase".into()];
    if autostash {
        args.push("--autostash".into());
    }
    match from.filter(|f| !f.trim().is_empty()) {
        Some(from) => {
            valid_rev(dir, &from)?;
            args.extend(["--onto".into(), onto.into(), from]);
        }
        None => args.push(onto.into()),
    }
    run_streaming(Some(dir), &args, on_line).map(|_| ())
}

/// Guesses which remote branch HEAD was started from: the one HEAD has the fewest own commits on
/// top of (its own upstream and `exclude` are skipped). Returns e.g. "origin/v0.7".
pub fn guess_base(path: &str, remote: &str, exclude: Vec<String>) -> Result<Option<String>, String> {
    let repo = repo::open(path)?;
    let head = repo.head().map_err(|e| e.to_string())?.peel_to_commit().map_err(|e| e.to_string())?.id();
    // The branch's own copy on the remote holds our pushed commits, so it is never the base.
    // An upstream with another name (a branch created from origin/v0.7 tracks it) still counts.
    let own = repo::status(path)?.branch.map(|b| format!("{remote}/{b}"));
    let prefix = format!("{remote}/");
    let mut best: Option<(usize, usize, String)> = None;
    for b in repo.branches(Some(git2::BranchType::Remote)).map_err(|e| e.to_string())?.flatten().take(2000) {
        let (branch, _) = b;
        let Ok(Some(name)) = branch.name() else { continue };
        let name = name.to_string();
        if !name.starts_with(&prefix) || name.ends_with("/HEAD") || Some(&name) == own.as_ref() || exclude.contains(&name) {
            continue;
        }
        let Some(oid) = branch.get().target() else { continue };
        let Ok((ours, theirs)) = repo.graph_ahead_behind(head, oid) else { continue };
        if ours == 0 {
            continue;
        }
        if best.as_ref().is_none_or(|(o, t, _)| (ours, theirs) < (*o, *t)) {
            best = Some((ours, theirs, name));
        }
    }
    Ok(best.map(|(_, _, n)| n))
}

/// How HEAD compares with `<remote>/<target>` (used by "Create merge request").
pub fn target_info(path: &str, remote: &str, target: Option<String>) -> Result<TargetInfo, String> {
    let dir = Path::new(path);
    if !valid_ref_part(remote) {
        return Err(format!("Invalid remote: {remote}"));
    }
    let remote_head = run(dir, ["symbolic-ref", "--quiet", "--short", &format!("refs/remotes/{remote}/HEAD")])
        .ok()
        .map(|s| s.trim().to_string())
        .and_then(|s| s.strip_prefix(&format!("{remote}/")).map(String::from));
    let mut info = TargetInfo { remote_head, target_exists: false, ahead: None, files: None, insertions: None, deletions: None };
    let Some(target) = target.filter(|t| valid_ref_part(t)) else { return Ok(info) };
    let base = format!("refs/remotes/{remote}/{target}");
    if run(dir, ["rev-parse", "--verify", "--quiet", &base]).is_err() {
        return Ok(info);
    }
    info.target_exists = true;
    info.ahead = run(dir, ["rev-list", "--count", &format!("{base}..HEAD")]).ok().and_then(|s| s.trim().parse().ok());
    if let Ok(stat) = run(dir, ["diff", "--shortstat", &format!("{base}...HEAD")]) {
        let num = |key: &str| {
            stat.split(',').find(|p| p.contains(key)).and_then(|p| p.split_whitespace().next()?.parse().ok())
        };
        info.files = Some(num("file").unwrap_or(0));
        info.insertions = Some(num("insertion").unwrap_or(0));
        info.deletions = Some(num("deletion").unwrap_or(0));
    }
    Ok(info)
}

/// `force` uses --force-with-lease: needed after a rebase rewrote commits that were already pushed;
/// it still refuses when the remote branch moved since our last fetch.
pub fn push(path: &str, force: bool, on_line: impl FnMut(&str)) -> Result<(), String> {
    let dir = Path::new(path);
    let st = repo::status(path)?;
    let mut args: Vec<String> = vec!["push".into(), "--progress".into()];
    if force && st.upstream.is_some() {
        args.push("--force-with-lease".into());
    }
    if st.upstream.is_none() {
        let branch = st.branch.ok_or("Cannot push a detached HEAD")?;
        let remotes = repo::remotes(path)?;
        let remote = run(dir, ["config", "--get", &format!("branch.{branch}.pushRemote")])
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| remotes.iter().find(|r| r.name == "origin").map(|r| r.name.clone()))
            .or_else(|| remotes.first().map(|r| r.name.clone()))
            .ok_or("This repository has no remote")?;
        args.extend(["-u".into(), remote, format!("HEAD:refs/heads/{branch}")]);
    }
    run_streaming(Some(dir), &args, on_line).map(|_| ())
}

pub fn clone(url: &str, dest: &str, on_line: impl FnMut(&str)) -> Result<repo::RepoInfo, String> {
    let dest_path = Path::new(dest);
    if dest_path.exists() && dest_path.read_dir().map(|mut d| d.next().is_some()).unwrap_or(false) {
        return Err(format!("'{dest}' already exists and is not empty"));
    }
    let parent = dest_path.parent().ok_or("Invalid destination")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let args: Vec<String> = vec!["clone".into(), "--progress".into(), url.into(), dest.into()];
    run_streaming(Some(parent), &args, on_line)?;
    repo::discover(dest)
}

pub fn init(dest: &str) -> Result<repo::RepoInfo, String> {
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    run(Path::new(dest), ["init"])?;
    repo::discover(dest)
}

// ---------- branches ----------

pub fn checkout(path: &str, name: &str, remote: bool) -> Result<(), String> {
    let dir = Path::new(path);
    if remote {
        let local = name.split_once('/').map(|x| x.1).unwrap_or(name);
        let exists = repo::branches(path)?.iter().any(|b| !b.remote && b.name == local);
        if exists {
            run(dir, ["checkout", local])?;
        } else {
            run(dir, ["checkout", "-b", local, "--track", name])?;
        }
    } else {
        run(dir, ["checkout", name])?;
    }
    Ok(())
}

pub fn create_branch(path: &str, name: &str, start: Option<String>, checkout: bool) -> Result<(), String> {
    let dir = Path::new(path);
    run(dir, ["check-ref-format", "--branch", name]).map_err(|_| format!("'{name}' is not a valid branch name"))?;
    let mut args: Vec<&str> = if checkout { vec!["checkout", "-b", name] } else { vec!["branch", name] };
    if let Some(s) = start.as_deref() {
        args.push(s);
    }
    run(dir, args).map(|_| ())
}

pub fn rename_branch(path: &str, old: &str, new: &str) -> Result<(), String> {
    let dir = Path::new(path);
    run(dir, ["check-ref-format", "--branch", new]).map_err(|_| format!("'{new}' is not a valid branch name"))?;
    run(dir, ["branch", "-m", old, new]).map(|_| ())
}

pub fn delete_branch(path: &str, name: &str, remote: bool, force: bool) -> Result<(), String> {
    let dir = Path::new(path);
    if remote {
        let (r, b) = name.split_once('/').ok_or("Invalid remote branch")?;
        run(dir, ["push", r, "--delete", b]).map(|_| ())
    } else {
        run(dir, ["branch", if force { "-D" } else { "-d" }, name]).map(|_| ())
    }
}

// ---------- tags ----------

pub fn create_tag(path: &str, name: &str, target: Option<String>) -> Result<(), String> {
    let mut args = vec!["tag", name];
    if let Some(t) = target.as_deref() {
        args.push(t);
    }
    run(Path::new(path), args).map(|_| ())
}

pub fn delete_tag(path: &str, name: &str) -> Result<(), String> {
    run(Path::new(path), ["tag", "-d", name]).map(|_| ())
}

pub fn push_tag(path: &str, remote: &str, name: &str) -> Result<(), String> {
    run(Path::new(path), ["push", remote, &format!("refs/tags/{name}")]).map(|_| ())
}

// ---------- remotes ----------

pub fn remote_op(path: &str, op: &str, name: &str, value: Option<String>) -> Result<(), String> {
    let dir = Path::new(path);
    let v = value.unwrap_or_default();
    match op {
        "add" => run(dir, ["remote", "add", name, &v]),
        "set-url" => run(dir, ["remote", "set-url", name, &v]),
        "rename" => run(dir, ["remote", "rename", name, &v]),
        "remove" => run(dir, ["remote", "remove", name]),
        _ => Err(format!("Unknown remote operation {op}")),
    }
    .map(|_| ())
}

// ---------- stash ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StashInfo {
    pub index: usize,
    pub name: String,
    pub message: String,
    pub time: i64,
}

pub fn stash_list(path: &str) -> Result<Vec<StashInfo>, String> {
    let out = run(Path::new(path), ["stash", "list", "--format=%gd%x1f%gs%x1f%ct"])?;
    Ok(out
        .lines()
        .enumerate()
        .filter_map(|(i, l)| {
            let f: Vec<&str> = l.splitn(3, '\x1f').collect();
            (f.len() == 3).then(|| StashInfo {
                index: i,
                name: f[0].into(),
                message: f[1].into(),
                time: f[2].parse().unwrap_or(0),
            })
        })
        .collect())
}

pub fn stash_op(path: &str, op: &str, index: usize, message: Option<String>) -> Result<(), String> {
    let dir = Path::new(path);
    let r = format!("stash@{{{index}}}");
    match op {
        "push" => {
            let mut args = vec!["stash", "push", "--include-untracked"];
            let m = message.unwrap_or_default();
            if !m.trim().is_empty() {
                args.push("-m");
                args.push(&m);
            }
            run_magic(dir, args)
        }
        "apply" => run_magic(dir, ["stash", "apply", &r]),
        "pop" => run_magic(dir, ["stash", "pop", &r]),
        "drop" => run_magic(dir, ["stash", "drop", &r]),
        _ => Err(format!("Unknown stash operation {op}")),
    }
    .map(|_| ())
}

// ---------- conflicts ----------

pub fn conflict_op(path: &str, op: &str) -> Result<(), String> {
    let dir = Path::new(path);
    let state = repo::status(path)?.state;
    let cmd = match state {
        "merge" => "merge",
        "rebase" => "rebase",
        "cherry-pick" => "cherry-pick",
        "revert" => "revert",
        _ => return Err("The repository is not in a conflicted state".into()),
    };
    match op {
        "abort" => run(dir, [cmd, "--abort"]).map(|_| ()),
        "continue" => {
            if cmd == "merge" {
                run(dir, ["commit", "--no-edit"]).map(|_| ())
            } else {
                run(dir, ["-c", "core.editor=true", cmd, "--continue"]).map(|_| ())
            }
        }
        "skip" if cmd != "merge" => run(dir, ["-c", "core.editor=true", cmd, "--skip"]).map(|_| ()),
        _ => Err(format!("Unknown operation {op}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git").args(args).current_dir(dir).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn commit(dir: &Path, file: &str, msg: &str) {
        std::fs::write(dir.join(file), msg).unwrap();
        git(dir, &["add", "."]);
        git(dir, &["commit", "-q", "-m", msg]);
    }

    #[test]
    fn splits_mr_message() {
        let m = split_message("Fix login timeout\n\nRetry once when the token expired.\n\nRef: JIRA-123\n");
        assert_eq!(m.title, "Fix login timeout");
        assert_eq!(m.description, "Retry once when the token expired.\n\nRef: JIRA-123");
        // No blank line after the title: the title is still only the first line.
        let m = split_message("Title\nRef: JIRA-1");
        assert_eq!((m.title.as_str(), m.description.as_str()), ("Title", "Ref: JIRA-1"));
        assert_eq!(split_message("Only a title").description, "");
    }

    /// A feature branch started from v0.7 must end up on v0.8 with only its own commits.
    #[test]
    fn rebases_onto_new_target() {
        let base = std::env::temp_dir().join(format!("rgit-test-onto-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (origin, work) = (base.join("origin"), base.join("work"));
        std::fs::create_dir_all(&origin).unwrap();
        git(&origin, &["init", "-q", "-b", "main"]);
        git(&origin, &["config", "user.email", "t@t"]);
        git(&origin, &["config", "user.name", "t"]);
        commit(&origin, "base.txt", "base");
        git(&origin, &["checkout", "-q", "-b", "v0.7"]);
        commit(&origin, "v07.txt", "only on v0.7");
        git(&origin, &["checkout", "-q", "main"]);
        git(&origin, &["checkout", "-q", "-b", "v0.8"]);
        commit(&origin, "v08.txt", "only on v0.8");
        git(&base, &["clone", "-q", origin.to_str().unwrap(), "work"]);
        git(&work, &["config", "user.email", "t@t"]);
        git(&work, &["config", "user.name", "t"]);
        git(&work, &["checkout", "-q", "-b", "feature", "origin/v0.7"]);
        commit(&work, "f1.txt", "feature 1");
        commit(&work, "f2.txt", "feature 2");
        let path = work.to_str().unwrap();

        assert_eq!(guess_base(path, "origin", vec![]).unwrap().as_deref(), Some("origin/v0.7"));
        assert_eq!(guess_base(path, "origin", vec!["origin/v0.7".into()]).unwrap().as_deref(), Some("origin/main"));

        // Once pushed, its own remote copy (with an unpushed commit on top) must not win.
        git(&work, &["push", "-q", "-u", "origin", "feature"]);
        commit(&work, "f3.txt", "feature 3");
        assert_eq!(guess_base(path, "origin", vec![]).unwrap().as_deref(), Some("origin/v0.7"));
        git(&work, &["reset", "-q", "--hard", "HEAD~1"]);

        // MR text comes from our own oldest commit on the branch, never from v0.7's history.
        git(&work, &["commit", "-q", "--amend", "-m", "Feature title\n\nWhat it does.\n\nRef: T-1"]);
        git(&work, &["-c", "user.email=other@x", "commit", "-q", "--allow-empty", "-m", "someone else"]);
        let m = mr_text(path, Some("origin/v0.7".into())).unwrap().unwrap();
        assert_eq!((m.title.as_str(), m.description.as_str()), ("feature 1", ""));
        let m = mr_text(path, Some("HEAD~2".into())).unwrap().unwrap();
        assert_eq!((m.title.as_str(), m.description.as_str()), ("Feature title", "What it does.\n\nRef: T-1"));
        assert_eq!(mr_text(path, None).unwrap().unwrap().title, "someone else");
        git(&work, &["reset", "-q", "--hard", "HEAD~1"]);

        rebase_onto(path, "origin/v0.8", Some("origin/v0.7".into()), true, |_| {}).unwrap();
        let log = git(&work, &["log", "--format=%s"]);
        assert_eq!(log.lines().collect::<Vec<_>>(), ["Feature title", "feature 1", "only on v0.8", "base"]);

        assert!(rebase_onto(path, "--exec=x", None, true, |_| {}).is_err());
        assert!(rebase_onto(path, "origin/nope", None, true, |_| {}).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
}
