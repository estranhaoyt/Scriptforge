<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { project, newId } from '../lib/project.svelte';
  import { nav } from '../lib/nav.svelte';
  import { assetUrl } from '../lib/backend';
  import { sceneInfo } from '../lib/scenes';
  import { ScriptDuration } from '../lib/duration.svelte';
  import { estimateUnitSeconds, fmtDuration } from '../lib/duration';
  import { settings } from '../lib/settings.svelte';
  import { unitLabelPlural, countUnits, countWords, unitLow, unitsLow, unitName } from '../lib/labels';
  import type { Character, Id, Location, Unit } from '../lib/types';

  /** Quadro de cenas: o mesmo guião visto como cartões ou linha do tempo, com reordenação e destaque por personagem/local. */
  const scripts = $derived(project.scripts);
  const sc = $derived(project.script(nav.scriptId && project.script(nav.scriptId) ? nav.scriptId : (scripts[0]?.id ?? null)));
  const unitLabel = $derived(sc ? (project.profileOf(sc.script.kind)?.unit_label ?? 'Cena') : 'Cena');
  const infos = $derived((sc?.script.units ?? []).map((u) => sceneInfo(u, project.nameOf)));
  const maxWords = $derived(Math.max(1, ...infos.map((i) => i.words)));
  const dur = new ScriptDuration(() => sc);
  const ks = $derived(sc ? settings.forKind(sc.script.kind) : null);
  const unitSecs = (u: Unit) =>
    sc && ks ? estimateUnitSeconds(u, sc.script.kind, project.nameOf, { lang: settings.langFor(sc.script.kind), wpm: ks.reading_wpm }) : 0;
  const totalWords = $derived(infos.reduce((n, i) => n + i.words, 0));

  let mode = $state<'cards' | 'timeline'>('cards');
  let focus = $state<Id | ''>('');
  const focusables = $derived([...project.characters, ...project.locations].map((e) => ({ id: e.id, name: project.nameOf(e.id) ?? '' })).sort((a, b) => a.name.localeCompare(b.name, 'pt')));
  $effect(() => {
    if (focus && project.isMissing(focus)) focus = '';
  });
  const lit = (refs: Id[]) => !!focus && refs.includes(focus);
  const dim = (refs: Id[]) => !!focus && !refs.includes(focus);

  function avatar(id: Id): { hash: string | null; letter: string; kind: string } {
    const e = project.byId.get(id);
    const name = project.nameOf(id) ?? '?';
    const g = e && (e.entity.entity === 'character' || e.entity.entity === 'location') ? (e.entity as Character | Location).gallery[0] : undefined;
    return { hash: g ? (project.media(g.media)?.hash ?? null) : null, letter: name.slice(0, 1).toUpperCase(), kind: e?.entity.entity ?? 'missing' };
  }

  async function addScene() {
    if (!sc) return;
    const unit = newId();
    const n = sc.script.units.length + 1;
    if ((await project.dispatch({ cmd: 'add_unit', script: sc.id, unit, title: `${unitName(unitLabel)} ${n}` })).ok) {
      nav.scriptId = sc.id;
    }
  }
  async function rename(u: Unit, title: string) {
    if (!sc) return;
    const t = title.trim();
    if (!t || t === u.title) return;
    await project.dispatch({ cmd: 'rename_unit', script: sc.id, unit: u.id, title: t });
  }

  // ---- reordenar por arrastar: um único passo de histórico (set_units com a nova ordem) ----
  let dragging = $state<Id | null>(null);
  let overId = $state<Id | null>(null);
  async function drop(target: Id) {
    const from = dragging;
    dragging = overId = null;
    if (!sc || !from || from === target) return;
    const units = [...sc.script.units];
    const i = units.findIndex((u) => u.id === from);
    const j = units.findIndex((u) => u.id === target);
    if (i < 0 || j < 0) return;
    const [moved] = units.splice(i, 1);
    units.splice(j, 0, moved);
    await project.dispatch({ cmd: 'set_units', script: sc.id, units });
  }
  async function move(id: Id, delta: number) {
    if (!sc) return;
    const units = [...sc.script.units];
    const i = units.findIndex((u) => u.id === id);
    const j = i + delta;
    if (i < 0 || j < 0 || j >= units.length) return;
    [units[i], units[j]] = [units[j], units[i]];
    await project.dispatch({ cmd: 'set_units', script: sc.id, units });
  }
  const open = (u: Unit) => sc && nav.openScene(sc.id, u.id);
</script>

