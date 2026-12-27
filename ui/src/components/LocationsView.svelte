<script lang="ts">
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
    let n = 'Novo local';
    for (let i = 2; taken.has(n); i++) n = `Novo local ${i}`;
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
      project.notify(`“${label}” foi para o lixo.`, true);
    }
  }
</script>

<div class="two-col">
  <aside class="list-col">
    <div class="list-head">
      <input type="search" placeholder="Procurar locais" bind:value={search} />
      <button class="btn primary" onclick={create}>Novo</button>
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
        <li class="muted pad">{search || tagSel.length ? 'Nenhum local encontrado.' : 'Ainda não há locais. Cria o primeiro ou escreve @nome no guião.'}</li>
      {/each}
    </ul>
  </aside>

  <section class="sheet">
    {#if loc}
      <header class="sheet-head">
        <input class="name-input" bind:this={nameInput} bind:value={name} onblur={commitName} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} aria-label="Nome" />
        <button class="btn danger-ghost" onclick={trash}>Mover para o lixo</button>
      </header>
      <div class="fields one">
        <label>
          Descrição
          <textarea rows="5" bind:value={description} onblur={commitDesc} placeholder="Como é? Luz, sons, ambiente, o que acontece aqui."></textarea>
        </label>
      </div>
      <Tags id={nav.locationId!} />
      <AppearsIn id={nav.locationId} />
      <Gallery owner={nav.locationId!} gallery={loc.gallery} sections={['references']} />
    {:else}
      <div class="empty-state">
        <h2>Locais</h2>
        <p class="muted">Cria um local para o ligares ao guião e ao mapa mental, com referências visuais.</p>
        <button class="btn primary" onclick={create}>Novo local</button>
      </div>
    {/if}
  </section>
</div>
