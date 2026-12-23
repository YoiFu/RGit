<script lang="ts">
  import { onMount } from 'svelte';
  import { app, type PruneWorktreesArg } from '$lib/state.svelte';
  import { api, type WorktreeInfo } from '$lib/api';
  import { t } from '$lib/i18n';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';

  const arg = app.dialogArg as PruneWorktreesArg;
  let items = $state<WorktreeInfo[] | null>(null);
  let prunable = $derived((items ?? []).filter((w) => w.locked === null));

  onMount(async () => {
    try {
      items = (await api.worktreeList(arg.repo, false)).filter((w) => !w.main && w.prunable);
    } catch (e) {
      app.error(e);
      items = [];
    }
  });

  function close() {
    if (arg.back) app.openWorktrees();
    else app.dialog = null;
  }

  async function prune() {
    const n = prunable.length;
    const ok = await app.run('worktree', () => api.worktreePrune(arg.repo));
    if (ok) app.toast(t('wt.pruned', { n }), 'success');
    await app.refreshWorktrees();
    if (ok) close();
  }
</script>

<Modal title={t('wt.pruneTitle')} width={520} onclose={close}>
  <div>{t('wt.pruneText')}</div>
  {#if items === null}
    <div class="muted">{t('wt.loading')}</div>
  {:else if !items.length}
    <div class="muted">{t('wt.pruneNone')}</div>
  {:else}
    <div class="list">
      {#each items as w (w.path)}
        <div class="row it" class:off={w.locked !== null}>
          <Icon name={w.locked !== null ? 'lock' : 'alert'} size={14} />
          <span class="grow col0">
            <b class="ellipsis">{w.name}</b>
            <small class="mono muted ellipsis">{w.path}{#if w.locked !== null} · {t('wt.lockedReason', { reason: w.locked || '—' })}{/if}</small>
          </span>
          {#if w.branch}<span class="badge">{w.branch}</span>{/if}
        </div>
      {/each}
    </div>
    {#if items.some((w) => w.locked !== null)}<div class="muted small">{t('wt.pruneSkipped')}</div>{/if}
    <div class="cmd">git worktree prune</div>
  {/if}
  {#snippet footer()}
    <button class="btn" onclick={close}>{t('common.cancel')}</button>
    <button class="btn primary" disabled={!prunable.length || !!app.busy} onclick={prune}>{t('wt.pruneBtn', { n: prunable.length })}</button>
  {/snippet}
</Modal>

<style>
  .list {
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  .it {
    padding: 8px 10px;
    border-bottom: 1px solid var(--border);
  }
  .it:last-child {
    border-bottom: none;
  }
  .it :global(svg) {
    color: var(--danger);
  }
  .it.off {
    opacity: 0.6;
  }
  .it.off :global(svg) {
    color: var(--muted);
  }
  .col0 {
    display: flex;
    flex-direction: column;
  }
  small {
    font-size: 11px;
  }
  .small {
    font-size: 11.5px;
  }
</style>
