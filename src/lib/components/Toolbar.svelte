<script lang="ts">
  import { app, type MenuItem } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { relativeTime } from '$lib/utils';
  import Icon from './Icon.svelte';
  import RepoMenu from './RepoMenu.svelte';
  import BranchMenu from './BranchMenu.svelte';
  import HelpMenu from './HelpMenu.svelte';
  import { tour } from '$lib/tour.svelte';
  import { updater } from '$lib/update.svelte';

  let st = $derived(app.status);
  let mainName = $derived(app.repo?.mainPath?.split(/[\\/]/).pop() ?? null);
  let remote = $derived(app.remoteName);

  let sync = $derived.by(() => {
    if (!st) return null;
    if (!st.hasRemote) return { kind: 'none' as const, label: t('sync.noRemote'), icon: 'cloud' };
    if (!st.upstream && st.branch && !st.unborn) return { kind: 'publish' as const, label: t('sync.publish'), icon: 'up' };
    if (st.behind > 0) return { kind: 'pull' as const, label: t('sync.pull', { remote }), icon: 'down', count: st.behind, ahead: st.ahead };
    if (st.ahead > 0) return { kind: 'push' as const, label: t('sync.push', { remote }), icon: 'up', count: st.ahead };
    return { kind: 'fetch' as const, label: t('sync.fetch', { remote }), icon: 'refresh' };
  });

  let busyLabel = $derived(
    app.busy === 'fetch' ? t('sync.fetching') : app.busy === 'pull' ? t('sync.pulling') : app.busy === 'push' ? t('sync.pushing') : null,
  );

  let fetchedAt = $derived(app.path ? app.lastFetched[app.path] : undefined);

  const isMac = navigator.platform.toLowerCase().includes('mac');
  const revealLabel = $derived(isMac ? t('common.revealMac') : t('common.reveal'));

  let terminalName = $derived.by(() => {
    const kind = app.config.terminal;
    if (kind === 'auto') return t('settings.terminalAuto');
    if (kind === 'custom') return t('settings.terminalCustom');
    return app.terminals.find((x) => x.id === kind)?.name ?? kind;
  });

  function terminalMenu(e: MouseEvent) {
    const items: MenuItem[] = app.terminals.map((x) => ({
      label: x.id === app.config.terminal ? `${x.name} ✓` : x.name,
      action: () => app.openTerminal(undefined, x.id),
    }));
    if (app.config.terminalCommand.trim()) items.push({ label: t('settings.terminalCustom'), action: () => app.openTerminal(undefined, 'custom') });
    items.push({ separator: true }, { label: t('toolbar.terminalSettings'), action: () => app.openSettings('general') });
    app.openMenu(e, items);
  }

  function doSync() {
    if (!sync) return;
    if (sync.kind === 'pull') app.pull();
    else if (sync.kind === 'push' || sync.kind === 'publish') app.push();
    else if (sync.kind === 'fetch') app.fetch();
  }

  function syncMenu(e: MouseEvent) {
    app.openMenu(e, [
      { label: t('cmd.fetch'), action: () => app.fetch(), disabled: !st?.hasRemote },
      { label: t('cmd.pull'), action: () => app.pull(), disabled: !st?.upstream },
      { label: t('cmd.push'), action: () => app.push(), disabled: !st?.hasRemote || !st?.branch },
    ]);
  }

  let tick = $state(0);
  let fetchedText = $derived.by(() => {
    void tick;
    return fetchedAt ? t('sync.lastFetched', { time: relativeTime(fetchedAt / 1000, app.config.lang) }) : t('sync.never');
  });
  $effect(() => {
    const id = setInterval(() => tick++, 30_000);
    return () => clearInterval(id);
  });
</script>

