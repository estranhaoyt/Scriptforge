import { tCore as tr } from './i18n-core';
import { actorKey, call, joinSession } from './backend';
import { collab } from './collab.svelte';
import { project } from './project.svelte';
import { nav } from './nav.svelte';
import { tour } from './tour.svelte';
import type { Settings } from './settings';
import { setUiLanguage } from './i18n.svelte';
import type { ScriptKind } from './types';

export interface ProjectInfo {
  name: string;
  path: string;
  open: boolean;
}
export interface AppState {
  open: boolean;
  path: string | null;
  root: string;
  projects: ProjectInfo[];
  /** Definições da aplicação (o Rust é a fonte de verdade). */
  settings?: Settings;
  /** Perfis de todos os tipos de guião (tipos de bloco), mesmo sem projeto aberto. */
  profiles?: { kind: ScriptKind; unit_label: string; block_kinds: string[] }[];
  /** Esta janela é de um convidado: não vê caminhos nem a lista de projetos do dono. */
  guest?: boolean;
  /** Onde o servidor de rede escuta, se houver (dev-server ou partilha ativa). */
  net?: { port: number; addrs: string[] } | null;
}

/** Que projeto está aberto e quais existem. A escolha de projeto vive aqui; o conteúdo, no `project`. */
class HostState {
  app = $state<AppState | null>(null);
  error = $state<string | null>(null);
  busy = $state(false);
  /** O convite do endereço (`?join=`), enquanto a pessoa ainda não escolheu o nome e entrou. */
  joinToken = $state<string | null>(null);
  /** Este endereço exige um convite (abriste o servidor de alguém sem ligação de convite). */
  denied = $state(false);
  /** O diálogo de partilha está aberto. */
  sharePanel = $state(false);

  private async run(request: Record<string, unknown>): Promise<boolean> {
    this.busy = true;
    try {
      const r = await call<AppState>(request);
      this.denied = r.code === 'unauthorized';
      if (this.denied && collab.guest) collab.end(r.error ?? tr('A partilha terminou.'));
      this.error = r.ok ? null : (r.error ?? tr('erro desconhecido'));
      if (r.ok && r.data) this.app = r.data as AppState;
      if (r.ok && r.data) setUiLanguage(this.app?.settings?.ui_language);
      if (this.app?.net) collab.net = this.app.net;
      return r.ok;
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
      return false;
    } finally {
      this.busy = false;
    }
  }

  /** Grava as definições. Devolve a mensagem de erro (em português) ou `null` se correu bem. */
  async saveSettings(s: Settings): Promise<string | null> {
    const ok = await this.run({ op: 'settings_set', settings: s });
    const err = ok ? null : this.error;
    this.error = null; // o erro é mostrado no próprio ecrã de definições
    return err;
  }

  /** Arranque: vê se já há projeto aberto (o último é reaberto pelo servidor). */
  async boot() {
    collab.guest = actorKey.get() !== null;
    // Ligação de convite e ainda sem chave: primeiro a pessoa escolhe o nome (ecrã de entrada).
    const token = new URLSearchParams(location.search).get('join');
    if (token && !collab.guest) {
      this.joinToken = token;
      return;
    }
    if ((await this.run({ op: 'app_state' })) && this.app?.open) {
      await project.load();
      collab.start();
    }
  }

  /** Convidado: entra com o convite e o nome que escolheu. */
  async join(name: string): Promise<boolean> {
    if (!this.joinToken) return false;
    this.busy = true;
    try {
      const r = await joinSession(this.joinToken, name);
      if (!r.ok) {
        this.error = r.error ?? tr('Não consegui entrar neste projeto.');
        return false;
      }
      this.error = null;
      collab.guest = true;
      this.joinToken = null;
      // o convite sai do endereço: não fica no histórico nem em marcadores
      history.replaceState(null, '', location.pathname);
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
      return false;
    } finally {
      this.busy = false;
    }
    await this.boot();
    return true;
  }

  /** Convidado: sai do projeto partilhado. */
  async leave() {
    await collab.leave();
    collab.reset();
    collab.guest = false;
    project.reset();
    this.app = null;
    this.error = null;
    collab.end(tr('Saíste do projeto partilhado. Para voltar a entrar, usa a ligação de convite.'));
  }

  private async enter(request: Record<string, unknown>) {
    await project.flushAll();
    if (!(await this.run(request))) return false;
    project.reset();
    nav.reset();
    if (this.app?.open) {
      await project.load();
      collab.start();
      // Quem cria o primeiro projeto a partir do lançador também vê o tutorial.
      if (tour.shouldAutoStart()) tour.start();
    }
    return true;
  }

  create = (name: string) => this.enter({ op: 'project_create', name });
  open = (path: string) => this.enter({ op: 'project_open', path });
  close = () => this.enter({ op: 'project_close' });
  refresh = () => this.run({ op: 'app_state' });

  /**
   * Escolher uma pasta no disco: diálogo nativo no Tauri; no navegador de desenvolvimento, um campo de texto.
   * Devolve `undefined` se o diálogo não puder abrir (a interface mostra então um campo para escrever o caminho).
   */
  async browse(): Promise<string | null | undefined> {
    if (window.__TAURI_INTERNALS__) {
      try {
        const r = await window.__TAURI_INTERNALS__.invoke('plugin:dialog|open', {
          options: { directory: true, multiple: false, title: tr('Abrir pasta de um projeto') },
        });
        return typeof r === 'string' ? r : null;
      } catch (e) {
        this.error = tr('Não consegui abrir o seletor de pastas ({err}). Escreve o caminho.', { err: e instanceof Error ? e.message : String(e) });
        return undefined;
      }
    }
    return undefined;
  }
}

export const host = new HostState();
