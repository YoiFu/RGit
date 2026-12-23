<script lang="ts">
  import { t } from '$lib/i18n';
  import { history } from '$lib/history.svelte';
  import CommitDetail from './CommitDetail.svelte';
  import GraphView from './GraphView.svelte';

  let commit = $derived(history.commits.find((c) => c.id === history.selected) ?? null);
  let split = $state(55);
  let container: HTMLDivElement | undefined = $state();

  function startDrag(e: PointerEvent) {
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    const move = (ev: PointerEvent) => {
      if (!container) return;
      const r = container.getBoundingClientRect();
      split = Math.min(85, Math.max(15, ((ev.clientY - r.top) / r.height) * 100));
    };
    const up = () => {
      el.removeEventListener('pointermove', move);
      el.removeEventListener('pointerup', up);
    };
    el.addEventListener('pointermove', move);
    el.addEventListener('pointerup', up);
  }
</script>

<div class="hm" bind:this={container}>
  {#if history.graphMode}
    <div class="top" data-tour="commit-list" style:height="{split}%"><GraphView /></div>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="handle" onpointerdown={startDrag}></div>
    <div class="bottom">
      {#if commit}
        {#key commit.id}<CommitDetail {commit} compact />{/key}
      {:else}
        <div class="empty">{t('history.selectCommit')}</div>
      {/if}
    </div>
  {:else if commit}
    {#key commit.id}<CommitDetail {commit} />{/key}
  {:else}
    <div class="empty">{t('history.selectCommit')}</div>
  {/if}
</div>

<style>
  .hm {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .top {
    display: flex;
    flex-direction: column;
    min-height: 0;
    flex: none;
  }
  .handle {
    height: 5px;
    flex: none;
    cursor: row-resize;
    background: var(--border);
    border-block: 2px solid var(--surface);
  }
  .handle:hover {
    background: var(--accent);
  }
  .bottom {
    flex: 1;
    display: flex;
    min-height: 0;
  }
</style>
