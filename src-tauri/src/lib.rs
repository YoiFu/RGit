mod blame;
mod forge;
mod git_cli;
mod ops;
mod patch;
mod repo;
mod rewrite;
mod system;
mod update;
mod watch;
mod worktree;

// Only registered in release builds (see `run`).
#[cfg(all(desktop, debug_assertions))]
use tauri_plugin_single_instance as _;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Progress {
    op: String,
    path: String,
    line: String,
}

fn progress(app: &AppHandle, op: &str, path: &str) -> impl FnMut(&str) + use<> {
    let app = app.clone();
    let (op, path) = (op.to_string(), path.to_string());
    move |line: &str| {
        let _ = app.emit(
            "git-progress",
            Progress { op: op.clone(), path: path.clone(), line: line.to_string() },
        );
    }
}

// ---------- config ----------

#[tauri::command]
async fn config_load(app: AppHandle) -> Result<serde_json::Value, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    let read = |name: &str| -> Result<Option<serde_json::Value>, String> {
        match std::fs::read_to_string(dir.join(name)) {
            Ok(s) => serde_json::from_str(&s).map(Some).map_err(|e| format!("{name}: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{name}: {e}")),
        }
    };
    // An unreadable config must surface as an error (never as "no config"), otherwise the
    // frontend would start from defaults and overwrite the user's repository list.
    match read("config.json") {
        Ok(Some(v)) => Ok(v),
        Ok(None) => Ok(read("config.json.bak").ok().flatten().unwrap_or(serde_json::Value::Null)),
        Err(e) => read("config.json.bak").ok().flatten().ok_or(e),
    }
}

#[tauri::command]
async fn config_save(app: AppHandle, value: serde_json::Value) -> Result<(), String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join("config.json");
    let tmp = dir.join("config.json.tmp");
    let data = serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, data).map_err(|e| e.to_string())?;
    if file.exists() {
        let _ = std::fs::copy(&file, dir.join("config.json.bak"));
    }
    std::fs::rename(&tmp, &file).map_err(|e| e.to_string())
}

// ---------- background image ----------

fn backgrounds_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(app.path().app_config_dir().map_err(|e| e.to_string())?.join("backgrounds"))
}

/// Copies the chosen image into the app's config folder so the background survives the
/// original file being moved or deleted. Returns the stored file name.
#[tauri::command]
async fn background_set(app: AppHandle, src: String) -> Result<String, String> {
    let dir = backgrounds_dir(&app)?;
    blocking(move || {
        let src = std::path::Path::new(&src);
        repo::image_mime(&src.to_string_lossy()).ok_or("Unsupported image format")?;
        let ext = src.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let size = std::fs::metadata(src).map_err(|e| e.to_string())?.len();
        if size > repo::MAX_IMAGE as u64 {
            return Err("Image is too large (max 15 MB)".into());
        }
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or_default();
        let name = format!("bg-{millis}.{ext}");
        std::fs::copy(src, dir.join(&name)).map_err(|e| e.to_string())?;
        Ok(name)
    })
    .await
}

#[tauri::command]
async fn background_load(app: AppHandle, name: String) -> Result<Option<String>, String> {
    let dir = backgrounds_dir(&app)?;
    blocking(move || {
        let file = dir.join(std::path::Path::new(&name).file_name().ok_or("Invalid name")?);
        let Some(mime) = repo::image_mime(&name) else { return Ok(None) };
        Ok(std::fs::read(file).ok().and_then(|b| repo::data_uri(mime, &b)))
    })
    .await
}

#[tauri::command]
async fn background_clear(app: AppHandle) -> Result<(), String> {
    let dir = backgrounds_dir(&app)?;
    let _ = std::fs::remove_dir_all(dir);
    Ok(())
}
// ---------- repository ----------

#[tauri::command]
async fn git_version() -> Result<String, String> {
    blocking(|| {
        let out = git_cli::git(None).arg("--version").output().map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    })
    .await
}

#[tauri::command]
async fn repo_open(path: String) -> Result<repo::RepoInfo, String> {
    blocking(move || repo::discover(&path)).await
}

