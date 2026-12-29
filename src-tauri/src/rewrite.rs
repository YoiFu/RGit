//! History-changing operations: cherry-pick, revert, merge, and editing commits (interactive
//! rebase driven by a plan instead of a text editor), plus conflict prediction for them.

use crate::git_cli::{run, run_code, run_env};
use serde::{Deserialize, Serialize};
use std::path::Path;

fn valid_sha(s: &str) -> Result<(), String> {
    if (4..=64).contains(&s.len()) && s.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(format!("Invalid commit id '{s}'"))
    }
}

fn valid_rev(dir: &Path, rev: &str) -> Result<(), String> {
    if rev.is_empty() || rev.starts_with('-') || rev.chars().any(char::is_whitespace) {
        return Err(format!("Invalid branch: {rev}"));
    }
    run(dir, ["rev-parse", "--verify", "--quiet", &format!("{rev}^{{commit}}")])
        .map(|_| ())
        .map_err(|_| format!("Branch not found: {rev}"))
}

fn parents(dir: &Path, sha: &str) -> Result<usize, String> {
    let line = run(dir, ["rev-list", "--parents", "-n", "1", sha])?;
    Ok(line.split_whitespace().count().saturating_sub(1))
}

// ---------- prediction ----------

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Prediction {
    /// "clean", "conflicts", "unknown" (old Git or not computable) or "nothing" (nothing to merge).
    pub status: String,
    pub files: Vec<String>,
    /// Commits the other side brings (merge only).
    pub commits: u32,
    /// The current branch can simply move forward (merge only).
    pub fast_forward: bool,
}

/// Simulates a three-way merge in memory (`git merge-tree --write-tree`, Git 2.38+; `--merge-base`
/// needs 2.40). The working tree and index are not touched. None when Git can't tell.
fn merge_tree(dir: &Path, base: Option<&str>, ours: &str, theirs: &str) -> Option<Vec<String>> {
    let mut args = vec!["merge-tree".to_string(), "--write-tree".into(), "--name-only".into(), "--no-messages".into()];
    if let Some(b) = base {
        args.push(format!("--merge-base={b}"));
    }
    args.extend([ours.to_string(), theirs.to_string()]);
    let (code, out, _) = run_code(dir, &args).ok()?;
    match code {
        0 => Some(Vec::new()),
        1 => {
            let mut files: Vec<String> = out.lines().skip(1).map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
            files.dedup();
            Some(files)
        }
        _ => None,
    }
}

fn verdict(files: Option<Vec<String>>) -> Prediction {
    match files {
        Some(f) if f.is_empty() => Prediction { status: "clean".into(), ..Default::default() },
        Some(f) => Prediction { status: "conflicts".into(), files: f, ..Default::default() },
        None => Prediction { status: "unknown".into(), ..Default::default() },
    }
}

pub fn predict_merge(path: &str, branch: &str) -> Result<Prediction, String> {
    let dir = Path::new(path);
    valid_rev(dir, branch)?;
    let commits: u32 = run(dir, ["rev-list", "--count", &format!("HEAD..{branch}")])?.trim().parse().unwrap_or(0);
    if commits == 0 {
        return Ok(Prediction { status: "nothing".into(), ..Default::default() });
    }
    let fast_forward = run_code(dir, ["merge-base", "--is-ancestor", "HEAD", branch]).map(|(c, _, _)| c == 0).unwrap_or(false);
    let mut p = if fast_forward { verdict(Some(Vec::new())) } else { verdict(merge_tree(dir, None, "HEAD", branch)) };
    p.commits = commits;
    p.fast_forward = fast_forward;
    Ok(p)
}

/// Each commit is checked against HEAD on its own (an approximation for several commits).
pub fn predict_pick(path: &str, commits: Vec<String>) -> Result<Vec<Prediction>, String> {
    let dir = Path::new(path);
    commits
        .iter()
        .map(|c| {
            valid_sha(c)?;
            if parents(dir, c)? != 1 {
                return Ok(verdict(None));
            }
            Ok(verdict(merge_tree(dir, Some(&format!("{c}^")), "HEAD", c)))
        })
        .collect()
}

pub fn predict_revert(path: &str, commit: &str, mainline: Option<u32>) -> Result<Prediction, String> {
    let dir = Path::new(path);
    valid_sha(commit)?;
    let n = parents(dir, commit)?;
    if n == 0 {
        return Ok(verdict(None));
    }
    let parent = format!("{commit}^{}", mainline.unwrap_or(1));
    Ok(verdict(merge_tree(dir, Some(commit), "HEAD", &parent)))
}

