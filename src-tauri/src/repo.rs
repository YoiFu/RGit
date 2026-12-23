use base64::Engine;
use git2::{
    BranchType, Delta, Diff, DiffFindOptions, DiffOptions, ErrorCode, Oid, Patch, Repository,
    RepositoryState, Status, StatusOptions, Tree,
};
use serde::Serialize;
use std::collections::HashSet;
use std::path::Path;

pub fn err(e: git2::Error) -> String {
    e.message().to_string()
}

pub fn open(path: &str) -> Result<Repository, String> {
    Repository::open(path).map_err(err)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoInfo {
    pub path: String,
    pub name: String,
    /// Path of the main worktree when this is a linked worktree.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_path: Option<String>,
}

pub fn discover(path: &str) -> Result<RepoInfo, String> {
    let repo = Repository::discover(path)
        .map_err(|_| format!("'{path}' is not a Git repository"))?;
    let wd = repo
        .workdir()
        .ok_or_else(|| "Bare repositories are not supported".to_string())?;
    let mut p = wd.to_string_lossy().to_string();
    while p.len() > 3 && (p.ends_with('/') || p.ends_with('\\')) {
        p.pop();
    }
    if cfg!(windows) {
        p = p.replace('/', "\\");
    }
    let name = Path::new(&p)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| p.clone());
    // A linked worktree's common dir is "<main>/.git"; its parent is the main worktree.
    let main_path = repo
        .is_worktree()
        .then(|| repo.commondir().to_path_buf())
        .filter(|c| c.file_name().is_some_and(|n| n == ".git"))
        .and_then(|c| c.parent().map(|m| crate::worktree::norm(&m.to_string_lossy())));
    Ok(RepoInfo { path: p, name, main_path })
}

// ---------- status ----------

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    pub path: String,
    pub old_path: Option<String>,
    pub kind: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoStatus {
    pub branch: Option<String>,
    pub detached: bool,
    pub unborn: bool,
    pub head_id: Option<String>,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub has_remote: bool,
    pub state: &'static str,
    pub stash_count: usize,
    /// Every changed path once (used for counts and conflict detection).
    pub files: Vec<FileChange>,
    /// HEAD → index.
    pub staged: Vec<FileChange>,
    /// Index → working tree, including untracked and conflicted files.
    pub unstaged: Vec<FileChange>,
}

fn state_name(s: RepositoryState) -> &'static str {
    match s {
        RepositoryState::Clean => "clean",
        RepositoryState::Merge => "merge",
        RepositoryState::Rebase
        | RepositoryState::RebaseInteractive
        | RepositoryState::RebaseMerge
        | RepositoryState::ApplyMailboxOrRebase => "rebase",
        RepositoryState::CherryPick | RepositoryState::CherryPickSequence => "cherry-pick",
        RepositoryState::Revert | RepositoryState::RevertSequence => "revert",
        _ => "other",
    }
}

pub fn head_info(repo: &Repository) -> Result<(Option<String>, bool, bool, Option<Oid>), String> {
    match repo.head() {
        Ok(h) => {
            let detached = repo.head_detached().unwrap_or(false);
            let name = if detached { None } else { h.shorthand().map(String::from) };
            Ok((name, detached, false, h.target()))
        }
        Err(e) if e.code() == ErrorCode::UnbornBranch || e.code() == ErrorCode::NotFound => {
            let name = repo
                .find_reference("HEAD")
                .ok()
                .and_then(|r| r.symbolic_target().map(|s| s.trim_start_matches("refs/heads/").to_string()));
            Ok((name, false, true, None))
        }
        Err(e) => Err(err(e)),
    }
}