<header class="toolbar">
  <div class="slot repo" data-tour="repo">
    <button class="tb" class:open={app.popover === 'repo'} onclick={() => (app.popover = app.popover === 'repo' ? null : 'repo')}>
      {#if mainName}
        <Icon name="worktree" class="wtc" />
        <span class="text">
          <small>{t('repo.current')} · <span class="wtc">{t('wt.worktree')}</span></small>
          <strong class="ellipsis" title={app.repo?.path}>{mainName} <span class="sep">/</span> {app.repo?.name}</strong>
        </span>
      {:else}
        <Icon name="repo" />
        <span class="text">
          <small>{t('repo.current')}</small>
          <strong class="ellipsis">{app.repo?.name ?? t('repo.none')}</strong>
        </span>
      {/if}
      <Icon name="chevron-down" size={14} />
    </button>
    {#if app.popover === 'repo'}<RepoMenu />{/if}
  </div>

  <div class="slot branch" data-tour="branch">
    <button
      class="tb"
      class:open={app.popover === 'branch'}
      disabled={!app.repo}
      onclick={() => (app.popover = app.popover === 'branch' ? null : 'branch')}>
      <Icon name="branch" />
      <span class="text">
        <small>{t('branch.current')}</small>
        <strong class="ellipsis">
          {#if st?.detached}{t('branch.detached')} ({st.headId?.slice(0, 7)}){:else}{st?.branch ?? '—'}{/if}
        </strong>
      </span>
      <Icon name="chevron-down" size={14} />
    </button>
    {#if app.popover === 'branch'}<BranchMenu />{/if}
  </div>

  <div class="slot sync" data-tour="sync">
    <button class="tb" disabled={!sync || sync.kind === 'none' || !!app.busy} onclick={doSync} oncontextmenu={syncMenu}>
      <Icon name={sync?.icon ?? 'refresh'} class={busyLabel ? 'spin' : ''} />
      <span class="text">
        <strong class="ellipsis">{busyLabel ?? sync?.label ?? t('sync.noRemote')}</strong>
        <small class="ellipsis">
          {#if busyLabel && app.progress}{app.progress}{:else}{fetchedText}{/if}
        </small>
      </span>
      {#if sync && 'count' in sync && sync.count}
        <span class="count">{sync.count}{#if sync.kind === 'pull' && sync.ahead}<Icon name="up" size={11} />{sync.ahead}{/if}</span>
      {/if}
    </button>
  </div>

  <div class="spacer"></div>

  <div class="tools">
    <button
      class="icon-btn"
      data-tip={t('common.openEditor')}
      data-kbd="Ctrl+Shift+A"
      data-tip-align="end"
      aria-label={t('common.openEditor')}
      disabled={!app.repo}
      onclick={() => app.openInEditor()}><Icon name="code" /></button>
    <button
      class="icon-btn"
      data-tip={t('toolbar.terminalTitle', { name: terminalName })}
      data-kbd="Ctrl+`"
      data-tip-align="end"
      aria-label={t('common.openTerminal')}
      disabled={!app.repo}
      onclick={() => app.openTerminal()}
      oncontextmenu={terminalMenu}><Icon name="terminal" /></button>
    <button
      class="icon-btn"
      data-tip={revealLabel}
      data-kbd="Ctrl+Shift+F"
      data-tip-align="end"
      aria-label={revealLabel}
      disabled={!app.repo}
      onclick={() => app.reveal()}><Icon name="folder" /></button>
    <span class="divider"></span>
    <button class="icon-btn" data-tip={t('toolbar.palette')} data-kbd="Ctrl+K" data-tip-align="end" onclick={() => (app.paletteOpen = true)} aria-label={t('toolbar.palette')}><Icon name="search" /></button>
    <button class="icon-btn" data-tip={t('common.refresh')} data-kbd="F5" data-tip-align="end" disabled={!app.repo} onclick={() => app.refreshAll()} aria-label={t('common.refresh')}><Icon name="refresh" /></button>
    <div class="help">
      <button
        class="icon-btn"
        class:on={app.popover === 'help'}
        data-tour="help"
        data-popover-toggle
        data-tip={t('tour.guides')}
        data-tip-align="end"
        aria-label={t('tour.guides')}
        onclick={() => (app.popover = app.popover === 'help' ? null : 'help')}>
        <Icon name="help" />
        {#if tour.hasNews}<span class="dot"></span>{/if}
      </button>
      {#if app.popover === 'help'}<HelpMenu />{/if}
    </div>
    <button
      class="icon-btn"
      class:has-update={updater.hasUpdate}
      data-tip={updater.hasUpdate ? t('update.tooltip', { version: updater.info?.version ?? '' }) : t('settings.title')}
      data-kbd={updater.hasUpdate ? undefined : 'Ctrl+,'}
      data-tip-align="end"
      onclick={() => app.openSettings(updater.hasUpdate ? 'updates' : null)}
      aria-label="Settings"><Icon name="settings" /></button>
  </div>
</header>

<style>
  .toolbar {
    display: flex;
    align-items: stretch;
    height: 52px;
    background: var(--surface);
    border-bottom: 1px solid var(--border);
    flex: none;
  }
  .slot {
    position: relative;
    border-right: 1px solid var(--border);
    display: flex;
  }
  .slot.repo,
  .slot.branch {
    width: 260px;
  }
  .slot.sync {
    width: 260px;
  }
  .tb {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 14px;
    border: none;
    background: transparent;
    text-align: left;
    min-width: 0;
  }
  .tb:hover:not(:disabled),
  .tb.open {
    background: var(--surface2);
  }
  .tb:disabled {
    cursor: default;
    opacity: 0.6;
  }
  .tb :global(svg) {
    color: var(--muted);
  }
  .text {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    line-height: 1.25;
  }
  small {
    font-size: 11px;
    color: var(--muted);
  }
  strong {
    font-weight: 600;
  }
  .sep {
    color: var(--muted);
    font-weight: 400;
  }
  .count {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    font-size: 11px;
    font-weight: 600;
    padding: 1px 7px;
    border-radius: 10px;
    background: var(--accent);
    color: var(--accentText);
  }
  .count :global(svg) {
    color: var(--accentText);
    margin-left: 4px;
  }
  .spacer {
    flex: 1;
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 0 10px;
  }
  .help {
    position: relative;
  }
  .has-update {
    position: relative;
  }
  .has-update::after {
    content: '';
    position: absolute;
    top: 3px;
    right: 3px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent);
    box-shadow: 0 0 0 2px var(--surface);
  }
  .divider {
    width: 1px;
    height: 20px;
    margin: 0 4px;
    background: var(--border);
  }
  .help .on {
    background: var(--surface2);
    color: var(--text);
  }
  .dot {
    position: absolute;
    top: 3px;
    right: 3px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent);
    box-shadow: 0 0 0 2px var(--surface);
  }
  :global(.spin) {
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
