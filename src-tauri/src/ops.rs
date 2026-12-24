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

pub fn push(path: &str, on_line: impl FnMut(&str)) -> Result<(), String> {
    let dir = Path::new(path);
    let st = repo::status(path)?;
    let mut args: Vec<String> = vec!["push".into(), "--progress".into()];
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
        _ => Err(format!("Unknown operation {op}")),
    }
}
