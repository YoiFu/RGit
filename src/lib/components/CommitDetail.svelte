<script lang="ts">
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { api, type CommitInfo, type FileChange, type FileDiff } from '$lib/api';
  import { basename, dirname, fullDate, relativeTime } from '$lib/utils';
  import DiffView from './DiffView.svelte';
  import DiffHeader from './DiffHeader.svelte';
  import RefBadges from './RefBadges.svelte';
  import Icon from './Icon.svelte';

  let { commit, compact = false }: { commit: CommitInfo; compact?: boolean } = $props();

  /** Splits a commit message into text and http(s) links, so linked tickets are clickable. */
  function linkify(text: string): { text: string; url?: string }[] {
    const parts: { text: string; url?: string }[] = [];
    const re = /https?:\/\/[^\s<>"'`]+/g;
    let last = 0;
    for (const m of text.matchAll(re)) {
      // Trailing punctuation usually ends the sentence, not the URL.
      const url = m[0].replace(/[.,;:!?)\]}]+$/, '');
      const at = m.index ?? 0;
      if (at > last) parts.push({ text: text.slice(last, at) });
      parts.push({ text: url, url });
      last = at + url.length;
    }
    if (last < text.length) parts.push({ text: text.slice(last) });
    return parts;
  }

  function openLink(e: MouseEvent, url: string) {
    e.preventDefault();
    api.openUrl(url).catch((err) => app.error(err));
  }

  const KIND_LETTER: Record<string, string> = { added: '+', modified: '•', deleted: '−', renamed: '→' };

  let files: FileChange[] = $state([]);
  let selected: FileChange | null = $state(null);
  let diff: FileDiff | null = $state(null);
  let loadingDiff = $state(false);

  $effect(() => {
    const path = app.path;
    const id = commit.id;
    if (!path) return;
    let cancelled = false;
    files = [];
    selected = null;
    diff = null;
    api
      .commitFiles(path, id)
      .then((f) => {
        if (cancelled) return;
        files = f;
        selected = f[0] ?? null;
      })
      .catch((e) => !cancelled && app.error(e));
    return () => (cancelled = true);
  });

  $effect(() => {
    const path = app.path;
    const f = selected;
    const ws = app.config.ignoreWs;
    if (!path || !f) return;
    let cancelled = false;
    loadingDiff = true;
    api
      .commitFileDiff(path, commit.id, f.path, f.oldPath, ws)
      .then((d) => !cancelled && (diff = d))
      .catch((e) => !cancelled && app.error(e))
      .finally(() => !cancelled && (loadingDiff = false));
    return () => (cancelled = true);
  });

  function openBlame(f: FileChange) {
    app.blame = { file: f.path, rev: commit.id };
  }

  function fileMenu(e: MouseEvent, f: FileChange) {
    app.openMenu(e, [
      {
        label: t('history.fileHistory'),
        action: () => {
          app.historyFilter = `path:"${f.path}"`;
        },
      },
      { label: t('blame.openAt'), action: () => openBlame(f), disabled: f.kind === 'deleted' },
      { label: t('changes.copyPath'), action: () => app.copy(f.path) },
    ]);
  }

  const MIN_FILES = 140;
  const MIN_DIFF = 240;
  let splitEl: HTMLDivElement | undefined = $state();
  let dragging = $state(false);

  function clampFilesWidth(w: number) {
    const total = splitEl?.clientWidth ?? Infinity;
    return Math.round(Math.max(MIN_FILES, Math.min(total - MIN_DIFF, w)));
  }

  function startResize(e: PointerEvent) {
    if (e.button !== 0 || !splitEl) return;
    e.preventDefault();
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    const left = splitEl.getBoundingClientRect().left;
    dragging = true;
    const move = (ev: PointerEvent) => (app.config.commitFilesWidth = clampFilesWidth(ev.clientX - left));
    const up = () => {
      dragging = false;
      el.removeEventListener('pointermove', move);
      el.removeEventListener('pointerup', up);
      el.removeEventListener('pointercancel', up);
    };
    el.addEventListener('pointermove', move);
    el.addEventListener('pointerup', up);
    el.addEventListener('pointercancel', up);
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const i = files.findIndex((f) => f === selected);
    const next = files[Math.max(0, Math.min(files.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)))];
    if (next) selected = next;
  }
