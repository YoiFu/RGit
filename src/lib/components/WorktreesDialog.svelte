<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '$lib/state.svelte';
  import { api, type WorktreeInfo } from '$lib/api';
  import { t } from '$lib/i18n';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';

  const repo = app.path!;
  let items = $state<WorktreeInfo[] | null>(null);
  let missing = $derived((items ?? []).filter((w) => !w.main && w.prunable && w.locked === null).length);
  const isMac = navigator.platform.toLowerCase().includes('mac');

  async function load() {
    try {
      items = await api.worktreeList(repo, true);
    } catch (e) {
      app.error(e);
      items = [];
    }
  }
  onMount(load);

  function more(e: MouseEvent, w: WorktreeInfo) {
    app.openMenu(e, [
      { label: t('wt.open'), disabled: w.current || w.missing, action: () => app.openWorktree(w.path) },
      { label: t('common.openEditor'), disabled: w.missing, action: () => app.openInEditor(w.path) },
      { label: isMac ? t('common.revealMac') : t('common.reveal'), disabled: w.missing, action: () => app.reveal(w.path) },
      { label: t('common.openTerminal'), disabled: w.missing, action: () => app.openTerminal(w.path) },
      { label: t('wt.copyPath'), action: () => app.copy(w.path) },
      ...(w.main
        ? []
        : [
            { separator: true },
            w.locked !== null
              ? { label: t('wt.unlock'), action: () => app.lockWorktree(repo, w, false).then(load) }
              : { label: t('wt.lock'), action: () => app.lockWorktree(repo, w, true).then(load) },
            { label: t('wt.remove'), danger: true, disabled: w.current || w.locked !== null, action: () => app.openRemoveWorktree(repo, w, true) },
          ]),
    ]);
  }
</script>

<Modal title={t('wt.title', { name: app.repo?.mainPath?.split(/[\\/]/).pop() ?? app.repo?.name ?? '' })} width={900} onclose={() => (app.dialog = null)}>
  <div class="row bar">
    <span class="grow"></span>
    {#if missing}
      <button class="btn sm" onclick={() => app.openPruneWorktrees(repo, true)}><Icon name="trash" size={13} />{t('wt.pruneMissing', { n: missing })}</button>
    {/if}
    <button class="btn sm primary" onclick={() => app.openNewWorktree()}><Icon name="plus" size={13} />{t('wt.new')}</button>
  </div>
  <div class="table">
    <div class="tr head">
      <span></span><span>{t('wt.colWorktree')}</span><span>{t('wt.colBranch')}</span><span>{t('wt.colStatus')}</span><span class="right">{t('wt.colActions')}</span>
    </div>
    {#if items === null}
      <div class="muted pad">{t('wt.loading')}</div>
    {/if}
    {#each items ?? [] as w (w.path)}
      <div class="tr" class:cur={w.current} class:gone={w.missing}>
        {#if w.missing}<Icon name="alert" size={15} class="danger" />{:else if w.main}<Icon name="repo" size={15} />{:else}<Icon name="worktree" size={15} class="wtc" />{/if}
        <span class="col0">
          <span class="row name">
            <b class="ellipsis">{w.name}</b>
            {#if w.locked !== null}<span title={w.locked || t('wt.locked')}><Icon name="lock" size={12} /></span>{/if}
            {#if w.main}<span class="badge">{t('wt.mainWorktree')}</span>{/if}
            {#if w.current}<span class="badge curb">{t('wt.current')}</span>{/if}
          </span>
          <small class="mono ellipsis" class:muted={!w.missing} class:danger-t={w.missing} title={w.path}>{w.path}</small>
        </span>
        <span class="mono ellipsis br" title={w.branch ?? ''}>
          {#if w.branch}{w.branch}{:else if w.head}<span class="muted">{t('wt.detached', { sha: w.head.slice(0, 7) })}</span>{/if}
        </span>
        <span class="row st">
          {#if w.missing}
            <span class="badge err">{t('wt.missing')}</span>
          {:else}
            {#if w.changes}<span class="badge warn">{t('wt.changes', { n: w.changes })}</span>{:else if w.changes === 0}<span class="badge ok">{t('wt.clean')}</span>{/if}
            {#if w.ahead}<span class="badge">↑{w.ahead}</span>{/if}
            {#if w.behind}<span class="badge">↓{w.behind}</span>{/if}
            {#if w.locked !== null}<span class="badge" title={w.locked}>{t('wt.lockedReason', { reason: w.locked || '—' })}</span>{/if}
          {/if}
        </span>
        <span class="acts">
          {#if w.missing}
            <button class="btn sm" disabled={w.locked !== null} onclick={() => app.openPruneWorktrees(repo, true)}>Prune</button>
          {:else}
            {#if !w.current}<button class="btn sm" onclick={() => app.openWorktree(w.path)}>{t('wt.open')}</button>{/if}
            <button class="icon-btn" title={isMac ? t('common.revealMac') : t('common.reveal')} aria-label={isMac ? t('common.revealMac') : t('common.reveal')} onclick={() => app.reveal(w.path)}><Icon name="folder" size={14} /></button>
          {/if}
          <button class="icon-btn" aria-label="More" onclick={(e) => more(e, w)}><Icon name="more" size={14} /></button>
        </span>
      </div>
    {/each}
  </div>
  <small class="muted">{t('wt.statusNote')}</small>
</Modal>

<style>
  .bar {
    margin-top: -4px;
  }
  .table {
    border: 1px solid var(--border);
    border-radius: 8px;
    overflow: hidden;
  }
  .tr {
    display: grid;
    grid-template-columns: 22px minmax(0, 1.3fr) minmax(0, 1fr) 190px 130px;
    gap: 10px;
    align-items: center;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
  }
  .tr:last-child {
    border-bottom: none;
  }
  .tr.head {
    font-size: 11px;
    font-weight: 700;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding-top: 6px;
    padding-bottom: 6px;
    background: var(--surface2);
  }
  .tr.cur {
    background: var(--selection);
  }
  .tr.gone {
    opacity: 0.85;
  }
  .tr :global(.danger) {
    color: var(--danger);
  }
  .right {
    text-align: right;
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
  .curb {
    color: var(--accent);
    border-color: var(--accent);
  }
  .br {
    font-size: 12px;
  }
  .st {
    gap: 4px;
    flex-wrap: wrap;
  }
  .acts {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 2px;
  }
  small {
    font-size: 11px;
  }
  .danger-t {
    color: var(--danger);
  }
  .pad {
    padding: 12px;
  }
</style>
