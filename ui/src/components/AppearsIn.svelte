<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { project } from '../lib/project.svelte';
  import { nav } from '../lib/nav.svelte';
  import type { Backlink, Id, MindMap } from '../lib/types';

  /** "Aparece em": onde esta entidade é usada (cenas de guiões e mapas mentais). Índice derivado pelo Rust. */
  let { id }: { id: Id | null } = $props();

  let links = $state<Backlink[]>([]);
  let token = 0;
  $effect(() => {
    const target = id;
    void project.snap;
    const mine = ++token;
    if (!target) {
      links = [];
      return;
    }
    project.backlinks(target).then((l) => mine === token && (links = l));
  });

  const scenes = $derived(
    [
      ...new Map(
        links
          .filter((l) => l.place === 'script')
          .map((l) => {
            const s = project.script(l.source);
            const u = s?.script.units.find((x) => x.id === l.unit);
            return s && u ? ([u.id, { script: s, unit: u }] as const) : null;
          })
          .filter((x) => x !== null),
      ).values(),
    ],
  );
  const maps = $derived(
    [
      ...new Map(
        links
          .filter((l) => l.place === 'mindmap')
          .map((l) => {
            const m = project.byId.get(l.source);
            return m && !m.deleted && m.entity.entity === 'mind_map' ? ([m.id, { id: m.id, name: (m.entity as MindMap).name, node: l.node }] as const) : null;
          })
          .filter((x) => x !== null),
      ).values(),
    ],
  );
  const decks = $derived(
    [
      ...new Map(
        links
          .filter((l) => l.place === 'slide')
          .map((l) => {
            const m = project.byId.get(l.source);
            return m && !m.deleted && m.entity.entity === 'presentation' ? ([m.id, { id: m.id, name: m.entity.name }] as const) : null;
          })
          .filter((x) => x !== null),
      ).values(),
    ],
  );
</script>

<div class="appears">
  <h3>{t('Aparece em')}</h3>
  {#if scenes.length || maps.length || decks.length}
    <div class="tags">
      {#each scenes as a}
        <button class="chip" onclick={() => nav.openScene(a.script.id, a.unit.id)}>{a.script.script.name} › {a.unit.title}</button>
      {/each}
      {#each decks as d}
        <button class="chip map" onclick={() => nav.openEntity(d.id, 'presentation')}>{t('Apresentação')} › {d.name}</button>
      {/each}
      {#each maps as m}
        <button class="chip map" onclick={() => nav.openMap(m.id, m.node)}>{t('Mapa mental')} › {m.name}</button>
      {/each}
    </div>
  {:else}
    <p class="muted">{t('Ainda não é usada em nenhum guião, mapa mental nem apresentação.')}</p>
  {/if}
</div>
