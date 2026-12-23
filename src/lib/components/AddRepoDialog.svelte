<script lang="ts">
  import { open } from '@tauri-apps/plugin-dialog';
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { api } from '$lib/api';
  import { joinPath, repoNameFromUrl } from '$lib/utils';
  import Modal from './Modal.svelte';

  let tab: 'clone' | 'create' | 'existing' = $state('clone');
  let url = $state('');
  let parent = $state(localStorage.getItem('rgit.parentDir') ?? '');
  let name = $state('');
  let nameTouched = $state(false);
  let existing = $state('');
  let working = $state(false);

  $effect(() => {
    if (!nameTouched && tab === 'clone') name = repoNameFromUrl(url);
  });

  let target = $derived(parent && name ? joinPath(parent, name) : '');
  let valid = $derived(tab === 'clone' ? !!url.trim() && !!target : tab === 'create' ? !!target : !!existing.trim());

  async function pick(kind: 'parent' | 'existing') {
    const dir = await open({ directory: true, multiple: false });
    if (typeof dir !== 'string') return;
    if (kind === 'parent') parent = dir;
    else existing = dir;
  }

  function close() {
    if (!working) app.dialog = null;
  }

  async function submit() {
    if (!valid || working) return;
    working = true;
    try {
      let info;
      if (tab === 'clone') info = await api.repoClone(url.trim(), target);
      else if (tab === 'create') info = await api.repoInit(target);
      else info = await api.repoOpen(existing.trim());
      if (tab !== 'existing') localStorage.setItem('rgit.parentDir', parent);
      app.dialog = null;
      await app.openRepo(info.path);
    } catch (e) {
      app.error(e);
    } finally {
      working = false;
      app.progress = '';
    }
  }
</script>

<Modal title={t('add.title')} onclose={close} width={540}>
  <div class="segmented tabs">
    <button class:on={tab === 'clone'} onclick={() => (tab = 'clone')}>{t('add.clone')}</button>
    <button class:on={tab === 'create'} onclick={() => (tab = 'create')}>{t('add.create')}</button>
    <button class:on={tab === 'existing'} onclick={() => (tab = 'existing')}>{t('add.existing')}</button>
  </div>
  <form class="col" onsubmit={(e) => (e.preventDefault(), submit())}>
    {#if tab === 'clone'}
      <label class="field">
        <span>{t('add.url')}</span>
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={url} placeholder="https://github.com/user/repo.git" autofocus />
      </label>
    {/if}
    {#if tab !== 'existing'}
      <label class="field">
        <span>{t('add.name')}</span>
        <input bind:value={name} oninput={() => (nameTouched = true)} />
      </label>
      <div class="field">
        <span>{t('add.parent')}</span>
        <div class="row"><input bind:value={parent} /><button type="button" class="btn" onclick={() => pick('parent')}>{t('add.choose')}</button></div>
      </div>
      {#if target}<div class="muted path mono">{target}</div>{/if}
    {:else}
      <div class="field">
        <span>{t('add.folder')}</span>
        <div class="row"><input bind:value={existing} /><button type="button" class="btn" onclick={() => pick('existing')}>{t('add.choose')}</button></div>
      </div>
    {/if}
    {#if working && app.progress}<div class="progress mono ellipsis">{app.progress}</div>{/if}
    <div class="row actions">
      <button type="button" class="btn" onclick={close} disabled={working}>{t('common.cancel')}</button>
      <button type="submit" class="btn primary" disabled={!valid || working}>
        {tab === 'clone' ? t('add.cloneBtn') : tab === 'create' ? t('add.createBtn') : t('add.addBtn')}
      </button>
    </div>
  </form>
</Modal>

<style>
  .tabs {
    align-self: flex-start;
  }
  .tabs button {
    padding: 5px 14px;
  }
  form {
    gap: 12px;
  }
  .path {
    font-size: 11.5px;
    word-break: break-all;
  }
  .progress {
    font-size: 11.5px;
    color: var(--accent);
  }
  .actions {
    justify-content: flex-end;
    margin-top: 4px;
  }
</style>
