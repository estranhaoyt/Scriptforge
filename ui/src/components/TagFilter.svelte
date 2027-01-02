<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { project } from '../lib/project.svelte';

  /** Filtro por etiquetas para as listas. Só mostra as etiquetas que existem nos tipos pedidos. */
  let { kinds, selected = $bindable([]) }: { kinds: string[]; selected: string[] } = $props();

  const tags = $derived.by(() => {
    const m = new Map<string, number>();
    for (const e of project.entries) {
      if (e.deleted || !kinds.includes(e.entity.entity)) continue;
      for (const t of e.tags ?? []) m.set(t, (m.get(t) ?? 0) + 1);
    }
    return [...m.entries()].sort((a, b) => a[0].localeCompare(b[0], 'pt'));
  });
  // Uma etiqueta que já não existe nesta lista não pode continuar a filtrar sem se ver.
  $effect(() => {
    const have = new Set(tags.map(([t]) => t.toLowerCase()));
    const keep = selected.filter((t) => have.has(t.toLowerCase()));
    if (keep.length !== selected.length) selected = keep;
  });
  const toggle = (t: string) => (selected = selected.includes(t) ? selected.filter((x) => x !== t) : [...selected, t]);
</script>

{#if tags.length}
  <div class="tag-filter" role="group" aria-label={t('Filtrar por etiqueta')}>
    {#each tags as [t, n] (t)}
      <button type="button" class="tag filter" class:on={selected.includes(t)} aria-pressed={selected.includes(t)} onclick={() => toggle(t)}>{t} <small>{n}</small></button>
    {/each}
  </div>
{/if}
