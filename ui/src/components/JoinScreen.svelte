<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import { host } from '../lib/host.svelte';

  const KEY = 'sf_name';
  let name = $state('');
  let input: HTMLInputElement;
  try {
    name = localStorage.getItem(KEY) ?? '';
  } catch {
    /* sem armazenamento: o nome escreve-se de cada vez */
  }

  async function submit(e: Event) {
    e.preventDefault();
    if (host.busy) return;
    try {
      localStorage.setItem(KEY, name.trim());
    } catch {
      /* ignorar */
    }
    await host.join(name.trim());
  }
  $effect(() => input?.focus());
</script>

<main class="launcher">
  <form class="launch-card" onsubmit={submit}>
    <h1>{t('Entrar no projeto')}</h1>
    <p class="muted">{t('Alguém partilhou um projeto do ScriptForge contigo. Escolhe o nome com que aparecerás aos outros.')}</p>
    <label class="stack">
      <span class="muted">{t('O teu nome')}</span>
      <input bind:this={input} bind:value={name} maxlength="32" placeholder={t('Por exemplo, Rui')} autocomplete="nickname" />
    </label>
    {#if host.error}<p class="import-warn" role="alert">{host.error}</p>{/if}
    <button class="btn primary" type="submit" disabled={host.busy}>{host.busy ? t('A entrar…') : t('Entrar')}</button>
  </form>
</main>
