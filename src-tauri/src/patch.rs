//! Checking and applying `.patch` / `.diff` files (plain diffs or `git format-patch` mail).

use crate::git_cli;
use serde::Serialize;
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::process::Stdio;

const MAX_SIZE: usize = 50 * 1024 * 1024;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PatchFile {
    pub path: String,
    pub old_path: Option<String>,
    /// added | deleted | modified | renamed
    pub kind: String,
    pub additions: Option<usize>,
    pub deletions: Option<usize>,
    /// ok | applied | merge | conflict | fail
    pub result: String,
    pub message: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MailCommit {
    pub subject: String,
    pub author: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PatchCheck {
    pub files: Vec<PatchFile>,
    /// `git apply` would succeed as is.
    pub clean: bool,
    /// The whole patch is already present (it applies in reverse).
    pub applied: bool,
    /// Plain apply fails, but `git apply --3way` succeeds (possibly leaving conflicts).
    pub three_way: bool,
    pub conflicts: usize,
    /// Path strip level (`-p`) that matched the repository layout.
    pub strip: u32,
    /// CRLF line endings in the patch had to be turned into LF for it to match.
    pub lf: bool,
    /// Commits when the input is `git format-patch` output (can be applied with `git am`).
    pub commits: Vec<MailCommit>,
    pub warnings: Vec<String>,
}

/// Returns the text and whether it was UTF-16.
fn decode(bytes: &[u8]) -> Result<(String, bool), String> {
    let utf16 = |be: bool| {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| if be { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) })
            .collect();
        String::from_utf16(&units).map(|s| (s, true)).map_err(|_| "The file is not valid UTF-16 text".to_string())
    };
    // PowerShell 5 `git diff > x.patch` writes UTF-16 with a BOM, which git cannot read.
    match bytes {
        [0xFF, 0xFE, ..] => utf16(false),
        [0xFE, 0xFF, ..] => utf16(true),
        [0xEF, 0xBB, 0xBF, rest @ ..] => Ok((String::from_utf8_lossy(rest).into_owned(), false)),
        _ => Ok((String::from_utf8_lossy(bytes).into_owned(), false)),
    }
}

/// Reads the dropped files in name order (a `format-patch` series is numbered) as one input.
/// `lf` turns CRLF into LF (patches saved by Windows editors). UTF-16 input always gets it: it
/// comes from a PowerShell 5 redirect (`git diff > x.patch`), which also rewrites every line
/// ending as CRLF.
pub fn load(files: &[String], lf: bool) -> Result<Vec<u8>, String> {
    let mut sorted = files.to_vec();
    sorted.sort_by_key(|f| Path::new(f).file_name().map(|n| n.to_string_lossy().to_lowercase()));
    let mut out = String::new();
    for f in &sorted {
        let bytes = std::fs::read(f).map_err(|e| format!("{f}: {e}"))?;
        if out.len() + bytes.len() > MAX_SIZE {
            return Err("Patch is too large (max 50 MB)".into());
        }
        let (text, utf16) = decode(&bytes)?;
        if text.contains('\0') {
            return Err(format!("{f}: not a text file"));
        }
        if lf || utf16 {
            out.push_str(&text.replace("\r\n", "\n"));
        } else {
            out.push_str(&text);
        }
        if !out.ends_with('\n') {
            out.push('\n');
        }
    }
    Ok(out.into_bytes())
}

struct Out {
    ok: bool,
    text: String,
}

fn git_raw(dir: &Path, args: &[String], input: &[u8]) -> Result<Out, String> {
    let mut child = git_cli::git(Some(dir))
        .args(["-c", "core.quotePath=false"])
        .args(args)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to run git: {e}"))?;
    let mut stdin = child.stdin.take().expect("stdin piped");
    let data = input.to_vec();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&data);
    });
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let _ = writer.join();
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    Ok(Out { ok: out.status.success(), text })
}

fn error_text(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("error:") || l.starts_with("fatal:"))
        .map(|l| l.trim_start_matches("error:").trim_start_matches("fatal:").trim())
        .filter(|l| *l != "while searching for:")
        .collect();
    if lines.is_empty() { text.trim().to_string() } else { lines.join("\n") }
}

#[derive(Debug, PartialEq)]
enum Verdict {
    Ok,
    Conflict,
    Fail(String),
}

