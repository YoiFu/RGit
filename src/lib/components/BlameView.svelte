<script lang="ts">
  import { tick } from 'svelte';
  import { app } from '$lib/state.svelte';
  import { history } from '$lib/history.svelte';
  import { t } from '$lib/i18n';
  import { api, type BlameCommit, type BlameResult } from '$lib/api';
  import { fullDate, relativeTime } from '$lib/utils';
  import Icon from './Icon.svelte';

  interface Target {
    file: string;
    rev: string | null;
    line: number;
  }

  const ROW = 20;
  const OVERSCAN = 12;

  let target: Target = $state({ file: app.blame?.file ?? '', rev: app.blame?.rev ?? null, line: 1 });
  let stack: Target[] = $state([]);
  let data: BlameResult | null = $state(null);
  let loading = $state(false);
  let error = $state('');
  /** Index of the clicked line; its commit is highlighted and shown in the footer. */
  let selLine: number | null = $state(null);
  let viewport: HTMLDivElement | undefined = $state();
  let scrollTop = $state(0);
  let height = $state(600);

  $effect(() => {
    const path = app.path;
    const { file, rev, line } = target;
    const detect = app.config.blameDetectMoves;
    if (!path || !file) return;
    let cancelled = false;
    loading = true;
    error = '';
    api
      .blame(path, file, rev, detect)
      .then(async (r) => {
        if (cancelled) return;
        data = r;
        selLine = null;
        await tick();
        scrollToLine(line);
      })
      .catch((e) => {
        if (cancelled) return;
        data = null;
        error = String(e);
      })
      .finally(() => !cancelled && (loading = false));
    return () => (cancelled = true);
  });

  let lines = $derived((data as BlameResult | null)?.lines ?? []);
  let commits = $derived((data as BlameResult | null)?.commits ?? []);
  let selCommit = $derived(selLine !== null && lines[selLine] ? lines[selLine].commit : null);

  /** Position of each line inside its run of consecutive lines from the same commit. */
  let groupPos = $derived.by(() => {
    const pos = new Uint32Array(lines.length);
    for (let i = 1; i < lines.length; i++) pos[i] = lines[i].commit === lines[i - 1].commit ? pos[i - 1] + 1 : 0;
    return pos;
  });

  let timeRange = $derived.by(() => {
    let min = Infinity;
    let max = -Infinity;
    for (const c of commits) {
      if (c.uncommitted) continue;
      min = Math.min(min, c.time);
      max = Math.max(max, c.time);
    }
    return { min, max };
  });

  let start = $derived(Math.max(0, Math.floor(scrollTop / ROW) - OVERSCAN));
  let end = $derived(Math.min(lines.length, Math.ceil((scrollTop + height) / ROW) + OVERSCAN));
  let visible = $derived(lines.slice(start, end));
  let numWidth = $derived(String(lines.length).length);

  function ageColor(c: BlameCommit) {
    if (c.uncommitted) return 'var(--warning)';
    const { min, max } = timeRange;
    const ratio = max > min ? (c.time - min) / (max - min) : 1;
    return `color-mix(in srgb, var(--accent) ${Math.round(15 + ratio * 85)}%, transparent)`;
  }

  function scrollToLine(n: number) {
    if (!viewport) return;
    viewport.scrollTop = Math.max(0, (n - 1) * ROW - height / 3);
    scrollTop = viewport.scrollTop;
  }

  function topLine() {
    return Math.floor(scrollTop / ROW) + 1;
  }

  function lineFile(i: number) {
    return data ? data.paths[lines[i].path] : target.file;
  }

  function canGoBack(i: number) {
    const c = commits[lines[i]?.commit];
    return !!c && !c.uncommitted && !!c.previous;
  }

  /** Re-blames the file as it was just before the commit that last touched line `i`, so a
   * commit that only moved code can be stepped over to find who wrote it. */
  function blameBefore(i: number) {
    if (!canGoBack(i)) return;
    const l = lines[i];
    const c = commits[l.commit];
    const from = lineFile(i);
    const file = from === c.path ? (c.previousPath ?? from) : from;
    stack.push({ ...target, line: topLine() });
    target = { file, rev: c.previous, line: l.origLine };
  }

  function back() {
    const prev = stack.pop();
    if (prev) target = prev;
  }

  function close() {
    app.blame = null;
  }

  function showInHistory(c: BlameCommit) {
    close();
    history.revealCommit(c.id);
  }

  function setDetect(on: boolean) {
    target = { ...target, line: topLine() };
    app.config.blameDetectMoves = on;
  }

  function menu(e: MouseEvent, i: number) {
    selLine = i;
    const c = commits[lines[i].commit];
    app.openMenu(e, [
      { label: t('blame.before'), action: () => blameBefore(i), disabled: !canGoBack(i) },
      { label: t('blame.showInHistory'), action: () => showInHistory(c), disabled: c.uncommitted },
      { separator: true },
      { label: t('history.copySha'), action: () => app.copy(c.id), disabled: c.uncommitted },
    ]);
  }

  function onkeydown(e: KeyboardEvent) {
    if (app.menu) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if ((e.key === 'Backspace' || (e.altKey && e.key === 'ArrowLeft')) && stack.length) {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA') return;
      e.preventDefault();
      back();
    }
  }

  function authorOf(c: BlameCommit) {
    return c.uncommitted ? t('blame.notCommitted') : c.author;
  }
