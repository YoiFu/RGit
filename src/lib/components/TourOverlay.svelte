<script lang="ts">
  import { app } from '$lib/state.svelte';
  import { t } from '$lib/i18n';
  import { tour, TOURS } from '$lib/tour.svelte';
  import Icon from './Icon.svelte';

  interface Box {
    x: number;
    y: number;
    w: number;
    h: number;
  }

  const PAD = 4;
  const GAP = 14;
  const MARGIN = 12;

  let box: Box | null = $state(null);
  let vw = $state(window.innerWidth);
  let vh = $state(window.innerHeight);
  let cardW = $state(340);
  let cardH = $state(180);

  // Fallbacks only cover the moment between the tour ending and this component unmounting.
  let def = $derived(tour.active ?? TOURS[0]);
  let step = $derived(tour.step ?? def.steps[0]);
  let last = $derived(tour.index === def.steps.length - 1);
  let single = $derived(def.steps.length === 1);
  let noRepo = $derived(!!step.needsRepo && !app.repo);

  function measure(): Box | null {
    const s = tour.step;
    if (!s?.target || (s.needsRepo && !app.repo)) return null;
    for (const sel of s.target) {
      let rects = [...document.querySelectorAll(sel)].map((el) => el.getBoundingClientRect()).filter((r) => r.width > 0 && r.height > 0);
      if (!rects.length) continue;
      if (s.first) rects = rects.slice(0, 1);
      const x = Math.min(...rects.map((r) => r.left));
      const y = Math.min(...rects.map((r) => r.top));
      const w = Math.max(...rects.map((r) => r.right)) - x;
      const h = Math.max(...rects.map((r) => r.bottom)) - y;
      return { x: Math.round(x - PAD), y: Math.round(y - PAD), w: Math.round(w + PAD * 2), h: Math.round(h + PAD * 2) };
    }
    return null;
  }

  // Targets move while popovers animate and dialogs load, so follow them every frame.
  $effect(() => {
    let raf = 0;
    const loop = () => {
      const b = measure();
      if (JSON.stringify(b) !== JSON.stringify(box)) box = b;
      if (vw !== window.innerWidth) vw = window.innerWidth;
      if (vh !== window.innerHeight) vh = window.innerHeight;
      raf = requestAnimationFrame(loop);
    };
    loop();
    return () => cancelAnimationFrame(raf);
  });

  type Side = 'bottom' | 'top' | 'right' | 'left' | 'inside' | 'center';

  let place = $derived.by((): { side: Side; x: number; y: number; arrow: number } => {
    const clampX = (x: number) => Math.max(MARGIN, Math.min(vw - cardW - MARGIN, x));
    const clampY = (y: number) => Math.max(MARGIN, Math.min(vh - cardH - MARGIN, y));
    if (!box) return { side: 'center', x: (vw - cardW) / 2, y: Math.max(MARGIN, (vh - cardH) / 2 - 40), arrow: 0 };
    const b = box;
    const cx = b.x + b.w / 2;
    const cy = b.y + b.h / 2;
    if (b.y + b.h + GAP + cardH + MARGIN <= vh) {
      const x = clampX(b.x + b.w > vw / 2 && b.w < cardW ? b.x + b.w - cardW : b.x);
      return { side: 'bottom', x, y: b.y + b.h + GAP, arrow: Math.max(14, Math.min(cardW - 26, cx - x - 6)) };
    }
    if (b.x + b.w + GAP + cardW + MARGIN <= vw) {
      const y = clampY(b.y);
      return { side: 'right', x: b.x + b.w + GAP, y, arrow: Math.max(14, Math.min(cardH - 26, cy - y - 6)) };
    }
    if (b.x - GAP - cardW >= MARGIN) {
      const y = clampY(b.y);
      return { side: 'left', x: b.x - GAP - cardW, y, arrow: Math.max(14, Math.min(cardH - 26, cy - y - 6)) };
    }
    if (b.y - GAP - cardH >= MARGIN) {
      const x = clampX(b.x);
      return { side: 'top', x, y: b.y - GAP - cardH, arrow: Math.max(14, Math.min(cardW - 26, cx - x - 6)) };
    }
    return { side: 'inside', x: clampX(b.x + b.w - cardW - 20), y: clampY(b.y + b.h - cardH - 20), arrow: 0 };
  });

  function onkey(e: KeyboardEvent) {
    // The rest of the app must not react to keys while the tour covers it (Enter could submit a dialog).
    e.stopImmediatePropagation();
    if (e.key === 'Tab') return;
    e.preventDefault();
    if (e.key === 'Escape') tour.skip();
    else if (e.key === 'ArrowRight' || e.key === 'Enter') tour.next();
    else if (e.key === 'ArrowLeft') tour.back();
  }

  $effect(() => {
    window.addEventListener('keydown', onkey, true);
    return () => window.removeEventListener('keydown', onkey, true);
  });

  function block(e: Event) {
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<!-- Mouse presses must not reach window listeners that close the menu a step is showing. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="tour-layer" onmousedown={(e) => e.stopPropagation()}>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="blocker" class:dim={!box} onmousedown={block} onclick={block} oncontextmenu={block} onwheel={block}></div>
  {#if box}
    <div class="spot" style:left="{box.x}px" style:top="{box.y}px" style:width="{box.w}px" style:height="{box.h}px"></div>
  {/if}
  <div
    class="card {place.side}"
    role="dialog"
    aria-label={t(def.name)}
    style:left="{place.x}px"
    style:top="{place.y}px"
    style:--arrow="{place.arrow}px"
    bind:offsetWidth={cardW}
    bind:offsetHeight={cardH}>
    <div class="head">
      <Icon name={def.icon} size={12} class={def.id === 'worktree' ? 'wtc' : ''} />
      <span>{single ? t(def.name) : `${t(def.name)} · ${tour.index + 1} / ${def.steps.length}`}</span>
      <button class="icon-btn x" title={t('tour.skip')} aria-label={t('tour.skip')} onclick={() => tour.skip()}><Icon name="x" size={13} /></button>
    </div>
    <h3>{t(step.title)}</h3>
    <!-- eslint-disable-next-line svelte/no-at-html-tags -->
    <p>{@html step.body()}</p>
    {#if noRepo}<p class="hint"><Icon name="info" size={13} />{t('tour.needsRepo')}</p>{/if}
    <div class="foot">
      {#if !single}
        <div class="dots">
          {#each def.steps as _, i (i)}<b class:on={i === tour.index}></b>{/each}
        </div>
        {#if !last}<button class="btn sm ghost" onclick={() => tour.skip()}>{t('tour.skip')}</button>{/if}
        <button class="btn sm" disabled={tour.index === 0} onclick={() => tour.back()}>{t('tour.back')}</button>
      {/if}
      <button class="btn sm primary" onclick={() => tour.next()}>{single ? t('tour.gotIt') : last ? t('tour.done') : t('tour.next')}</button>
    </div>
  </div>
</div>

<style>
  .tour-layer {
    position: fixed;
    inset: 0;
    z-index: 1000;
  }
  .blocker {
    position: absolute;
    inset: 0;
  }
  .blocker.dim {
    background: rgba(0, 0, 0, 0.6);
  }
  .spot {
    position: absolute;
    border-radius: 8px;
    box-shadow: 0 0 0 9999px rgba(0, 0, 0, 0.6);
    outline: 2px solid var(--accent);
    outline-offset: 0;
    pointer-events: none;
    transition:
      left 0.18s,
      top 0.18s,
      width 0.18s,
      height 0.18s;
  }
  .card {
    position: absolute;
    width: 340px;
    background: var(--surface-solid, var(--surface));
    border: 1px solid var(--border);
    border-radius: 10px;
    box-shadow: 0 18px 48px rgba(0, 0, 0, 0.5);
    transition:
      left 0.18s,
      top 0.18s;
  }
  .card::before {
    content: '';
    position: absolute;
    width: 12px;
    height: 12px;
    background: var(--surface-solid, var(--surface));
    border-left: 1px solid var(--border);
    border-top: 1px solid var(--border);
  }
  .card.bottom::before {
    top: -7px;
    left: var(--arrow);
    transform: rotate(45deg);
  }
  .card.top::before {
    bottom: -7px;
    left: var(--arrow);
    transform: rotate(225deg);
  }
  .card.right::before {
    left: -7px;
    top: var(--arrow);
    transform: rotate(-45deg);
  }
  .card.left::before {
    right: -7px;
    top: var(--arrow);
    transform: rotate(135deg);
  }
  .card.center::before,
  .card.inside::before {
    display: none;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px 0;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--muted);
  }
  .head .x {
    margin-left: auto;
    width: 22px;
    height: 22px;
  }
  h3 {
    margin: 6px 12px 4px;
    font-size: 14px;
  }
  p {
    margin: 0 12px 10px;
    font-size: 12.5px;
    line-height: 1.5;
  }
  p :global(kbd) {
    font-family: var(--mono);
    font-size: 11px;
    padding: 0 5px;
    border-radius: 4px;
    border: 1px solid var(--border);
    background: var(--surface2);
  }
  .hint {
    display: flex;
    gap: 6px;
    align-items: center;
    color: var(--muted);
  }
  .foot {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
    padding: 10px 12px;
    border-top: 1px solid var(--border);
  }
  .dots {
    display: flex;
    gap: 4px;
    margin-right: auto;
  }
  .dots b {
    width: 6px;
    height: 6px;
    border-radius: 3px;
    background: var(--border);
    transition: width 0.15s;
  }
  .dots b.on {
    width: 16px;
    background: var(--accent);
  }
</style>