#[tauri::command]
async fn repo_init(path: String) -> Result<repo::RepoInfo, String> {
    blocking(move || ops::init(&path)).await
}

#[tauri::command]
async fn repo_clone(app: AppHandle, url: String, path: String) -> Result<repo::RepoInfo, String> {
    let p = progress(&app, "clone", &path);
    blocking(move || ops::clone(&url, &path, p)).await
}

#[tauri::command]
async fn repo_status(path: String) -> Result<repo::RepoStatus, String> {
    blocking(move || repo::status(&path)).await
}

#[tauri::command]
async fn working_diff(
    path: String,
    file: String,
    old_path: Option<String>,
    ignore_ws: bool,
    staged: bool,
) -> Result<repo::FileDiff, String> {
    blocking(move || repo::working_diff(&path, &file, old_path, ignore_ws, staged)).await
}

#[tauri::command]
async fn commit_files(path: String, id: String) -> Result<Vec<repo::FileChange>, String> {
    blocking(move || repo::commit_files(&path, &id)).await
}

#[tauri::command]
async fn commit_file_diff(path: String, id: String, file: String, old_path: Option<String>, ignore_ws: bool) -> Result<repo::FileDiff, String> {
    blocking(move || repo::commit_file_diff(&path, &id, &file, old_path, ignore_ws)).await
}

#[tauri::command]
async fn file_lines(path: String, file: String, source: String) -> Result<Vec<String>, String> {
    blocking(move || repo::file_lines(&path, &file, &source)).await
}

#[tauri::command]
async fn log(path: String, query: ops::LogQuery) -> Result<Vec<ops::CommitInfo>, String> {
    blocking(move || ops::log(&path, query)).await
}

#[tauri::command]
async fn commit(path: String, message: String, amend: bool) -> Result<(), String> {
    blocking(move || ops::commit(&path, message, amend)).await
}

#[tauri::command]
async fn stage_lines(path: String, file: String, staged: bool, sel_del: Vec<u32>, sel_add: Vec<u32>) -> Result<(), String> {
    blocking(move || ops::stage_lines(&path, &file, staged, sel_del, sel_add)).await
}

#[tauri::command]
async fn unstage_paths(path: String, paths: Vec<String>) -> Result<(), String> {
    blocking(move || ops::unstage_paths(&path, paths)).await
}

#[tauri::command]
async fn discard_worktree(path: String, files: Vec<ops::FileRef>) -> Result<(), String> {
    blocking(move || ops::discard_worktree(&path, files)).await
}
#[tauri::command]
async fn discard(path: String, files: Vec<ops::FileRef>) -> Result<(), String> {
    blocking(move || ops::discard(&path, files)).await
}

#[tauri::command]
async fn head_message(path: String) -> Result<String, String> {
    blocking(move || repo::head_commit(&path).map(|(msg, _)| msg)).await
}

#[tauri::command]
async fn undo_commit(path: String) -> Result<String, String> {
    blocking(move || ops::undo_commit(&path)).await
}

#[tauri::command]
async fn reset(path: String, target: String, mode: String) -> Result<(), String> {
    blocking(move || ops::reset(&path, &target, &mode)).await
}

#[tauri::command]
async fn stage_paths(path: String, paths: Vec<String>) -> Result<(), String> {
    blocking(move || ops::stage_paths(&path, paths)).await
}

#[tauri::command]
async fn gitignore_add(path: String, pattern: String) -> Result<(), String> {
    blocking(move || ops::add_to_gitignore(&path, &pattern)).await
}

#[tauri::command]
async fn fetch(app: AppHandle, path: String) -> Result<(), String> {
    let p = progress(&app, "fetch", &path);
    blocking(move || ops::fetch(&path, p)).await
}

#[tauri::command]
async fn pull(app: AppHandle, path: String, mode: String, autostash: bool) -> Result<(), String> {
    let p = progress(&app, "pull", &path);
    blocking(move || ops::pull(&path, &mode, autostash, p)).await
}

#[tauri::command]
async fn forge_detect(path: String, overrides: std::collections::HashMap<String, String>) -> Result<Option<forge::ForgeRemote>, String> {
    blocking(move || forge::detect(&path, &overrides)).await
}

