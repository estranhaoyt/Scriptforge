<script lang="ts">
  import { importer } from '../lib/importer.svelte';
  import { scriptKindLabel } from '../lib/labels';
  import type { ScriptKind } from '../lib/types';

  const formatLabel = { starc: 'Projeto Starc', fountain: 'Fountain', text: 'Texto simples' } as const;
  const allKinds: ScriptKind[] = ['film', 'series', 'dubbing', 'comic', 'stage', 'video', 'radio'];
  const kinds = $derived(importer.preview?.format === 'fountain' ? (['film', 'series'] as ScriptKind[]) : allKinds);
  let input: HTMLInputElement;

  function pick(e: Event) {
    const el = e.currentTarget as HTMLInputElement;
    const f = el.files?.[0];
    el.value = '';
    if (f) void importer.load(f);
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') importer.close();
  }
  const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
</script>

<svelte:window onkeydown={key} />

<div class="search-backdrop" role="presentation" onclick={() => importer.close()}>
  <div class="import-box" role="dialog" aria-label="Importar" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <header class="import-head">
      <h2>Importar</h2>
      <button class="btn ghost-solid" aria-label="Fechar" onclick={() => importer.close()}>✕</button>
    </header>

    {#if importer.summary}
      {@const s = importer.summary}
      <div class="import-done" role="status">
        <p class="import-ok">Importação concluída.</p>
        <ul class="import-list">
          {#if s.scripts}<li>{plural(s.scripts, 'guião', 'guiões')}</li>{/if}
          {#if s.characters}<li>{plural(s.characters, 'personagem nova', 'personagens novas')}</li>{/if}
          {#if s.locations}<li>{plural(s.locations, 'local novo', 'locais novos')}</li>{/if}
          {#if s.notes}<li>{plural(s.notes, 'nota', 'notas')}</li>{/if}
          {#if s.images}<li>{plural(s.images, 'imagem', 'imagens')} nas galerias</li>{/if}
          {#if s.reused}<li class="muted">{plural(s.reused, 'ficha já existia e foi reutilizada', 'fichas já existiam e foram reutilizadas')}</li>{/if}
        </ul>
        {#each s.warnings as w}<p class="import-warn">{w}</p>{/each}
        <p class="muted">Podes desfazer tudo de uma vez com Desfazer.</p>
      </div>
      <footer class="import-foot">
        {#if s.script_ids.length}<button class="btn primary" onclick={() => importer.openFirstScript()}>Abrir guião</button>{/if}
        <button class="btn" onclick={() => importer.close()}>Fechar</button>
      </footer>
    {:else if importer.preview}
      {@const p = importer.preview}
      <p class="muted import-file"><strong>{importer.fileName}</strong> · {formatLabel[p.format]}</p>

      {#if p.scripts.length}
        <h3>Guiões</h3>
        <ul class="import-scripts">
          {#each p.scripts as s, i}
            <li>
              <label>
                <input type="checkbox" bind:checked={importer.picked[i]} />
                <span class="import-name">{s.name}</span>
              </label>
              <span class="muted">{scriptKindLabel[s.kind]} · {plural(s.units, 'unidade', 'unidades')} · {s.words} palavras</span>
            </li>
          {/each}
        </ul>
        {#if p.format !== 'starc'}
          <label class="import-kind">Tipo de guião
            <select bind:value={importer.kind} aria-label="Tipo de guião">
              {#each kinds as k}<option value={k}>{scriptKindLabel[k]}</option>{/each}
            </select>
          </label>
        {/if}
      {/if}

      {#if p.characters || p.locations || p.notes}
        <h3>Fichas</h3>
        <ul class="import-opts">
          {#if p.characters}<li><label><input type="checkbox" bind:checked={importer.characters} /> {plural(p.characters, 'personagem', 'personagens')}</label></li>{/if}
          {#if p.locations}<li><label><input type="checkbox" bind:checked={importer.locations} /> {plural(p.locations, 'local', 'locais')}</label></li>{/if}
          {#if p.notes}<li><label><input type="checkbox" bind:checked={importer.notes} /> {plural(p.notes, 'nota', 'notas')}</label></li>{/if}
        </ul>
        {#if p.images}<p class="muted">{plural(p.images, 'imagem', 'imagens')} vão para as galerias das fichas.</p>{/if}
      {/if}
      <p class="muted import-hint">Os nomes nos diálogos e nos cabeçalhos de cena ligam-se às fichas: se já existir uma «Maria», é reutilizada.</p>
      {#each p.warnings as w}<p class="import-warn">{w}</p>{/each}
      {#if importer.error}<p class="launch-error" role="alert">{importer.error}</p>{/if}
      <footer class="import-foot">
        <button class="btn primary" disabled={!importer.canApply} onclick={() => importer.apply()}>{importer.busy ? 'A importar…' : 'Importar'}</button>
        <button class="btn" onclick={() => input.click()} disabled={importer.busy}>Outro ficheiro…</button>
      </footer>
    {:else}
      <p class="muted">Traz um projeto do <strong>Starc</strong> (.starc), um guião em <strong>Fountain</strong> (.fountain) ou texto simples (.txt).</p>
      {#if importer.busy}<p role="status">A ler o ficheiro…</p>{/if}
      {#if importer.error}<p class="launch-error" role="alert">{importer.error}</p>{/if}
      <footer class="import-foot">
        <button class="btn primary" onclick={() => input.click()} disabled={importer.busy}>Escolher ficheiro…</button>
      </footer>
    {/if}
    <input bind:this={input} type="file" hidden accept=".starc,.fountain,.spmd,.txt,.text" onchange={pick} aria-label="Ficheiro a importar" />
  </div>
</div>
