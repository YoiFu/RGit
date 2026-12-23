<script lang="ts">
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { history } from '$lib/history.svelte';
  import { commitMenu } from '$lib/menus';
  import { relativeTime } from '$lib/utils';
  import type { CommitInfo } from '$lib/api';
  import Icon from './Icon.svelte';
  import VirtualList from './VirtualList.svelte';
  import RefBadges from './RefBadges.svelte';

  let input = $state(app.historyFilter);
  let focused = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    input = app.historyFilter;
  });

  function onInput() {
    clearTimeout(timer);
    timer = setTimeout(() => (app.historyFilter = input), 300);
  }

  let suggestions = $derived.by(() => {
    const q = input.trim().toLowerCase();
    if (!q || q.includes(':') || q.length < 2) return [];
    const b = app.branches.filter((x) => x.name.toLowerCase().includes(q)).map((x) => ({ name: x.name, target: x.target, tag: false }));
    const tg = app.tags.filter((x) => x.name.toLowerCase().includes(q)).map((x) => ({ name: x.name, target: x.target, tag: true }));
    return [...b, ...tg].slice(0, 8);
  });

  async function jump(s: { name: string; target: string | null }) {
    focused = false;
    if (!s.target) return;
    input = '';
    app.historyFilter = '';
    await history.reload();
    if (!(await history.reveal(s.target))) {
      input = `ref:${s.name}`;
      app.historyFilter = input;
    }
  }

  let branchQuery = $state('');
  let bq = $derived(branchQuery.trim().toLowerCase());
  let local = $derived(
    app.branches.filter((b) => !b.remote && b.name.toLowerCase().includes(bq)).sort((a, b) => Number(b.current) - Number(a.current)),
  );
  let remote = $derived(app.branches.filter((b) => b.remote && b.name.toLowerCase().includes(bq)));
  let current = $derived(app.branches.find((b) => b.current) ?? null);

  function toggle(name: string) {
    if (history.hidden.has(name)) history.hidden.delete(name);
    else history.hidden.add(name);
  }
</script>