#[tauri::command]
async fn forge_connect(target: forge::ForgeTarget, token: String) -> Result<forge::Account, String> {
    forge::connect(target, token).await
}

#[tauri::command]
async fn forge_account(target: forge::ForgeTarget) -> Result<forge::Account, String> {
    forge::account(target).await
}

#[tauri::command]
async fn forge_disconnect(host: String) -> Result<(), String> {
    blocking(move || forge::token_delete(&host)).await
}

#[tauri::command]
async fn forge_has_token(host: String) -> Result<bool, String> {
    blocking(move || Ok(forge::token_get(&host).is_some())).await
}

#[tauri::command]
async fn forge_project(target: forge::ForgeTarget) -> Result<forge::ProjectInfo, String> {
    forge::project(target).await
}

#[tauri::command]
async fn forge_branches(target: forge::ForgeTarget, search: String) -> Result<Vec<String>, String> {
    forge::branches(target, search).await
}

#[tauri::command]
async fn forge_members(target: forge::ForgeTarget, page: u32) -> Result<forge::MembersPage, String> {
    forge::members(target, page).await
}

#[tauri::command]
async fn forge_open_mr(target: forge::ForgeTarget, branch: String) -> Result<Option<forge::MrInfo>, String> {
    forge::open_mr(target, branch).await
}

#[tauri::command]
async fn forge_create_mr(target: forge::ForgeTarget, request: forge::CreateMr) -> Result<forge::Created, String> {
    forge::create_mr(target, request).await
}

#[tauri::command]
async fn forge_check_reviewer(target: forge::ForgeTarget, query: String) -> Result<forge::ReviewerCheck, String> {
    forge::check_reviewer(target, query).await
}

#[tauri::command]
async fn target_info(path: String, remote: String, target: Option<String>) -> Result<ops::TargetInfo, String> {
    blocking(move || ops::target_info(&path, &remote, target)).await
}

#[tauri::command]
async fn push(app: AppHandle, path: String, force: Option<bool>) -> Result<(), String> {
    let p = progress(&app, "push", &path);
    blocking(move || ops::push(&path, force.unwrap_or(false), p)).await
}

#[tauri::command]
async fn rebase_onto(app: AppHandle, path: String, onto: String, from: Option<String>, autostash: bool) -> Result<(), String> {
    let p = progress(&app, "rebase", &path);
    blocking(move || ops::rebase_onto(&path, &onto, from, autostash, p)).await
}

#[tauri::command]
async fn mr_text(path: String, base: Option<String>) -> Result<Option<ops::MrText>, String> {
    blocking(move || ops::mr_text(&path, base)).await
}

#[tauri::command]
async fn predict_merge(path: String, branch: String) -> Result<rewrite::Prediction, String> {
    blocking(move || rewrite::predict_merge(&path, &branch)).await
}

#[tauri::command]
async fn predict_pick(path: String, commits: Vec<String>) -> Result<Vec<rewrite::Prediction>, String> {
    blocking(move || rewrite::predict_pick(&path, commits)).await
}

#[tauri::command]
async fn predict_revert(path: String, commit: String, mainline: Option<u32>) -> Result<rewrite::Prediction, String> {
    blocking(move || rewrite::predict_revert(&path, &commit, mainline)).await
}

#[tauri::command]
async fn in_head(path: String, commit: String) -> Result<bool, String> {
    blocking(move || rewrite::in_head(&path, &commit)).await
}

#[tauri::command]
async fn cherry_pick(path: String, commits: Vec<String>, commit: bool, record_origin: bool) -> Result<(), String> {
    blocking(move || rewrite::cherry_pick(&path, commits, commit, record_origin)).await
}

#[tauri::command]
async fn revert_commit(path: String, commit: String, mainline: Option<u32>, do_commit: bool) -> Result<(), String> {
    blocking(move || rewrite::revert(&path, &commit, mainline, do_commit)).await
}

#[tauri::command]
async fn merge_branch(path: String, branch: String, mode: String, message: String) -> Result<(), String> {
    blocking(move || rewrite::merge(&path, &branch, &mode, &message)).await
}

