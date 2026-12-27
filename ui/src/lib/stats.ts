import type { Id, Script } from './types';
import { blockText, countWords } from './scenes';

export interface Speaker {
  id: Id;
  words: number;
  speeches: number;
  scenes: number;
}

export interface ScriptStats {
  scenes: number;
  words: number;
  spokenWords: number;
  panels: number;
  /** Minutos estimados (só para formatos em que isso faz sentido). */
  minutes: number | null;
  speakers: Speaker[];
  /** Cenas em que cada local é mencionado. */
  places: { id: Id; scenes: number }[];
  longest: { title: string; words: number } | null;
  shortest: { title: string; words: number } | null;
}

const SPEECH_KINDS = new Set(['dialogue', 'line', 'thought']);

/** Palavras por minuto, por tipo de guião: valores de referência da indústria, só para dar uma ordem de grandeza. */
const WORDS_PER_MINUTE: Record<string, number> = { film: 180, series: 180, stage: 130, radio: 150, video: 150, dubbing: 150 };

/**
 * Calcula as estatísticas de um guião a partir do estado. Quem fala é a menção do último bloco "character"
 * antes de cada fala; é o mesmo critério para todos os formatos.
 */
export function scriptStats(script: Script, nameOf: (id: Id) => string | null, isPlace: (id: Id) => boolean): ScriptStats {
  const speakers = new Map<Id, Speaker>();
  const places = new Map<Id, number>();
  let words = 0;
  let spoken = 0;
  let panels = 0;
  const sizes: { title: string; words: number }[] = [];

  for (const u of script.units) {
    let current: Id | null = null;
    let sceneWords = 0;
    const seenSpeakers = new Set<Id>();
    const seenPlaces = new Set<Id>();
    for (const b of u.blocks) {
      const w = countWords(blockText(b, nameOf));
      words += w;
      sceneWords += w;
      if (b.kind === 'panel') panels++;
      for (const i of b.content) if (i.type === 'ref' && isPlace(i.target)) seenPlaces.add(i.target);
      if (b.kind === 'character') {
        const ref = b.content.find((i) => i.type === 'ref');
        current = ref && ref.type === 'ref' ? ref.target : null;
      } else if (SPEECH_KINDS.has(b.kind) && current) {
        spoken += w;
        const sp = speakers.get(current) ?? { id: current, words: 0, speeches: 0, scenes: 0 };
        sp.words += w;
        sp.speeches += 1;
        if (!seenSpeakers.has(current)) {
          seenSpeakers.add(current);
          sp.scenes += 1;
        }
        speakers.set(current, sp);
      } else if (!SPEECH_KINDS.has(b.kind) && b.kind !== 'parenthetical') {
        current = null;
      }
    }
    for (const p of seenPlaces) places.set(p, (places.get(p) ?? 0) + 1);
    sizes.push({ title: u.title || 'Sem título', words: sceneWords });
  }

  const wpm = WORDS_PER_MINUTE[script.kind];
  const sorted = [...sizes].sort((a, b) => b.words - a.words);
  return {
    scenes: script.units.length,
    words,
    spokenWords: spoken,
    panels,
    minutes: wpm && words ? Math.max(1, Math.round(words / wpm)) : null,
    speakers: [...speakers.values()].sort((a, b) => b.words - a.words),
    places: [...places.entries()].map(([id, scenes]) => ({ id, scenes })).sort((a, b) => b.scenes - a.scenes),
    longest: sorted[0] ?? null,
    shortest: sorted.length > 1 ? sorted[sorted.length - 1] : null,
  };
}
