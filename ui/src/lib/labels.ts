// Textos de interface (PT-PT na origem; `t()` traduz conforme a língua da interface). Os identificadores vêm do domínio; aqui só se traduzem.
import { t } from './i18n.svelte';

/** Dicionário cujos valores são traduzidos ao ler (`labels[chave]`), para se poder usar em qualquer sítio sem mudar as chamadas. */
export function translated(base: Record<string, string>): Record<string, string> {
  return new Proxy(base, {
    get: (o, k) => (typeof k === 'string' && Object.prototype.hasOwnProperty.call(o, k) ? t(o[k]) : undefined),
  });
}

const kindLabels: Record<string, string> = {
  film: 'Filme',
  series: 'Série',
  dubbing: 'Dobragem',
  comic: 'BD',
  stage: 'Teatro',
  video: 'Vídeo',
  radio: 'Rádio',
};
export const scriptKindLabel = translated(kindLabels);

/** Nome de cada tipo de bloco, por tipo de guião: o mesmo identificador chama-se diferente conforme o formato. */
const blockLabels: Record<string, Record<string, string>> = {
  film: {
    heading: 'Cabeçalho',
    action: 'Ação',
    character: 'Personagem',
    dialogue: 'Diálogo',
    parenthetical: 'Indicação',
    transition: 'Transição',
  },
  dubbing: {
    take_header: 'Take',
    character: 'Personagem',
    line: 'Fala',
    direction: 'Indicação',
  },
  comic: {
    panel: 'Vinheta',
    character: 'Personagem',
    dialogue: 'Fala',
    thought: 'Pensamento',
    caption: 'Legenda',
    sfx: 'Onomatopeia',
    note: 'Nota ao desenhador',
  },
  stage: {
    act_heading: 'Cenário',
    stage_direction: 'Rubrica',
    character: 'Personagem',
    parenthetical: 'Indicação',
    dialogue: 'Fala',
  },
  video: {
    visual: 'Imagem',
    character: 'Quem fala',
    dialogue: 'Fala',
    narration: 'Voz off',
    on_screen_text: 'Texto no ecrã',
    music: 'Música',
    sfx: 'Efeito sonoro',
    note: 'Nota',
  },
  radio: {
    cue: 'Deixa',
    narration: 'Narração',
    character: 'Personagem',
    parenthetical: 'Indicação',
    dialogue: 'Fala',
    sfx: 'Efeito',
    music: 'Música',
  },
};
blockLabels.series = blockLabels.film;

export function blockLabelFor(scriptKind: string, kind: string): string {
  const raw = blockLabels[scriptKind]?.[kind];
  return raw ? t(raw) : kind;
}

export const sectionLabel = translated({
  references: 'Referências',
  expressions: 'Expressões',
  wardrobe: 'Guarda-roupa',
});
export const sections = ['references', 'expressions', 'wardrobe'] as const;

/** Nome da unidade do guião (Cena, Take, Página, Ato, Segmento), traduzido. */
export const unitName = (label: string) => t(label);
export const unitLabelPlural = (label: string) => t(label === 'Cena' ? 'Cenas' : label + 's');
export const unitLow = (label: string) => t(label).toLowerCase();
export const unitsLow = (label: string) => unitLabelPlural(label).toLowerCase();

/** "1 palavra" / "3 palavras" */
export const plural = (n: number, one: string, many: string): string => `${n} ${t(n === 1 ? one : many)}`;
export const countWords = (n: number): string => plural(n, 'palavra', 'palavras');
/** "1 cena" / "3 cenas", conforme o tipo de guião (Cena, Take, Página, Ato, Segmento). */
export const countUnits = (n: number, unitLabel: string): string =>
  `${n} ${n === 1 ? unitLow(unitLabel) : unitsLow(unitLabel)}`;
