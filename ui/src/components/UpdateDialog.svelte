<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { collab } from '../lib/collab.svelte';
  import { formatBytes, updates } from '../lib/update.svelte';

  const close = () => {
    // a meio da instalação não se fecha: a app vai reiniciar sozinha
    if (updates.status !== 'installing') updates.open = false;
  };
  const key = (e: KeyboardEvent) => {
    if (e.key === 'Escape') close();
  };
  const busy = $derived(updates.status === 'checking' || updates.status === 'installing');
  const phaseText = $derived(
    updates.progress.phase === 'installing'
      ? t('A instalar… a app vai reiniciar.')
      : updates.percent !== null
        ? `${t('A descarregar…')} ${updates.percent}% (${formatBytes(updates.progress.downloaded)}${updates.progress.total ? ` ${t('de {total}', { total: formatBytes(updates.progress.total) })}` : ''})`
        : t('A descarregar…'),
  );
</script>

<svelte:window onkeydown={key} />

<div class="search-backdrop" role="presentation" onclick={close}>
  <div class="import-box update-box" role="dialog" aria-label={t('Atualizações')} tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <header class="import-head">
      <h2>{t('Atualizações')}</h2>
      <button class="btn ghost-solid" aria-label={t('Fechar')} onclick={close} disabled={updates.status === 'installing'}>✕</button>
    </header>

    <p class="muted">{t('Versão instalada:')} <strong>{updates.current || '—'}</strong></p>

    {#if updates.status === 'unconfigured'}
      <p data-state="unconfigured">{t('Esta cópia da app não está ligada a um repositório do GitHub, por isso não procura atualizações. As versões publicadas pelo workflow de release já vêm ligadas.')}</p>
    {:else if updates.status === 'checking'}
      <p data-state="checking" role="status">{t('A procurar atualizações…')}</p>
    {:else if updates.status === 'current'}
      <p data-state="current" role="status">{t('Tens a versão mais recente.')}</p>
    {:else if updates.status === 'available'}
      <div data-state="available">
        <p><strong>{t('Há uma versão nova: {v}', { v: updates.version })}</strong>{#if updates.date}<span class="muted"> · {updates.date}</span>{/if}</p>
        {#if updates.notes}<textarea class="update-notes" readonly rows="7" aria-label={t('Novidades desta versão')} value={updates.notes}></textarea>{/if}
        <p class="muted small">{t('A app grava o que estás a escrever, fecha e volta a abrir sozinha.')}</p>
        {#if collab.sharing}
          <p class="import-warn" role="note">{t('Estás a partilhar este projeto: as outras pessoas são desligadas quando a app fechar.')}</p>
        {/if}
      </div>
    {:else if updates.status === 'installing'}
      <div data-state="installing" role="status">
        <p>{phaseText}</p>
        <progress max="100" value={updates.percent ?? undefined} aria-label={t('Progresso da atualização')}></progress>
      </div>
    {:else if updates.status === 'error'}
      <p class="launch-error" role="alert" data-state="error">{updates.error}</p>
    {/if}

    <div class="import-foot">
      {#if updates.status === 'available'}
        <button class="btn primary" onclick={() => updates.install()}>{t('Instalar e reiniciar')}</button>
        <button class="btn" onclick={close}>{t('Agora não')}</button>
      {:else}
        <button class="btn" onclick={() => updates.check()} disabled={busy || updates.status === 'unconfigured'}>{t('Procurar atualizações')}</button>
        <button class="btn" onclick={close} disabled={updates.status === 'installing'}>{t('Fechar')}</button>
      {/if}
    </div>
  </div>
</div>

<style>
  .update-box { max-width: 460px; }
  .update-notes {
    width: 100%;
    box-sizing: border-box;
    resize: vertical;
    background: var(--surface-2);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 10px 12px;
    margin: 8px 0;
    font: inherit;
    font-size: 0.9em;
  }
  progress { width: 100%; }
  .small { font-size: 0.85em; }
</style>
