<script lang="ts">
  import { t, tn } from '../lib/i18n.svelte';
  import { importer } from '../lib/importer.svelte';
  import { scriptKindLabel, plural, countWords } from '../lib/labels';
  import type { ScriptKind } from '../lib/types';

  const formatLabel = { starc: 'Projeto Starc', fountain: 'Fountain', fdx: 'Final Draft', text: 'Texto simples' } as const;
  const allKinds: ScriptKind[] = ['film', 'series', 'dubbing', 'comic', 'stage', 'video', 'radio'];
  const kinds = $derived(importer.preview?.format === 'fountain'
      ? (['film', 'series'] as ScriptKind[])
      : importer.preview?.format === 'fdx'
        ? (['film', 'series', 'stage'] as ScriptKind[])
        : allKinds);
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
</script>

<svelte:window onkeydown={key} />

<div class="search-backdrop" role="presentation" onclick={() => importer.close()}>
  <div class="import-box" role="dialog" aria-label={t('Importar')} tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <header class="import-head">
      <h2>{t('Importar')}</h2>
      <button class="btn ghost-solid" aria-label={t('Fechar')} onclick={() => importer.close()}>✕</button>
    </header>

    {#if importer.summary}
      {@const s = importer.summary}
      <div class="import-done" role="status">
        <p class="import-ok">{t('Importação concluída.')}</p>
        <ul class="import-list">
          {#if s.scripts}<li>{plural(s.scripts, 'guião', 'guiões')}</li>{/if}
          {#if s.characters}<li>{plural(s.characters, 'personagem nova', 'personagens novas')}</li>{/if}
          {#if s.locations}<li>{plural(s.locations, 'local novo', 'locais novos')}</li>{/if}
          {#if s.notes}<li>{plural(s.notes, 'nota', 'notas')}</li>{/if}
          {#if s.images}<li>{t('{images} nas galerias', { images: plural(s.images, 'imagem', 'imagens') })}</li>{/if}
          {#if s.reused}<li class="muted">{plural(s.reused, 'ficha já existia e foi reutilizada', 'fichas já existiam e foram reutilizadas')}</li>{/if}
        </ul>
        {#each s.warnings as w}<p class="import-warn">{w}</p>{/each}
        <p class="muted">{t('Podes desfazer tudo de uma vez com Desfazer.')}</p>
      </div>
      <footer class="import-foot">
        {#if s.script_ids.length}<button class="btn primary" onclick={() => importer.openFirstScript()}>{t('Abrir guião')}</button>{/if}
        <button class="btn" onclick={() => importer.close()}>{t('Fechar')}</button>
      </footer>
    {:else if importer.preview}
      {@const p = importer.preview}
      <p class="muted import-file"><strong>{importer.fileName}</strong> · {formatLabel[p.format]}</p>

      {#if p.scripts.length}
        <h3>{t('Guiões')}</h3>
        <ul class="import-scripts">
          {#each p.scripts as s, i}
            <li>
              <label>
                <input type="checkbox" bind:checked={importer.picked[i]} />
                <span class="import-name">{s.name}</span>
              </label>
              <span class="muted">{scriptKindLabel[s.kind]} · {plural(s.units, 'unidade', 'unidades')} · {countWords(s.words)}</span>
            </li>
          {/each}
        </ul>
        {#if p.format !== 'starc'}
          <label class="import-kind">{t('Tipo de guião')}
            <select bind:value={importer.kind} aria-label={t('Tipo de guião')}>
              {#each kinds as k}<option value={k}>{scriptKindLabel[k]}</option>{/each}
            </select>
          </label>
        {/if}
      {/if}

      {#if p.characters || p.locations || p.notes}
        <h3>{t('Fichas')}</h3>
        <ul class="import-opts">
          {#if p.characters}<li><label><input type="checkbox" bind:checked={importer.characters} /> {plural(p.characters, 'personagem', 'personagens')}</label></li>{/if}
          {#if p.locations}<li><label><input type="checkbox" bind:checked={importer.locations} /> {plural(p.locations, 'local', 'locais')}</label></li>{/if}
          {#if p.notes}<li><label><input type="checkbox" bind:checked={importer.notes} /> {plural(p.notes, 'nota', 'notas')}</label></li>{/if}
        </ul>
        {#if p.images}<p class="muted">{tn(p.images, '1 imagem vai para as galerias das fichas.', '{n} imagens vão para as galerias das fichas.')}</p>{/if}
      {/if}
      <p class="muted import-hint">{t('Os nomes nos diálogos e nos cabeçalhos de cena ligam-se às fichas: se já existir uma «Maria», é reutilizada.')}</p>
      {#each p.warnings as w}<p class="import-warn">{w}</p>{/each}
      {#if importer.error}<p class="launch-error" role="alert">{importer.error}</p>{/if}
      <footer class="import-foot">
        <button class="btn primary" disabled={!importer.canApply} onclick={() => importer.apply()}>{importer.busy ? t('A importar…') : t('Importar')}</button>
        <button class="btn" onclick={() => input.click()} disabled={importer.busy}>{t('Outro ficheiro…')}</button>
      </footer>
    {:else}
      <p class="muted">{t('Traz um projeto do')} <strong>{t('Starc')}</strong> {t('(.starc), um guião em')} <strong>{t('Fountain')}</strong> {t('(.fountain), em')} <strong>{t('Final Draft')}</strong> {t('(.fdx) ou texto simples (.txt).')}</p>
      {#if importer.busy}<p role="status">{t('A ler o ficheiro…')}</p>{/if}
      {#if importer.error}<p class="launch-error" role="alert">{importer.error}</p>{/if}
      <footer class="import-foot">
        <button class="btn primary" onclick={() => input.click()} disabled={importer.busy}>{t('Escolher ficheiro…')}</button>
      </footer>
    {/if}
    <input bind:this={input} type="file" hidden accept=".starc,.fountain,.spmd,.fdx,.txt,.text" onchange={pick} aria-label={t('Ficheiro a importar')} />
  </div>
</div>
