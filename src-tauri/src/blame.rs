use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;

use crate::git_cli::run;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlameCommit {
    pub id: String,
    pub author: String,
    pub email: String,
    pub time: i64,
    pub summary: String,
    /// Parent commit the blamed lines came from; `None` for a root commit or uncommitted lines.
    pub previous: Option<String>,
    /// File name in `previous`.
    pub previous_path: Option<String>,
    /// File name in this commit (first one git reported for it).
    pub path: String,
    pub uncommitted: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlameLine {
    /// Index into `BlameResult::commits`.
    pub commit: u32,
    /// Line number in the file the line came from, in that commit.
    pub orig_line: u32,
    /// Index into `BlameResult::paths`: the file the line came from (differs from the
    /// blamed file when code was moved or copied from another file).
    pub path: u32,
    pub text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlameResult {
    pub commits: Vec<BlameCommit>,
    pub paths: Vec<String>,
    pub lines: Vec<BlameLine>,
}

fn is_hash(s: &str) -> bool {
    (s.len() == 40 || s.len() == 64) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Blames `file` at `rev`, or the working tree file when `rev` is `None`.
/// `detect_moves` adds `-w -M -C -C` so lines that were only re-indented or moved (within the
/// file or from another file) keep the commit that originally wrote them.
pub fn blame(path: &str, file: &str, rev: Option<String>, detect_moves: bool) -> Result<BlameResult, String> {
    let mut args: Vec<String> = vec!["blame".into(), "--porcelain".into()];
    if detect_moves {
        args.extend(["-w", "-M", "-C", "-C"].map(String::from));
    }
    if let Some(r) = rev.filter(|r| !r.is_empty()) {
        if r.starts_with('-') {
            return Err("Invalid revision".into());
        }
        args.push(r);
    }
    args.push("--".into());
    args.push(file.to_string());
    let out = run(Path::new(path), &args)?;
    Ok(parse_porcelain(&out))
}

fn parse_porcelain(out: &str) -> BlameResult {
    let mut commits: Vec<BlameCommit> = Vec::new();
    let mut commit_idx: HashMap<String, u32> = HashMap::new();
    let mut paths: Vec<String> = Vec::new();
    let mut path_idx: HashMap<String, u32> = HashMap::new();
    let mut lines = Vec::new();
    let mut cur: Option<(u32, u32)> = None; // (commit index, orig line)
    let mut cur_path: u32 = 0;

    for raw in out.split('\n') {
        if let Some(text) = raw.strip_prefix('\t') {
            if let Some((c, orig)) = cur {
                lines.push(BlameLine {
                    commit: c,
                    orig_line: orig,
                    path: cur_path,
                    text: text.strip_suffix('\r').unwrap_or(text).to_string(),
                });
            }
            continue;
        }
        let (key, value) = raw.split_once(' ').unwrap_or((raw, ""));
        if is_hash(key) {
            let orig = value.split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0);
            let idx = *commit_idx.entry(key.to_string()).or_insert_with(|| {
                commits.push(BlameCommit {
                    id: key.to_string(),
                    author: String::new(),
                    email: String::new(),
                    time: 0,
                    summary: String::new(),
                    previous: None,
                    previous_path: None,
                    path: String::new(),
                    uncommitted: key.bytes().all(|b| b == b'0'),
                });
                (commits.len() - 1) as u32
            });
            cur = Some((idx, orig));
            continue;
        }
        let Some((ci, _)) = cur else { continue };
        let c = &mut commits[ci as usize];
        match key {
            "author" => c.author = value.to_string(),
            "author-mail" => c.email = value.trim_start_matches('<').trim_end_matches('>').to_string(),
            "author-time" => c.time = value.parse().unwrap_or(0),
            "summary" => c.summary = value.to_string(),
            "previous" => {
                if let Some((sha, p)) = value.split_once(' ') {
                    c.previous = Some(sha.to_string());
                    c.previous_path = Some(p.to_string());
                }
            }
            "filename" => {
                if c.path.is_empty() {
                    c.path = value.to_string();
                }
                cur_path = *path_idx.entry(value.to_string()).or_insert_with(|| {
                    paths.push(value.to_string());
                    (paths.len() - 1) as u32
                });
            }
            _ => {}
        }
    }
    BlameResult { commits, paths, lines }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_groups_moves_and_uncommitted() {
        let a = "a".repeat(40);
        let b = "b".repeat(40);
        let z = "0".repeat(40);
        let out = format!(
            "{a} 1 1 2\nauthor Ann\nauthor-mail <ann@x>\nauthor-time 100\nsummary first\nfilename src/a.ts\n\tline one\r\n\
             {a} 2 2\nfilename src/a.ts\n\tline two\n\
             {b} 7 3 1\nauthor Bob\nauthor-mail <bob@x>\nauthor-time 200\nsummary move\nprevious {a} src/old.ts\nfilename src/old.ts\n\tmoved\n\
             {z} 4 4 1\nauthor Not Committed Yet\nauthor-mail <not.committed.yet>\nauthor-time 300\nsummary Version of a.ts from a.ts\nfilename src/a.ts\n\tnew\n"
        );
        let r = parse_porcelain(&out);
        assert_eq!(r.lines.len(), 4);
        assert_eq!(r.commits.len(), 3);
        assert_eq!(r.lines[0].text, "line one");
        assert_eq!(r.lines[1].commit, 0);
        assert_eq!(r.lines[1].orig_line, 2);
        assert_eq!(r.paths[r.lines[2].path as usize], "src/old.ts");
        assert_eq!(r.lines[2].orig_line, 7);
        assert_eq!(r.commits[1].previous.as_deref(), Some(a.as_str()));
        assert_eq!(r.commits[0].email, "ann@x");
        assert!(r.commits[2].uncommitted);
        assert!(!r.commits[0].uncommitted);
    }
}
