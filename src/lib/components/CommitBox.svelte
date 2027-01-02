<script lang="ts">
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { relativeTime } from '$lib/utils';
  import Icon from './Icon.svelte';

  let st = $derived(app.status);
  let stagedCount = $derived(st?.staged.length ?? 0);
  let inMerge = $derived(!!st && st.state !== 'clean');
  let canCommit = $derived(
    !!st && !app.busy && app.draft.summary.trim().length > 0 && (stagedCount > 0 || app.draft.amend || inMerge) && !st.detached,
  );
  let canUndo = $derived(!!st && !st.unborn && !st.detached && !inMerge);

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey) && canCommit) {
      e.preventDefault();
      app.commit();
    }
  }

  let tick = $state(0);
  let lastText = $derived.by(() => {
    void tick;
    return app.lastCommit ? t('commit.last', { time: relativeTime(app.lastCommit.time, app.config.lang) }) : '';
  });
  $effect(() => {
    const id = setInterval(() => tick++, 30_000);
    return () => clearInterval(id);
  });
</script>

<div class="commit" data-tour="commit">
  {#if app.lastCommit && canUndo}
    <div class="last row">
      <Icon name="commit" size={14} />
      <span class="grow ellipsis">
        <span class="muted">{lastText}</span><br />{app.lastCommit.summary}
      </span>
      <button class="btn sm" onclick={() => app.undoCommit()}><Icon name="undo" size={12} />{t('commit.undo')}</button>
    </div>
  {/if}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="form" {onkeydown}>
    <input placeholder={t('commit.summary')} bind:value={app.draft.summary} maxlength="200" />
    <textarea placeholder={t('commit.description')} bind:value={app.draft.description} rows="3"></textarea>
    <div class="row opts">
      <label class="row grow">
        <input type="checkbox" bind:checked={() => app.draft.amend, (v) => app.setAmend(v)} disabled={!canUndo} />
        <span>{t('commit.amend')}</span>
      </label>
      {#if !app.lastCommit && canUndo}
        <button class="btn ghost sm" title={t('commit.undo')} onclick={() => app.undoCommit()}><Icon name="undo" size={12} />{t('commit.undo')}</button>
      {/if}
    </div>
    <button class="btn primary block" disabled={!canCommit} onclick={() => app.commit()} title="Ctrl+Enter">
      <span class="ellipsis">{#if app.draft.amend}{t('commit.amendTo')}{:else}{@html t('commit.to', { branch: `<b>${(st?.branch ?? '').replace(/[<>&]/g, '')}</b>` })}{/if}</span>
    </button>
    {#if st && !stagedCount && !app.draft.amend && !inMerge && st.unstaged.length}
      <div class="nostage">{t('commit.nothingStaged')}</div>
    {/if}
  </div>
</div>

<style>
  .commit {
    flex: none;
    border-top: 1px solid var(--border);
    background: var(--surface);
  }
  .form {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
  }
  .opts {
    font-size: 12px;
    color: var(--muted);
  }
  label {
    gap: 6px;
    cursor: pointer;
  }
  .form :global(.btn.block) {
    overflow: hidden;
  }
  .nostage {
    font-size: 11.5px;
    color: var(--muted);
    text-align: center;
    margin-top: -2px;
  }
  .last {
    padding: 8px 10px;
    border-bottom: 1px solid var(--border);
    font-size: 12px;
    line-height: 1.35;
  }
</style>
