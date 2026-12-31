<script lang="ts">
  import { project } from '../lib/project.svelte';
  import { settings } from '../lib/settings.svelte';
  import { nav } from '../lib/nav.svelte';
  import { scriptStats } from '../lib/stats';
  import { ScriptDuration } from '../lib/duration.svelte';
  import { fmtDuration } from '../lib/duration';
  import { unitLabelPlural, scriptKindLabel, plural, countUnits } from '../lib/labels';
  import type { Id } from '../lib/types';

  /** Tudo aqui é calculado a partir do projeto: nada é guardado, por isso nunca fica desatualizado. */
  const scripts = $derived(project.scripts);
  let pick = $state<Id | ''>('');
  const sc = $derived(project.script(pick && project.script(pick) ? pick : (scripts[0]?.id ?? null)));
  const dur = new ScriptDuration(() => sc);
  const kindOf = (id: Id) => project.kindOf(id);
  const st = $derived(sc ? scriptStats(sc.script, project.nameOf, (id) => kindOf(id) === 'location') : null);
  const unitLabel = $derived(sc ? (project.profileOf(sc.script.kind)?.unit_label ?? 'Cena') : 'Cena');
  const topSpeakers = $derived((st?.speakers ?? []).slice(0, 12));
  const maxSpeaker = $derived(Math.max(1, ...topSpeakers.map((s) => s.words)));
  const topPlaces = $derived((st?.places ?? []).slice(0, 10));
  const maxPlace = $derived(Math.max(1, ...topPlaces.map((p) => p.scenes)));

  const counts = $derived({
    scripts: scripts.length,
    characters: project.characters.length,
    locations: project.locations.length,
    notes: project.notes.length,
    maps: project.maps.length,
    presentations: project.presentations.length,
    images: project.entries.filter((e) => e.entity.entity === 'media').length,
  });
  const usedIds = $derived.by(() => {
    const used = new Set<Id>();
    for (const e of project.entries) {
      if (e.deleted || e.entity.entity !== 'script') continue;
      for (const u of e.entity.units) for (const b of u.blocks) for (const i of b.content) if (i.type === 'ref') used.add(i.target);
    }
    return used;
  });
  const unusedChars = $derived(project.characters.filter((c) => !usedIds.has(c.id)));
  const unusedPlaces = $derived(project.locations.filter((c) => !usedIds.has(c.id)));
  const fmt = (n: number) => n.toLocaleString('pt-PT');
</script>

