<script lang="ts">
  import Editor from './Editor.svelte';
  import { tick, untrack } from 'svelte';
  import { project, newId } from '../lib/project.svelte';
  import { nav } from '../lib/nav.svelte';
  import { collab } from '../lib/collab.svelte';
  import { scriptKindLabel, unitLabelPlural, plural } from '../lib/labels';
  import { ScriptDuration } from '../lib/duration.svelte';
  import { fmtDuration } from '../lib/duration';
  import type { Id, ScriptKind } from '../lib/types';

  let creating = $state(false);
  let newName = $state('');
  let newKind = $state<ScriptKind>('film');

  const sc = $derived(project.script(nav.scriptId));
  const profile = $derived(sc ? project.profileOf(sc.script.kind) : undefined);
  const unitLabel = $derived(profile?.unit_label ?? 'Cena');
  const dur = new ScriptDuration(() => project.script(nav.scriptId));
  const canExport = $derived(sc ? sc.script.kind === 'film' || sc.script.kind === 'series' : false);

  // Escolhe um guião e uma cena por omissão.
  $effect(() => {
    if (!project.script(nav.scriptId)) nav.scriptId = project.scripts[0]?.id ?? null;
  });
  // Pedidos de navegação de fora (ex.: "Aparece em" nas personagens) rolam até à cena.
  $effect(() => {
    const target = nav.unitId;
    if (target && editorRef) {
      untrack(() => editorRef?.scrollToScene(target));
      nav.unitId = null;
    }
  });

  let editorRef = $state<ReturnType<typeof Editor>>();
  let currentUid = $state<Id | null>(null);

  // Um guião nunca fica sem cenas: o editor contínuo precisa de pelo menos um título.
  let seeding = false;
  $effect(() => {
    if (sc && sc.script.units.length === 0 && !seeding) {
      seeding = true;
      project
        .dispatch({ cmd: 'set_units', script: sc.id, units: [{ id: newId(), title: `${unitLabel} 1`, blocks: [] }] })
        .finally(() => (seeding = false));
    }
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

  async function removeUnit(uid: Id, title: string) {
    if (!sc || sc.script.units.length < 2) return;
    if (!confirm(`Apagar “${title || 'Sem título'}” e o seu conteúdo? Podes desfazer com Ctrl+Z.`)) return;
    editorRef?.removeScene(uid);
    project.notify(`“${title || 'Sem título'}” apagada`, true);
  }

  async function renameScript(input: HTMLInputElement) {
    if (!sc) return;
    const v = input.value.trim();
    if (!v || v === sc.script.name) return void (input.value = sc.script.name);
    await project.dispatch({ cmd: 'rename', id: sc.id, name: v });
  }

  async function trashScript() {
    if (!sc) return;
    const name = sc.script.name;
    await project.flushAll();
    if ((await project.dispatch({ cmd: 'delete', id: sc.id })).ok) project.notify(`Guião “${name}” foi para o lixo`, true);
  }

  async function goTo(uid: Id) {
    await tick();
    editorRef?.scrollToScene(uid);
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

  async function exportPdf() {
    if (!sc) return;
    const r = await project.send<{ data_b64: string }>({ op: 'export_pdf', script: sc.id });
    if (!r.ok || !r.data) return;
    const bin = atob(r.data.data_b64);
    const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0));
    const url = URL.createObjectURL(new Blob([bytes], { type: 'application/pdf' }));
    const a = Object.assign(document.createElement('a'), { href: url, download: `${sc.script.name}.pdf` });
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
      {#if dur.value && dur.value.seconds > 0}
        <div class="dur-chip" title="{dur.value.label} estimada; os detalhes estão em Estatísticas">
          <strong>≈ {fmtDuration(dur.value.seconds)}</strong>
          <span>{dur.value.totals.pages ? plural(dur.value.totals.pages, 'página', 'páginas') : plural(dur.value.totals.words, 'palavra', 'palavras')}</span>
        </div>
      {/if}
      <div class="row script-actions">
        <input class="script-name" value={sc.script.name} aria-label="Nome do guião" onblur={(e) => renameScript(e.currentTarget)} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
        <button class="btn icon" title="Mover o guião para o lixo" aria-label="Mover o guião para o lixo" onclick={trashScript}>🗑</button>
      </div>
      <h3>{unitLabelPlural(unitLabel)}</h3>
      <ol>
        {#each sc.script.units as u, i (u.id)}
          <li class="scene-row">
            <button class="scene" class:active={u.id === currentUid} onclick={() => goTo(u.id)}>
              <span class="num">{i + 1}</span>
              <span class="t">{u.title || 'Sem título'}</span>
            </button>
            {#if sc.script.units.length > 1}
              <button class="scene-del" title="Apagar {unitLabel.toLowerCase()}" aria-label="Apagar {unitLabel.toLowerCase()}" onclick={() => removeUnit(u.id, u.title)}>×</button>
            {/if}
          </li>
        {/each}
      </ol>
      <button class="btn ghost" onclick={() => editorRef?.newScene()}>+ {unitLabel}</button>
      <div class="spacer"></div>
      <button class="btn" disabled={!canExport} title={canExport ? 'Exportar para Fountain' : 'O Fountain só descreve filme e série'} onclick={exportFountain}>Exportar .fountain</button>
      <button class="btn" title="Exportar para PDF" onclick={exportPdf}>Exportar PDF</button>
    </aside>

    <section class="editor-col">
      {#key sc.id}
        <Editor
          bind:this={editorRef}
          scriptId={sc.id}
          units={sc.script.units}
          kinds={profile?.block_kinds ?? []}
          scriptKind={sc.script.kind}
          {unitLabel}
          readonly={!collab.canWrite}
          oncurrent={(uid) => (currentUid = uid)}
        />
      {/key}
    </section>
  </div>
{/if}
