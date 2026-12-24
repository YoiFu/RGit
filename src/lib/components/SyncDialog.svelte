<script lang="ts">
  // Preview before "Sync": what came in from others and which of your commits get replayed on top.
  import { app, type SyncArg } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { api, type CommitInfo } from '$lib/api';
  import { relativeTime } from '$lib/utils';
  import Modal from './Modal.svelte';
  import Icon from './Icon.svelte';

  const arg = (app.dialogArg as SyncArg | null) ?? { push: true };
  let push = $state(arg.push);
  let hideNext = $state(false);
  let incoming: CommitInfo[] = $state([]);
  let outgoing: CommitInfo[] = $state([]);
  let loading = $state(true);

  let st = $derived(app.status);
  let upstream = $derived(st?.upstream ?? '');
  let uncommitted = $derived(st?.files.length ?? 0);

  $effect(() => {
    const path = app.path;
    if (!path || !upstream) {
      loading = false;
      return;
    }
    Promise.all([
      api.log(path, { refs: ['HEAD..@{u}'], limit: 50 }),
      api.log(path, { refs: ['@{u}..HEAD'], limit: 50 }),
    ])
      .then(([i, o]) => {
        incoming = i;
        outgoing = o;
      })
      .catch((e) => app.error(e))
      .finally(() => (loading = false));
  });

  function close() {
    app.dialog = null;
  }

  async function go() {
    if (hideNext) app.config.syncPreview = false;
    close();
    await app.runSync(push);
  }

  const initials = (name: string) =>
    name
      .split(/\s+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((w) => w[0]!.toUpperCase())
      .join('');
</script>

<Modal title={t('syncdlg.title', { branch: st?.branch ?? '', remote: app.remoteName })} onclose={close} width={620} center>
  {#if loading}
    <div class="muted">{t('common.loading')}</div>
  {:else}
    <div class="box">
      <div class="hd">
        <Icon name="down" size={14} />{t('syncdlg.incoming', { n: incoming.length, upstream })}
        <span class="tag in">{t('syncdlg.incomingTag')}</span>
      </div>
      {#each incoming as c (c.id)}
        <div class="commit">
          <span class="av">{initials(c.author)}</span><span class="grow ellipsis">{c.summary}</span>
          <span class="muted">{c.author} · {relativeTime(c.time, app.config.lang)}</span><span class="sha mono">{c.shortId}</span>
        </div>
      {:else}
        <div class="commit muted">{t('syncdlg.noIncoming')}</div>
      {/each}
    </div>
    <div class="box">
      <div class="hd">
        <Icon name="up" size={14} />{t('syncdlg.outgoing', { n: outgoing.length })}
        <span class="tag mine">{t('syncdlg.outgoingTag')}</span>
      </div>
      {#each outgoing as c (c.id)}
        <div class="commit">
          <span class="av mine">{initials(c.author)}</span><span class="grow ellipsis">{c.summary}</span>
          <span class="muted">{relativeTime(c.time, app.config.lang)}</span><span class="sha mono">{c.shortId}</span>
        </div>
      {:else}
        <div class="commit muted">{t('syncdlg.noOutgoing')}</div>
      {/each}
    </div>
    {#if uncommitted && app.config.autostash}
      <div class="callout"><Icon name="info" />{t('syncdlg.autostash', { n: uncommitted })}</div>
    {:else if uncommitted}
      <div class="callout warn"><Icon name="alert" />{t('syncdlg.noAutostash', { n: uncommitted })}</div>
    {/if}
    <label class="row check"><input type="checkbox" bind:checked={push} disabled={!outgoing.length} />{t('syncdlg.pushAfter')}</label>
    <label class="row check"><input type="checkbox" bind:checked={hideNext} />{t('syncdlg.dontShow')}</label>
  {/if}

  {#snippet footer()}
    <span class="grow muted hint mono">git pull --rebase{app.config.autostash ? ' --autostash' : ''}</span>
    <button class="btn" onclick={close}>{t('common.cancel')}</button>
    <button class="btn primary" disabled={loading} onclick={go}>
      <Icon name="refresh" size={14} />{push && outgoing.length ? t('sync.syncPush') : t('syncdlg.sync')}
    </button>
  {/snippet}
</Modal>

<style>
  .box {
    border: 1px solid var(--border);
    border-radius: 8px;
    overflow: hidden;
  }
  .hd {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    background: var(--surface2);
    font-size: 12px;
    font-weight: 600;
  }
  .tag {
    font-size: 10.5px;
    font-weight: 700;
    padding: 1px 6px;
    border-radius: 10px;
  }
  .tag.in {
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    color: var(--accent);
  }
  .tag.mine {
    background: color-mix(in srgb, var(--success) 18%, transparent);
    color: var(--success);
  }
  .commit {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px 12px;
    border-top: 1px solid var(--border);
    font-size: 12.5px;
    min-width: 0;
  }
  .commit .grow {
    flex: 1;
    min-width: 0;
  }
  .commit .muted {
    white-space: nowrap;
  }
  .sha {
    font-size: 11.5px;
    color: var(--muted);
  }
  .av {
    width: 20px;
    height: 20px;
    border-radius: 50%;
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 9px;
    font-weight: 700;
    color: #fff;
    background: var(--lane-1, #1f883d);
  }
  .av.mine {
    background: var(--accent);
    color: var(--accentText);
  }
  .callout {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 10px 12px;
    border-radius: 8px;
    border: 1px solid color-mix(in srgb, var(--accent) 40%, var(--border));
    background: color-mix(in srgb, var(--accent) 8%, var(--surface));
    font-size: 12.5px;
  }
  .callout.warn {
    border-color: color-mix(in srgb, var(--warning) 45%, var(--border));
    background: color-mix(in srgb, var(--warning) 9%, var(--surface));
  }
  .check {
    gap: 8px;
  }
  .hint {
    font-size: 11.5px;
  }
  .grow {
    flex: 1;
  }
</style>
