import type { Block, Id, Unit } from './types';

/** Texto corrido de um bloco; as menções entram com o nome atual da ficha. */
export function blockText(b: Block, nameOf: (id: Id) => string | null): string {
  return b.content.map((i) => (i.type === 'text' ? i.text : (nameOf(i.target) ?? ''))).join('');
}

export function countWords(text: string): number {
  const m = text.trim().match(/\S+/g);
  return m ? m.length : 0;
}

export interface SceneInfo {
  unit: Unit;
  words: number;
  preview: string;
  /** Personagens e locais mencionados, sem repetir, pela ordem em que aparecem. */
  refs: Id[];
}

export function sceneInfo(unit: Unit, nameOf: (id: Id) => string | null): SceneInfo {
  let words = 0;
  const refs: Id[] = [];
  let preview = '';
  for (const b of unit.blocks) {
    const t = blockText(b, nameOf);
    words += countWords(t);
    // O resumo prefere a primeira descrição (ação, vinheta, imagem...) ao cabeçalho e às falas.
    if (!preview && t.trim() && !['heading', 'character', 'dialogue', 'line', 'parenthetical'].includes(b.kind)) preview = t.trim();
    for (const i of b.content) if (i.type === 'ref' && !refs.includes(i.target)) refs.push(i.target);
  }
  if (!preview) {
    const first = unit.blocks.map((b) => blockText(b, nameOf).trim()).find(Boolean);
    preview = first ?? '';
  }
  return { unit, words, preview: preview.length > 150 ? preview.slice(0, 149) + '…' : preview, refs };
}
