<script lang="ts">
  // Cherry-pick (copy commits from elsewhere onto the current branch) or revert (add a commit that
  // undoes one of this branch's commits). Shows the result as pictures and checks for conflicts first.
  import { app, type PickArg } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { api, type Prediction } from '$lib/api';
  import { relativeTime } from '$lib/utils';
  import Modal from './Modal.svelte';
  import Icon from './Icon.svelte';
  import BeforeAfter from './BeforeAfter.svelte';
  import type { MiniEdge, MiniRow } from './MiniGraph.svelte';

  const arg = app.dialogArg as PickArg;
  const revert = arg.mode === 'revert';
  // Oldest first, the order they are applied in.
  const commits = [...arg.commits].sort((a, b) => a.time - b.time);
  const first = commits[0];
  const isMerge = revert && first.parents.length > 1;

  let st = $derived(app.status);
  let branch = $derived(st?.branch ?? 'HEAD');
  let doCommit = $state(true);
  let recordOrigin = $state(false);
  let mainline = $state(1);
  let prediction: { status: Prediction['status']; files: string[] } | null = $state(null);
  let checking = $state(true);

  /** A branch name the commit is on, for the picture (from its labels in History). */
  const source = (() => {
    for (const c of commits) {
      const r = c.refs.map((x) => x.replace(/^HEAD -> /, '')).find((x) => !x.startsWith('tag: ') && x !== 'HEAD');
      if (r) return r.split('/').pop()!;
    }
    return t('pick.other');
  })();

  $effect(() => {
    const path = app.path;
    const m = mainline;
    if (!path) return;
    let cancelled = false;
    checking = true;
    const run = revert
      ? api.predictRevert(path, first.id, isMerge ? m : null).then((p) => [p])
      : api.predictPick(path, commits.map((c) => c.id));
    run
      .then((list) => {
        if (cancelled) return;
        const files = [...new Set(list.flatMap((p) => p.files))];
        const status = list.some((p) => p.status === 'conflicts') ? 'conflicts' : list.every((p) => p.status === 'clean') ? 'clean' : 'unknown';
        prediction = { status, files };
      })
      .catch(() => !cancelled && (prediction = { status: 'unknown', files: [] }))
      .finally(() => !cancelled && (checking = false));
    return () => (cancelled = true);
  });

  const k = Math.min(commits.length, 3);
  const yours = 'var(--success)';
  const other = '#bc8cff';
  const shortLabel = (s: string) => s.slice(0, 4);

  let pictures = $derived.by(() => {
    const me = branch.length > 14 ? t('pick.yours') : branch;
    if (revert) {
      const before: MiniRow[] = [{ name: me, color: yours, commits: [{ x: 0 }, { x: 1, mark: true, label: shortLabel(first.shortId) }, { x: 2 }, { x: 3, head: true }] }];
      const after: MiniRow[] = [
        { name: me, color: yours, commits: [{ x: 0 }, { x: 1, label: shortLabel(first.shortId) }, { x: 2 }, { x: 3 }, { x: 4, fresh: true, head: true, label: t('pick.undoLabel') }] },
      ];
      return { before, after, afterEdges: [] as MiniEdge[] };
    }
    const marks = Array.from({ length: k }, (_, i) => ({ x: i + 1, mark: true, label: i === 0 ? shortLabel(first.shortId) : undefined }));
    const before: MiniRow[] = [
      { name: source, color: other, commits: [{ x: 0 }, ...marks] },
      { name: me, color: yours, fork: { row: 0, x: 0 }, commits: [{ x: 1 }, { x: 2, head: true }] },
    ];
    const copies = Array.from({ length: k }, (_, i) => ({ x: 3 + i, fresh: true, head: i === k - 1, label: i === 0 ? t('pick.copyLabel') : undefined }));
    const after: MiniRow[] = [
      { name: source, color: other, commits: [{ x: 0 }, ...marks.map((m) => ({ ...m, mark: false }))] },
      { name: me, color: yours, fork: { row: 0, x: 0 }, commits: [{ x: 1 }, { x: 2 }, ...copies] },
    ];
    const afterEdges: MiniEdge[] = Array.from({ length: k }, (_, i) => [0, i + 1, 1, 3 + i, 'copy'] as MiniEdge);
    return { before, after, afterEdges };
  });

  let command = $derived(
    revert
      ? `git revert ${isMerge ? `-m ${mainline} ` : ''}${doCommit ? '' : '--no-commit '}${first.shortId}`
      : `git cherry-pick ${doCommit ? '' : '--no-commit '}${recordOrigin ? '-x ' : ''}${commits.map((c) => c.shortId).join(' ')}`,
  );

  function close() {
    app.dialog = null;
  }

  async function go() {
    const path = app.path;
    if (!path) return;
    const n = commits.length;
    const b = branch;
    close();
    const ok = revert
      ? await app.rewrite('revert', () => api.revertCommit(path, first.id, isMerge ? mainline : null, doCommit), t('pick.revertDone', { summary: first.summary }))
      : await app.rewrite('cherry-pick', () => api.cherryPick(path, commits.map((c) => c.id), doCommit, recordOrigin), t('pick.done', { n, branch: b }));
    if (ok && !doCommit) app.toast(t('pick.staged'), 'info', 6000);
  }

  const title = revert ? t('pick.revertTitle') : t('pick.title', { n: commits.length, branch: app.status?.branch ?? 'HEAD' });
