<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  const tn_remove = (tag: string) => t('Tirar a etiqueta {tag}', { tag });
  import { project } from '../lib/project.svelte';
  import type { Id } from '../lib/types';

  /** Etiquetas livres de qualquer item. Servem para filtrar listas e para a pesquisa (Ctrl+K). */
  let { id }: { id: Id } = $props();

  const tags = $derived(project.tagsOf(id));
  const suggestions = $derived(project.allTags.filter((t) => !tags.some((m) => m.toLowerCase() === t.tag.toLowerCase())));
  let draft = $state('');

  const save = (next: string[]) => project.dispatch({ cmd: 'set_tags', id, tags: next });
  async function add() {
    const parts = draft.split(',').map((t) => t.trim()).filter(Boolean);
    draft = '';
    if (parts.length) await save([...tags, ...parts]);
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'Enter' || e.key === ',') {
      e.preventDefault();
      void add();
    } else if (e.key === 'Backspace' && !draft && tags.length) {
      void save(tags.slice(0, -1));
    }
  }
</script>

<div class="tag-editor">
  <span class="tag-label">{t('Etiquetas')}</span>
  <div class="tag-list">
    {#each tags as tag (tag)}
      <span class="tag">
        {tag}
        <button type="button" aria-label={tn_remove(tag)} onclick={() => save(tags.filter((x) => x !== tag))}>×</button>
      </span>
    {/each}
    <input
      class="tag-input"
      list={`tag-suggestions-${id}`}
      placeholder={tags.length ? t('Mais…') : t('Adicionar etiqueta (ex.: Ato 1, flashback)')}
      aria-label={t('Adicionar etiqueta')}
      bind:value={draft}
      onkeydown={key}
      onblur={add}
    />
    <datalist id={`tag-suggestions-${id}`}>
      {#each suggestions as s (s.tag)}<option value={s.tag}></option>{/each}
    </datalist>
  </div>
</div>
