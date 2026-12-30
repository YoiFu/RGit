<script lang="ts">
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { relativeTime } from '$lib/utils';
  import { mrWatch, newsText, type WatchedMr } from '$lib/mrwatch.svelte';
  import Popover from './Popover.svelte';
  import Icon from './Icon.svelte';

  let tick = $state(0);
  $effect(() => {
    const id = setInterval(() => tick++, 15_000);
    return () => clearInterval(id);
  });
  let checkedText = $derived.by(() => {
    void tick;
    if (mrWatch.checking) return t('mrw.checking');
    if (!mrWatch.checkedAt) return '';
    return t('mrw.checked', { time: relativeTime(mrWatch.checkedAt / 1000, app.config.lang) });
  });

  function ref(m: WatchedMr) {
    return `${m.project} ${m.kind === 'gitlab' ? '!' : '#'}${m.number}`;
  }

  function menu(e: MouseEvent, m: WatchedMr) {
    const muted = app.config.mrWatch.muted.includes(m.key);
    app.openMenu(e, [
      { label: t('mr.openInBrowser'), action: () => mrWatch.open(m) },
      { label: t('mr.copyLink'), action: () => app.copy(m.url) },
      { separator: true },
      { label: t('mrw.markRead'), action: () => mrWatch.read(m.key), disabled: !mrWatch.news[m.key] },
      { label: muted ? t('mrw.unmute') : t('mrw.mute'), action: () => mrWatch.toggleMute(m.key) },
    ]);
  }
</script>

