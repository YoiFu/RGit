<script lang="ts" generics="T">
  import type { Snippet } from 'svelte';

  let {
    items,
    rowHeight,
    row,
    onEnd,
    scrollTo = $bindable(null),
  }: {
    items: T[];
    rowHeight: number;
    row: Snippet<[T, number]>;
    onEnd?: () => void;
    scrollTo?: number | null;
  } = $props();

  let viewport: HTMLDivElement | undefined = $state();
  let scrollTop = $state(0);
  let height = $state(400);
  const overscan = 8;

  let start = $derived(Math.max(0, Math.floor(scrollTop / rowHeight) - overscan));
  let end = $derived(Math.min(items.length, Math.ceil((scrollTop + height) / rowHeight) + overscan));
  let visible = $derived(items.slice(start, end));

  $effect(() => {
    if (end >= items.length - 5 && items.length > 0) onEnd?.();
  });

  $effect(() => {
    if (scrollTo === null || !viewport) return;
    const top = scrollTo * rowHeight;
    if (top < viewport.scrollTop || top + rowHeight > viewport.scrollTop + height) {
      viewport.scrollTop = Math.max(0, top - height / 2);
    }
    scrollTo = null;
  });
</script>

<div class="viewport" bind:this={viewport} bind:clientHeight={height} onscroll={(e) => (scrollTop = e.currentTarget.scrollTop)}>
  <div style:height="{items.length * rowHeight}px" style:position="relative">
    <div style:transform="translateY({start * rowHeight}px)">
      {#each visible as item, i (start + i)}
        <div style:height="{rowHeight}px">{@render row(item, start + i)}</div>
      {/each}
    </div>
  </div>
</div>

<style>
  .viewport {
    flex: 1;
    overflow-y: auto;
    overflow-x: hidden;
    min-height: 0;
  }
</style>
