<script lang="ts">
  // Settings → Accounts & reviewers: tokens per server and the saved reviewers list.
  import { app, type SavedReviewer } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { api } from '$lib/api';
  import { forge, errText, isSupported, targetOf, tokenPageUrl, checkReviewer, recheckSaved } from '$lib/forge.svelte';
  import Icon from './Icon.svelte';
  import { colorOf, initials } from './PeoplePicker.svelte';

  interface Row {
    host: string;
    kind: string;
    scheme: string;
    connected: boolean;
    username?: string;
    name?: string | null;
    expiresAt?: string | null;
  }

  let rows: Row[] = $derived.by(() => {
    const list: Row[] = Object.entries(app.config.forgeAccounts).map(([host, a]) => ({ host, ...a, connected: true }));
    const r = forge.remote;
    if (r && isSupported(r.kind) && !list.some((x) => x.host === r.host)) {
      list.push({ host: r.host, kind: r.kind, scheme: r.scheme, connected: false });
    }
    return list.sort((a, b) => a.host.localeCompare(b.host));
  });

  let testResult: Record<string, string> = $state({});
  let connecting: string | null = $state(null);
  let token = $state('');
  let connectError = $state('');
  let busy = $state(false);

  async function test(row: Row) {
    testResult[row.host] = '…';
    try {
      const a = await api.forgeAccount(targetOf(row));
      testResult[row.host] = `✓ @${a.user.username}`;
    } catch (e) {
      testResult[row.host] = `✕ ${errText(e)}`;
    }
  }

  async function remove(row: Row) {
    if (!(await app.confirm(t('accounts.confirmRemove', { host: row.host }), { danger: true }))) return;
    try {
      await api.forgeDisconnect(row.host);
      const { [row.host]: _, ...rest } = app.config.forgeAccounts;
      app.config.forgeAccounts = rest;
      delete testResult[row.host];
      await forge.refresh(true);
    } catch (e) {
      app.error(e);
    }
  }

  async function connect(row: Row) {
    busy = true;
    connectError = '';
    try {
      const a = await api.forgeConnect(targetOf(row), token);
      app.config.forgeAccounts = {
        ...app.config.forgeAccounts,
        [row.host]: { kind: row.kind, scheme: row.scheme, username: a.user.username, name: a.user.name, expiresAt: a.expiresAt },
      };
      connecting = null;
      token = '';
      await forge.refresh(true);
    } catch (e) {
      connectError = errText(e);
    } finally {
      busy = false;
    }
  }

  // ---------- saved reviewers ----------
  let host = $state(Object.keys(app.config.forgeAccounts)[0] ?? '');
  $effect(() => {
    if (!host && rows.some((r) => r.connected)) host = rows.find((r) => r.connected)!.host;
  });
  let account = $derived(app.config.forgeAccounts[host]);
  /** Access is checked against the open repository when it is on the same server. */
  let project = $derived(forge.remote && forge.remote.host === host ? forge.remote.project : '');
  let list: SavedReviewer[] = $derived(app.config.savedReviewers[host] ?? []);
  let query = $state('');
  let adding = $state(false);
  let addError = $state('');
  let checking = $state(false);

  const targetFor = () => ({ kind: account!.kind, host, scheme: account!.scheme, project });

  function save(next: SavedReviewer[]) {
    app.config.savedReviewers = { ...app.config.savedReviewers, [host]: next };
  }

  async function add() {
    const q = query.trim();
    if (!q || !account) return;
    if (list.some((e) => e.query.toLowerCase() === q.toLowerCase())) {
      addError = t('reviewer.duplicate');
      return;
    }
    adding = true;
    addError = '';
    try {
      const entry = await checkReviewer(targetFor(), q);
      if (entry.user && list.some((e) => e.user?.id === entry.user!.id)) {
        addError = t('reviewer.duplicate');
        return;
      }
      save([...list, entry]);
      query = '';
    } catch (e) {
      addError = errText(e);
    } finally {
      adding = false;
    }
  }

  function removeEntry(e: SavedReviewer) {
    save(list.filter((x) => x !== e));
  }

  async function useUsername(e: SavedReviewer) {
    const name = await app.prompt(t('reviewer.usernamePrompt', { email: e.query }), { placeholder: '@username' });
    if (!name?.trim() || !account) return;
    try {
      const fresh = await checkReviewer(targetFor(), name.trim());
      save(list.map((x) => (x === e ? fresh : x)));
    } catch (err) {
      app.error(errText(err));
    }
  }

  async function recheck() {
    if (!account) return;
    checking = true;
    await recheckSaved(host, targetFor(), true).catch((e) => app.error(errText(e)));
    checking = false;
  }

  function statusText(e: SavedReviewer): string {
    const where = e.project || project;
    if (e.status === 'member') return t('reviewer.memberOf', { project: where });
    if (e.status === 'no_access') return t('reviewer.noAccess', { project: where });
    if (e.status === 'not_found') return t('reviewer.notConfirmed');
    return t('reviewer.foundUnchecked');
  }
</script>

