<script lang="ts">
  // Rebase onto another branch: the merge request's target moved (v0.7 → v0.8), so only this
  // branch's own commits are moved onto the new base. `git rebase --onto <new> <old>` leaves the
  // old base's commits behind, which a plain rebase or pull would drag along.
  import { onMount } from 'svelte';
  import { app, type RebaseOntoArg } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { api, type CommitInfo } from '$lib/api';
  import { forge, isSupported, mrWord, targetOf, errText } from '$lib/forge.svelte';
  import { relativeTime } from '$lib/utils';
  import Modal from './Modal.svelte';
  import Icon from './Icon.svelte';

  const arg = (app.dialogArg as RebaseOntoArg | null) ?? { onto: null };
  let st = $derived(app.status);
  let branch = $derived(st?.branch ?? '');
  let remote = $derived(forge.remote?.remote ?? app.remoteName);

  let onto = $state(arg.onto ?? '');
  let from = $state('');
  let ready = $state(false);
  let moving: CommitInfo[] = $state([]);
  let leftBehind: CommitInfo[] = $state([]);
  let previewError = $state('');
  let loadingPreview = $state(false);

  let refs = $derived(
    app.branches
      .filter((b) => !b.current && !b.name.endsWith('/HEAD'))
      .sort((a, b) => Number(b.remote) - Number(a.remote) || b.time - a.time)
      .map((b) => b.name),
  );

  /** The branch's own copy on the remote: the only upstream that may be force-pushed. */
  let ownUpstream = $derived(!!st?.upstream && st.upstream === `${remote}/${branch}`);
  let pushAfter = $state(true);

  /** "origin/v0.8" → "v0.8" when it is a branch of the merge request's remote. */
  let ontoName = $derived(onto.startsWith(`${remote}/`) ? onto.slice(remote.length + 1) : null);
  let openMr = $derived(forge.openMr);
  let word = $derived(mrWord(forge.remote?.kind));
  let canRetarget = $derived(
    !!openMr && !!forge.remote && isSupported(forge.remote.kind) && !!ontoName && ontoName !== openMr.targetBranch,
  );
  let retarget = $state(true);

  const remoteRef = (name: string | null | undefined) =>
    name && app.branches.some((b) => b.remote && b.name === `${remote}/${name}`) ? `${remote}/${name}` : null;

  async function guessFrom(): Promise<string> {
    const path = app.path;
    if (!path) return '';
    // Where the branch was started from: the open MR's target, the last MR target, then a guess.
    const known = remoteRef(forge.openMr?.targetBranch) ?? remoteRef(app.config.mrTargets[path]);
    if (known && known !== onto) return known;
    const guess = await api.guessBase(path, remote, onto ? [onto] : []).catch(() => null);
    return guess ?? '';
  }

  onMount(async () => {
    await app.fetch(true);
    await forge.refresh(true);
    from = await guessFrom();
    ready = true;
  });

  // Preview: which commits move, and which old-base commits are left behind.
  $effect(() => {
    const path = app.path;
    const o = onto.trim();
    const f = from.trim();
    void st?.headId;
    if (!ready || !path || !o) {
      moving = [];
      leftBehind = [];
      return;
    }
    let cancelled = false;
    loadingPreview = true;
    previewError = '';
    Promise.all([
      api.log(path, { refs: [f ? `${f}..HEAD` : `${o}..HEAD`], limit: 200 }),
      f ? api.log(path, { refs: [`${o}..${f}`], limit: 200 }) : Promise.resolve([]),
    ])
      .then(([m, l]) => {
        if (cancelled) return;
        moving = m;
        leftBehind = l;
      })
      .catch((e) => !cancelled && ((previewError = String(e)), (moving = []), (leftBehind = [])))
      .finally(() => !cancelled && (loadingPreview = false));
    return () => (cancelled = true);
  });

  let canRun = $derived(ready && !!onto.trim() && onto.trim() !== from.trim() && !previewError && !loadingPreview && moving.length > 0 && !app.busy);

  function close() {
    app.dialog = null;
  }

  async function go() {
    const path = app.path;
    const o = onto.trim();
    const f = from.trim() || null;
    const n = moving.length;
    const doPush = pushAfter && (ownUpstream || !st?.upstream);
    const force = ownUpstream;
    const doRetarget = canRetarget && retarget;
    const target = forge.remote;
    const mr = openMr;
    const newTarget = ontoName;
    close();
    if (!path || !(await app.rebaseOnto(o, f))) return;
    if (newTarget) app.config.mrTargets = { ...app.config.mrTargets, [path]: newTarget };
    if (doPush && !(await app.push(force))) return;
    if (doRetarget && target && mr && newTarget) {
      try {
        forge.openMr = await api.forgeRetargetMr(targetOf(target), mr.number, newTarget);
      } catch (e) {
        app.error(t('onto.retargetFailed', { mr: `${word.short} ${word.prefix}${mr.number}`, error: errText(e) }));
        return;
      }
    }
    app.toast(t('onto.done', { n, onto: o }), 'success');
    forge.refresh(true);
  }
</script>

