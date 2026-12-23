<script lang="ts">
  import { onMount } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { app, samePath, type MenuItem } from '$lib/state.svelte';
  import { api, type WorktreeInfo } from '$lib/api';
  import { t } from '$lib/i18n';
  import Icon from './Icon.svelte';
  import Popover from './Popover.svelte';

  let filter = $state('');
  let q = $derived(filter.trim().toLowerCase());
  /** Worktrees per repository path (main first). */
  let lists: Record<string, WorktreeInfo[]> = $state({});
  let expanded = new SvelteSet<string>();
  const isMac = navigator.platform.toLowerCase().includes('mac');

  let repos = $derived(
    app.config.repos.filter(
      (r) => r.name.toLowerCase().includes(q) || linked(r.path).some((w) => w.name.toLowerCase().includes(q)),
    ),
  );

  function linked(path: string): WorktreeInfo[] {
    return (lists[path] ?? []).filter((w) => !w.main);
  }

  function isFamily(path: string) {
    return !!app.mainPath && samePath(path, app.mainPath);
  }

  async function load(path: string, changes: boolean) {
    try {
      lists[path] = await api.worktreeList(path, changes);
    } catch {
      lists[path] = [];
    }
  }

  onMount(() => {
    for (const r of app.config.repos) {
      if (isFamily(r.path)) {
        expanded.add(r.path);
        load(r.path, true);
      } else load(r.path, false);
    }
  });

  function toggle(e: MouseEvent, path: string) {
    e.stopPropagation();
    if (expanded.has(path)) expanded.delete(path);
    else {
      expanded.add(path);
      load(path, true);
    }
  }

  async function open(path: string) {
    app.popover = null;
    try {
      await app.openRepo(path);
    } catch (e) {
      app.error(e);
    }
  }

  function openWt(repo: string, w: WorktreeInfo) {
    if (w.missing) app.openPruneWorktrees(repo);
    else app.openWorktree(w.path);
  }

  function menu(e: MouseEvent, path: string) {
    const items: MenuItem[] = [
      { label: t('common.openEditor'), action: () => app.openInEditor(path) },
      { label: isMac ? t('common.revealMac') : t('common.reveal'), action: () => app.reveal(path) },
      { label: t('common.openTerminal'), action: () => app.openTerminal(path) },
    ];
    if (isFamily(path)) items.push({ label: t('wt.new'), action: () => app.openNewWorktree() }, { label: t('wt.manage'), action: () => app.openWorktrees() });
    items.push({ separator: true }, { label: t('repo.remove'), danger: true, action: () => app.removeRepo(path) });
    app.openMenu(e, items);
  }

  function wtMenu(e: MouseEvent, repo: string, w: WorktreeInfo) {
    const current = samePath(w.path, app.path ?? '');
    if (w.missing) {
      app.openMenu(e, [{ label: t('wt.pruneTitle') + '…', action: () => app.openPruneWorktrees(repo) }]);
      return;
    }
    app.openMenu(e, [
      { label: t('wt.open'), disabled: current, action: () => app.openWorktree(w.path) },
      { label: t('common.openEditor'), action: () => app.openInEditor(w.path) },
      { label: isMac ? t('common.revealMac') : t('common.reveal'), action: () => app.reveal(w.path) },
      { label: t('common.openTerminal'), action: () => app.openTerminal(w.path) },
      { label: t('wt.copyPath'), action: () => app.copy(w.path) },
      { separator: true },
      w.locked !== null
        ? { label: t('wt.unlock'), action: () => app.lockWorktree(repo, w, false).then(() => load(repo, true)) }
        : { label: t('wt.lock'), action: () => app.lockWorktree(repo, w, true).then(() => load(repo, true)) },
      { label: t('wt.remove'), danger: true, disabled: current || w.locked !== null, action: () => app.openRemoveWorktree(repo, w) },
    ]);
  }
</script>

