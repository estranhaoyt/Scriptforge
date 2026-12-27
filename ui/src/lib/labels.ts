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
