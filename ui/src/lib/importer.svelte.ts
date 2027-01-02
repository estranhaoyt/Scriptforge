import { tCore as tr } from './i18n-core';
import { project } from './project.svelte';
import { nav } from './nav.svelte';
import type { Id, ScriptKind } from './types';

export interface ScriptPreview {
  index: number;
  name: string;
  kind: ScriptKind;
  units: number;
  blocks: number;
  words: number;
}
export interface Preview {
  format: 'starc' | 'fountain' | 'fdx' | 'text';
  scripts: ScriptPreview[];
  characters: number;
  locations: number;
  notes: number;
  images: number;
  warnings: string[];
}
export interface Summary {
  scripts: number;
  script_ids: Id[];
  characters: number;
  locations: number;
  notes: number;
  images: number;
  reused: number;
  warnings: string[];
}

function toBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onerror = () => reject(r.error ?? new Error(tr('não consegui ler o ficheiro')));
    r.onload = () => resolve(String(r.result).split(',')[1] ?? '');
    r.readAsDataURL(file);
  });
}

/** Importação de Starc, Fountain e txt: escolhe o ficheiro, mostra o que vai entrar, e só depois importa. */
class Importer {
  open = $state(false);
  busy = $state(false);
  error = $state<string | null>(null);
  fileName = $state('');
  preview = $state<Preview | null>(null);
  summary = $state<Summary | null>(null);
  picked = $state<boolean[]>([]);
  kind = $state<ScriptKind>('film');
  characters = $state(true);
  locations = $state(true);
  notes = $state(true);
  private data = '';

  private clear() {
    this.error = null;
    this.fileName = '';
    this.preview = null;
    this.summary = null;
    this.picked = [];
    this.kind = 'film';
    this.characters = this.locations = this.notes = true;
    this.data = '';
  }

  /** Abre o diálogo; com um ficheiro já escolhido (vindo do lançador) passa logo à pré-visualização. */
  async start(file?: File) {
    this.clear();
    this.open = true;
    if (file) await this.load(file);
  }

  close() {
    this.open = false;
    this.clear();
  }

  private source() {
    return { name: this.fileName, data_b64: this.data };
  }

  async load(file: File) {
    this.busy = true;
    this.error = null;
    this.summary = null;
    this.preview = null;
    try {
      this.fileName = file.name;
      this.data = await toBase64(file);
      const r = await project.send<Preview>({ op: 'import_preview', source: this.source() });
      if (!r.ok || !r.data) {
        this.error = r.error ?? tr('não consegui ler este ficheiro');
        return;
      }
      this.preview = r.data;
      this.picked = r.data.scripts.map(() => true);
      this.kind = r.data.scripts[0]?.kind ?? 'film';
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    } finally {
      this.busy = false;
    }
  }

  get selectedCount() {
    return this.picked.filter(Boolean).length;
  }

  get canApply() {
    const p = this.preview;
    if (!p || this.busy) return false;
    return this.selectedCount > 0 || (this.characters && p.characters > 0) || (this.locations && p.locations > 0) || (this.notes && p.notes > 0);
  }

  async apply() {
    const p = this.preview;
    if (!p || !this.canApply) return;
    this.busy = true;
    this.error = null;
    try {
      const scripts = this.picked.map((on, i) => (on ? i : -1)).filter((i) => i >= 0);
      const r = await project.send<Summary>({
        op: 'import_apply',
        source: this.source(),
        options: {
          scripts,
          kind: p.format === 'starc' ? null : this.kind,
          characters: this.characters,
          locations: this.locations,
          notes: this.notes,
        },
      });
      if (!r.ok || !r.data) {
        this.error = r.error ?? tr('a importação falhou');
        return;
      }
      this.summary = r.data;
      this.preview = null;
      this.data = '';
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    } finally {
      this.busy = false;
    }
  }

  openFirstScript() {
    const id = this.summary?.script_ids[0];
    if (id) nav.openScene(id, null);
    this.close();
  }
}

export const importer = new Importer();
