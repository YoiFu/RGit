use crate::git_cli::run;
use crate::repo;
use git2::{Repository, StatusOptions};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeInfo {
    pub path: String,
    pub name: String,
    /// The main worktree (the one holding the `.git` directory).
    pub main: bool,
    /// The worktree the request was made from.
    pub current: bool,
    pub head: Option<String>,
    pub branch: Option<String>,
    pub detached: bool,
    /// Lock reason (empty when locked without one).
    pub locked: Option<String>,
    /// Git reports the worktree as prunable (its folder is gone).
    pub prunable: bool,
    pub missing: bool,
    /// Uncommitted changes, only when requested.
    pub changes: Option<usize>,
    pub ahead: usize,
    pub behind: usize,
}

#[derive(Default, Debug, PartialEq)]
struct Raw {
    path: String,
    head: Option<String>,
    branch: Option<String>,
    detached: bool,
    bare: bool,
    locked: Option<String>,
    prunable: bool,
}

fn parse_porcelain(out: &str) -> Vec<Raw> {
    let mut list = Vec::new();
    let mut cur: Option<Raw> = None;
    for line in out.lines() {
        let (key, val) = line.split_once(' ').unwrap_or((line, ""));
        match key {
            "worktree" => {
                if let Some(r) = cur.take() {
                    list.push(r);
                }
                cur = Some(Raw { path: val.to_string(), ..Default::default() });
            }
            _ => {
                let Some(r) = cur.as_mut() else { continue };
                match key {
                    "HEAD" => r.head = Some(val.to_string()),
                    "branch" => r.branch = Some(val.trim_start_matches("refs/heads/").to_string()),
                    "detached" => r.detached = true,
                    "bare" => r.bare = true,
                    "locked" => r.locked = Some(val.to_string()),
                    "prunable" => r.prunable = true,
                    _ => {}
                }
            }
        }
    }
    if let Some(r) = cur {
        list.push(r);
    }
    list
}

/// Same shape as the paths `repo::discover` returns, so they can be compared.
pub fn norm(p: &str) -> String {
    let mut s = p.to_string();
    if cfg!(windows) {
        s = s.replace('/', "\\");
    }
    while s.len() > 3 && (s.ends_with('/') || s.ends_with('\\')) {
        s.pop();
    }
    s
}

fn same_path(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        norm(a).eq_ignore_ascii_case(&norm(b))
    } else {
        norm(a) == norm(b)
    }
}

fn count_changes(path: &str) -> Option<usize> {
    let repo = Repository::open(path).ok()?;
    let mut opts = StatusOptions::new();
    opts.include_untracked(true).recurse_untracked_dirs(false).include_ignored(false);
    repo.statuses(Some(&mut opts)).ok().map(|s| s.len())
}

fn ahead_behind(path: &str) -> (usize, usize) {
    (|| {
        let repo = Repository::open(path).ok()?;
        let head = repo.head().ok()?;
        let local = head.target()?;
        let name = head.shorthand()?.to_string();
        let up = repo.find_branch(&name, git2::BranchType::Local).ok()?.upstream().ok()?;
        repo.graph_ahead_behind(local, up.get().target()?).ok()
    })()
    .unwrap_or((0, 0))
}

pub fn list(path: &str, with_changes: bool) -> Result<Vec<WorktreeInfo>, String> {
    let out = run(Path::new(path), ["worktree", "list", "--porcelain"])?;
    let raws = parse_porcelain(&out);
    let mut list = Vec::new();
    for (i, r) in raws.into_iter().enumerate() {
        if r.bare {
            continue;
        }
        let p = norm(&r.path);
        let missing = !Path::new(&p).exists();
        let name = Path::new(&p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.clone());
        let (ahead, behind) = if missing || r.branch.is_none() { (0, 0) } else { ahead_behind(&p) };
        list.push(WorktreeInfo {
            current: same_path(&p, path),
            main: i == 0,
            changes: if with_changes && !missing { count_changes(&p) } else { None },
            name,
            head: r.head,
            branch: r.branch,
            detached: r.detached,
            locked: r.locked,
            prunable: r.prunable || missing,
            missing,
            ahead,
            behind,
            path: p,
        });
    }
    Ok(list)
}

/// `mode`: `branch` (check out an existing local branch), `remote` (local tracking branch for a
/// remote one), `new` (new branch `new_branch` starting at `target`) or `detach` (commit).
pub fn add(path: &str, dir: &str, mode: &str, target: &str, new_branch: Option<String>) -> Result<repo::RepoInfo, String> {
    let repo_dir = Path::new(path);
    let dest = Path::new(dir);
    if dest.is_file() || dest.read_dir().map(|mut d| d.next().is_some()).unwrap_or(false) {
        return Err(format!("'{dir}' already exists and is not empty"));
    }
    let mut args: Vec<String> = vec!["worktree".into(), "add".into()];
    match mode {
        "branch" => args.extend([dir.to_string(), target.to_string()]),
        "remote" => {
            let local = target.split_once('/').map(|x| x.1).unwrap_or(target);
            let exists = repo::branches(path)?.iter().any(|b| !b.remote && b.name == local);
            if exists {
                args.extend([dir.to_string(), local.to_string()]);
            } else {
                args.extend(["--track".into(), "-b".into(), local.to_string(), dir.to_string(), target.to_string()]);
            }
        }
        "new" => {
            let name = new_branch.ok_or("Missing branch name")?;
            run(repo_dir, ["check-ref-format", "--branch", &name]).map_err(|_| format!("'{name}' is not a valid branch name"))?;
            args.extend(["-b".into(), name, dir.to_string(), target.to_string()]);
        }
        "detach" => args.extend(["--detach".into(), dir.to_string(), target.to_string()]),
        _ => return Err(format!("Unknown mode '{mode}'")),
    }
    run(repo_dir, &args)?;
    repo::discover(dir)
}