#[tauri::command]
async fn checkout_detached(path: String, commit: String) -> Result<(), String> {
    blocking(move || rewrite::checkout_detached(&path, &commit)).await
}

#[tauri::command]
async fn edit_commits(path: String, base: Option<String>, steps: Vec<rewrite::Step>, autostash: bool) -> Result<(), String> {
    blocking(move || rewrite::edit_commits(&path, base, steps, autostash)).await
}

#[tauri::command]
async fn guess_base(path: String, remote: String, exclude: Vec<String>) -> Result<Option<String>, String> {
    blocking(move || ops::guess_base(&path, &remote, exclude)).await
}

#[tauri::command]
async fn forge_watch(target: forge::ForgeTarget, since: Option<String>) -> Result<watch::WatchResult, String> {
    watch::watch(target, since).await
}

#[tauri::command]
async fn forge_retarget_mr(target: forge::ForgeTarget, number: u64, branch: String) -> Result<forge::MrInfo, String> {
    forge::retarget_mr(target, number, branch).await
}

#[tauri::command]
async fn branches(path: String) -> Result<Vec<repo::BranchInfo>, String> {
    blocking(move || repo::branches(&path)).await
}

#[tauri::command]
async fn checkout(path: String, name: String, remote: bool) -> Result<(), String> {
    blocking(move || ops::checkout(&path, &name, remote)).await
}

#[tauri::command]
async fn branch_create(path: String, name: String, start: Option<String>, checkout: bool) -> Result<(), String> {
    blocking(move || ops::create_branch(&path, &name, start, checkout)).await
}

#[tauri::command]
async fn branch_rename(path: String, old: String, new: String) -> Result<(), String> {
    blocking(move || ops::rename_branch(&path, &old, &new)).await
}

#[tauri::command]
async fn branch_delete(path: String, name: String, remote: bool, force: bool) -> Result<(), String> {
    blocking(move || ops::delete_branch(&path, &name, remote, force)).await
}

#[tauri::command]
async fn tags(path: String) -> Result<Vec<repo::TagInfo>, String> {
    blocking(move || repo::tags(&path)).await
}

#[tauri::command]
async fn tag_create(path: String, name: String, target: Option<String>) -> Result<(), String> {
    blocking(move || ops::create_tag(&path, &name, target)).await
}

#[tauri::command]
async fn tag_delete(path: String, name: String) -> Result<(), String> {
    blocking(move || ops::delete_tag(&path, &name)).await
}

#[tauri::command]
async fn tag_push(path: String, remote: String, name: String) -> Result<(), String> {
    blocking(move || ops::push_tag(&path, &remote, &name)).await
}

#[tauri::command]
async fn remotes(path: String) -> Result<Vec<repo::RemoteInfo>, String> {
    blocking(move || repo::remotes(&path)).await
}

#[tauri::command]
async fn remote_op(path: String, op: String, name: String, value: Option<String>) -> Result<(), String> {
    blocking(move || ops::remote_op(&path, &op, &name, value)).await
}

#[tauri::command]
async fn stash_list(path: String) -> Result<Vec<ops::StashInfo>, String> {
    blocking(move || ops::stash_list(&path)).await
}

#[tauri::command]
async fn stash_op(path: String, op: String, index: usize, message: Option<String>) -> Result<(), String> {
    blocking(move || ops::stash_op(&path, &op, index, message)).await
}

#[tauri::command]
async fn conflict_op(path: String, op: String) -> Result<(), String> {
    blocking(move || ops::conflict_op(&path, &op)).await
}

#[tauri::command]
async fn blame(path: String, file: String, rev: Option<String>, detect_moves: bool) -> Result<blame::BlameResult, String> {
    blocking(move || blame::blame(&path, &file, rev, detect_moves)).await
}

#[tauri::command]
async fn worktree_list(path: String, changes: bool) -> Result<Vec<worktree::WorktreeInfo>, String> {
    blocking(move || worktree::list(&path, changes)).await
}

