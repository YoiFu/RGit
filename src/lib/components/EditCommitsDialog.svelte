<script lang="ts">
  // Edit commits (interactive rebase): reorder, reword, squash, fixup or drop the commits after a
  // base. Step 2 asks for the message of each squashed group, so the rebase then runs in one go.
  import { onMount } from 'svelte';
  import { app, type EditCommitsArg } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { api, type CommitInfo, type EditAction, type EditStep } from '$lib/api';
  import Modal from './Modal.svelte';
  import Icon from './Icon.svelte';

  interface Row {
    c: CommitInfo;
    action: EditAction;
    /** New title when rewording. */
    title: string;
  }

  interface Group {
    head: Row;
    members: Row[];
  }

  const arg = app.dialogArg as EditCommitsArg;
  const ACTIONS: EditAction[] = ['pick', 'reword', 'squash', 'fixup', 'drop'];
  const KEYS: Record<string, EditAction> = { p: 'pick', r: 'reword', s: 'squash', f: 'fixup', d: 'drop' };

  let rows: Row[] = $state([]);
  let original: string[] = [];
  let initial: Row[] = [];
  let loading = $state(true);
  let loadError = $state('');
  let sel = $state(0);
  let step: 'list' | 'messages' = $state('list');
  let pushed = $state(false);
  let forcePush = $state(true);
  let dragFrom: number | null = $state(null);
  /** Final message per squash group, keyed by the group head's id. */
  let messages: Record<string, { title: string; body: string }> = $state({});

  let st = $derived(app.status);
  let branch = $derived(st?.branch ?? 'HEAD');
  let ownUpstream = $derived(!!st?.upstream && st.upstream.endsWith(`/${branch}`));

  onMount(async () => {
    const path = app.path;
    if (!path) return;
    try {
      const list = await api.log(path, { refs: [arg.base ? `${arg.base}..HEAD` : 'HEAD'], limit: 300 });
      if (list.length >= 300) loadError = t('edit.tooMany');
      else if (list.some((c) => c.parents.length > 1)) loadError = t('edit.hasMerges');
      rows = list.reverse().map((c) => ({ c, action: 'pick', title: c.summary }));
      original = rows.map((r) => r.c.id);
      initial = rows.map((r) => ({ ...r }));
      if (st?.upstream) {
        const unpushed = await api.log(path, { refs: ['@{u}..HEAD'], limit: 300 }).catch(() => list);
        pushed = unpushed.length < rows.length;
      }
    } catch (e) {
      loadError = String(e);
    } finally {
      loading = false;
    }
  });

  /** Commits as they will be: each kept commit with the ones squashed or fixed up into it. */
  let groups: Group[] = $derived.by(() => {
    const out: Group[] = [];
    for (const r of rows) {
      if (r.action === 'drop') continue;
      if ((r.action === 'squash' || r.action === 'fixup') && out.length) out[out.length - 1].members.push(r);
      else out.push({ head: r, members: [] });
    }
    return out;
  });
  let firstJoins = $derived.by(() => {
    const first = rows.find((r) => r.action !== 'drop');
    return !!first && (first.action === 'squash' || first.action === 'fixup');
  });
  let squashGroups = $derived(groups.filter((g) => g.members.some((m) => m.action === 'squash')));
  let changed = $derived(rows.some((r, i) => r.action !== 'pick' || r.c.id !== original[i]) || rows.some((r) => r.action === 'reword' && r.title.trim() !== r.c.summary));
  let canApply = $derived(!loading && !loadError && changed && !firstJoins && !app.busy && rows.every((r) => r.action !== 'reword' || r.title.trim()));

  function setAction(i: number, a: EditAction) {
    rows[i].action = a;
  }

  function move(i: number, d: number) {
    const j = i + d;
    if (j < 0 || j >= rows.length) return;
    const next = [...rows];
    [next[i], next[j]] = [next[j], next[i]];
    rows = next;
    sel = j;
  }

  function onkeydown(e: KeyboardEvent) {
    if (step !== 'list' || (e.target as HTMLElement).tagName === 'INPUT') return;
    if (e.altKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
      e.preventDefault();
      move(sel, e.key === 'ArrowUp' ? -1 : 1);
    } else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      e.preventDefault();
      sel = Math.max(0, Math.min(rows.length - 1, sel + (e.key === 'ArrowUp' ? -1 : 1)));
    } else if (KEYS[e.key.toLowerCase()] && !e.ctrlKey && !e.metaKey) {
      e.preventDefault();
      setAction(sel, KEYS[e.key.toLowerCase()]);
    }
  }

  function drop(to: number) {
    if (dragFrom === null || dragFrom === to) return;
    const next = [...rows];
    const [r] = next.splice(dragFrom, 1);
    next.splice(to, 0, r);
    rows = next;
    sel = to;
    dragFrom = null;
  }

  const fullMessage = (r: Row) => (r.title.trim() + (r.c.body.trim() ? `\n\n${r.c.body.trim()}` : '')).trim();

  function next() {
    if (!canApply) return;
    if (!squashGroups.length) return apply();
    const m: typeof messages = {};
    for (const g of squashGroups) m[g.head.c.id] = messages[g.head.c.id] ?? { title: g.head.title.trim(), body: g.head.c.body.trim() };
    messages = m;
    step = 'messages';
  }

  function addTo(id: string, r: Row) {
    const msg = messages[id];
    const extra = [r.c.summary, r.c.body.trim()].filter(Boolean).join('\n\n');
    msg.body = msg.body.trim() ? `${msg.body.trim()}\n\n${extra}` : extra;
  }

  async function apply() {
    const path = app.path;
    if (!path || !canApply) return;
    const steps: EditStep[] = rows.map((r) => {
      const g = groups.find((x) => x.head === r);
      let message: string | null = null;
      if (g && messages[r.c.id] && g.members.some((m) => m.action === 'squash')) {
        const m = messages[r.c.id];
        message = (m.title.trim() + (m.body.trim() ? `\n\n${m.body.trim()}` : '')).trim();
      } else if (r.action === 'reword') message = fullMessage(r);
      return { action: r.action, id: r.c.id, message };
    });
    const from = rows.length;
    const to = groups.length;
    const doPush = pushed && ownUpstream && forcePush;
    app.dialog = null;
    const ok = await app.rewrite('rebase', () => api.editCommits(path, arg.base, steps, app.config.autostash), t('edit.done', { from, to }));
    if (ok && doPush) await app.push(true);
  }

  function close() {
    app.dialog = null;
  }
