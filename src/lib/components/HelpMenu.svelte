<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { tour, TOURS } from '$lib/tour.svelte';
  import Icon from './Icon.svelte';
  import Popover from './Popover.svelte';

  // Opening the menu is enough to have seen the "New" dot; the badges stay until each tour is taken.
  onMount(() => tour.noticeAll());

  function allGuides() {
    app.popover = null;
    app.openSettings('guides');
  }
</script>

<Popover width={280} align="right">
  <div class="section">{t('tour.guided')}</div>
  <div class="items">
    {#each TOURS as d (d.id)}
      {@const seen = app.config.toursSeen.includes(d.id)}
      <button class="list-item item" onclick={() => tour.start(d.id)}>
        <Icon name={d.icon} size={14} class={d.id === 'worktree' ? 'wtc' : ''} />
        <span class="grow ellipsis">{t(d.name)}</span>
        {#if seen}<span class="ok" title={t('tour.seen')}><Icon name="check" size={13} /></span>{:else}<span class="badge new">{t('tour.new')}</span>{/if}
      </button>
    {/each}
    <div class="sep"></div>
    <button class="list-item item" onclick={allGuides}>
      <Icon name="settings" size={14} />
      <span class="grow">{t('tour.allGuides')}</span>
      <small class="muted">{t('settings.title')}</small>
    </button>
  </div>
</Popover>

<style>
  .section {
    padding: 10px 12px 4px;
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--muted);
  }
  .items {
    padding-bottom: 4px;
  }
  .item {
    width: 100%;
    border: none;
    background: transparent;
    text-align: left;
  }
  .sep {
    height: 1px;
    background: var(--border);
    margin: 4px 0;
  }
  .ok {
    color: var(--success);
    display: inline-flex;
  }
  .new {
    color: var(--accent);
    border-color: var(--accent);
  }
  small {
    font-size: 11px;
  }
</style>
