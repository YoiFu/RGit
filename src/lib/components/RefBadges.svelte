<script lang="ts">
  import { app } from '$lib/state.svelte';
  import { parseRefs } from '$lib/graph';
  import { t } from '$lib/i18n';
  import Icon from './Icon.svelte';

  let { refs }: { refs: string[] } = $props();
  let remoteNames = $derived(new Set(app.branches.filter((b) => b.remote).map((b) => b.name.split('/')[0])));
  let labels = $derived(parseRefs(refs, remoteNames));
</script>

{#each labels as l (l.kind + l.name)}
  {@const wt = l.kind === 'local' ? app.worktreeOf(l.name) : undefined}
  <span class="badge {l.kind}" title={wt ? `${l.name} · ${t('wt.inWorktree', { name: wt.name })}` : l.name}
    >{l.kind === 'tag' ? '🏷 ' : ''}{#if wt}<Icon name="worktree" size={11} class="wtc" />{/if}{l.name}</span>
{/each}

<style>
  .badge.head {
    background: var(--accent);
    color: var(--accentText);
    border-color: transparent;
    font-weight: 600;
  }
  .badge.local {
    color: var(--accent);
    border-color: color-mix(in srgb, var(--accent) 50%, transparent);
  }
  .badge.tag {
    color: var(--warning);
    border-color: color-mix(in srgb, var(--warning) 50%, transparent);
  }
</style>
