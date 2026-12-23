<script lang="ts">
  import { app, type BranchInWorktreeArg } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';

  const arg = app.dialogArg as BranchInWorktreeArg;
  const close = () => (app.dialog = null);
</script>

<Modal title={t('wt.blockedTitle')} width={500} onclose={close}>
  <div class="row top">
    <span class="ico"><Icon name="worktree" size={18} /></span>
    <div class="col info">
      <div><b class="mono">{arg.branch}</b> {t('wt.blockedIn')} <b>{arg.wt.name}</b>.</div>
      <div class="muted mono path">{arg.wt.path}</div>
      {#if arg.wt.missing}<div class="err">{t('wt.missing')}</div>{/if}
      <div class="muted">{t('wt.blockedHint')}</div>
    </div>
  </div>
  {#snippet footer()}
    <button
      class="btn ghost first"
      onclick={() => {
        close();
        app.openCreateBranch(arg.branch);
      }}>{t('wt.newBranchFrom', { branch: arg.branch })}</button>
    <button class="btn" onclick={close}>{t('common.cancel')}</button>
    {#if arg.wt.missing}
      <button class="btn primary" onclick={() => app.openPruneWorktrees(app.path!)}>{t('wt.pruneTitle')}…</button>
    {:else}
      <!-- svelte-ignore a11y_autofocus -->
      <button class="btn primary" autofocus onclick={() => app.openWorktree(arg.wt.path)}><Icon name="worktree" size={14} />{t('wt.openName', { name: arg.wt.name })}</button>
    {/if}
  {/snippet}
</Modal>

<style>
  .top {
    align-items: flex-start;
    gap: 12px;
  }
  .ico {
    width: 34px;
    height: 34px;
    border-radius: 8px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: color-mix(in srgb, var(--wt) 18%, transparent);
    color: var(--wt);
    flex: none;
  }
  .info {
    gap: 6px;
    min-width: 0;
  }
  .path {
    font-size: 11.5px;
    word-break: break-all;
  }
  .err {
    color: var(--danger);
    font-size: 12px;
  }
  .first {
    margin-right: auto;
  }
</style>