<section class="stats">
  <h2>Estatísticas</h2>
  <div class="tiles" aria-label="Resumo do projeto">
    {#each [['Guiões', counts.scripts], ['Personagens', counts.characters], ['Locais', counts.locations], ['Notas', counts.notes], ['Mapas mentais', counts.maps], ['Apresentações', counts.presentations], ['Imagens', counts.images]] as [label, n]}
      <div class="tile"><strong>{fmt(n as number)}</strong><span>{label}</span></div>
    {/each}
  </div>

  {#if sc && st}
    <header class="stats-head">
      <h3>Guião</h3>
      <select class="pick-script" aria-label="Guião" value={sc.id} onchange={(e) => (pick = e.currentTarget.value)}>
        {#each scripts as s (s.id)}<option value={s.id}>{(s.entity as { name: string }).name}</option>{/each}
      </select>
      <span class="muted">{scriptKindLabel[sc.script.kind]}</span>
    </header>
    <div class="tiles">
      <div class="tile"><strong>{fmt(st.scenes)}</strong><span>{unitLabelPlural(unitLabel)}</span></div>
      <div class="tile"><strong>{fmt(st.words)}</strong><span>Palavras</span></div>
      <div class="tile"><strong>{fmt(st.spokenWords)}</strong><span>Palavras faladas</span></div>
      {#if st.panels}<div class="tile"><strong>{fmt(st.panels)}</strong><span>Vinhetas</span></div>{/if}
      {#if dur.value && dur.value.seconds > 0}<div class="tile accent" title="Combina páginas, palavras, tamanho do texto e sílabas"><strong>≈ {fmtDuration(dur.value.seconds)}</strong><span>{dur.value.label} (estimada)</span></div>{/if}
      {#if dur.value && dur.value.totals.pages}<div class="tile"><strong>{fmt(dur.value.totals.pages)}</strong><span>Páginas (PDF)</span></div>{/if}
      {#if dur.value && dur.value.totals.syllables}<div class="tile"><strong>{fmt(dur.value.totals.syllables)}</strong><span>Sílabas faladas</span></div>{/if}
      {#if st.longest}<div class="tile"><strong>{fmt(st.longest.words)}</strong><span>Mais longa: {st.longest.title}</span></div>{/if}
      {#if st.shortest}<div class="tile"><strong>{fmt(st.shortest.words)}</strong><span>Mais curta: {st.shortest.title}</span></div>{/if}
    </div>

    {#if dur.value && dur.value.methods.length}
      <div class="panel duration-panel">
        <h3>Como se calcula {dur.value.label === 'Duração' ? 'a duração' : 'o tempo de leitura'}</h3>
        <p class="muted">
          Entre {fmtDuration(dur.value.low)} e {fmtDuration(dur.value.high)} conforme o método; o valor mostrado é a média pesada.
          O ritmo base ({settings.forKind(sc.script.kind).reading_wpm} palavras por minuto) muda-se nas definições do tipo de guião.
        </p>
        <ul class="methods">
          {#each dur.value.methods as m (m.id)}
            <li>
              <span class="m-name">{m.label}</span>
              <span class="m-bar" aria-hidden="true"><i style={`width:${Math.round(m.weight * 100)}%`}></i></span>
              <span class="m-val">{fmtDuration(m.seconds)} <small>· {Math.round(m.weight * 100)}%</small></span>
              <span class="m-note muted">{m.note}</span>
            </li>
          {/each}
        </ul>
      </div>
    {/if}

    <div class="stat-cols">
      <div class="panel">
        <h3>Quem fala mais</h3>
        {#if topSpeakers.length}
          <ul class="bars">
            {#each topSpeakers as s (s.id)}
              <li>
                <button type="button" class="bar-name" onclick={() => nav.openCharacter(s.id)}>{project.nameOf(s.id) ?? 'em falta'}</button>
                <span class="bar-track"><span class="bar-fill" style={`width:${(s.words / maxSpeaker) * 100}%`}></span></span>
                <span class="bar-val">{fmt(s.words)} <small>{s.words === 1 ? 'palavra' : 'palavras'} · {plural(s.speeches, 'fala', 'falas')} · {countUnits(s.scenes, unitLabel)}</small></span>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="muted">Ainda ninguém fala. Põe uma personagem num bloco de personagem e escreve a fala a seguir.</p>
        {/if}
      </div>
      <div class="panel">
        <h3>Locais mais usados</h3>
        {#if topPlaces.length}
          <ul class="bars">
            {#each topPlaces as p (p.id)}
              <li>
                <button type="button" class="bar-name" onclick={() => nav.openLocation(p.id)}>{project.nameOf(p.id) ?? 'em falta'}</button>
                <span class="bar-track"><span class="bar-fill alt" style={`width:${(p.scenes / maxPlace) * 100}%`}></span></span>
                <span class="bar-val">{p.scenes} <small>{p.scenes === 1 ? unitLabel.toLowerCase() : unitLabelPlural(unitLabel).toLowerCase()}</small></span>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="muted">Ainda não mencionaste locais com @ neste guião.</p>
        {/if}
      </div>
    </div>
  {:else}
    <p class="muted">Cria um guião para veres aqui as contagens, quem fala mais e onde se passa a ação.</p>
  {/if}

  {#if unusedChars.length || unusedPlaces.length}
    <div class="panel">
      <h3>Criados mas ainda não usados em nenhum guião</h3>
      <div class="tags">
        {#each unusedChars as c (c.id)}<button class="chip" onclick={() => nav.openCharacter(c.id)}>{project.nameOf(c.id)}</button>{/each}
        {#each unusedPlaces as c (c.id)}<button class="chip map" onclick={() => nav.openLocation(c.id)}>{project.nameOf(c.id)}</button>{/each}
      </div>
    </div>
  {/if}
</section>
