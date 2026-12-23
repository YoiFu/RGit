<script lang="ts">
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { api, type DiffLine, type FileDiff } from '$lib/api';
  import DiffView from './DiffView.svelte';
  import DiffHeader from './DiffHeader.svelte';
  import Icon from './Icon.svelte';

  let staged = $derived(app.selectedStaged);
  let file = $derived((staged ? app.status?.staged : app.status?.unstaged)?.find((f) => f.path === app.selectedFile) ?? null);
  let diff: FileDiff | null = $state(null);
  let loading = $state(false);
  let selected: DiffLine[] = $state([]);
  const isMac = navigator.platform.toLowerCase().includes('mac');

  // The status object is replaced whenever the working tree changes, which re-runs this.
  $effect(() => {
    const path = app.path;
    const f = file;
    const s = staged;
    const ws = app.config.ignoreWs;
    void app.status;
    if (!path || !f) {
      diff = null;
      return;
    }
    let cancelled = false;
    loading = true;
    api
      .workingDiff(path, f.path, f.oldPath, ws, s)
      .then((d) => {
        if (cancelled) return;
        // Unchanged diffs keep their line objects so the line selection survives a refresh.
        if (JSON.stringify(d) !== JSON.stringify(diff)) diff = d;
      })
      .catch((e) => !cancelled && ((diff = null), app.error(e)))
      .finally(() => !cancelled && (loading = false));
    return () => (cancelled = true);
  });

  // Hunks and lines are staged by line number, which needs the full diff (hidden whitespace
  // changes shift hunks) of a plain text file.
  let canPick = $derived.by(() => {
    const d = diff as FileDiff | null;
    const f = file;
    return (
      !!f &&
      !!d &&
      d.path === f.path &&
      !d.binary &&
      !d.image &&
      !d.truncated &&
      d.hunks.length > 0 &&
      !f.oldPath &&
      ['modified', 'untracked', 'added', 'deleted'].includes(f.kind)
    );
  });
  let selectable = $derived(canPick && !app.config.ignoreWs);

  function canBlame(kind: string) {
    return kind !== 'untracked' && kind !== 'deleted';
  }

  function absPath(p: string) {
    const sep = app.path!.includes('\\') ? '\\' : '/';
    return app.path + sep + p.replaceAll('/', sep);
  }

  function apply(lines: DiffLine[]) {
    if (!file) return;
    app.stageLines(file, staged, lines.filter((l) => l.kind === 'add' || l.kind === 'del'));
  }
</script>

<div class="main">
  {#if file}
    <DiffHeader
      path={file.path}
      oldPath={file.oldPath}
      onblame={canBlame(file.kind) ? () => (app.blame = { file: file!.path, rev: null }) : undefined}>
      {#snippet actions()}
        {#if file.kind !== 'conflicted'}
          <button class="btn sm" disabled={!!app.busy} onclick={() => (staged ? app.unstage([file]) : app.stage([file]))}>
            {staged ? t('changes.unstageFile') : t('changes.stageFile')}
          </button>
        {/if}
        {#if file.kind !== 'deleted'}
          <button class="icon-btn" data-tip={t('common.openEditor')} data-tip-align="end" aria-label={t('common.openEditor')} onclick={() => app.openInEditor(absPath(file.path))}><Icon name="code" /></button>
        {/if}
      {/snippet}
    </DiffHeader>
    {#if canPick && app.config.ignoreWs}
      <div class="hint">{t('diff.wsNoPick')}</div>
    {:else if selectable}
      <div class="hint row" data-tour="diff-pick">
        {#if selected.length}
          <span class="grow">{t('diff.linesSelected', { n: selected.length })}</span>
          <button class="btn sm primary" disabled={!!app.busy} onclick={() => apply(selected)}>
            {staged ? t('diff.unstageLines') : t('diff.stageLines')}
          </button>
          <button class="btn sm ghost" onclick={() => (selected = [])}>{t('diff.clearSelection')}</button>
        {:else}
          <span class="grow">{t('diff.pickHint')}</span>
        {/if}
      </div>
    {/if}
    <DiffView
      {diff}
      {loading}
      {selectable}
      bind:selected
      source={staged ? 'index' : 'worktree'}
      hunkLabel={staged ? t('diff.unstageHunk') : t('diff.stageHunk')}
      onhunk={(h) => apply(h.lines)} />
  {:else}
    <div class="empty">
      <Icon name="check" size={40} />
      <h3>{t('changes.none')}</h3>
      <p>{t('changes.noneHint')}</p>
      <div class="row actions">
        <button class="btn" onclick={() => app.openInEditor()}><Icon name="code" size={14} />{t('common.openEditor')}</button>
        <button class="btn" onclick={() => app.openTerminal()}><Icon name="terminal" size={14} />{t('common.openTerminal')}</button>
        <button class="btn" onclick={() => app.reveal()}><Icon name="folder" size={14} />{isMac ? t('common.revealMac') : t('common.reveal')}</button>
      </div>
    </div>
  {/if}
</div>

<style>
  .main {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .hint {
    padding: 4px 12px;
    min-height: 32px;
    font-size: 12px;
    color: var(--muted);
    border-bottom: 1px solid var(--border);
    flex: none;
    gap: 6px;
  }
  h3 {
    margin: 4px 0 0;
    color: var(--text);
  }
  p {
    margin: 0;
  }
  .actions {
    margin-top: 12px;
  }
</style>
