import { call } from './backend';
import { project } from './project.svelte';
import { nav } from './nav.svelte';
import { tour } from './tour.svelte';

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
}

/** Que projeto está aberto e quais existem. A escolha de projeto vive aqui; o conteúdo, no `project`. */
class HostState {
  app = $state<AppState | null>(null);
  error = $state<string | null>(null);
  busy = $state(false);

  private async run(request: Record<string, unknown>): Promise<boolean> {
    this.busy = true;
    try {
      const r = await call<AppState>(request);
      this.error = r.ok ? null : (r.error ?? 'erro desconhecido');
      if (r.ok && r.data) this.app = r.data as AppState;
      return r.ok;
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
      return false;
    } finally {
      this.busy = false;
    }
  }

  /** Arranque: vê se já há projeto aberto (o último é reaberto pelo servidor). */
  async boot() {
    if (await this.run({ op: 'app_state' }) && this.app?.open) await project.load();
  }

  private async enter(request: Record<string, unknown>) {
    await project.flushAll();
    if (!(await this.run(request))) return false;
    project.reset();
    nav.reset();
    if (this.app?.open) {
      await project.load();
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
          options: { directory: true, multiple: false, title: 'Abrir pasta de um projeto' },
        });
        return typeof r === 'string' ? r : null;
      } catch (e) {
        this.error = `Não consegui abrir o seletor de pastas (${e instanceof Error ? e.message : String(e)}). Escreve o caminho.`;
        return undefined;
      }
    }
    return undefined;
  }
}

export const host = new HostState();
