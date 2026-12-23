<script lang="ts">
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { api, type StashInfo } from '$lib/api';
  import { relativeTime } from '$lib/utils';
  import Modal from './Modal.svelte';

  let stashes: StashInfo[] = $state([]);

  async function load() {
    if (!app.path) return;
    try {
      stashes = await api.stashList(app.path);
    } catch (e) {
      app.error(e);
    }
  }
  load();

  async function op(s: StashInfo, kind: 'apply' | 'pop' | 'drop') {
    const path = app.path;
    if (!path) return;
    if (kind === 'drop' && !(await app.confirm(t('stash.confirmDrop', { name: s.name }), { danger: true }))) return;
    await app.run('stash', () => api.stashOp(path, kind, s.index, null));
    await app.refreshAll();
    await load();
  }
</script>

<Modal title={t('stash.title')} onclose={() => (app.dialog = null)} width={560}>
  {#each stashes as s (s.name)}
    <div class="row item">
      <div class="grow">
        <div class="ellipsis">{s.message}</div>
        <small class="muted">{s.name} • {relativeTime(s.time, app.config.lang)}</small>
      </div>
      <button class="btn sm" onclick={() => op(s, 'apply')}>{t('stash.apply')}</button>
      <button class="btn sm primary" onclick={() => op(s, 'pop')}>{t('stash.pop')}</button>
      <button class="btn sm danger" onclick={() => op(s, 'drop')}>{t('stash.drop')}</button>
    </div>
  {:else}
    <div class="empty">{t('stash.empty')}</div>
  {/each}
</Modal>

<style>
  .item {
    padding: 8px 0;
    border-bottom: 1px solid var(--border);
  }
  .item:last-child {
    border-bottom: none;
  }
</style>
