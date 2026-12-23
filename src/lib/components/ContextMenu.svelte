<script lang="ts">
  import { app } from '$lib/state.svelte';
  import Icon from './Icon.svelte';

  let el: HTMLDivElement | undefined = $state();
  let subEl: HTMLDivElement | undefined = $state();
  let pos = $state({ x: 0, y: 0 });
  let open = $state(-1);
  let subPos = $state({ x: 0, y: 0, for: -1 });
  const rows: HTMLElement[] = $state([]);
  let timer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    if (!app.menu || !el) return;
    const r = el.getBoundingClientRect();
    pos = {
      x: Math.min(app.menu.x, window.innerWidth - r.width - 8),
      y: Math.min(app.menu.y, window.innerHeight - r.height - 8),
    };
  });

  $effect(() => {
    void app.menu;
    open = -1;
  });

  $effect(() => {
    if (open < 0 || !subEl || !rows[open]) return;
    const row = rows[open].getBoundingClientRect();
    const s = subEl.getBoundingClientRect();
    let x = row.right + 4;
    if (x + s.width > window.innerWidth - 8) x = Math.max(8, row.left - s.width - 4);
    const y = Math.max(8, Math.min(row.top - 5, window.innerHeight - s.height - 8));
    subPos = { x, y, for: open };
  });

  function close() {
    clearTimeout(timer);
    app.menu = null;
  }

  // Delay switching away so the pointer can travel diagonally from the parent row into the submenu.
  function hover(i: number) {
    clearTimeout(timer);
    if (i === open) return;
    timer = setTimeout(() => (open = i), open >= 0 ? 200 : 0);
  }
</script>

<svelte:window onmousedown={(e) => el && !el.contains(e.target as Node) && close()} onblur={close} onkeydown={(e) => e.key === 'Escape' && close()} />

{#if app.menu}
  <div class="menu" bind:this={el} style:left="{pos.x || app.menu.x}px" style:top="{pos.y || app.menu.y}px" role="menu">
    {#each app.menu.items as item, i (i)}
      {#if item.separator}
        <div class="sep"></div>
      {:else if item.children}
        <button
          bind:this={rows[i]}
          class="has-sub"
          class:danger={item.danger}
          class:active={open === i}
          disabled={item.disabled}
          role="menuitem"
          aria-haspopup="menu"
          aria-expanded={open === i}
          onmouseenter={() => hover(i)}
          onclick={() => {
            clearTimeout(timer);
            open = i;
          }}><span class="label">{item.label}</span><Icon name="chevron-right" size={12} /></button>
        {#if open === i}
          <div
            class="menu sub"
            bind:this={subEl}
            style:left="{subPos.x}px"
            style:top="{subPos.y}px"
            style:visibility={subPos.for === i ? 'visible' : 'hidden'}
            role="menu"
            tabindex="-1"
            onmouseenter={() => clearTimeout(timer)}>
            {#each item.children as child, j (j)}
              {#if child.separator}
                <div class="sep"></div>
              {:else}
                <button
                  class:danger={child.danger}
                  disabled={child.disabled}
                  role="menuitem"
                  onclick={() => {
                    close();
                    child.action?.();
                  }}>{child.label}</button>
              {/if}
            {/each}
          </div>
        {/if}
      {:else}
        <button
          class:danger={item.danger}
          disabled={item.disabled}
          role="menuitem"
          onmouseenter={() => hover(-1)}
          onclick={() => {
            close();
            item.action?.();
          }}>{item.label}</button>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .menu {
    position: fixed;
    z-index: 200;
    min-width: 200px;
    max-width: 360px;
    padding: 4px;
    background: var(--surface-solid, var(--surface));
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.4);
  }
  .menu.sub {
    z-index: 201;
  }
  button {
    display: block;
    width: 100%;
    text-align: left;
    padding: 6px 10px;
    border: none;
    background: transparent;
    border-radius: 5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  button.has-sub {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .has-sub .label {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  button:hover:not(:disabled),
  button.active:not(:disabled) {
    background: var(--accent);
    color: var(--accentText);
  }
  button:disabled {
    opacity: 0.45;
  }
  button.danger {
    color: var(--danger);
  }
  button.danger:hover {
    background: var(--danger);
    color: #fff;
  }
  .sep {
    height: 1px;
    background: var(--border);
    margin: 4px 0;
  }
</style>
