import { tCore as tr } from './i18n-core';
/**
 * Duração estimada de um guião.
 *
 * Nenhum método sozinho é fiável, por isso calculam-se vários e combinam-se. Cada um olha para uma
 * coisa diferente: páginas (o que o PDF vai ter), palavras, caracteres (tamanho do texto) e sílabas
 * (o que decide o ritmo de uma fala). Com timecodes nas falas (dobragem, vídeo) o tempo medido
 * entra com muito peso. Todas as constantes estão aqui, à vista, e o ritmo base vem das definições
 * de cada tipo de guião (palavras por minuto).
 */
import type { Block, Id, Script, Unit } from './types';
import { blockText, countWords } from './scenes';
import { countSyllables, type Lang } from './syllables';

export type MethodId = 'pages' | 'words' | 'chars' | 'syllables' | 'timecode';

export interface Estimate {
  id: MethodId;
  label: string;
  seconds: number;
  /** Peso na estimativa combinada (0–1; somam 1 entre os métodos disponíveis). */
  weight: number;
  note: string;
}

export interface DurationTotals {
  units: number;
  pages: number | null;
  words: number;
  spokenWords: number;
  chars: number;
  syllables: number;
  speeches: number;
}

export interface Duration {
  /** "Duração" ou "Tempo de leitura" (BD). */
  label: string;
  seconds: number;
  low: number;
  high: number;
  methods: Estimate[];
  totals: DurationTotals;
}

export interface DurationOptions {
  lang: Lang;
  /** Palavras por minuto de referência deste tipo de guião (definições). */
  wpm: number;
  /** Páginas de texto que o PDF terá (do Rust); null se não se sabe. */
  pages: number | null;
  fps?: number;
}

/** Sílabas por palavra e caracteres por palavra (com o espaço) em média, por língua. Valores aproximados. */
export const LANG_AVG: Record<Lang, { syllablesPerWord: number; charsPerWord: number }> = {
  pt: { syllablesPerWord: 2.4, charsPerWord: 6.0 },
  es: { syllablesPerWord: 2.2, charsPerWord: 5.9 },
  fr: { syllablesPerWord: 1.9, charsPerWord: 5.7 },
  en: { syllablesPerWord: 1.45, charsPerWord: 5.1 },
};

/** Minutos por página, só nos formatos em que a página é uma unidade de tempo reconhecida. */
export const MINUTES_PER_PAGE: Partial<Record<string, number>> = { film: 1, series: 1, stage: 1, video: 1 };

const SPOKEN: Record<string, Set<string>> = {
  film: new Set(['dialogue']),
  series: new Set(['dialogue']),
  stage: new Set(['dialogue']),
  dubbing: new Set(['line']),
  radio: new Set(['dialogue', 'narration']),
  video: new Set(['dialogue', 'narration']),
  comic: new Set<string>(),
};

/** Segundos fixos por bloco (o que não depende do texto): cabeçalhos, mudanças, sons. */
const FIXED_SECONDS: Record<string, Record<string, number>> = {
  film: { heading: 2, transition: 1 },
  series: { heading: 2, transition: 1 },
  stage: { act_heading: 4 },
  dubbing: {},
  radio: { cue: 1.5, sfx: 3, music: 4 },
  video: { sfx: 2, music: 4, on_screen_text: 2 },
  comic: { panel: 2.5 },
};

/** Blocos que só dizem quem fala: não gastam tempo por si. */
const SKIP = new Set(['character']);
const PAUSE_PER_SPEECH = 0.4;

const FALLBACK_LANG: Lang = 'pt';
const pl = (n: number, one: string, many: string) => `${n} ${tr(n === 1 ? one : many)}`;

interface Tally {
  units: number;
  words: number;
  spokenWords: number;
  actionWords: number;
  chars: number;
  spokenChars: number;
  actionChars: number;
  syllables: number;
  speeches: number;
  fixed: number;
  tcSpeeches: number;
  tcSeconds: number;
  tcStart: number | null;
  tcEnd: number | null;
}

