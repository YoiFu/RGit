use serde::Serialize;
use std::path::Path;
use std::process::Command;

fn spawn(mut cmd: Command) -> Result<(), String> {
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(windows)]
fn hidden(mut cmd: Command) -> Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000);
    cmd
}

pub fn open_editor(editor: &str, target: &str) -> Result<(), String> {
    let editor = if editor.trim().is_empty() { "code" } else { editor.trim() };
    #[cfg(windows)]
    {
        // Editors such as VS Code ship as .cmd shims, which only cmd.exe can resolve.
        let mut c = Command::new("cmd");
        c.args(["/C", editor, target]);
        spawn(hidden(c))
    }
    #[cfg(not(windows))]
    {
        let mut c = Command::new(editor);
        c.arg(target);
        spawn(c).or_else(|_| {
            let mut c = Command::new("open");
            c.args(["-a", editor, target]);
            spawn(c)
        })
    }
}

#[derive(Serialize)]
pub struct TerminalInfo {
    pub id: &'static str,
    pub name: &'static str,
}

#[cfg(windows)]
mod term {
    use std::env;
    use std::path::{Path, PathBuf};

    // App execution aliases (WindowsApps\wt.exe) are reparse points that fail `is_file()`.
    fn present(p: &Path) -> bool {
        p.symlink_metadata().is_ok()
    }

    pub fn find_in_path(exe: &str) -> Option<PathBuf> {
        env::split_paths(&env::var_os("PATH")?).map(|d| d.join(exe)).find(|p| present(p))
    }

    pub fn windows_terminal() -> Option<PathBuf> {
        find_in_path("wt.exe").or_else(|| {
            let p = PathBuf::from(env::var_os("LOCALAPPDATA")?).join(r"Microsoft\WindowsApps\wt.exe");
            present(&p).then_some(p)
        })
    }

    pub fn git_bash() -> Option<PathBuf> {
        let mut roots: Vec<PathBuf> = Vec::new();
        // git.exe lives in <root>\cmd, <root>\bin or <root>\mingw64\bin.
        if let Some(git) = find_in_path("git.exe") {
            roots.extend(git.ancestors().skip(2).take(3).map(Path::to_path_buf));
        }
        for var in ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(v) = env::var_os(var) {
                roots.push(PathBuf::from(v).join("Git"));
            }
        }
        if let Some(v) = env::var_os("LOCALAPPDATA") {
            roots.push(PathBuf::from(v).join(r"Programs\Git"));
        }
        roots.into_iter().map(|r| r.join("git-bash.exe")).find(|p| p.is_file())
    }
}

pub fn terminals() -> Vec<TerminalInfo> {
    let mut list = Vec::new();
    #[cfg(windows)]
    {
        if term::windows_terminal().is_some() {
            list.push(TerminalInfo { id: "wt", name: "Windows Terminal" });
        }
        if term::git_bash().is_some() {
            list.push(TerminalInfo { id: "gitbash", name: "Git Bash" });
        }
        if term::find_in_path("pwsh.exe").is_some() {
            list.push(TerminalInfo { id: "pwsh", name: "PowerShell 7" });
        }
        list.push(TerminalInfo { id: "powershell", name: "Windows PowerShell" });
        list.push(TerminalInfo { id: "cmd", name: "Command Prompt" });
    }
    #[cfg(not(windows))]
    {
        list.push(TerminalInfo { id: "terminal", name: "Terminal" });
        for (id, name) in [("iterm", "iTerm"), ("warp", "Warp")] {
            if mac_app(name).is_some() {
                list.push(TerminalInfo { id, name });
            }
        }
    }
    list
}

#[cfg(not(windows))]
fn mac_app(name: &str) -> Option<std::path::PathBuf> {
    let file = format!("{name}.app");
    let home = std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join("Applications"));
    [Some(std::path::PathBuf::from("/Applications")), home]
        .into_iter()
        .flatten()
        .map(|d| d.join(&file))
        .find(|p| p.exists())
}

/// Opens `dir` in a terminal. `kind` is an id from `terminals()`, "auto" (Windows Terminal,
/// falling back to PowerShell; Terminal on macOS) or "custom" (runs `command`).
pub fn open_terminal(dir: &str, kind: &str, command: &str) -> Result<(), String> {
    if !Path::new(dir).is_dir() {
        return Err(format!("Folder not found: {dir}"));
    }
    if kind == "custom" {
        return open_custom_terminal(dir, command);
    }
    #[cfg(windows)]
    {
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        use std::os::windows::process::CommandExt;
        let console = |exe: &str, args: &[&str]| {
            let mut c = Command::new(exe);
            c.args(args).current_dir(dir).creation_flags(CREATE_NEW_CONSOLE);
            spawn(c)
        };
        match kind {
            "wt" => {
                let wt = term::windows_terminal().ok_or("Windows Terminal is not installed")?;
                let mut c = Command::new(wt);
                c.args(["-d", dir]);
                spawn(c)
            }
            // Without --cd-to-home, git-bash.exe starts in its working directory.
            "gitbash" => {
                let bash = term::git_bash().ok_or("Git Bash was not found. Install Git for Windows.")?;
                let mut c = Command::new(bash);
                c.current_dir(dir);
                spawn(c)
            }
            "pwsh" => console("pwsh", &["-NoExit"]),
            "powershell" => console("powershell", &["-NoExit"]),
            "cmd" => console("cmd", &["/K"]),
            _ => match term::windows_terminal() {
                Some(_) => open_terminal(dir, "wt", command),
                None => console("powershell", &["-NoExit"]),
            },
        }
    }
    #[cfg(not(windows))]
    {
        let app = match kind {
            "iterm" => "iTerm",
            "warp" => "Warp",
            _ => "Terminal",
        };
        let mut c = Command::new("open");
        c.args(["-a", app, dir]);
        spawn(c)
    }
}

