use std::ffi::OsStr;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

/// Builds a `git` command that never prompts on a terminal and never flashes a console window.
pub fn git(dir: Option<&Path>) -> Command {
    let mut cmd = Command::new("git");
    if let Some(d) = dir {
        cmd.current_dir(d);
    }
    cmd.env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_LITERAL_PATHSPECS", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn spawn_err(e: std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::NotFound {
        "Git was not found. Install Git and make sure it is on PATH.".into()
    } else {
        format!("Failed to run git: {e}")
    }
}

/// Drops progress noise (percent counters) so the error shown to the user is the real cause.
fn clean_error(stderr: &str, stdout: &str) -> String {
    let src = if stderr.trim().is_empty() { stdout } else { stderr };
    let lines: Vec<&str> = src
        .split(['\r', '\n'])
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty())
        .filter(|l| !(l.contains('%') && (l.contains("objects") || l.contains("deltas"))))
        .collect();
    if lines.is_empty() {
        "git command failed".into()
    } else {
        lines.join("\n")
    }
}

pub fn run<I, S>(dir: &Path, args: I) -> Result<String, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    finish(git(Some(dir)).args(args))
}

/// Like `run`, but without literal pathspecs. Needed by commands such as `stash -u` that
/// internally pass magic pathspecs (`:/`) to child git processes.
pub fn run_magic<I, S>(dir: &Path, args: I) -> Result<String, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    finish(git(Some(dir)).env("GIT_LITERAL_PATHSPECS", "0").args(args))
}

/// Like `run`, with extra environment variables (e.g. GIT_SEQUENCE_EDITOR).
pub fn run_env<I, S>(dir: &Path, envs: &[(&str, &str)], args: I) -> Result<String, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut cmd = git(Some(dir));
    for (k, v) in envs {
        cmd.env(k, v);
    }
    finish(cmd.args(args))
}

/// Runs git and returns (exit code, stdout, stderr) without treating a non-zero exit as an error.
/// For commands whose exit code carries meaning (merge-tree: 1 = conflicts).
pub fn run_code<I, S>(dir: &Path, args: I) -> Result<(i32, String, String), String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let out = git(Some(dir)).args(args).output().map_err(spawn_err)?;
    Ok((
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    ))
}

fn finish(cmd: &mut Command) -> Result<String, String> {
    let out = cmd.output().map_err(spawn_err)?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() {
        Ok(stdout)
    } else {
        Err(clean_error(&String::from_utf8_lossy(&out.stderr), &stdout))
    }
}

pub fn run_input<I, S>(dir: &Path, args: I, input: Vec<u8>) -> Result<String, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut child = git(Some(dir))
        .args(args)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(spawn_err)?;
    let mut stdin = child.stdin.take().expect("stdin piped");
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&input);
    });
    let out = child.wait_with_output().map_err(spawn_err)?;
    let _ = writer.join();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() {
        Ok(stdout)
    } else {
        Err(clean_error(&String::from_utf8_lossy(&out.stderr), &stdout))
    }
}

/// Runs git and reports every progress line (split on CR or LF) written to stderr.
pub fn run_streaming(
    dir: Option<&Path>,
    args: &[String],
    mut on_line: impl FnMut(&str),
) -> Result<String, String> {
    let mut child = git(dir).args(args).spawn().map_err(spawn_err)?;
    let mut stdout = child.stdout.take().expect("stdout piped");
    let out_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        buf
    });
    let mut stderr = child.stderr.take().expect("stderr piped");
    let mut buf = [0u8; 4096];
    let mut line = Vec::new();
    let mut all_err = Vec::new();
    loop {
        let n = match stderr.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => break,
        };
        for &b in &buf[..n] {
            all_err.push(b);
            if b == b'\r' || b == b'\n' {
                if !line.is_empty() {
                    on_line(&String::from_utf8_lossy(&line));
                    line.clear();
                }
            } else {
                line.push(b);
            }
        }
    }
    if !line.is_empty() {
        on_line(&String::from_utf8_lossy(&line));
    }
    let status = child.wait().map_err(spawn_err)?;
    let out = String::from_utf8_lossy(&out_thread.join().unwrap_or_default()).into_owned();
    if status.success() {
        Ok(out)
    } else {
        Err(clean_error(&String::from_utf8_lossy(&all_err), &out))
    }
}

pub fn nul_join(paths: &[String]) -> Vec<u8> {
    let mut v = Vec::new();
    for p in paths {
        v.extend_from_slice(p.as_bytes());
        v.push(0);
    }
    v
}
