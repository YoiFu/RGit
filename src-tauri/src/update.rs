//! Update flow: check `latest.json`, download + verify the installer into the cache folder,
//! then install it either right away ("Close and update") or when the app exits ("Later").
//! On Windows the plugin hands the verified installer to NSIS (a separate process) and exits,
//! so files are only replaced once RGit is no longer running.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Notify;

#[derive(Default)]
pub struct Updates(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    update: Option<Update>,
    /// Verified installer for `update`, saved in the cache folder.
    ready: Option<PathBuf>,
    cancel: Option<Arc<Notify>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    version: String,
    current_version: String,
    notes: Option<String>,
    date: Option<String>,
    size: Option<u64>,
    minimum_version: Option<String>,
    /// The installer is already downloaded and verified.
    ready: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    downloaded: u64,
    total: Option<u64>,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn cache_dir<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    Ok(app.path().app_cache_dir().map_err(err)?.join("updates"))
}

fn installer_path<R: Runtime>(app: &AppHandle<R>, version: &str) -> Result<PathBuf, String> {
    Ok(cache_dir(app)?.join(format!("RGit-{version}.update")))
}

/// Removes downloads of other versions (older releases, or one superseded by a newer release).
fn prune_cache<R: Runtime>(app: &AppHandle<R>, keep: Option<&PathBuf>) {
    let Ok(dir) = cache_dir(app) else { return };
    let Ok(entries) = std::fs::read_dir(&dir) else { return };
    for e in entries.flatten() {
        if Some(&e.path()) != keep {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// `size` in `latest.json` is keyed like `platforms` (e.g. `windows-x86_64`), so the size is
/// looked up under the platform key whose URL the updater chose.
fn size_for(raw: &serde_json::Value, url: &str) -> Option<u64> {
    let key = raw.get("platforms")?.as_object()?.iter().find_map(|(k, p)| {
        (p.get("url").and_then(|u| u.as_str()) == Some(url)).then_some(k.as_str())
    })?;
    let size = raw.get("size")?;
    size.get(key)
        .or_else(|| key.strip_suffix("-nsis").and_then(|k| size.get(k)))
        .and_then(|v| v.as_u64())
}

#[tauri::command]
pub async fn update_check(app: AppHandle, state: State<'_, Updates>) -> Result<Option<UpdateInfo>, String> {
    let update = app.updater().map_err(err)?.check().await.map_err(err)?;
    let mut inner = state.0.lock().unwrap();
    let Some(update) = update else {
        inner.update = None;
        inner.ready = None;
        prune_cache(&app, None);
        return Ok(None);
    };
    let file = installer_path(&app, &update.version)?;
    let ready = file.is_file();
    prune_cache(&app, ready.then_some(&file));
    let raw = &update.raw_json;
    let info = UpdateInfo {
        version: update.version.clone(),
        current_version: update.current_version.clone(),
        notes: update.body.clone().filter(|s| !s.trim().is_empty()),
        date: raw.get("pub_date").and_then(|v| v.as_str()).map(str::to_string),
        size: size_for(raw, update.download_url.as_str()),
        minimum_version: raw.get("minimumVersion").and_then(|v| v.as_str()).map(str::to_string),
        ready,
    };
    inner.ready = ready.then_some(file);
    inner.update = Some(update);
    Ok(Some(info))
}

/// Downloads and verifies the installer. Resolves once it is saved; fails with "cancelled"
/// when `update_cancel` is called.
#[tauri::command]
pub async fn update_download(
    app: AppHandle,
    state: State<'_, Updates>,
    on_progress: Channel<Progress>,
) -> Result<(), String> {
    let cancel = Arc::new(Notify::new());
    let update = {
        let mut inner = state.0.lock().unwrap();
        inner.cancel = Some(cancel.clone());
        inner.update.clone().ok_or("No update to download")?
    };
    let mut downloaded = 0u64;
    let result = tokio::select! {
        r = update.download(
            |chunk, total| {
                downloaded += chunk as u64;
                let _ = on_progress.send(Progress { downloaded, total });
            },
            || {},
        ) => r.map_err(err),
        _ = cancel.notified() => Err("cancelled".to_string()),
    };
    state.0.lock().unwrap().cancel = None;
    let bytes = result?;
    let file = installer_path(&app, &update.version)?;
    std::fs::create_dir_all(file.parent().unwrap()).map_err(err)?;
    let tmp = file.with_extension("part");
    std::fs::write(&tmp, &bytes).map_err(err)?;
    std::fs::rename(&tmp, &file).map_err(err)?;
    state.0.lock().unwrap().ready = Some(file);
    Ok(())
}

#[tauri::command]
pub fn update_cancel(state: State<'_, Updates>) {
    if let Some(c) = state.0.lock().unwrap().cancel.take() {
        c.notify_one();
    }
}

/// Installs the downloaded update. On Windows this starts the NSIS installer and exits RGit;
/// with `restart` the installer opens RGit again when it is done.
#[tauri::command]
pub fn update_install(app: AppHandle, state: State<'_, Updates>, restart: bool) -> Result<(), String> {
    install(&state, restart)?;
    if restart {
        // Only reached on macOS/Linux, where the bundle is replaced in place.
        app.restart();
    }
    Ok(())
}

fn install(state: &Updates, restart: bool) -> Result<(), String> {
    let (update, file) = {
        let inner = state.0.lock().unwrap();
        (inner.update.clone(), inner.ready.clone())
    };
    let (Some(update), Some(file)) = (update, file) else {
        return Err("The update has not been downloaded".into());
    };
    let bytes = std::fs::read(&file).map_err(err)?;
    // `install` verifies the signature again, so a tampered cache file is rejected.
    update.restart_after_install(restart).install(bytes).map_err(err)?;
    let _ = std::fs::remove_file(&file);
    Ok(())
}

/// Called when RGit exits: a downloaded update that was postponed ("Later") is installed now,
/// without reopening the app. Skipped in debug builds so `tauri dev` never runs an installer.
pub fn on_exit<R: Runtime>(app: &AppHandle<R>) {
    if cfg!(debug_assertions) {
        return;
    }
    if let Some(state) = app.try_state::<Updates>() {
        let _ = install(&state, false);
    }
}
