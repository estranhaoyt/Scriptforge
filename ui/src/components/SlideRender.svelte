<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { project } from '../lib/project.svelte';
  import { assetUrl } from '../lib/backend';
  import type { Character, Location, Note, Slide, SlideItem } from '../lib/types';

  /** Desenha um slide. Os tamanhos usam `cqw` (largura do próprio slide), por isso serve igual no editor e a ecrã inteiro. */
  let { slide }: { slide: Slide } = $props();

  function info(item: SlideItem) {
    if (item.type === 'text') return { kind: 'text' as const, text: item.text };
    if (item.type === 'image') {
      const m = project.media(item.media);
      return { kind: 'image' as const, hash: m?.hash ?? null, alt: m?.name ?? '' };
    }
    const e = project.byId.get(item.target);
    const missing = !e || e.deleted;
    const en = e?.entity;
    let hash: string | null = null;
    let text = '';
    if (en && !missing) {
      if (en.entity === 'character' || en.entity === 'location') {
        const g = (en as Character | Location).gallery[0];
        hash = g ? (project.media(g.media)?.hash ?? null) : null;
        text = (en as Character | Location).description;
      } else if (en.entity === 'note') text = (en as Note).body;
    }
    return {
      kind: 'entity' as const,
      missing,
      type: en?.entity ?? 'missing',
      name: project.nameOf(item.target) ?? t('em falta'),
      hash,
      text: text.length > 140 ? text.slice(0, 139) + '…' : text,
    };
  }
  const items = $derived(slide.items.map(info));
</script>

<div class={`slide ${slide.layout}`}>
  {#if slide.title}<h2 class="slide-title">{slide.title}</h2>{/if}
  <div class="slide-items n{Math.min(items.length, 9)}">
    {#each items as it, i (i)}
      {#if it.kind === 'text'}
        <p class="s-text">{it.text}</p>
      {:else if it.kind === 'image'}
        {#if it.hash}<img class="s-image" src={assetUrl(it.hash)} alt={it.alt} />{:else}<div class="s-image missing">{t('imagem em falta')}</div>{/if}
      {:else}
        <figure class="s-entity {it.type}" class:missing={it.missing}>
          {#if it.hash}<img src={assetUrl(it.hash)} alt="" />{:else}<div class="s-ph">{it.name.slice(0, 1).toUpperCase()}</div>{/if}
          <figcaption>
            <strong>{it.name}</strong>
            {#if it.missing}<small>{t('no lixo ou apagado')}</small>{:else if it.text}<small>{it.text}</small>{/if}
          </figcaption>
        </figure>
      {/if}
    {/each}
  </div>
  {#if !slide.title && !items.length}<p class="s-empty">{t('Slide vazio')}</p>{/if}
</div>
