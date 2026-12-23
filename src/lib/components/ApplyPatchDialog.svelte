<script lang="ts">
  import { app, type ApplyPatchArg } from '$lib/state.svelte';
  import { api, type PatchApplyMode, type PatchCheck } from '$lib/api';
  import { t } from '$lib/i18n';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';

  const arg = app.dialogArg as ApplyPatchArg;
  const repo = app.path!;
  // Same order the backend reads them in (a numbered format-patch series).
  const names = arg.files.map((f) => f.split(/[\\/]/).pop() ?? f).sort((a, b) => a.toLowerCase().localeCompare(b.toLowerCase()));
  let stage = $state(false);
  let ignoreWs = $state(false);
  let result = $state<PatchCheck | null>(null);
  let error = $state('');
  let checking = $state(true);
  let seq = 0;

  let target = $derived(app.status?.branch ?? (app.status?.headId?.slice(0, 7) || 'HEAD'));
  let failed = $derived(result?.files.filter((f) => f.result === 'fail').length ?? 0);

  $effect(() => {
    const s = stage;
    const w = ignoreWs;
    const id = ++seq;
    checking = true;
    api
      .patchCheck(repo, arg.files, s, w)
      .then((r) => id === seq && ((result = r), (error = '')))
      .catch((e) => id === seq && ((result = null), (error = String(e))))
      .finally(() => id === seq && (checking = false));
  });

  const RESULT: Record<string, { cls: string; key: Parameters<typeof t>[0] }> = {
    ok: { cls: 'ok', key: 'patch.rOk' },
    applied: { cls: '', key: 'patch.rApplied' },
    merge: { cls: 'warn', key: 'patch.rMerge' },
    conflict: { cls: 'err', key: 'patch.rConflict' },
    fail: { cls: 'err', key: 'patch.rFail' },
  };
  const KIND: Record<string, string> = { added: 'A', deleted: 'D', modified: 'M', renamed: 'R' };

  let command = $derived.by(() => {
    const p = result && result.strip !== 1 ? ` -p${result.strip}` : '';
    const w = ignoreWs ? ' --ignore-whitespace' : '';
    if (result?.clean && stage) return `git apply --index${p}${w}`;
    if (result?.clean) return `git apply${p}${w}`;
    if (result?.applied) return `git apply -R${p}${w}`;
    if (result?.threeWay) return `git apply --3way${p}${w}`;
    return `git apply --check${stage ? ' --index' : ''}${p}${w}`;
  });

  async function run(mode: PatchApplyMode) {
    if (!result) return;
    let conflicts = false;
    const ok = await app.run('patch', async () => {
      conflicts = await api.patchApply(repo, arg.files, mode, result!.strip, result!.lf, ignoreWs);
    });
    if (!ok) return;
    if (conflicts) app.toast(t('patch.doneConflicts'), 'error', 7000);
    else if (mode === 'am') app.toast(t('patch.doneAm', { n: result.commits.length }), 'success');
    else if (mode === 'reverse') app.toast(t('patch.doneReverse'), 'success');
    else app.toast(t('patch.done'), 'success');
    app.dialog = null;
    app.tab = mode === 'am' ? 'history' : 'changes';
    await app.refreshAll();
  }
</script>

