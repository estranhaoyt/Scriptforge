<script lang="ts">
  import { t, i18n } from './lib/i18n.svelte';
  import { importer } from './lib/importer.svelte';
  import ImportDialog from './components/ImportDialog.svelte';
  import { onMount } from 'svelte';
  import ScriptView from './components/ScriptView.svelte';
  import CharactersView from './components/CharactersView.svelte';
  import LocationsView from './components/LocationsView.svelte';
  import NotesView from './components/NotesView.svelte';
  import MindMapView from './components/MindMapView.svelte';
  import TrashView from './components/TrashView.svelte';
  import Search from './components/Search.svelte';
  import BoardView from './components/BoardView.svelte';
  import StatsView from './components/StatsView.svelte';
  import PresentationsView from './components/PresentationsView.svelte';
  import Peek from './components/Peek.svelte';
  import Toast from './components/Toast.svelte';
  import Tour from './components/Tour.svelte';
  import Launcher from './components/Launcher.svelte';
  import JoinScreen from './components/JoinScreen.svelte';
  import EndedScreen from './components/EndedScreen.svelte';
  import DeniedScreen from './components/DeniedScreen.svelte';
  import ShareDialog from './components/ShareDialog.svelte';
  import UpdateDialog from './components/UpdateDialog.svelte';
  import SettingsDialog from './components/SettingsDialog.svelte';
  import { settings } from './lib/settings.svelte';
  import UpdateButton from './components/UpdateButton.svelte';
  import { updates } from './lib/update.svelte';
  import Peers from './components/Peers.svelte';
  import { collab } from './lib/collab.svelte';
  import { host } from './lib/host.svelte';
  import { tour } from './lib/tour.svelte';
  import { project } from './lib/project.svelte';
  import { nav } from './lib/nav.svelte';

  onMount(() => {
    host.boot().then(() => {
      // o tutorial é de quem instala a app, não de quem entra num projeto partilhado
      if (host.app?.open && !collab.guest && tour.shouldAutoStart()) tour.start();
      // atualizações: só no desktop e só para o dono; a verificação automática é uma definição
      if (!collab.guest) void updates.init(host.app?.settings?.auto_check_updates ?? true);
    });
  });

  // Onde estou a trabalhar: as outras pessoas veem-no ao lado do meu nome.
  $effect(() => {
    collab.setPresence({ tab: nav.tab, script: nav.scriptId });
  });

  // Histórico único: Ctrl+Z / Ctrl+Shift+Z (e Ctrl+Y) desfazem e refazem texto e projeto.
  // Dentro de campos de formulário ficam os atalhos nativos do próprio campo.
  function keys(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
    const k = e.key.toLowerCase();
    if (k === 'k' && !e.shiftKey && project.snap) {
      e.preventDefault();
      e.stopPropagation();
      nav.searching = !nav.searching;
      return;
    }
    const isUndo = k === 'z' && !e.shiftKey;
    const isRedo = (k === 'z' && e.shiftKey) || k === 'y';
    if (!isUndo && !isRedo) return;
    if ((e.target as HTMLElement).closest('input, textarea, select')) return;
    e.preventDefault();
    e.stopPropagation();
    void (isUndo ? project.undo() : project.redo());
  }
</script>

<svelte:window onkeydowncapture={keys} />