/// Whether `sha` is already part of the current branch.
pub fn in_head(path: &str, sha: &str) -> Result<bool, String> {
    valid_sha(sha)?;
    Ok(run_code(Path::new(path), ["merge-base", "--is-ancestor", sha, "HEAD"])?.0 == 0)
}

// ---------- actions ----------

/// Copies `commits` onto HEAD, oldest first. `commit = false` leaves the changes staged.
pub fn cherry_pick(path: &str, commits: Vec<String>, commit: bool, record_origin: bool) -> Result<(), String> {
    let dir = Path::new(path);
    if commits.is_empty() {
        return Err("No commits selected".into());
    }
    for c in &commits {
        valid_sha(c)?;
        if parents(dir, c)? > 1 {
            return Err("Merge commits can't be cherry-picked here. Pick the commits inside the merge instead.".into());
        }
    }
    // Newest first from git, so reverse to apply in the order they were made.
    let mut args = vec!["log".to_string(), "--no-walk=sorted".into(), "--format=%H".into()];
    args.extend(commits.iter().cloned());
    let mut ordered: Vec<String> = run(dir, &args)?.lines().map(String::from).collect();
    ordered.reverse();
    let mut args = vec!["-c".to_string(), "core.editor=true".into(), "cherry-pick".into()];
    if !commit {
        args.push("--no-commit".into());
    }
    if record_origin {
        args.push("-x".into());
    }
    args.extend(ordered);
    run(dir, &args).map(|_| ())
}

/// Adds a commit that undoes `commit`. A merge commit needs `mainline` (1 = keep the first parent).
pub fn revert(path: &str, commit: &str, mainline: Option<u32>, do_commit: bool) -> Result<(), String> {
    let dir = Path::new(path);
    valid_sha(commit)?;
    let mut args = vec!["-c".to_string(), "core.editor=true".into(), "revert".into(), "--no-edit".into()];
    if parents(dir, commit)? > 1 {
        args.push("-m".into());
        args.push(mainline.unwrap_or(1).to_string());
    }
    if !do_commit {
        args.push("--no-commit".into());
    }
    args.push(commit.into());
    run(dir, &args).map(|_| ())
}

/// `mode`: "no-ff" (always a merge commit), "ff" (fast-forward when possible) or "squash"
/// (one new commit with all the changes).
pub fn merge(path: &str, branch: &str, mode: &str, message: &str) -> Result<(), String> {
    let dir = Path::new(path);
    valid_rev(dir, branch)?;
    let msg = message.trim();
    match mode {
        "no-ff" | "ff" => {
            let mut args = vec!["-c", "core.editor=true", "merge", if mode == "ff" { "--ff" } else { "--no-ff" }];
            if !msg.is_empty() {
                args.extend(["-m", msg]);
            }
            args.push(branch);
            run(dir, args).map(|_| ())
        }
        "squash" => {
            run(dir, ["merge", "--squash", branch])?;
            let msg = if msg.is_empty() { format!("Squashed commit of '{branch}'") } else { msg.to_string() };
            run(dir, ["commit", "--cleanup=whitespace", "-m", &msg]).map(|_| ())
        }
        _ => Err(format!("Unknown merge mode '{mode}'")),
    }
}

pub fn checkout_detached(path: &str, sha: &str) -> Result<(), String> {
    valid_sha(sha)?;
    run(Path::new(path), ["checkout", "--detach", sha]).map(|_| ())
}

// ---------- edit commits (interactive rebase) ----------

#[derive(Deserialize)]
pub struct Step {
    /// "pick", "reword", "squash", "fixup" or "drop".
    pub action: String,
    pub id: String,
    /// New message for the commit this step starts (reword, or a group with squashed commits).
    pub message: Option<String>,
}

fn sh_quote(p: &Path) -> Result<String, String> {
    let s = p.to_string_lossy().replace('\\', "/");
    if s.contains('\'') {
        return Err("The repository path contains a quote character, which editing commits does not support".into());
    }
    Ok(format!("'{s}'"))
}

