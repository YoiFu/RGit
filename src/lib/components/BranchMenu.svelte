<script lang="ts">
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { relativeTime } from '$lib/utils';
  import type { BranchInfo } from '$lib/api';
  import Icon from './Icon.svelte';
  import Popover from './Popover.svelte';

  let filter = $state('');
  let q = $derived(filter.trim().toLowerCase());
  let local = $derived(
    app.branches.filter((b) => !b.remote && b.name.toLowerCase().includes(q)).sort((a, b) => Number(b.current) - Number(a.current) || b.time - a.time),
  );
  let remote = $derived(
    app.branches
      .filter((b) => b.remote && b.name.toLowerCase().includes(q))
      .filter((b) => !app.branches.some((l) => !l.remote && l.upstream === b.name) || q)
      .sort((a, b) => b.time - a.time),
  );

  function busyIn(b: BranchInfo) {
    return b.remote ? undefined : app.worktreeOf(b.name);
  }

  function menu(e: MouseEvent, b: BranchInfo) {
    const wt = busyIn(b);
    const localBusy = b.remote && !!app.worktreeOf(b.name.slice(b.name.indexOf('/') + 1));
    app.openMenu(e, [
      { label: t('branch.checkout'), action: () => app.checkout(b.name, b.remote), disabled: b.current },
      {
        label: t('wt.checkoutNew'),
        disabled: b.current || !!wt || localBusy,
        action: () => app.openNewWorktree(b.remote ? 'remote' : 'branch', b.name),
      },
      { label: t('branch.createFrom'), action: () => app.openCreateBranch(b.name) },
      {
        label: t('merge.branchMenu', { branch: b.name, current: app.status?.branch ?? '' }),
        disabled: b.current || !app.status?.branch || app.status.state !== 'clean',
        action: () => app.openMerge(b.name),
      },
      {
        label: t('onto.branchMenu', { branch: app.status?.branch ?? '', onto: b.name }),
        disabled: b.current || !app.status?.branch || app.status.state !== 'clean',
        action: () => app.openRebaseOnto(b.name),
      },
      { separator: true },
      ...(b.remote
        ? [{ label: t('branch.deleteRemote'), danger: true, action: () => app.deleteBranch(b) }]
        : [
            { label: t('branch.rename'), action: () => app.renameBranch(b.name) },
            { label: t('branch.delete'), danger: true, disabled: b.current || !!wt, action: () => app.deleteBranch(b) },
          ]),
    ]);
  }
</script>

{#snippet item(b: BranchInfo)}
  {@const wt = busyIn(b)}
  <button class="list-item item" class:selected={b.current} data-tour={wt ? 'branch-wt' : undefined} onclick={() => !b.current && app.checkout(b.name, b.remote)} oncontextmenu={(e) => menu(e, b)}>
    {#if b.current}<Icon name="check" size={14} />{:else if wt}<Icon name="worktree" size={14} class="wtc" />{:else}<Icon name="branch" size={14} />{/if}
    <span class="ellipsis grow">{b.name}</span>
    {#if wt}
      <span class="badge wt" title={t('wt.inWorktree', { name: wt.path })}>{wt.name}</span>
    {:else}
      <small class="muted">{relativeTime(b.time, app.config.lang)}</small>
    {/if}
  </button>
{/snippet}

<Popover width={360}>
  <div class="head row">
    <!-- svelte-ignore a11y_autofocus -->
    <input placeholder={t('branch.filter')} bind:value={filter} autofocus />
    <button class="btn primary" onclick={() => app.openCreateBranch()}><Icon name="plus" size={14} />{t('branch.new')}</button>
  </div>
  <div class="items" data-tour="branch-menu">
    {#if local.length}
      <div class="section">{t('branch.local')}</div>
      {#each local as b (b.name)}{@render item(b)}{/each}
    {/if}
    {#if remote.length}
      <div class="section">{t('branch.remote')}</div>
      {#each remote as b (b.name)}{@render item(b)}{/each}
    {/if}
  </div>
</Popover>

<style>
  .head {
    padding: 10px;
    border-bottom: 1px solid var(--border);
  }
  .items {
    overflow: auto;
    padding-bottom: 4px;
  }
  .section {
    padding: 8px 12px 4px;
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--muted);
  }
  .item {
    width: 100%;
    border: none;
    background: transparent;
    text-align: left;
  }
  small {
    font-size: 11px;
  }
</style>
