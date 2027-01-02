import { tCore as tr } from './i18n-core';
// Atualizações a partir do GitHub (só no desktop). O Rust verifica a assinatura e instala; isto só
// mostra o estado. Ao arrancar procura em silêncio e nunca interrompe: só aparece um ponto no botão
// da versão. Instalar pede sempre confirmação e grava o que está por gravar antes de fechar.
import { native } from './backend';
import { project } from './project.svelte';

type Status = 'idle' | 'checking' | 'current' | 'available' | 'unconfigured' | 'error' | 'installing';

interface CheckResult {
  status: 'unconfigured' | 'current' | 'available';
  current: string;
  version?: string;
  notes?: string;
  date?: string | null;
}
interface Progress {
  phase: 'idle' | 'downloading' | 'installing' | 'failed';
  downloaded: number;
  total: number | null;
  error: string | null;
}

/** Tempo até à verificação automática: deixa o projeto abrir primeiro. */
const AUTO_CHECK_DELAY_MS = 3000;

class Updates {
  open = $state(false);
  status = $state<Status>('idle');
  current = $state('');
  version = $state('');
  notes = $state('');
  date = $state<string | null>(null);
  error = $state<string | null>(null);
  progress = $state<Progress>({ phase: 'idle', downloaded: 0, total: null, error: null });
  private started = false;
  private timer: ReturnType<typeof setInterval> | null = null;

  /** Só existe no desktop. */
  get supported() {
    return typeof window !== 'undefined' && !!window.__TAURI_INTERNALS__;
  }
  get hasUpdate() {
    return this.status === 'available';
  }
  get percent(): number | null {
    const { downloaded, total } = this.progress;
    return total ? Math.min(100, Math.round((downloaded / total) * 100)) : null;
  }

  /** Chamar uma vez, quando a app já sabe as definições. */
  async init(autoCheck: boolean) {
    if (this.started || !this.supported) return;
    this.started = true;
    try {
      this.current = (await native<string>('app_version')) ?? '';
    } catch {
      /* sem versão: o botão mostra só "Atualizações" */
    }
    if (autoCheck) setTimeout(() => void this.check(true), AUTO_CHECK_DELAY_MS);
  }

  /** `silent`: verificação automática; falhas de rede não incomodam. */
  async check(silent = false) {
    if (!this.supported || this.status === 'checking' || this.status === 'installing') return;
    const before = this.status;
    this.status = 'checking';
    this.error = null;
    try {
      const r = await native<CheckResult>('update_check');
      if (!r) return;
      this.current = r.current;
      if (r.status === 'available') {
        this.status = 'available';
        this.version = r.version ?? '';
        this.notes = r.notes ?? '';
        this.date = r.date ?? null;
      } else {
        this.status = r.status;
      }
    } catch (e) {
      if (silent) {
        this.status = before;
      } else {
        this.status = 'error';
        this.error = typeof e === 'string' ? e : e instanceof Error ? e.message : tr('Não foi possível procurar atualizações.');
      }
    }
  }

  async install() {
    if (this.status !== 'available') return;
    this.status = 'installing';
    this.error = null;
    this.progress = { phase: 'downloading', downloaded: 0, total: null, error: null };
    try {
      // o que está por gravar vai para o disco antes de a app fechar
      await project.flushAll();
      this.timer = setInterval(() => void this.poll(), 250);
      await native('update_install');
      // Só chega aqui se a app não fechou (não deve acontecer): volta a mostrar a versão.
      this.status = 'available';
    } catch (e) {
      this.status = 'error';
      this.error = typeof e === 'string' ? e : e instanceof Error ? e.message : tr('A atualização falhou.');
    } finally {
      if (this.timer) clearInterval(this.timer);
      this.timer = null;
    }
  }

  private async poll() {
    try {
      const p = await native<Progress>('update_progress');
      if (p) this.progress = p;
    } catch {
      /* o próximo ciclo tenta outra vez */
    }
  }
}

export const updates = new Updates();

export function formatBytes(n: number): string {
  if (n < 1024 * 1024) return `${Math.max(1, Math.round(n / 1024))} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}