/// Turns the plan into a rebase todo list. Squash and fixup both become `fixup`, and a group's
/// final message is set with `exec git commit --amend -F <file>`, so no editor ever opens.
fn todo(steps: &[Step], msg_file: &mut impl FnMut(&str) -> Result<String, String>) -> Result<String, String> {
    let mut out = String::new();
    let mut pending: Option<String> = None;
    let flush = |out: &mut String, pending: &mut Option<String>, msg_file: &mut dyn FnMut(&str) -> Result<String, String>| -> Result<(), String> {
        if let Some(m) = pending.take() {
            let f = msg_file(&m)?;
            out.push_str(&format!("exec git commit --amend --no-verify --allow-empty --cleanup=whitespace -F {f}\n"));
        }
        Ok(())
    };
    let mut started = false;
    for s in steps {
        valid_sha(&s.id)?;
        match s.action.as_str() {
            "pick" | "reword" => {
                flush(&mut out, &mut pending, msg_file)?;
                out.push_str(&format!("pick {}\n", s.id));
                pending = s.message.clone().filter(|m| !m.trim().is_empty());
                started = true;
            }
            "squash" | "fixup" => {
                if !started {
                    return Err("The first commit can't be squashed: there is nothing before it to join".into());
                }
                out.push_str(&format!("fixup {}\n", s.id));
            }
            "drop" => out.push_str(&format!("drop {}\n", s.id)),
            a => return Err(format!("Unknown action '{a}'")),
        }
    }
    flush(&mut out, &mut pending, msg_file)?;
    Ok(out)
}

