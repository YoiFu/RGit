<script lang="ts">
  import { open, save } from '@tauri-apps/plugin-dialog';
  import { invoke } from '@tauri-apps/api/core';
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { api, type RemoteInfo } from '$lib/api';
  import { COLOR_KEYS, PRESETS, findTheme, isValidTheme, type Theme } from '$lib/themes';
  import Modal from './Modal.svelte';
  import Icon from './Icon.svelte';
  import AccountsSettings from './AccountsSettings.svelte';
  import { tour, TOURS, type TourId } from '$lib/tour.svelte';
  import { updater, formatSize } from '$lib/update.svelte';
  import { mrWatch, MR_EVENTS } from '$lib/mrwatch.svelte';

  function noteLines(notes: string) {
    return notes
      .split(/\r?\n/)
      .map((l) => l.replace(/^\s*[-*]\s+/, '').trim())
      .filter(Boolean);
  }

  const isMac = navigator.platform.toLowerCase().includes('mac');
  const TABS = ['appearance', 'themes', 'general', 'repository', 'accounts', 'mrs', 'guides', 'updates'] as const;
  type Tab = (typeof TABS)[number];
  // dialogArg may still hold another dialog's argument when Settings is opened without one.
  let tab: Tab = $state(TABS.includes(app.dialogArg as Tab) ? (app.dialogArg as Tab) : 'appearance');
  // Tours switch tabs while the dialog stays open.
  $effect(() => {
    const arg = app.dialogArg as Tab;
    if (TABS.includes(arg)) tab = arg;
  });

  function startTour(id: TourId) {
    app.dialog = null;
    tour.start(id);
  }
  let all = $derived([...PRESETS, ...app.config.customThemes]);
  let themeQuery = $state('');
  let themeKind: 'all' | 'dark' | 'light' = $state('all');
  let shown = $derived(
    all.filter(
      (th) =>
        (themeKind === 'all' || th.dark === (themeKind === 'dark')) &&
        th.name.toLowerCase().includes(themeQuery.trim().toLowerCase()),
    ),
  );

  // ---------- theme editor ----------
  let editingId = $state(app.config.customThemes.find((x) => x.id === app.config.theme)?.id ?? app.config.customThemes[0]?.id ?? null);
  let editing = $derived(app.config.customThemes.find((x) => x.id === editingId) ?? null);

  function duplicate(base: Theme) {
    const copy: Theme = structuredClone($state.snapshot(base));
    copy.id = `custom-${Date.now().toString(36)}`;
    copy.name = `${base.name} (custom)`;
    app.config.customThemes = [...app.config.customThemes, copy];
    editingId = copy.id;
    app.config.followSystem = false;
    app.config.theme = copy.id;
  }

  function removeTheme(id: string) {
    app.config.customThemes = app.config.customThemes.filter((x) => x.id !== id);
    if (app.config.theme === id) app.config.theme = PRESETS[0].id;
    editingId = app.config.customThemes[0]?.id ?? null;
  }

  async function importTheme() {
    const file = await open({ multiple: false, filters: [{ name: 'Theme', extensions: ['json'] }] });
    if (typeof file !== 'string') return;
    try {
      const parsed = JSON.parse(await invoke<string>('read_text_file', { path: file }));
      if (!isValidTheme(parsed)) throw new Error(t('settings.invalidTheme'));
      parsed.id = `custom-${Date.now().toString(36)}`;
      parsed.dark = !!parsed.dark;
      app.config.customThemes = [...app.config.customThemes, parsed];
      editingId = parsed.id;
      app.config.followSystem = false;
      app.config.theme = parsed.id;
    } catch (e) {
      app.error(e);
    }
  }

  async function exportTheme(th: Theme) {
    const file = await save({ defaultPath: `${th.name.replace(/[^\w-]+/g, '-')}.json`, filters: [{ name: 'Theme', extensions: ['json'] }] });
    if (!file) return;
    const { id: _id, ...rest } = $state.snapshot(th);
    try {
      await invoke('write_text_file', { path: file, content: JSON.stringify(rest, null, 2) });
    } catch (e) {
      app.error(e);
    }
  }

  // Colors stored as rgba() cannot be edited by <input type=color>; convert for display only.
  function toHex(c: string): string {
    if (c.startsWith('#') && c.length === 7) return c;
    const m = c.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/);
    if (!m) return '#000000';
    return '#' + [m[1], m[2], m[3]].map((n) => Number(n).toString(16).padStart(2, '0')).join('');
  }

  // ---------- background ----------
  async function chooseBackground() {
    const file = await open({
      multiple: false,
      filters: [{ name: 'Image', extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif', 'bmp', 'avif'] }],
    });
    if (typeof file === 'string') await app.setBackground(file);
  }

  // ---------- remotes ----------
  let remotes: RemoteInfo[] = $state([]);
  async function loadRemotes() {
    if (!app.path) return;
    try {
      remotes = await api.remotes(app.path);
    } catch (e) {
      app.error(e);
    }
  }
  $effect(() => {
    if (tab === 'repository') loadRemotes();
  });

  async function remoteOp(op: 'add' | 'set-url' | 'rename' | 'remove', r?: RemoteInfo) {
    const path = app.path;
    if (!path) return;
    let name = r?.name ?? '';
    let value: string | null = null;
    if (op === 'add') {
      const n = await app.prompt(t('settings.remoteName'), { value: remotes.length ? '' : 'origin' });
      if (!n) return;
      name = n.trim();
      value = await app.prompt(t('settings.remoteUrl'));
      if (!value) return;
    } else if (op === 'set-url') {
      value = await app.prompt(t('settings.remoteUrl'), { value: r?.url ?? '' });
      if (!value) return;
    } else if (op === 'rename') {
      value = await app.prompt(t('settings.remoteName'), { value: name });
      if (!value || value === name) return;
    } else if (!(await app.confirm(`${t('common.delete')} "${name}"?`, { danger: true }))) {
      return;
    }
    await app.run('remote', () => api.remoteOp(path, op, name, value?.trim() ?? null));
    await loadRemotes();
    await app.refreshAll();
  }
</script>

<Modal title={t('settings.title')} onclose={() => (app.dialog = null)} width={720}>
  <div class="layout">
    <nav>
      <button class:on={tab === 'appearance'} onclick={() => (tab = 'appearance')}><Icon name="palette" size={14} />{t('settings.appearance')}</button>
      <button class:on={tab === 'themes'} onclick={() => (tab = 'themes')}><Icon name="settings" size={14} />{t('settings.themes')}</button>
      <button class:on={tab === 'general'} onclick={() => (tab = 'general')}><Icon name="code" size={14} />{t('settings.general')}</button>
      <button class:on={tab === 'repository'} disabled={!app.repo} onclick={() => (tab = 'repository')}><Icon name="repo" size={14} />{t('settings.repository')}</button>
      <button class:on={tab === 'accounts'} onclick={() => (tab = 'accounts')}><Icon name="users" size={14} />{t('settings.accounts')}</button>
      <button class:on={tab === 'mrs'} onclick={() => (tab = 'mrs')}><Icon name="pr" size={14} />{t('mrw.title')}</button>
      <button class:on={tab === 'guides'} onclick={() => (tab = 'guides')}><Icon name="help" size={14} />{t('tour.guides')}</button>
      <button class:on={tab === 'updates'} class:dot={updater.hasUpdate} onclick={() => (tab = 'updates')}><Icon name="down" size={14} />{t('settings.updates')}</button>
    </nav>

    <section>
      {#if tab === 'appearance'}
        <label class="row check"><input type="checkbox" bind:checked={app.config.followSystem} />{t('settings.followSystem')}</label>
        {#if app.config.followSystem}
          <div class="row">
            <label class="field grow"><span>{t('settings.lightTheme')}</span>
              <select bind:value={app.config.lightTheme}>{#each all as th (th.id)}<option value={th.id}>{th.name}</option>{/each}</select>
            </label>
            <label class="field grow"><span>{t('settings.darkTheme')}</span>
              <select bind:value={app.config.darkTheme}>{#each all as th (th.id)}<option value={th.id}>{th.name}</option>{/each}</select>
            </label>
          </div>
        {:else}
          <div class="row">
            <input class="grow" placeholder={t('settings.searchTheme')} bind:value={themeQuery} spellcheck="false" />
            <div class="seg">
              {#each ['all', 'dark', 'light'] as const as k (k)}
                <button class:on={themeKind === k} onclick={() => (themeKind = k)}>{t(`settings.kind.${k}`)}</button>
              {/each}
            </div>
          </div>
          <div class="grid">
            {#each shown as th (th.id)}
              <button class="card" class:on={app.config.theme === th.id} onclick={() => (app.config.theme = th.id)} style:background={th.colors.bg} style:color={th.colors.text}>
                <div class="swatch" style:background={th.colors.surface} style:border-color={th.colors.border}>
                  <span style:background={th.colors.accent}></span>
                  {#each th.lanes.slice(0, 5) as c, i (i)}<i style:background={c}></i>{/each}
                </div>
                <div class="name">{th.name}</div>
              </button>
            {/each}
          </div>
        {/if}
        <div class="bg-section">
          <strong>{t('settings.background')}</strong>
          <div class="row">
            <div class="thumb" style:background-image={app.bgUrl ? `url(${app.bgUrl})` : null}>
              {#if !app.bgUrl}<span class="muted">{t('settings.noBackground')}</span>{/if}
            </div>
            <div class="bg-actions">
              <button class="btn" onclick={chooseBackground}><Icon name="plus" size={13} />{t('settings.chooseImage')}</button>
              <button class="btn" disabled={!app.bgUrl} onclick={() => app.clearBackground()}><Icon name="trash" size={13} />{t('settings.removeImage')}</button>
            </div>
          </div>
          <label class="field"><span>{t('settings.panelOpacity')} · {Math.round(app.config.panelOpacity * 100)}%</span>
            <input type="range" min="0.2" max="1" step="0.01" bind:value={app.config.panelOpacity} disabled={!app.bgUrl} />
          </label>
          <label class="field"><span>{t('settings.bgBlur')} · {app.config.bgBlur}px</span>
            <input type="range" min="0" max="30" step="1" bind:value={app.config.bgBlur} disabled={!app.bgUrl} />
          </label>
        </div>
      {:else if tab === 'themes'}
        <div class="row">
          <select class="grow" bind:value={editingId} disabled={!app.config.customThemes.length}>
            {#each app.config.customThemes as th (th.id)}<option value={th.id}>{th.name}</option>{/each}
          </select>
          <button class="btn" onclick={() => duplicate(findTheme(app.config.theme, app.config.customThemes))}><Icon name="copy" size={13} />{t('settings.duplicate')}</button>
          <button class="btn" onclick={importTheme}>{t('settings.import')}</button>
        </div>
        {#if editing}
          <div class="row">
            <label class="field grow"><span>{t('settings.themeName')}</span><input bind:value={editing.name} /></label>
            <label class="row check"><input type="checkbox" bind:checked={editing.dark} />{t('settings.darkBase')}</label>
          </div>
          <div class="colors">
            {#each COLOR_KEYS as key (key)}
              <label class="row color">
                <input type="color" value={toHex(editing.colors[key])} oninput={(e) => editing && (editing.colors[key] = e.currentTarget.value)} />
                <span class="grow">{key}</span>
                <code>{editing.colors[key]}</code>
              </label>
            {/each}
          </div>
          <div class="field">
            <span>{t('settings.lanes')}</span>
            <div class="row lanes">
              {#each editing.lanes as _, i (i)}
                <input type="color" value={toHex(editing.lanes[i])} oninput={(e) => editing && (editing.lanes[i] = e.currentTarget.value)} />
              {/each}
            </div>
          </div>
          <div class="row">
            <button class="btn" onclick={() => editing && (app.config.theme = editing.id)} disabled={app.config.theme === editing.id}>{t('common.ok')}</button>
            <button class="btn" onclick={() => editing && exportTheme(editing)}>{t('settings.export')}</button>
            <span class="grow"></span>
            <button class="btn danger" onclick={() => editing && removeTheme(editing.id)}><Icon name="trash" size={13} />{t('settings.deleteTheme')}</button>
          </div>
        {:else}
          <div class="empty">{t('settings.customOnly')}</div>
        {/if}
      {:else if tab === 'general'}
        <label class="field"><span>{t('settings.language')}</span>
          <select bind:value={app.config.lang}>
            <option value="en">English</option>
            <option value="vi">Tiếng Việt</option>
          </select>
        </label>
        <label class="field"><span>{t('settings.editor')}</span>
          <input bind:value={app.config.editor} placeholder="code" spellcheck="false" />
          <small class="muted">{t('settings.editorHint')}</small>
        </label>
        <label class="field"><span>{t('settings.terminal')}</span>
          <select bind:value={app.config.terminal}>
            <option value="auto">{t('settings.terminalAuto')}</option>
            {#each app.terminals as term (term.id)}<option value={term.id}>{term.name}</option>{/each}
            {#if app.config.terminal !== 'auto' && app.config.terminal !== 'custom' && !app.terminals.some((x) => x.id === app.config.terminal)}
              <option value={app.config.terminal}>{app.config.terminal} ({t('settings.terminalMissing')})</option>
            {/if}
            <option value="custom">{t('settings.terminalCustom')}</option>
          </select>
          <small class="muted">{isMac ? t('settings.terminalHintMac') : t('settings.terminalHint')}</small>
        </label>
        {#if app.config.terminal === 'custom'}
          <label class="field"><span>{t('settings.terminalCommand')}</span>
            <input bind:value={app.config.terminalCommand} placeholder={isMac ? 'Alacritty' : 'wezterm start --cwd {path}'} spellcheck="false" />
            <small class="muted">{isMac ? t('settings.terminalCommandHintMac') : t('settings.terminalCommandHint')}</small>
          </label>
        {/if}
        <div class="row">
          <button class="btn sm" disabled={!app.repo} onclick={() => app.openTerminal()}><Icon name="terminal" size={13} />{t('settings.terminalTest')}</button>
        </div>
        <label class="field"><span>{t('settings.autoFetch')}</span>
          <input type="number" min="0" max="120" bind:value={app.config.autoFetchMinutes} />
        </label>
        <div class="field"><span>{t('settings.pullStrategy')}</span>
          <div class="segmented" style="align-self:flex-start">
            <button class:on={app.config.pullStrategy === 'rebase'} onclick={() => (app.config.pullStrategy = 'rebase')}>{t('settings.pullRebase')}</button>
            <button class:on={app.config.pullStrategy === 'merge'} onclick={() => (app.config.pullStrategy = 'merge')}>{t('settings.pullMerge')}</button>
            <button class:on={app.config.pullStrategy === 'ff-only'} onclick={() => (app.config.pullStrategy = 'ff-only')}>{t('settings.pullFf')}</button>
            <button class:on={app.config.pullStrategy === 'config'} onclick={() => (app.config.pullStrategy = 'config')}>{t('settings.pullConfig')}</button>
          </div>
          <small class="muted">{t('settings.pullHint')}</small>
        </div>
        <label class="row check"><input type="checkbox" bind:checked={app.config.autostash} />{t('settings.autostash')}</label>
        <label class="row check"><input type="checkbox" bind:checked={app.config.syncPreview} />{t('settings.syncPreview')}</label>
        <div class="field"><span>{t('settings.gitVersion')}</span><code>{app.gitVersion || '—'}</code></div>
      {:else if tab === 'accounts'}
        <AccountsSettings />
      {:else if tab === 'repository'}
        <div class="row">
          <strong class="grow">{t('settings.remotes')}</strong>
          <button class="btn sm primary" onclick={() => remoteOp('add')}><Icon name="plus" size={12} />{t('settings.addRemote')}</button>
        </div>
        {#each remotes as r (r.name)}
          <div class="row remote">
            <div class="grow">
              <div><b>{r.name}</b></div>
              <div class="muted ellipsis mono small">{r.url}</div>
            </div>
            <button class="btn sm" onclick={() => remoteOp('set-url', r)}>{t('common.edit')}</button>
            <button class="btn sm" onclick={() => remoteOp('rename', r)}>{t('common.rename')}</button>
            <button class="btn sm danger" onclick={() => remoteOp('remove', r)}>{t('common.delete')}</button>
          </div>
        {/each}
      {:else if tab === 'updates'}
        <div class="upd-head">
          <div class="logo">R</div>
          <div class="col0">
            {#if updater.status === 'available'}
              <strong class="big">{t('update.available')}</strong>
            {:else if updater.status === 'downloading'}
              <strong class="big">{t('update.downloading')}</strong>
            {:else if updater.status === 'ready'}
              <strong class="big">{t('update.ready')}</strong>
            {:else}
              <strong class="big">RGit <span class="ver">{updater.current}</span></strong>
            {/if}
            {#if updater.hasUpdate && updater.info}
              <span class="ver">{updater.info.currentVersion}<span class="arrow">→</span><b>{updater.info.version}</b></span>
              {#if updater.status === 'available' && (updater.info.date || updater.info.size)}
                <span class="muted small">
                  {#if updater.info.date}{t('update.released', { date: new Date(updater.info.date).toLocaleDateString(app.config.lang) })}{/if}
                  {#if updater.info.date && updater.info.size} · {/if}
                  {#if updater.info.size}{formatSize(updater.info.size)}{/if}
                </span>
              {/if}
            {:else if updater.status === 'none'}
              <span class="ok row"><Icon name="check" size={14} />{t('update.upToDate')}</span>
            {/if}
          </div>
        </div>

        {#if updater.status === 'available'}
          <div><button class="btn primary" onclick={() => updater.download()}><Icon name="down" size={14} />{t('update.now')}</button></div>
        {:else if updater.status === 'downloading'}
          <div class="dl">
            <div class="progress"><i style:width="{updater.total ? Math.min(100, (updater.downloaded / updater.total) * 100) : 0}%"></i></div>
            <div class="row muted small">
              <span class="grow">
                {formatSize(updater.downloaded)}{#if updater.total} / {formatSize(updater.total)} · {Math.floor((updater.downloaded / updater.total) * 100)}%{/if}
              </span>
              <button class="btn sm ghost" onclick={() => updater.cancel()}>{t('common.cancel')}</button>
            </div>
          </div>
        {:else if updater.status === 'ready'}
          <div class="callout info">{t('update.onExit', { version: updater.info?.version ?? '' })}</div>
          <div><button class="btn primary" onclick={() => (updater.promptOpen = true)}><Icon name="refresh" size={14} />{t('update.restartNow')}</button></div>
        {/if}

        {#if updater.error}<div class="callout err">{t('update.error', { error: updater.error })}</div>{/if}

        {#if updater.hasUpdate && updater.info?.notes}
          <div class="notesbox">
            <h5>{t('update.whatsNew')}</h5>
            <ul>{#each noteLines(updater.info.notes) as line, i (i)}<li>{line}</li>{/each}</ul>
          </div>
        {/if}

        {#if !updater.hasUpdate}
          <label class="row check"><input type="checkbox" bind:checked={app.config.autoCheckUpdates} />{t('update.auto')}</label>
        {/if}
        <div class="row muted small foot">
          <span class="grow">{updater.lastChecked ? t('update.lastChecked', { time: new Date(updater.lastChecked).toLocaleString(app.config.lang) }) : t('update.never')}</span>
          <button class="btn sm" disabled={updater.status === 'checking' || updater.status === 'downloading'} onclick={() => updater.check()}>
            <Icon name="refresh" size={13} class={updater.status === 'checking' ? 'spin' : ''} />{updater.status === 'checking' ? t('update.checking') : t('update.check')}
          </button>
        </div>
      {:else if tab === 'mrs'}
        {@const w = app.config.mrWatch}
        {#if import.meta.env.DEV}
          <div class="demo-note">
            <label class="row check col0">
              <input type="checkbox" checked={mrWatch.demo} onchange={(e) => mrWatch.setDemo(e.currentTarget.checked)} />
              <span class="col0"><b>{t('mrw.demoTitle')}</b><span class="muted small">{t('mrw.demoText')}</span></span>
            </label>
            {#if mrWatch.demo}
              <button class="btn sm" disabled={!w.enabled || mrWatch.checking} onclick={() => mrWatch.check()}><Icon name="message" size={13} />{t('mrw.simulate')}</button>
              <button class="btn sm ghost" disabled={!w.enabled} onclick={() => mrWatch.resetDemo()}>{t('mrw.resetDemo')}</button>
            {/if}
          </div>
        {/if}
        {#if !mrWatch.accounts.length}
          <div class="row"><span class="muted small" style="flex:1">{t('mrw.noAccountText')}</span><button class="btn sm" onclick={() => (tab = 'accounts')}>{t('mrw.connect')}</button></div>
        {/if}
        {#each Object.entries(mrWatch.errors) as [host, err] (host)}
          <div class="muted small" style="color:var(--danger)">{host}: {err}</div>
        {/each}
        <label class="row check">
          <input type="checkbox" checked={w.enabled} onchange={(e) => { app.config.mrWatch = { ...w, enabled: e.currentTarget.checked }; if (e.currentTarget.checked) mrWatch.check(); }} />
          <span class="col0"><b>{t('mrw.enable')}</b><span class="muted small">{t('mrw.enableHint')}</span></span>
        </label>
        <label class="field"><span>{t('mrw.every')}</span>
          <select value={w.minutes} disabled={!w.enabled} onchange={(e) => (app.config.mrWatch = { ...w, minutes: Number(e.currentTarget.value) })}>
            {#each [1, 2, 5, 10] as m (m)}<option value={m}>{t('mrw.minutes', { n: m })}</option>{/each}
          </select>
        </label>
        <div class="field"><span>{t('mrw.dotWhen')}</span>
          <div class="evlist">
            {#each MR_EVENTS as ev (ev)}
              <label class="row check ev">
                <input type="checkbox" disabled={!w.enabled} checked={w.events[ev]} onchange={(e) => (app.config.mrWatch = { ...w, events: { ...w.events, [ev]: e.currentTarget.checked } })} />
                <span class="col0">{t(`mrw.ev.${ev}`)}{#if ev === 'comment'}<span class="muted small">{t('mrw.ev.commentHint')}</span>{/if}</span>
              </label>
            {/each}
          </div>
          <small class="muted">{t('mrw.dotHint')}</small>
        </div>
        <div class="field"><span>{t('mrw.mutedTitle')}</span>
          {#each w.muted as key (key)}
            <div class="row muted-row"><span class="ellipsis" style="flex:1">{mrWatch.title(key)}</span><button class="btn sm" onclick={() => mrWatch.toggleMute(key)}>{t('mrw.unmute')}</button></div>
          {:else}
            <small class="muted">{t('mrw.mutedNone')}</small>
          {/each}
        </div>
      {:else if tab === 'guides'}
        <div class="muted small-hint">{t('tour.guidesHint')}</div>
        {#each TOURS as d (d.id)}
          {@const seen = app.config.toursSeen.includes(d.id)}
          <div class="guide">
            <span class="g-ic" class:wtc={d.id === 'worktree'}><Icon name={d.icon} /></span>
            <span class="col0">
              <b>{t(d.name)}</b>
              <span class="muted small">{t(d.desc)} · {t('tour.steps', { n: d.steps.length })}</span>
            </span>
            {#if seen}
              <span class="badge ok"><Icon name="check" size={11} />{t('tour.seen')}</span>
              <button class="btn sm" onclick={() => startTour(d.id)}>{t('tour.replay')}</button>
            {:else}
              <span class="badge new">{t('tour.new')}</span>
              <button class="btn sm primary" onclick={() => startTour(d.id)}>{t('tour.start')}</button>
            {/if}
          </div>
        {/each}
        <div class="row guides-foot">
          <label class="row check grow">
            <input type="checkbox" checked={!app.config.welcomeDone} onchange={(e) => (app.config.welcomeDone = !e.currentTarget.checked)} />
            {t('tour.showWelcome')}
          </label>
          <button class="btn sm ghost" disabled={!app.config.toursSeen.length && !app.config.toursNoticed.length} onclick={() => tour.reset()}>{t('tour.reset')}</button>
        </div>
      {/if}
    </section>
  </div>
</Modal>

<style>
  .layout {
    display: flex;
    gap: 16px;
    height: min(600px, calc(80vh - 90px));
    min-height: 0;
  }
  nav {
    width: 170px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  nav button {
    display: flex;
    align-items: center;
    gap: 8px;
    text-align: left;
    padding: 7px 10px;
    border: none;
    background: transparent;
    border-radius: 6px;
    color: var(--muted);
  }
  nav button.on {
    background: var(--selection);
    color: var(--text);
  }
  nav button:disabled {
    opacity: 0.4;
  }
  section {
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow-y: auto;
    padding-right: 6px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .check {
    gap: 8px;
    cursor: pointer;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 10px;
  }
  .card {
    border: 2px solid var(--border);
    border-radius: 10px;
    padding: 10px;
    text-align: left;
    display: flex;
    flex-direction: column;
    gap: 8px;
    transition: transform 0.1s;
  }
  .card:hover {
    transform: translateY(-1px);
  }
  .card.on {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 25%, transparent);
  }
  .swatch {
    height: 44px;
    border-radius: 6px;
    border: 1px solid;
    display: flex;
    align-items: flex-end;
    gap: 4px;
    padding: 6px;
  }
  .swatch span {
    width: 28px;
    height: 10px;
    border-radius: 3px;
    margin-right: auto;
  }
  .swatch i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }
  .name {
    font-size: 12px;
    font-weight: 600;
  }
  .colors {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px 16px;
  }
  .color {
    gap: 8px;
    font-size: 12px;
  }
  .color code {
    font-size: 10.5px;
    color: var(--muted);
    font-family: var(--mono);
    max-width: 120px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .lanes {
    flex-wrap: wrap;
    gap: 6px;
  }
  .seg {
    display: flex;
    flex: none;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    overflow: hidden;
  }
  .seg button {
    border: none;
    background: transparent;
    color: var(--muted);
    padding: 5px 10px;
  }
  .seg button.on {
    background: var(--selection);
    color: var(--text);
  }
  .demo-note {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    border-radius: 8px;
    border: 1px solid color-mix(in srgb, var(--warning) 45%, var(--border));
    background: color-mix(in srgb, var(--warning) 9%, var(--surface));
  }
  .demo-note .col0 {
    flex: 1;
  }
  .evlist {
    display: flex;
    flex-direction: column;
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  .ev {
    padding: 7px 10px;
    border-top: 1px solid var(--border);
  }
  .ev:first-child {
    border-top: none;
  }
  .muted-row {
    padding: 4px 0;
  }
  .bg-section {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding-top: 14px;
    border-top: 1px solid var(--border);
  }
  .thumb {
    width: 160px;
    height: 90px;
    flex: none;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--bg-solid, var(--bg)) center / cover no-repeat;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 12px;
  }
  .bg-actions {
    display: flex;
    flex-direction: column;
    gap: 8px;
    align-items: flex-start;
  }
  input[type='range'] {
    padding: 0;
    border: none;
    box-shadow: none;
    background: transparent;
    accent-color: var(--accent);
  }
  .remote {
    padding: 8px 0;
    border-bottom: 1px solid var(--border);
  }
  .small {
    font-size: 11.5px;
  }
  code {
    font-family: var(--mono);
  }
  .small-hint {
    font-size: 12px;
  }
  .guide {
    display: grid;
    grid-template-columns: 34px 1fr auto auto;
    gap: 12px;
    align-items: center;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  .g-ic {
    width: 34px;
    height: 34px;
    border-radius: 8px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--surface2);
  }
  .col0 {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .badge.ok {
    color: var(--success);
    border-color: color-mix(in srgb, var(--success) 45%, var(--border));
  }
  .badge.new {
    color: var(--accent);
    border-color: var(--accent);
  }
  .guides-foot {
    margin-top: auto;
    padding-top: 10px;
  }
  nav button.dot {
    position: relative;
  }
  nav button.dot::after {
    content: '';
    position: absolute;
    right: 10px;
    top: 50%;
    margin-top: -3.5px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent);
  }
  .upd-head {
    display: flex;
    gap: 14px;
    align-items: center;
  }
  .logo {
    width: 48px;
    height: 48px;
    flex: none;
    border-radius: 12px;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 20px;
    font-weight: 800;
    color: var(--accentText);
    background: linear-gradient(135deg, var(--accent), color-mix(in srgb, var(--accent) 45%, #000));
  }
  .big {
    font-size: 15px;
  }
  .ver {
    font-family: var(--mono);
  }
  .ver b {
    color: var(--accent);
  }
  .arrow {
    color: var(--muted);
    margin: 0 6px;
  }
  .ok {
    gap: 6px;
    color: var(--success);
    font-size: 12.5px;
  }
  .dl {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .progress {
    height: 6px;
    border-radius: 3px;
    background: var(--surface2);
    overflow: hidden;
  }
  .progress i {
    display: block;
    height: 100%;
    background: var(--accent);
    transition: width 0.2s;
  }
  .callout {
    padding: 8px 10px;
    border-radius: 6px;
    font-size: 12px;
  }
  .callout.info {
    background: color-mix(in srgb, var(--accent) 10%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent) 35%, transparent);
  }
  .callout.err {
    background: color-mix(in srgb, var(--danger) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--danger) 40%, transparent);
    user-select: text;
  }
  .notesbox {
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 10px 12px;
    background: var(--bg);
  }
  .notesbox h5 {
    margin: 0 0 6px;
    font-size: 11.5px;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .notesbox ul {
    margin: 0;
    padding-left: 18px;
    user-select: text;
  }
  .notesbox li {
    margin: 3px 0;
  }
  .foot {
    margin-top: auto;
  }
</style>
