<script lang="ts">
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { tour, TOURS } from '$lib/tour.svelte';
  import Icon from './Icon.svelte';

  const basicsSteps = TOURS.find((d) => d.id === 'basics')!.steps.length;

  function choose(guide: boolean) {
    app.config.welcomeDone = true;
    tour.start(guide ? 'basics' : 'pointer');
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      choose(false);
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="backdrop">
  <div class="welcome" role="dialog" aria-modal="true" aria-labelledby="welcome-title">
    <div class="top">
      <img src="/favicon.svg" alt="" width="44" height="44" />
      <div>
        <h2 id="welcome-title">{t('tour.welcome.title')}</h2>
        <div class="muted">{t('tour.welcome.subtitle')}</div>
      </div>
    </div>
    <div>{t('tour.welcome.q')}</div>
    <button class="choice" onclick={() => choose(false)}>
      <span class="ic"><Icon name="check" /></span>
      <span><b>{t('tour.welcome.skip')}</b><span class="muted">{t('tour.welcome.skipHint')}</span></span>
    </button>
    <!-- svelte-ignore a11y_autofocus -->
    <button class="choice rec" autofocus onclick={() => choose(true)}>
      <span class="ic acc"><Icon name="play" /></span>
      <span><b>{t('tour.welcome.guide')}</b><span class="muted">{t('tour.welcome.guideHint', { n: basicsSteps })}</span></span>
    </button>
    <!-- eslint-disable-next-line svelte/no-at-html-tags -->
    <footer class="muted">{@html t('tour.welcome.footer')}</footer>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 120;
    background: rgba(0, 0, 0, 0.45);
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding-top: 12vh;
  }
  .welcome {
    width: 480px;
    max-width: calc(100vw - 40px);
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 22px 22px 0;
    background: var(--surface-solid, var(--surface));
    border: 1px solid var(--border);
    border-radius: 12px;
    box-shadow: 0 20px 60px rgba(0, 0, 0, 0.45);
    animation: pop 0.16s ease-out;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  h2 {
    margin: 0;
    font-size: 17px;
  }
  .choice {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    padding: 12px 14px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg-solid, var(--bg));
    text-align: left;
    width: 100%;
  }
  .choice:hover,
  .choice:focus-visible {
    border-color: var(--accent);
  }
  .choice.rec {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 18%, transparent);
  }
  .choice b {
    display: block;
    margin-bottom: 2px;
  }
  .ic {
    width: 34px;
    height: 34px;
    border-radius: 8px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--surface2);
    flex: none;
  }
  .ic.acc {
    color: var(--accent);
  }
  footer {
    margin: 0 -22px;
    padding: 12px 22px;
    border-top: 1px solid var(--border);
    font-size: 12px;
  }
  @keyframes pop {
    from {
      opacity: 0;
      transform: translateY(-8px) scale(0.98);
    }
  }
</style>