pub fn status(path: &str) -> Result<RepoStatus, String> {
    let mut repo = open(path)?;
    let (branch, detached, unborn, head) = head_info(&repo)?;

    let mut upstream = None;
    let (mut ahead, mut behind) = (0, 0);
    if let (Some(b), Some(local)) = (&branch, head) {
        if let Ok(br) = repo.find_branch(b, BranchType::Local) {
            if let Ok(up) = br.upstream() {
                upstream = up.name().ok().flatten().map(String::from);
                if let Some(up_oid) = up.get().target() {
                    if let Ok((a, b)) = repo.graph_ahead_behind(local, up_oid) {
                        ahead = a;
                        behind = b;
                    }
                }
            }
        }
    }
    let has_remote = repo.remotes().map(|r| !r.is_empty()).unwrap_or(false);
    let state = state_name(repo.state());

    let mut files = Vec::new();
    let mut staged = Vec::new();
    let mut unstaged = Vec::new();
    {
        let mut opts = StatusOptions::new();
        opts.include_untracked(true)
            .recurse_untracked_dirs(true)
            .renames_head_to_index(true)
            .include_ignored(false);
        let statuses = repo.statuses(Some(&mut opts)).map_err(err)?;
        for e in statuses.iter() {
            let s = e.status();
            if s.is_ignored() {
                continue;
            }
            let h2i_new = e.head_to_index().and_then(|d| d.new_file().path().map(|p| p.to_string_lossy().to_string()));
            let h2i_old = e.head_to_index().and_then(|d| d.old_file().path().map(|p| p.to_string_lossy().to_string()));
            let i2w_new = e.index_to_workdir().and_then(|d| d.new_file().path().map(|p| p.to_string_lossy().to_string()));
            let fallback = e.path().map(String::from).unwrap_or_default();
            let path = i2w_new.clone().or(h2i_new.clone()).unwrap_or_else(|| fallback.clone());
            let renamed = s.contains(Status::INDEX_RENAMED);

            if s.is_conflicted() {
                unstaged.push(FileChange { path: path.clone(), old_path: None, kind: "conflicted" });
            } else {
                if s.intersects(Status::INDEX_NEW | Status::INDEX_MODIFIED | Status::INDEX_DELETED | Status::INDEX_RENAMED | Status::INDEX_TYPECHANGE) {
                    let kind = if s.contains(Status::INDEX_NEW) {
                        "added"
                    } else if s.contains(Status::INDEX_DELETED) {
                        "deleted"
                    } else if renamed {
                        "renamed"
                    } else {
                        "modified"
                    };
                    let p = h2i_new.clone().unwrap_or_else(|| fallback.clone());
                    staged.push(FileChange { path: p, old_path: if renamed { h2i_old.clone() } else { None }, kind });
                }
                if s.intersects(Status::WT_NEW | Status::WT_MODIFIED | Status::WT_DELETED | Status::WT_RENAMED | Status::WT_TYPECHANGE) {
                    let kind = if s.contains(Status::WT_NEW) {
                        "untracked"
                    } else if s.contains(Status::WT_DELETED) {
                        "deleted"
                    } else {
                        "modified"
                    };
                    unstaged.push(FileChange { path: i2w_new.clone().unwrap_or_else(|| fallback.clone()), old_path: None, kind });
                }
            }

            let kind = if s.is_conflicted() {
                "conflicted"
            } else if s.contains(Status::INDEX_NEW) {
                if s.contains(Status::WT_DELETED) {
                    continue;
                }
                "added"
            } else if s.contains(Status::WT_NEW) {
                "untracked"
            } else if s.intersects(Status::INDEX_DELETED | Status::WT_DELETED) {
                "deleted"
            } else if renamed {
                "renamed"
            } else {
                "modified"
            };
            let old_path = if renamed && kind == "renamed" { h2i_old } else { None };
            files.push(FileChange { path, old_path, kind });
        }
    }
    let by_path = |a: &FileChange, b: &FileChange| a.path.to_lowercase().cmp(&b.path.to_lowercase());
    files.sort_by(by_path);
    staged.sort_by(by_path);
    unstaged.sort_by(by_path);
    let mut stash_count = 0;
    let _ = repo.stash_foreach(|_, _, _| {
        stash_count += 1;
        true
    });

    Ok(RepoStatus {
        branch,
        detached,
        unborn,
        head_id: head.map(|o| o.to_string()),
        upstream,
        ahead,
        behind,
        has_remote,
        state,
        stash_count,
        files,
        staged,
        unstaged,
    })
}

// ---------- diff ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    pub kind: &'static str,
    pub old: Option<u32>,
    pub new: Option<u32>,
    pub text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffHunk {
    pub header: String,
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    pub lines: Vec<DiffLine>,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FileDiff {
    pub path: String,
    pub old_path: Option<String>,
    pub binary: bool,
    pub image: bool,
    pub old_image: Option<String>,
    pub new_image: Option<String>,
    pub truncated: bool,
    pub hunks: Vec<DiffHunk>,
}

const MAX_LINES: usize = 20_000;
pub const MAX_IMAGE: usize = 15 * 1024 * 1024;

pub fn image_mime(path: &str) -> Option<&'static str> {
    let ext = Path::new(path).extension()?.to_string_lossy().to_lowercase();
    Some(match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        _ => return None,
    })
}