<div class="block">
  <strong>{t('accounts.title')}</strong>
  <div class="box">
    {#each rows as row (row.host)}
      <div class="acct">
        <span class="prov"><i class={row.kind}>{row.kind === 'github' ? 'GH' : 'GL'}</i>{row.kind === 'github' ? 'GitHub' : 'GitLab'}</span>
        <span class="who">
          <b>{row.host}</b>
          <small>
            {#if row.connected}@{row.username}{#if row.expiresAt} · {t('accounts.expires', { date: row.expiresAt })}{/if}{:else}{t('accounts.notConnected')}{/if}
            {#if testResult[row.host]} · {testResult[row.host]}{/if}
          </small>
        </span>
        {#if row.connected}
          <span class="ok small"><Icon name="check" size={12} />{t('accounts.connected')}</span>
          <button class="btn sm" onclick={() => test(row)}>{t('accounts.test')}</button>
          <button class="btn sm ghost" onclick={() => remove(row)}>{t('common.remove')}</button>
        {:else}
          <button class="btn sm" onclick={() => ((connecting = row.host), (token = ''), (connectError = ''))}>{t('accounts.connect')}</button>
        {/if}
      </div>
      {#if connecting === row.host}
        <div class="connect">
          <div class="row">
            <input class="mono" type="password" bind:value={token} placeholder={t('mr.token')} spellcheck="false" autocomplete="off" />
            <button class="btn sm primary" disabled={!token.trim() || busy} onclick={() => connect(row)}>{t('mr.verify')}</button>
            <button class="btn sm ghost" onclick={() => (connecting = null)}>{t('common.cancel')}</button>
          </div>
          <div class="row small">
            <button class="linkbtn" onclick={() => api.openUrl(tokenPageUrl(row.kind, row.host, row.scheme)).catch((e) => app.error(e))}>
              {t('mr.openTokenPage', { host: row.host })} <Icon name="external" size={12} />
            </button>
            {#if connectError}<span class="bad">{connectError}</span>{/if}
          </div>
        </div>
      {/if}
    {:else}
      <div class="acct muted">{t('accounts.none')}</div>
    {/each}
  </div>
  <small class="row muted"><Icon name="lock" size={13} />{t('mr.keychain')}</small>
</div>

<div class="block">
  <div class="row">
    <strong class="grow">{t('reviewer.title')}</strong>
    {#if Object.keys(app.config.forgeAccounts).length > 1}
      <span class="muted small">{t('reviewer.for')}</span>
      <select class="hostsel" bind:value={host}>
        {#each Object.keys(app.config.forgeAccounts) as h (h)}<option value={h}>{h}</option>{/each}
      </select>
    {/if}
  </div>
  {#if !account}
    <small class="muted">{t('reviewer.connectFirst')}</small>
  {:else}
    <div class="row">
      <input
        bind:value={query}
        placeholder={t('reviewer.placeholder')}
        spellcheck="false"
        onkeydown={(e) => e.key === 'Enter' && add()} />
      <button class="btn primary" disabled={!query.trim() || adding} onclick={add}>
        {#if adding}<span class="spin"><Icon name="refresh" size={14} /></span>{t('reviewer.checking')}{:else}<Icon name="plus" size={14} />{t('reviewer.add')}{/if}
      </button>
    </div>
    {#if addError}<small class="bad">{addError}</small>{/if}
    <small class="muted">{t('reviewer.hint')}</small>
    {#if list.length}
      <div class="box">
        {#each list as e (e.query)}
          <div class="acct">
            <span class="av" style:background={colorOf(e.user?.username ?? e.query)}>{e.user ? initials(e.user) : '?'}</span>
            <span class="who">
              <b>{e.user?.name ?? e.user?.username ?? e.query}</b>
              <small>
                {#if e.user}@{e.user.username}{/if}{#if e.query.includes('@') && !e.query.startsWith('@')}{e.user ? ' · ' : ''}{e.query}{/if}
                {#if e.status === 'not_found'} · {t('reviewer.notFoundHint')}{/if}
              </small>
            </span>
            <span
              class="small status"
              class:ok={e.status === 'member'}
              class:bad={e.status === 'no_access'}
              class:warn={e.status === 'not_found' || e.status === 'unknown'}>
              <Icon name={e.status === 'member' ? 'check' : e.status === 'no_access' ? 'lock' : 'help'} size={12} />{statusText(e)}
            </span>
            {#if e.status === 'not_found'}<button class="btn sm" onclick={() => useUsername(e)}>{t('reviewer.useUsername')}</button>{/if}
            <button class="icon-btn" aria-label={t('common.remove')} onclick={() => removeEntry(e)}><Icon name="trash" size={14} /></button>
          </div>
        {/each}
      </div>
      <div class="row">
        <small class="grow muted">{project ? t('reviewer.checkedAgainst', { project }) : t('reviewer.openRepo')}</small>
        <button class="btn sm" disabled={checking} onclick={recheck}>
          <span class:spin={checking}><Icon name="refresh" size={12} /></span>{t('reviewer.checkAgain')}
        </button>
      </div>
    {/if}
  {/if}
</div>

<style>
  .block {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .box {
    border: 1px solid var(--border);
    border-radius: 8px;
    overflow: hidden;
  }
  .acct {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    border-top: 1px solid var(--border);
  }
  .acct:first-child {
    border-top: none;
  }
  .who {
    flex: 1;
    display: flex;
    flex-direction: column;
    line-height: 1.35;
    min-width: 0;
  }
  .who small {
    color: var(--muted);
    font-size: 11.5px;
    overflow: hidden;
    text-overflow: ellipsis;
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
    background: #e24329;
  }
  .prov i.github {
    background: #6e7681;
  }
  .connect {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px 12px 10px;
    border-top: 1px solid var(--border);
    background: var(--surface2);
  }
  .av {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 10.5px;
    font-weight: 700;
    color: #fff;
    flex: none;
  }
  .status {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-weight: 600;
    text-align: right;
  }
  .small {
    font-size: 12px;
  }
  .ok {
    color: var(--success);
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .bad {
    color: var(--danger);
  }
  .warn {
    color: var(--warning);
  }
  .hostsel {
    width: auto;
  }
  .linkbtn {
    border: none;
    background: none;
    padding: 0;
    color: var(--accent);
    display: inline-flex;
    align-items: center;
    gap: 4px;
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
