<script lang="ts">
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import Modal from './Modal.svelte';

  function answer(ok: boolean) {
    const s = app.confirmState;
    app.confirmState = null;
    s?.resolve(ok);
  }

  function promptAnswer(v: string | null) {
    const s = app.promptState;
    app.promptState = null;
    s?.resolve(v === null ? null : s.finalize ? s.finalize(v) : v);
  }

  function oninput(e: Event) {
    const s = app.promptState;
    if (!s) return;
    const el = e.currentTarget as HTMLInputElement;
    if (s.transform) {
      const pos = el.selectionStart ?? el.value.length;
      const before = s.transform(el.value.slice(0, pos));
      el.value = s.transform(el.value);
      el.setSelectionRange(before.length, before.length);
    }
    s.value = el.value;
  }
</script>

{#if app.confirmState}
  <Modal title="RGit" onclose={() => answer(false)} width={420}>
    <p>{app.confirmState.message}</p>
    {#snippet footer()}
      <button class="btn" onclick={() => answer(false)}>{t('common.cancel')}</button>
      <!-- svelte-ignore a11y_autofocus -->
      <button class="btn" class:danger={app.confirmState?.danger} class:primary={!app.confirmState?.danger} onclick={() => answer(true)} autofocus>
        {app.confirmState?.okLabel ?? t('common.ok')}
      </button>
    {/snippet}
  </Modal>
{/if}

{#if app.promptState}
  <Modal title={app.promptState.title} onclose={() => promptAnswer(null)} width={420}>
    <form onsubmit={(e) => (e.preventDefault(), promptAnswer(app.promptState?.value ?? ''))}>
      <!-- svelte-ignore a11y_autofocus -->
      <input value={app.promptState.value} placeholder={app.promptState.placeholder} {oninput} autofocus spellcheck="false" />
    </form>
    {#snippet footer()}
      <button class="btn" onclick={() => promptAnswer(null)}>{t('common.cancel')}</button>
      <button class="btn primary" onclick={() => promptAnswer(app.promptState?.value ?? '')}>{t('common.ok')}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  p {
    margin: 0;
    line-height: 1.5;
    white-space: pre-wrap;
  }
</style>