</script>

<div class="detail" data-tour="commit-detail" class:compact>
  <div class="head">
    <div class="title">{commit.summary}</div>
    {#if commit.body}
      <pre class="body">{#each linkify(commit.body) as part}{#if part.url}<a
            href={part.url}
            title={part.url}
            onclick={(e) => openLink(e, part.url!)}>{part.text}</a>{:else}{part.text}{/if}{/each}</pre>
    {/if}
    <div class="row meta">
      <span class="avatar">{commit.author.slice(0, 1).toUpperCase()}</span>
      <span title={commit.email}><b>{commit.author}</b></span>
      <span class="muted" title={fullDate(commit.time, app.config.lang)}>{relativeTime(commit.time, app.config.lang)}</span>
      <button class="sha mono" title={t('history.copySha')} onclick={() => app.copy(commit.id)}><Icon name="copy" size={11} />{commit.shortId}</button>
      <span class="muted">{t('history.files', { n: files.length })}</span>
      <RefBadges refs={commit.refs} />
    </div>
  </div>
  <div class="split" class:dragging bind:this={splitEl}>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="files" style:width="{app.config.commitFilesWidth}px" tabindex="0" {onkeydown} role="listbox">
      {#each files as f (f.path + f.kind)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div
          class="list-item"
          class:selected={selected === f}
          role="option"
          aria-selected={selected === f}
          tabindex="-1"
          onclick={() => (selected = f)}
          oncontextmenu={(e) => fileMenu(e, f)}
          title={f.path}>
          <span class="ellipsis grow path">
            {#if dirname(f.path)}<span class="muted">{dirname(f.path)}/</span>{/if}{basename(f.path)}
          </span>
          <span class="kind {f.kind}">{KIND_LETTER[f.kind]}</span>
        </div>
      {/each}
    </div>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="resizer" title={t('history.resizeFiles')} onpointerdown={startResize} ondblclick={() => (app.config.commitFilesWidth = 260)}></div>
    <div class="diffpane">
      {#if selected}
        {@const f = selected}
        <DiffHeader path={f.path} oldPath={f.oldPath} onblame={f.kind === 'deleted' ? undefined : () => openBlame(f)} />
      {/if}
      <DiffView {diff} loading={loadingDiff} source={commit.id} />
    </div>
  </div>
</div>

<style>
  .detail {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
    min-width: 0;
  }
  .head {
    padding: 12px 16px;
    border-bottom: 1px solid var(--border);
    background: var(--surface);
    display: flex;
    flex-direction: column;
    gap: 8px;
    flex: none;
  }
  .compact .head {
    padding: 8px 12px;
    gap: 4px;
  }
  .title {
    font-size: 15px;
    font-weight: 600;
    user-select: text;
  }
  .compact .title {
    font-size: 13px;
  }
  .body {
    margin: 0;
    font-family: var(--font);
    white-space: pre-wrap;
    color: var(--muted);
    max-height: min(240px, 30vh);
    overflow: auto;
    user-select: text;
    overflow-wrap: anywhere;
  }
  .compact .body {
    font-size: 12px;
    max-height: min(160px, 22vh);
  }
  .body a {
    color: var(--accent);
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .meta {
    font-size: 12px;
    flex-wrap: wrap;
    gap: 10px;
  }
  .avatar {
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: var(--accent);
    color: var(--accentText);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 11px;
    font-weight: 700;
  }
  .sha {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    border: 1px solid var(--border);
    background: var(--surface2);
    border-radius: 4px;
    padding: 1px 6px;
    font-size: 11px;
  }
  .split {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  .files {
    flex: none;
    min-width: 0;
    max-width: calc(100% - 240px);
    overflow: auto;
    outline: none;
  }
  .resizer {
    width: 5px;
    margin-left: -2px;
    margin-right: -2px;
    flex: none;
    cursor: col-resize;
    position: relative;
    z-index: 2;
    background: linear-gradient(var(--border), var(--border)) center / 1px 100% no-repeat;
  }
  .resizer:hover,
  .dragging .resizer {
    background: var(--accent);
  }
  .dragging {
    cursor: col-resize;
    user-select: none;
  }
  .path {
    font-size: 12.5px;
  }
  .diffpane {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
</style>
