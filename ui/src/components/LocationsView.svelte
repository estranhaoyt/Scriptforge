<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { tick } from 'svelte';
  import { project, newId } from '../lib/project.svelte';
  import { nav } from '../lib/nav.svelte';
  import { assetUrl } from '../lib/backend';
  import Gallery from './Gallery.svelte';
  import AppearsIn from './AppearsIn.svelte';
  import Tags from './Tags.svelte';
  import TagFilter from './TagFilter.svelte';
  import { hasAllTags } from '../lib/tags';
  import type { Location } from '../lib/types';

  let search = $state('');
  let tagSel = $state<string[]>([]);
  let nameInput = $state<HTMLInputElement>();
  const plain = (s: string) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  const list = $derived(project.locations.filter((l) => hasAllTags(l.tags, tagSel) && (!search || plain((l.entity as Location).name).includes(plain(search)))));
  const current = $derived(nav.locationId ? project.byId.get(nav.locationId) : undefined);
  const loc = $derived(current && !current.deleted && current.entity.entity === 'location' ? current.entity : null);

  $effect(() => {
    if (!loc && project.locations.length) nav.locationId = project.locations[0].id;
  });

  let name = $state('');
  let description = $state('');
  const mName = $derived(loc?.name ?? '');
  const mDesc = $derived(loc?.description ?? '');
  $effect(() => {
    name = mName;
  });
  $effect(() => {
    description = mDesc;
  });

  async function create() {
    const id = newId();
    const taken = new Set(project.locations.map((l) => (l.entity as Location).name));
    let n = t('Novo local');
    for (let i = 2; taken.has(n); i++) n = t('Novo local {n}', { n: i });
    if ((await project.dispatch({ cmd: 'create_location', id, name: n })).ok) {
      nav.locationId = id;
      await tick();
      nameInput?.select();
    }
  }
  async function commitName() {
    if (!loc || !nav.locationId) return;
    const v = name.trim();
    if (!v || v === loc.name) return void (name = loc.name);
    await project.dispatch({ cmd: 'rename', id: nav.locationId, name: v });
  }
  async function commitDesc() {
    if (!loc || !nav.locationId || description === loc.description) return;
    await project.dispatch({ cmd: 'update_location', id: nav.locationId, description });
  }
  async function trash() {
    if (!loc || !nav.locationId) return;
    const label = loc.name;
    if ((await project.dispatch({ cmd: 'delete', id: nav.locationId })).ok) {
      nav.locationId = null;
      project.notify(t('“{label}” foi para o lixo.', { label }), true);
    }
  }
</script>

<div class="two-col">
  <aside class="list-col">
    <div class="list-head">
      <input type="search" placeholder={t('Procurar locais')} bind:value={search} />
      <button class="btn primary" onclick={create}>{t('Novo')}</button>
    </div>
    <TagFilter kinds={['location']} bind:selected={tagSel} />
    <ul class="entity-list">
      {#each list as l (l.id)}
        {@const e = l.entity as Location}
        <li>
          <button class="entity" class:active={l.id === nav.locationId} onclick={() => (nav.locationId = l.id)}>
            <span class="avatar square">
              {#if e.gallery[0] && project.media(e.gallery[0].media)}
                <img src={assetUrl(project.media(e.gallery[0].media)!.hash)} alt="" />
              {:else}⌖{/if}
            </span>
            <span class="t">{e.name}</span>
          </button>
        </li>
      {:else}
        <li class="muted pad">{search || tagSel.length ? t('Nenhum local encontrado.') : t('Ainda não há locais. Cria o primeiro ou escreve @nome no guião.')}</li>
      {/each}
    </ul>
  </aside>

  <section class="sheet">
    {#if loc}
      <header class="sheet-head">
        <input class="name-input" bind:this={nameInput} bind:value={name} onblur={commitName} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} aria-label={t('Nome')} />
        <button class="btn danger-ghost" onclick={trash}>{t('Mover para o lixo')}</button>
      </header>
      <div class="fields one">
        <label>
          {t('Descrição')}
          <textarea rows="5" bind:value={description} onblur={commitDesc} placeholder={t('Como é? Luz, sons, ambiente, o que acontece aqui.')}></textarea>
        </label>
      </div>
      <Tags id={nav.locationId!} />
      <AppearsIn id={nav.locationId} />
      <Gallery owner={nav.locationId!} gallery={loc.gallery} sections={['references']} />
    {:else}
      <div class="empty-state">
        <h2>{t('Locais')}</h2>
        <p class="muted">{t('Cria um local para o ligares ao guião e ao mapa mental, com referências visuais.')}</p>
        <button class="btn primary" onclick={create}>{t('Novo local')}</button>
      </div>
    {/if}
  </section>
</div>