pub fn data_uri(mime: &str, bytes: &[u8]) -> Option<String> {
    if bytes.len() > MAX_IMAGE {
        return None;
    }
    Some(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

fn blob_at(repo: &Repository, tree: Option<&Tree>, path: &str) -> Option<Vec<u8>> {
    let entry = tree?.get_path(Path::new(path)).ok()?;
    let blob = repo.find_blob(entry.id()).ok()?;
    Some(blob.content().to_vec())
}

fn patch_hunks(patch: &Patch) -> Result<(Vec<DiffHunk>, bool), String> {
    let mut hunks = Vec::new();
    let mut total = 0;
    for h in 0..patch.num_hunks() {
        let (hunk, n) = patch.hunk(h).map_err(err)?;
        let mut lines = Vec::with_capacity(n);
        for l in 0..n {
            let line = patch.line_in_hunk(h, l).map_err(err)?;
            let kind = match line.origin() {
                '+' => "add",
                '-' => "del",
                ' ' => "ctx",
                _ => "eof",
            };
            let mut text = String::from_utf8_lossy(line.content()).into_owned();
            while text.ends_with('\n') || text.ends_with('\r') {
                text.pop();
            }
            lines.push(DiffLine { kind, old: line.old_lineno(), new: line.new_lineno(), text });
        }
        total += n;
        hunks.push(DiffHunk {
            header: String::from_utf8_lossy(hunk.header()).trim_end().to_string(),
            old_start: hunk.old_start(),
            old_lines: hunk.old_lines(),
            new_start: hunk.new_start(),
            new_lines: hunk.new_lines(),
            lines,
        });
        if total > MAX_LINES {
            return Ok((hunks, true));
        }
    }
    Ok((hunks, false))
}

fn diff_for_path(diff: &Diff, file: &str) -> Result<FileDiff, String> {
    for i in 0..diff.deltas().len() {
        let delta = diff.get_delta(i).unwrap();
        let new_path = delta.new_file().path().map(|p| p.to_string_lossy().to_string());
        let old_path = delta.old_file().path().map(|p| p.to_string_lossy().to_string());
        if new_path.as_deref() != Some(file) && old_path.as_deref() != Some(file) {
            continue;
        }
        let mut out = FileDiff {
            path: file.to_string(),
            old_path: if delta.status() == Delta::Renamed { old_path } else { None },
            ..Default::default()
        };
        match Patch::from_diff(diff, i).map_err(err)? {
            Some(patch) => {
                if patch.delta().flags().is_binary() {
                    out.binary = true;
                } else {
                    let (h, t) = patch_hunks(&patch)?;
                    out.hunks = h;
                    out.truncated = t;
                }
            }
            None => out.binary = true,
        }
        return Ok(out);
    }
    Ok(FileDiff { path: file.to_string(), ..Default::default() })
}

fn base_opts(ignore_ws: bool) -> DiffOptions {
    let mut o = DiffOptions::new();
    o.context_lines(3).include_typechange(true).ignore_whitespace(ignore_ws);
    o
}

fn index_blob(repo: &Repository, path: &str) -> Option<Vec<u8>> {
    let index = repo.index().ok()?;
    let entry = index.get_path(Path::new(path), 0)?;
    Some(repo.find_blob(entry.id).ok()?.content().to_vec())
}

/// HEAD → index when `staged`, otherwise index → working tree (untracked files included).
fn area_diff<'r>(
    repo: &'r Repository,
    file: &str,
    old_path: Option<&str>,
    staged: bool,
    ignore_ws: bool,
) -> Result<Diff<'r>, String> {
    let mut opts = base_opts(ignore_ws);
    opts.pathspec(file).disable_pathspec_match(true);
    if let Some(o) = old_path {
        opts.pathspec(o);
    }
    if staged {
        let head_tree = repo.head().ok().and_then(|h| h.peel_to_tree().ok());
        let mut diff = repo
            .diff_tree_to_index(head_tree.as_ref(), None, Some(&mut opts))
            .map_err(err)?;
        if old_path.is_some() {
            diff.find_similar(Some(DiffFindOptions::new().renames(true))).map_err(err)?;
        }
        Ok(diff)
    } else {
        let with_untracked = |o: &mut DiffOptions| {
            o.include_untracked(true).recurse_untracked_dirs(true).show_untracked_content(true);
        };
        with_untracked(&mut opts);
        let diff = repo.diff_index_to_workdir(None, Some(&mut opts)).map_err(err)?;
        if has_delta(&diff, file) {
            return Ok(diff);
        }
        // libgit2 leaves out untracked files below a folder that contains a stray `.git`
        // directory when the diff is limited by a pathspec, so retry without one.
        let mut all = base_opts(ignore_ws);
        with_untracked(&mut all);
        repo.diff_index_to_workdir(None, Some(&mut all)).map_err(err)
    }
}