/// Splits `git apply -v` output into per-file results, keyed by the (new) path.
fn parse_verbose(text: &str) -> HashMap<String, Verdict> {
    let mut res = HashMap::new();
    let mut cur: Option<(String, Vec<String>, bool)> = None;
    let flush = |cur: &mut Option<(String, Vec<String>, bool)>, res: &mut HashMap<String, Verdict>| {
        if let Some((name, errs, conflict)) = cur.take() {
            let v = if !errs.is_empty() {
                Verdict::Fail(errs.join("\n"))
            } else if conflict {
                Verdict::Conflict
            } else {
                Verdict::Ok
            };
            res.insert(name, v);
        }
    };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("Checking patch ") {
            flush(&mut cur, &mut res);
            let name = rest.strip_suffix("...").unwrap_or(rest);
            let name = name.rsplit(" => ").next().unwrap_or(name).to_string();
            cur = Some((name, Vec::new(), false));
        } else if let Some((_, errs, conflict)) = cur.as_mut() {
            if line.starts_with("Applied patch to ") && line.ends_with("with conflicts.") {
                *conflict = true;
            } else if let Some(e) = line.strip_prefix("error: ") {
                if e != "while searching for:" {
                    errs.push(e.to_string());
                }
            }
        }
    }
    flush(&mut cur, &mut res);
    res
}

fn is_missing(msg: &str) -> bool {
    msg.contains("No such file or directory") || msg.contains("does not exist in index")
}

/// Files listed by `git apply --numstat -z` and `--summary`.
fn list_files(dir: &Path, strip: u32, input: &[u8]) -> Result<Vec<PatchFile>, String> {
    let p = format!("-p{strip}");
    let out = git_raw(dir, &["apply".into(), p.clone(), "--numstat".into(), "-z".into(), "-".into()], input)?;
    if !out.ok {
        let e = error_text(&out.text);
        return Err(if e.contains("No valid patches") { "The file does not contain a patch or diff".into() } else { e });
    }
    let mut files = Vec::new();
    let mut parts = out.text.split('\0');
    while let Some(head) = parts.next() {
        if head.is_empty() {
            continue;
        }
        let mut cols = head.splitn(3, '\t');
        let (add, del, path) = (cols.next().unwrap_or(""), cols.next().unwrap_or(""), cols.next().unwrap_or(""));
        let (path, old_path) = if path.is_empty() {
            let old = parts.next().unwrap_or("").to_string();
            (parts.next().unwrap_or("").to_string(), Some(old))
        } else {
            (path.to_string(), None)
        };
        files.push(PatchFile {
            kind: if old_path.is_some() { "renamed" } else { "modified" }.into(),
            path,
            old_path,
            additions: add.parse().ok(),
            deletions: del.parse().ok(),
            result: "ok".into(),
            message: None,
        });
    }
    let sum = git_raw(dir, &["apply".into(), p, "--summary".into(), "-".into()], input)?;
    for line in sum.text.lines() {
        let line = line.trim();
        for (prefix, kind) in [("create mode ", "added"), ("delete mode ", "deleted")] {
            if let Some(rest) = line.strip_prefix(prefix) {
                let path = rest.split_once(' ').map(|(_, p)| p).unwrap_or(rest);
                if let Some(f) = files.iter_mut().find(|f| f.path == path) {
                    f.kind = kind.into();
                }
            }
        }
    }
    Ok(files)
}

fn mail_commits(text: &str) -> Vec<MailCommit> {
    let mut commits = Vec::new();
    let mut in_header = false;
    let mut cur = MailCommit { subject: String::new(), author: String::new() };
    let mut last_subject = false;
    for line in text.lines() {
        if line.starts_with("From ") && line.ends_with("Mon Sep 17 00:00:00 2001") {
            if in_header || !cur.subject.is_empty() {
                commits.push(std::mem::replace(&mut cur, MailCommit { subject: String::new(), author: String::new() }));
            }
            in_header = true;
            continue;
        }
        if !in_header {
            continue;
        }
        if line.is_empty() {
            in_header = false;
            continue;
        }
        if let Some(s) = line.strip_prefix("Subject: ") {
            let s = s.trim();
            let s = if s.starts_with('[') { s.split_once("] ").map(|(_, r)| r).unwrap_or(s) } else { s };
            cur.subject = s.to_string();
            last_subject = true;
        } else if let Some(a) = line.strip_prefix("From: ") {
            cur.author = a.trim().to_string();
            last_subject = false;
        } else if last_subject && line.starts_with([' ', '\t']) {
            cur.subject.push(' ');
            cur.subject.push_str(line.trim());
        } else {
            last_subject = false;
        }
    }
    if !cur.subject.is_empty() || in_header {
        commits.push(cur);
    }
    commits
}

