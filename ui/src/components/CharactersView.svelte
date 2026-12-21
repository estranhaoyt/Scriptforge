<script lang="ts">
  import { tick } from 'svelte';
  import { project, newId } from '../lib/project.svelte';
  import { nav } from '../lib/nav.svelte';
  import { assetUrl, fileToBase64 } from '../lib/backend';
  import { sectionLabel, sections } from '../lib/labels';
  import type { Backlink, Character, GallerySection, Id } from '../lib/types';

  let search = $state('');
  let nameInput = $state<HTMLInputElement>();
  let lightbox = $state<string | null>(null);
  let dragOver = $state<string | null>(null);
  let links = $state<Backlink[]>([]);

  const plain = (s: string) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  const list = $derived(project.characters.filter((c) => !search || plain((c.entity as Character).name).includes(plain(search))));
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

  // "Aparece em": índice derivado pelo Rust, atualizado sempre que o projeto muda.
  let token = 0;
  $effect(() => {
    const id = nav.characterId;
    void project.snap;
    const mine = ++token;
    if (!id) {
      links = [];
      return;
    }
    project.backlinks(id).then((l) => mine === token && (links = l.filter((b) => b.place === 'script')));
  });

  const appearances = $derived(
    links.map((l) => {
      const s = project.script(l.source);
      const u = s?.script.units.find((x) => x.id === l.unit);
      return s && u ? { script: s, unit: u } : null;
    }).filter((x): x is NonNullable<typeof x> => x !== null),
  );
  const scenes = $derived([...new Map(appearances.map((a) => [a.unit.id, a])).values()]);

  async function create() {
    const id = newId();
    const taken = new Set(project.characters.map((c) => (c.entity as Character).name));
    let n = 'Nova personagem';
    for (let i = 2; taken.has(n); i++) n = `Nova personagem ${i}`;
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
      project.notify(`“${label}” foi para o lixo. As menções ficam “em falta” até restaurares.`, true);
    }
  }

  async function addImages(files: FileList | File[], section: GallerySection) {
    if (!nav.characterId || !ch) return;
    const inGallery = new Set(ch.gallery.map((g) => g.media));
    const cmds: Record<string, unknown>[] = [];
    let skipped = 0;
    for (const f of Array.from(files)) {
      if (!f.type.startsWith('image/')) {
        skipped++;
        continue;
      }
      const r = await project.send<{ media: Id }>({
        op: 'import_asset',
        name: f.name,
        mime: f.type,
        data_b64: await fileToBase64(f),
      });
      if (!r.ok || !r.data) return;
      if (inGallery.has(r.data.media)) continue;
      inGallery.add(r.data.media);
      cmds.push({ cmd: 'add_to_gallery', character: nav.characterId, media: r.data.media, section });
    }
    if (cmds.length) await project.transaction(cmds as never);
    if (skipped) project.notify(`${skipped} ficheiro(s) ignorado(s): só são aceites imagens.`);
  }

  const itemsIn = (section: GallerySection) =>
    (ch?.gallery ?? []).filter((g) => JSON.stringify(g.section) === JSON.stringify(section));
</script>

<div class="two-col">
  <aside class="list-col">
    <div class="list-head">
      <input type="search" placeholder="Procurar personagens" bind:value={search} />
      <button class="btn primary" onclick={create}>Nova</button>
    </div>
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
        <li class="muted pad">{search ? 'Nenhuma personagem encontrada.' : 'Ainda não há personagens. Cria a primeira ou escreve @nome no guião.'}</li>
      {/each}
    </ul>
  </aside>

  <section class="sheet">
    {#if ch}
      <header class="sheet-head">
        <input class="name-input" bind:this={nameInput} bind:value={name} onblur={commitName} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} aria-label="Nome" />
        <button class="btn danger-ghost" onclick={trash}>Mover para o lixo</button>
      </header>

      <div class="fields">
        <label>
          Descrição
          <textarea rows="4" bind:value={description} onblur={() => commitText('description')} placeholder="Quem é? Aparência, voz, contexto."></textarea>
        </label>
        <label>
          Arco
          <textarea rows="4" bind:value={arc} onblur={() => commitText('arc')} placeholder="De onde parte e onde chega."></textarea>
        </label>
      </div>

      <div class="appears">
        <h3>Aparece em</h3>
        {#if scenes.length}
          <div class="tags">
            {#each scenes as a}
              <button class="chip" onclick={() => nav.openScene(a.script.id, a.unit.id)}>{a.script.script.name} › {a.unit.title}</button>
            {/each}
          </div>
        {:else}
          <p class="muted">Ainda não foi mencionada em nenhum guião.</p>
        {/if}
      </div>

      <div class="gallery">
        {#each sections as sec}
          {@const items = itemsIn(sec)}
          <div
            class="gallery-section"
            class:over={dragOver === sec}
            role="group"
            aria-label={sectionLabel[sec]}
            ondragover={(e) => {
              e.preventDefault();
              dragOver = sec;
            }}
            ondragleave={() => (dragOver = null)}
            ondrop={(e) => {
              e.preventDefault();
              dragOver = null;
              if (e.dataTransfer?.files.length) addImages(e.dataTransfer.files, sec);
            }}
          >
            <div class="gallery-head">
              <h3>{sectionLabel[sec]} <span class="count">{items.length}</span></h3>
              <label class="btn ghost small">
                + Imagens
                <input type="file" accept="image/*" multiple hidden onchange={(e) => { if (e.currentTarget.files) addImages(e.currentTarget.files, sec); e.currentTarget.value = ''; }} />
              </label>
            </div>
            {#if items.length}
              <div class="grid">
                {#each items as g (g.media)}
                  {@const m = project.media(g.media)}
                  {#if m}
                    <figure class="thumb">
                      <button class="img-btn" onclick={() => (lightbox = m.hash)} aria-label={`Ver ${m.name}`}>
                        <img src={assetUrl(m.hash)} alt={m.name} loading="lazy" />
                      </button>
                      <button class="remove" title="Remover da galeria" aria-label="Remover" onclick={() => project.dispatch({ cmd: 'remove_from_gallery', character: nav.characterId!, media: g.media })}>×</button>
                    </figure>
                  {/if}
                {/each}
              </div>
            {:else}
              <p class="drop-hint">Arrasta imagens para aqui</p>
            {/if}
          </div>
        {/each}
      </div>
    {:else}
      <div class="empty-state">
        <h2>Personagens</h2>
        <p class="muted">Cria uma personagem para ter ficha, galeria e menções no guião.</p>
        <button class="btn primary" onclick={create}>Nova personagem</button>
      </div>
    {/if}
  </section>
</div>

{#if lightbox}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="lightbox" onclick={() => (lightbox = null)}>
    <img src={assetUrl(lightbox)} alt="" />
  </div>
{/if}
