<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { onMount } from 'svelte';
  import { tour, steps } from '../lib/tour.svelte';

  let rect = $state<{ x: number; y: number; w: number; h: number } | null>(null);
  let vw = $state(window.innerWidth);
  let vh = $state(window.innerHeight);
  let cardEl = $state<HTMLDivElement>();
  let cardH = $state(220);

  const step = $derived(tour.step);
  const done = $derived(step.done ? step.done() : false);
  const interactive = $derived(!!step.done);

  // O alvo pode aparecer depois (cenas, menções...): procura-o com frequência.
  function measure() {
    vw = window.innerWidth;
    vh = window.innerHeight;
    if (cardEl) cardH = cardEl.offsetHeight;
    if (!tour.active || !step.target || step.center) {
      rect = null;
      return;
    }
    const el = document.querySelector(step.target) as HTMLElement | null;
    if (!el) {
      rect = null;
      return;
    }
    const r = el.getBoundingClientRect();
    if (r.width === 0 && r.height === 0) {
      rect = null;
      return;
    }
    // Alvos enormes (a página inteira) destacam-se só na parte visível.
    const x = Math.max(r.left, 0), y = Math.max(r.top, 0);
    const w = Math.min(r.right, vw) - x, h = Math.min(r.bottom, vh) - y;
    const next = { x, y, w, h };
    if (!rect || rect.x !== x || rect.y !== y || rect.w !== w || rect.h !== h) rect = next;
  }

  onMount(() => {
    const id = setInterval(measure, 250);
    window.addEventListener('resize', measure);
    return () => {
      clearInterval(id);
      window.removeEventListener('resize', measure);
    };
  });
  $effect(() => {
    void tour.index;
    void tour.active;
    measure();
  });

  // Passos interativos avançam sozinhos, com uma pausa para ver o "feito".
  $effect(() => {
    if (!tour.active || !done) return;
    const at = tour.index;
    const t = setTimeout(() => tour.active && tour.index === at && tour.next(), 1100);
    return () => clearTimeout(t);
  });

  const CARD_W = 340;
  const pos = $derived.by(() => {
    if (!rect) return { left: (vw - CARD_W) / 2, top: Math.max(24, (vh - cardH) / 2) };
    const gap = 16;
    const fitsRight = rect.x + rect.w + gap + CARD_W < vw;
    const fitsLeft = rect.x - gap - CARD_W > 0;
    const fitsBelow = rect.y + rect.h + gap + cardH < vh;
    let left: number, top: number;
    if (rect.w < vw * 0.6 && fitsRight) {
      left = rect.x + rect.w + gap;
      top = rect.y;
    } else if (rect.w < vw * 0.6 && fitsLeft) {
      left = rect.x - gap - CARD_W;
      top = rect.y;
    } else if (fitsBelow) {
      left = rect.x + rect.w / 2 - CARD_W / 2;
      top = rect.y + rect.h + gap;
    } else {
      // alvo grande: o cartão fica no canto inferior direito, dentro do alvo
      left = vw - CARD_W - 24;
      top = vh - cardH - 24;
    }
    return { left: Math.min(Math.max(12, left), vw - CARD_W - 12), top: Math.min(Math.max(12, top), vh - cardH - 12) };
  });
</script>

{#if tour.active}
  {#if rect}
    <div class="tour-spot" style="left:{rect.x - 6}px;top:{rect.y - 6}px;width:{rect.w + 12}px;height:{rect.h + 12}px"></div>
  {:else}
    <div class="tour-dim" style:pointer-events={step.center ? 'auto' : 'none'}></div>
  {/if}

  <div class="tour-card" bind:this={cardEl} role="dialog" aria-label={t('Tutorial')} style="left:{pos.left}px;top:{pos.top}px;width:{CARD_W}px">
    <div class="tour-top">
      <span class="tour-count">{t('Passo {n} de {total}', { n: tour.index + 1, total: steps.length })}</span>
      <button class="tour-skip" onclick={() => tour.finish()}>{t('Sair do tutorial')}</button>
    </div>
    <h3 class="tour-title">{t(step.title)}</h3>
    <p>{t(step.body)}</p>
    {#if interactive}
      <p class="tour-hint" class:ok={done}>{done ? t('✓ Feito') : t(step.hint ?? '')}</p>
    {/if}
    <div class="tour-actions">
      <div class="dots" aria-hidden="true">
        {#each steps as _, i}<span class:on={i === tour.index}></span>{/each}
      </div>
      <div class="row">
        {#if tour.index > 0}<button class="btn small" onclick={() => tour.prev()}>{t('Anterior')}</button>{/if}
        {#if tour.index === steps.length - 1}
          <button class="btn primary small" onclick={() => tour.finish()}>{t('Concluir')}</button>
        {:else}
          <button class="btn small" class:primary={!interactive || done} onclick={() => tour.next()}>
            {tour.index === 0 ? t('Começar') : interactive && !done ? t('Saltar passo') : t('Seguinte')}
          </button>
        {/if}
      </div>
    </div>
  </div>
{/if}
