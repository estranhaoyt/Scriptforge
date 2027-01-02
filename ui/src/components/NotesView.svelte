<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { tick } from 'svelte';
  import { project, newId } from '../lib/project.svelte';
  import { nav } from '../lib/nav.svelte';
  import AppearsIn from './AppearsIn.svelte';
  import Tags from './Tags.svelte';
  import TagFilter from './TagFilter.svelte';
  import { hasAllTags } from '../lib/tags';
  import type { Note } from '../lib/types';

  let search = $state('');
  let tagSel = $state<string[]>([]);
  let titleInput = $state<HTMLInputElement>();
  const plain = (s: string) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  const list = $derived(project.notes.filter((n) => hasAllTags(n.tags, tagSel) && (!search || plain((n.entity as Note).title).includes(plain(search)))));
  const current = $derived(nav.noteId ? project.byId.get(nav.noteId) : undefined);
  const note = $derived(current && !current.deleted && current.entity.entity === 'note' ? current.entity : null);

  $effect(() => {
    if (!note && project.notes.length) nav.noteId = project.notes[0].id;
  });

  let title = $state('');
  let body = $state('');
  const mTitle = $derived(note?.title ?? '');
  const mBody = $derived(note?.body ?? '');
  $effect(() => {
    title = mTitle;
  });
  $effect(() => {
    body = mBody;
  });

  async function create() {
    const id = newId();
    const taken = new Set(project.notes.map((n) => (n.entity as Note).title));
    let n = t('Nova nota');
    for (let i = 2; taken.has(n); i++) n = t('Nova nota {n}', { n: i });
    if ((await project.dispatch({ cmd: 'create_note', id, title: n })).ok) {
      nav.noteId = id;
      await tick();
      titleInput?.select();
    }
  }
  async function commitTitle() {
    if (!note || !nav.noteId) return;
    const v = title.trim();
    if (!v || v === note.title) return void (title = note.title);
    await project.dispatch({ cmd: 'rename', id: nav.noteId, name: v });
  }
  async function commitBody() {
    if (!note || !nav.noteId || body === note.body) return;
    await project.dispatch({ cmd: 'update_note', id: nav.noteId, body });
  }
  async function trash() {
    if (!note || !nav.noteId) return;
    const label = note.title;
    if ((await project.dispatch({ cmd: 'delete', id: nav.noteId })).ok) {
      nav.noteId = null;
      project.notify(t('“{label}” foi para o lixo.', { label }), true);
    }
  }
</script>

<div class="two-col">
  <aside class="list-col">
    <div class="list-head">
      <input type="search" placeholder={t('Procurar notas')} bind:value={search} />
      <button class="btn primary" onclick={create}>{t('Nova')}</button>
    </div>
    <TagFilter kinds={['note']} bind:selected={tagSel} />
    <ul class="entity-list">
      {#each list as n (n.id)}
        <li>
          <button class="entity" class:active={n.id === nav.noteId} onclick={() => (nav.noteId = n.id)}>
            <span class="avatar square">✎</span>
            <span class="t">{(n.entity as Note).title}</span>
          </button>
        </li>
      {:else}
        <li class="muted pad">{search || tagSel.length ? t('Nenhuma nota encontrada.') : t('Ainda não há notas. Guarda aqui ideias, worldbuilding e pesquisa.')}</li>
      {/each}
    </ul>
  </aside>

  <section class="sheet">
    {#if note}
      <header class="sheet-head">
        <input class="name-input" bind:this={titleInput} bind:value={title} onblur={commitTitle} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} aria-label={t('Título')} />
        <button class="btn danger-ghost" onclick={trash}>{t('Mover para o lixo')}</button>
      </header>
      <div class="fields one">
        <label>
          {t('Texto')}
          <textarea rows="16" bind:value={body} onblur={commitBody} placeholder={t('Ideias, regras do mundo, pesquisa, o que não pode ser esquecido.')}></textarea>
        </label>
      </div>
      <Tags id={nav.noteId!} />
      <AppearsIn id={nav.noteId} />
    {:else}
      <div class="empty-state">
        <h2>{t('Notas')}</h2>
        <p class="muted">{t('Cria uma nota para ideias e worldbuilding. Podes pô-la no mapa mental e ligá-la ao resto.')}</p>
        <button class="btn primary" onclick={create}>{t('Nova nota')}</button>
      </div>
    {/if}
  </section>
</div>
