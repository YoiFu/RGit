<script lang="ts">
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { api } from '$lib/api';
  import { branchifyFinal, branchifyLive } from '$lib/utils';
  import Modal from './Modal.svelte';

  let start = (app.dialogArg as string | null) ?? null;
  let raw = $state('');
  let finalName = $derived(branchifyFinal(raw));
  // Case-insensitive: on Windows and macOS `Task-1` and `task-1` would clash on disk.
  let exists = $derived(app.branches.some((b) => !b.remote && b.name.toLowerCase() === finalName.toLowerCase()));
  let based = $derived(start ? (start.length === 40 ? start.slice(0, 7) : start) : (app.status?.branch ?? 'HEAD'));

  function oninput(e: Event) {
    const el = e.currentTarget as HTMLInputElement;
    const pos = el.selectionStart ?? el.value.length;
    const before = branchifyLive(el.value.slice(0, pos));
    raw = branchifyLive(el.value);
    el.value = raw;
    el.setSelectionRange(before.length, before.length);
  }

  async function submit() {
    const path = app.path;
    if (!path || !finalName || exists) return;
    const ok = await app.run('branch', () => api.branchCreate(path, finalName, start, true));
    if (ok) app.dialog = null;
    await app.refreshAll();
  }
</script>

<Modal title={t('branch.new')} onclose={() => (app.dialog = null)}>
  <form class="col" onsubmit={(e) => (e.preventDefault(), submit())}>
    <label class="field">
      <span>{t('branch.name')}</span>
      <!-- svelte-ignore a11y_autofocus -->
      <input value={raw} {oninput} placeholder="feature login page" autofocus spellcheck="false" />
    </label>
    {#if finalName}
      <div class="preview">
        {t('branch.preview')} <code class:bad={exists}>{finalName}</code>
      </div>
    {/if}
    <div class="muted">{t('branch.basedOn')} <b>{based}</b></div>
    <div class="row actions">
      <button type="button" class="btn" onclick={() => (app.dialog = null)}>{t('common.cancel')}</button>
      <button type="submit" class="btn primary" disabled={!finalName || exists || !!app.busy}>{t('branch.create')}</button>
    </div>
  </form>
</Modal>

<style>
  form {
    gap: 12px;
  }
  .preview {
    font-size: 12px;
    color: var(--muted);
  }
  code {
    font-family: var(--mono);
    color: var(--accent);
    background: var(--surface2);
    padding: 1px 6px;
    border-radius: 4px;
  }
  code.bad {
    color: var(--danger);
  }
  .actions {
    justify-content: flex-end;
  }
</style>