function tally(units: Unit[], kind: string, nameOf: (id: Id) => string | null, lang: Lang): Tally {
  const spoken = SPOKEN[kind] ?? new Set<string>();
  const fixed = FIXED_SECONDS[kind] ?? {};
  const t: Tally = { units: units.length, words: 0, spokenWords: 0, actionWords: 0, chars: 0, spokenChars: 0, actionChars: 0, syllables: 0, speeches: 0, fixed: 0, tcSpeeches: 0, tcSeconds: 0, tcStart: null, tcEnd: null };
  for (const u of units) {
    for (const b of u.blocks) {
      if (SKIP.has(b.kind)) continue;
      const text = blockText(b, nameOf);
      const w = countWords(text);
      if (fixed[b.kind] !== undefined) {
        t.fixed += fixed[b.kind];
        // cabeçalhos e notas curtas não contam como palavras de ação, mas contam no total de palavras
        t.words += w;
        continue;
      }
      const c = text.replace(/\s+/g, ' ').trim().length;
      t.words += w;
      t.chars += c;
      if (spoken.has(b.kind)) {
        t.spokenWords += w;
        t.spokenChars += c;
        t.syllables += countSyllables(text, lang);
        if (w > 0) {
          t.speeches++;
          if (b.tc && b.tc.end_ms != null && b.tc.end_ms > b.tc.start_ms) {
            t.tcSpeeches++;
            t.tcSeconds += (b.tc.end_ms - b.tc.start_ms) / 1000;
          }
        }
      } else {
        t.actionWords += w;
        t.actionChars += c;
      }
      if (b.tc) {
        t.tcStart = t.tcStart === null ? b.tc.start_ms : Math.min(t.tcStart, b.tc.start_ms);
        const end = b.tc.end_ms ?? b.tc.start_ms;
        t.tcEnd = t.tcEnd === null ? end : Math.max(t.tcEnd, end);
      }
    }
  }
  return t;
}

const WEIGHTS: Record<string, Partial<Record<MethodId, number>>> = {
  film: { pages: 0.35, syllables: 0.35, words: 0.2, chars: 0.1 },
  series: { pages: 0.35, syllables: 0.35, words: 0.2, chars: 0.1 },
  stage: { pages: 0.3, syllables: 0.35, words: 0.25, chars: 0.1 },
  video: { pages: 0.15, syllables: 0.4, words: 0.3, chars: 0.15 },
  radio: { syllables: 0.5, words: 0.3, chars: 0.2 },
  dubbing: { syllables: 0.5, words: 0.3, chars: 0.2 },
  comic: { words: 0.6, chars: 0.4 },
};

/** Peso dos timecodes quando cobrem pelo menos metade das falas. */
const TIMECODE_WEIGHT = 0.6;

function secondsFor(t: Tally, o: DurationOptions): { words: number; chars: number; syllables: number } {
  const avg = LANG_AVG[o.lang] ?? LANG_AVG[FALLBACK_LANG];
  const wps = Math.max(40, o.wpm) / 60; // palavras por segundo
  const pauses = t.speeches * PAUSE_PER_SPEECH;
  const wordsSec = t.spokenWords / wps + t.actionWords / wps + t.fixed + pauses;
  const cps = wps * avg.charsPerWord;
  const charsSec = (t.spokenChars + t.actionChars) / cps + t.fixed + pauses;
  const sps = wps * avg.syllablesPerWord; // sílabas por segundo ao ritmo de referência
  const sylSec = t.syllables / sps + t.actionWords / wps + t.fixed + pauses;
  return { words: wordsSec, chars: charsSec, syllables: sylSec };
}