<Modal title={t('patch.title')} width={640} onclose={() => (app.dialog = null)}>
  <div class="row head">
    <Icon name="patch" size={16} />
    <span class="grow col0">
      <b class="ellipsis" title={arg.files.join('\n')}>{names.join(', ')}</b>
      <small class="muted">{t('patch.against', { repo: app.repo?.name ?? '', branch: target })}</small>
    </span>
  </div>

  <div class="row opts">
    <label class="row"><input type="checkbox" bind:checked={stage} />{t('patch.stage')}</label>
    <label class="row"><input type="checkbox" bind:checked={ignoreWs} />{t('patch.ignoreWs')}</label>
  </div>

  {#if checking && !result && !error}
    <div class="muted">{t('patch.checking')}</div>
  {:else if error}
    <div class="callout err"><Icon name="alert" size={14} /><span class="pre">{error}</span></div>
  {:else if result}
    {#if result.clean}
      <div class="callout ok"><Icon name="check" size={14} /><span>{t('patch.clean', { n: result.files.length, branch: target })}</span></div>
    {:else if result.applied}
      <div class="callout ok"><Icon name="check" size={14} /><span>{t('patch.alreadyApplied')}</span></div>
    {:else if result.threeWay}
      <div class="callout warn">
        <Icon name="alert" size={14} />
        <span>{result.conflicts ? t('patch.threeWayConflicts', { n: result.conflicts }) : t('patch.threeWay')}</span>
      </div>
    {:else}
      <div class="callout err"><Icon name="alert" size={14} /><span>{t('patch.cannot', { n: failed, total: result.files.length })}</span></div>
    {/if}
    {#if result.strip !== 1}<div class="muted small">{t('patch.strip', { p: result.strip })}</div>{/if}
    {#if result.lf}<div class="muted small">{t('patch.lf')}</div>{/if}

    {#if result.commits.length}
      <div class="section">{t('patch.commits', { n: result.commits.length })}</div>
      <div class="list">
        {#each result.commits as c, i (i)}
          <div class="row it">
            <Icon name="commit" size={14} />
            <span class="grow ellipsis">{c.subject}</span>
            <small class="muted ellipsis author">{c.author}</small>
          </div>
        {/each}
      </div>
    {/if}

    <div class="section">{t('patch.files', { n: result.files.length })}</div>
    <div class="list files" class:dim={checking}>
      {#each result.files as f (f.path)}
        {@const r = RESULT[f.result] ?? RESULT.fail}
        <div class="it">
          <div class="row">
            <span class="kind k-{f.kind}">{KIND[f.kind] ?? 'M'}</span>
            <span class="grow ellipsis mono" title={f.path}>{#if f.oldPath}{f.oldPath} → {/if}{f.path}</span>
            {#if f.additions !== null}<small class="add">+{f.additions}</small><small class="del">−{f.deletions}</small>{:else}<small class="muted">bin</small>{/if}
            <span class="badge {r.cls}">{t(r.key)}</span>
          </div>
          {#if f.message && f.result !== 'ok'}<div class="msg mono">{f.message}</div>{/if}
        </div>
      {/each}
    </div>
    {#if result.warnings.length}
      <details class="small muted">
        <summary>{t('patch.warnings', { n: result.warnings.length })}</summary>
        <div class="msg mono">{result.warnings.join('\n')}</div>
      </details>
    {/if}
    <div class="cmd">{command}</div>
  {/if}

  {#snippet footer()}
    <button class="btn" onclick={() => (app.dialog = null)}>{t('common.cancel')}</button>
    {#if result && !checking}
      {#if result.clean}
        {#if result.commits.length}
          <button class="btn" disabled={!!app.busy} onclick={() => run('am')}>{t('patch.applyAm', { n: result.commits.length })}</button>
        {/if}
        <button class="btn primary" disabled={!!app.busy} onclick={() => run(stage ? 'stage' : 'apply')}>{t('patch.apply')}</button>
      {:else if result.applied}
        <button class="btn danger" disabled={!!app.busy} onclick={() => run('reverse')}>{t('patch.reverse')}</button>
      {:else if result.threeWay}
        <button class="btn primary" disabled={!!app.busy} onclick={() => run('3way')}>{t('patch.apply3way')}</button>
      {/if}
    {/if}
  {/snippet}
</Modal>

<style>
  .head :global(svg) {
    color: var(--accent);
    flex: none;
  }
  .col0 {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .opts {
    gap: 16px;
    font-size: 12.5px;
  }
  .opts label {
    gap: 6px;
  }
  input[type='checkbox'] {
    width: 14px;
    height: 14px;
    margin: 0;
    flex: none;
  }
  .section {
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--muted);
    margin-bottom: -6px;
  }
  .list {
    border: 1px solid var(--border);
    border-radius: 8px;
    max-height: 260px;
    overflow: auto;
  }
  .files.dim {
    opacity: 0.6;
  }
  .it {
    padding: 6px 10px;
    border-bottom: 1px solid var(--border);
  }
  .it:last-child {
    border-bottom: none;
  }
  .it .row {
    gap: 8px;
  }
  .kind {
    flex: none;
    width: 16px;
    text-align: center;
    font-weight: 700;
    font-size: 11px;
    color: var(--warning);
  }
  .k-added {
    color: var(--success);
  }
  .k-deleted {
    color: var(--danger);
  }
  .k-renamed {
    color: var(--accent);
  }
  .mono {
    font-family: var(--mono);
    font-size: 12px;
  }
  .add {
    color: var(--success);
  }
  .del {
    color: var(--danger);
  }
  .author {
    max-width: 200px;
  }
  .msg {
    margin: 4px 0 0 24px;
    font-size: 11px;
    color: var(--danger);
    white-space: pre-wrap;
    word-break: break-word;
  }
  details .msg {
    color: var(--muted);
    margin-left: 0;
  }
  .pre {
    white-space: pre-wrap;
  }
  small {
    font-size: 11px;
  }
  .small {
    font-size: 11.5px;
  }
</style>