fn has_delta(diff: &Diff, file: &str) -> bool {
    let target = Path::new(file);
    diff.deltas()
        .any(|d| d.new_file().path() == Some(target) || d.old_file().path() == Some(target))
}

pub fn working_diff(
    path: &str,
    file: &str,
    old_path: Option<String>,
    ignore_ws: bool,
    staged: bool,
) -> Result<FileDiff, String> {
    let repo = open(path)?;
    let head_tree = repo.head().ok().and_then(|h| h.peel_to_tree().ok());

    if let Some(mime) = image_mime(file) {
        let (old, new) = if staged {
            (blob_at(&repo, head_tree.as_ref(), old_path.as_deref().unwrap_or(file)), index_blob(&repo, file))
        } else {
            (index_blob(&repo, file), std::fs::read(Path::new(path).join(file)).ok())
        };
        return Ok(FileDiff {
            path: file.into(),
            old_path,
            image: true,
            old_image: old.and_then(|b| data_uri(mime, &b)),
            new_image: new.and_then(|b| data_uri(mime, &b)),
            ..Default::default()
        });
    }

    // libgit2 yields no patch for unmerged entries; diff HEAD against the file on disk so the
    // conflict markers are visible.
    if repo.status_file(Path::new(file)).map(|s| s.is_conflicted()).unwrap_or(false) {
        let old = blob_at(&repo, head_tree.as_ref(), file).unwrap_or_default();
        let mut new = std::fs::read(Path::new(path).join(file)).unwrap_or_default();
        // With core.autocrlf the checkout has CRLF while the blob has LF; compare in the blob's form.
        if !old.windows(2).any(|w| w == b"\r\n") {
            let mut v = Vec::with_capacity(new.len());
            for (i, &b) in new.iter().enumerate() {
                if !(b == b'\r' && new.get(i + 1) == Some(&b'\n')) {
                    v.push(b);
                }
            }
            new = v;
        }
        let mut opts = base_opts(ignore_ws);
        let patch = Patch::from_buffers(&old, Some(Path::new(file)), &new, Some(Path::new(file)), Some(&mut opts))
            .map_err(err)?;
        let mut out = FileDiff { path: file.into(), ..Default::default() };
        if patch.delta().flags().is_binary() {
            out.binary = true;
        } else {
            let (h, t) = patch_hunks(&patch)?;
            out.hunks = h;
            out.truncated = t;
        }
        return Ok(out);
    }

    let diff = area_diff(&repo, file, old_path.as_deref(), staged, ignore_ws)?;
    diff_for_path(&diff, file)
}

