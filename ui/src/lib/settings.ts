/** Espelho das definições do Rust (`app-core::settings`). O Rust é a fonte de verdade; isto serve para tipos e como valor de reserva. */
import type { ScriptKind } from './types';

export type UiLang = 'pt-PT' | 'en';
export type ScriptLang = 'pt' | 'en' | 'es' | 'fr';

export interface KindSettings {
  language: ScriptLang | null;
  reading_wpm: number;
  timecode: boolean;
  fps: number;
  max_syllables_per_second: number;
  panels_per_page: number;
  labels: Record<string, string>;
  hidden_blocks: string[];
}

export interface PdfSettings {
  paper: 'a4' | 'letter';
  font_size: number;
  title_page: boolean;
  page_numbers: boolean;
}

export interface Settings {
  ui_language: UiLang;
  script_language: ScriptLang;
  default_kind: ScriptKind;
  auto_check_updates: boolean;
  pdf: PdfSettings;
  kinds: Record<string, KindSettings>;
}

export const KINDS: ScriptKind[] = ['film', 'series', 'dubbing', 'comic', 'stage', 'video', 'radio'];

export function defaultKindSettings(kind: ScriptKind): KindSettings {
  const base: KindSettings = { language: null, reading_wpm: 150, timecode: false, fps: 25, max_syllables_per_second: 15, panels_per_page: 6, labels: {}, hidden_blocks: [] };
  switch (kind) {
    case 'film':
    case 'series':
      return { ...base, reading_wpm: 180, fps: 24 };
    case 'stage':
      return { ...base, reading_wpm: 130 };
    case 'dubbing':
    case 'video':
      return { ...base, timecode: true };
    default:
      return base;
  }
}

export function defaultSettings(): Settings {
  return {
    ui_language: 'pt-PT',
    script_language: 'pt',
    default_kind: 'film',
    auto_check_updates: true,
    pdf: { paper: 'a4', font_size: 12, title_page: true, page_numbers: true },
    kinds: Object.fromEntries(KINDS.map((k) => [k, defaultKindSettings(k)])),
  };
}

export function kindSettings(s: Settings | null | undefined, kind: ScriptKind): KindSettings {
  return { ...defaultKindSettings(kind), ...(s?.kinds?.[kind] ?? {}) };
}

export function languageFor(s: Settings | null | undefined, kind: ScriptKind): ScriptLang {
  return kindSettings(s, kind).language ?? s?.script_language ?? 'pt';
}
