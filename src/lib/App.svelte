<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { app } from '$lib/state.svelte';
  import { history } from '$lib/history.svelte';
  import { t } from '$lib/i18n';
  import { api } from '$lib/api';
  import { applyTheme, findTheme } from '$lib/themes';
  import Toolbar from '$lib/components/Toolbar.svelte';
  import TitleBar from '$lib/components/TitleBar.svelte';
  import ChangesList from '$lib/components/ChangesList.svelte';
  import ChangesMain from '$lib/components/ChangesMain.svelte';
  import HistorySidebar from '$lib/components/HistorySidebar.svelte';
  import HistoryMain from '$lib/components/HistoryMain.svelte';
  import ConflictBanner from '$lib/components/ConflictBanner.svelte';
  import PushRejectedBanner from '$lib/components/PushRejectedBanner.svelte';
  import SyncDialog from '$lib/components/SyncDialog.svelte';
  import MergeRequestDialog from '$lib/components/MergeRequestDialog.svelte';
  import RebaseOntoDialog from '$lib/components/RebaseOntoDialog.svelte';
  import PickDialog from '$lib/components/PickDialog.svelte';
  import MergeDialog from '$lib/components/MergeDialog.svelte';
  import EditCommitsDialog from '$lib/components/EditCommitsDialog.svelte';
  import { forge } from '$lib/forge.svelte';
  import { mrWatch } from '$lib/mrwatch.svelte';
  import ContextMenu from '$lib/components/ContextMenu.svelte';
  import Toasts from '$lib/components/Toasts.svelte';
  import Prompts from '$lib/components/Prompts.svelte';
  import AddRepoDialog from '$lib/components/AddRepoDialog.svelte';
  import CreateBranchDialog from '$lib/components/CreateBranchDialog.svelte';
  import SettingsDialog from '$lib/components/SettingsDialog.svelte';
  import StashDialog from '$lib/components/StashDialog.svelte';
  import CommandPalette from '$lib/components/CommandPalette.svelte';
  import BlameView from './components/BlameView.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import NewWorktreeDialog from '$lib/components/NewWorktreeDialog.svelte';
  import WorktreesDialog from '$lib/components/WorktreesDialog.svelte';
  import RemoveWorktreeDialog from '$lib/components/RemoveWorktreeDialog.svelte';
  import PruneWorktreesDialog from '$lib/components/PruneWorktreesDialog.svelte';
  import BranchInWorktreeDialog from '$lib/components/BranchInWorktreeDialog.svelte';
  import ApplyPatchDialog from '$lib/components/ApplyPatchDialog.svelte';
  import WelcomeDialog from '$lib/components/WelcomeDialog.svelte';
  import TourOverlay from '$lib/components/TourOverlay.svelte';
  import { tour } from '$lib/tour.svelte';
  import { updater } from '$lib/update.svelte';
  import UpdateDialog from '$lib/components/UpdateDialog.svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { getCurrentWebview } from '@tauri-apps/api/webview';

  const media = window.matchMedia('(prefers-color-scheme: dark)');
  let systemDark = $state(media.matches);

  let theme = $derived(
    findTheme(
      app.config.followSystem ? (systemDark ? app.config.darkTheme : app.config.lightTheme) : app.config.theme,
      app.config.customThemes,
    ),
  );

  $effect(() => {
    applyTheme(theme, app.bgUrl ? app.config.panelOpacity : null);
    app.activeTheme = theme;
  });

  // Native window parts (macOS title bar, menus, scrollbars) follow the theme's light/dark mode.
  // With "follow system" the window keeps following the OS: forcing a mode would also change what
  // prefers-color-scheme reports, and the app could no longer see the system switch.
  $effect(() => {
    getCurrentWindow()
      .setTheme(app.config.followSystem ? null : theme.dark ? 'dark' : 'light')
      .catch(() => {});
  });

  $effect(() => {
    const snapshot = JSON.stringify(app.config);
    if (!app.ready || app.configLocked) return;
    const id = setTimeout(() => api.configSave(JSON.parse(snapshot)).catch((e) => app.error(e)), 400);
    return () => clearTimeout(id);
  });

  // Merge request state: the server is asked again when the repository, branch or remote changes
  // and after each fetch; the local comparison with the target branch also follows HEAD.
  $effect(() => {
    void app.path;
    void app.status?.branch;
    void (app.path ? app.lastFetched[app.path] : 0);
    void JSON.stringify(app.config.forgeHosts);
    untrack(() => forge.refresh(true));
  });
  $effect(() => {
    void app.status?.headId;
    void app.status?.upstream;
    void app.status?.ahead;
    untrack(() => forge.refresh(false));
  });

  let mainName = $derived(app.repo?.mainPath?.split(/[\\/]/).pop() ?? null);
  let showWtBar = $derived(!!app.repo?.mainPath && !app.config.worktreeBarHidden.includes(app.repo.path));

  let windowTitle = $derived(
    !app.repo ? 'RGit' : mainName ? `RGit — ${app.repo.name} (${t('wt.of', { main: mainName })})` : `RGit — ${app.repo.name}`,
  );
  $effect(() => {
    const title = windowTitle;
    document.title = title;
    getCurrentWindow()
      .setTitle(title)
      .catch(() => {});
  });

  /** Windows draws its own themed title bar (native decorations are off in tauri.windows.conf.json). */
  const customTitleBar = navigator.userAgent.includes('Windows');

  $effect(() => {
    void app.historyVersion;
    void app.path;
    void app.historyFilter;
    void app.config.historyMode;
    void [...history.hidden];
    if (app.tab !== 'history') return;
    untrack(() => history.reload());
  });

  /** Files being dragged over the window. */
  let dragging = $state<string[] | null>(null);

  onMount(() => {
    app.init().then(() => {
      updater.init();
      mrWatch.start();
    });

    const unDrop = getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload;
      if (p.type === 'enter') dragging = p.paths.length ? p.paths : null;
      else if (p.type === 'leave') dragging = null;
      else if (p.type === 'drop') {
        dragging = null;
        if (!p.paths.length) return;
        if (!app.repo) app.toast(t('patch.dropNoRepo'));
        else if (!app.dialog || app.dialog === 'applyPatch') {
          // Remount so the dialog re-checks the new files.
          app.dialog = null;
          queueMicrotask(() => app.openApplyPatch(p.paths));
        }
      }
    });
    const onScheme = (e: MediaQueryListEvent) => (systemDark = e.matches);
    media.addEventListener('change', onScheme);

    const onFocus = () => app.refreshStatus().catch(() => {});
    window.addEventListener('focus', onFocus);

    const poll = setInterval(() => {
      if (document.visibilityState === 'visible' && document.hasFocus() && !app.busy) app.refreshStatus().catch(() => {});
    }, 3000);

    const autoFetch = setInterval(() => {
      const path = app.path;
      const minutes = app.config.autoFetchMinutes;
      if (!path || !minutes || app.busy || !app.status?.hasRemote) return;
      if (Date.now() - (app.lastFetched[path] ?? 0) > minutes * 60_000) app.fetch(true);
    }, 30_000);

    return () => {
      mrWatch.stop();
      media.removeEventListener('change', onScheme);
      window.removeEventListener('focus', onFocus);
      clearInterval(poll);
      clearInterval(autoFetch);
      unDrop.then((un) => un());
    };
  });

  function onkeydown(e: KeyboardEvent) {
    const mod = e.ctrlKey || e.metaKey;
    const key = e.key.toLowerCase();
    if (e.key === 'F5') {
      e.preventDefault();
      app.refreshAll();
      return;
    }
    if (!mod) return;
    const handled = () => e.preventDefault();
    if (key === 'k') (handled(), (app.paletteOpen = !app.paletteOpen));
    else if (key === ',') (handled(), app.openSettings());
    else if (key === 'o' && !e.shiftKey) (handled(), (app.dialog = 'addRepo'));
    else if (key === 't' && !e.shiftKey) (handled(), (app.popover = app.popover === 'repo' ? null : 'repo'));
    else if (!app.repo) return;
    else if (key === '1') (handled(), (app.tab = 'changes'));
    else if (key === '2') (handled(), (app.tab = 'history'));
    else if (key === 'b' && !e.shiftKey) (handled(), (app.popover = app.popover === 'branch' ? null : 'branch'));
    else if (key === 'n' && e.shiftKey) (handled(), app.openCreateBranch());
    else if (key === 'p' && e.shiftKey) (handled(), app.pull());
    else if (key === 's' && e.shiftKey) (handled(), app.sync(true));
    else if (key === 'm' && !e.shiftKey) (handled(), forge.activate());
    else if (key === 'm' && e.shiftKey) (handled(), app.openMerge());
    else if (key === 'p') (handled(), app.push());
    else if (key === 'a' && e.shiftKey) (handled(), app.openInEditor());
    else if (key === 'f' && e.shiftKey) (handled(), app.reveal());
    else if (key === '`') (handled(), app.openTerminal());
    else if (key === 'f' && app.tab === 'history') (handled(), document.getElementById('history-search')?.focus());
  }

  function startResize(e: PointerEvent) {
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    const move = (ev: PointerEvent) => (app.config.sidebarWidth = Math.min(560, Math.max(240, ev.clientX)));
    const up = () => {
      el.removeEventListener('pointermove', move);
      el.removeEventListener('pointerup', up);
    };
    el.addEventListener('pointermove', move);
    el.addEventListener('pointerup', up);
  }

  const isMac = navigator.platform.toLowerCase().includes('mac');
