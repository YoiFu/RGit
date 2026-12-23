<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '$lib/state.svelte';

  let { children, width = 340, align = 'left' }: { children: Snippet; width?: number; align?: 'left' | 'right' } = $props();
  let el: HTMLDivElement | undefined = $state();

  function onmousedown(e: MouseEvent) {
    const target = e.target as HTMLElement;
    if (el && !el.contains(target) && !target.closest('.tb, .menu, .tour-layer, [data-popover-toggle]')) app.popover = null;
  }
</script>

<svelte:window {onmousedown} onkeydown={(e) => e.key === 'Escape' && !app.menu && (app.popover = null)} />

<div class="popover" class:right={align === 'right'} bind:this={el} style:width="{width}px">
  {@render children()}
</div>

<style>
  .popover {
    position: absolute;
    top: calc(100% + 4px);
    left: 6px;
    z-index: 50;
    max-height: min(560px, calc(100vh - 80px));
    display: flex;
    flex-direction: column;
    background: var(--surface-solid, var(--surface));
    border: 1px solid var(--border);
    border-radius: 10px;
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.4);
    overflow: hidden;
    animation: drop 0.12s ease-out;
  }
  .popover.right {
    left: auto;
    right: 0;
  }
  @keyframes drop {
    from {
      opacity: 0;
      transform: translateY(-6px);
    }
  }
</style>
