<script lang="ts">
  // Create a merge request (GitLab) / pull request (GitHub) in a centered popup.
  // Step "kind" (self-hosted server of unknown type) → "connect" (no token yet) → "form".
  import { onMount } from 'svelte';
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { api, type MrText, type ForgeAccount, type ForgeUser, type TargetInfo } from '$lib/api';
  import {
    forge,
    errText,
    isSupported,
    mrWord,
    targetOf,
    tokenPageUrl,
    cachedMembers,
    storeMembers,
    membersFresh,
    recheckSaved,
    TOKEN_INVALID,
  } from '$lib/forge.svelte';
  import Modal from './Modal.svelte';
  import Icon from './Icon.svelte';
  import PeoplePicker from './PeoplePicker.svelte';

  type Step = 'loading' | 'kind' | 'connect' | 'form';
  let step = $state<Step>('loading');
  let notice = $state('');

  let remote = $derived(forge.remote);
  let word = $derived(mrWord(remote?.kind));
  let st = $derived(app.status);
  let source = $derived(st?.branch ?? '');

  // ---------- kind ----------
  let chosenKind: 'gitlab' | 'github' = $state('gitlab');

  async function saveKind() {
    if (!remote) return;
    app.config.forgeHosts = { ...app.config.forgeHosts, [remote.host]: chosenKind };
    await forge.refresh(true);
    route();
  }

  // ---------- connect ----------
  let token = $state('');
  let reveal = $state(false);
  let verifying = $state(false);
  let account: ForgeAccount | null = $state(null);
  let connectError = $state('');
  let verifyTimer: ReturnType<typeof setTimeout> | undefined;

  function onToken() {
    account = null;
    connectError = '';
    clearTimeout(verifyTimer);
    if (token.trim().length >= 20) verifyTimer = setTimeout(verify, 500);
  }

  async function verify() {
    if (!remote || !token.trim() || verifying) return;
    verifying = true;
    connectError = '';
    try {
      const a = await api.forgeConnect(targetOf(remote), token);
      account = a;
      app.config.forgeAccounts = {
        ...app.config.forgeAccounts,
        [remote.host]: { kind: remote.kind, scheme: remote.scheme, username: a.user.username, name: a.user.name, expiresAt: a.expiresAt },
      };
      forge.remote = { ...remote, hasToken: true };
      forge.tokenInvalid = false;
    } catch (e) {
      connectError = errText(e);
    } finally {
      verifying = false;
    }
  }

  async function afterConnect() {
    token = '';
    notice = '';
    await forge.refresh(true);
    if (forge.openMr) {
      // The branch already has one: open it instead of creating a duplicate.
      api.openUrl(forge.openMr.url).catch(() => {});
      app.dialog = null;
      return;
    }
    step = 'form';
    loadForm();
  }

  // ---------- form ----------
  let me: ForgeUser | null = $state(null);
  let branches: string[] = $state([]);
  let target = $state('');
  let info: TargetInfo | null = $state(null);
  let title = $state('');
  let description = $state('');
  /** Set once the user types in a field: from then on it is never overwritten. */
  let titleEdited = false;
  let descEdited = false;
  let assignees: ForgeUser[] = $state([]);
  let reviewers: ForgeUser[] = $state([]);
  let members: ForgeUser[] = $state([]);
  let membersLoading: { loaded: number; total: number | null } | null = $state(null);
  let draft = $state(false);
  let removeSource = $state(app.config.mrDeleteSource);
  let squash = $state(app.config.mrSquash);
  let needsPush = $derived(!!st && (!st.upstream || st.ahead > 0));
  let pushFirst = $state(true);
  let creating = $state(false);
  let formError = $state('');
  let saved = $derived(remote ? (app.config.savedReviewers[remote.host] ?? []) : []);

  async function loadForm() {
    const path = app.path;
    if (!remote || !path) return;
    const ft = targetOf(remote);
    try {
      const a = await api.forgeAccount(ft);
      me = a.user;
      if (!assignees.length) assignees = [a.user];
    } catch (e) {
      if (String(e).includes(TOKEN_INVALID)) {
        notice = t('mr.tokenRejected');
        forge.tokenInvalid = true;
        step = 'connect';
        return;
      }
      formError = errText(e);
    }
    const project = forge.project ?? (await api.forgeProject(ft).catch(() => null));
    target = app.config.mrTargets[path] ?? project?.defaultBranch ?? forge.targetBranch ?? '';
    if (target === source) target = project?.defaultBranch && project.defaultBranch !== source ? project.defaultBranch : '';
    api.forgeBranches(ft, '').then((b) => (branches = b.filter((x) => x !== source)), () => {});
    loadMembers();
    recheckSaved(remote.host, ft).catch(() => {});
  }

  async function loadMembers() {
    if (!remote) return;
    const ft = targetOf(remote);
    const cache = cachedMembers(remote.host, remote.project);
    if (cache) members = cache.users;
    if (membersFresh(cache)) return;
    const all: ForgeUser[] = [];
    membersLoading = { loaded: 0, total: null };
    try {
      let page: number | null = 1;
      for (let i = 0; page && i < 30; i++) {
        const res = await api.forgeMembers(ft, page);
        all.push(...res.users);
        membersLoading = { loaded: all.length, total: res.total };
        // Keep showing the cached list until the fresh one is complete enough to replace it.
        if (!cache || all.length >= cache.users.length) members = [...all];
        page = res.nextPage;
      }
      members = all;
      storeMembers(remote.host, remote.project, all);
    } catch {
      // Members are optional: people can still be picked from the saved list.
    } finally {
      membersLoading = null;
    }
  }

  // Compare with the target whenever it changes.
  $effect(() => {
    const path = app.path;
    const tgt = target.trim();
    const r = remote;
    void st?.headId;
    if (!path || !r || !tgt) {
      info = null;
      return;
    }
    let cancelled = false;
    api
      .targetInfo(path, r.remote, tgt)
      .then(async (i) => {
        if (cancelled) return;
        info = i;
        // Only this branch's own work: from the target, or from the branch it was started from.
        const base = i.targetExists ? `${r.remote}/${tgt}` : await api.guessBase(path, r.remote, []).catch(() => null);
        const text = await api.mrText(path, base).catch(() => null);
        if (cancelled) return;
        prefill(text);
      })
      .catch(() => !cancelled && (info = null));
    return () => (cancelled = true);
  });

  function humanize(branch: string): string {
    const last = branch.split('/').pop() ?? branch;
    const words = last.replace(/[-_]+/g, ' ').trim();
    return words ? words[0].toUpperCase() + words.slice(1) : branch;
  }

  /** Title = first line of the branch's commit message, description = the rest of it. */
  function prefill(text: MrText | null) {
    if (step !== 'form') return;
    if (!titleEdited) title = text?.title || humanize(source);
    if (!descEdited) description = text?.description ?? '';
  }

  let canCreate = $derived(
    step === 'form' && !creating && !!title.trim() && !!target.trim() && target.trim() !== source && !!source,
  );

  async function create() {
    const path = app.path;
    if (!remote || !path || !canCreate) return;
    creating = true;
    formError = '';
    try {
      if (needsPush && pushFirst) {
        const ok = await app.push();
        if (!ok) {
          formError = t('mr.pushFailed');
          return;
        }
      }
      const res = await api.forgeCreateMr(targetOf(remote), {
        source,
        target: target.trim(),
        title: title.trim(),
        description,
        draft,
        assignees,
        reviewers,
        removeSource: remote.kind === 'gitlab' && removeSource,
        squash: remote.kind === 'gitlab' && squash,
      });
      app.config.mrTargets = { ...app.config.mrTargets, [path]: target.trim() };
      app.config.mrDeleteSource = removeSource;
      app.config.mrSquash = squash;
      forge.openMr = res.mr;
      if (res.warnings.length) app.toast(res.warnings.join('\n'), 'error', 9000);
      if (app.config.mrOpenAfterCreate && res.mr.url) api.openUrl(res.mr.url).catch(() => {});
      app.dialog = null;
      forge.refresh(false);
    } catch (e) {
      if (String(e).includes(TOKEN_INVALID)) {
        notice = t('mr.tokenRejected');
        step = 'connect';
      } else formError = errText(e);
    } finally {
      creating = false;
    }
  }

  // ---------- routing ----------
  function route() {
    const r = forge.remote;
    if (!r) return (app.dialog = null);
    if (r.kind === 'unknown') return (step = 'kind');
    if (!isSupported(r.kind)) return (app.dialog = null);
    if (!r.hasToken || forge.tokenInvalid) {
      if (forge.tokenInvalid) notice = t('mr.tokenRejected');
      return (step = 'connect');
    }
    step = 'form';
    loadForm();
  }

  onMount(async () => {
    await forge.refresh(false);
    route();
  });

  function close() {
    app.dialog = null;
  }

  const kindName = (k: string | undefined) => (k === 'github' ? 'GitHub' : k === 'gitlab' ? 'GitLab' : (remote?.host ?? ''));