/// Rewrites the commits after `base` (None = from the first commit) following `steps`, in order.
/// `base` may be a branch: then the commits since HEAD split off from it are edited, in place.
pub fn edit_commits(path: &str, base: Option<String>, steps: Vec<Step>, autostash: bool) -> Result<(), String> {
    let dir = Path::new(path);
    let base = match base {
        Some(b) if valid_sha(&b).is_ok() => Some(b),
        Some(b) => {
            valid_rev(dir, &b)?;
            Some(run(dir, ["merge-base", "HEAD", &b])?.trim().to_string())
        }
        None => None,
    };
    // The plan must cover exactly the commits in the range, or some would be lost silently.
    let range = base.as_ref().map(|b| format!("{b}..HEAD")).unwrap_or_else(|| "HEAD".into());
    let listed = run(dir, ["rev-list", "--parents", &range])?;
    if listed.lines().any(|l| l.split_whitespace().count() > 2) {
        return Err("These commits include a merge commit, which editing commits does not support".into());
    }
    let mut have: Vec<String> = listed.lines().filter_map(|l| l.split_whitespace().next()).map(String::from).collect();
    let mut want: Vec<String> = steps.iter().map(|s| s.id.clone()).collect();
    have.sort();
    want.sort();
    if have != want {
        return Err("The branch changed since the list was opened. Close it and open it again.".into());
    }

    let git_dir = run(dir, ["rev-parse", "--absolute-git-dir"])?;
    let work = Path::new(git_dir.trim()).join("rgit-rebase");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let mut n = 0;
    let mut msg_file = |m: &str| -> Result<String, String> {
        n += 1;
        let f = work.join(format!("msg-{n}.txt"));
        std::fs::write(&f, m.trim()).map_err(|e| e.to_string())?;
        sh_quote(&f)
    };
    let plan = todo(&steps, &mut msg_file)?;
    let todo_file = work.join("todo");
    std::fs::write(&todo_file, plan).map_err(|e| e.to_string())?;
    let editor = format!("cp {}", sh_quote(&todo_file)?);

    let mut args = vec!["-c", "core.editor=true", "-c", "rebase.missingCommitsCheck=ignore", "rebase", "-i", "--no-autosquash"];
    if autostash {
        args.push("--autostash");
    }
    match &base {
        Some(b) => args.push(b),
        None => args.push("--root"),
    }
    run_env(dir, &[("GIT_SEQUENCE_EDITOR", &editor)], args).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git").args(args).current_dir(dir).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn commit(dir: &Path, file: &str, body: &str, msg: &str) -> String {
        std::fs::write(dir.join(file), body).unwrap();
        git(dir, &["add", "."]);
        git(dir, &["commit", "-q", "-m", msg]);
        git(dir, &["rev-parse", "HEAD"])
    }

    fn repo(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("rgit-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        git(&d, &["init", "-q", "-b", "main"]);
        git(&d, &["config", "user.email", "t@t"]);
        git(&d, &["config", "user.name", "t"]);
        git(&d, &["config", "core.autocrlf", "false"]);
        d
    }

    fn log(dir: &Path) -> Vec<String> {
        git(dir, &["log", "--format=%s"]).lines().map(String::from).collect()
    }

    #[test]
    fn predicts_and_merges() {
        let d = repo("merge");
        let p = d.to_str().unwrap();
        commit(&d, "a.txt", "1\n2\n3\n", "base");
        git(&d, &["checkout", "-q", "-b", "other"]);
        commit(&d, "a.txt", "1\nTWO\n3\n", "other edits a");
        commit(&d, "b.txt", "b\n", "other adds b");
        git(&d, &["checkout", "-q", "main"]);
        let ff = predict_merge(p, "other").unwrap();
        assert_eq!((ff.status.as_str(), ff.commits, ff.fast_forward), ("clean", 2, true));
        commit(&d, "a.txt", "1\nzwei\n3\n", "main edits a");
        let c = predict_merge(p, "other").unwrap();
        assert_eq!((c.status.as_str(), c.files.clone(), c.fast_forward), ("conflicts", vec!["a.txt".to_string()], false));
        // Nothing to merge the other way round once merged.
        git(&d, &["checkout", "-q", "other"]);
        commit(&d, "a.txt", "1\nzwei\n3\n", "other matches main");
        git(&d, &["checkout", "-q", "main"]);
        assert_eq!(predict_merge(p, "other").unwrap().status, "clean");
        merge(p, "other", "no-ff", "Merge other").unwrap();
        assert_eq!(log(&d)[0], "Merge other");
        assert_eq!(predict_merge(p, "other").unwrap().status, "nothing");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn cherry_picks_and_reverts() {
        let d = repo("pick");
        let p = d.to_str().unwrap();
        commit(&d, "a.txt", "1\n2\n3\n", "base");
        git(&d, &["checkout", "-q", "-b", "fix"]);
        let f1 = commit(&d, "b.txt", "b\n", "fix 1");
        let f2 = commit(&d, "c.txt", "c\n", "fix 2");
        let bad = commit(&d, "a.txt", "1\nX\n3\n", "fix 3 edits a");
        git(&d, &["checkout", "-q", "main"]);
        commit(&d, "a.txt", "1\nY\n3\n", "main edits a");
        let pr = predict_pick(p, vec![f1.clone(), bad.clone()]).unwrap();
        assert_eq!((pr[0].status.as_str(), pr[1].status.as_str()), ("clean", "conflicts"));
        assert!(!in_head(p, &f1).unwrap());
        // Given newest first, applied oldest first.
        cherry_pick(p, vec![f2.clone(), f1.clone()], true, false).unwrap();
        assert_eq!(&log(&d)[..2], ["fix 2", "fix 1"]);
        let head = git(&d, &["rev-parse", "HEAD"]);
        assert!(in_head(p, &head).unwrap());
        assert_eq!(predict_revert(p, &head, None).unwrap().status, "clean");
        revert(p, &head, None, true).unwrap();
        assert_eq!(log(&d)[0], "Revert \"fix 2\"");
        assert!(!d.join("c.txt").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn edits_commits_without_an_editor() {
        let d = repo("edit");
        let p = d.to_str().unwrap();
        let base = commit(&d, "base.txt", "x", "base");
        let a = commit(&d, "a.txt", "a", "Add checkout page");
        let typo = commit(&d, "a.txt", "a!", "fix typo");
        let wip = commit(&d, "w.txt", "w", "wip");
        let b = commit(&d, "b.txt", "b", "coupon stuff");
        let dbg = commit(&d, "d.txt", "d", "console.log debugging");
        let step = |action: &str, id: &str, message: Option<&str>| Step { action: action.into(), id: id.into(), message: message.map(String::from) };
        // Out-of-date plans are refused.
        assert!(edit_commits(p, Some(base.clone()), vec![step("pick", &a, None)], true).is_err());
        edit_commits(
            p,
            Some(base.clone()),
            vec![
                step("reword", &b, Some("Validate coupon codes\n\nRef: T-2")),
                step("pick", &a, Some("Add checkout page\n\nWith steps.\n\nRef: T-1 #42")),
                step("squash", &typo, None),
                step("fixup", &wip, None),
                step("drop", &dbg, None),
            ],
            true,
        )
        .unwrap();
        assert_eq!(log(&d), ["Add checkout page", "Validate coupon codes", "base"]);
        assert_eq!(git(&d, &["log", "-1", "--format=%B"]), "Add checkout page\n\nWith steps.\n\nRef: T-1 #42");
        assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "a!");
        assert!(d.join("w.txt").exists() && !d.join("d.txt").exists());
        let bad = edit_commits(p, None, vec![step("squash", &a, None)], true);
        assert!(bad.is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
