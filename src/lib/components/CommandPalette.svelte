<script lang="ts">
  import { forge, mrWord } from '$lib/forge.svelte';
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { PRESETS } from '$lib/themes';
  import { history } from '$lib/history.svelte';
  import { tour, TOURS } from '$lib/tour.svelte';

  interface Cmd {
    label: string;
    hint?: string;
    /** Extra words that find the command, e.g. English terms in another language. */
    keywords?: string;
    run: () => void;
  }

  let q = $state('');
  let index = $state(0);
  let list: HTMLDivElement | undefined = $state();

  let commands = $derived.by((): Cmd[] => {
    const st = app.status;
    const cmds: Cmd[] = [];
    if (app.repo) {
      cmds.push(
        { label: t('cmd.fetch'), hint: '', run: () => app.fetch() },
        { label: t('cmd.pull'), hint: 'Ctrl+Shift+P', run: () => app.pull() },
        { label: t('cmd.push'), hint: 'Ctrl+P', run: () => app.push() },
        { label: t('sync.pullRebase'), run: () => app.pull('rebase') },
        { label: t('sync.pullMerge'), run: () => app.pull('merge') },
        { label: t('sync.syncPush'), hint: 'Ctrl+Shift+S', run: () => app.sync(true) },
        { label: t('onto.menu'), keywords: 'rebase onto target base', run: () => app.openRebaseOnto() },
        { label: t('merge.menu'), hint: 'Ctrl+Shift+M', keywords: 'merge branch', run: () => app.openMerge() },
        { label: t('onto.forcePushMenu'), keywords: 'force push lease', run: () => app.forcePush() },
        { label: mrWord(forge.remote?.kind).create, hint: 'Ctrl+M', keywords: 'merge pull request mr pr', run: () => forge.activate(true) },
        { label: t('cmd.newBranch'), hint: 'Ctrl+Shift+N', run: () => app.openCreateBranch() },
        { label: t('cmd.changes'), hint: 'Ctrl+1', run: () => (app.tab = 'changes') },
        { label: t('cmd.history'), hint: 'Ctrl+2', run: () => (app.tab = 'history') },
        { label: t('cmd.showCurrent'), run: () => ((app.tab = 'history'), history.revealHead()) },
        { label: t('cmd.stash'), run: () => app.stashAll() },
        { label: t('cmd.applyPatch'), run: () => app.pickPatch() },
        { label: t('cmd.newWorktree'), run: () => app.openNewWorktree() },
        { label: t('cmd.manageWorktrees'), run: () => app.openWorktrees() },
        { label: t('cmd.refresh'), hint: 'F5', run: () => app.refreshAll() },
        { label: t('common.openEditor'), hint: 'Ctrl+Shift+A', run: () => app.openInEditor() },
        { label: t('common.openTerminal'), hint: 'Ctrl+`', run: () => app.openTerminal() },
        { label: t('common.reveal'), hint: 'Ctrl+Shift+F', run: () => app.reveal() },
      );
      for (const term of app.terminals) {
        cmds.push({ label: t('cmd.openTerminalWith', { name: term.name }), keywords: 'terminal', run: () => app.openTerminal(undefined, term.id) });
      }
      for (const b of app.branches) {
        if (!b.current && !b.remote) cmds.push({ label: t('cmd.switchBranch', { name: b.name }), run: () => app.checkout(b.name, false) });
      }
      for (const w of app.worktrees) {
        if (!w.current && !w.missing) cmds.push({ label: t('cmd.switchWorktree', { name: w.name }), run: () => app.openWorktree(w.path) });
      }
      void st;
    }
    cmds.push({ label: t('cmd.addRepo'), hint: 'Ctrl+O', run: () => (app.dialog = 'addRepo') });
    cmds.push({ label: t('cmd.settings'), hint: 'Ctrl+,', run: () => app.openSettings() });
    for (const d of TOURS) cmds.push({ label: t('cmd.tour', { name: t(d.name) }), keywords: 'tour guide', run: () => tour.start(d.id) });
    cmds.push({
      label: t('cmd.guides'),
      keywords: 'tour guide',
      run: () => app.openSettings('guides'),
    });
    for (const r of app.config.repos) {
      if (r.path !== app.path) cmds.push({ label: t('cmd.switchRepo', { name: r.name }), run: () => app.openRepo(r.path).catch((e) => app.error(e)) });
    }
    for (const th of [...PRESETS, ...app.config.customThemes]) {
      cmds.push({ label: t('cmd.theme', { name: th.name }), run: () => ((app.config.followSystem = false), (app.config.theme = th.id)) });
    }
    return cmds;
  });

  let filtered = $derived.by(() => {
    const terms = q.toLowerCase().split(/\s+/).filter(Boolean);
    return commands.filter((c) => terms.every((term) => `${c.label} ${c.keywords ?? ''}`.toLowerCase().includes(term))).slice(0, 60);
  });

  $effect(() => {
    void q;
    index = 0;
  });

  $effect(() => {
    list?.children[index]?.scrollIntoView({ block: 'nearest' });
  });

  function run(c: Cmd | undefined) {
    if (!c) return;
    app.paletteOpen = false;
    c.run();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      index = Math.min(filtered.length - 1, index + 1);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      index = Math.max(0, index - 1);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      run(filtered[index]);
    } else if (e.key === 'Escape') {
      e.stopPropagation();
      app.paletteOpen = false;
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onmousedown={(e) => e.target === e.currentTarget && (app.paletteOpen = false)}>
  <div class="palette" data-tour="palette">
    <!-- svelte-ignore a11y_autofocus -->
    <input placeholder={t('palette.placeholder')} bind:value={q} {onkeydown} autofocus spellcheck="false" />
    <div class="list" bind:this={list}>
      {#each filtered as c, i (c.label)}
        <button class="item" class:on={i === index} onmousemove={() => (index = i)} onclick={() => run(c)}>
          <span class="ellipsis grow">{c.label}</span>
          {#if c.hint}<kbd>{c.hint}</kbd>{/if}
        </button>
      {/each}
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 150;
    background: rgba(0, 0, 0, 0.3);
    display: flex;
    justify-content: center;
    padding-top: 12vh;
  }
  .palette {
    width: 560px;
    max-width: calc(100vw - 40px);
    max-height: 60vh;
    display: flex;
    flex-direction: column;
    background: var(--surface-solid, var(--surface));
    border: 1px solid var(--border);
    border-radius: 12px;
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.5);
    overflow: hidden;
    align-self: flex-start;
  }
  input {
    border: none;
    border-bottom: 1px solid var(--border);
    border-radius: 0;
    padding: 14px 16px;
    font-size: 14px;
    background: transparent;
    box-shadow: none !important;
  }
  .list {
    overflow: auto;
    padding: 6px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 8px 10px;
    border: none;
    background: transparent;
    border-radius: 6px;
    text-align: left;
  }
  .item.on {
    background: var(--selection);
  }
</style>
