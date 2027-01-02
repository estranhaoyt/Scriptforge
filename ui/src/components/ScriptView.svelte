<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import Editor from './Editor.svelte';
  import { settings } from '../lib/settings.svelte';
  import { tick, untrack } from 'svelte';
  import { project, newId } from '../lib/project.svelte';
  import { nav } from '../lib/nav.svelte';
  import { collab } from '../lib/collab.svelte';
  import { scriptKindLabel, unitLabelPlural, plural, unitLow, unitName } from '../lib/labels';
  import { ScriptDuration } from '../lib/duration.svelte';
  import { fmtDuration } from '../lib/duration';
  import type { Id, ScriptKind } from '../lib/types';

  let creating = $state(false);
  let newName = $state('');
  let newKind = $state<ScriptKind>(settings.value.default_kind ?? 'film');

  const sc = $derived(project.script(nav.scriptId));
  const profile = $derived(sc ? project.profileOf(sc.script.kind) : undefined);
  const unitLabel = $derived(profile?.unit_label ?? 'Cena');
  const ks = $derived(settings.forKind(sc?.script.kind ?? 'film'));
  const panelCount = (u: { blocks: { kind: string }[] }) => u.blocks.filter((b) => b.kind === 'panel').length;
  const dur = new ScriptDuration(() => project.script(nav.scriptId));
  const canFdx = $derived(sc ? ['film', 'series', 'stage'].includes(sc.script.kind) : false);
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
        .dispatch({ cmd: 'set_units', script: sc.id, units: [{ id: newId(), title: `${unitName(unitLabel)} 1`, blocks: [] }] })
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
      { cmd: 'add_unit', script, unit: unitId, title: `${unitName(label)} 1` },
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
    if (!confirm(t('Apagar “{title}” e o seu conteúdo? Podes desfazer com Ctrl+Z.', { title: title || t('Sem título') }))) return;
    editorRef?.removeScene(uid);
    project.notify(t('“{title}” apagada', { title: title || t('Sem título') }), true);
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
    if ((await project.dispatch({ cmd: 'delete', id: sc.id })).ok) project.notify(t('Guião “{name}” foi para o lixo', { name }), true);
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

  async function exportFdx() {
    if (!sc) return;
    const r = await project.send<{ text: string }>({ op: 'export_fdx', script: sc.id });
    if (!r.ok || !r.data) return;
    const url = URL.createObjectURL(new Blob([r.data.text], { type: 'application/xml;charset=utf-8' }));
    const a = Object.assign(document.createElement('a'), { href: url, download: `${sc.script.name}.fdx` });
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
    <h2>{creating ? t('Novo guião') : t('Ainda não tens nenhum guião')}</h2>
    <p class="muted">{t('Cada tipo de guião tem a sua estrutura e os seus blocos.')}</p>
    <form class="card form" onsubmit={createScript}>
      <label>
        {t('Nome')}
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={newName} placeholder={t('O meu primeiro guião')} autofocus />
      </label>
      <label>
        {t('Tipo')}
        <select bind:value={newKind}>
          {#each project.profiles as p}
            <option value={p.kind}>{scriptKindLabel[p.kind]} · {unitLabelPlural(p.unit_label)}</option>
          {/each}
        </select>
      </label>
      <div class="row">
        <button class="btn primary" type="submit" disabled={!newName.trim()}>{t('Criar guião')}</button>
        {#if creating}<button class="btn" type="button" onclick={() => (creating = false)}>{t('Cancelar')}</button>{/if}
      </div>
    </form>
  </section>
{:else}
  <div class="script-layout">
    <aside class="scenes">
      <div class="scenes-head">
        <select
          aria-label={t('Guião')}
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
        <button class="btn icon" title={t('Novo guião')} onclick={() => (creating = true)}>+</button>
      </div>
      <div class="kind-badge">{scriptKindLabel[sc.script.kind]}</div>
      {#if dur.value && dur.value.seconds > 0}
        <div class="dur-chip" title={t('{what} estimada; os detalhes estão em Estatísticas', { what: dur.value.label })}>
          <strong>≈ {fmtDuration(dur.value.seconds)}</strong>
          <span>{dur.value.totals.pages ? plural(dur.value.totals.pages, 'página', 'páginas') : plural(dur.value.totals.words, 'palavra', 'palavras')}</span>
        </div>
      {/if}
      <div class="row script-actions">
        <input class="script-name" value={sc.script.name} aria-label={t('Nome do guião')} onblur={(e) => renameScript(e.currentTarget)} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
        <button class="btn icon" title={t('Mover o guião para o lixo')} aria-label={t('Mover o guião para o lixo')} onclick={trashScript}>🗑</button>
      </div>
      <h3>{unitLabelPlural(unitLabel)}</h3>
      <ol>
        {#each sc.script.units as u, i (u.id)}
          <li class="scene-row">
            <button class="scene" class:active={u.id === currentUid} onclick={() => goTo(u.id)}>
              <span class="num">{i + 1}</span>
              <span class="t">{u.title || t('Sem título')}</span>
              {#if sc.script.kind === 'comic' && panelCount(u) > ks.panels_per_page}
                <span class="panel-flag" role="img" title={t('{n} vinhetas; acima do limite de {max} por página', { n: panelCount(u), max: ks.panels_per_page })} aria-label={t('{n} vinhetas; acima do limite de {max} por página', { n: panelCount(u), max: ks.panels_per_page })}>{panelCount(u)}/{ks.panels_per_page}</span>
              {/if}
            </button>
            {#if sc.script.units.length > 1}
              <button class="scene-del" title={t('Apagar {unit}', { unit: unitLow(unitLabel) })} aria-label={t('Apagar {unit}', { unit: unitLow(unitLabel) })} onclick={() => removeUnit(u.id, u.title)}>{t('×')}</button>
            {/if}
          </li>
        {/each}
      </ol>
      <button class="btn ghost" onclick={() => editorRef?.newScene()}>+ {unitLabel}</button>
      <div class="spacer"></div>
      <button class="btn" disabled={!canExport} title={canExport ? t('Exportar para Fountain') : t('O Fountain só descreve filme e série')} onclick={exportFountain}>{t('Exportar .fountain')}</button>
      <button class="btn" disabled={!canFdx} title={canFdx ? t('Exportar para Final Draft') : t('O Final Draft só descreve filme, série e teatro')} onclick={exportFdx}>{t('Exportar .fdx')}</button>
      <button class="btn" title={t('Exportar para PDF')} onclick={exportPdf}>{t('Exportar PDF')}</button>
    </aside>

    <section class="editor-col">
      {#key sc.id}
        <Editor
          bind:this={editorRef}
          scriptId={sc.id}
          units={sc.script.units}
          kinds={settings.visibleBlocks(sc.script.kind, profile?.block_kinds ?? [])}
          scriptKind={sc.script.kind}
          {unitLabel}
          readonly={!collab.canWrite}
          oncurrent={(uid) => (currentUid = uid)}
        />
      {/key}
    </section>
  </div>
{/if}