pub fn remove(path: &str, dir: &str, force: bool) -> Result<(), String> {
    let mut args = vec!["worktree", "remove"];
    if force {
        args.push("--force");
    }
    args.push(dir);
    run(Path::new(path), args).map(|_| ())
}

pub fn prune(path: &str) -> Result<(), String> {
    run(Path::new(path), ["worktree", "prune"]).map(|_| ())
}

pub fn lock(path: &str, dir: &str, lock: bool, reason: Option<String>) -> Result<(), String> {
    let mut args: Vec<String> = vec!["worktree".into(), if lock { "lock" } else { "unlock" }.into()];
    if let Some(r) = reason.filter(|r| lock && !r.trim().is_empty()) {
        args.extend(["--reason".into(), r]);
    }
    args.push(dir.into());
    run(Path::new(path), args).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_porcelain() {
        let out = "worktree C:/r/main\nHEAD abc\nbranch refs/heads/feature/x\n\nworktree C:/r/wt\nHEAD def\ndetached\nlocked agent busy\n\nworktree C:/tmp/gone\nHEAD 123\nbranch refs/heads/fix\nprunable gitdir file points to non-existent location\n";
        let r = parse_porcelain(out);
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].branch.as_deref(), Some("feature/x"));
        assert!(r[1].detached && r[1].branch.is_none());
        assert_eq!(r[1].locked.as_deref(), Some("agent busy"));
        assert!(r[2].prunable);
    }

    fn git(dir: &Path, args: &[&str]) {
        run(dir, args).unwrap_or_else(|e| panic!("git {args:?}: {e}"));
    }

    #[test]
    fn add_list_lock_remove_prune() {
        // Use the temp dir's real path, as git reports it: on macOS /var is a symlink to
        // /private/var, and on Windows TEMP may hold an 8.3 short name (C:\Users\RUNNER~1).
        let tmp = std::fs::canonicalize(std::env::temp_dir()).unwrap();
        // Windows canonical paths carry a \\?\ prefix that git does not accept.
        #[cfg(windows)]
        let tmp = std::path::PathBuf::from(tmp.to_string_lossy().trim_start_matches(r"\\?\").to_string());
        let base = tmp.join(format!("rgit-test-wt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let main = base.join("main");
        std::fs::create_dir_all(&main).unwrap();
        git(&main, &["init", "-b", "main"]);
        git(&main, &["config", "user.email", "t@t"]);
        git(&main, &["config", "user.name", "t"]);
        std::fs::write(main.join("a.txt"), "a\n").unwrap();
        git(&main, &["add", "."]);
        git(&main, &["commit", "-m", "init"]);
        git(&main, &["branch", "other"]);
        let mp = main.to_string_lossy().to_string();

        let wt = base.join("main-other").to_string_lossy().to_string();
        let info = add(&mp, &wt, "branch", "other", None).unwrap();
        assert_eq!(info.main_path.as_deref().map(norm), Some(norm(&mp)));
        let wt2 = base.join("main-new").to_string_lossy().to_string();
        add(&mp, &wt2, "new", "main", Some("feat".into())).unwrap();

        std::fs::write(Path::new(&wt).join("b.txt"), "b\n").unwrap();
        let l = list(&wt, true).unwrap();
        assert_eq!(l.len(), 3);
        assert!(l[0].main && !l[0].current && l[0].branch.as_deref() == Some("main"));
        let o = l.iter().find(|w| w.branch.as_deref() == Some("other")).unwrap();
        assert!(o.current && o.changes == Some(1));
        assert!(l.iter().any(|w| w.branch.as_deref() == Some("feat")));

        lock(&mp, &wt2, true, Some("busy".into())).unwrap();
        let feat = list(&mp, false).unwrap().into_iter().find(|w| w.branch.as_deref() == Some("feat")).unwrap();
        assert_eq!(feat.locked.as_deref(), Some("busy"));
        assert!(remove(&mp, &wt2, false).is_err());
        lock(&mp, &wt2, false, None).unwrap();

        assert!(remove(&mp, &wt, false).is_err(), "dirty worktree needs force");
        remove(&mp, &wt, true).unwrap();

        std::fs::remove_dir_all(&wt2).unwrap();
        let l = list(&mp, false).unwrap();
        assert!(l.len() == 2 && l[1].missing && l[1].prunable);
        prune(&mp).unwrap();
        assert_eq!(list(&mp, false).unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&base);
    }
}
