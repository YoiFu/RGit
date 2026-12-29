<script lang="ts">
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { api } from '$lib/api';
  import Icon from './Icon.svelte';

  let st = $derived(app.status);
  let conflicted = $derived(app.files.filter((f) => f.kind === 'conflicted').length);
  let show = $derived(!!st && (st.state !== 'clean' || conflicted > 0));

  async function op(kind: 'abort' | 'continue' | 'skip') {
    const path = app.path;
    if (!path) return;
    await app.run(kind, () => api.conflictOp(path, kind));
    await app.refreshAll();
  }
</script>

{#if show && st}
  <div class="banner" data-tour="conflict">
    <Icon name="alert" />
    <div class="grow">
      <strong>{t('conflict.title', { state: st.state })}</strong>
      <div class="muted">{conflicted ? t('conflict.hint') : t('conflict.ready')}</div>
    </div>
    {#if st.state !== 'clean'}
      <button class="btn sm" onclick={() => op('abort')}>{t('conflict.abort')}</button>
      {#if st.state === 'rebase' || st.state === 'cherry-pick' || st.state === 'revert'}
        <button class="btn sm" onclick={() => op('skip')}>{t('conflict.skip')}</button>
      {/if}
      <button class="btn sm primary" disabled={conflicted > 0} onclick={() => op('continue')}>{t('conflict.continue')}</button>
    {/if}
  </div>
{/if}

<style>
  .banner {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 14px;
    background: color-mix(in srgb, var(--warning) 14%, var(--bg));
    border-bottom: 1px solid color-mix(in srgb, var(--warning) 45%, var(--border));
    flex: none;
  }
  .banner > :global(svg) {
    color: var(--warning);
  }
  .muted {
    font-size: 12px;
  }
</style>