<Modal title={t('onto.title', { branch })} onclose={close} width={660} center>
  <p class="m0 muted">{t('onto.intro')}</p>
  <div class="pick">
    <label class="field">
      <span>{t('onto.from')}</span>
      <input list="onto-refs" bind:value={from} spellcheck="false" placeholder={ready ? t('onto.fromNone') : t('common.loading')} />
    </label>
    <div class="arrow"><Icon name="arrow-right" /></div>
    <label class="field">
      <span>{t('onto.onto')}</span>
      <!-- svelte-ignore a11y_autofocus -->
      <input list="onto-refs" bind:value={onto} spellcheck="false" placeholder={`${remote}/…`} autofocus={!arg.onto} />
    </label>
    <datalist id="onto-refs">{#each refs as r (r)}<option value={r}></option>{/each}</datalist>
  </div>
  <small class="muted">{t('onto.fromHint')}</small>

  {#if !ready}
    <div class="muted">{t('onto.fetching')}</div>
  {:else if onto.trim() && onto.trim() === from.trim()}
    <div class="callout warn"><Icon name="alert" />{t('onto.same')}</div>
  {:else if previewError}
    <div class="callout bad"><Icon name="alert" />{previewError}</div>
  {:else if onto.trim()}
    <div class="box">
      <div class="hd">
        <Icon name="up" size={14} />{t('onto.moving', { n: moving.length, onto: onto.trim() })}
        <span class="tag mine">{t('onto.movingTag')}</span>
      </div>
      {#each moving.slice(0, 30) as c (c.id)}
        <div class="commit"><span class="grow ellipsis">{c.summary}</span><span class="muted">{c.author} · {relativeTime(c.time, app.config.lang)}</span><span class="sha mono">{c.shortId}</span></div>
      {:else}
        <div class="commit muted">{loadingPreview ? t('common.loading') : t('onto.nothing')}</div>
      {/each}
      {#if moving.length > 30}<div class="commit muted">{t('onto.more', { n: moving.length - 30 })}</div>{/if}
    </div>
    {#if leftBehind.length}
      <div class="box">
        <div class="hd"><Icon name="x" size={14} />{t('onto.leftBehind', { n: leftBehind.length, from: from.trim() })}<span class="tag out">{t('onto.leftTag')}</span></div>
        {#each leftBehind.slice(0, 8) as c (c.id)}
          <div class="commit muted"><span class="grow ellipsis">{c.summary}</span><span class="sha mono">{c.shortId}</span></div>
        {/each}
        {#if leftBehind.length > 8}<div class="commit muted">{t('onto.more', { n: leftBehind.length - 8 })}</div>{/if}
      </div>
    {/if}
    {#if moving.length > 40}
      <div class="callout warn"><Icon name="alert" />{t('onto.many', { n: moving.length })}</div>
    {/if}
    {#if st?.files.length}
      <div class="callout"><Icon name="info" />{app.config.autostash ? t('syncdlg.autostash', { n: st.files.length }) : t('syncdlg.noAutostash', { n: st.files.length })}</div>
    {/if}
  {/if}

  <div class="opts">
    {#if ownUpstream}
      <label class="row check"><input type="checkbox" bind:checked={pushAfter} />{t('onto.forceAfter', { upstream: st?.upstream ?? '' })}</label>
    {:else if !st?.upstream}
      <label class="row check"><input type="checkbox" bind:checked={pushAfter} />{t('mr.pushFirst', { branch })}</label>
    {/if}
    {#if canRetarget && openMr}
      <label class="row check">
        <input type="checkbox" bind:checked={retarget} />
        {t('onto.retarget', { mr: `${word.short} ${word.prefix}${openMr.number}`, from: openMr.targetBranch, to: ontoName ?? '' })}
      </label>
    {/if}
  </div>

  {#snippet footer()}
    <span class="grow muted hint mono ellipsis">git rebase {from.trim() ? `--onto ${onto.trim() || '…'} ${from.trim()}` : onto.trim() || '…'}</span>
    <button class="btn" onclick={close}>{t('common.cancel')}</button>
    <button class="btn primary" disabled={!canRun} onclick={go}><Icon name="branch" size={14} />{t('onto.run', { n: moving.length })}</button>
  {/snippet}
</Modal>

<style>
  .m0 {
    margin: 0;
  }
  .pick {
    display: grid;
    grid-template-columns: 1fr 28px 1fr;
    gap: 6px;
    align-items: end;
  }
  .arrow {
    display: flex;
    justify-content: center;
    padding-bottom: 8px;
    color: var(--muted);
  }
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
  .tag.mine {
    background: color-mix(in srgb, var(--success) 18%, transparent);
    color: var(--success);
  }
  .tag.out {
    background: color-mix(in srgb, var(--muted) 18%, transparent);
    color: var(--muted);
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
  .callout.bad {
    border-color: color-mix(in srgb, var(--danger) 45%, var(--border));
    background: color-mix(in srgb, var(--danger) 8%, var(--surface));
  }
  .opts {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .check {
    gap: 8px;
  }
  .hint {
    font-size: 11.5px;
    min-width: 0;
  }
  .grow {
    flex: 1;
  }
</style>
