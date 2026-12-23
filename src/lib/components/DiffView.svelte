<script lang="ts">
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { api, type DiffHunk, type DiffLine, type FileDiff } from '$lib/api';
  import Icon from './Icon.svelte';

  let {
    diff,
    loading = false,
    selectable = false,
    selected = $bindable([]),
    hunkLabel = '',
    onhunk,
    source = null,
  }: {
    diff: FileDiff | null;
    loading?: boolean;
    /** When set, changed lines can be selected by clicking or dragging over the line numbers. */
    selectable?: boolean;
    selected?: DiffLine[];
    hunkLabel?: string;
    onhunk?: (h: DiffHunk) => void;
    /** Where the new side of the diff lives (`worktree`, `index` or a commit id); enables
     *  showing the unchanged lines around each hunk. */
    source?: string | null;
  } = $props();

  // ---------- surrounding lines ----------

  const STEP = 20;
  /** Lines of the new side, loaded on the first expand. */
  let fileLines = $state<string[] | null>(null);
  /** Per gap (before hunk 0, between hunks, after the last one): lines revealed from its top
   *  (below the previous hunk) and from its bottom (above the next hunk). */
  let gaps = $state<{ top: number; bottom: number }[]>([]);
  let loadingLines = false;
  /** Diff and source that `gaps` and `fileLines` were built for. Effects run after the new diff
   *  has rendered once, so until then they still describe the previous file. */
  let owner = $state.raw<{ diff: FileDiff | null; source: string | null }>({ diff: null, source: null });
  let fresh = $derived(owner.diff === diff && owner.source === source && !!diff && gaps.length === diff.hunks.length + 1);

  $effect(() => {
    const d = diff;
    const s = source;
    fileLines = null;
    gaps = d ? Array.from({ length: d.hunks.length + 1 }, () => ({ top: 0, bottom: 0 })) : [];
    owner = { diff: d, source: s };
  });

  /** Added or deleted files are shown whole; truncated diffs have unknown hunk positions. */
  let canExpand = $derived(
    !!source && !!diff && !diff.truncated && !diff.binary && !diff.image && diff.hunks.length > 0 && !diff.hunks.some((h) => h.oldStart === 0 || h.newStart === 0),
  );

  /** First and last new-side line numbers a hunk covers. */
  function span(h: DiffHunk): { first: number; last: number } {
    const ns = h.lines.map((l) => l.new).filter((n): n is number => n !== null);
    if (ns.length) return { first: Math.min(...ns), last: Math.max(...ns) };
    return { first: h.newStart + 1, last: h.newStart };
  }

  /** Old minus new line number in the unchanged region next to a hunk. */
  function delta(h: DiffHunk, after: boolean): number {
    const both = h.lines.filter((l) => l.old !== null && l.new !== null);
    const l = after ? both.at(-1) : both[0];
    if (l) return l.old! - l.new!;
    return after ? h.oldStart + h.oldLines - (h.newStart + h.newLines) : h.oldStart - h.newStart;
  }

  interface Gap {
    start: number;
    end: number;
    delta: number;
    top: number[];
    bottom: number[];
    hidden: number;
  }

  let gapInfo = $derived.by((): Gap[] => {
    if (!diff || !canExpand || !fresh) return [];
    const hs = diff.hunks;
    const total = fileLines?.length ?? Infinity;
    return gaps.map((g, i) => {
      const start = i === 0 ? 1 : span(hs[i - 1]).last + 1;
      const end = i === hs.length ? total : span(hs[i]).first - 1;
      const size = Math.max(0, end - start + 1);
      const b = Math.min(g.bottom, size);
      const t = Math.min(g.top, size - b);
      const nums = (from: number, n: number) => Array.from({ length: Math.max(0, n) }, (_, k) => from + k);
      return {
        start,
        end,
        delta: i === hs.length ? delta(hs[i - 1], true) : delta(hs[i], false),
        top: nums(start, t),
        bottom: nums(end - b + 1, b),
        hidden: size - t - b,
      };
    });
  });

  const expanded = (i: number) => fresh && !!gaps[i] && !!gaps[i + 1] && (gaps[i].bottom > 0 || gaps[i + 1].top > 0);
  /** Whether there is anything around hunk `i` to show (the end of the file is unknown until loaded). */
  const hasAround = (i: number) => {
    const g = gapInfo;
    if (!g.length) return false;
    return g[i].end >= g[i].start || g[i + 1].end >= g[i + 1].start;
  };

  async function ensureLines(): Promise<boolean> {
    if (fileLines) return true;
    if (loadingLines || !diff || !source || !app.path) return false;
    loadingLines = true;
    const d = diff;
    try {
      const lines = await api.fileLines(app.path, d.path, source);
      if (d !== diff) return false;
      fileLines = lines;
      return true;
    } catch (e) {
      app.error(e);
      return false;
    } finally {
      loadingLines = false;
    }
  }

  async function toggle(i: number) {
    if (!fresh) return;
    if (expanded(i)) {
      gaps[i].bottom = 0;
      gaps[i + 1].top = 0;
      return;
    }
    if (!(await ensureLines())) return;
    gaps[i].bottom = STEP;
    gaps[i + 1].top = STEP;
  }

  function more(gi: number, side: 'top' | 'bottom', all = false) {
    gaps[gi][side] += all ? gapInfo[gi].hidden : STEP;
  }

  const lineText = (n: number) => fileLines?.[n - 1] ?? '';

  interface SplitRow {
    left: DiffLine | null;
    right: DiffLine | null;
  }

  function splitRows(h: DiffHunk): SplitRow[] {
    const rows: SplitRow[] = [];
    let dels: DiffLine[] = [];
    let adds: DiffLine[] = [];
    const flush = () => {
      const n = Math.max(dels.length, adds.length);
      for (let i = 0; i < n; i++) rows.push({ left: dels[i] ?? null, right: adds[i] ?? null });
      dels = [];
      adds = [];
    };
    for (const l of h.lines) {
      if (l.kind === 'del') dels.push(l);
      else if (l.kind === 'add') adds.push(l);
      else {
        flush();
        if (l.kind === 'ctx') rows.push({ left: l, right: l });
      }
    }
    flush();
    return rows;
  }

  let split = $derived(app.config.diffMode === 'split');

  const isChange = (l: DiffLine | null): l is DiffLine => !!l && (l.kind === 'add' || l.kind === 'del');

  // A new diff (file switched, or the file was staged) starts with an empty selection.
  $effect(() => {
    void diff;
    selected = [];
  });

  /** Changed lines in display order, for range selection. */
  let order = $derived(diff ? diff.hunks.flatMap((h) => h.lines.filter(isChange)) : []);
  let selSet = $derived(new Set(selected));
  const isSel = (l: DiffLine | null) => selectable && !!l && selSet.has(l);

  let anchor: DiffLine | null = null;
  let dragging = $state(false);
  let base: DiffLine[] = [];

  function range(a: DiffLine, b: DiffLine): DiffLine[] {
    let i = order.indexOf(a);
    let j = order.indexOf(b);
    if (i < 0 || j < 0) return [b];
    if (i > j) [i, j] = [j, i];
    return order.slice(i, j + 1);
  }

  function down(e: MouseEvent, l: DiffLine | null) {
    if (!selectable || !isChange(l) || e.button !== 0) return;
    e.preventDefault();
    if (e.shiftKey && anchor) {
      selected = [...new Set([...(e.ctrlKey || e.metaKey ? selected : []), ...range(anchor, l)])];
      return;
    }
    if (e.ctrlKey || e.metaKey) {
      selected = selSet.has(l) ? selected.filter((x) => x !== l) : [...selected, l];
      anchor = l;
      return;
    }
    anchor = l;
    base = [];
    selected = [l];
    dragging = true;
  }

  function enter(l: DiffLine | null) {
    if (!dragging || !anchor || !isChange(l)) return;
    selected = [...new Set([...base, ...range(anchor, l)])];
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && selected.length) {
      e.stopPropagation();
      selected = [];
    }
  }
