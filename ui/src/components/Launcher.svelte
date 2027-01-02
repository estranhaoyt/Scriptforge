<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import UpdateButton from './UpdateButton.svelte';
  import { settings } from '../lib/settings.svelte';
  import { host } from '../lib/host.svelte';
  import { importer } from '../lib/importer.svelte';

  let name = $state('');
  let input: HTMLInputElement;

  const projects = $derived(host.app?.projects ?? []);

  async function create(e: Event) {
    e.preventDefault();
    if (!name.trim() || host.busy) return;
    if (await host.create(name)) name = '';
  }
  let fileInput: HTMLInputElement;
  /** Importar sem projeto aberto: cria um projeto com o nome do ficheiro e abre o diálogo já com ele. */
  async function importNew(e: Event) {
    const el = e.currentTarget as HTMLInputElement;
    const f = el.files?.[0];
    el.value = '';
    if (!f) return;
    const base = f.name.replace(/\.[^.]+$/, '').trim() || 'Projeto importado';
    if (await host.create(base)) await importer.start(f);
  }
  let manual = $state(false);
  let typedPath = $state('');
  async function browse() {
    const path = await host.browse();
    if (path === undefined) manual = true; // sem diálogo nativo: escreve-se o caminho
    else if (path) await host.open(path);
  }
  async function openTyped(e: Event) {
    e.preventDefault();
    if (typedPath.trim()) await host.open(typedPath.trim());
  }
  $effect(() => {
    input?.focus();
  });
</script>

<main class="launcher">
  <div class="launch-card">
    <div class="launch-brand">{t('SF')}</div>
    <h1>{t('ScriptForge')}</h1>
    <p class="muted">{t('Escolhe um projeto ou começa um novo.')}</p>

    <form class="new-project" onsubmit={create}>
      <input bind:this={input} bind:value={name} placeholder={t('Nome do novo projeto')} aria-label={t('Nome do novo projeto')} maxlength="80" />
      <button class="btn primary" type="submit" disabled={!name.trim() || host.busy}>{t('Criar projeto')}</button>
    </form>

    {#if projects.length}
      <h3>{t('Os teus projetos')}</h3>
      <ul class="project-list">
        {#each projects as p (p.path)}
          <li>
            <button type="button" onclick={() => host.open(p.path)} disabled={host.busy}>
              <strong>{p.name}</strong>
              <span class="muted path">{p.path}</span>
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="muted empty-list">{t('Ainda não tens projetos. Cria o primeiro acima.')}</p>
    {/if}

    <div class="launch-foot">
      <button class="btn" type="button" onclick={browse} disabled={host.busy}>{t('Abrir pasta…')}</button>
      <button class="btn" type="button" onclick={() => fileInput.click()} disabled={host.busy}>{t('Importar ficheiro…')}</button>
      <input bind:this={fileInput} type="file" hidden accept=".starc,.fountain,.spmd,.txt,.text" onchange={importNew} aria-label={t('Importar ficheiro para um projeto novo')} />
      {#if host.app}<span class="muted path" title={host.app.root}>{t('Os novos ficam em {path}', { path: host.app.root })}</span>{/if}
    </div>
    {#if manual}
      <form class="new-project" onsubmit={openTyped}>
        <input bind:value={typedPath} placeholder={t('Caminho da pasta do projeto')} aria-label={t('Caminho da pasta do projeto')} />
        <button class="btn" type="submit" disabled={!typedPath.trim() || host.busy}>{t('Abrir')}</button>
      </form>
    {/if}
    {#if host.error}<p class="launch-error" role="alert">{host.error}</p>{/if}
    <div class="launch-version"><button class="btn ghost-solid" onclick={() => (settings.open = true)}>{t('Definições')}</button><UpdateButton /></div>
  </div>
</main>