<Popover width={430}>
  <div class="head row">
    <!-- svelte-ignore a11y_autofocus -->
    <input placeholder={t('repo.filter')} bind:value={filter} autofocus />
    <button
      class="btn primary"
      onclick={() => {
        app.popover = null;
        app.dialog = 'addRepo';
      }}><Icon name="plus" size={14} />{t('repo.add')}</button>
  </div>
  <div class="items">
    {#each repos as r (r.path)}
      {@const wts = linked(r.path)}
      {@const open_ = expanded.has(r.path) || (!!q && wts.length > 0)}
      <button
        class="list-item item"
        class:selected={samePath(r.path, app.path ?? '')}
        data-tour={isFamily(r.path) ? 'wt-family' : undefined}
        onclick={() => open(r.path)} oncontextmenu={(e) => menu(e, r.path)} title={r.path}>
        {#if wts.length}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <span class="chev" onclick={(e) => toggle(e, r.path)}><Icon name={open_ ? 'chevron-down' : 'chevron-right'} size={13} /></span>
        {:else}
          <span class="chev"></span>
        {/if}
        <Icon name="repo" size={14} />
        <span class="col0 grow">
          <span class="row name"><span class="ellipsis">{r.name}</span>{#if wts.length}<span class="badge">{t('wt.count', { n: wts.length + 1 })}</span>{/if}</span>
          <small class="muted ellipsis">{r.path}</small>
        </span>
        {#if wts.length && lists[r.path]?.[0]?.branch}
          <span class="badge br"><Icon name="branch" size={11} /><span class="ellipsis">{lists[r.path][0].branch}</span></span>
        {/if}
      </button>
      {#if open_}
        {#each wts.filter((w) => !q || r.name.toLowerCase().includes(q) || w.name.toLowerCase().includes(q)) as w (w.path)}
          <button
            class="list-item item wt"
            class:selected={samePath(w.path, app.path ?? '')}
            class:missing={w.missing}
            data-tour={isFamily(r.path) ? 'wt-family' : undefined}
            onclick={() => openWt(r.path, w)}
            oncontextmenu={(e) => wtMenu(e, r.path, w)}
            title={w.path}>
            {#if w.missing}<Icon name="alert" size={14} class="danger" />{:else}<Icon name="worktree" size={14} class="wtc" />{/if}
            <span class="col0 grow">
              <span class="row name"><span class="ellipsis">{w.name}</span>{#if w.locked !== null}<span title={w.locked || t('wt.locked')}><Icon name="lock" size={12} /></span>{/if}</span>
              {#if w.missing}<small class="ellipsis err">{t('wt.missing')}</small>{:else}<small class="muted ellipsis">{w.path}</small>{/if}
            </span>
            {#if w.branch || w.detached}
              <span class="badge br"><Icon name="branch" size={11} /><span class="ellipsis">{w.branch ?? w.head?.slice(0, 7)}</span></span>
            {/if}
            {#if w.changes}<span class="badge warn">{t('wt.changes', { n: w.changes })}</span>{/if}
          </button>
        {/each}
        {#if isFamily(r.path)}
          <div class="list-item wt actions" data-tour="wt-actions">
            <button class="link" onclick={() => app.openNewWorktree()}><Icon name="plus" size={13} />{t('wt.new')}</button>
            <span class="grow"></span>
            <button class="link muted" onclick={() => app.openWorktrees()}>{t('wt.manage')}</button>
          </div>
        {/if}
      {/if}
    {:else}
      <div class="empty">{t('repo.empty')}</div>
    {/each}
  </div>
</Popover>

<style>
  .head {
    padding: 10px;
    border-bottom: 1px solid var(--border);
  }
  .items {
    overflow: auto;
    padding: 4px 0;
  }
  .item {
    width: 100%;
    height: 44px;
    border: none;
    background: transparent;
    text-align: left;
  }
  .item.wt {
    height: 40px;
    padding-left: 44px;
  }
  .item.missing {
    opacity: 0.75;
  }
  .chev {
    width: 13px;
    display: inline-flex;
    color: var(--muted);
    flex: none;
  }
  .col0 {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .name {
    gap: 6px;
    min-width: 0;
  }
  .name :global(svg) {
    color: var(--muted);
  }
  small {
    font-size: 11px;
  }
  small.err {
    color: var(--danger);
  }
  .badge {
    flex: none;
  }
  .badge.br {
    max-width: 150px;
    flex: 0 1 auto;
  }
  .item :global(.danger) {
    color: var(--danger);
  }
  .actions {
    height: 30px;
  }
  .link {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border: none;
    background: transparent;
    color: var(--accent);
    padding: 0;
    font-size: 12px;
  }
  .link.muted {
    color: var(--muted);
  }
  .link:hover {
    text-decoration: underline;
  }
</style>