<section class="board">
  <header class="board-bar">
    {#if sc}
      <select class="pick-script" aria-label={t('Guião')} value={sc.id} onchange={(e) => (nav.scriptId = e.currentTarget.value)}>
        {#each scripts as s (s.id)}<option value={s.id}>{(s.entity as { name: string }).name}</option>{/each}
      </select>
      <div class="seg" role="group" aria-label={t('Vista')}>
        <button class:on={mode === 'cards'} aria-pressed={mode === 'cards'} onclick={() => (mode = 'cards')}>{t('Cartões')}</button>
        <button class:on={mode === 'timeline'} aria-pressed={mode === 'timeline'} onclick={() => (mode = 'timeline')}>{t('Linha do tempo')}</button>
      </div>
      <label class="focus">
        <span class="muted">{t('Destacar')}</span>
        <select bind:value={focus} aria-label={t('Destacar onde aparece')}>
          <option value="">{t('Ninguém')}</option>
          {#each focusables as f (f.id)}<option value={f.id}>{f.name}</option>{/each}
        </select>
      </label>
      <span class="spacer"></span>
      <span class="muted">{countUnits(infos.length, unitLabel)} · {countWords(totalWords)}{#if dur.value && dur.value.seconds > 0} · ≈ {fmtDuration(dur.value.seconds)}{/if}</span>
      <button class="btn primary" onclick={addScene}>+ {unitLabel}</button>
    {/if}
  </header>

  {#if !sc}
    <div class="empty-state"><h2>{t('Quadro de cenas')}</h2><p class="muted">{t('Cria um guião no separador Guião para o veres aqui como cartões e linha do tempo.')}</p></div>
  {:else if mode === 'cards'}
    <div class="cards" role="list">
      {#each infos as it, n (it.unit.id)}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          role="listitem"
          class="scene-card"
          class:lit={lit(it.refs)}
          class:dim={dim(it.refs)}
          class:over={overId === it.unit.id && dragging !== it.unit.id}
          class:dragging={dragging === it.unit.id}
          draggable="true"
          ondragstart={(e) => { dragging = it.unit.id; e.dataTransfer?.setData('text/plain', it.unit.id); }}
          ondragend={() => (dragging = overId = null)}
          ondragover={(e) => { e.preventDefault(); overId = it.unit.id; }}
          ondrop={(e) => { e.preventDefault(); void drop(it.unit.id); }}
        >
          <header>
            <span class="num">{n + 1}</span>
            <input class="card-title" value={it.unit.title} aria-label={t('Título da {unit} {n}', { unit: unitLow(unitLabel), n: n + 1 })} onblur={(e) => rename(it.unit, e.currentTarget.value)} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
            <span class="move">
              <button type="button" aria-label={t('Mover para trás')} disabled={n === 0} onclick={() => move(it.unit.id, -1)}>←</button>
              <button type="button" aria-label={t('Mover para a frente')} disabled={n === infos.length - 1} onclick={() => move(it.unit.id, 1)}>→</button>
            </span>
          </header>
          <button type="button" class="card-body" onclick={() => open(it.unit)}>
            {#if it.preview}{it.preview}{:else}<span class="muted">{t('Vazia. Clica para escrever.')}</span>{/if}
          </button>
          <footer>
            <span class="faces">
              {#each it.refs.slice(0, 7) as r (r)}
                {@const a = avatar(r)}
                <span class="face {a.kind}" class:on={r === focus} title={project.nameOf(r) ?? t('em falta')}>
                  {#if a.hash}<img src={assetUrl(a.hash)} alt="" />{:else}{a.letter}{/if}
                </span>
              {/each}
              {#if it.refs.length > 7}<span class="more">+{it.refs.length - 7}</span>{/if}
            </span>
            <span class="muted words">{countWords(it.words)}{#if unitSecs(it.unit) > 0} · ≈ {fmtDuration(unitSecs(it.unit))}{/if}</span>
          </footer>
        </div>
      {:else}
        <p class="muted pad">{t('Este guião ainda não tem {units}.', { units: unitsLow(unitLabel) })}</p>
      {/each}
    </div>
  {:else}
    <div class="timeline" role="list">
      {#each infos as it, n (it.unit.id)}
        <button
          type="button"
          role="listitem"
          class="seg-bar"
          class:lit={lit(it.refs)}
          class:dim={dim(it.refs)}
          style={`flex: ${Math.max(it.words, maxWords * 0.12)} 1 0`}
          title={`${it.unit.title} · ${countWords(it.words)}`}
          onclick={() => open(it.unit)}
        >
          <span class="num">{n + 1}</span>
          <span class="t">{it.unit.title || t('Sem título')}</span>
          <span class="w">{it.words}</span>
        </button>
      {/each}
    </div>
    <p class="muted pad">{t('A largura de cada {unit} é proporcional ao número de palavras. Escolhe uma personagem ou um local em “Destacar” para ver onde aparece.', { unit: unitLow(unitLabel) })}</p>
  {/if}
</section>