{#snippet commitRow(c: CommitInfo)}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="list-item crow" class:selected={history.selected === c.id} onclick={() => (history.selected = c.id)} oncontextmenu={(e) => commitMenu(e, c)}>
    <div class="grow c">
      <div class="ellipsis summary">{c.summary}</div>
      <div class="row meta">
        <span class="ellipsis">{c.author} • {relativeTime(c.time, app.config.lang)}</span>
        <span class="grow"></span>
        <RefBadges refs={c.refs} />
      </div>
    </div>
  </div>
{/snippet}

<div class="hist">
  <div class="search">
    <div class="sbox row" data-tour="history-search">
      <Icon name="search" size={14} />
      <input
        id="history-search"
        placeholder={t('history.search')}
        bind:value={input}
        oninput={onInput}
        onfocus={() => (focused = true)}
        onblur={() => setTimeout(() => (focused = false), 150)}
        onkeydown={(e) => {
          if (e.key === 'Enter') {
            clearTimeout(timer);
            app.historyFilter = input;
          } else if (e.key === 'Escape') {
            input = '';
            app.historyFilter = '';
          }
        }} />
      {#if input}<button class="icon-btn" onclick={() => ((input = ''), (app.historyFilter = ''))} aria-label="Clear"><Icon name="x" size={13} /></button>{/if}
    </div>
    {#if focused && suggestions.length}
      <div class="suggest">
        <div class="sec">{t('history.matches')}</div>
        {#each suggestions as s (s.name + s.tag)}
          <button class="list-item" onmousedown={(e) => (e.preventDefault(), jump(s))}>
            <Icon name={s.tag ? 'tag' : 'branch'} size={13} />
            <span class="ellipsis">{s.name}</span>
          </button>
        {/each}
      </div>
    {/if}
    <div class="row modes" data-tour="history-modes">
      <div class="segmented mode grow">
        <button class:on={!history.graphMode} onclick={() => (app.config.historyMode = 'list')}><Icon name="list" size={12} /> {t('history.list')}</button>
        <button class:on={history.graphMode} onclick={() => (app.config.historyMode = 'graph')}><Icon name="graph" size={12} /> {t('history.graph')}</button>
      </div>
      <button class="btn sm" title={t('history.currentTitle')} disabled={!app.status?.headId} onclick={() => history.revealHead()}>
        <Icon name="locate" size={13} />{t('history.current')}
      </button>
    </div>
  </div>

  {#if history.graphMode}
    <div class="branches" data-tour="history-branches">
      <div class="bfilter">
        <div class="sbox row">
          <Icon name="search" size={13} />
          <input placeholder={t('history.filterBranches')} bind:value={branchQuery} spellcheck="false" onkeydown={(e) => e.key === 'Escape' && (branchQuery = '')} />
          {#if branchQuery}<button class="icon-btn" onclick={() => (branchQuery = '')} aria-label="Clear"><Icon name="x" size={12} /></button>{/if}
        </div>
      </div>
      <div class="row bhead">
        <span class="grow ellipsis">{t('history.branches')}</span>
        <button class="btn ghost sm" title={t('history.onlyCurrentTitle')} disabled={!current} onclick={() => history.onlyCurrent()}>{t('history.onlyCurrent')}</button>
        <button class="btn ghost sm" onclick={() => [...local, ...remote].forEach((b) => history.hidden.delete(b.name))}>{t('history.showAll')}</button>
        <button class="btn ghost sm" onclick={() => [...local, ...remote].forEach((b) => history.hidden.add(b.name))}>{t('history.hideAll')}</button>
      </div>
      {#if !local.length && !remote.length}
        <div class="nob">{t('history.noBranches')}</div>
      {/if}
      {#each [{ label: t('branch.local'), list: local }, { label: t('branch.remote'), list: remote }] as group (group.label)}
        {#if group.list.length}
          <div class="sec">{group.label}</div>
          {#each group.list as b (b.name)}
            <label class="list-item bitem" class:off={history.hidden.has(b.name)}>
              <input type="checkbox" checked={!history.hidden.has(b.name)} onchange={() => toggle(b.name)} />
              <span class="ellipsis grow" class:current={b.current}>{b.name}</span>
              {#if b.current}<span class="head-badge">HEAD</span>{/if}
              {#if !b.remote && app.worktreeOf(b.name)}
                {@const wt = app.worktreeOf(b.name)!}
                <span class="badge wt" title={t('wt.inWorktree', { name: wt.path })}><Icon name="worktree" size={11} />{wt.name}</span>
              {/if}
              {#if b.target}
                <button class="icon-btn" title="Go to" onclick={(e) => (e.preventDefault(), history.reveal(b.target!))}><Icon name="chevron-right" size={13} /></button>
              {/if}
            </label>
          {/each}
        {/if}
      {/each}
    </div>
  {:else if history.commits.length}
    <div class="clist" data-tour="commit-list">
      <VirtualList items={history.commits} rowHeight={52} row={commitRow} onEnd={() => history.more()} bind:scrollTo={history.scrollTo} />
    </div>
  {:else}
    <div class="empty">{history.loading ? '' : t('history.empty')}</div>
  {/if}
</div>

<style>
  .clist {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .hist {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .search {
    position: relative;
    padding: 8px;
    border-bottom: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 8px;
    flex: none;
  }
  .sbox {
    gap: 4px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 0 4px 0 8px;
    background: var(--bg);
  }
  .sbox:focus-within {
    border-color: var(--accent);
  }
  .sbox :global(svg) {
    color: var(--muted);
  }
  .sbox input {
    border: none;
    box-shadow: none;
    padding: 6px 2px;
    background: transparent;
    font-size: 12px;
  }
  .mode {
    align-self: stretch;
  }
  .mode button {
    flex: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
  }
  .suggest {
    position: absolute;
    top: 44px;
    left: 8px;
    right: 8px;
    z-index: 20;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 12px 28px rgba(0, 0, 0, 0.35);
    padding: 4px 0;
  }
  .suggest button {
    width: 100%;
    border: none;
    background: transparent;
    text-align: left;
  }
  .sec {
    padding: 6px 12px 2px;
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    color: var(--muted);
    letter-spacing: 0.04em;
  }
  .crow {
    height: 52px;
    align-items: center;
    border-bottom: 1px solid color-mix(in srgb, var(--border) 50%, transparent);
  }
  .c {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .summary {
    font-weight: 500;
  }
  .meta {
    font-size: 11.5px;
    color: var(--muted);
    gap: 4px;
    overflow: hidden;
  }
  .branches {
    flex: 1;
    overflow: auto;
    padding-bottom: 8px;
  }
  .bhead {
    padding: 6px 6px 6px 12px;
    font-size: 12px;
    color: var(--muted);
    gap: 2px;
  }
  .bitem {
    cursor: pointer;
    height: 28px;
  }
  .bitem.off span {
    color: var(--muted);
    text-decoration: line-through;
  }
  .current {
    font-weight: 700;
  }
  .head-badge {
    flex: none;
    font-size: 10px;
    font-weight: 700;
    padding: 0 5px;
    border-radius: 8px;
    color: var(--accent);
    border: 1px solid var(--accent);
  }
  .modes {
    gap: 6px;
  }
  .bfilter {
    padding: 8px 8px 0;
  }
  .bfilter input {
    padding: 4px 2px;
  }
  .nob {
    padding: 8px 12px;
    font-size: 12px;
    color: var(--muted);
  }
</style>
