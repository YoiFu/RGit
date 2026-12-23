<script lang="ts">
  // Custom title bar for Windows (the native one is turned off in tauri.windows.conf.json), so the
  // whole window follows the app theme. macOS keeps its native title bar.
  import { onMount } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { t } from '$lib/i18n';

  let { title }: { title: string } = $props();

  const win = getCurrentWindow();
  let maximized = $state(false);
  let focused = $state(true);

  onMount(() => {
    const sync = () => win.isMaximized().then((m) => (maximized = m)).catch(() => {});
    sync();
    const unResize = win.onResized(sync);
    const unFocus = win.onFocusChanged(({ payload }) => (focused = payload));
    return () => {
      unResize.then((un) => un());
      unFocus.then((un) => un());
    };
  });
</script>

<div class="titlebar" class:blur={!focused} data-tauri-drag-region>
  <img class="logo" src="/favicon.png" alt="" draggable="false" />
  <span class="title ellipsis">{title}</span>
  <div class="controls">
    <button tabindex="-1" aria-label={t('window.minimize')} title={t('window.minimize')} onclick={() => win.minimize()}>
      <svg width="10" height="10" viewBox="0 0 10 10"><path d="M0 5h10" stroke="currentColor" /></svg>
    </button>
    <button
      tabindex="-1"
      aria-label={maximized ? t('window.restore') : t('window.maximize')}
      title={maximized ? t('window.restore') : t('window.maximize')}
      onclick={() => win.toggleMaximize()}>
      {#if maximized}
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor">
          <path d="M2.5 2.5V0.5h7v7h-2" /><rect x="0.5" y="2.5" width="7" height="7" />
        </svg>
      {:else}
        <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor"><rect x="0.5" y="0.5" width="9" height="9" /></svg>
      {/if}
    </button>
    <button class="close" tabindex="-1" aria-label={t('common.close')} title={t('common.close')} onclick={() => win.close()}>
      <svg width="10" height="10" viewBox="0 0 10 10"><path d="M0 0l10 10M10 0L0 10" stroke="currentColor" stroke-width="1.1" /></svg>
    </button>
  </div>
</div>

<style>
  .titlebar {
    display: flex;
    align-items: center;
    height: 32px;
    flex: none;
    background: var(--bg);
    color: var(--text);
    border-bottom: 1px solid var(--border);
    user-select: none;
    -webkit-user-select: none;
  }
  .logo {
    width: 16px;
    height: 16px;
    margin: 0 10px 0 12px;
    pointer-events: none;
  }
  .title {
    flex: 1;
    min-width: 0;
    font-size: 12px;
    pointer-events: none;
  }
  .blur .title,
  .blur .logo {
    opacity: 0.6;
  }
  .controls {
    display: flex;
    height: 100%;
  }
  .controls button {
    width: 46px;
    height: 100%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: none;
    border-radius: 0;
    background: transparent;
    color: var(--text);
  }
  .controls button:hover {
    background: var(--surface2);
  }
  .controls button:active {
    background: var(--border);
  }
  .controls .close:hover {
    background: #c42b1c;
    color: #fff;
  }
  .controls .close:active {
    background: #b22a1b;
    color: #fff;
  }
  .blur .controls button:not(:hover) {
    color: var(--muted);
  }
</style>