</script>

<svelte:window {onkeydown} />

<Modal title={step === 'list' ? t('edit.title', { n: rows.length, branch }) : t('edit.messagesTitle')} onclose={close} width={step === 'list' ? 920 : 640} center>
  {#if loading}
    <div class="muted">{t('common.loading')}</div>
  {:else if loadError}
    <div class="callout bad"><Icon name="alert" />{loadError}</div>
  {:else if step === 'list'}
    <div class="ir">
      <div class="rows">
        <div class="muted small top">{t('edit.orderHint')} · <span class="badge">{t('edit.since', { base: arg.baseLabel })}</span></div>
        {#each rows as r, i (r.c.id)}
          {@const joins = (r.action === 'squash' || r.action === 'fixup') && i > 0}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <div
            class="irow {r.action}"
            class:sel={sel === i}
            class:into={joins}
            class:dragging={dragFrom === i}
            draggable="true"
            ondragstart={() => (dragFrom = i)}
            ondragover={(e) => e.preventDefault()}
            ondrop={() => drop(i)}
            ondragend={() => (dragFrom = null)}
            onclick={() => (sel = i)}>
            <span class="grip"><Icon name="grip" size={14} /></span>
            <select class="act {r.action}" value={r.action} onchange={(e) => setAction(i, (e.currentTarget as HTMLSelectElement).value as EditAction)} onclick={(e) => e.stopPropagation()}>
              {#each ACTIONS as a (a)}<option value={a}>{t(`edit.action.${a}`)}</option>{/each}
            </select>
            <span class="sha mono">{r.c.shortId}</span>
            {#if r.action === 'reword'}
              <input class="title" bind:value={r.title} spellcheck="false" onclick={(e) => e.stopPropagation()} />
            {:else}
              <span class="msg ellipsis">{r.c.summary}</span>
            {/if}
            <span class="muted small who">{r.c.author}</span>
          </div>
        {/each}
        <div class="keys">
          <span><kbd>P</kbd> {t('edit.action.pick')}</span><span><kbd>R</kbd> {t('edit.action.reword')}</span><span><kbd>S</kbd> {t('edit.action.squash')}</span>
          <span><kbd>F</kbd> {t('edit.action.fixup')}</span><span><kbd>D</kbd> {t('edit.action.drop')}</span><span><kbd>Alt</kbd>+<kbd>↑</kbd><kbd>↓</kbd> {t('edit.move')}</span>
        </div>
      </div>

      <div class="result">
        <span class="cap">{t('edit.result')}</span>
        <div class="big">{rows.length} <Icon name="arrow-right" /> {groups.length} <small>{t('edit.commits')}</small></div>
        {#each groups as g, gi (g.head.c.id)}
          <div class="rc">
            <span class="num {g.head.action}">{gi + 1}</span>
            <span class="grow">
              <span class="ellipsis">{g.head.action === 'reword' ? g.head.title : g.head.c.summary}</span>
              {#if g.members.length}<small>{t('edit.joined', { list: g.members.map((m) => m.c.summary).join(', ') })}</small>
              {:else if g.head.action === 'reword'}<small>{t('edit.renamed')}</small>{/if}
            </span>
          </div>
        {/each}
        {#each rows.filter((r) => r.action === 'drop') as r (r.c.id)}
          <div class="rc gone"><span class="num drop">✕</span><span class="grow"><s class="ellipsis">{r.c.summary}</s><small>{t('edit.removed')}</small></span></div>
        {/each}
        {#if firstJoins}<div class="callout bad small"><Icon name="alert" size={14} />{t('edit.firstJoins')}</div>{/if}
        {#if pushed}
          <div class="callout warn small"><Icon name="up" size={14} />{t('edit.pushed')}</div>
          {#if ownUpstream}<label class="row check small"><input type="checkbox" bind:checked={forcePush} />{t('edit.forcePush')}</label>{/if}
        {/if}
      </div>
    </div>
  {:else}
    {#each squashGroups as g (g.head.c.id)}
      {@const m = messages[g.head.c.id]}
      <div class="group">
        <div class="row"><strong class="grow">{t('edit.combined', { n: g.members.length + 1 })}</strong></div>
        <label class="field"><span>{t('mr.title')}</span><input bind:value={m.title} spellcheck="false" /></label>
        <label class="field"><span>{t('mr.description')}</span><textarea rows="4" bind:value={m.body}></textarea></label>
        {#if g.members.some((x) => x.action === 'squash')}
          <div class="row chips">
            <span class="muted small">{t('edit.alsoAdd')}</span>
            {#each g.members.filter((x) => x.action === 'squash') as x (x.c.id)}
              <button class="chip" onclick={() => addTo(g.head.c.id, x)}><Icon name="plus" size={12} />{x.c.summary}</button>
            {/each}
          </div>
        {/if}
      </div>
    {/each}
  {/if}

  {#snippet footer()}
    {#if step === 'list'}
      <button class="btn ghost" disabled={!changed} onclick={() => ((rows = initial.map((r) => ({ ...r }))), (sel = 0))}>{t('edit.reset')}</button>
      <span class="grow"></span>
      <button class="btn" onclick={close}>{t('common.cancel')}</button>
      <button class="btn primary" disabled={!canApply} onclick={next}>
        <Icon name="list" size={14} />{squashGroups.length ? t('mr.continue') : t('edit.apply')}
      </button>
    {:else}
      <span class="grow"></span>
      <button class="btn" onclick={() => (step = 'list')}>{t('edit.back')}</button>
      <button class="btn primary" disabled={!canApply || squashGroups.some((g) => !messages[g.head.c.id]?.title.trim())} onclick={apply}>
        <Icon name="list" size={14} />{t('edit.apply')}
      </button>
    {/if}
  {/snippet}
</Modal>

<style>
  .ir {
    display: grid;
    grid-template-columns: 1fr 250px;
    gap: 0;
    min-height: 300px;
    margin: -4px 0;
  }
  .rows {
    border-right: 1px solid var(--border);
    padding-right: 10px;
    max-height: 56vh;
    overflow: auto;
  }
  .top {
    padding: 0 6px 8px;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .irow {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 5px 6px;
    border-radius: 5px;
    font-size: 12.5px;
    position: relative;
    cursor: default;
  }
  .irow.sel {
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }
  .irow.dragging {
    opacity: 0.4;
  }
  .irow.into {
    padding-left: 26px;
  }
  .irow.into::before {
    content: '';
    position: absolute;
    left: 13px;
    top: -10px;
    bottom: 50%;
    width: 9px;
    border-left: 2px solid #bc8cff;
    border-bottom: 2px solid #bc8cff;
    border-bottom-left-radius: 6px;
  }
  .irow.drop .msg,
  .irow.drop .sha {
    text-decoration: line-through;
    opacity: 0.55;
  }
  .grip {
    color: var(--muted);
    opacity: 0.6;
    cursor: grab;
    display: flex;
  }
  .sha {
    font-size: 11.5px;
    color: var(--muted);
    flex: none;
  }
  .msg {
    flex: 1;
    min-width: 0;
  }
  .title {
    flex: 1;
    min-width: 0;
    padding: 3px 6px;
  }
  .who {
    flex: none;
    max-width: 110px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  select.act {
    width: 88px;
    flex: none;
    padding: 2px 6px;
    font-size: 11.5px;
    font-weight: 700;
    border: none;
    border-radius: 5px;
  }
  .act.pick,
  .num.pick {
    background: color-mix(in srgb, var(--success) 18%, transparent);
    color: var(--success);
  }
  .act.reword,
  .num.reword {
    background: color-mix(in srgb, var(--accent) 20%, transparent);
    color: var(--accent);
  }
  .act.squash,
  .act.fixup {
    background: color-mix(in srgb, #bc8cff 22%, transparent);
    color: #bc8cff;
  }
  .act.drop,
  .num.drop {
    background: color-mix(in srgb, var(--danger) 18%, transparent);
    color: var(--danger);
  }
  .keys {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 10px 6px 0;
    font-size: 11.5px;
    color: var(--muted);
  }
  kbd {
    font-size: 10.5px;
    padding: 0 5px;
    border-radius: 4px;
    border: 1px solid var(--border);
    border-bottom-width: 2px;
    background: var(--surface2);
    color: var(--text);
  }
  .result {
    padding: 0 0 0 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-height: 56vh;
    overflow: auto;
  }
  .cap {
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .big {
    font-size: 22px;
    font-weight: 700;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .big small {
    font-size: 12px;
    font-weight: 400;
    color: var(--muted);
  }
  .rc {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    padding: 7px 8px;
    border-radius: 7px;
    border: 1px solid var(--border);
    background: var(--bg);
    font-size: 12px;
    min-width: 0;
  }
  .rc.gone {
    opacity: 0.6;
  }
  .rc .grow {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .rc small {
    color: var(--muted);
    font-size: 11px;
  }
  .num {
    min-width: 20px;
    height: 20px;
    border-radius: 5px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 11px;
    font-weight: 700;
    flex: none;
  }
  .callout {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    padding: 8px 10px;
    border-radius: 8px;
    border: 1px solid var(--border);
    font-size: 12.5px;
  }
  .callout.bad {
    border-color: color-mix(in srgb, var(--danger) 45%, var(--border));
    background: color-mix(in srgb, var(--danger) 8%, var(--surface));
  }
  .callout.warn {
    border-color: color-mix(in srgb, var(--warning) 45%, var(--border));
    background: color-mix(in srgb, var(--warning) 9%, var(--surface));
    color: var(--warning);
  }
  .small {
    font-size: 12px;
  }
  .badge {
    font-size: 11px;
    padding: 1px 7px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--surface2);
  }
  .check {
    gap: 8px;
  }
  .check input {
    width: auto;
  }
  .group {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--border);
  }
  .group:last-child {
    border-bottom: none;
  }
  .grow {
    flex: 1;
  }
  .chips {
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 9px;
    font-size: 12px;
    border-radius: 20px;
    border: 1px solid var(--border);
    background: var(--surface2);
    max-width: 260px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