{#key i18n.lang}
{#if collab.ended}
  <EndedScreen />
{:else if host.joinToken}
  <JoinScreen />
{:else if !host.app}
  {#if host.denied}
    <DeniedScreen />
  {:else}
    <div class="loading">{host.error ?? t('A abrir…')}</div>
  {/if}
{:else if !host.app.open}
  <Launcher />
{:else if !project.snap}
  <div class="loading">{project.error ?? t('A abrir o projeto…')}</div>
{:else}
  <div class="shell">
    <nav class="rail" aria-label={t('Separadores')}>
      <div class="brand" title={t('ScriptForge')}>{t('SF')}</div>
      <button class="tab" class:active={nav.tab === 'script'} onclick={() => (nav.tab = 'script')} aria-label={t('Guião')} title={t('Guião')}>
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M6 3h9l4 4v14H6z" /><path d="M14 3v5h5M9 13h7M9 17h5" /></svg>
        <span>{t('Guião')}</span>
      </button>
      <button class="tab" class:active={nav.tab === 'board'} onclick={() => (nav.tab = 'board')} aria-label={t('Quadro')} title={t('Quadro')}>
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="4" width="7" height="7" rx="1.5" /><rect x="13" y="4" width="7" height="7" rx="1.5" /><rect x="4" y="13" width="7" height="7" rx="1.5" /><rect x="13" y="13" width="7" height="7" rx="1.5" /></svg>
        <span>{t('Quadro')}</span>
      </button>
      <button class="tab" class:active={nav.tab === 'characters'} onclick={() => (nav.tab = 'characters')} aria-label={t('Personagens')} title={t('Personagens')}>
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="8" r="3.5" /><path d="M5 20c.8-3.6 3.5-5.5 7-5.5s6.2 1.9 7 5.5" /></svg>
        <span>{t('Personagens')}</span>
      </button>
      <button class="tab" class:active={nav.tab === 'locations'} onclick={() => (nav.tab = 'locations')} aria-label={t('Locais')} title={t('Locais')}>
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M12 21s7-6.2 7-11.5A7 7 0 0 0 5 9.5C5 14.8 12 21 12 21z" /><circle cx="12" cy="9.5" r="2.5" /></svg>
        <span>{t('Locais')}</span>
      </button>
      <button class="tab" class:active={nav.tab === 'notes'} onclick={() => (nav.tab = 'notes')} aria-label={t('Notas')} title={t('Notas')}>
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M5 4h14v16H5z" /><path d="M8 9h8M8 13h8M8 17h5" /></svg>
        <span>{t('Notas')}</span>
      </button>
      <button class="tab" class:active={nav.tab === 'mindmap'} onclick={() => (nav.tab = 'mindmap')} aria-label={t('Mapa mental')} title={t('Mapa mental')}>
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="2.5" /><circle cx="5" cy="6" r="2" /><circle cx="19" cy="7" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="18" r="2" /><path d="M10 10.5 6.5 7.3M14 10.8l3.4-2.5M10.2 13.8 7.3 17.4M14 13.6l2.8 2.9" /></svg>
        <span>{t('Mapa mental')}</span>
      </button>
      <button class="tab" class:active={nav.tab === 'presentations'} onclick={() => (nav.tab = 'presentations')} aria-label={t('Apresentações')} title={t('Apresentações')}>
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="12" rx="2" /><path d="M8 21l4-4 4 4M12 17v4" /></svg>
        <span>{t('Apresentações')}</span>
      </button>
      <button class="tab" class:active={nav.tab === 'stats'} onclick={() => (nav.tab = 'stats')} aria-label={t('Estatísticas')} title={t('Estatísticas')}>
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M5 20V10M12 20V4M19 20v-7" /></svg>
        <span>{t('Estatísticas')}</span>
      </button>
      <div class="rail-spacer"></div>
      <button class="tab" class:active={nav.tab === 'trash'} onclick={() => (nav.tab = 'trash')} aria-label={t('Lixo')} title={t('Lixo')}>
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v6M14 11v6" /></svg>
        <span>{t('Lixo')}{#if project.trashed.length} ({project.trashed.length}){/if}</span>
      </button>
    </nav>

    <div class="main">
      <header class="topbar">
        <div class="row">
          {#if collab.guest}
            <button class="btn ghost-solid" onclick={() => host.leave()} title={t('Sair do projeto partilhado')}>{t('Sair')}</button>
          {:else}
            <button class="btn ghost-solid" onclick={() => host.close()} title={t('Voltar à lista de projetos')}>{t('← Projetos')}</button>
          {/if}
          <strong class="project-name">{project.snap.name}</strong>
        </div>
        <div class="row">
          <Peers onclick={() => (host.sharePanel = true)} />
          {#if !collab.guest}
            <button class="btn ghost-solid" class:sharing={collab.sharing} onclick={() => (host.sharePanel = true)} title={t('Escrever em conjunto com outras pessoas')}>
              {collab.sharing ? `${t('A partilhar')}${collab.others_online.length ? ` · ${collab.others_online.length}` : ''}` : t('Partilhar')}
            </button>
            <button class="btn ghost-solid" onclick={() => importer.start()} title={t('Importar Starc, Fountain ou txt')}>{t('Importar')}</button>
            <button class="btn ghost-solid" onclick={() => tour.start()} title={t('Rever o tutorial')}>{t('Tutorial')}</button>
            <button class="btn ghost-solid" onclick={() => (settings.open = true)}>{t('Definições')}</button>
            <UpdateButton />
          {/if}
          <button class="btn" disabled={!project.snap.can_undo} onclick={() => project.undo()}>{t('Desfazer')}</button>
          <button class="btn" disabled={!project.snap.can_redo} onclick={() => project.redo()}>{t('Refazer')}</button>
        </div>
      </header>
      {#if collab.offline}
        <div class="collab-banner warn" role="status">{t('Sem ligação ao anfitrião. O que escreveres fica aqui e volta a sincronizar quando a ligação voltar.')}</div>
      {:else if collab.guest && !collab.canWrite}
        <div class="collab-banner" role="status">{t('Estás só a ver este projeto. Não podes editar.')}</div>
      {/if}
      <div class="content">
        {#if nav.tab === 'script'}<ScriptView />
        {:else if nav.tab === 'board'}<BoardView />
        {:else if nav.tab === 'characters'}<CharactersView />
        {:else if nav.tab === 'locations'}<LocationsView />
        {:else if nav.tab === 'notes'}<NotesView />
        {:else if nav.tab === 'mindmap'}<MindMapView />
        {:else if nav.tab === 'presentations'}<PresentationsView />
        {:else if nav.tab === 'stats'}<StatsView />
        {:else}<TrashView />{/if}
      </div>
    </div>
    <Peek />
  </div>
  <Search />
  {#if importer.open}<ImportDialog />{/if}
  {#if host.sharePanel}<ShareDialog />{/if}
{/if}
{#if updates.open}<UpdateDialog />{/if}
{#if settings.open}<SettingsDialog />{/if}
<Tour />
<Toast />
{/key}
