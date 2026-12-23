<script lang="ts">
  import { untrack } from 'svelte';
  import { open } from '@tauri-apps/plugin-dialog';
  import { app, type NewWorktreeArg } from '$lib/state.svelte';
  import { api, type WorktreeMode } from '$lib/api';
  import { t } from '$lib/i18n';
  import { basename, branchifyFinal, branchifyLive, dirname, joinPath } from '$lib/utils';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';

  type Tab = 'branch' | 'new' | 'detach';
  const arg = (app.dialogArg as NewWorktreeArg | null) ?? { mode: 'new', target: '' };
  const currentBranch = app.status?.branch ?? null;

  let tab: Tab = $state(arg.mode === 'remote' ? 'branch' : arg.mode);
  let branch = $state(arg.mode === 'branch' || arg.mode === 'remote' ? arg.target : '');
  let rawName = $state('');
  let base = $state(arg.mode === 'new' && arg.target ? arg.target : (currentBranch ?? 'HEAD'));
  let commit = $state(arg.mode === 'detach' ? arg.target : '');
  let folder = $state('');
  let folderTouched = $state(false);
  let openAfter = $state(true);

  let locals = $derived(app.branches.filter((b) => !b.remote).sort((a, b) => b.time - a.time));
  let remotes = $derived(
    app.branches.filter((b) => b.remote && !app.branches.some((l) => !l.remote && l.name === b.name.slice(b.name.indexOf('/') + 1))),
  );
  let isRemote = $derived(app.branches.some((b) => b.remote && b.name === branch));
  let localOf = $derived(isRemote ? branch.slice(branch.indexOf('/') + 1) : branch);
  let newName = $derived(branchifyFinal(rawName));
  let shortCommit = $derived(/^[0-9a-f]{40}$/i.test(commit) ? commit.slice(0, 7) : commit.trim());

  /** Name the default folder after: the branch that ends up checked out, or the commit. */
  let label = $derived(tab === 'branch' ? localOf : tab === 'new' ? newName : shortCommit);
  let mainPath = $derived(app.mainPath ?? '');
  let mainName = $derived(basename(mainPath));
  let defaultFolder = $derived(
    mainPath && label ? joinPath(dirname(mainPath), `${mainName}-${label.replace(/[\\/:*?"<>|\s]+/g, '-')}`) : '',
  );

  $effect(() => {
    const d = defaultFolder;
    if (!untrack(() => folderTouched)) folder = d;
  });

  let error = $derived.by(() => {
    if (tab === 'branch' && localOf) {
      if (localOf === currentBranch) return t('wt.isCurrent', { branch: localOf });
      const wt = app.worktrees.find((w) => w.branch === localOf);
      if (wt) return t('wt.branchBusy', { branch: localOf, name: wt.name });
    }
    if (tab === 'new' && newName && app.branches.some((b) => !b.remote && b.name === newName)) return t('wt.branchExists', { name: newName });
    return '';
  });

  let inside = $derived.by(() => {
    const f = folder.trim().toLowerCase().replace(/[\\/]+$/, '');
    const m = mainPath.toLowerCase();
    return !!m && (f === m || f.startsWith(m + '\\') || f.startsWith(m + '/'));
  });

  let mode: WorktreeMode = $derived(tab === 'branch' ? (isRemote ? 'remote' : 'branch') : tab);
  let target = $derived(tab === 'branch' ? branch : tab === 'new' ? base : commit.trim());
  let ready = $derived(!!folder.trim() && !!target && !error && !inside && (tab !== 'new' || !!newName));

  let preview = $derived.by(() => {
    const dir = `"${folder.trim() || '…'}"`;
    if (mode === 'branch') return `git worktree add ${dir} ${branch || '…'}`;
    if (mode === 'remote') {
      const exists = app.branches.some((b) => !b.remote && b.name === localOf);
      return exists ? `git worktree add ${dir} ${localOf}` : `git worktree add --track -b ${localOf} ${dir} ${branch}`;
    }
    if (mode === 'new') return `git worktree add -b ${newName || '…'} ${dir} ${base || 'HEAD'}`;
    return `git worktree add --detach ${dir} ${shortCommit || '…'}`;
  });

  function onNameInput(e: Event) {
    const el = e.currentTarget as HTMLInputElement;
    const pos = el.selectionStart ?? el.value.length;
    const before = branchifyLive(el.value.slice(0, pos));
    rawName = branchifyLive(el.value);
    el.value = rawName;
    el.setSelectionRange(before.length, before.length);
  }

  async function browse() {
    const dir = await open({ directory: true, multiple: false, defaultPath: dirname(folder || mainPath) || undefined });
    if (typeof dir !== 'string') return;
    folderTouched = true;
    folder = joinPath(dir, basename(defaultFolder || folder) || `${mainName}-worktree`);
  }

  async function submit() {
    const path = app.path;
    if (!path || !ready) return;
    let created: { path: string; name: string } | null = null;
    const ok = await app.run('worktree', async () => {
      created = await api.worktreeAdd(path, folder.trim(), mode, target, tab === 'new' ? newName : null);
    });
    if (!ok || !created) return;
    const info: { path: string; name: string } = created;
    app.toast(t('wt.created', { name: info.name }), 'success');
    if (openAfter) await app.openWorktree(info.path);
    else {
      app.dialog = null;
      await app.refreshAll();
    }
  }
