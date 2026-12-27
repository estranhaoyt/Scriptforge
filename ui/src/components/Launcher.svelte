<script lang="ts">
  import { host } from '../lib/host.svelte';

  let name = $state('');
  let input: HTMLInputElement;

  const projects = $derived(host.app?.projects ?? []);

  async function create(e: Event) {
    e.preventDefault();
    if (!name.trim() || host.busy) return;
    if (await host.create(name)) name = '';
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
    <div class="launch-brand">SF</div>
    <h1>ScriptForge</h1>
    <p class="muted">Escolhe um projeto ou começa um novo.</p>

    <form class="new-project" onsubmit={create}>
      <input bind:this={input} bind:value={name} placeholder="Nome do novo projeto" aria-label="Nome do novo projeto" maxlength="80" />
      <button class="btn primary" type="submit" disabled={!name.trim() || host.busy}>Criar projeto</button>
    </form>

    {#if projects.length}
      <h3>Os teus projetos</h3>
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
      <p class="muted empty-list">Ainda não tens projetos. Cria o primeiro acima.</p>
    {/if}

    <div class="launch-foot">
      <button class="btn" type="button" onclick={browse} disabled={host.busy}>Abrir pasta…</button>
      {#if host.app}<span class="muted path" title={host.app.root}>Os novos ficam em {host.app.root}</span>{/if}
    </div>
    {#if manual}
      <form class="new-project" onsubmit={openTyped}>
        <input bind:value={typedPath} placeholder="Caminho da pasta do projeto" aria-label="Caminho da pasta do projeto" />
        <button class="btn" type="submit" disabled={!typedPath.trim() || host.busy}>Abrir</button>
      </form>
    {/if}
    {#if host.error}<p class="launch-error" role="alert">{host.error}</p>{/if}
  </div>
</main>
