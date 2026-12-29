<script lang="ts">
  // Merge another branch into the current one. The list checks every branch for conflicts in the
  // background (git merge-tree, nothing on disk changes), the right side shows the result.
  import { onMount } from 'svelte';
  import { SvelteMap } from 'svelte/reactivity';
  import { app, type MergeArg } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { api, type MergeMode, type Prediction } from '$lib/api';
  import Modal from './Modal.svelte';
  import Icon from './Icon.svelte';
  import BeforeAfter from './BeforeAfter.svelte';
  import type { MiniEdge, MiniRow } from './MiniGraph.svelte';

  const arg = (app.dialogArg as MergeArg | null) ?? { branch: null };
  let current = $derived(app.status?.branch ?? 'HEAD');
  let filter = $state('');
  let selected: string | null = $state(arg.branch);
  let mode: MergeMode = $state(app.config.mergeMode);
  let message = $state('');
  let messageEdited = false;
  const preds = new SvelteMap<string, Prediction>();
  let fetched = $state(false);

  let candidates = $derived(
    app.branches
      .filter((b) => !b.current && !b.name.endsWith('/HEAD'))
      .sort((a, b) => b.time - a.time)
      .map((b) => b.name),
  );
  let shown = $derived(candidates.filter((n) => n.toLowerCase().includes(filter.trim().toLowerCase())));

  onMount(async () => {
    await app.fetch(true);
    fetched = true;
    // Check the chosen branch first, then the rest in the background, one at a time.
    const path = app.path;
    if (!path) return;
    const order = [...(selected ? [selected] : []), ...candidates.filter((n) => n !== selected)].slice(0, 60);
    for (const name of order) {
      if (app.dialog !== 'merge' || app.path !== path) return;
      try {
        preds.set(name, await api.predictMerge(path, name));
      } catch {
        preds.set(name, { status: 'unknown', files: [], commits: 0, fastForward: false });
      }
      if (!selected) {
        const p = preds.get(name)!;
        if (p.status !== 'nothing') selected = name;
      }
    }
  });

  let pred = $derived(selected ? preds.get(selected) : undefined);
  let shortName = $derived(selected ?? '');

  $effect(() => {
    const def = mode === 'squash' ? t('merge.squashMessage', { branch: shortName }) : t('merge.defaultMessage', { branch: shortName, current });
    if (!messageEdited) message = selected ? def : '';
  });

  /** A fast-forward really happens: chosen (or allowed) and nothing of ours to keep. */
  let ffHappens = $derived(mode === 'ff' && !!pred?.fastForward);

  let pictures = $derived.by(() => {
    const other = selected ? selected.split('/').pop()! : '…';
    const me = current.length > 14 ? t('pick.yours') : current;
    const oc = 'var(--accent)';
    const yc = 'var(--success)';
    const n = pred?.commits ?? 0;
    if (pred?.fastForward) {
      const before: MiniRow[] = [{ name: other, color: oc, commits: [{ x: 0, head: true, label: me }, { x: 1 }, { x: 2 }, { x: 3 }] }];
      if (ffHappens) return { before, after: [{ name: other, color: oc, commits: [{ x: 0 }, { x: 1 }, { x: 2 }, { x: 3, head: true, label: me }] }] as MiniRow[], afterEdges: [] as MiniEdge[] };
      const after: MiniRow[] = [
        { name: other, color: oc, commits: [{ x: 0 }, { x: 1 }, { x: 2 }, { x: 3 }] },
        { name: me, color: yc, fork: { row: 0, x: 0 }, commits: [{ x: 4, fresh: true, head: true, label: mode === 'squash' ? t('merge.nInOne', { n }) : t('merge.mergeLabel') }] },
      ];
      return { before, after, afterEdges: [[0, 3, 1, 4, mode === 'squash' ? 'copy' : undefined]] as MiniEdge[] };
    }
    const before: MiniRow[] = [
      { name: other, color: oc, commits: [{ x: 0 }, { x: 1 }, { x: 2 }, { x: 3 }] },
      { name: me, color: yc, fork: { row: 0, x: 0 }, commits: [{ x: 1 }, { x: 2, head: true }] },
    ];
    const after: MiniRow[] = [
      before[0],
      { name: me, color: yc, fork: { row: 0, x: 0 }, commits: [{ x: 1 }, { x: 2 }, { x: 4, fresh: true, head: true, label: mode === 'squash' ? t('merge.nInOne', { n }) : t('merge.mergeLabel') }] },
    ];
    return { before, after, afterEdges: [[0, 3, 1, 4, mode === 'squash' ? 'copy' : undefined]] as MiniEdge[] };
  });

  let canMerge = $derived(!!selected && !!pred && pred.status !== 'nothing' && !app.busy);
  let command = $derived(
    !selected ? 'git merge' : mode === 'squash' ? `git merge --squash ${selected}` : `git merge ${mode === 'ff' ? '--ff' : '--no-ff'} ${selected}`,
  );

  function choose(name: string) {
    if (preds.get(name)?.status === 'nothing') return;
    selected = name;
  }

  function close() {
    app.dialog = null;
  }

  async function go() {
    const path = app.path;
    const branch = selected;
    if (!path || !branch || !canMerge) return;
    app.config.mergeMode = mode;
    const msg = ffHappens ? '' : message;
    const cur = current;
    close();
    await app.rewrite('merge', () => api.mergeBranch(path, branch, mode, msg), t('merge.done', { branch, current: cur }));
  }

  function dot(name: string) {
    const p = preds.get(name);
    return !p ? 'wait' : p.status === 'clean' ? 'ok' : p.status === 'conflicts' ? 'warn' : p.status === 'nothing' ? 'none' : 'unknown';
  }
