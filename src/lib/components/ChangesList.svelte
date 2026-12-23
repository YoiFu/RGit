<script lang="ts">
  import { app, type ChangesFilter } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { api, type FileChange } from '$lib/api';
  import { basename, dirname, joinPath } from '$lib/utils';
  import Icon from './Icon.svelte';
  import CommitBox from './CommitBox.svelte';

  const KIND_LETTER: Record<string, string> = { added: '+', untracked: '+', modified: '•', deleted: '−', renamed: '→', conflicted: '!' };
  const isMac = navigator.platform.toLowerCase().includes('mac');

  const GROUP: Record<string, Exclude<ChangesFilter, 'all'>> = {
    added: 'new',
    untracked: 'new',
    deleted: 'deleted',
    modified: 'modified',
    renamed: 'modified',
    conflicted: 'modified',
  };
  const FILTERS: ChangesFilter[] = ['all', 'new', 'modified', 'deleted'];

  interface Entry {
    f: FileChange;
    staged: boolean;
  }

  let stagedAll = $derived(app.status?.staged ?? []);
  let unstagedAll = $derived(app.status?.unstaged ?? []);
  let total = $derived(stagedAll.length + unstagedAll.length);

  let counts = $derived.by(() => {
    const c: Record<ChangesFilter, number> = { all: total, new: 0, modified: 0, deleted: 0 };
    for (const f of [...stagedAll, ...unstagedAll]) c[GROUP[f.kind] ?? 'modified']++;
    return c;
  });

  function matches(f: FileChange) {
    const q = app.changesQuery.trim().toLowerCase();
    return (app.changesFilter === 'all' || (GROUP[f.kind] ?? 'modified') === app.changesFilter) && (!q || f.path.toLowerCase().includes(q));
  }
  let staged = $derived(stagedAll.filter(matches));
  let unstaged = $derived(unstagedAll.filter(matches));
  /** Every visible row in display order, for keyboard navigation. */
  let entries: Entry[] = $derived([...staged.map((f) => ({ f, staged: true })), ...unstaged.map((f) => ({ f, staged: false }))]);
  let stageable = $derived(unstaged.filter((f) => f.kind !== 'conflicted'));

  const isSel = (e: Entry) => app.selectedFile === e.f.path && app.selectedStaged === e.staged;

  // Keep the diff on a file the filter shows.
  $effect(() => {
    const shown = entries;
    if (shown.length && !shown.some(isSel)) app.select(shown[0].f.path, shown[0].staged);
  });

  function toggle(e: Entry) {
    if (e.f.kind === 'conflicted') return;
    if (e.staged) app.unstage([e.f]);
    else app.stage([e.f]);
  }

  function menu(ev: MouseEvent, e: Entry) {
    const f = e.f;
    app.select(f.path, e.staged);
    const name = basename(f.path);
    const dot = name.lastIndexOf('.');
    const ext = dot > 0 ? name.slice(dot) : '';
    const dir = dirname(f.path);
    const abs = joinPath(app.path!, f.path.replaceAll('/', app.path!.includes('\\') ? '\\' : '/'));
    const untracked = f.kind === 'untracked';
    app.openMenu(ev, [
      e.staged
        ? { label: t('changes.unstage'), action: () => app.unstage([f]) }
        : { label: t('changes.stage'), action: () => app.stage([f]), disabled: f.kind === 'conflicted' },
      { separator: true },
      ...(e.staged
        ? [{ label: t('changes.discard'), danger: true, action: () => app.discard([f]) }]
        : [{ label: t('changes.discardUnstaged'), danger: true, action: () => app.discardUnstaged([f]), disabled: f.kind === 'conflicted' }]),
      { separator: true },
      { label: t('changes.ignoreFile'), action: () => app.ignore('/' + f.path), disabled: !untracked },
      ...(ext ? [{ label: t('changes.ignoreExt', { ext }), action: () => app.ignore('*' + ext), disabled: !untracked }] : []),
      ...(dir ? [{ label: t('changes.ignoreFolder', { dir }), action: () => app.ignore('/' + dir + '/'), disabled: !untracked }] : []),
      { separator: true },
      { label: t('blame.open'), action: () => (app.blame = { file: f.path, rev: null }), disabled: untracked || f.kind === 'deleted' },
      { label: t('changes.copyPath'), action: () => app.copy(f.path) },
      { label: isMac ? t('common.revealMac') : t('common.reveal'), action: () => app.reveal(abs), disabled: f.kind === 'deleted' },
      { label: t('common.openEditor'), action: () => app.openInEditor(abs), disabled: f.kind === 'deleted' },
    ]);
  }

  function headerMenu(e: MouseEvent) {
    const all = app.files.filter((f) => f.kind !== 'conflicted');
    app.openMenu(e, [
      { label: t('changes.stageAll'), action: () => app.stage(unstagedAll.filter((f) => f.kind !== 'conflicted')), disabled: !unstagedAll.length },
      { label: t('changes.unstageAll'), action: () => app.unstage(stagedAll), disabled: !stagedAll.length },
      { separator: true },
      { label: t('changes.stash'), action: () => app.stashAll(), disabled: !total },
      { label: t('changes.stashes', { n: app.status?.stashCount ?? 0 }), action: () => (app.dialog = 'stashes') },
      { label: t('cmd.applyPatch'), action: () => app.pickPatch() },
      { separator: true },
      { label: t('changes.discardAll'), danger: true, action: () => app.discard(all), disabled: !all.length },
    ]);
  }

  function onkeydown(ev: KeyboardEvent) {
    if (!['ArrowDown', 'ArrowUp', ' ', 'Enter'].includes(ev.key)) return;
    ev.preventDefault();
    const i = entries.findIndex(isSel);
    if (ev.key === ' ' || ev.key === 'Enter') {
      if (entries[i]) toggle(entries[i]);
      return;
    }
    const next = entries[Math.max(0, Math.min(entries.length - 1, i + (ev.key === 'ArrowDown' ? 1 : -1)))];
    if (next) app.select(next.f.path, next.staged);
  }

  async function markResolved(f: FileChange) {
    const path = app.path;
    if (!path) return;
    await app.run('resolve', () => api.stagePaths(path, [f.path]));
    await app.refreshStatus();
  }
