<script lang="ts">
  import { t } from '../lib/i18n.svelte';
</script>

<main class="launcher">
  <div class="launch-card" role="alert">
    <h1>{t('Precisas de um convite')}</h1>
    <p>{t('Este endereço é de um projeto partilhado. Pede ao anfitrião a ligação de convite (começa por')} <code>{t('http://')}</code> {t('e acaba em')} <code>{t('?join=…')}</code>{t(') e abre-a aqui.')}</p>
  </div>
</main>