/// Builds a patch that moves only the selected changed lines of `file` between the working tree
/// and the index. Lines are identified by their old-side (deletions) or new-side (additions)
/// line number in the area's diff.
///
/// Staging (`staged == false`, index → working tree, applied forward): unselected deletions
/// become context and unselected additions are dropped, as `git add -p` does.
/// Unstaging (`staged == true`, HEAD → index, applied with `--reverse`): unselected additions
/// are already in the index so they become context, and unselected deletions are dropped.
pub fn lines_patch(
    path: &str,
    file: &str,
    staged: bool,
    sel_del: &HashSet<u32>,
    sel_add: &HashSet<u32>,
) -> Result<Option<Vec<u8>>, String> {
    let repo = open(path)?;
    let diff = area_diff(&repo, file, None, staged, false)?;
    let target = Path::new(file);
    let Some(idx) = (0..diff.deltas().len())
        .find(|&i| diff.get_delta(i).and_then(|d| d.new_file().path().map(|p| p == target)).unwrap_or(false))
    else {
        return Ok(None);
    };
    let delta = diff.get_delta(idx).unwrap();
    let new_file = !staged && delta.status() == Delta::Untracked;
    let mode = if delta.new_file().mode() == git2::FileMode::BlobExecutable { "100755" } else { "100644" };
    let Some(patch) = Patch::from_diff(&diff, idx).map_err(err)? else {
        return Ok(None);
    };
    if patch.delta().flags().is_binary() {
        return Err(format!("{file}: binary files can only be staged as a whole"));
    }

    let mut out = format!("diff --git a/{file} b/{file}\n").into_bytes();
    if new_file {
        out.extend_from_slice(format!("new file mode {mode}\n--- /dev/null\n").as_bytes());
    } else {
        out.extend_from_slice(format!("--- a/{file}\n").as_bytes());
    }
    out.extend_from_slice(format!("+++ b/{file}\n").as_bytes());

    let mut shift: i64 = 0;
    let mut any = false;
    for h in 0..patch.num_hunks() {
        let (hunk, n) = patch.hunk(h).map_err(err)?;
        let mut body = Vec::new();
        let (mut old_n, mut new_n, mut adds, mut dels) = (0i64, 0i64, 0i64, 0i64);
        let mut prev_kept = false;
        for l in 0..n {
            let line = patch.line_in_hunk(h, l).map_err(err)?;
            let selected = match line.origin() {
                '-' => line.old_lineno().is_some_and(|x| sel_del.contains(&x)),
                '+' => line.new_lineno().is_some_and(|x| sel_add.contains(&x)),
                _ => false,
            };
            let prefix = match (line.origin(), selected, staged) {
                (' ', _, _) => Some(b' '),
                ('-', true, _) => Some(b'-'),
                ('+', true, _) => Some(b'+'),
                ('-', false, false) | ('+', false, true) => Some(b' '),
                ('-', false, true) | ('+', false, false) => None,
                // "No newline at end of file" markers belong to the line just before them.
                ('=' | '>' | '<', _, _) => {
                    if prev_kept {
                        body.extend_from_slice(b"\\ No newline at end of file\n");
                    }
                    continue;
                }
                _ => continue,
            };
            let Some(prefix) = prefix else {
                prev_kept = false;
                continue;
            };
            prev_kept = true;
            match prefix {
                b' ' => (old_n, new_n) = (old_n + 1, new_n + 1),
                b'-' => (old_n, dels) = (old_n + 1, dels + 1),
                _ => (new_n, adds) = (new_n + 1, adds + 1),
            }
            body.push(prefix);
            body.extend_from_slice(line.content());
            if !line.content().ends_with(b"\n") {
                body.push(b'\n');
            }
        }
        if adds == 0 && dels == 0 {
            continue;
        }
        any = true;
        // The side git checks the patch against keeps its exact position; the other side is
        // derived from the changes kept in earlier hunks.
        let (old_start, new_start) = if staged {
            let ns = hunk.new_start() as i64;
            let os = ns - shift;
            (if old_n == 0 { (os - 1).max(0) } else { os.max(1) }, ns)
        } else {
            let os = hunk.old_start() as i64;
            let ns = os + shift;
            (os, if new_n == 0 { (ns - 1).max(0) } else { ns.max(1) })
        };
        out.extend_from_slice(format!("@@ -{old_start},{old_n} +{new_start},{new_n} @@\n").as_bytes());
        out.extend_from_slice(&body);
        shift += adds - dels;
    }
    Ok(any.then_some(out))
}
fn commit_trees<'r>(repo: &'r Repository, id: &str) -> Result<(Option<Tree<'r>>, Tree<'r>), String> {
    let oid = Oid::from_str(id).map_err(err)?;
    let c = repo.find_commit(oid).map_err(err)?;
    let tree = c.tree().map_err(err)?;
    let parent = if c.parent_count() > 0 {
        Some(c.parent(0).map_err(err)?.tree().map_err(err)?)
    } else {
        None
    };
    Ok((parent, tree))
}

