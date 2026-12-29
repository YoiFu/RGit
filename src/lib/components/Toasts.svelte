<script lang="ts">
  import { app } from '$lib/state.svelte';
  import Icon from './Icon.svelte';
</script>

<div class="toasts">
  {#each app.toasts as toast (toast.id)}
    <div class="toast {toast.kind}" role="status">
      <Icon name={toast.kind === 'error' ? 'alert' : 'check'} />
      <pre>{toast.text}</pre>
      {#if toast.action}
        <button class="btn sm" onclick={() => (app.dismiss(toast.id), toast.action!.run())}>{toast.action.label}</button>
      {/if}
      <button class="icon-btn" onclick={() => app.dismiss(toast.id)} aria-label="Dismiss"><Icon name="x" size={14} /></button>
    </div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    right: 16px;
    bottom: 16px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    z-index: 300;
    max-width: 460px;
  }
  .toast {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 10px 8px 10px 12px;
    background: var(--surface-solid, var(--surface));
    border: 1px solid var(--border);
    border-left: 3px solid var(--accent);
    border-radius: 8px;
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.35);
    animation: slide 0.18s ease-out;
  }
  .toast.error {
    border-left-color: var(--danger);
    color: var(--text);
  }
  .toast.error :global(svg:first-child) {
    color: var(--danger);
    margin-top: 2px;
  }
  .toast.success {
    border-left-color: var(--success);
  }
  pre {
    margin: 0;
    flex: 1;
    font-family: var(--font);
    white-space: pre-wrap;
    word-break: break-word;
    max-height: 200px;
    overflow: auto;
    user-select: text;
  }
  @keyframes slide {
    from {
      opacity: 0;
      transform: translateX(20px);
    }
  }
</style>