fn apply_args(strip: u32, ignore_ws: bool, extra: &[&str]) -> Vec<String> {
    let mut a = vec!["apply".to_string(), format!("-p{strip}")];
    if ignore_ws {
        a.push("--ignore-whitespace".into());
    }
    a.extend(extra.iter().map(|s| s.to_string()));
    a.push("-".into());
    a
}

pub fn check(path: &str, files: &[String], stage: bool, ignore_ws: bool) -> Result<PatchCheck, String> {
    let dir = Path::new(path);
    let raw = load(files, false)?;
    let mut variants = Vec::new();
    if raw.windows(2).any(|w| w == b"\r\n") {
        variants.push((true, load(files, true)?));
    }
    variants.insert(0, (false, raw));
    let mut extra = vec!["--check", "-v"];
    if stage {
        extra.push("--index");
    }

    // Patches made with `diff -u` or from a sub-folder use a different prefix depth; pick the
    // strip level under which the patched files actually exist. Score: (missing files, failures).
    let mut best: Option<(bool, u32, Vec<PatchFile>, Out, (usize, usize))> = None;
    let mut first_err = None;
    for (lf, input) in &variants {
        for strip in [1, 0, 2, 3] {
            let list = match list_files(dir, strip, input) {
                Ok(l) => l,
                Err(e) => {
                    first_err.get_or_insert(e);
                    continue;
                }
            };
            let out = git_raw(dir, &apply_args(strip, ignore_ws, &extra), input)?;
            let score = if out.ok {
                (0, 0)
            } else {
                let v = parse_verbose(&out.text);
                let missing = v.values().filter(|v| matches!(v, Verdict::Fail(m) if is_missing(m))).count();
                (missing, v.values().filter(|v| **v != Verdict::Ok).count().max(1))
            };
            if best.as_ref().is_none_or(|b| score < b.4) {
                best = Some((*lf, strip, list, out, score));
            }
            if score.0 == 0 {
                break;
            }
        }
        if best.as_ref().is_some_and(|b| b.3.ok) {
            break;
        }
    }
    let (lf, strip, mut list, fwd, _) =
        best.ok_or_else(|| first_err.unwrap_or_else(|| "The file does not contain a patch or diff".into()))?;
    let input = &variants.iter().find(|v| v.0 == lf).expect("chosen variant").1;
    let input = input.as_slice();

    let text = String::from_utf8_lossy(input).into_owned();
    let commits = mail_commits(&text);
    let warnings: Vec<String> = fwd
        .text
        .lines()
        .filter_map(|l| l.strip_prefix("warning: "))
        .map(str::to_string)
        .collect();

    let mut check = PatchCheck {
        files: Vec::new(),
        clean: fwd.ok,
        applied: false,
        three_way: false,
        conflicts: 0,
        strip,
        lf,
        commits,
        warnings,
    };
    if !fwd.ok {
        let f = parse_verbose(&fwd.text);
        let rev_out = git_raw(dir, &apply_args(strip, ignore_ws, &["--check", "-v", "-R"]), &input)?;
        let rev = parse_verbose(&rev_out.text);
        let three_out = git_raw(dir, &apply_args(strip, ignore_ws, &["--check", "-v", "--3way"]), &input)?;
        let three = parse_verbose(&three_out.text);
        check.applied = rev_out.ok;
        check.three_way = three_out.ok;
        for file in &mut list {
            let (result, message) = match (f.get(&file.path), rev.get(&file.path), three.get(&file.path)) {
                (Some(Verdict::Ok) | None, _, _) => ("ok", None),
                (_, Some(Verdict::Ok), _) => ("applied", None),
                (Some(Verdict::Fail(m)), _, Some(Verdict::Ok)) => ("merge", Some(m.clone())),
                (Some(Verdict::Fail(m)), _, Some(Verdict::Conflict)) => ("conflict", Some(m.clone())),
                (Some(Verdict::Fail(m)), _, _) => ("fail", Some(m.clone())),
                (Some(Verdict::Conflict), _, _) => ("conflict", None),
            };
            file.result = result.into();
            file.message = message;
        }
        check.conflicts = list.iter().filter(|f| f.result == "conflict").count();
    }
    check.files = list;
    Ok(check)
}

