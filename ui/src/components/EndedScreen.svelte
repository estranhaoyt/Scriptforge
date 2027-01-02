<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { collab } from '../lib/collab.svelte';
</script>

<main class="launcher">
  <div class="launch-card" role="alert">
    <h1>{t('Sessão terminada')}</h1>
    <p>{collab.ended}</p>
    <p class="muted">{t('O que escreveste ficou gravado no projeto do anfitrião.')}</p>
    <button class="btn primary" onclick={() => (location.href = location.pathname)}>{t('Fechar')}</button>
  </div>
</main>
