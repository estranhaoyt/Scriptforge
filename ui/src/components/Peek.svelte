<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { project } from '../lib/project.svelte';
  import { nav } from '../lib/nav.svelte';
  import { assetUrl } from '../lib/backend';
  import type { Character, Location, Note } from '../lib/types';

  const entry = $derived(nav.peekId ? project.byId.get(nav.peekId) : undefined);
  const e = $derived(entry && !entry.deleted ? entry.entity : null);
  const kind = $derived(e?.entity ?? null);
  const title = $derived(e ? project.nameOf(entry!.id) : null);
  const gallery = $derived(e && (e.entity === 'character' || e.entity === 'location') ? (e as Character | Location).gallery : []);
  const thumbs = $derived(gallery.map((g) => project.media(g.media)).filter((m) => m !== null).slice(0, 6));
  const noun = $derived(kind === 'location' ? 'local' : kind === 'note' ? 'nota' : 'personagem');

  function key(ev: KeyboardEvent) {
    if (ev.key === 'Escape') nav.peekId = null;
  }
</script>

<svelte:window onkeydown={key} />

{#if nav.peekId}
  <aside class="peek" aria-label={t('Ficha rápida')}>
    <header>
      <h3>{title ?? t('Em falta')}</h3>
      <button class="btn icon" aria-label={t('Fechar')} onclick={() => (nav.peekId = null)}>{t('×')}</button>
    </header>
    {#if e && kind}
      {#if thumbs.length}
        <div class="peek-grid">
          {#each thumbs as m}<img src={assetUrl(m!.hash)} alt={m!.name} />{/each}
        </div>
      {/if}
      {#if kind === 'character'}
        {@const c = e as Character}
        {#if c.description}<h4>{t('Descrição')}</h4><p>{c.description}</p>{/if}
        {#if c.arc}<h4>{t('Arco')}</h4><p>{c.arc}</p>{/if}
        {#if !c.description && !c.arc && !thumbs.length}<p class="muted">{t('Ficha ainda vazia.')}</p>{/if}
      {:else if kind === 'location'}
        {@const l = e as Location}
        {#if l.description}<h4>{t('Descrição')}</h4><p>{l.description}</p>{/if}
        {#if !l.description && !thumbs.length}<p class="muted">{t('Ficha ainda vazia.')}</p>{/if}
      {:else if kind === 'note'}
        {@const n = e as Note}
        <p>{n.body || t('Nota vazia.')}</p>
      {/if}
      <button class="btn primary" onclick={() => { nav.openEntity(nav.peekId!, kind); nav.peekId = null; }}>{kind === 'location' ? t('Abrir local') : kind === 'note' ? t('Abrir nota') : t('Abrir ficha')}</button>
    {:else}
      <p class="muted">{t('Isto está no lixo ou foi apagado. Podes restaurá-lo no separador Lixo ou com “Desfazer”.')}</p>
    {/if}
  </aside>
{/if}