</script>

<Modal title={t('merge.title', { current })} onclose={close} width={860} center>
  <div class="picker">
    <div class="list">
      <!-- svelte-ignore a11y_autofocus -->
      <input bind:value={filter} placeholder={t('merge.filter')} spellcheck="false" autofocus />
      <div class="opts">
        {#each shown as name (name)}
          {@const p = preds.get(name)}
          <button class="opt" class:on={selected === name} class:faded={p?.status === 'nothing'} disabled={p?.status === 'nothing'} onclick={() => choose(name)}>
            <span class="dot {dot(name)}"></span>
            <span class="grow ellipsis">{name}</span>
            {#if p?.status === 'nothing'}<span class="badge">{t('merge.upToDate')}</span>
            {:else if p}<span class="badge">{t('merge.nNew', { n: p.commits })}</span>{/if}
          </button>
        {:else}
          <div class="muted empty">{t('mr.noMatch')}</div>
        {/each}
      </div>
      <div class="legend"><span class="dot ok"></span>{t('merge.legendClean')}<span class="dot warn"></span>{t('merge.legendConflicts')}</div>
    </div>

    <div class="right">
      {#if !selected}
        <div class="muted">{fetched ? t('merge.pick') : t('onto.fetching')}</div>
      {:else}
        <BeforeAfter
          before={pictures.before}
          after={pictures.after}
          afterEdges={pictures.afterEdges}
          prediction={pred ?? null}
          checking={!pred}
          okText={pred ? t('merge.okText', { n: pred.commits, branch: selected }) : ''} />
        <div class="segmented">
          <button class:on={mode === 'no-ff'} onclick={() => (mode = 'no-ff')}><Icon name="merge" size={13} />{t('merge.modeCommit')}</button>
          <button class:on={mode === 'ff'} onclick={() => (mode = 'ff')}>{t('merge.modeFf')}</button>
          <button class:on={mode === 'squash'} onclick={() => (mode = 'squash')}>{t('merge.modeSquash')}</button>
        </div>
        <small class="muted">
          {mode === 'no-ff' ? t('merge.hintCommit') : mode === 'squash' ? t('merge.hintSquash') : pred?.fastForward ? t('merge.hintFf') : t('merge.hintFfFallback')}
        </small>
        {#if !ffHappens}
          <label class="field"><span>{t('merge.message')}</span><input bind:value={message} oninput={() => (messageEdited = true)} spellcheck="false" /></label>
        {/if}
      {/if}
    </div>
  </div>

  {#snippet footer()}
    <span class="grow muted mono hint ellipsis">{command}</span>
    <button class="btn" onclick={close}>{t('common.cancel')}</button>
    <button class="btn primary" disabled={!canMerge} onclick={go}>
      <Icon name="merge" size={14} />{pred?.status === 'conflicts' ? t('merge.anyway') : t('merge.run')}
    </button>
  {/snippet}
</Modal>

<style>
  .picker {
    display: grid;
    grid-template-columns: 260px 1fr;
    gap: 16px;
    min-height: 340px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
    border-right: 1px solid var(--border);
    padding-right: 12px;
  }
  .opts {
    flex: 1;
    overflow: auto;
    max-height: 340px;
    display: flex;
    flex-direction: column;
  }
  .opt {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    border: none;
    border-radius: 5px;
    background: transparent;
    text-align: left;
    font-size: 12.5px;
    min-width: 0;
  }
  .opt:hover:not(:disabled) {
    background: var(--surface2);
  }
  .opt.on {
    background: color-mix(in srgb, var(--accent) 16%, transparent);
    box-shadow: inset 2px 0 var(--accent);
  }
  .opt.faded {
    opacity: 0.45;
    cursor: default;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .badge {
    font-size: 11px;
    padding: 1px 7px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--surface2);
    color: var(--muted);
    flex: none;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex: none;
    display: inline-block;
    background: var(--border);
  }
  .dot.ok {
    background: var(--success);
  }
  .dot.warn {
    background: var(--warning);
  }
  .dot.wait {
    background: transparent;
    border: 1.5px solid var(--muted);
  }
  .legend {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--muted);
    border-top: 1px solid var(--border);
    padding-top: 8px;
  }
  .legend .dot.warn {
    margin-left: 8px;
  }
  .empty {
    padding: 8px;
    font-size: 12px;
  }
  .right {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
  }
  .segmented {
    align-self: flex-start;
  }
  .segmented button {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 12px;
  }
  .hint {
    font-size: 11.5px;
    min-width: 0;
  }
</style>