/// mode: `apply` (working tree), `stage` (working tree + index), `3way`, `reverse`, `am`.
/// Returns true when the result left conflicts to resolve.
pub fn apply(path: &str, files: &[String], mode: &str, strip: u32, lf: bool, ignore_ws: bool) -> Result<bool, String> {
    let dir = Path::new(path);
    let input = load(files, lf)?;
    let args = match mode {
        "apply" => apply_args(strip, ignore_ws, &[]),
        "stage" => apply_args(strip, ignore_ws, &["--index"]),
        "3way" => apply_args(strip, ignore_ws, &["--3way"]),
        "reverse" => apply_args(strip, ignore_ws, &["-R"]),
        "am" => {
            let mut a = vec!["am".to_string(), "--3way".into(), format!("-p{strip}")];
            if ignore_ws {
                a.push("--ignore-whitespace".into());
            }
            let out = git_raw(dir, &a, &input)?;
            if out.ok {
                return Ok(false);
            }
            // Never leave the repository in the middle of an `am` session.
            let _ = git_cli::run(dir, ["am", "--abort"]);
            return Err(error_text(&out.text));
        }
        _ => return Err(format!("Unknown mode {mode}")),
    };
    let out = git_raw(dir, &args, &input)?;
    if out.ok {
        Ok(false)
    } else if mode == "3way" && out.text.contains("with conflicts.") && !out.text.contains("error:") {
        Ok(true)
    } else {
        Err(error_text(&out.text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_utf16_and_bom() {
        let mut le = vec![0xFF, 0xFE];
        le.extend("diff\n".encode_utf16().flat_map(|u| u.to_le_bytes()));
        assert_eq!(decode(&le).unwrap(), ("diff\n".to_string(), true));
        assert_eq!(decode(&[0xEF, 0xBB, 0xBF, b'x']).unwrap(), ("x".to_string(), false));
    }

    #[test]
    fn parses_verbose_output() {
        let out = "Checking patch a.txt...\nApplied patch to 'a.txt' cleanly.\nChecking patch b.txt...\nerror: while searching for:\nb1\nerror: patch failed: b.txt:1\nerror: b.txt: patch does not apply\nChecking patch old.txt => new.txt...\nChecking patch c.txt...\nApplied patch to 'c.txt' with conflicts.\n";
        let r = parse_verbose(out);
        assert_eq!(r["a.txt"], Verdict::Ok);
        assert_eq!(r["b.txt"], Verdict::Fail("patch failed: b.txt:1\nb.txt: patch does not apply".into()));
        assert_eq!(r["new.txt"], Verdict::Ok);
        assert_eq!(r["c.txt"], Verdict::Conflict);
    }

    #[test]
    fn parses_mail_headers() {
        let m = "From 1234567890123456789012345678901234567890 Mon Sep 17 00:00:00 2001\nFrom: A <a@a>\nDate: x\nSubject: [PATCH 1/2] Fix the\n thing\n\nbody\n---\ndiff --git a/x b/x\nFrom 1234567890123456789012345678901234567891 Mon Sep 17 00:00:00 2001\nFrom: B <b@b>\nSubject: [PATCH 2/2] Second\n\n";
        let c = mail_commits(m);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].subject, "Fix the thing");
        assert_eq!(c[0].author, "A <a@a>");
        assert_eq!(c[1].subject, "Second");
        assert!(mail_commits("diff --git a/x b/x\n").is_empty());
    }

    fn git(dir: &Path, args: &[&str]) -> String {
        git_cli::run(dir, args).unwrap_or_else(|e| panic!("git {args:?}: {e}"))
    }

    #[test]
    fn check_and_apply() {
        let base = std::env::temp_dir().join(format!("rgit-test-patch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let repo = base.join("r");
        std::fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "-b", "main"]);
        git(&repo, &["config", "user.email", "t@t"]);
        git(&repo, &["config", "user.name", "t"]);
        git(&repo, &["config", "core.autocrlf", "false"]);
        std::fs::write(repo.join("a.txt"), "a1\na2\na3\n").unwrap();
        std::fs::write(repo.join("b.txt"), "b1\nb2\nb3\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-m", "init"]);
        std::fs::write(repo.join("a.txt"), "a1\nA2\na3\n").unwrap();
        std::fs::write(repo.join("b.txt"), "b1\nB2\nb3\n").unwrap();
        std::fs::write(repo.join("n.txt"), "new\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-m", "change"]);
        let mail = base.join("0001-change.patch");
        std::fs::write(&mail, git(&repo, &["format-patch", "-1", "--stdout"])).unwrap();
        // Same change as a plain `diff -u` (no a/ b/ prefixes), saved as UTF-16 with CRLF like a
        // PowerShell redirect does, and as UTF-8 with CRLF like a Windows editor does.
        let plain = base.join("plain.diff");
        let d = "--- a.txt\r\n+++ a.txt\r\n@@ -1,3 +1,3 @@\r\n a1\r\n-a2\r\n+A2\r\n a3\r\n";
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(d.encode_utf16().flat_map(|u| u.to_le_bytes()));
        std::fs::write(&plain, bytes).unwrap();
        let crlf = base.join("crlf.diff");
        std::fs::write(&crlf, d.replace("a.txt", "a/a.txt").replacen("+++ a/a.txt", "+++ b/a.txt", 1)).unwrap();
        let cr = vec![crlf.to_string_lossy().to_string()];
        let rp = repo.to_string_lossy().to_string();
        let m = vec![mail.to_string_lossy().to_string()];
        let p = vec![plain.to_string_lossy().to_string()];

        // HEAD already contains the change.
        let c = check(&rp, &m, false, false).unwrap();
        assert!(!c.clean && c.applied);
        assert_eq!(c.commits.len(), 1);
        assert_eq!(c.commits[0].subject, "change");
        assert!(c.files.iter().all(|f| f.result == "applied"));

        git(&repo, &["reset", "--hard", "HEAD~1"]);
        let c = check(&rp, &m, false, false).unwrap();
        assert!(c.clean && c.strip == 1 && c.files.len() == 3);
        assert_eq!(c.files.iter().find(|f| f.path == "n.txt").unwrap().kind, "added");
        assert_eq!(c.files.iter().find(|f| f.path == "a.txt").unwrap().additions, Some(1));

        let c = check(&rp, &p, false, false).unwrap();
        assert!(c.clean && c.strip == 0 && !c.lf && c.commits.is_empty());
        let c = check(&rp, &cr, false, false).unwrap();
        assert!(c.clean && c.strip == 1 && c.lf);

        // A conflicting committed edit: plain apply fails, 3-way merge reports a conflict.
        std::fs::write(repo.join("b.txt"), "b1\nX2\nb3\n").unwrap();
        git(&repo, &["commit", "-am", "diverge"]);
        let c = check(&rp, &m, false, false).unwrap();
        assert!(!c.clean && !c.applied && c.three_way && c.conflicts == 1);
        let r = |p: &str| c.files.iter().find(|f| f.path == p).unwrap().result.clone();
        assert_eq!((r("a.txt"), r("b.txt"), r("n.txt")), ("ok".into(), "conflict".into(), "ok".into()));
        assert!(apply(&rp, &m, "am", 1, false, false).is_err());
        assert!(!repo.join(".git").join("rebase-apply").exists(), "am session aborted");
        assert!(apply(&rp, &m, "3way", 1, false, false).unwrap());
        git(&repo, &["reset", "--hard"]);
        std::fs::remove_file(repo.join("n.txt")).ok();

        git(&repo, &["reset", "--hard", "HEAD~1"]);
        assert!(!apply(&rp, &m, "am", 1, false, false).unwrap());
        assert_eq!(git(&repo, &["log", "-1", "--format=%s"]).trim(), "change");
        assert!(!apply(&rp, &p, "reverse", 0, false, false).unwrap());
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "a1\na2\na3\n");
        git(&repo, &["reset", "--hard", "HEAD~1"]);
        std::fs::write(repo.join("a.txt"), "a1\na2\na3\n\n").unwrap();
        let c = check(&rp, &p, true, false).unwrap();
        assert!(!c.clean && c.files[0].message.as_deref().unwrap_or("").contains("does not match index"));
        git(&repo, &["checkout", "--", "a.txt"]);
        assert!(check(&rp, &p, true, false).unwrap().clean);
        assert!(!apply(&rp, &p, "stage", 0, false, false).unwrap());
        assert!(git(&repo, &["diff", "--cached", "--name-only"]).contains("a.txt"));

        assert!(check(&rp, &[repo.join("a.txt").to_string_lossy().to_string()], false, false).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
}