</script>

<Modal title={t('wt.newTitle')} width={580} onclose={() => (app.dialog = null)}>
  <form class="col" id="new-wt" onsubmit={(e) => (e.preventDefault(), submit())}>
    <div class="field">
      <span>{t('wt.checkOut')}</span>
      <div class="segmented seg">
        <button type="button" class:on={tab === 'branch'} onclick={() => (tab = 'branch')}>{t('wt.modeBranch')}</button>
        <button type="button" class:on={tab === 'new'} onclick={() => (tab = 'new')}>{t('wt.modeNew')}</button>
        <button type="button" class:on={tab === 'detach'} onclick={() => (tab = 'detach')}>{t('wt.modeDetach')}</button>
      </div>
    </div>

    {#if tab === 'branch'}
      <label class="field">
        <span>{t('wt.branch')}</span>
        <select bind:value={branch}>
          <option value="" disabled>—</option>
          <optgroup label={t('branch.local')}>
            {#each locals as b (b.name)}
              {@const wt = app.worktrees.find((w) => w.branch === b.name)}
              <option value={b.name}>{b.name}{wt ? `  (${wt.name})` : ''}</option>
            {/each}
          </optgroup>
          {#if remotes.length}
            <optgroup label={t('branch.remote')}>
              {#each remotes as b (b.name)}<option value={b.name}>{b.name}</option>{/each}
            </optgroup>
          {/if}
        </select>
      </label>
    {:else if tab === 'new'}
      <label class="field">
        <span>{t('wt.newName')}</span>
        <!-- svelte-ignore a11y_autofocus -->
        <input value={rawName} oninput={onNameInput} placeholder="feature login page" spellcheck="false" autofocus />
      </label>
      <label class="field">
        <span>{t('wt.base')}</span>
        <select bind:value={base}>
          {#if !app.branches.some((b) => b.name === base)}<option value={base}>{base.length === 40 ? base.slice(0, 7) : base}</option>{/if}
          <optgroup label={t('branch.local')}>
            {#each locals as b (b.name)}<option value={b.name}>{b.name}</option>{/each}
          </optgroup>
          <optgroup label={t('branch.remote')}>
            {#each app.branches.filter((b) => b.remote) as b (b.name)}<option value={b.name}>{b.name}</option>{/each}
          </optgroup>
        </select>
      </label>
    {:else}
      <label class="field">
        <span>{t('wt.commit')}</span>
        <input class="mono" bind:value={commit} placeholder="a1b2c3d / v1.2.0" spellcheck="false" />
      </label>
    {/if}

    {#if error}<div class="callout err"><Icon name="alert" size={14} /><span>{error}</span></div>{/if}

    <div class="field">
      <span>{t('wt.folder')}</span>
      <div class="row">
        <input class="mono path" value={folder} oninput={(e) => ((folder = e.currentTarget.value), (folderTouched = true))} spellcheck="false" />
        <button type="button" class="btn" onclick={browse}><Icon name="folder" size={14} />{t('wt.browse')}</button>
      </div>
      <small class="muted">{t('wt.folderHint')}</small>
    </div>
    {#if inside}<div class="callout warn"><Icon name="alert" size={14} /><span>{t('wt.insideRepo')}</span></div>{/if}

    <label class="row check"><input type="checkbox" bind:checked={openAfter} />{t('wt.openAfter')}</label>
    <div class="cmd">{preview}</div>
  </form>
  {#snippet footer()}
    <span class="muted grow note">{t('wt.shares', { name: mainName })}</span>
    <button type="button" class="btn" onclick={() => (app.dialog = null)}>{t('common.cancel')}</button>
    <button type="submit" form="new-wt" class="btn primary" disabled={!ready || !!app.busy}>{t('wt.create')}</button>
  {/snippet}
</Modal>

<style>
  form {
    gap: 12px;
  }
  .seg {
    align-self: flex-start;
  }
  .path {
    font-size: 12px;
    flex: 1;
  }
  small {
    font-size: 11.5px;
  }
  .note {
    font-size: 11.5px;
    align-self: center;
  }
  .check input {
    width: 14px;
    height: 14px;
    margin: 0;
    flex: none;
  }
</style>
