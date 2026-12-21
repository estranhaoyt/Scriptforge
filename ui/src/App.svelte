<script lang="ts">
  import { onMount } from 'svelte';
  import ScriptView from './components/ScriptView.svelte';
  import CharactersView from './components/CharactersView.svelte';
  import Peek from './components/Peek.svelte';
  import Toast from './components/Toast.svelte';
  import { project } from './lib/project.svelte';
  import { nav } from './lib/nav.svelte';

  onMount(() => {
    project.load();
  });

  // Undo/redo globais só fora de campos de texto: lá dentro cada campo tem o seu.
  function keys(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    if (t.closest('input, textarea, .script-doc')) return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      e.shiftKey ? project.redo() : project.undo();
    }
  }
</script>

<svelte:window onkeydown={keys} />

{#if !project.snap}
  <div class="loading">{project.error ?? 'A abrir o projeto…'}</div>
{:else}
  <div class="shell">
    <nav class="rail" aria-label="Separadores">
      <div class="brand" title="ScriptForge">SF</div>
      <button class="tab" class:active={nav.tab === 'script'} onclick={() => (nav.tab = 'script')} aria-label="Guião" title="Guião">
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M6 3h9l4 4v14H6z" /><path d="M14 3v5h5M9 13h7M9 17h5" /></svg>
        <span>Guião</span>
      </button>
      <button class="tab" class:active={nav.tab === 'characters'} onclick={() => (nav.tab = 'characters')} aria-label="Personagens" title="Personagens">
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="8" r="3.5" /><path d="M5 20c.8-3.6 3.5-5.5 7-5.5s6.2 1.9 7 5.5" /></svg>
        <span>Personagens</span>
      </button>
    </nav>

    <div class="main">
      <header class="topbar">
        <strong class="project-name">{project.snap.name}</strong>
        <div class="row">
          <button class="btn" disabled={!project.snap.can_undo} onclick={() => project.undo()}>Desfazer</button>
          <button class="btn" disabled={!project.snap.can_redo} onclick={() => project.redo()}>Refazer</button>
        </div>
      </header>
      <div class="content">
        {#if nav.tab === 'script'}<ScriptView />{:else}<CharactersView />{/if}
      </div>
    </div>
    <Peek />
  </div>
{/if}
<Toast />