fn commit_diff<'r>(repo: &'r Repository, parent: Option<&Tree<'r>>, tree: &Tree<'r>, ignore_ws: bool) -> Result<Diff<'r>, String> {
    let mut opts = base_opts(ignore_ws);
    let mut diff = repo
        .diff_tree_to_tree(parent, Some(tree), Some(&mut opts))
        .map_err(err)?;
    diff.find_similar(Some(DiffFindOptions::new().renames(true))).map_err(err)?;
    Ok(diff)
}

pub fn commit_files(path: &str, id: &str) -> Result<Vec<FileChange>, String> {
    let repo = open(path)?;
    let (parent, tree) = commit_trees(&repo, id)?;
    let diff = commit_diff(&repo, parent.as_ref(), &tree, false)?;
    let mut files = Vec::new();
    for d in diff.deltas() {
        let new_path = d.new_file().path().map(|p| p.to_string_lossy().to_string());
        let old_path = d.old_file().path().map(|p| p.to_string_lossy().to_string());
        let kind = match d.status() {
            Delta::Added | Delta::Copied => "added",
            Delta::Deleted => "deleted",
            Delta::Renamed => "renamed",
            _ => "modified",
        };
        let path = if kind == "deleted" { old_path.clone() } else { new_path }.unwrap_or_default();
        files.push(FileChange {
            path,
            old_path: if kind == "renamed" { old_path } else { None },
            kind,
        });
    }
    Ok(files)
}

const MAX_FILE: usize = 20 * 1024 * 1024;

/// Lines of the new side of a diff, used to show unchanged lines around hunks.
/// `source`: `worktree`, `index`, or a commit id. Line endings are dropped like in diff lines.
pub fn file_lines(path: &str, file: &str, source: &str) -> Result<Vec<String>, String> {
    let repo = open(path)?;
    let bytes = match source {
        "worktree" => std::fs::read(Path::new(path).join(file)).map_err(|e| format!("{file}: {e}"))?,
        "index" => index_blob(&repo, file).ok_or_else(|| format!("{file} is not in the index"))?,
        id => {
            let tree = repo.revparse_single(id).and_then(|o| o.peel_to_tree()).map_err(err)?;
            blob_at(&repo, Some(&tree), file).ok_or_else(|| format!("{file} is not in {id}"))?
        }
    };
    if bytes.len() > MAX_FILE {
        return Err("File is too large".into());
    }
    if bytes.contains(&0) {
        return Err("Binary file".into());
    }
    let text = String::from_utf8_lossy(&bytes);
    let mut lines: Vec<String> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_string()).collect();
    if text.ends_with('\n') || text.is_empty() {
        lines.pop();
    }
    Ok(lines)
}

pub fn commit_file_diff(path: &str, id: &str, file: &str, old_path: Option<String>, ignore_ws: bool) -> Result<FileDiff, String> {
    let repo = open(path)?;
    let (parent, tree) = commit_trees(&repo, id)?;
    if let Some(mime) = image_mime(file) {
        let old = blob_at(&repo, parent.as_ref(), old_path.as_deref().unwrap_or(file));
        let new = blob_at(&repo, Some(&tree), file);
        return Ok(FileDiff {
            path: file.into(),
            old_path,
            image: true,
            old_image: old.and_then(|b| data_uri(mime, &b)),
            new_image: new.and_then(|b| data_uri(mime, &b)),
            ..Default::default()
        });
    }
    let diff = commit_diff(&repo, parent.as_ref(), &tree, ignore_ws)?;
    diff_for_path(&diff, file)
}

// ---------- branches, tags, remotes ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchInfo {
    pub name: String,
    pub remote: bool,
    pub current: bool,
    pub upstream: Option<String>,
    pub target: Option<String>,
    pub time: i64,
}