</script>

<Modal title={word.create} onclose={close} width={step === 'form' ? 700 : 600} center>
  <div class="top row">
    {#if remote}
      <span class="prov"><i class={remote.kind}>{remote.kind === 'github' ? 'GH' : remote.kind === 'gitlab' ? 'GL' : '?'}</i>{kindName(remote.kind)}</span>
      <span class="mono muted ellipsis">{remote.host} / {remote.project}</span>
    {/if}
    <span class="grow"></span>
    {#if step === 'connect' || step === 'form'}
      <span class="steps">
        <span class="st" class:on={step === 'connect'} class:done={step === 'form'}><b>1</b>{t('mr.stepConnect')}</span>
        <span class="line"></span>
        <span class="st" class:on={step === 'form'}><b>2</b>{t('mr.stepForm', { what: word.short })}</span>
      </span>
    {/if}
    {#if step === 'form' && me}<span class="badge">@{me.username}</span>{/if}
  </div>

  {#if step === 'loading'}
    <div class="muted">{t('common.loading')}</div>
  {:else if step === 'kind'}
    <p class="m0">{t('mr.kindQuestion', { host: remote?.host ?? '' })}</p>
    <div class="kinds">
      <label class="kind" class:on={chosenKind === 'gitlab'}><input type="radio" bind:group={chosenKind} value="gitlab" />GitLab</label>
      <label class="kind" class:on={chosenKind === 'github'}><input type="radio" bind:group={chosenKind} value="github" />GitHub Enterprise</label>
    </div>
    <small class="muted">{t('mr.kindHint')}</small>
  {:else if step === 'connect' && remote}
    {#if notice}<div class="callout bad"><Icon name="alert" />{notice}</div>{/if}
    <p class="m0">{t('mr.connectIntro', { host: remote.host })}</p>
    <ol class="how">
      <li>
        <button class="linkbtn" onclick={() => api.openUrl(tokenPageUrl(remote!.kind, remote!.host, remote!.scheme)).catch((e) => app.error(e))}>
          {t('mr.openTokenPage', { host: remote.host })} <Icon name="external" size={12} />
        </button>
        {t('mr.howPrefill')}
      </li>
      <li>{t('mr.howScope', { scope: remote.kind === 'github' ? 'repo' : 'api' })}</li>
      <li>{t('mr.howPaste')}</li>
    </ol>
    <label class="field">
      <span>{t('mr.token')}</span>
      <div class="row">
        <!-- svelte-ignore a11y_autofocus -->
        <input
          class="mono"
          type={reveal ? 'text' : 'password'}
          bind:value={token}
          oninput={onToken}
          onkeydown={(e) => e.key === 'Enter' && verify()}
          autofocus
          spellcheck="false"
          autocomplete="off"
          placeholder={remote.kind === 'github' ? 'ghp_… / github_pat_…' : 'glpat-…'} />
        <button class="icon-btn" aria-label={t('mr.showToken')} onclick={() => (reveal = !reveal)}><Icon name={reveal ? 'eye-off' : 'eye'} /></button>
      </div>
    </label>
    {#if verifying}
      <div class="callout"><span class="spin"><Icon name="refresh" size={14} /></span>{t('mr.verifying')}</div>
    {:else if account}
      <div class="callout ok">
        <Icon name="check" />
        <span>
          {t('mr.connectedAs')} <b>{account.user.name ?? account.user.username}</b> (@{account.user.username}).
          {#if account.scopes}{t('mr.scopes')}: <b>{account.scopes.join(', ')}</b>.{/if}
          {#if account.expiresAt}{t('mr.expires', { date: account.expiresAt })}{/if}
        </span>
      </div>
    {:else if connectError}
      <div class="callout bad"><Icon name="alert" />{connectError}</div>
    {/if}
    <small class="row muted"><Icon name="lock" size={13} />{t('mr.keychain')}</small>
  {:else if step === 'form'}
    <div class="branchpick">
      <label class="field">
        <span>{t('mr.from')}</span>
        <div class="ro"><Icon name="branch" size={14} /><span class="ellipsis">{source}</span></div>
      </label>
      <div class="arrow"><Icon name="arrow-right" /></div>
      <label class="field">
        <span>{t('mr.into')}</span>
        <input list="mr-branches" bind:value={target} spellcheck="false" placeholder={t('mr.intoPlaceholder')} />
        <datalist id="mr-branches">{#each branches as b (b)}<option value={b}></option>{/each}</datalist>
      </label>
    </div>
    <div class="summary">
      {#if target.trim() === source && source}
        <span class="bad">{t('mr.sameBranch')}</span>
      {:else if info?.targetExists}
        <span><b>{info.ahead ?? 0}</b> {t('mr.commits')}</span>
        <span><b>{info.files ?? 0}</b> {t('mr.filesChanged')}</span>
        <span class="ok">+{info.insertions ?? 0}</span><span class="bad">−{info.deletions ?? 0}</span>
        {#if (info.ahead ?? 0) > 1 && remote}
          <button class="linkbtn" onclick={() => app.openEditCommits(`${remote!.remote}/${target.trim()}`, `${remote!.remote}/${target.trim()}`)}>
            {t('edit.cleanUp', { n: info.ahead ?? 0 })}
          </button>
        {/if}
      {:else if target.trim()}
        <span class="muted">{t('mr.targetUnknown', { remote: remote?.remote ?? 'origin', target: target.trim() })}</span>
      {/if}
      <span class="grow"></span>
      {#if needsPush}
        <span class="warn"><Icon name="up" size={12} /> {st?.upstream ? t('mr.state.unpushed', { n: st?.ahead ?? 0 }) : t('mr.state.notPushed')}</span>
      {:else}
        <span class="ok"><Icon name="check" size={12} /> {t('mr.pushedOk')}</span>
      {/if}
    </div>
    {#if info?.targetExists && info.ahead === 0 && target.trim() !== source}
      <div class="callout warn"><Icon name="alert" />{t('mr.tip.nothing', { branch: source, target: target.trim() })}</div>
    {/if}
    <label class="field"><span>{t('mr.title')}</span><input bind:value={title} spellcheck="false" oninput={() => (titleEdited = true)} /></label>
    <label class="field"><span>{t('mr.description')}</span><textarea rows="5" bind:value={description} oninput={() => (descEdited = true)}></textarea></label>
    <div class="grid2">
      <div class="field">
        <span>{t('mr.assignee')}</span>
        <PeoplePicker bind:selected={assignees} {members} loading={membersLoading} {me} placeholder={t('mr.add')} />
      </div>
      <div class="field">
        <span>{t('mr.reviewers')}</span>
        <PeoplePicker bind:selected={reviewers} {members} {saved} loading={membersLoading} {me} placeholder={t('mr.searchPeople')} />
      </div>
    </div>
    <div class="row opts">
      {#if needsPush}<label class="row check"><input type="checkbox" bind:checked={pushFirst} />{t('mr.pushFirst', { branch: source })}</label>{/if}
      <label class="row check"><input type="checkbox" bind:checked={draft} />{t('mr.draft')}</label>
      {#if remote?.kind === 'gitlab'}
        <label class="row check"><input type="checkbox" bind:checked={removeSource} />{t('mr.deleteSource')}</label>
        <label class="row check"><input type="checkbox" bind:checked={squash} />{t('mr.squash')}</label>
      {/if}
    </div>
  {/if}

  {#snippet footer()}
    {#if step === 'form' && formError}
      <span class="grow err">{formError}</span>
    {:else if step === 'form'}
      <label class="grow row check muted small"><input type="checkbox" bind:checked={app.config.mrOpenAfterCreate} />{t('mr.openAfter')}</label>
    {:else}
      <span class="grow"></span>
    {/if}
    <button class="btn" onclick={close}>{t('common.cancel')}</button>
    {#if step === 'kind'}
      <button class="btn primary" onclick={saveKind}>{t('mr.continue')}<Icon name="chevron-right" size={14} /></button>
    {:else if step === 'connect'}
      {#if account}
        <button class="btn primary" onclick={afterConnect}>{t('mr.continue')}<Icon name="chevron-right" size={14} /></button>
      {:else}
        <button class="btn primary" disabled={!token.trim() || verifying} onclick={verify}>{t('mr.verify')}</button>
      {/if}
    {:else if step === 'form'}
      <button class="btn primary" disabled={!canCreate || (needsPush && !pushFirst && !st?.upstream)} onclick={create}>
        {#if creating}<span class="spin"><Icon name="refresh" size={14} /></span>{:else}<Icon name="merge" size={14} />{/if}{word.create}
      </button>
    {/if}
  {/snippet}
</Modal>

<style>
  .top {
    gap: 8px;
    margin-top: -2px;
    min-width: 0;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .m0 {
    margin: 0;
  }
  .prov {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 600;
    padding: 2px 9px 2px 3px;
    border-radius: 20px;
    background: var(--surface2);
    border: 1px solid var(--border);
    flex: none;
  }
  .prov i {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-style: normal;
    font-size: 8px;
    font-weight: 800;
    color: #fff;
    background: var(--muted);
  }
  .prov i.gitlab {
    background: #e24329;
  }
  .prov i.github {
    background: #6e7681;
  }
  .mono {
    font-size: 12px;
  }
  .badge {
    font-size: 11px;
    font-weight: 600;
    padding: 2px 8px;
    border-radius: 20px;
    border: 1px solid var(--border);
    background: var(--surface2);
    color: var(--muted);
  }
  .steps {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--muted);
    flex: none;
  }
  .st {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .st b {
    display: inline-flex;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    align-items: center;
    justify-content: center;
    font-size: 10px;
    border: 1px solid var(--border);
    background: var(--surface2);
  }
  .st.on {
    color: var(--text);
    font-weight: 600;
  }
  .st.on b {
    background: var(--accent);
    color: var(--accentText);
    border-color: transparent;
  }
  .st.done b {
    background: var(--success);
    color: #fff;
    border-color: transparent;
  }
  .line {
    width: 18px;
    height: 1px;
    background: var(--border);
  }
  .kinds {
    display: flex;
    gap: 10px;
  }
  .kind {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: 8px;
    cursor: pointer;
  }
  .kind.on {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 8%, transparent);
  }
  .kind input {
    width: auto;
    margin: 0;
  }
  .how {
    margin: 0;
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .linkbtn {
    border: none;
    background: none;
    padding: 0;
    color: var(--accent);
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .linkbtn:hover {
    text-decoration: underline;
  }
  .callout {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 10px 12px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--surface2);
    font-size: 12.5px;
  }
  .callout.ok {
    border-color: color-mix(in srgb, var(--success) 45%, var(--border));
    background: color-mix(in srgb, var(--success) 9%, var(--surface));
  }
  .callout.ok > :global(svg) {
    color: var(--success);
    flex: none;
  }
  .callout.bad {
    border-color: color-mix(in srgb, var(--danger) 45%, var(--border));
    background: color-mix(in srgb, var(--danger) 8%, var(--surface));
  }
  .callout.bad > :global(svg) {
    color: var(--danger);
    flex: none;
  }
  .callout.warn {
    border-color: color-mix(in srgb, var(--warning) 45%, var(--border));
    background: color-mix(in srgb, var(--warning) 9%, var(--surface));
  }
  .callout.warn > :global(svg) {
    color: var(--warning);
    flex: none;
  }
  .branchpick {
    display: grid;
    grid-template-columns: 1fr 28px 1fr;
    gap: 6px;
    align-items: end;
  }
  .ro {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    min-height: 32px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface2);
    color: var(--text);
    min-width: 0;
  }
  .ro :global(svg),
  .arrow {
    color: var(--muted);
  }
  .arrow {
    display: flex;
    justify-content: center;
    padding-bottom: 8px;
  }
  .summary {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px;
    font-size: 12px;
    color: var(--muted);
    padding: 8px 10px;
    border-radius: var(--radius);
    background: var(--surface2);
  }
  .summary b {
    color: var(--text);
  }
  .summary span {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }
  .ok {
    color: var(--success);
  }
  .bad,
  .err {
    color: var(--danger);
  }
  .warn {
    color: var(--warning);
  }
  .err {
    font-size: 12px;
  }
  .grid2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .opts {
    flex-wrap: wrap;
    gap: 18px;
  }
  .check {
    gap: 8px;
  }
  .small {
    font-size: 12px;
  }
  .spin {
    display: inline-flex;
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