</script>

{#snippet row(e: Entry)}
  {@const f = e.f}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    class="list-item file"
    class:selected={isSel(e)}
    role="option"
    aria-selected={isSel(e)}
    tabindex="-1"
    onclick={() => app.select(f.path, e.staged)}
    ondblclick={() => toggle(e)}
    oncontextmenu={(ev) => menu(ev, e)}
    title={f.oldPath ? `${f.oldPath} → ${f.path}` : f.path}>
    <span class="kind {f.kind}" title={f.kind}>{KIND_LETTER[f.kind]}</span>
    <span class="path ellipsis grow">
      {#if dirname(f.path)}<span class="muted">{dirname(f.path)}/</span>{/if}{basename(f.path)}
    </span>
    {#if f.kind === 'conflicted'}
      <button class="btn sm" onclick={(ev) => (ev.stopPropagation(), markResolved(f))}>{t('conflict.resolved')}</button>
    {:else}
      <button
        class="move"
        class:unstage={e.staged}
        title={e.staged ? t('changes.unstage') : t('changes.stage')}
        aria-label={e.staged ? t('changes.unstage') : t('changes.stage')}
        ondblclick={(ev) => ev.stopPropagation()}
        onclick={(ev) => (ev.stopPropagation(), toggle(e))}>{e.staged ? '−' : '+'}</button>
    {/if}
  </div>
{/snippet}

<div class="changes">
  <div class="header row">
    <span class="grow muted">{t('changes.count', { n: app.files.length })}</span>
    <button class="icon-btn" data-tour="changes-more" onclick={headerMenu} aria-label="More"><Icon name="more" /></button>
  </div>
  {#if total}
    <div class="filters" data-tour="changes-filter">
      <input class="search" placeholder={t('changes.filterPlaceholder')} bind:value={app.changesQuery} spellcheck="false" />
      <div class="chips">
        {#each FILTERS as k (k)}
          <button class="chip {k}" class:on={app.changesFilter === k} disabled={k !== 'all' && !counts[k]} onclick={() => (app.changesFilter = k)}>
            {t(`changes.filter.${k}`)}<span>{counts[k]}</span>
          </button>
        {/each}
      </div>
    </div>
  {/if}

  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="files" data-tour="changes-files" tabindex="0" {onkeydown} role="listbox">
    {#if total}
      <div class="section">
        <span class="grow">{t('changes.staged')} <span class="n">{stagedAll.length}</span></span>
        <button class="btn ghost sm" disabled={!staged.length || !!app.busy} onclick={() => app.unstage(staged)}>{t('changes.unstageAll')}</button>
      </div>
      {#each staged as f (f.path)}
        {@render row({ f, staged: true })}
      {:else}
        <div class="hint">{stagedAll.length ? t('changes.noMatch') : t('changes.nothingStaged')}</div>
      {/each}
      <div class="section">
        <span class="grow">{t('changes.unstaged')} <span class="n">{unstagedAll.length}</span></span>
        <button class="btn ghost sm" disabled={!stageable.length || !!app.busy} onclick={() => app.stage(stageable)}>{t('changes.stageAll')}</button>
      </div>
      {#each unstaged as f (f.path)}
        {@render row({ f, staged: false })}
      {:else}
        <div class="hint">{unstagedAll.length ? t('changes.noMatch') : t('changes.nothingUnstaged')}</div>
      {/each}
    {:else}
      <div class="empty">
        <Icon name="check" size={28} />
        <div>{t('changes.none')}</div>
      </div>
    {/if}
  </div>

  {#if app.status?.stashCount}
    <button class="stash-row list-item" data-tour="stash-row" onclick={() => (app.dialog = 'stashes')}>
      <Icon name="archive" size={14} />
      <span class="grow">{t('changes.stashes', { n: app.status.stashCount })}</span>
      <Icon name="chevron-right" size={14} />
    </button>
  {/if}

  <CommitBox />
</div>

<style>
  .changes {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .header {
    padding: 0 8px 0 10px;
    height: 36px;
    border-bottom: 1px solid var(--border);
    font-size: 12px;
    flex: none;
  }
  .filters {
    padding: 6px 8px;
    border-bottom: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 6px;
    flex: none;
  }
  .search {
    padding: 4px 8px;
    font-size: 12px;
  }
  .chips {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 8px;
    font-size: 11.5px;
    border-radius: 12px;
    border: 1px solid var(--border);
    background: transparent;
    color: var(--muted);
  }
  .chip span {
    font-size: 10.5px;
    opacity: 0.8;
  }
  .chip:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .chip.on {
    color: var(--text);
    border-color: var(--accent);
    background: var(--selection);
  }
  .chip.new.on {
    border-color: var(--success);
  }
  .chip.deleted.on {
    border-color: var(--danger);
  }
  .chip.modified.on {
    border-color: var(--warning);
  }
  .files {
    flex: 1;
    overflow: auto;
    outline: none;
    min-height: 0;
  }
  .section {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 6px 0 10px;
    font-size: 11.5px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--muted);
    background: var(--surface-solid);
    border-bottom: 1px solid var(--border);
  }
  .section + .section,
  .hint + .section,
  .file + .section {
    border-top: 1px solid var(--border);
  }
  .section .n {
    font-weight: 400;
    opacity: 0.8;
  }
  .section .btn {
    text-transform: none;
    letter-spacing: 0;
    font-weight: 400;
  }
  .hint {
    padding: 8px 12px;
    font-size: 12px;
    color: var(--muted);
  }
  .file {
    height: 30px;
  }
  .file .kind {
    width: 14px;
    text-align: center;
    flex: none;
  }
  .path {
    font-size: 12.5px;
  }
  .move {
    flex: none;
    width: 22px;
    height: 20px;
    padding: 0;
    border-radius: 4px;
    border: 1px solid var(--border);
    background: transparent;
    color: var(--success);
    font-weight: 700;
    line-height: 1;
    cursor: pointer;
    opacity: 0;
  }
  .move.unstage {
    color: var(--danger);
  }
  .file:hover .move,
  .file.selected .move {
    opacity: 1;
  }
  .move:hover {
    background: var(--selection);
    border-color: currentColor;
  }
  .stash-row {
    border: none;
    border-top: 1px solid var(--border);
    background: transparent;
    text-align: left;
    width: 100%;
    flex: none;
    color: var(--muted);
  }
</style>
