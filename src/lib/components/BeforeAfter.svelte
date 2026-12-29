<script lang="ts">
  // "Before → After" pictures of an operation, plus the conflict check result under them.
  import type { Prediction } from '$lib/api';
  import { t } from '$lib/i18n';
  import Icon from './Icon.svelte';
  import MiniGraph, { type MiniEdge, type MiniRow } from './MiniGraph.svelte';

  let {
    before,
    after,
    beforeEdges = [],
    afterEdges = [],
    prediction = undefined,
    checking = false,
    okText = '',
  }: {
    before: MiniRow[];
    after: MiniRow[];
    beforeEdges?: MiniEdge[];
    afterEdges?: MiniEdge[];
    /** undefined = no line; null = not known yet. */
    prediction?: { status: Prediction['status']; files: string[] } | null;
    checking?: boolean;
    okText?: string;
  } = $props();
</script>

<div class="ba">
  <div class="col"><span class="cap">{t('rewrite.before')}</span><MiniGraph rows={before} edges={beforeEdges} /></div>
  <span class="to"><Icon name="arrow-right" /></span>
  <div class="col"><span class="cap">{t('rewrite.after')}</span><MiniGraph rows={after} edges={afterEdges} /></div>
</div>
{#if checking}
  <div class="pred"><span class="spin"><Icon name="refresh" size={14} /></span>{t('rewrite.checking')}</div>
{:else if prediction?.status === 'clean'}
  <div class="pred ok"><Icon name="check" size={14} />{okText || t('rewrite.clean')}<small>{t('rewrite.cleanHint')}</small></div>
{:else if prediction?.status === 'conflicts'}
  <div class="pred warn">
    <Icon name="alert" size={14} />{t('rewrite.conflicts', { n: prediction.files.length })}
    <span class="files">{#each prediction.files.slice(0, 6) as f (f)}<code>{f}</code>{/each}{#if prediction.files.length > 6}<code>+{prediction.files.length - 6}</code>{/if}</span>
  </div>
{:else if prediction?.status === 'unknown'}
  <div class="pred"><Icon name="help" size={14} />{t('rewrite.unknown')}</div>
{/if}

<style>
  .ba {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg);
    overflow-x: auto;
  }
  .col {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .cap {
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .to {
    color: var(--muted);
    display: flex;
  }
  .pred {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    padding: 8px 12px;
    border-radius: 8px;
    font-weight: 600;
    background: var(--surface2);
    color: var(--muted);
  }
  .pred small {
    font-weight: 400;
    color: var(--muted);
  }
  .pred.ok {
    background: color-mix(in srgb, var(--success) 12%, transparent);
    color: var(--success);
  }
  .pred.warn {
    background: color-mix(in srgb, var(--warning) 13%, transparent);
    color: var(--warning);
  }
  .files {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  code {
    font-size: 11.5px;
    padding: 1px 6px;
    border-radius: 4px;
    background: var(--surface2);
    color: var(--text);
    font-weight: 400;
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
</style>
