<script lang="ts" module>
  export function initials(u: { name: string | null; username: string }): string {
    const src = (u.name || u.username).trim();
    const parts = src.split(/[\s._-]+/).filter(Boolean);
    return ((parts[0]?.[0] ?? '?') + (parts[1]?.[0] ?? '')).toUpperCase();
  }

  const COLORS = ['#8957e5', '#1f883d', '#bf8700', '#cf222e', '#0969da', '#1b7c83', '#bf3989', '#953800'];
  export function colorOf(key: string): string {
    let h = 0;
    for (const ch of key) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
    return COLORS[h % COLORS.length];
  }
</script>

<script lang="ts">
  // Chips + search with a dropdown: saved people first (instant), then the project's members as
  // they load. The dropdown is position: fixed so the dialog's scroll area does not clip it.
  import type { ForgeUser } from '$lib/api';
  import type { SavedReviewer } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import Icon from './Icon.svelte';

  let {
    selected = $bindable([]),
    members,
    saved = [],
    loading = null,
    placeholder = '',
    me = null,
  }: {
    selected: ForgeUser[];
    members: ForgeUser[];
    saved?: SavedReviewer[];
    /** Member list progress; null when complete. */
    loading?: { loaded: number; total: number | null } | null;
    placeholder?: string;
    me?: ForgeUser | null;
  } = $props();

  let query = $state('');
  let open = $state(false);
  let hl = $state(0);
  let box: HTMLDivElement | undefined = $state();
  let input: HTMLInputElement | undefined = $state();
  let pos = $state({ top: 0, left: 0, width: 300, up: false });

  const isSel = (u: ForgeUser) => selected.some((s) => s.id === u.id && s.username === u.username);
  const matches = (u: ForgeUser | null, q: string) =>
    !q || !!u && (u.username.toLowerCase().includes(q) || (u.name ?? '').toLowerCase().includes(q));

  let q = $derived(query.trim().toLowerCase().replace(/^@/, ''));
  let savedRows = $derived(
    saved.filter((s) => (s.user ? !isSel(s.user) && matches(s.user, q) : !q || s.query.toLowerCase().includes(q))),
  );
  let savedIds = $derived(new Set(saved.map((s) => s.user?.id).filter(Boolean)));
  let memberRows = $derived(members.filter((u) => !isSel(u) && !savedIds.has(u.id) && matches(u, q)).slice(0, 60));
  /** Rows that can be picked with the keyboard. */
  let pickable = $derived([
    ...savedRows.filter((s) => s.user && s.status !== 'no_access' && s.status !== 'not_found').map((s) => s.user!),
    ...memberRows,
  ]);

  function place() {
    if (!box) return;
    const r = box.getBoundingClientRect();
    const below = window.innerHeight - r.bottom;
    const up = below < 260 && r.top > below;
    pos = { top: up ? r.top - 4 : r.bottom + 4, left: r.left, width: Math.max(r.width, 300), up };
  }

  function show() {
    place();
    open = true;
    hl = 0;
  }

  function pick(u: ForgeUser) {
    if (!isSel(u)) selected = [...selected, u];
    query = '';
    hl = 0;
    input?.focus();
  }

  function remove(u: ForgeUser) {
    selected = selected.filter((s) => s !== u);
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (!open) show();
      hl = Math.min(pickable.length - 1, hl + 1);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      hl = Math.max(0, hl - 1);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const u = pickable[hl];
      if (open && u) pick(u);
    } else if (e.key === 'Backspace' && !query && selected.length) {
      selected = selected.slice(0, -1);
    } else if (e.key === 'Escape' && open) {
      e.stopPropagation();
      open = false;
    }
  }

  $effect(() => {
    if (!open) return;
    const re = () => place();
    window.addEventListener('resize', re);
    window.addEventListener('scroll', re, true);
    return () => {
      window.removeEventListener('resize', re);
      window.removeEventListener('scroll', re, true);
    };
  });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="chips" class:focus={open} bind:this={box} onclick={() => input?.focus()}>
  {#each selected as u (u.id + u.username)}
    <span class="chip">
      <span class="av" style:background={colorOf(u.username)}>{initials(u)}</span>
      {u.name ?? u.username}{#if me && u.id === me.id}&nbsp;<span class="muted">({t('mr.you')})</span>{/if}
      <button class="x" aria-label={t('common.remove')} onclick={(e) => (e.stopPropagation(), remove(u))}><Icon name="x" size={12} /></button>
    </span>
  {/each}
  <input
    bind:this={input}
    bind:value={query}
    {placeholder}
    spellcheck="false"
    onfocus={show}
    oninput={() => (open || show(), (hl = 0))}
    onblur={() => setTimeout(() => (open = false), 150)}
    {onkeydown} />
</div>

{#if open}
  <div class="dd" class:up={pos.up} style:top="{pos.top}px" style:left="{pos.left}px" style:width="{pos.width}px">
    {#if saved.length}
      <div class="grp"><Icon name="star" size={12} /><span class="grow">{t('mr.saved')}</span></div>
      {#each savedRows as s (s.query)}
        {@const off = !s.user || s.status === 'no_access' || s.status === 'not_found'}
        <button
          class="p"
          class:hl={!off && s.user && pickable[hl] === s.user}
          disabled={off}
          title={s.status === 'no_access' ? t('reviewer.noAccessTip') : s.status === 'not_found' ? t('reviewer.notFoundTip') : s.status === 'unknown' ? t('reviewer.unknownTip') : ''}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => s.user && pick(s.user)}>
          <span class="av lg" style:background={colorOf(s.user?.username ?? s.query)}>{s.user ? initials(s.user) : '?'}</span>
          <span class="who">
            <b>{s.user?.name ?? s.user?.username ?? s.query}</b>
            <small>{s.user ? `@${s.user.username}` : ''}{s.query.includes('@') && !s.query.startsWith('@') ? ` · ${s.query}` : ''}</small>
          </span>
          {#if s.status === 'member'}<span class="st ok"><Icon name="check" size={12} />{t('reviewer.member')}</span>
          {:else if s.status === 'no_access'}<span class="st bad"><Icon name="lock" size={12} /></span>
          {:else}<span class="st warn">?</span>{/if}
        </button>
      {:else}
        <div class="empty">{t('mr.noMatch')}</div>
      {/each}
    {/if}
    <div class="grp" class:sep={saved.length > 0}>
      <Icon name="users" size={12} /><span class="grow">{t('mr.members')}</span>
      {#if loading}
        <span class="load"><span class="spin"><Icon name="refresh" size={12} /></span>{loading.total ? `${loading.loaded} / ${loading.total}` : loading.loaded}</span>
      {/if}
    </div>
    {#each memberRows as u (u.id + u.username)}
      <button
        class="p"
        class:hl={pickable[hl] === u}
        onmousedown={(e) => e.preventDefault()}
        onclick={() => pick(u)}>
        <span class="av lg" style:background={colorOf(u.username)}>{initials(u)}</span>
        <span class="who"><b>{u.name ?? u.username}</b><small>@{u.username}</small></span>
      </button>
    {:else}
      {#if loading}
        <div class="skel"></div>
        <div class="skel short"></div>
      {:else}
        <div class="empty">{t('mr.noMatch')}</div>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    padding: 4px 6px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
    min-height: 34px;
    cursor: text;
  }
  .chips.focus {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 22%, transparent);
  }
  .chips input {
    border: none;
    background: transparent;
    width: auto;
    flex: 1;
    min-width: 110px;
    padding: 3px 4px;
    box-shadow: none;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 4px 2px 2px;
    border-radius: 20px;
    background: var(--surface2);
    border: 1px solid var(--border);
    font-size: 12px;
  }
  .x {
    display: inline-flex;
    border: none;
    background: transparent;
    color: var(--muted);
    padding: 0 2px;
  }
  .x:hover {
    color: var(--text);
  }
  .av {
    width: 20px;
    height: 20px;
    border-radius: 50%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 9px;
    font-weight: 700;
    color: #fff;
    flex: none;
  }
  .av.lg {
    width: 26px;
    height: 26px;
    font-size: 10.5px;
  }
  .dd {
    position: fixed;
    z-index: 300;
    max-height: 300px;
    overflow: auto;
    background: var(--surface-solid, var(--surface));
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 14px 34px rgba(0, 0, 0, 0.4);
  }
  .dd.up {
    transform: translateY(-100%);
  }
  .grp {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 7px 12px 4px;
    font-size: 11px;
    font-weight: 700;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .grp.sep {
    border-top: 1px solid var(--border);
    margin-top: 4px;
  }
  .grow {
    flex: 1;
  }
  .load {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    text-transform: none;
    font-weight: 500;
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
  .p {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    padding: 6px 12px;
    border: none;
    background: transparent;
    text-align: left;
  }
  .p:hover:not(:disabled),
  .p.hl {
    background: var(--surface2);
  }
  .p:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .who {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    line-height: 1.3;
  }
  .who small {
    color: var(--muted);
    font-size: 11.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .st {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    font-size: 11.5px;
    font-weight: 600;
  }
  .ok {
    color: var(--success);
  }
  .warn {
    color: var(--warning);
  }
  .bad {
    color: var(--danger);
  }
  .empty {
    padding: 6px 12px;
    color: var(--muted);
    font-size: 12px;
  }
  .skel {
    height: 26px;
    margin: 4px 12px;
    border-radius: 6px;
    background: var(--surface2);
    animation: pulse 1.2s ease-in-out infinite;
  }
  .skel.short {
    width: 60%;
  }
  @keyframes pulse {
    50% {
      opacity: 0.5;
    }
  }
</style>
