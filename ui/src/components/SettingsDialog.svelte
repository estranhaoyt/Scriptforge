<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { host } from '../lib/host.svelte';
  import { call } from '../lib/backend';
  import { collab } from '../lib/collab.svelte';
  import { blockLabelFor, scriptKindLabel } from '../lib/labels';
  import { settings } from '../lib/settings.svelte';
  import { defaultKindSettings, defaultSettings, KINDS, type ScriptLang, type Settings } from '../lib/settings';
  import { updates } from '../lib/update.svelte';
  import type { ScriptKind } from '../lib/types';

  type Section = 'general' | 'kinds' | 'pdf';

  const original: Settings = $state.snapshot(settings.value) as Settings;
  let draft = $state<Settings>(structuredClone(original));
  let section = $state<Section>('general');
  let kind = $state<ScriptKind>(original.default_kind);
  let error = $state('');
  let saving = $state(false);

  const langs: { v: ScriptLang; label: string }[] = [
    { v: 'pt', label: t('Português') },
    { v: 'en', label: t('Inglês') },
    { v: 'es', label: t('Espanhol') },
    { v: 'fr', label: t('Francês') },
  ];
  const ks = $derived(draft.kinds[kind] ?? (draft.kinds[kind] = defaultKindSettings(kind)));
  const blocks = $derived(host.app?.profiles?.find((p) => p.kind === kind)?.block_kinds ?? []);
  const changed = $derived(JSON.stringify($state.snapshot(draft)) !== JSON.stringify(original));
  const visibleCount = $derived(blocks.filter((b) => !ks.hidden_blocks.includes(b)).length);

  const num = (v: unknown, fallback: number) => (typeof v === 'number' && Number.isFinite(v) ? v : fallback);

  function setLabel(block: string, value: string) {
    const v = value.trim();
    if (v) ks.labels[block] = v;
    else delete ks.labels[block];
  }
  function toggleBlock(block: string, shown: boolean) {
    const hidden = new Set(ks.hidden_blocks);
    if (shown) hidden.delete(block);
    else hidden.add(block);
    ks.hidden_blocks = [...hidden].sort();
  }
  function resetKind() {
    draft.kinds[kind] = defaultKindSettings(kind);
  }
  async function resetAll() {
    const r = await call<Settings>({ op: 'settings_defaults' });
    draft = structuredClone(r.ok && r.data ? r.data : defaultSettings());
  }

  async function save() {
    saving = true;
    error = '';
    const err = await host.saveSettings($state.snapshot(draft) as Settings);
    saving = false;
    if (err) error = err;
    else settings.open = false;
  }
  const close = () => {
    if (!saving) settings.open = false;
  };
  const key = (e: KeyboardEvent) => {
    if (e.key === 'Escape') close();
  };
</script>

<svelte:window onkeydown={key} />

