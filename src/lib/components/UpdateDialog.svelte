<script lang="ts">
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { updater } from '$lib/update.svelte';
  import Modal from './Modal.svelte';
  import Icon from './Icon.svelte';

  let installing = $state(false);
  let version = $derived(updater.info?.version ?? '');

  function later() {
    updater.promptOpen = false;
  }

  async function install() {
    installing = true;
    await updater.installNow();
    installing = false;
  }
</script>

<Modal title={t('update.promptTitle')} onclose={later} width={460} center>
  <div class="big">
    <div class="ic"><Icon name="down" /></div>
    <div class="col">
      <div>{@html t('update.promptBody', { version: `<b class="ver">${version.replace(/[<>&]/g, '')}</b>` })}</div>
      {#if app.busy}
        <div class="callout warn"><Icon name="refresh" class="spin" size={14} /><span>{t('update.busy', { op: app.busy })}</span></div>
      {:else}
        <ol class="steps">
          <li>{t('update.step1')}</li>
          <li>{t('update.step2')}</li>
          <li>{t('update.step3')}</li>
        </ol>
        <div class="muted small">{t('update.safe')}</div>
      {/if}
    </div>
  </div>
  {#snippet footer()}
    {#if !app.busy}<span class="muted small grow">{t('update.laterHint')}</span>{/if}
    <button class="btn" onclick={later}>{t('update.later')}</button>
    <button class="btn primary" disabled={!!app.busy || installing} onclick={install}>{t('update.closeAndUpdate')}</button>
  {/snippet}
</Modal>

<style>
  .big {
    display: flex;
    gap: 14px;
    align-items: flex-start;
  }
  .ic {
    width: 40px;
    height: 40px;
    flex: none;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 18%, transparent);
  }
  .col {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }
  .col :global(.ver) {
    font-family: var(--mono);
    color: var(--accent);
  }
  .steps {
    margin: 0;
    padding-left: 18px;
    color: var(--muted);
  }
  .steps li {
    margin: 3px 0;
  }
  .small {
    font-size: 12px;
  }
  .grow {
    flex: 1;
    align-self: center;
  }
  .callout {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    padding: 8px 10px;
    border-radius: 6px;
    font-size: 12px;
    background: color-mix(in srgb, var(--warning) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--warning) 40%, transparent);
  }
</style>