#[tauri::command]
async fn worktree_add(path: String, dir: String, mode: String, target: String, new_branch: Option<String>) -> Result<repo::RepoInfo, String> {
    blocking(move || worktree::add(&path, &dir, &mode, &target, new_branch)).await
}

#[tauri::command]
async fn worktree_remove(path: String, dir: String, force: bool) -> Result<(), String> {
    blocking(move || worktree::remove(&path, &dir, force)).await
}

#[tauri::command]
async fn worktree_prune(path: String) -> Result<(), String> {
    blocking(move || worktree::prune(&path)).await
}

#[tauri::command]
async fn worktree_lock(path: String, dir: String, lock: bool, reason: Option<String>) -> Result<(), String> {
    blocking(move || worktree::lock(&path, &dir, lock, reason)).await
}

#[tauri::command]
async fn patch_check(path: String, files: Vec<String>, stage: bool, ignore_ws: bool) -> Result<patch::PatchCheck, String> {
    blocking(move || patch::check(&path, &files, stage, ignore_ws)).await
}

#[tauri::command]
async fn patch_apply(path: String, files: Vec<String>, mode: String, strip: u32, lf: bool, ignore_ws: bool) -> Result<bool, String> {
    blocking(move || patch::apply(&path, &files, &mode, strip, lf, ignore_ws)).await
}

#[tauri::command]
async fn read_text_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| e.to_string())
}

#[tauri::command]
async fn write_text_file(path: String, content: String) -> Result<(), String> {
    std::fs::write(path, content).map_err(|e| e.to_string())
}

#[tauri::command]
async fn open_editor(editor: String, target: String) -> Result<(), String> {
    system::open_editor(&editor, &target)
}

#[tauri::command]
async fn terminals() -> Vec<system::TerminalInfo> {
    system::terminals()
}

#[tauri::command]
async fn open_terminal(path: String, kind: String, command: String) -> Result<(), String> {
    system::open_terminal(&path, &kind, &command)
}

#[tauri::command]
async fn reveal(target: String) -> Result<(), String> {
    system::reveal(&target)
}

#[tauri::command]
async fn open_url(url: String) -> Result<(), String> {
    system::open_url(&url)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "macos")]
    system::fix_path_env();
    #[allow(unused_mut)]
    let mut builder = tauri::Builder::default();
    // Release builds only: a dev build shares the identifier and would otherwise just focus
    // the installed RGit and quit.
    #[cfg(all(desktop, not(debug_assertions)))]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }));
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(update::Updates::default())
        .invoke_handler(tauri::generate_handler![
            open_url,
            target_info,
            forge_detect,
            forge_connect,
            forge_account,
            forge_disconnect,
            forge_has_token,
            forge_project,
            forge_branches,
            forge_members,
            forge_open_mr,
            forge_create_mr,
            forge_retarget_mr,
            forge_watch,
            rebase_onto,
            guess_base,
            predict_merge,
            predict_pick,
            predict_revert,
            in_head,
            cherry_pick,
            revert_commit,
            merge_branch,
            checkout_detached,
            edit_commits,
            mr_text,
            forge_check_reviewer,
            config_load,
            config_save,
            background_set,
            background_load,
            background_clear,
            git_version,
            repo_open,
            repo_init,
            repo_clone,
            repo_status,
            working_diff,
            commit_files,
            commit_file_diff,
            file_lines,
            log,
            commit,
            stage_lines,
            unstage_paths,
            discard_worktree,
            discard,
            head_message,
            undo_commit,
            reset,
            stage_paths,
            gitignore_add,
            fetch,
            pull,
            push,
            branches,
            checkout,
            branch_create,
            branch_rename,
            branch_delete,
            tags,
            tag_create,
            tag_delete,
            tag_push,
            remotes,
            remote_op,
            stash_list,
            stash_op,
            conflict_op,
            blame,
            worktree_list,
            worktree_add,
            worktree_remove,
            worktree_prune,
            worktree_lock,
            patch_check,
            patch_apply,
            read_text_file,
            write_text_file,
            open_editor,
            terminals,
            open_terminal,
            reveal,
            update::update_check,
            update::update_download,
            update::update_cancel,
            update::update_install,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                update::on_exit(app);
            }
        });
}
