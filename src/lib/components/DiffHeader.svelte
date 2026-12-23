<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import Icon from './Icon.svelte';

  let {
    path,
    oldPath = null,
    actions,
    onblame,
  }: { path: string; oldPath?: string | null; actions?: Snippet; onblame?: () => void } = $props();
</script>

<div class="dh row" data-tour="diff-header">
  <Icon name="file" size={14} />
  <span class="ellipsis grow mono" title={path}>
    {#if oldPath}<span class="muted">{oldPath} → </span>{/if}{path}
  </span>
  {@render actions?.()}
  {#if onblame}
    <button class="btn sm" data-tour="blame-btn" title={t('blame.title')} onclick={onblame}><Icon name="user" size={12} />{t('blame.open')}</button>
  {/if}
  <label class="row ws">
    <input type="checkbox" bind:checked={app.config.ignoreWs} />
    {t('diff.ignoreWs')}
  </label>
  <div class="segmented">
    <button class:on={app.config.diffMode === 'unified'} onclick={() => (app.config.diffMode = 'unified')}>{t('diff.unified')}</button>
    <button class:on={app.config.diffMode === 'split'} onclick={() => (app.config.diffMode = 'split')}>{t('diff.split')}</button>
  </div>
</div>

<style>
  .dh {
    height: 36px;
    padding: 0 12px;
    border-bottom: 1px solid var(--border);
    background: var(--surface);
    flex: none;
    font-size: 12px;
  }
  .ws {
    gap: 6px;
    color: var(--muted);
    cursor: pointer;
    white-space: nowrap;
  }
</style>