pub fn branches(path: &str) -> Result<Vec<BranchInfo>, String> {
    let repo = open(path)?;
    let mut out = Vec::new();
    for item in repo.branches(None).map_err(err)? {
        let (b, kind) = item.map_err(err)?;
        let Some(name) = b.name().ok().flatten().map(String::from) else { continue };
        if kind == BranchType::Remote && name.ends_with("/HEAD") {
            continue;
        }
        let target = b.get().target();
        let time = target
            .and_then(|t| repo.find_commit(t).ok())
            .map(|c| c.time().seconds())
            .unwrap_or(0);
        let upstream = if kind == BranchType::Local {
            b.upstream().ok().and_then(|u| u.name().ok().flatten().map(String::from))
        } else {
            None
        };
        out.push(BranchInfo {
            name,
            remote: kind == BranchType::Remote,
            current: b.is_head(),
            upstream,
            target: target.map(|t| t.to_string()),
            time,
        });
    }
    Ok(out)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TagInfo {
    pub name: String,
    pub target: Option<String>,
}

pub fn tags(path: &str) -> Result<Vec<TagInfo>, String> {
    let repo = open(path)?;
    let names = repo.tag_names(None).map_err(err)?;
    let mut out = Vec::new();
    for n in names.iter().flatten() {
        let target = repo
            .revparse_single(&format!("refs/tags/{n}"))
            .ok()
            .and_then(|o| o.peel_to_commit().ok())
            .map(|c| c.id().to_string());
        out.push(TagInfo { name: n.to_string(), target });
    }
    out.sort_by(|a, b| b.name.cmp(&a.name));
    Ok(out)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteInfo {
    pub name: String,
    pub url: Option<String>,
}

pub fn remotes(path: &str) -> Result<Vec<RemoteInfo>, String> {
    let repo = open(path)?;
    let names = repo.remotes().map_err(err)?;
    Ok(names
        .iter()
        .flatten()
        .map(|n| RemoteInfo {
            name: n.to_string(),
            url: repo.find_remote(n).ok().and_then(|r| r.url().map(String::from)),
        })
        .collect())
}

/// Returns (message, is_root) of HEAD.
pub fn head_commit(path: &str) -> Result<(String, bool), String> {
    let repo = open(path)?;
    let c = repo.head().map_err(err)?.peel_to_commit().map_err(err)?;
    Ok((c.message().unwrap_or("").to_string(), c.parent_count() == 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// libgit2 drops untracked files below a folder holding a stray `.git` directory from a
    /// pathspec-limited workdir diff; `area_diff` must still return them.
    #[test]
    fn untracked_file_below_stray_git_dir_has_diff() {
        let dir = std::env::temp_dir().join(format!("rgit-test-stray-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Src/Lib")).unwrap();
        let repo = Repository::init(&dir).unwrap();
        std::fs::write(dir.join("Src/Lib/Tracked.ts"), "export const t = 1;\n").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("Src/Lib/Tracked.ts")).unwrap();
        index.write().unwrap();
        std::fs::create_dir_all(dir.join("Src/.git")).unwrap();
        std::fs::write(dir.join("Src/.git/marker"), "x").unwrap();
        std::fs::write(dir.join("Src/Lib/New.ts"), "export const n = 1;\nexport const m = 2;\n").unwrap();

        let path = dir.to_string_lossy().to_string();
        let d = working_diff(&path, "Src/Lib/New.ts", None, false, false).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(d.hunks.len(), 1);
        assert_eq!(d.hunks[0].lines.iter().filter(|l| l.kind == "add").count(), 2);
    }

    #[test]
    fn file_lines_from_worktree_index_and_commit() {
        let dir = std::env::temp_dir().join(format!("rgit-test-file-lines-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        let run = |args: &[&str]| crate::git_cli::run(&dir, args).unwrap();
        run(&["init", "-b", "main"]);
        run(&["config", "user.email", "t@t"]);
        run(&["config", "user.name", "t"]);
        run(&["config", "core.autocrlf", "false"]);
        std::fs::write(dir.join("src/a.txt"), "one\ntwo\n").unwrap();
        run(&["add", "."]);
        run(&["commit", "-m", "c1"]);
        let id = run(&["rev-parse", "HEAD"]).trim().to_string();
        std::fs::write(dir.join("src/a.txt"), "one\ntwo\nthree").unwrap();
        run(&["add", "."]);
        std::fs::write(dir.join("src/a.txt"), "one\r\nTWO\r\nthree\r\nfour\r\n").unwrap();

        let p = dir.to_string_lossy().to_string();
        let lines = |src: &str| file_lines(&p, "src/a.txt", src).unwrap();
        assert_eq!(lines(&id), ["one", "two"]);
        assert_eq!(lines("index"), ["one", "two", "three"]);
        assert_eq!(lines("worktree"), ["one", "TWO", "three", "four"]);
        assert!(file_lines(&p, "src/missing.txt", "index").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