</script>

<svelte:window {onkeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onmousedown={(e) => e.target === e.currentTarget && close()}>
  <div class="panel" role="dialog" aria-modal="true" aria-label={t('blame.title')}>
    <header class="row" data-tour="blame-header">
      <button class="icon-btn" title={t('blame.back')} disabled={!stack.length} onclick={back}><Icon name="arrow-left" /></button>
      <Icon name="user" size={14} />
      <b>{t('blame.title')}</b>
      <span class="mono ellipsis path" title={target.file}>{target.file}</span>
      <span class="rev mono" title={target.rev ?? ''}>{target.rev ? '@ ' + target.rev.slice(0, 7) : t('blame.workingTree')}</span>
      {#if stack.length}<span class="muted depth">{t('blame.depth', { n: stack.length })}</span>{/if}
      <span class="grow"></span>
      {#if loading}<span class="muted">{t('blame.loading')}</span>{/if}
      <label class="row detect" title={t('blame.detectHint')}>
        <input type="checkbox" checked={app.config.blameDetectMoves} onchange={(e) => setDetect(e.currentTarget.checked)} />
        {t('blame.detect')}
      </label>
      <button class="icon-btn" title={t('common.close')} onclick={close}><Icon name="x" /></button>
    </header>

    {#if error}
      <div class="empty err">{error}</div>
    {:else if data && !lines.length}
      <div class="empty">{t('blame.empty')}</div>
    {/if}
    <div
      class="viewport mono"
      data-tour="blame-body"
      class:hidden={!!error}
      class:dim={loading}
      bind:this={viewport}
      bind:clientHeight={height}
      onscroll={(e) => (scrollTop = e.currentTarget.scrollTop)}>
      <div style:height="{lines.length * ROW}px" class="sizer">
        <div class="rows" style:transform="translateY({start * ROW}px)">
          {#each visible as l, k (start + k)}
            {@const i = start + k}
            {@const c = commits[l.commit]}
            {@const gp = groupPos[i]}
            {@const from = data!.paths[l.path]}
            <div class="line" class:first={gp === 0 && i > 0} class:sel={selCommit === l.commit} style:height="{ROW}px">
              <!-- svelte-ignore a11y_click_events_have_key_events -->
              <div class="gutter" style:--age={ageColor(c)} onclick={() => (selLine = i)} oncontextmenu={(e) => menu(e, i)}>
                {#if gp === 0}
                  <span class="sha" class:muted={c.uncommitted}>{c.uncommitted ? '·······' : c.id.slice(0, 7)}</span>
                  <span class="author ellipsis" title="{authorOf(c)} <{c.email}>">{authorOf(c)}</span>
                  {#if from !== target.file}<span class="moved" title={t('blame.movedFrom', { path: from })}>↪</span>{/if}
                  <span class="date muted" title={fullDate(c.time, app.config.lang)}>{relativeTime(c.time, app.config.lang)}</span>
                  {#if canGoBack(i)}
                    <button class="prev" title={t('blame.before')} onclick={(e) => (e.stopPropagation(), blameBefore(i))}><Icon name="history" size={12} /></button>
                  {/if}
                {:else if gp === 1 && !c.uncommitted}
                  <span class="summary ellipsis muted" title={c.summary}>{c.summary}</span>
                {:else if gp === 2 && from !== target.file}
                  <span class="summary ellipsis muted" title={from}>↪ {from}</span>
                {/if}
              </div>
              <span class="num" style:width="{numWidth + 2}ch">{i + 1}</span>
              <span class="code">{l.text}</span>
            </div>
          {/each}
        </div>
      </div>
    </div>

    {#if selLine !== null && lines[selLine]}
      {@const l = lines[selLine]}
      {@const c = commits[l.commit]}
      <footer class="row">
        <span class="bar" style:background={ageColor(c)}></span>
        <div class="grow info">
          <div class="ellipsis"><b>{c.uncommitted ? t('blame.notCommitted') : c.summary}</b></div>
          <div class="muted ellipsis small">
            {authorOf(c)}{#if !c.uncommitted} &lt;{c.email}&gt; · {fullDate(c.time, app.config.lang)} · <span class="mono">{c.id.slice(0, 10)}</span>{/if}
            · {t('blame.origin', { path: lineFile(selLine), line: l.origLine })}
          </div>
        </div>
        {#if !c.uncommitted}
          <button class="btn sm" onclick={() => app.copy(c.id)}><Icon name="copy" size={12} />{t('history.copySha')}</button>
          <button class="btn sm" onclick={() => showInHistory(c)}><Icon name="commit" size={12} />{t('blame.showInHistory')}</button>
        {/if}
        <button class="btn sm primary" disabled={!canGoBack(selLine)} onclick={() => selLine !== null && blameBefore(selLine)}>
          <Icon name="history" size={12} />{t('blame.before')}
        </button>
      </footer>
    {/if}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.45);
    z-index: 90;
    display: flex;
    padding: 24px;
  }
  .panel {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--bg-solid, var(--surface-solid, var(--surface)));
    border: 1px solid var(--border);
    border-radius: 10px;
    box-shadow: 0 20px 60px rgba(0, 0, 0, 0.45);
    overflow: hidden;
  }
  header {
    flex: none;
    height: 42px;
    padding: 0 10px;
    gap: 8px;
    border-bottom: 1px solid var(--border);
    background: var(--surface-solid, var(--surface));
    font-size: 12.5px;
  }
  header .path {
    min-width: 0;
    flex: 0 1 auto;
  }
  .rev {
    flex: none;
    font-size: 11px;
    padding: 1px 6px;
    border-radius: 4px;
    border: 1px solid var(--border);
    background: var(--surface2);
  }
  .depth {
    flex: none;
    font-size: 11px;
  }
  .detect {
    gap: 6px;
    color: var(--muted);
    cursor: pointer;
    white-space: nowrap;
  }
  .empty.err {
    color: var(--danger);
    white-space: pre-wrap;
  }
  .viewport {
    flex: 1;
    min-height: 0;
    overflow: auto;
    font-size: 12px;
  }
  .viewport.hidden {
    display: none;
  }
  .viewport.dim {
    opacity: 0.6;
  }
  .sizer {
    position: relative;
    min-width: 100%;
    width: max-content;
  }
  .line {
    display: flex;
    align-items: stretch;
    line-height: 20px;
    white-space: pre;
  }
  .line.first,
  .line.first .gutter {
    box-shadow: inset 0 1px 0 var(--border);
  }
  .line.sel {
    background: var(--selection);
  }
  .gutter {
    position: sticky;
    left: 0;
    z-index: 1;
    width: 300px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 6px 0 10px;
    background: var(--surface-solid, var(--surface));
    border-right: 1px solid var(--border);
    font-family: var(--sans, var(--font));
    font-size: 11.5px;
    cursor: pointer;
    overflow: hidden;
  }
  .gutter::before {
    content: '';
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 4px;
    background: var(--age);
  }
  .line.sel .gutter {
    background: linear-gradient(var(--selection), var(--selection)), var(--surface-solid, var(--surface));
  }
  .sha {
    font-family: var(--mono);
    font-size: 11px;
    color: var(--accent);
    flex: none;
  }
  .author {
    flex: 1;
    min-width: 0;
  }
  .moved {
    flex: none;
    color: var(--warning);
    font-weight: 700;
  }
  .date {
    flex: none;
    font-size: 11px;
  }
  .summary {
    flex: 1;
    min-width: 0;
    font-size: 11px;
  }
  .prev {
    flex: none;
    border: none;
    background: none;
    color: var(--muted);
    padding: 2px;
    border-radius: 4px;
    display: inline-flex;
    cursor: pointer;
    opacity: 0;
  }
  .gutter:hover .prev,
  .line.sel .prev {
    opacity: 1;
  }
  .prev:hover {
    color: var(--text);
    background: var(--surface2);
  }
  .num {
    flex: none;
    text-align: right;
    padding-right: 10px;
    color: var(--muted);
    user-select: none;
  }
  .code {
    padding-right: 16px;
    tab-size: 4;
    user-select: text;
  }
  footer {
    flex: none;
    gap: 8px;
    padding: 8px 12px;
    border-top: 1px solid var(--border);
    background: var(--surface-solid, var(--surface));
    font-size: 12px;
  }
  footer .bar {
    width: 4px;
    align-self: stretch;
    border-radius: 2px;
    flex: none;
  }
  .info {
    min-width: 0;
  }
  .small {
    font-size: 11.5px;
  }
</style>