</script>

<svelte:window {onkeydown} oncontextmenu={(e) => e.preventDefault()} />

{#if app.bgUrl}
  <div class="backdrop" style:background-image="url({app.bgUrl})" style:filter={app.config.bgBlur ? `blur(${app.config.bgBlur}px)` : null}></div>
{/if}

<div class="app">
  {#if customTitleBar}<TitleBar title={windowTitle} />{/if}
  <Toolbar />
  {#if app.ready && !app.gitVersion}
    <div class="git-missing"><Icon name="alert" />{t('err.gitMissing')}</div>
  {/if}

  {#if app.repo && showWtBar}
    <div class="wt-bar" data-tour="wt-bar">
      <Icon name="worktree" size={14} class="wtc" />
      <span class="ellipsis">{t('wt.barPrefix')} <b>{mainName}</b> · <span class="mono muted">{app.repo.path}</span></span>
      <span class="grow"></span>
      <button class="btn sm" onclick={() => app.openWorktree(app.repo!.mainPath!)}>{t('wt.switchMain')}</button>
      <button
        class="icon-btn"
        title={t('wt.dismiss')}
        aria-label={t('wt.dismiss')}
        onclick={() => (app.config.worktreeBarHidden = [...app.config.worktreeBarHidden, app.repo!.path])}><Icon name="x" size={14} /></button>
    </div>
  {/if}

  {#if app.repo}
    <ConflictBanner />
    <PushRejectedBanner />
    <div class="body">
      <aside style:width="{app.config.sidebarWidth}px" data-tour="sidebar">
        <div class="tabs">
          <button class:on={app.tab === 'changes'} onclick={() => (app.tab = 'changes')}>
            {t('tab.changes')}
            {#if app.files.length}<span class="pill">{app.files.length}</span>{/if}
          </button>
          <button class:on={app.tab === 'history'} data-tour="history-tab" onclick={() => (app.tab = 'history')}>{t('tab.history')}</button>
        </div>
        {#if app.tab === 'changes'}<ChangesList />{:else}<HistorySidebar />{/if}
      </aside>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="resizer" onpointerdown={startResize}></div>
      <main data-tour="main">
        {#if app.tab === 'changes'}<ChangesMain />{:else}<HistoryMain />{/if}
      </main>
    </div>
  {:else if app.ready}
    <div class="welcome">
      <img class="logo" src="/favicon.svg" alt="" width="96" height="96" />
      <h1>{t('welcome.title')}</h1>
      <p class="muted">{t('welcome.subtitle')}</p>
      <div class="row">
        <button class="btn primary" onclick={() => (app.dialog = 'addRepo')}><Icon name="plus" size={14} />{t('add.title')}</button>
        <button class="btn" onclick={() => app.openSettings('appearance')}><Icon name="palette" size={14} />{t('settings.appearance')}</button>
      </div>
      <div class="keys muted">
        <span><kbd>Ctrl K</kbd> {t('palette.placeholder')}</span>
        <span><kbd>Ctrl O</kbd> {t('cmd.addRepo')}</span>
        <span><kbd>Ctrl ,</kbd> {t('cmd.settings')}</span>
      </div>
      {#if isMac}<span></span>{/if}
    </div>
  {/if}
</div>

{#if app.dialog === 'addRepo'}<AddRepoDialog />{/if}
{#if app.dialog === 'createBranch'}<CreateBranchDialog />{/if}
{#if app.dialog === 'settings'}<SettingsDialog />{/if}
{#if app.dialog === 'stashes'}<StashDialog />{/if}
{#if app.dialog === 'newWorktree'}<NewWorktreeDialog />{/if}
{#if app.dialog === 'worktrees'}<WorktreesDialog />{/if}
{#if app.dialog === 'removeWorktree'}<RemoveWorktreeDialog />{/if}
{#if app.dialog === 'pruneWorktrees'}<PruneWorktreesDialog />{/if}
{#if app.dialog === 'branchInWorktree'}<BranchInWorktreeDialog />{/if}
{#if app.dialog === 'applyPatch'}<ApplyPatchDialog />{/if}
{#if app.dialog === 'sync'}<SyncDialog />{/if}
{#if app.dialog === 'mergeRequest'}<MergeRequestDialog />{/if}
{#if app.dialog === 'rebaseOnto'}<RebaseOntoDialog />{/if}
{#if app.dialog === 'pick'}<PickDialog />{/if}
{#if app.dialog === 'merge'}<MergeDialog />{/if}
{#if app.dialog === 'editCommits'}<EditCommitsDialog />{/if}
{#if dragging && (!app.dialog || app.dialog === 'applyPatch')}
  <div class="drop">
    <div class="drop-box">
      <Icon name="patch" size={36} />
      {#if app.repo}
        <b>{t('patch.dropTitle')}</b>
        <span class="muted">{t('patch.dropHint', { repo: app.repo.name, branch: app.status?.branch ?? 'HEAD' })}</span>
        <small class="muted">{dragging.map((p) => p.split(/[\\/]/).pop()).join(', ')}</small>
      {:else}
        <b>{t('patch.dropNoRepo')}</b>
      {/if}
    </div>
  </div>
{/if}
{#if app.paletteOpen}<CommandPalette />{/if}
{#if app.blame && app.repo}{#key app.blame}<BlameView />{/key}{/if}
{#if app.ready && !app.configLocked && !app.config.welcomeDone && !tour.active}<WelcomeDialog />{/if}
{#if tour.active}<TourOverlay />{/if}
{#if updater.promptOpen}<UpdateDialog />{/if}
<Prompts />
<ContextMenu />
<Toasts />

<style>
  .backdrop {
    position: fixed;
    inset: -40px;
    background-size: cover;
    background-position: center;
    pointer-events: none;
  }
  .app {
    position: relative;
    height: 100vh;
    display: flex;
    flex-direction: column;
  }
  .body {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  aside {
    flex: none;
    display: flex;
    flex-direction: column;
    background: var(--surface);
    min-height: 0;
  }
  .resizer {
    width: 4px;
    margin-left: -2px;
    margin-right: -2px;
    cursor: col-resize;
    z-index: 5;
    border-left: 1px solid var(--border);
    flex: none;
  }
  .resizer:hover {
    background: var(--accent);
  }
  main {
    flex: 1;
    background: var(--bg);
    display: flex;
    min-width: 0;
    min-height: 0;
  }
  .tabs {
    display: flex;
    border-bottom: 1px solid var(--border);
    flex: none;
  }
  .tabs button {
    flex: 1;
    height: 38px;
    border: none;
    background: transparent;
    color: var(--muted);
    font-weight: 600;
    border-bottom: 2px solid transparent;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
  }
  .tabs button.on {
    color: var(--text);
    border-bottom-color: var(--accent);
  }
  .pill {
    font-size: 11px;
    min-width: 18px;
    padding: 0 6px;
    border-radius: 9px;
    background: var(--surface2);
    color: var(--text);
  }
  .welcome {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
  }
  .logo {
    width: 96px;
    height: 96px;
    filter: drop-shadow(0 10px 28px color-mix(in srgb, var(--accent) 35%, transparent));
  }
  h1 {
    margin: 8px 0 0;
    font-size: 22px;
  }
  p {
    margin: 0 0 8px;
  }
  .keys {
    margin-top: 24px;
    display: flex;
    gap: 18px;
    font-size: 12px;
  }
  .wt-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    font-size: 12px;
    background: color-mix(in srgb, var(--wt) 10%, var(--surface));
    border-bottom: 1px solid color-mix(in srgb, var(--wt) 35%, var(--border));
    flex: none;
  }
  .wt-bar .mono {
    font-family: var(--mono);
  }
  .drop {
    position: fixed;
    inset: 0;
    z-index: 200;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
    background: color-mix(in srgb, var(--bg) 55%, transparent);
    pointer-events: none;
  }
  .drop-box {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    border: 2px dashed var(--accent);
    border-radius: 14px;
    background: color-mix(in srgb, var(--accent) 8%, transparent);
  }
  .drop-box :global(svg) {
    color: var(--accent);
    margin-bottom: 6px;
  }
  .drop-box b {
    font-size: 16px;
  }
  .drop-box small {
    max-width: 70%;
    text-align: center;
  }
  .git-missing {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 8px 14px;
    background: color-mix(in srgb, var(--danger) 18%, var(--bg));
    color: var(--danger);
  }
</style>
