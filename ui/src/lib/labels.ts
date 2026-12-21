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

export const blockLabel: Record<string, string> = {
  heading: 'Cena',
  action: 'Ação',
  character: 'Personagem',
  dialogue: 'Diálogo',
  parenthetical: 'Indicação',
  transition: 'Transição',
  take_header: 'Take',
  line: 'Fala',
  direction: 'Direção',
  panel: 'Vinheta',
  caption: 'Legenda',
  sfx: 'Efeito',
  act_heading: 'Ato',
  stage_direction: 'Rubrica',
  visual: 'Imagem',
  audio: 'Áudio',
  note: 'Nota',
  cue: 'Deixa',
  narration: 'Narração',
  music: 'Música',
};

export const sectionLabel: Record<string, string> = {
  references: 'Referências',
  expressions: 'Expressões',
  wardrobe: 'Guarda-roupa',
};
export const sections = ['references', 'expressions', 'wardrobe'] as const;

export const unitLabelPlural = (label: string) => (label === 'Cena' ? 'Cenas' : label + 's');
