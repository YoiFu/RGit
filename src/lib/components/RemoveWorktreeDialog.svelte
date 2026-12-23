<script lang="ts">
  import { onMount } from 'svelte';
  import { app, samePath, type RemoveWorktreeArg } from '$lib/state.svelte';
  import { api, type FileChange } from '$lib/api';
  import { t } from '$lib/i18n';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';

  const arg = app.dialogArg as RemoveWorktreeArg;
  const wt = arg.wt;
  let files = $state<FileChange[] | null>(null);
  let understood = $state(false);
  let deleteBranch = $state(false);
  const isCurrent = samePath(wt.path, app.path ?? '');
  const locked = wt.locked !== null;

  onMount(async () => {
    if (wt.missing) {
      files = [];
      return;
    }
    try {
      files = (await api.status(wt.path)).files;
    } catch {
      files = [];
    }
  });

  let dirty = $derived(!!files?.length);
  let blocked = $derived(isCurrent || locked || files === null || (dirty && !understood));

  function close() {
    if (arg.back) app.openWorktrees();
    else app.dialog = null;
  }

  async function remove() {
    const ok = await app.run('worktree', () => api.worktreeRemove(arg.repo, wt.path, dirty));
    if (!ok) return;
    app.toast(t('wt.removed', { name: wt.name }), 'success');
    if (deleteBranch && wt.branch) {
      const name = wt.branch;
      try {
        await api.branchDelete(arg.repo, name, false, false);
      } catch (e) {
        if (String(e).includes('not fully merged')) {
          if (await app.confirm(t('branch.notMerged', { name }), { danger: true, okLabel: t('common.delete') })) {
            await app.run('delete', () => api.branchDelete(arg.repo, name, false, true));
          }
        } else app.error(e);
      }
    }
    await app.refreshAll();
    close();
  }
</script>

<Modal title={t('wt.removeTitle', { name: wt.name })} width={540} onclose={close}>
  <div class="muted mono small">
    {wt.path}{#if wt.branch}{' · '}branch <b class="hl">{wt.branch}</b>{/if}
  </div>
  <div>{t('wt.removeText')}</div>
  {#if isCurrent}
    <div class="callout err"><Icon name="alert" size={14} /><span>{t('wt.cantRemoveCurrent')}</span></div>
  {:else if locked}
    <div class="callout err"><Icon name="lock" size={14} /><span>{t('wt.cantRemoveLocked')}{#if wt.locked} ({wt.locked}){/if}</span></div>
  {/if}
  {#if files && dirty}
    <div class="callout warn">
      <Icon name="alert" size={14} />
      <div class="grow">
        <b>{t('wt.lostChanges', { n: files.length })}</b>
        <div class="muted small ellipsis" title={files.map((f) => f.path).join('\n')}>
          {files.slice(0, 4).map((f) => f.path).join(', ')}{files.length > 4 ? ', …' : ''}
        </div>
      </div>
    </div>
    <label class="row"><input type="checkbox" bind:checked={understood} />{t('wt.confirmLoss')}</label>
  {/if}
  {#if wt.branch}
    <label class="row"><input type="checkbox" bind:checked={deleteBranch} />{t('wt.alsoDelete')} <b class="mono">{wt.branch}</b></label>
  {/if}
  <div class="cmd">git worktree remove{dirty ? ' --force' : ''} "{wt.path}"</div>
  {#snippet footer()}
    <button class="btn" onclick={close}>{t('common.cancel')}</button>
    <button class="btn danger" disabled={blocked || !!app.busy} onclick={remove}>{t('wt.removeBtn')}</button>
  {/snippet}
</Modal>

<style>
  .small {
    font-size: 11.5px;
  }
  .hl {
    color: var(--text);
  }
  input[type='checkbox'] {
    width: 14px;
    height: 14px;
    margin: 0;
    flex: none;
  }
</style>