export function estimateDuration(script: Pick<Script, 'kind' | 'units'>, nameOf: (id: Id) => string | null, o: DurationOptions): Duration {
  const kind = script.kind;
  const t = tally(script.units, kind, nameOf, o.lang);
  const label = kind === 'comic' ? tr('Tempo de leitura') : tr('Duração');
  const totals: DurationTotals = { units: t.units, pages: o.pages, words: t.words, spokenWords: t.spokenWords, chars: t.chars, syllables: t.syllables, speeches: t.speeches };
  if (t.words === 0 && t.fixed === 0) return { label, seconds: 0, low: 0, high: 0, methods: [], totals };

  const s = secondsFor(t, o);
  const w = { ...(WEIGHTS[kind] ?? WEIGHTS.film) };
  const raw: Omit<Estimate, 'weight'>[] = [
    { id: 'words', label: tr('Palavras'), seconds: s.words, note: tr('{words} a {wpm} por minuto, mais pausas entre falas e tempos fixos', { words: pl(t.words, 'palavra', 'palavras'), wpm: Math.round(o.wpm) }) },
    { id: 'chars', label: tr('Tamanho do texto'), seconds: s.chars, note: tr('{chars} de texto corrido', { chars: pl(t.chars, 'caractere', 'caracteres') }) },
    { id: 'syllables', label: tr('Sílabas'), seconds: s.syllables, note: tr('{syllables} nas falas; o resto pelo número de palavras', { syllables: pl(t.syllables, 'sílaba', 'sílabas') }) },
  ];
  const perPage = MINUTES_PER_PAGE[kind];
  if (perPage && o.pages !== null && o.pages > 0) {
    raw.push({ id: 'pages', label: tr('Páginas'), seconds: o.pages * perPage * 60, note: tr('{pages} do PDF, cerca de {min} min por página', { pages: pl(o.pages, 'página', 'páginas'), min: perPage }) });
  }
  const coverage = t.speeches ? t.tcSpeeches / t.speeches : 0;
  if (t.tcSpeeches > 0 && coverage >= 0.5) {
    // tempo medido: soma da duração das falas com timecode, estendida às falas sem timecode ao ritmo médio medido
    const measuredRate = t.tcSeconds / t.tcSpeeches;
    const total = t.tcSeconds + measuredRate * (t.speeches - t.tcSpeeches);
    const span = t.tcStart !== null && t.tcEnd !== null && t.tcEnd > t.tcStart ? (t.tcEnd - t.tcStart) / 1000 : 0;
    raw.push({ id: 'timecode', label: tr('Timecodes'), seconds: Math.max(total, span), note: tr('{n} de {speeches} com timecode', { n: t.tcSpeeches, speeches: pl(t.speeches, 'fala', 'falas') }) });
  }

  const available = raw.filter((r) => r.id === 'timecode' || w[r.id] !== undefined);
  const base = available.filter((r) => r.id !== 'timecode');
  const hasTc = available.some((r) => r.id === 'timecode');
  const baseSum = base.reduce((a, r) => a + (w[r.id] ?? 0), 0) || 1;
  const methods: Estimate[] = available.map((r) => ({
    ...r,
    weight: r.id === 'timecode' ? TIMECODE_WEIGHT : ((w[r.id] ?? 0) / baseSum) * (hasTc ? 1 - TIMECODE_WEIGHT : 1),
  }));
  const seconds = methods.reduce((a, m) => a + m.seconds * m.weight, 0);
  const all = methods.map((m) => m.seconds);
  return { label, seconds, low: Math.min(...all), high: Math.max(...all), methods, totals };
}

/** Duração de uma cena/página sozinha (sem páginas nem timecodes): média das palavras, caracteres e sílabas. */
export function estimateUnitSeconds(unit: Unit, kind: string, nameOf: (id: Id) => string | null, o: Omit<DurationOptions, 'pages'>): number {
  const t = tally([unit], kind, nameOf, o.lang);
  if (t.words === 0 && t.fixed === 0) return 0;
  const s = secondsFor(t, { ...o, pages: null });
  return (s.words + s.chars + s.syllables) / 3;
}

export function fmtDuration(seconds: number): string {
  if (!isFinite(seconds) || seconds <= 0) return '0 min';
  if (seconds < 60) return `${Math.max(1, Math.round(seconds))} s`;
  const totalMin = Math.round(seconds / 60);
  if (totalMin < 60) return `${totalMin} min`;
  const h = Math.floor(totalMin / 60);
  const m = totalMin % 60;
  return m ? `${h} h ${String(m).padStart(2, '0')} min` : `${h} h`;
}

export type { Block };
