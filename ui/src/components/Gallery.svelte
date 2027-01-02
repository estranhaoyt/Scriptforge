<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { project } from '../lib/project.svelte';
  import { assetUrl, fileToBase64 } from '../lib/backend';
  import { sectionLabel } from '../lib/labels';
  import type { GallerySection, Id } from '../lib/types';

  /** Galeria de imagens de uma entidade (personagem ou local). Os ficheiros são guardados por hash, sem duplicar. */
  let {
    owner,
    gallery,
    sections,
  }: {
    owner: Id;
    gallery: { media: Id; section: GallerySection }[];
    sections: readonly string[];
  } = $props();

  let lightbox = $state<string | null>(null);
  let dragOver = $state<string | null>(null);

  const itemsIn = (section: string) => gallery.filter((g) => JSON.stringify(g.section) === JSON.stringify(section));

  async function addImages(files: FileList | File[], section: string) {
    const inGallery = new Set(gallery.map((g) => g.media));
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
      cmds.push({ cmd: 'add_to_gallery', owner, media: r.data.media, section });
    }
    if (cmds.length) await project.transaction(cmds as never);
    if (skipped) project.notify(t('{n} ficheiro(s) ignorado(s): só são aceites imagens.', { n: skipped }));
  }
</script>

<div class="gallery">
  {#each sections as sec}
    {@const items = itemsIn(sec)}
    <div
      class="gallery-section"
      class:over={dragOver === sec}
      role="group"
      aria-label={sectionLabel[sec] ?? sec}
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
        <h3>{sectionLabel[sec] ?? sec} <span class="count">{items.length}</span></h3>
        <label class="btn ghost small">
          {t('+ Imagens')}
          <input type="file" accept="image/*" multiple hidden onchange={(e) => { if (e.currentTarget.files) addImages(e.currentTarget.files, sec); e.currentTarget.value = ''; }} />
        </label>
      </div>
      {#if items.length}
        <div class="grid">
          {#each items as g (g.media)}
            {@const m = project.media(g.media)}
            {#if m}
              <figure class="thumb">
                <button class="img-btn" onclick={() => (lightbox = m.hash)} aria-label={t('Ver {name}', { name: m.name })}>
                  <img src={assetUrl(m.hash)} alt={m.name} loading="lazy" />
                </button>
                <button class="remove" title={t('Remover da galeria')} aria-label={t('Remover')} onclick={() => project.dispatch({ cmd: 'remove_from_gallery', owner, media: g.media })}>{t('×')}</button>
              </figure>
            {/if}
          {/each}
        </div>
      {:else}
        <p class="drop-hint">{t('Arrasta imagens para aqui')}</p>
      {/if}
    </div>
  {/each}
</div>

{#if lightbox}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="lightbox" onclick={() => (lightbox = null)}>
    <img src={assetUrl(lightbox)} alt="" />
  </div>
{/if}
