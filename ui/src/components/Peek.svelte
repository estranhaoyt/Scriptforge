<script lang="ts">
  import { project } from '../lib/project.svelte';
  import { nav } from '../lib/nav.svelte';
  import { assetUrl } from '../lib/backend';
  import type { Character } from '../lib/types';

  const entry = $derived(nav.peekId ? project.byId.get(nav.peekId) : undefined);
  const ch = $derived(entry && entry.entity.entity === 'character' ? (entry.entity as Character) : null);
  const thumbs = $derived((ch?.gallery ?? []).map((g) => project.media(g.media)).filter((m) => m !== null).slice(0, 6));

  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') nav.peekId = null;
  }
</script>

<svelte:window onkeydown={key} />

{#if nav.peekId}
  <aside class="peek" aria-label="Ficha rápida">
    <header>
      <h3>{ch?.name ?? 'Em falta'}</h3>
      <button class="btn icon" aria-label="Fechar" onclick={() => (nav.peekId = null)}>×</button>
    </header>
    {#if ch && entry && !entry.deleted}
      {#if thumbs.length}
        <div class="peek-grid">
          {#each thumbs as m}<img src={assetUrl(m!.hash)} alt={m!.name} />{/each}
        </div>
      {/if}
      {#if ch.description}<h4>Descrição</h4><p>{ch.description}</p>{/if}
      {#if ch.arc}<h4>Arco</h4><p>{ch.arc}</p>{/if}
      {#if !ch.description && !ch.arc && !thumbs.length}<p class="muted">Ficha ainda vazia.</p>{/if}
      <button class="btn primary" onclick={() => { nav.openCharacter(nav.peekId!); nav.peekId = null; }}>Abrir ficha</button>
    {:else}
      <p class="muted">Esta personagem está no lixo ou foi apagada. Podes restaurá-la com “Desfazer”.</p>
    {/if}
  </aside>
{/if}
