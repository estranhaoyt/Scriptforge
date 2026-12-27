import { project } from './project.svelte';
import { nav, type Tab } from './nav.svelte';
import type { Script } from './types';

export interface Step {
  id: string;
  title: string;
  body: string;
  /** Seletor CSS do que se destaca. Sem alvo, o cartão fica ao centro. */
  target?: string;
  tab?: Tab;
  /** Passo interativo: quando isto passa a verdadeiro, avança sozinho. */
  done?: () => boolean;
  /** Mensagem enquanto espera que o utilizador faça a ação. */
  hint?: string;
  skipIf?: () => boolean;
  center?: boolean;
}

const KEY = 'sf.tour';

const scripts = () => project.scripts.map((s) => s.entity as Script);
const hasText = () => scripts().some((s) => s.units.some((u) => u.blocks.some((b) => b.content.length > 0)));
const hasMention = () => scripts().some((s) => s.units.some((u) => u.blocks.some((b) => b.content.some((i) => i.type === 'ref'))));

export const steps: Step[] = [
  {
    id: 'welcome',
    center: true,
    title: 'Bem-vindo ao ScriptForge',
    body: 'Aqui tudo está ligado: personagens, cenas e imagens guardam-se uma só vez e ligam-se por identificador, não por nome. Vamos escrever um mini-guião em dois minutos para veres como funciona.',
  },
  {
    id: 'create-script',
    title: 'Cria o teu primeiro guião',
    body: 'Dá-lhe um nome e escolhe o tipo: filme, série, dobragem, BD, teatro, vídeo ou rádio. Cada tipo tem os seus próprios blocos.',
    target: '.empty-state .card',
    tab: 'script',
    skipIf: () => project.scripts.length > 0,
    done: () => project.scripts.length > 0,
    hint: 'Carrega em “Criar guião” para continuar.',
  },
  {
    id: 'write',
    title: 'Escreve diretamente no guião',
    body: 'Clica no título da cena, carrega Enter e escreve. Enter segue a convenção (cena, ação, personagem, diálogo) e Tab muda o tipo do bloco. Ctrl+Enter abre uma nova cena no mesmo documento.',
    target: '.page',
    tab: 'script',
    done: hasText,
    hint: 'Escreve uma linha qualquer.',
  },
  {
    id: 'mention',
    title: 'Liga uma personagem com @',
    body: 'Escreve @ e um nome, por exemplo @Maria. Se a personagem não existe, é criada na hora. No texto fica só uma ligação: se mudares o nome da ficha, o guião muda sozinho.',
    target: '.page',
    tab: 'script',
    done: hasMention,
    hint: 'Experimenta escrever @ e um nome, e carrega Enter.',
  },
  {
    id: 'peek',
    title: 'Ficha rápida sem sair do texto',
    body: 'Clica na menção que acabaste de criar para espreitar a ficha da personagem, sem perderes o sítio onde estavas a escrever.',
    target: '.script-doc .mention',
    tab: 'script',
    skipIf: () => !hasMention(),
    done: () => nav.peekId !== null,
    hint: 'Clica na menção destacada.',
  },
  {
    id: 'open-characters',
    title: 'Personagens e galeria',
    body: 'Abre o separador Personagens. Cada ficha tem descrição, arco e uma galeria de imagens.',
    target: 'button[aria-label="Personagens"]',
    skipIf: () => nav.tab === 'characters',
    done: () => nav.tab === 'characters',
    hint: 'Carrega em Personagens.',
  },
  {
    id: 'sheet',
    title: 'Uma ficha, usada em todo o lado',
    body: 'Muda o nome aqui e volta ao guião: a menção já mostra o nome novo. Arrasta imagens para as secções da galeria (referências, expressões, guarda-roupa); o mesmo ficheiro nunca é guardado duas vezes.',
    target: '.sheet',
    tab: 'characters',
    skipIf: () => project.characters.length === 0,
  },
  {
    id: 'places',
    title: 'Locais e notas também são fichas',
    body: 'Escreve @ e o nome de um local no guião para o criares e ligares, tal como as personagens. Os locais têm galeria de referências e as notas guardam ideias e worldbuilding. Tudo fica ligado ao resto do projeto.',
    target: 'button[aria-label="Locais"]',
  },
  {
    id: 'mindmap',
    title: 'Mapa mental com tudo o que já criaste',
    body: 'No Mapa mental pões personagens, locais e notas já existentes, ou ideias soltas, e ligas tudo com setas. Uma ideia solta pode ser promovida a personagem, local ou nota e passa a existir em todos os separadores. Se mudares um nome na ficha, o mapa atualiza-se.',
    target: 'button[aria-label="Mapa mental"]',
    tab: 'mindmap',
  },
  {
    id: 'board',
    title: 'Quadro de cenas e apresentações',
    body: 'O Quadro mostra as cenas como cartões e como linha do tempo: arrasta para reordenar e escolhe uma personagem ou local para ver onde aparece. Em Apresentações montas slides e moodboards com as fichas e imagens que já tens. Se mudares uma ficha, o slide acompanha.',
    target: 'button[aria-label="Quadro"]',
    tab: 'board',
  },
  {
    id: 'search',
    title: 'Pesquisa e etiquetas',
    body: 'Ctrl+K pesquisa em todo o projeto: fichas, notas, mapas e o próprio texto dos guiões. Põe etiquetas em personagens, locais e notas para filtrar as listas e encontrar tudo mais depressa. Em Estatísticas vês quem fala mais e onde se passa a ação. Em Importar (na barra de cima) trazes projetos do Starc, ficheiros Fountain ou texto simples.',
    target: '.topbar',
  },
  {
    id: 'undo',
    title: 'Desfazer, sempre',
    body: 'Ctrl+Z desfaz e Ctrl+Shift+Z refaz, passo a passo, tanto para o texto como para o resto do projeto. Podes recuar muito e voltar a avançar.',
    target: '.topbar .row',
    done: () => project.historyMoves > 0,
    hint: 'Carrega em Desfazer, ou experimenta Ctrl+Z.',
  },
  {
    id: 'finish',
    center: true,
    title: 'Já sabes o essencial',
    body: 'Tudo o que escreves grava-se sozinho e fica no teu computador. No separador Guião podes exportar para Fountain. Para rever este tutorial, usa o botão “Tutorial” no canto superior direito.',
  },
];

class Tour {
  active = $state(false);
  index = $state(0);
  step = $derived(steps[this.index]);

  private persist(done: boolean) {
    try {
      if (done) localStorage.setItem(KEY, 'done');
      else localStorage.removeItem(KEY);
    } catch {
      /* sem armazenamento: o tutorial volta a aparecer no próximo arranque */
    }
  }

  shouldAutoStart(): boolean {
    try {
      return localStorage.getItem(KEY) !== 'done';
    } catch {
      return true;
    }
  }

  start() {
    this.persist(false);
    this.active = true;
    this.go(0, 1);
  }

  /** Vai para o passo `i`, saltando os que já não fazem sentido, na direção `dir`. */
  go(i: number, dir: 1 | -1) {
    let n = i;
    while (n >= 0 && n < steps.length && steps[n].skipIf?.()) n += dir;
    if (n >= steps.length) return this.finish();
    if (n < 0) n = 0;
    this.index = n;
    const t = steps[n].tab;
    if (t && nav.tab !== t) nav.tab = t;
  }

  next() {
    this.go(this.index + 1, 1);
  }
  prev() {
    this.go(this.index - 1, -1);
  }
  finish() {
    this.active = false;
    nav.peekId = null;
    this.persist(true);
  }
}

export const tour = new Tour();