fn open_custom_terminal(dir: &str, command: &str) -> Result<(), String> {
    let command = command.trim();
    if command.is_empty() {
        return Err("No custom terminal command is set (Settings → General).".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let line = command.replace("{path}", &format!("\"{dir}\""));
        // `start` gives console programs their own window and resolves .cmd/.bat shims.
        let mut c = Command::new("cmd");
        c.raw_arg(format!("/C start \"\" {line}")).current_dir(dir);
        spawn(hidden(c))
    }
    #[cfg(not(windows))]
    {
        if command.contains("{path}") {
            let mut c = Command::new("/bin/sh");
            c.args(["-c", &command.replace("{path}", "\"$1\""), "sh", dir]).current_dir(dir);
            spawn(c)
        } else {
            let mut c = Command::new("open");
            c.args(["-a", command, dir]);
            spawn(c)
        }
    }
}

/// Opens an http(s) link in the default browser (e.g. a ticket linked in a commit message).
pub fn open_url(url: &str) -> Result<(), String> {
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) || url.chars().any(char::is_whitespace) {
        return Err("Only http(s) links can be opened".into());
    }
    #[cfg(windows)]
    let c = {
        let mut c = Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    };
    #[cfg(not(windows))]
    let c = {
        let mut c = Command::new("open");
        c.arg(url);
        c
    };
    spawn(c)
}

pub fn reveal(target: &str) -> Result<(), String> {
    let p = Path::new(target);
    #[cfg(windows)]
    {
        let mut c = Command::new("explorer");
        if p.is_file() {
            c.arg(format!("/select,{}", target.replace('/', "\\")));
        } else {
            c.arg(target.replace('/', "\\"));
        }
        spawn(c)
    }
    #[cfg(not(windows))]
    {
        let mut c = Command::new("open");
        if p.is_file() {
            c.args(["-R", target]);
        } else {
            c.arg(target);
        }
        spawn(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_builtin_terminals() {
        let ids: Vec<_> = terminals().iter().map(|t| t.id).collect();
        println!("{ids:?}");
        #[cfg(windows)]
        assert!(ids.contains(&"powershell") && ids.contains(&"cmd"));
        #[cfg(not(windows))]
        assert!(ids.contains(&"terminal"));
    }

    #[test]
    fn rejects_missing_folder() {
        assert!(open_terminal("/definitely/not/here", "auto", "").is_err());
    }

    #[test]
    fn custom_needs_command() {
        let dir = std::env::temp_dir();
        assert!(open_terminal(dir.to_str().unwrap(), "custom", "  ").is_err());
    }
}

/// Apps launched from Finder/Dock get a minimal PATH (`/usr/bin:/bin:...`), so `git` would
/// resolve to Apple's `/usr/bin/git` instead of the one the user runs in Terminal (e.g.
/// Homebrew). Their `git-credential-osxkeychain` helpers are different binaries, and Keychain
/// prompts for the login password when one reads an item the other created. Take PATH from the
/// user's login shell so RGit runs the same git as the terminal.
#[cfg(target_os = "macos")]
pub fn fix_path_env() {
    use std::env;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    const MARK: &str = "__RGIT_PATH__";
    let shell = env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let from_shell = (|| {
        let mut child = Command::new(&shell)
            .args(["-l", "-c", &format!("printf '{MARK}%s{MARK}' \"$PATH\"")])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let start = Instant::now();
        loop {
            match child.try_wait().ok()? {
                Some(_) => break,
                None if start.elapsed() > Duration::from_secs(3) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        }
        let out = child.wait_with_output().ok()?;
        let s = String::from_utf8_lossy(&out.stdout).into_owned();
        let p = s.split(MARK).nth(1)?.trim().to_string();
        (!p.is_empty()).then_some(p)
    })();

    let current = env::var("PATH").unwrap_or_default();
    let mut dirs: Vec<String> = from_shell
        .as_deref()
        .unwrap_or("")
        .split(':')
        .filter(|d| !d.is_empty())
        .map(str::to_string)
        .collect();
    if from_shell.is_none() {
        // Fallback: common install locations ahead of the system defaults.
        for d in ["/opt/homebrew/bin", "/usr/local/bin"] {
            if std::path::Path::new(d).is_dir() {
                dirs.push(d.into());
            }
        }
    }
    for d in current.split(':').filter(|d| !d.is_empty()) {
        dirs.push(d.into());
    }
    let mut seen = std::collections::HashSet::new();
    dirs.retain(|d| seen.insert(d.clone()));
    env::set_var("PATH", dirs.join(":"));
}
