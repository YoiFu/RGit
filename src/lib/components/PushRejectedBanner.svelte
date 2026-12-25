<script lang="ts">
  // Shown after a push was refused because the remote has commits we don't have yet.
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { api } from '$lib/api';
  import Icon from './Icon.svelte';

  let st = $derived(app.status);
  let show = $derived(!!app.path && app.pushRejected === app.path);

  // After a rebase the remote still holds the old copies of our commits. Syncing would bring them
  // (and the old base) back, so offer a force push instead. A rebased commit keeps its author, author
  // time and message, which tells it apart from a colleague's new commit.
  let rewritten = $state(false);
  $effect(() => {
    const path = app.path;
    void st?.headId;
    rewritten = false;
    if (!show || !path || !st?.upstream) return;
    let cancelled = false;
    Promise.all([api.log(path, { refs: ['HEAD..@{u}'], limit: 200 }), api.log(path, { refs: ['@{u}..HEAD'], limit: 200 })])
      .then(([incoming, outgoing]) => {
        if (cancelled) return;
        const key = (c: { email: string; time: number; summary: string }) => `${c.email}\n${c.time}\n${c.summary}`;
        const mine = new Set(outgoing.map(key));
        rewritten = incoming.some((c) => mine.has(key(c)));
      })
      .catch(() => {});
    return () => (cancelled = true);
  });

  async function syncPush() {
    await app.fetch();
    await app.runSync(true);
  }

  async function showIncoming() {
    await app.fetch();
    app.dialogArg = { push: true };
    app.dialog = 'sync';
  }
</script>

{#if show}
  <div class="banner">
    <Icon name="alert" />
    <span class="grow">
      <strong>{t('rejected.title')}</strong>
      {rewritten ? t('rejected.rewritten', { upstream: st?.upstream ?? app.remoteName }) : t('rejected.text', { upstream: st?.upstream ?? app.remoteName, n: st?.ahead ?? 0 })}
    </span>
    {#if rewritten}
      <button class="btn sm primary" disabled={!!app.busy} onclick={() => app.forcePush()}><Icon name="up" size={12} />{t('onto.forcePushMenu')}</button>
    {:else}
      <button class="btn sm primary" disabled={!!app.busy} onclick={syncPush}><Icon name="refresh" size={12} />{t('sync.syncPush')}</button>
    {/if}
    <button class="btn sm" disabled={!!app.busy} onclick={showIncoming}>{t('rejected.show')}</button>
    <button class="icon-btn" aria-label={t('common.close')} onclick={() => (app.pushRejected = null)}><Icon name="x" size={14} /></button>
  </div>
{/if}

<style>
  .banner {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 14px;
    background: color-mix(in srgb, var(--warning) 14%, var(--bg));
    border-bottom: 1px solid color-mix(in srgb, var(--warning) 45%, var(--border));
    flex: none;
  }
  .banner > :global(svg) {
    color: var(--warning);
    flex: none;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
</style>
