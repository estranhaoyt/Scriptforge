<script lang="ts">
  import { project } from '../lib/project.svelte';
  import type { Id } from '../lib/types';

  const kindLabel: Record<string, string> = {
    character: 'Personagem',
    location: 'Local',
    note: 'Nota',
    script: 'Guião',
    mind_map: 'Mapa mental',
    presentation: 'Apresentação',
  };
  const list = $derived(project.trashed);

  async function restore(id: Id, name: string) {
    if ((await project.dispatch({ cmd: 'restore', id })).ok) project.notify(`“${name}” restaurado`, true);
  }
  async function purge(id: Id, name: string) {
    if (!confirm(`Apagar “${name}” para sempre? As menções que a usam ficam “em falta” e deixa de ser possível restaurá-la. Podes desfazer logo a seguir com Ctrl+Z.`)) return;
    await project.dispatch({ cmd: 'purge', id });
  }
  async function empty() {
    if (!confirm(`Apagar para sempre ${list.length} item(ns) do lixo? Podes desfazer logo a seguir com Ctrl+Z.`)) return;
    await project.transaction(list.map((e) => ({ cmd: 'purge', id: e.id })));
  }
</script>

<section class="sheet trash">
  <header class="sheet-head">
    <h2>Lixo</h2>
    {#if list.length}<button class="btn danger-ghost" onclick={empty}>Esvaziar lixo</button>{/if}
  </header>
  <p class="muted">O que apagas vem para aqui. As menções e os nós do mapa mental ficam “em falta” e voltam ao normal quando restauras.</p>
  {#if list.length}
    <ul class="trash-list">
      {#each list as e (e.id)}
        {@const name = project.nameOf(e.id) ?? '?'}
        <li>
          <span class="kind-tag">{kindLabel[e.entity.entity] ?? e.entity.entity}</span>
          <strong>{name}</strong>
          <span class="spacer"></span>
          <button class="btn small" onclick={() => restore(e.id, name)}>Restaurar</button>
          <button class="btn small danger-ghost" onclick={() => purge(e.id, name)}>Apagar para sempre</button>
        </li>
      {/each}
    </ul>
  {:else}
    <div class="empty-state"><p class="muted">O lixo está vazio.</p></div>
  {/if}
</section>