</script>

<Modal {title} onclose={close} width={640} center>
  <div class="cards">
    {#each commits.slice(0, 5) as c (c.id)}
      <div class="card">
        <span class="av">{c.author.slice(0, 1).toUpperCase()}</span>
        <span class="grow">
          <b class="ellipsis">{c.summary}</b>
          <small class="mono">{c.shortId} · {c.author} · {relativeTime(c.time, app.config.lang)}</small>
        </span>
      </div>
    {/each}
    {#if commits.length > 5}<small class="muted">{t('onto.more', { n: commits.length - 5 })}</small>{/if}
  </div>

  <BeforeAfter
    before={pictures.before}
    after={pictures.after}
    afterEdges={pictures.afterEdges}
    {prediction}
    {checking}
    okText={revert ? t('pick.revertSafe') : ''} />

  {#if isMerge}
    <div class="field">
      <span>{t('pick.mainline')}</span>
      <label class="row check"><input type="radio" bind:group={mainline} value={1} />{t('pick.mainlineMerged', { sha: first.parents[1]?.slice(0, 7) ?? '' })}</label>
      <label class="row check"><input type="radio" bind:group={mainline} value={2} />{t('pick.mainlineTarget', { sha: first.parents[0]?.slice(0, 7) ?? '' })}</label>
    </div>
  {/if}

  <label class="row check"><input type="checkbox" bind:checked={doCommit} /><span>{t('pick.commitNow')}<small>{t('pick.commitNowHint')}</small></span></label>
  {#if !revert}
    <label class="row check"><input type="checkbox" bind:checked={recordOrigin} /><span>{t('pick.recordOrigin')}<small>{t('pick.recordOriginHint')}</small></span></label>
  {/if}

  {#snippet footer()}
    <span class="grow muted mono hint ellipsis">{command}</span>
    <button class="btn" onclick={close}>{t('common.cancel')}</button>
    <button class="btn primary" disabled={!!app.busy} onclick={go}>
      <Icon name={revert ? 'revert' : 'cherry'} size={14} />
      {prediction?.status === 'conflicts' ? t(revert ? 'pick.revertAnyway' : 'pick.anyway') : revert ? t('pick.revert') : t('pick.run', { n: commits.length })}
    </button>
  {/snippet}
</Modal>

<style>
  .cards {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .card {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg);
    min-width: 0;
  }
  .card .grow {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .card small {
    color: var(--muted);
    font-size: 11.5px;
  }
  .av {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 11px;
    font-weight: 700;
    color: #fff;
    background: var(--accent);
    flex: none;
  }
  .check {
    gap: 8px;
    align-items: flex-start;
  }
  .check input {
    width: auto;
    margin-top: 3px;
  }
  .check small {
    display: block;
    color: var(--muted);
    font-size: 11.5px;
  }
  .hint {
    font-size: 11.5px;
    min-width: 0;
  }
  .grow {
    flex: 1;
  }
</style>
