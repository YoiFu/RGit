<script lang="ts">
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { history } from '$lib/history.svelte';
  import { computeGraph, type GraphRow } from '$lib/graph';
  import { commitMenu } from '$lib/menus';
  import { relativeTime } from '$lib/utils';
  import type { CommitInfo } from '$lib/api';
  import VirtualList from './VirtualList.svelte';
  import RefBadges from './RefBadges.svelte';

  const ROW = 30;
  const LANE = 16;
  const MAX_LANES = 24;

  let graph = $derived(history.filtered ? null : computeGraph(history.commits));
  let lanes = $derived(Math.min(graph?.width ?? 0, MAX_LANES));
  let gw = $derived(graph ? lanes * LANE + 8 : 0);
  let lanePalette = $derived(app.activeTheme.lanes.length || 1);
  let headId = $derived(app.status?.headId);

  const x = (j: number) => j * LANE + LANE / 2 + 4;
  const color = (c: number) => `var(--lane-${c % lanePalette})`;

  function segPath(s: GraphRow['segs'][number], col: number) {
    const mid = ROW / 2;
    if (s.type === 'through') return `M${x(s.from)} 0 V${ROW}`;
    if (s.type === 'in') {
      const xa = x(s.from);
      const xb = x(col);
      return xa === xb ? `M${xa} 0 V${mid}` : `M${xa} 0 C${xa} ${mid * 0.75} ${xb} ${mid * 0.25} ${xb} ${mid}`;
    }
    const xa = x(s.from);
    const xb = x(s.to);
    return xa === xb ? `M${xa} ${mid} V${ROW}` : `M${xa} ${mid} C${xa} ${mid + mid * 0.75} ${xb} ${mid + mid * 0.25} ${xb} ${ROW}`;
  }
</script>

{#snippet row(c: CommitInfo, i: number)}
  {@const g = graph?.rows[i]}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="grow-row" class:selected={history.selected === c.id} onclick={() => (history.selected = c.id)} oncontextmenu={(e) => commitMenu(e, c)}>
    {#if g}
      <svg width={gw} height={ROW} class="lanes">
        {#each g.segs as s, si (si)}
          {#if s.from < MAX_LANES && s.to < MAX_LANES}
            <path d={segPath(s, g.col)} stroke={color(s.color)} stroke-width="2" fill="none" />
          {/if}
        {/each}
        {#if g.col < MAX_LANES}
          {#if c.id === headId}
            <circle cx={x(g.col)} cy={ROW / 2} r="6" fill="var(--bg)" stroke={color(g.color)} stroke-width="2.5" />
            <circle cx={x(g.col)} cy={ROW / 2} r="2.5" fill={color(g.color)} />
          {:else if c.parents.length > 1}
            <circle cx={x(g.col)} cy={ROW / 2} r="4.5" fill="var(--bg)" stroke={color(g.color)} stroke-width="2.5" />
          {:else}
            <circle cx={x(g.col)} cy={ROW / 2} r="4.5" fill={color(g.color)} />
          {/if}
        {/if}
      </svg>
    {/if}
    <span class="refs"><RefBadges refs={c.refs} /></span>
    <span class="summary ellipsis grow">{c.summary}</span>
    <span class="author ellipsis">{c.author}</span>
    <span class="date">{relativeTime(c.time, app.config.lang)}</span>
    <span class="sha mono">{c.shortId}</span>
  </div>
{/snippet}

<div class="graph">
  {#if history.commits.length}
    <VirtualList items={history.commits} rowHeight={ROW} {row} onEnd={() => history.more()} bind:scrollTo={history.scrollTo} />
  {:else}
    <div class="empty">{history.loading ? '' : t('history.empty')}</div>
  {/if}
</div>

<style>
  .graph {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .grow-row {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 30px;
    padding-right: 12px;
    cursor: default;
    border-left: 2px solid transparent;
  }
  .grow-row:hover {
    background: color-mix(in srgb, var(--surface2) 60%, transparent);
  }
  .grow-row.selected {
    background: var(--selection);
    border-left-color: var(--accent);
  }
  .lanes {
    flex: none;
    overflow: visible;
  }
  .refs {
    display: inline-flex;
    gap: 4px;
    flex: none;
    max-width: 40%;
    overflow: hidden;
  }
  .refs:empty {
    display: none;
  }
  .summary {
    padding-left: 2px;
  }
  .author {
    width: 140px;
    color: var(--muted);
    font-size: 12px;
    flex: none;
  }
  .date {
    width: 110px;
    color: var(--muted);
    font-size: 12px;
    flex: none;
    text-align: right;
  }
  .sha {
    width: 64px;
    color: var(--muted);
    font-size: 11.5px;
    flex: none;
    text-align: right;
  }
</style>
