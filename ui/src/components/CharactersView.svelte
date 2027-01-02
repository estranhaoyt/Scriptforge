<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { tick } from 'svelte';
  import { project, newId } from '../lib/project.svelte';
  import { nav } from '../lib/nav.svelte';
  import { assetUrl } from '../lib/backend';
  import { sections } from '../lib/labels';
  import Gallery from './Gallery.svelte';
  import AppearsIn from './AppearsIn.svelte';
  import Tags from './Tags.svelte';
  import TagFilter from './TagFilter.svelte';
  import { hasAllTags } from '../lib/tags';
  import type { Character } from '../lib/types';

  let search = $state('');
  let tagSel = $state<string[]>([]);
  let nameInput = $state<HTMLInputElement>();

  const plain = (s: string) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  const list = $derived(project.characters.filter((c) => hasAllTags(c.tags, tagSel) && (!search || plain((c.entity as Character).name).includes(plain(search)))));
  const current = $derived(nav.characterId ? project.byId.get(nav.characterId) : undefined);
  const ch = $derived(current && !current.deleted && current.entity.entity === 'character' ? current.entity : null);

  $effect(() => {
    if (!ch && project.characters.length) nav.characterId = project.characters[0].id;
  });

  let name = $state('');
  let description = $state('');
  let arc = $state('');
  // Valores primitivos: só mudam quando o texto do modelo muda, por isso uma resposta
  // atrasada do servidor nunca apaga o que o utilizador está a escrever.
  const mName = $derived(ch?.name ?? '');
  const mDesc = $derived(ch?.description ?? '');
  const mArc = $derived(ch?.arc ?? '');
  $effect(() => {
    name = mName;
  });
  $effect(() => {
    description = mDesc;
  });
  $effect(() => {
    arc = mArc;
  });

  async function create() {
    const id = newId();
    const taken = new Set(project.characters.map((c) => (c.entity as Character).name));
    let n = t('Nova personagem');
    for (let i = 2; taken.has(n); i++) n = t('Nova personagem {n}', { n: i });
    const r = await project.dispatch({ cmd: 'create_character', id, name: n });
    if (r.ok) {
      nav.characterId = id;
      await tick();
      nameInput?.select();
    }
  }

  async function commitName() {
    if (!ch || !nav.characterId) return;
    const v = name.trim();
    if (!v || v === ch.name) return void (name = ch.name);
    await project.dispatch({ cmd: 'rename', id: nav.characterId, name: v });
  }
  async function commitText(field: 'description' | 'arc') {
    if (!ch || !nav.characterId) return;
    const v = field === 'description' ? description : arc;
    if (v === ch[field]) return;
    await project.dispatch({ cmd: 'update_character', id: nav.characterId, [field]: v });
  }

  async function trash() {
    if (!ch || !nav.characterId) return;
    const label = ch.name;
    const r = await project.dispatch({ cmd: 'delete', id: nav.characterId });
    if (r.ok) {
      nav.characterId = null;
      project.notify(t('“{label}” foi para o lixo. As menções ficam “em falta” até restaurares.', { label }), true);
    }
  }

</script>

<div class="two-col">
  <aside class="list-col">
    <div class="list-head">
      <input type="search" placeholder={t('Procurar personagens')} bind:value={search} />
      <button class="btn primary" onclick={create}>{t('Nova')}</button>
    </div>
    <TagFilter kinds={['character']} bind:selected={tagSel} />
    <ul class="entity-list">
      {#each list as c (c.id)}
        {@const e = c.entity as Character}
        <li>
          <button class="entity" class:active={c.id === nav.characterId} onclick={() => (nav.characterId = c.id)}>
            <span class="avatar">
              {#if e.gallery[0] && project.media(e.gallery[0].media)}
                <img src={assetUrl(project.media(e.gallery[0].media)!.hash)} alt="" />
              {:else}{e.name.slice(0, 1).toUpperCase()}{/if}
            </span>
            <span class="t">{e.name}</span>
          </button>
        </li>
      {:else}
        <li class="muted pad">{search || tagSel.length ? t('Nenhuma personagem encontrada.') : t('Ainda não há personagens. Cria a primeira ou escreve @nome no guião.')}</li>
      {/each}
    </ul>
  </aside>

  <section class="sheet">
    {#if ch}
      <header class="sheet-head">
        <input class="name-input" bind:this={nameInput} bind:value={name} onblur={commitName} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} aria-label={t('Nome')} />
        <button class="btn danger-ghost" onclick={trash}>{t('Mover para o lixo')}</button>
      </header>

      <div class="fields">
        <label>
          {t('Descrição')}
          <textarea rows="4" bind:value={description} onblur={() => commitText('description')} placeholder={t('Quem é? Aparência, voz, contexto.')}></textarea>
        </label>
        <label>
          {t('Arco')}
          <textarea rows="4" bind:value={arc} onblur={() => commitText('arc')} placeholder={t('De onde parte e onde chega.')}></textarea>
        </label>
      </div>

      <Tags id={nav.characterId!} />
      <AppearsIn id={nav.characterId} />

      <Gallery owner={nav.characterId!} gallery={ch.gallery} {sections} />
    {:else}
      <div class="empty-state">
        <h2>{t('Personagens')}</h2>
        <p class="muted">{t('Cria uma personagem para ter ficha, galeria e menções no guião.')}</p>
        <button class="btn primary" onclick={create}>{t('Nova personagem')}</button>
      </div>
    {/if}
  </section>
</div>