<div class="search-backdrop" role="presentation" onclick={close}>
  <div class="settings-box" role="dialog" aria-label={t('Definições')} tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <header class="import-head">
      <h2>{t('Definições')}</h2>
      <button class="btn ghost-solid" aria-label={t('Fechar')} onclick={close}>✕</button>
    </header>

    <div class="settings-body">
      <nav class="settings-nav" aria-label={t('Secções')}>
        {#each [['general', t('Geral')], ['kinds', t('Tipos de guião')], ['pdf', 'PDF']] as [id, label]}
          <button class={['settings-tab', section === id && 'active']} aria-current={section === id ? 'page' : undefined} onclick={() => (section = id as Section)}>{label}</button>
        {/each}
      </nav>

      <div class="settings-pane">
        {#if section === 'general'}
          <label class="field">{t('Idioma da interface')}
            <select bind:value={draft.ui_language}>
              <option value="pt-PT">{t('Português (Portugal)')}</option>
              <option value="en">{t('English')}</option>
            </select>
          </label>
          <label class="field">{t('Língua em que escreves (por omissão)')}
            <select bind:value={draft.script_language}>
              {#each langs as l}<option value={l.v}>{l.label}</option>{/each}
            </select>
            <small class="muted">{t('Conta as sílabas da dobragem e estima a duração. Cada tipo de guião pode ter a sua.')}</small>
          </label>
          <label class="field">{t('Tipo de guião sugerido ao criar um novo')}
            <select bind:value={draft.default_kind}>
              {#each KINDS as k}<option value={k}>{scriptKindLabel[k]}</option>{/each}
            </select>
          </label>
          {#if updates.supported}
            <label class="check"><input type="checkbox" bind:checked={draft.auto_check_updates} /> {t('Procurar atualizações ao abrir a app')}</label>
          {/if}
        {:else if section === 'kinds'}
          <div class="kind-chips" role="tablist" aria-label={t('Tipo de guião')}>
            {#each KINDS as k}
              <button role="tab" aria-selected={kind === k} class={['chip', kind === k && 'active']} onclick={() => (kind = k)}>{scriptKindLabel[k]}</button>
            {/each}
          </div>

          <label class="field">{t('Língua deste tipo de guião')}
            <select value={ks.language ?? ''} onchange={(e) => (ks.language = (e.currentTarget.value || null) as ScriptLang | null)}>
              <option value="">{t('Igual à geral')}</option>
              {#each langs as l}<option value={l.v}>{l.label}</option>{/each}
            </select>
          </label>
          <label class="field">{t('Palavras por minuto (estimativa de duração)')}
            <input type="number" min="40" max="400" value={ks.reading_wpm} onchange={(e) => (ks.reading_wpm = num(e.currentTarget.valueAsNumber, ks.reading_wpm))} />
          </label>
          <label class="check"><input type="checkbox" bind:checked={ks.timecode} /> {t('Tempo (timecode) em cada bloco e sílabas por segundo')}</label>
          {#if ks.timecode}
            <div class="row2">
              <label class="field">{t('Fotogramas por segundo')}
                <input type="number" min="1" max="120" value={ks.fps} onchange={(e) => (ks.fps = num(e.currentTarget.valueAsNumber, ks.fps))} />
              </label>
              <label class="field">{t('Limite de sílabas por segundo')}
                <input type="number" min="2" max="40" step="0.5" value={ks.max_syllables_per_second} onchange={(e) => (ks.max_syllables_per_second = num(e.currentTarget.valueAsNumber, ks.max_syllables_per_second))} />
              </label>
            </div>
          {/if}
          {#if kind === 'comic'}
            <label class="field">{t('Vinhetas por página (acima disto a página é assinalada)')}
              <input type="number" min="1" max="30" value={ks.panels_per_page} onchange={(e) => (ks.panels_per_page = num(e.currentTarget.valueAsNumber, ks.panels_per_page))} />
            </label>
          {/if}

          <h3>{t('Tipos de bloco')}</h3>
          <p class="muted small">{t('Renomeia os tipos ou tira-os do')} <kbd>{t('Tab')}</kbd>{t('. Os blocos que já usam um tipo escondido continuam válidos.')}</p>
          <table class="blocks-table">
            <thead><tr><th scope="col">{t('Original')}</th><th scope="col">{t('O teu nome')}</th><th scope="col">{t('No Tab')}</th></tr></thead>
            <tbody>
              {#each blocks as b}
                <tr>
                  <th scope="row">{blockLabelFor(kind, b)}</th>
                  <td><input type="text" maxlength="30" placeholder={blockLabelFor(kind, b)} aria-label={t('Nome de {name}', { name: blockLabelFor(kind, b) })} value={ks.labels[b] ?? ''} oninput={(e) => setLabel(b, e.currentTarget.value)} /></td>
                  <td><input type="checkbox" aria-label={t('{name} entra no Tab', { name: blockLabelFor(kind, b) })} checked={!ks.hidden_blocks.includes(b)} disabled={!ks.hidden_blocks.includes(b) && visibleCount <= 1} onchange={(e) => toggleBlock(b, e.currentTarget.checked)} /></td>
                </tr>
              {/each}
            </tbody>
          </table>
          <button class="btn" onclick={resetKind}>{t('Repor predefinições de {kind}', { kind: scriptKindLabel[kind] })}</button>
        {:else}
          <label class="field">{t('Papel')}
            <select bind:value={draft.pdf.paper}>
              <option value="a4">{t('A4')}</option>
              <option value="letter">{t('Carta (Letter)')}</option>
            </select>
          </label>
          <label class="field">{t('Tamanho da letra (8 a 16)')}
            <input type="number" min="8" max="16" value={draft.pdf.font_size} onchange={(e) => (draft.pdf.font_size = num(e.currentTarget.valueAsNumber, draft.pdf.font_size))} />
          </label>
          <label class="check"><input type="checkbox" bind:checked={draft.pdf.title_page} /> {t('Folha de rosto')}</label>
          <label class="check"><input type="checkbox" bind:checked={draft.pdf.page_numbers} /> {t('Números de página')}</label>
          <p class="muted small">{t('Estas opções também mudam a contagem de páginas e a duração estimada.')}</p>
        {/if}
      </div>
    </div>

    {#if error}<p class="launch-error" role="alert">{error}</p>{/if}
    <footer class="import-foot">
      <button class="btn" onclick={resetAll} title={t('Volta a todas as predefinições (só grava quando carregares em Guardar)')}>{t('Repor tudo')}</button>
      <span class="spacer"></span>
      <button class="btn" onclick={close}>{t('Cancelar')}</button>
      <button class="btn primary" disabled={!changed || saving} onclick={save}>{saving ? t('A guardar…') : t('Guardar')}</button>
    </footer>
  </div>
</div>

<style>
  .settings-box { background: var(--surface); color: var(--ink); border: 1px solid var(--line); border-radius: 14px; width: min(780px, calc(100vw - 32px)); max-height: min(86vh, 760px); display: flex; flex-direction: column; box-shadow: 0 20px 60px rgba(0, 0, 0, 0.3); }
  .settings-body { display: flex; gap: 0; min-height: 0; flex: 1; }
  .settings-nav { display: flex; flex-direction: column; gap: 2px; padding: 12px; border-right: 1px solid var(--line); min-width: 150px; }
  .settings-tab { text-align: left; background: none; border: 0; padding: 8px 10px; border-radius: 8px; color: var(--ink); font: inherit; cursor: pointer; }
  .settings-tab:hover { background: var(--surface-2); }
  .settings-tab.active { background: var(--accent-soft, var(--surface-2)); color: var(--accent-ink, var(--ink)); font-weight: 600; }
  .settings-pane { padding: 16px 20px; overflow: auto; flex: 1; display: flex; flex-direction: column; gap: 14px; }
  .field { display: flex; flex-direction: column; gap: 4px; font-size: 14px; }
  .field select, .field input, .blocks-table input[type='text'] { font: inherit; padding: 6px 8px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink); }
  .check { display: flex; align-items: center; gap: 8px; font-size: 14px; }
  .row2 { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
  .kind-chips { display: flex; flex-wrap: wrap; gap: 6px; }
  h3 { margin: 6px 0 0; font-size: 15px; }
  .small { font-size: 13px; margin: 0; }
  .blocks-table { width: 100%; border-collapse: collapse; font-size: 14px; }
  .blocks-table th, .blocks-table td { text-align: left; padding: 4px 6px; border-bottom: 1px solid var(--line); font-weight: normal; }
  .blocks-table thead th { color: var(--muted); font-size: 12px; }
  .blocks-table td input[type='text'] { width: 100%; box-sizing: border-box; }
  .spacer { flex: 1; }
  @media (max-width: 600px) {
    .settings-body { flex-direction: column; }
    .settings-nav { flex-direction: row; border-right: 0; border-bottom: 1px solid var(--line); min-width: 0; overflow-x: auto; }
    .row2 { grid-template-columns: 1fr; }
  }
</style>