</script>

<svelte:window onmouseup={() => (dragging = false)} />
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="diff" {onkeydown}>
  {#if loading && !diff}
    <div class="empty"></div>
  {:else if !diff}
    <div class="empty">{t('diff.selectFile')}</div>
  {:else if diff.image}
    <div class="images">
      {#if diff.oldImage}
        <figure class="del"><figcaption>{t('diff.before')}</figcaption><img src={diff.oldImage} alt="before" /></figure>
      {/if}
      {#if diff.newImage}
        <figure class="add"><figcaption>{t('diff.after')}</figcaption><img src={diff.newImage} alt="after" /></figure>
      {/if}
    </div>
  {:else if diff.binary}
    <div class="empty">{t('diff.binary')}</div>
  {:else if !diff.hunks.length}
    <div class="empty">{diff.oldPath ? t('diff.renamedOnly') : t('diff.noChanges')}</div>
  {:else}
    {#if diff.truncated}<div class="trunc">{t('diff.truncated')}</div>{/if}
    <div class="code" class:split class:selectable>
      {#each diff.hunks as h, hi (hi)}
        {@const above = gapInfo[hi]}
        <div class="hunk-header">
          {#if canExpand && hasAround(hi)}
            <button
              class="exp-btn"
              class:on={expanded(hi)}
              title={expanded(hi) ? t('diff.collapse') : t('diff.expand')}
              aria-label={expanded(hi) ? t('diff.collapse') : t('diff.expand')}
              aria-expanded={expanded(hi)}
              onclick={() => toggle(hi)}><Icon name={expanded(hi) ? 'chevron-down' : 'chevron-right'} size={14} /></button>
          {/if}
          <span class="grow">{h.header}</span>
          {#if selectable && onhunk && h.lines.some(isChange)}
            <button class="btn sm hunk-btn" disabled={!!app.busy} onclick={() => onhunk(h)}>{hunkLabel}</button>
          {/if}
        </div>
        {#if above?.bottom.length}
          {#if above.hidden > 0}{@render moreRow(hi, 'bottom', above.hidden, 'up')}{/if}
          {@render ctxLines(above.bottom, above.delta)}
        {/if}
        {#if split}
          {#each splitRows(h) as r, ri (ri)}
            <div class="srow">
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <span class="ln" class:pick={selectable && isChange(r.left)} onmousedown={(e) => down(e, r.left)} onmouseenter={() => enter(r.left)}>{r.left?.old ?? ''}</span>
              <span class="txt {r.left ? r.left.kind : 'none'}" class:sel={isSel(r.left) && r.left !== r.right}>{r.left?.text ?? ''}</span>
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <span class="ln" class:pick={selectable && isChange(r.right) && r.right !== r.left} onmousedown={(e) => r.right !== r.left && down(e, r.right)} onmouseenter={() => r.right !== r.left && enter(r.right)}>{r.right?.new ?? ''}</span>
              <span class="txt {r.right ? r.right.kind : 'none'}" class:sel={isSel(r.right) && r.left !== r.right}>{r.right?.text ?? ''}</span>
            </div>
          {/each}
        {:else}
          {#each h.lines as l, li (li)}
            {#if l.kind === 'eof'}
              <div class="line eof"><span class="ln"></span><span class="ln"></span><span class="txt">{l.text || '\\ No newline at end of file'}</span></div>
            {:else}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div class="line {l.kind}" class:sel={isSel(l)}>
                <span class="ln" class:pick={selectable && isChange(l)} onmousedown={(e) => down(e, l)} onmouseenter={() => enter(l)}>{l.old ?? ''}</span>
                <span class="ln" class:pick={selectable && isChange(l)} onmousedown={(e) => down(e, l)} onmouseenter={() => enter(l)}>{l.new ?? ''}</span>
                <span class="txt"><span class="sign">{l.kind === 'add' ? '+' : l.kind === 'del' ? '-' : ' '}</span>{l.text}</span>
              </div>
            {/if}
          {/each}
        {/if}
        {@const below = gapInfo[hi + 1]}
        {#if below?.top.length}
          {@render ctxLines(below.top, below.delta)}
          {#if below.hidden > 0}{@render moreRow(hi + 1, 'top', below.hidden, 'down')}{/if}
        {/if}
      {/each}
    </div>
  {/if}
</div>

{#snippet ctxLines(nums: number[], d: number)}
  {#each nums as n (n)}
    {#if split}
      <div class="srow exp">
        <span class="ln">{n + d}</span><span class="txt ctx">{lineText(n)}</span>
        <span class="ln">{n}</span><span class="txt ctx">{lineText(n)}</span>
      </div>
    {:else}
      <div class="line ctx exp">
        <span class="ln">{n + d}</span><span class="ln">{n}</span>
        <span class="txt"><span class="sign"> </span>{lineText(n)}</span>
      </div>
    {/if}
  {/each}
{/snippet}

{#snippet moreRow(gi: number, side: 'top' | 'bottom', hidden: number, dir: 'up' | 'down')}
  <div class="more">
    <button class="link-btn" onclick={() => more(gi, side)}>
      <Icon name={dir === 'up' ? 'up' : 'down'} size={12} />{t(dir === 'up' ? 'diff.moreAbove' : 'diff.moreBelow', { n: Math.min(STEP, hidden) })}
    </button>
    {#if hidden > STEP}
      <button class="link-btn" onclick={() => more(gi, side, true)}>{t('diff.showAll', { n: hidden })}</button>
    {/if}
  </div>
{/snippet}
<style>
  .diff {
    flex: 1;
    overflow: auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .code {
    font-family: var(--mono);
    font-size: 12px;
    line-height: 20px;
    min-width: fit-content;
    user-select: text;
  }
  .line {
    display: grid;
    grid-template-columns: 52px 52px 1fr;
  }
  .ln {
    text-align: right;
    padding: 0 8px;
    color: var(--muted);
    opacity: 0.7;
    user-select: none;
    border-right: 1px solid var(--border);
  }
  .txt {
    white-space: pre;
    padding: 0 12px;
    tab-size: 4;
  }
  .sign {
    display: inline-block;
    width: 14px;
    user-select: none;
    color: var(--muted);
  }
  .line.add,
  .txt.add {
    background: var(--addBg);
  }
  .line.add .sign {
    color: var(--addFg);
  }
  .line.del,
  .txt.del {
    background: var(--delBg);
  }
  .line.del .sign {
    color: var(--delFg);
  }
  .line.add .ln,
  .srow .ln:has(+ .txt.add) {
    background: color-mix(in srgb, var(--addFg) 18%, transparent);
  }
  .line.del .ln,
  .srow .ln:has(+ .txt.del) {
    background: color-mix(in srgb, var(--delFg) 18%, transparent);
  }
  .hunk-header {
    padding: 2px 12px;
    color: var(--muted);
    background: color-mix(in srgb, var(--accent) 8%, var(--surface));
    border-block: 1px solid var(--border);
    position: sticky;
    left: 0;
    white-space: pre;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .exp-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 18px;
    margin-left: -6px;
    padding: 0;
    border: 1px solid transparent;
    border-radius: 4px;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }
  .exp-btn:hover,
  .exp-btn.on {
    color: var(--text);
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    border-color: color-mix(in srgb, var(--accent) 35%, transparent);
  }
  .exp .txt,
  .exp .ln {
    background: color-mix(in srgb, var(--surface2) 55%, transparent);
  }
  .exp .ln {
    opacity: 0.55;
  }
  .more {
    position: sticky;
    left: 0;
    display: flex;
    gap: 14px;
    padding: 0 12px 0 64px;
    background: color-mix(in srgb, var(--accent) 5%, var(--surface));
    border-block: 1px dashed var(--border);
    font-family: var(--sans, inherit);
    font-size: 11.5px;
  }
  .link-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    border: none;
    background: none;
    padding: 0;
    color: var(--accent);
    cursor: pointer;
  }
  .link-btn:hover {
    text-decoration: underline;
  }
  .hunk-btn {
    padding: 0 8px;
    height: 20px;
    font-family: var(--sans, inherit);
    font-size: 11.5px;
  }
  .ln.pick {
    cursor: pointer;
    opacity: 1;
  }
  .ln.pick:hover {
    filter: brightness(1.3);
    box-shadow: inset 3px 0 0 color-mix(in srgb, var(--accent) 60%, transparent);
  }
  .line.sel .ln,
  .srow .ln:has(+ .txt.sel) {
    box-shadow: inset 3px 0 0 var(--accent);
    color: var(--text);
  }
  .line.sel .txt,
  .txt.sel {
    background: color-mix(in srgb, var(--accent) 22%, transparent);
    outline: 1px solid color-mix(in srgb, var(--accent) 35%, transparent);
    outline-offset: -1px;
  }
  .line.sel.add,
  .line.sel.del {
    background: transparent;
  }
  .line.sel.add .txt {
    background: color-mix(in srgb, var(--accent) 22%, var(--addBg));
  }
  .line.sel.del .txt {
    background: color-mix(in srgb, var(--accent) 22%, var(--delBg));
  }
  .eof .txt {
    color: var(--muted);
    font-style: italic;
  }
  .srow {
    display: grid;
    grid-template-columns: 52px minmax(0, 1fr) 52px minmax(0, 1fr);
  }
  .split {
    min-width: 0;
  }
  .srow .txt {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .srow .txt.none {
    background: repeating-linear-gradient(135deg, transparent 0 6px, color-mix(in srgb, var(--border) 40%, transparent) 6px 7px);
  }
  .srow .txt:nth-child(2) {
    border-right: 1px solid var(--border);
  }
  .trunc {
    padding: 6px 12px;
    background: color-mix(in srgb, var(--warning) 15%, var(--bg));
    color: var(--warning);
  }
  .images {
    display: flex;
    gap: 24px;
    padding: 24px;
    justify-content: center;
    flex-wrap: wrap;
  }
  figure {
    margin: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
  }
  figcaption {
    font-weight: 600;
  }
  .del figcaption {
    color: var(--delFg);
  }
  .add figcaption {
    color: var(--addFg);
  }
  img {
    min-width: 96px;
    max-width: min(480px, 40vw);
    max-height: 60vh;
    border: 2px solid var(--border);
    border-radius: 6px;
    background: repeating-conic-gradient(#8883 0 25%, transparent 0 50%) 0 0 / 16px 16px;
  }
  .del img {
    border-color: var(--delFg);
  }
  .add img {
    border-color: var(--addFg);
  }
</style>
