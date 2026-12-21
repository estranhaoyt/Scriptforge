<script lang="ts">
  import Editor from './Editor.svelte';
  import { project, newId } from '../lib/project.svelte';
  import { nav } from '../lib/nav.svelte';
  import { scriptKindLabel, unitLabelPlural } from '../lib/labels';
  import type { Block, ScriptKind } from '../lib/types';

  let creating = $state(false);
  let newName = $state('');
  let newKind = $state<ScriptKind>('film');

  const sc = $derived(project.script(nav.scriptId));
  const profile = $derived(sc ? project.profileOf(sc.script.kind) : undefined);
  const unit = $derived(sc?.script.units.find((u) => u.id === nav.unitId) ?? null);
  const unitLabel = $derived(profile?.unit_label ?? 'Cena');
  const canExport = $derived(sc ? sc.script.kind === 'film' || sc.script.kind === 'series' : false);

  // Escolhe um guião e uma cena por omissão.
  $effect(() => {
    if (!project.script(nav.scriptId)) nav.scriptId = project.scripts[0]?.id ?? null;
  });
  $effect(() => {
    if (sc && !sc.script.units.some((u) => u.id === nav.unitId)) nav.unitId = sc.script.units[0]?.id ?? null;
  });

  let title = $state('');
  const mTitle = $derived(unit?.title ?? '');
  $effect(() => {
    title = mTitle;
  });

  async function createScript(e: Event) {
    e.preventDefault();
    const name = newName.trim();
    if (!name) return;
    const script = newId();
    const unitId = newId();
    const label = project.profileOf(newKind)?.unit_label ?? 'Cena';
    const r = await project.transaction([
      { cmd: 'create_script', id: script, name, kind: newKind },
      { cmd: 'add_unit', script, unit: unitId, title: `${label} 1` },
    ]);
    if (r.ok) {
      nav.scriptId = script;
      nav.unitId = unitId;
      creating = false;
      newName = '';
    }
  }

  async function addUnit() {
    if (!sc) return;
    const id = newId();
    const n = sc.script.units.length + 1;
    const r = await project.dispatch({ cmd: 'add_unit', script: sc.id, unit: id, title: `${unitLabel} ${n}` });
    if (r.ok) nav.unitId = id;
  }

  async function removeUnit() {
    if (!sc || !unit) return;
    if (!confirm(`Apagar “${unit.title}” e o seu conteúdo? Podes desfazer depois.`)) return;
    const r = await project.dispatch({ cmd: 'remove_unit', script: sc.id, unit: unit.id });
    if (r.ok) project.notify(`“${unit.title}” apagada`, true);
  }

  async function renameUnit() {
    if (!sc || !unit || title.trim() === unit.title || !title.trim()) {
      title = unit?.title ?? '';
      return;
    }
    await project.dispatch({ cmd: 'rename_unit', script: sc.id, unit: unit.id, title: title.trim() });
  }

  async function saveBlocks(blocks: Block[]) {
    if (!sc || !unit) return;
    await project.dispatch({ cmd: 'set_blocks', script: sc.id, unit: unit.id, blocks });
  }

  async function exportFountain() {
    if (!sc) return;
    const r = await project.send<{ text: string }>({ op: 'export_fountain', script: sc.id });
    if (!r.ok || !r.data) return;
    const url = URL.createObjectURL(new Blob([r.data.text], { type: 'text/plain;charset=utf-8' }));
    const a = Object.assign(document.createElement('a'), { href: url, download: `${sc.script.name}.fountain` });
    a.click();
    URL.revokeObjectURL(url);
  }
</script>

{#if !sc || creating}
  <section class="empty-state">
    <h2>{creating ? 'Novo guião' : 'Ainda não tens nenhum guião'}</h2>
    <p class="muted">Cada tipo de guião tem a sua estrutura e os seus blocos.</p>
    <form class="card form" onsubmit={createScript}>
      <label>
        Nome
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={newName} placeholder="O meu primeiro guião" autofocus />
      </label>
      <label>
        Tipo
        <select bind:value={newKind}>
          {#each project.profiles as p}
            <option value={p.kind}>{scriptKindLabel[p.kind]} · {p.unit_label}s</option>
          {/each}
        </select>
      </label>
      <div class="row">
        <button class="btn primary" type="submit" disabled={!newName.trim()}>Criar guião</button>
        {#if creating}<button class="btn" type="button" onclick={() => (creating = false)}>Cancelar</button>{/if}
      </div>
    </form>
  </section>
{:else}
  <div class="script-layout">
    <aside class="scenes">
      <div class="scenes-head">
        <select
          aria-label="Guião"
          value={sc.id}
          onchange={(e) => {
            nav.scriptId = e.currentTarget.value;
            nav.unitId = null;
          }}
        >
          {#each project.scripts as s}
            <option value={s.id}>{(s.entity as { name: string }).name}</option>
          {/each}
        </select>
        <button class="btn icon" title="Novo guião" onclick={() => (creating = true)}>+</button>
      </div>
      <div class="kind-badge">{scriptKindLabel[sc.script.kind]}</div>
      <h3>{unitLabelPlural(unitLabel)}</h3>
      <ol>
        {#each sc.script.units as u, i}
          <li>
            <button class="scene" class:active={u.id === nav.unitId} onclick={() => (nav.unitId = u.id)}>
              <span class="num">{i + 1}</span>
              <span class="t">{u.title || 'Sem título'}</span>
            </button>
          </li>
        {/each}
      </ol>
      <button class="btn ghost" onclick={addUnit}>+ {unitLabel}</button>
    </aside>

    <section class="editor-col">
      {#if unit}
        <header class="scene-head">
          <input
            class="scene-title"
            aria-label="Título"
            bind:value={title}
            onblur={renameUnit}
            onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
          />
          <div class="row">
            <button class="btn" disabled={!canExport} title={canExport ? 'Exportar para Fountain' : 'O Fountain só descreve filme e série'} onclick={exportFountain}>Exportar .fountain</button>
            <button class="btn danger-ghost" onclick={removeUnit}>Apagar {unitLabel.toLowerCase()}</button>
          </div>
        </header>
        {#key unit.id}
          <Editor blocks={unit.blocks} kinds={profile?.block_kinds ?? []} onsave={saveBlocks} />
        {/key}
      {:else}
        <div class="empty-state"><p class="muted">Cria a primeira {unitLabel.toLowerCase()} para começar.</p></div>
      {/if}
    </section>
  </div>
{/if}