{#snippet row(m: WatchedMr)}
  {@const news = mrWatch.news[m.key]}
  <button class="mr" class:unread={!!news} class:done={m.state !== 'open'} onclick={() => mrWatch.open(m)} oncontextmenu={(e) => menu(e, m)}>
    <span class="ndot" class:off={!news}></span>
    <span class="body">
      <span class="ttl">
        <span class="src" class:gh={m.kind === 'github'}>{m.kind === 'gitlab' ? 'GL' : 'GH'}</span>
        <span class="t ellipsis">{m.title}</span>
        {#if m.state === 'merged'}<span class="tag merged">{t('mrw.merged')}</span>
        {:else if m.state === 'closed'}<span class="tag closed">{t('mrw.closed')}</span>
        {:else if m.draft}<span class="tag">{t('mrw.draft')}</span>{/if}
        {#if app.config.mrWatch.muted.includes(m.key)}<span class="muted-ico" data-tip={t('mrw.mutedTip')}><Icon name="eye-off" size={12} /></span>{/if}
      </span>
      <span class="sub ellipsis">
        {ref(m)}{#if m.role === 'review'} · {t('mrw.by', { who: m.author })}{/if} · → {m.target}
      </span>
      {#if news}<span class="what">{newsText(news)}</span>{/if}
    </span>
    {#if m.state === 'open'}
      <span class="sig">
        {#if m.changesBy.length}
          <span class="bad" data-tip={t('mrw.tip.changes')}><Icon name="x" size={12} />{m.changesBy.length}</span>
        {:else}
          <span class:ok={m.approvedBy.length >= m.approvalsNeeded} data-tip={t('mrw.tip.approvals')}><Icon name="check" size={12} />{m.approvedBy.length}/{m.approvalsNeeded}</span>
        {/if}
        <span data-tip={t('mrw.tip.comments')}><Icon name="message" size={12} />{m.comments}</span>
        {#if m.conflicts}<span class="warn" data-tip={t('mrw.tip.conflicts')}><Icon name="alert" size={12} /></span>{/if}
        {#if m.pipeline === 'passed'}<span class="ok" data-tip={t('mrw.tip.passed')}><Icon name="circle-check" size={12} /></span>
        {:else if m.pipeline === 'failed'}<span class="bad" data-tip={t('mrw.tip.failed')}><Icon name="circle-x" size={12} /></span>
        {:else if m.pipeline === 'running'}<span class="warn" data-tip={t('mrw.tip.running')}><Icon name="clock" size={12} /></span>{/if}
      </span>
    {/if}
  </button>
{/snippet}

<Popover width={520} align="right">
  <div class="top">
    <Icon name="pr" />
    <b>{t('mrw.title')}</b>
    {#if mrWatch.demo}<span class="demo" data-tip={t('mrw.demoTip')}>{t('mrw.demo')}</span>{/if}
    <button class="icon-btn" data-tip={t('mrw.checkNow')} disabled={mrWatch.checking} onclick={() => mrWatch.check()}>
      <Icon name="refresh" size={14} class={mrWatch.checking ? 'spin' : ''} />
    </button>
    <button class="icon-btn" data-tip={t('settings.title')} onclick={() => app.openSettings('mrs')}><Icon name="settings" size={14} /></button>
  </div>

  <div class="list">
    {#if !app.config.mrWatch.enabled}
      <div class="empty"><b>{t('mrw.offTitle')}</b>{t('mrw.offText')}<button class="btn sm" onclick={() => app.openSettings('mrs')}>{t('mrw.openSettings')}</button></div>
    {:else if !mrWatch.checkedAt && mrWatch.checking}
      <div class="empty">{t('mrw.checking')}</div>
    {:else if !mrWatch.demo && !mrWatch.accounts.length}
      <div class="empty"><b>{t('mrw.noAccountTitle')}</b>{t('mrw.noAccountText')}<button class="btn sm primary" onclick={() => app.openSettings('accounts')}>{t('mrw.connect')}</button></div>
    {:else if mrWatch.failed && !mrWatch.items.length}
      <div class="empty"><b>{t('mrw.failedTitle')}</b>{#each Object.values(mrWatch.errors) as err (err)}<span class="err">{err}</span>{/each}<button class="btn sm" onclick={() => mrWatch.check()}>{t('mrw.retry')}</button></div>
    {:else if !mrWatch.mine.length && !mrWatch.toReview.length}
      <div class="empty"><Icon name="check" /><b>{t('mrw.clearTitle')}</b>{t('mrw.clearText')}</div>
    {:else}
      <div class="grp">{t('mrw.mine')} <span class="n">{mrWatch.inReview}</span></div>
      {#each mrWatch.mine as m (m.key)}{@render row(m)}{:else}<div class="none">{t('mrw.noneMine')}</div>{/each}
      <div class="grp">{t('mrw.toReview')} <span class="n">{mrWatch.forYou}</span></div>
      {#each mrWatch.toReview as m (m.key)}{@render row(m)}{:else}<div class="none">{t('mrw.noneReview')}</div>{/each}
    {/if}
  </div>

  <div class="foot">
    <span class:bad={mrWatch.failed} data-tip={mrWatch.failed ? Object.entries(mrWatch.errors).map(([h, e]) => `${h}: ${e}`).join('\n') : null}>{mrWatch.failed ? t('mrw.failedTitle') : checkedText}</span>
    <span class="grow"></span>
    {#if mrWatch.hasNews}<button class="link" onclick={() => mrWatch.readAll()}>{t('mrw.readAll')}</button>{/if}
  </div>
</Popover>

<style>
  .top {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    border-bottom: 1px solid var(--border);
  }
  .top b {
    flex: 1;
  }
  .demo {
    font-size: 10.5px;
    font-weight: 700;
    padding: 1px 7px;
    border-radius: 9px;
    background: color-mix(in srgb, var(--warning) 22%, transparent);
    color: var(--warning);
  }
  .list {
    overflow: auto;
    min-height: 0;
    padding-bottom: 4px;
  }
  .grp {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px 4px;
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--muted);
  }
  .grp .n {
    padding: 0 6px;
    border-radius: 9px;
    background: var(--surface2);
    color: var(--text);
  }
  .none {
    padding: 4px 12px 8px 31px;
    color: var(--muted);
    font-size: 12px;
  }
  .mr {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    width: 100%;
    padding: 7px 12px;
    border: none;
    background: transparent;
    text-align: left;
  }
  .mr:hover {
    background: var(--surface2);
  }
  .mr.done {
    opacity: 0.65;
  }
  .ndot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--accent);
    flex: none;
    margin-top: 5px;
  }
  .ndot.off {
    visibility: hidden;
  }
  .body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .ttl {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .unread .t {
    font-weight: 600;
  }
  .src {
    display: inline-flex;
    width: 15px;
    height: 15px;
    border-radius: 50%;
    align-items: center;
    justify-content: center;
    font-size: 7.5px;
    font-weight: 800;
    color: #fff;
    background: #e24329;
    flex: none;
  }
  .src.gh {
    background: #6e7681;
  }
  .tag {
    font-size: 10px;
    font-weight: 700;
    padding: 0 6px;
    line-height: 16px;
    border-radius: 9px;
    flex: none;
    border: 1px solid var(--border);
    background: var(--surface2);
    color: var(--muted);
  }
  .tag.merged {
    border-color: transparent;
    background: color-mix(in srgb, #8957e5 25%, transparent);
    color: #a371f7;
  }
  .tag.closed {
    border-color: transparent;
    background: color-mix(in srgb, var(--danger) 20%, transparent);
    color: var(--danger);
  }
  .muted-ico {
    display: inline-flex;
    color: var(--muted);
  }
  .sub {
    font-size: 11.5px;
    color: var(--muted);
  }
  .what {
    font-size: 12px;
    color: var(--accent);
  }
  .sig {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 11.5px;
    color: var(--muted);
    flex: none;
    margin-top: 2px;
  }
  .sig span {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }
  .ok {
    color: var(--success);
  }
  .bad {
    color: var(--danger);
  }
  .warn {
    color: var(--warning);
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 24px 16px;
    text-align: center;
    color: var(--muted);
  }
  .empty b {
    color: var(--text);
  }
  .err {
    font-size: 11.5px;
    color: var(--danger);
    word-break: break-word;
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    border-top: 1px solid var(--border);
    font-size: 11.5px;
    color: var(--muted);
  }
  .grow {
    flex: 1;
  }
  .link {
    border: none;
    background: none;
    padding: 0;
    color: var(--accent);
    font-size: 11.5px;
  }
</style>
