<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { updates } from '../lib/update.svelte';

  function open() {
    updates.open = true;
    // primeira vez que se abre: procura logo, sem a pessoa ter de carregar outra vez
    if (updates.status === 'idle') void updates.check();
  }
</script>

{#if updates.supported}
  <button
    class={['btn ghost-solid update-btn', updates.hasUpdate && 'has-update']}
    onclick={open}
    title={updates.hasUpdate ? t('Há uma versão nova: {v}', { v: updates.version }) : t('Procurar atualizações')}
    aria-label={updates.hasUpdate ? t('Atualização disponível: {v}', { v: updates.version }) : t('Atualizações')}
  >
    {updates.hasUpdate ? t('Atualizar para {v}', { v: updates.version }) : updates.current ? `v${updates.current}` : t('Atualizações')}
    {#if updates.hasUpdate}<span class="update-dot" aria-hidden="true"></span>{/if}
  </button>
{/if}

<style>
  .update-btn { display: inline-flex; align-items: center; gap: 6px; }
  .has-update { color: var(--accent); font-weight: 600; }
  .update-dot { width: 8px; height: 8px; border-radius: 50%; background: var(--accent); }
</style>
