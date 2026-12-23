<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="96" height="96" alt="RGit logo">

# RGit

**A fast, lightweight Git client for Windows and macOS.**
Stage single lines, read history as a graph, blame with moved-code detection, and work across worktrees, all in a small native app.

[![Latest release](https://img.shields.io/github/v/release/YoiFu/RGit?style=flat-square&color=4c8dff)](https://github.com/YoiFu/RGit/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/YoiFu/RGit/total?style=flat-square&color=4c8dff)](https://github.com/YoiFu/RGit/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/YoiFu/RGit/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/YoiFu/RGit/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20macOS-555?style=flat-square)

![Tauri 2](https://img.shields.io/badge/Tauri_2-24C8D8?style=flat-square&logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-000?style=flat-square&logo=rust&logoColor=white)
![Svelte 5](https://img.shields.io/badge/Svelte_5-FF3E00?style=flat-square&logo=svelte&logoColor=white)
![TypeScript](https://img.shields.io/badge/TypeScript-3178C6?style=flat-square&logo=typescript&logoColor=white)

[**Download**](#download) · [Features](#features) · [Screenshots](#screenshots) · [Shortcuts](#keyboard-shortcuts) · [Build from source](#build-from-source)

<br>

<img src="docs/screenshots/changes.png" alt="RGit: staged and unstaged changes with a split diff" width="900">

</div>

## Why RGit

- **Small and quick.** Built on Tauri, so the installer is a few megabytes and the app starts in a moment. Reads go through libgit2; network and write operations use your own `git`.
- **Precise staging.** Stage or unstage a whole file, one hunk, or just the lines you select, and commit exactly what is in the index.
- **No account needed.** RGit uses your system Git and its credential helper. There is no login and no telemetry.
- **Updates itself, politely.** A small dot tells you a new version is out. You decide when to install it, and the message you are writing is kept.

## Features

<table>
<tr>
<td width="50%" valign="top">

### Changes and commits
Unified or split diff, image diff and a "hide whitespace" switch. Staged and Unstaged lists in the Sourcetree style. Stage hunks or selected lines by clicking or dragging over line numbers. Expand the context around any hunk. Amend, undo the last commit, discard to the Recycle Bin or Trash, stash with untracked files, and add paths to `.gitignore`.

</td>
<td width="50%" valign="top">

### History
A list or a graph with colored lanes. Show or hide branches one by one, or show only the current one. Search by text, commit id, `author:`, `path:`, `since:`, `until:` or `ref:`. Commit details have a resizable file list and the same diff viewer.

</td>
</tr>
<tr>
<td valign="top">

### Blame
Author and commit for every line, in the working tree or at any commit. "Detect moved code" keeps the original author when code was only moved or re-indented. Step past a commit with "Blame before this commit".

</td>
<td valign="top">

### Branches, tags and remotes
Create (with a live preview of the name), rename, delete, check out and publish branches. Tags, remotes, fetch, pull and push. A conflict banner offers Abort and Continue, and conflict markers show in the diff.

</td>
</tr>
<tr>
<td valign="top">

### Worktrees
Worktrees appear under their main repository. Create one from a branch, a remote branch, a new branch or a commit. Lock, unlock, remove and prune them. Checking out a branch that is used elsewhere offers to open that worktree instead.

</td>
<td valign="top">

### Patches
Drop `.patch` or `.diff` files on the window to see, file by file, whether they apply, are already applied, need a 3-way merge or conflict. Apply them, revert them, or turn `git format-patch` mail into commits with `git am`.

</td>
</tr>
<tr>
<td valign="top">

### Look and feel
26 built-in themes with search and dark/light filters, a theme editor with JSON import and export, follow the OS light/dark mode, and a background image with adjustable panel opacity and blur. English and Vietnamese.

</td>
<td valign="top">

### Built to get you going
11 short guided tours that point at the real UI and never run git commands. Toolbar buttons open the repository in your editor, your terminal of choice (Windows Terminal, Git Bash, PowerShell, iTerm, Warp or a custom command) or the file explorer.

</td>
</tr>
</table>

## Screenshots

<table>
<tr>
<td width="50%"><img src="docs/screenshots/history.png" alt="History graph with commit details"><p align="center"><sub>History graph and commit details</sub></p></td>
<td width="50%"><img src="docs/screenshots/blame.png" alt="Blame with moved-code detection"><p align="center"><sub>Blame with moved-code detection</sub></p></td>
</tr>
<tr>
<td><img src="docs/screenshots/history-light.png" alt="History in the GitHub Light theme"><p align="center"><sub>GitHub Light theme</sub></p></td>
<td><img src="docs/screenshots/themes.png" alt="Theme picker"><p align="center"><sub>26 themes and a theme editor</sub></p></td>
</tr>
</table>

## Download

Get the latest version from the [**Releases page**](https://github.com/YoiFu/RGit/releases/latest).

| Platform | File | Notes |
|---|---|---|
| Windows 10/11 | `RGit_<version>_x64-setup.exe` | Recommended. Installs for the current user without admin rights. |
| Windows (IT) | `RGit_<version>_x64_en-US.msi` | For Group Policy or other managed deployment. |
| macOS 10.15+ | `RGit_<version>_<arch>.dmg` | Apple Silicon and Intel. |

RGit needs **Git** installed and on `PATH`. On Windows, the installer downloads WebView2 if it is missing.

> [!NOTE]
> The builds are not code-signed yet. Windows SmartScreen may warn on first run (click **More info**, then **Run anyway**). On macOS, right-click the app and choose **Open**.

Once installed, RGit checks for updates on start and every 6 hours. You can turn this off in Settings → Updates.

## Keyboard shortcuts

| Action | Windows | macOS |
|---|---|---|
| Command palette | <kbd>Ctrl</kbd> <kbd>K</kbd> | <kbd>⌘</kbd> <kbd>K</kbd> |
| Settings | <kbd>Ctrl</kbd> <kbd>,</kbd> | <kbd>⌘</kbd> <kbd>,</kbd> |
| Add repository | <kbd>Ctrl</kbd> <kbd>O</kbd> | <kbd>⌘</kbd> <kbd>O</kbd> |
| Switch repository | <kbd>Ctrl</kbd> <kbd>T</kbd> | <kbd>⌘</kbd> <kbd>T</kbd> |
| Branches / new branch | <kbd>Ctrl</kbd> <kbd>B</kbd> / <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>N</kbd> | <kbd>⌘</kbd> <kbd>B</kbd> / <kbd>⌘</kbd> <kbd>Shift</kbd> <kbd>N</kbd> |
| Push / pull | <kbd>Ctrl</kbd> <kbd>P</kbd> / <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd> | <kbd>⌘</kbd> <kbd>P</kbd> / <kbd>⌘</kbd> <kbd>Shift</kbd> <kbd>P</kbd> |
| Changes / History | <kbd>Ctrl</kbd> <kbd>1</kbd> / <kbd>Ctrl</kbd> <kbd>2</kbd> | <kbd>⌘</kbd> <kbd>1</kbd> / <kbd>⌘</kbd> <kbd>2</kbd> |
| Refresh | <kbd>F5</kbd> | <kbd>F5</kbd> |

## Build from source

You need Git, Node.js 20+ and Rust (the version is pinned in `rust-toolchain.toml`). On Windows, WebView2 ships with Windows 10/11.

```sh
npm install
npm run tauri dev     # run the app with hot reload
npm run check         # Svelte / TypeScript check
npm run tauri build   # build the installers
```

Installers are written to `src-tauri/target/release/bundle/` (`nsis/` and `msi/` on Windows, `dmg/` and `macos/` on macOS). macOS builds must be made on a Mac; add `--target universal-apple-darwin` for one build that covers Intel and Apple Silicon.

<details>
<summary><b>Releasing and update signing</b></summary>

<br>

1. Bump `version` in `src-tauri/tauri.conf.json`, `package.json` and `src-tauri/Cargo.toml`.
2. Push a tag `vX.Y.Z`. The release workflow (`.github/workflows/release.yml`) checks that the tag matches the version, builds Windows and macOS (universal), signs the update packages and creates a **draft** GitHub Release with `latest.json` (including `size`).
3. Review the draft on GitHub and click **Publish release**. Installed copies see the update only after it is published.

The updater reads `https://github.com/YoiFu/RGit/releases/latest/download/latest.json` (`plugins.updater.endpoints` in `src-tauri/tauri.conf.json`) and only installs packages signed with the key whose public half is in `plugins.updater.pubkey`.

- Create the key pair once with `npx tauri signer generate -w ~/.tauri/rgit.key` and put the contents of `rgit.key.pub` into `pubkey`. Keep `rgit.key` and its password out of the repository and back them up: without them, installed copies can never be updated again.
- Release builds add `--config src-tauri/tauri.release.conf.json`, which turns on `createUpdaterArtifacts`. They need `TAURI_SIGNING_PRIVATE_KEY` (the key, or a path to it) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. In CI these come from repository secrets. A plain `npm run tauri build` does not need the key.
- `latest.json` follows the Tauri updater format (`version`, `notes`, `pub_date`, `platforms.<os>-<arch>.{url, signature}`). RGit also reads two optional fields: `size` (installer size in bytes, keyed like `platforms`) and `minimumVersion`.

</details>

<details>
<summary><b>Where settings are stored</b></summary>

<br>

Settings are saved as `config.json` in `%APPDATA%\com.rgit.app` on Windows and `~/Library/Application Support/com.rgit.app` on macOS. The previous version is kept as `config.json.bak` and is used automatically if `config.json` cannot be read. A background image is copied into the `backgrounds` subfolder.

</details>

<details>
<summary><b>How it works</b></summary>

<br>

The UI is Svelte 5 and TypeScript, rendered by the system webview through Tauri 2. The Rust side reads repositories with libgit2 (`git2`) and runs the `git` command line for anything that writes or talks to a remote, so your hooks, config and credential helper behave exactly as they do in a terminal. The full requirements are in [REQUIREMENTS.md](REQUIREMENTS.md).

</details>
