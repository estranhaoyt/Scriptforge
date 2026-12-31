// Textos de interface (PT-PT). Os identificadores vêm do domínio; aqui só se traduzem.
export const scriptKindLabel: Record<string, string> = {
  film: 'Filme',
  series: 'Série',
  dubbing: 'Dobragem',
  comic: 'BD',
  stage: 'Teatro',
  video: 'Vídeo',
  radio: 'Rádio',
};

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
  return blockLabels[scriptKind]?.[kind] ?? kind;
}

export const sectionLabel: Record<string, string> = {
  references: 'Referências',
  expressions: 'Expressões',
  wardrobe: 'Guarda-roupa',
};
export const sections = ['references', 'expressions', 'wardrobe'] as const;

export const unitLabelPlural = (label: string) => (label === 'Cena' ? 'Cenas' : label + 's');

/** "1 palavra" / "3 palavras" */
export const plural = (n: number, one: string, many: string): string => `${n} ${n === 1 ? one : many}`;
export const countWords = (n: number): string => plural(n, 'palavra', 'palavras');
/** "1 cena" / "3 cenas", conforme o tipo de guião (Cena, Take, Página, Ato, Segmento). */
export const countUnits = (n: number, unitLabel: string): string =>
  `${n} ${n === 1 ? unitLabel.toLowerCase() : unitLabelPlural(unitLabel).toLowerCase()}`;
