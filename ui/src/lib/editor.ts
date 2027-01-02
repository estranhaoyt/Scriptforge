import { tCore as tl } from './i18n-core';
import { Editor, Extension, Node, mergeAttributes } from '@tiptap/core';
import Document from '@tiptap/extension-document';
import Text from '@tiptap/extension-text';
import Suggestion from '@tiptap/suggestion';
import { Plugin, PluginKey, TextSelection } from '@tiptap/pm/state';
import { Decoration, DecorationSet } from '@tiptap/pm/view';
import { Fragment, type Node as PMNodeT } from '@tiptap/pm/model';
import { lis } from './unitsync';
import { splitBlockAs } from '@tiptap/pm/commands';
import type { Block, Id, Inline, Unit } from './types';

export interface EditorHost {
  /** Tipos de bloco permitidos (vêm do perfil do guião). */
  kinds: () => string[];
  /** Nome da unidade neste perfil ("Cena", "Take", "Página"...). */
  unitLabel: () => string;
  undo: () => void;
  redo: () => void;
  scriptKind: () => string;
  /** Nome de um tipo de bloco (as definições podem renomeá-lo). */
  label: (kind: string) => string;
  /** O timecode está ativo neste tipo de guião (dobragem, vídeo...). */
  tcOn: () => boolean;
  /** `00:00:12:05 → 00:00:15:10`, para mostrar ao lado do bloco. */
  tcText: (tc: NonNullable<Block['tc']>) => string;
  /** A fala (texto, tempo) tem mais sílabas por segundo do que o limite das definições. */
  tcFast: (text: string, tc: NonNullable<Block['tc']>) => boolean;
  /**
   * Chamado antes de cada alteração do documento com o estado anterior. O editor grava esse
   * estado como passo de histórico quando a ação muda (escrever -> apagar, Enter, trocar tipo...).
   */
  beforeChange: (prev: unknown, boundary: boolean, structural: boolean) => void;
  nameOf: (id: Id) => string | null;
  isMissing: (id: Id) => boolean;
  subscribe: (fn: () => void) => () => void;
  openMention: (id: Id) => void;
  kindOf: (id: Id) => string | null;
  candidates: (query: string) => { id: Id; name: string; kind: string }[];
  createEntity: (kind: 'character' | 'location', name: string) => Promise<Id | null>;
  newId: () => Id;
  onChange: () => void;
  /** Blocos onde outras pessoas estão a escrever agora (id do bloco -> quem). */
  peerBlocks: () => Map<Id, { name: string; color: string }[]>;
}

/** O que costuma seguir-se a cada tipo de bloco, por tipo de guião (Enter no fim do bloco). */
const FOLLOW: Record<string, Record<string, string>> = {
  film: { heading: 'action', character: 'dialogue', parenthetical: 'dialogue', dialogue: 'action', transition: 'heading' },
  series: { heading: 'action', character: 'dialogue', parenthetical: 'dialogue', dialogue: 'action', transition: 'heading' },
  dubbing: { take_header: 'character', character: 'line', line: 'character', direction: 'character' },
  comic: { panel: 'character', character: 'dialogue', dialogue: 'character', thought: 'character', caption: 'character', sfx: 'character', note: 'character' },
  stage: { act_heading: 'stage_direction', stage_direction: 'character', character: 'dialogue', parenthetical: 'dialogue', dialogue: 'character' },
  video: { visual: 'character', character: 'dialogue', dialogue: 'character', narration: 'visual', on_screen_text: 'visual', music: 'visual', sfx: 'visual', note: 'visual' },
  radio: { cue: 'narration', character: 'dialogue', parenthetical: 'dialogue', dialogue: 'character', narration: 'character', sfx: 'character', music: 'character' },
};

function nextKind(kind: string, kinds: string[], scriptKind: string): string {
  const want = FOLLOW[scriptKind]?.[kind] ?? kind;
  return kinds.includes(want) ? want : kinds.includes(kind) ? kind : kinds[0];
}

/** Atributos de HTML que mostram o timecode do bloco (e se a fala é rápida demais). */
function tcAttrs(host: EditorHost, node: PMNodeT): Record<string, string> {
  const tc = node.attrs.tc as Block['tc'];
  if (!tc || !host.tcOn()) return {};
  const text = node.textBetween(0, node.content.size, ' ', (n) => host.nameOf(n.attrs.id) ?? '');
  return { 'data-tc': host.tcText(tc), ...(host.tcFast(text, tc) ? { 'data-fast': '' } : {}) };
}

/** Um bloco do guião: o tipo (ação, diálogo...) é um atributo, as regras vêm do perfil. */
function makeBlock(host: EditorHost) {
  return Node.create({
    name: 'scriptBlock',
    group: 'block',
    content: 'inline*',
    defining: true,
    addAttributes() {
      // `tc`: o tempo da fala (dobragem, vídeo). Não se vê aqui, mas tem de acompanhar o bloco, senão a primeira edição apagava-o.
      return { kind: { default: 'action' }, bid: { default: null }, tc: { default: null, rendered: false, parseHTML: () => null } };
    },
    parseHTML() {
      return [{ tag: 'div[data-block]' }];
    },
    renderHTML({ node, HTMLAttributes }) {
      return [
        'div',
        mergeAttributes(HTMLAttributes, {
          'data-block': '',
          'data-kind': node.attrs.kind,
          'data-label': host.label(node.attrs.kind),
          ...tcAttrs(host, node),
        }),
        0,
      ];
    },
    addKeyboardShortcuts() {
      const cycle = (dir: 1 | -1) => () => {
        const kinds = host.kinds();
        const { $from } = this.editor.state.selection;
        const node = $from.parent;
        if (node.type.name !== 'scriptBlock' || !kinds.length) return true;
        const i = kinds.indexOf(node.attrs.kind);
        const kind = kinds[(i + dir + kinds.length) % kinds.length];
        return this.editor.commands.command(({ tr }) => {
          tr.setNodeMarkup($from.before(), undefined, { ...node.attrs, kind });
          return true;
        });
      };
      return {
        'Mod-Enter': () => insertScene(this.editor, host),
        Backspace: () => {
          const { state, view } = this.editor;
          const { $from, empty } = state.selection;
          if (!empty || $from.parent.type.name !== 'scriptBlock' || $from.parentOffset !== 0) return false;
          const idx = $from.index(0);
          const prev = idx > 0 ? state.doc.child(idx - 1) : null;
          if (prev?.type.name !== 'sceneTitle') return false;
          // Logo a seguir ao título: apaga o bloco se estiver vazio, senão não junta ao título.
          if ($from.parent.content.size === 0) {
            const tr = state.tr.delete($from.before(), $from.after());
            tr.setSelection(TextSelection.near(tr.doc.resolve(Math.max(0, $from.before() - 1)), -1));
            view.dispatch(tr);
          }
          return true;
        },
        Tab: cycle(1),
        'Shift-Tab': cycle(-1),
        Enter: () => {
          const { state, view } = this.editor;
          if (state.selection.$from.parent.type.name !== 'scriptBlock') return false;
          const kinds = host.kinds();
          return splitBlockAs((node, atEnd) =>
            atEnd
              ? { type: node.type, attrs: { kind: nextKind(node.attrs.kind, kinds, host.scriptKind()), bid: null } }
              : null,
          )(state, view.dispatch);
        },
      };
    },
    addProseMirrorPlugins() {
      return [uniqueIdsPlugin(host), boundaryPlugin(host), presencePlugin(host)];
    },
  });
}

/**
 * Divide o histórico em ações: escrever, apagar e mexer na estrutura (Enter, mudar o tipo de bloco,
 * inserir menção) são passos diferentes. Assim Ctrl+Z volta atrás uma ação, não tudo de uma vez.
 */
/** Verdadeiro enquanto se aplica ao documento o que veio de fora. */
let remoting = false;

function boundaryPlugin(host: EditorHost) {
  let last: 'insert' | 'delete' | 'struct' | null = null;
  return new Plugin({
    key: new PluginKey('undoBoundary'),
    view: () => ({
      update(view, prev) {
        if (remoting) return; // alterações de outras pessoas não são ações minhas
        const a = prev.doc;
        const b = view.state.doc;
        if (b.eq(a)) return;
        const delta = b.content.size - a.content.size;
        const structural = b.childCount !== a.childCount || delta === 0;
        const kind = structural ? 'struct' : delta > 0 ? 'insert' : 'delete';
        host.beforeChange(a.toJSON(), kind !== last || kind === 'struct', kind === 'struct');
        last = kind;
      },
    }),
  });
}

/** Marca os blocos onde outras pessoas estão a escrever: uma barra com a cor delas e o nome. */
function presencePlugin(host: EditorHost) {
  return new Plugin({
    key: new PluginKey('presence'),
    props: {
      decorations(state) {
        const peers = host.peerBlocks();
        if (!peers.size) return null;
        const decos: Decoration[] = [];
        state.doc.descendants((node, pos) => {
          if (node.type.name !== 'scriptBlock') return false;
          const who = peers.get(node.attrs.bid as Id);
          if (who?.length) {
            decos.push(
              Decoration.node(pos, pos + node.nodeSize, {
                class: 'peer-here',
                style: `--pc:${who[0].color}`,
                'data-peer': who.map((w) => w.name).join(', '),
              }),
            );
          }
          return false;
        });
        return DecorationSet.create(state.doc, decos);
      },
    },
  });
}

/** Pede ao editor para redesenhar as marcas de presença (sem mexer no texto). */
export function refreshPresence(editor: Editor) {
  editor.view.dispatch(editor.state.tr.setMeta('presence', true).setMeta('addToHistory', false));
}

const keyOf = (n: PMNodeT): string => (n.type.name === 'sceneTitle' ? `u:${n.attrs.uid}` : `b:${n.attrs.bid}`);

/**
 * Faz o documento do editor ficar igual a `desired` mexendo só no que mudou: o cursor, a seleção e o
 * scroll de quem está a escrever ficam onde estavam. Não conta como edição minha (não grava, não entra
 * no histórico). Devolve falso se não conseguiu e teve de recarregar tudo.
 */
export function patchDoc(editor: Editor, desired: Unit[], newId: () => Id): boolean {
  const { state, view } = editor;
  const schema = state.schema;
  const target = unitsToDoc(desired, newId);
  const next = (target.content ?? []).map((j) => {
    const node = schema.nodeFromJSON(j);
    return { key: keyOf(node), node };
  });
  const old: { key: string; node: PMNodeT; pos: number }[] = [];
  state.doc.forEach((node, pos) => old.push({ key: keyOf(node), node, pos }));

  const oldIdx = new Map(old.map((o, i) => [o.key, i]));
  const seq = next.map((n) => oldIdx.get(n.key) ?? -1);
  const existing = next.map((_, i) => i).filter((i) => seq[i] >= 0);
  const keep = lis(existing.map((i) => seq[i]));
  const stable = existing.filter((_, k) => keep.has(k));

  const tr = state.tr;
  const map = (p: number) => tr.mapping.map(p);
  const end = state.doc.content.size;
  try {
    let oi = 0;
    let ni = 0;
    for (const s of [...stable, next.length]) {
      const o = s === next.length ? old.length : seq[s];
      if (oi < o || ni < s) {
        const from = oi < old.length ? old[oi].pos : end;
        const to = o < old.length ? old[o].pos : end;
        tr.replaceWith(map(from), map(to), next.slice(ni, s).map((x) => x.node));
      }
      if (s < next.length) {
        const a = old[o];
        const b = next[s].node;
        // Quem escreve pode ter um espaço no fim do bloco (acabou de o escrever e ainda vai continuar).
        // Os guiões gravam sem esse espaço, por isso o que vem de fora não o tem: nunca o apagar.
        const last = a.node.lastChild;
        const tail = last?.isText ? (last.text!.match(/\s+$/)?.[0] ?? '') : '';
        const bLast = b.lastChild;
        const bEndsWithSpace = !!bLast?.isText && /\s$/.test(bLast.text!);
        const bContent = tail && !bEndsWithSpace ? b.content.append(Fragment.from(schema.text(tail))) : b.content;
        const sameAttrs = a.node.attrs.kind === b.attrs.kind && JSON.stringify(a.node.attrs.tc) === JSON.stringify(b.attrs.tc);
        if (!sameAttrs || !a.node.content.eq(bContent)) {
          const at = map(a.pos);
          if (!sameAttrs) tr.setNodeMarkup(at, undefined, { ...a.node.attrs, kind: b.attrs.kind, tc: b.attrs.tc });
          const start = a.node.content.findDiffStart(bContent);
          if (start !== null) {
            const e = a.node.content.findDiffEnd(bContent)!;
            let [ea, eb] = [e.a, e.b];
            const overlap = start - Math.min(ea, eb);
            if (overlap > 0) (ea += overlap), (eb += overlap);
            // só o trecho que mudou: o resto do texto (e o cursor dentro dele) fica como está
            tr.replaceWith(tr.mapping.map(a.pos + 1 + start), tr.mapping.map(a.pos + 1 + ea), bContent.cut(start, eb));
          }
        }
      }
      oi = o + 1;
      ni = s + 1;
    }
    if (!tr.docChanged) return true;
    tr.setMeta('remote', true).setMeta('addToHistory', false).setMeta('preventUpdate', true);
    remoting = true;
    try {
      view.dispatch(tr);
    } finally {
      remoting = false;
    }
    return true;
  } catch {
    // Estrutura que não encaixa: recarrega tudo, mantendo o cursor no mesmo bloco.
    const memo = captureSelection(editor);
    remoting = true;
    try {
      editor.commands.setContent(target as never, false);
    } finally {
      remoting = false;
    }
    restoreSelection(editor, memo);
    return false;
  }
}

/** Garante um ID único e não nulo em cada bloco e cena (ao dividir um nó o ID era copiado). */
function uniqueIdsPlugin(host: EditorHost) {
  const attrOf: Record<string, string> = { scriptBlock: 'bid', sceneTitle: 'uid' };
  return new Plugin({
    key: new PluginKey('uniqueIds'),
    appendTransaction: (trs, _old, state) => {
      if (!trs.some((t) => t.docChanged)) return null;
      const seen = new Set<string>();
      const fixes: { pos: number; attrs: Record<string, unknown> }[] = [];
      state.doc.descendants((node, pos) => {
        const key = attrOf[node.type.name];
        if (!key) return;
        const id = node.attrs[key] as string | null;
        if (!id || seen.has(id)) fixes.push({ pos, attrs: { ...node.attrs, [key]: host.newId() } });
        else seen.add(id);
      });
      if (!fixes.length) return null;
      const tr = state.tr;
      fixes.forEach((f) => tr.setNodeMarkup(f.pos, undefined, f.attrs));
      return tr;
    },
  });
}

/** Título de cena/unidade. No documento contínuo cada título abre uma nova unidade do modelo. */
function makeSceneTitle(host: EditorHost) {
  return Node.create({
    name: 'sceneTitle',
    group: 'block',
    content: 'text*',
    defining: true,
    marks: '',
    addAttributes() {
      return { uid: { default: null } };
    },
    parseHTML() {
      return [{ tag: 'h2[data-scene]' }];
    },
    renderHTML({ HTMLAttributes }) {
      return ['h2', mergeAttributes(HTMLAttributes, { 'data-scene': '' }), 0];
    },
    addKeyboardShortcuts() {
      return {
        Tab: () => true,
        'Shift-Tab': () => true,
        Enter: () =>
          this.editor.commands.command(({ state, tr }) => {
            const { $from } = state.selection;
            if ($from.parent.type.name !== 'sceneTitle') return false;
            const after = $from.after();
            const kind = host.kinds().includes('heading') ? 'heading' : host.kinds()[0];
            tr.insert(after, state.schema.nodes.scriptBlock.create({ kind, bid: null }));
            tr.setSelection(TextSelection.create(tr.doc, after + 1));
            return true;
          }),
        Backspace: () =>
          this.editor.commands.command(({ state, tr }) => {
            const { $from, empty } = state.selection;
            if (!empty || $from.parent.type.name !== 'sceneTitle' || $from.parentOffset !== 0) return false;
            // Título vazio (e não é o primeiro): junta esta cena à anterior. Com texto: não faz nada.
            if ($from.parent.content.size === 0 && $from.index(0) > 0) {
              tr.delete($from.before(), $from.after());
              return true;
            }
            return true;
          }),
      };
    },
  });
}

/** Menção: referência por ID. Mostra sempre o nome atual da personagem. */
function makeMention(host: EditorHost) {
  return Node.create({
    name: 'mention',
    group: 'inline',
    inline: true,
    atom: true,
    selectable: true,
    addAttributes() {
      return { id: { default: null } };
    },
    parseHTML() {
      return [{ tag: 'span[data-mention]' }];
    },
    renderHTML({ node, HTMLAttributes }) {
      return [
        'span',
        mergeAttributes(HTMLAttributes, { 'data-mention': node.attrs.id, class: 'mention' }),
        host.nameOf(node.attrs.id) ?? '?',
      ];
    },
    addNodeView() {
      return ({ node }) => {
        const dom = document.createElement('span');
        dom.className = 'mention';
        dom.contentEditable = 'false';
        const id = node.attrs.id as Id;
        const paint = () => {
          dom.textContent = host.nameOf(id) ?? tl('em falta');
          dom.classList.toggle('missing', host.isMissing(id));
          dom.classList.toggle('loc', host.kindOf(id) === 'location');
          dom.title = host.kindOf(id) === 'location' ? 'Abrir local' : 'Abrir ficha';
        };
        paint();
        const off = host.subscribe(paint);
        dom.addEventListener('mousedown', (e) => {
          e.preventDefault();
          host.openMention(id);
        });
        return { dom, destroy: off };
      };
    },
  });
}

interface Item {
  id: Id | null;
  name: string;
  kind?: string;
  create?: 'character' | 'location';
}

function makeSuggestion(host: EditorHost) {
  return Extension.create({
    name: 'mentionSuggestion',
    addProseMirrorPlugins() {
      return [
        Suggestion<Item>({
          editor: this.editor,
          char: '@',
          allowSpaces: true,
          items: ({ query }) => {
            const q = query.trim();
            const found: Item[] = host.candidates(q).map((c) => ({ id: c.id, name: c.name, kind: c.kind }));
            const exact = found.some((f) => f.name.toLowerCase() === q.toLowerCase());
            const shown = found.slice(0, 8);
            if (q && !exact) shown.push({ id: null, name: q, create: 'character' }, { id: null, name: q, create: 'location' });
            return shown;
          },
          command: ({ editor, range, props }) => {
            const insert = (id: Id) =>
              editor
                .chain()
                .focus()
                .insertContentAt(range, [{ type: 'mention', attrs: { id } }, { type: 'text', text: ' ' }])
                .run();
            if (props.create) host.createEntity(props.create, props.name).then((id) => id && insert(id));
            else if (props.id) insert(props.id);
          },
          render: () => {
            let el: HTMLDivElement | null = null;
            let items: Item[] = [];
            let index = 0;
            let cmd: ((i: Item) => void) | null = null;
            const draw = (rect: DOMRect | null) => {
              if (!el) return;
              el.innerHTML = '';
              if (!items.length) {
                const empty = document.createElement('div');
                empty.className = 'sug-empty';
                empty.textContent = tl('Escreve um nome para criar uma personagem ou um local');
                el.append(empty);
              }
              items.forEach((it, i) => {
                const row = document.createElement('button');
                row.type = 'button';
                row.className = 'sug-item' + (i === index ? ' active' : '') + (it.create ? ' create' : '');
                if (it.create) {
                  row.textContent = `Criar ${it.create === 'location' ? 'local' : 'personagem'} “${it.name}”`;
                } else {
                  row.textContent = it.name;
                  const tag = document.createElement('small');
                  tag.className = 'sug-kind';
                  tag.textContent = it.kind === 'location' ? 'Local' : 'Personagem';
                  row.append(tag);
                }
                row.addEventListener('mousedown', (e) => {
                  e.preventDefault();
                  cmd?.(it);
                });
                el!.append(row);
              });
              if (rect) {
                el.style.left = `${Math.min(rect.left, window.innerWidth - 280)}px`;
                el.style.top = `${rect.bottom + 6}px`;
              }
            };
            return {
              onStart: (p) => {
                el = document.createElement('div');
                el.className = 'sug-popup';
                document.body.append(el);
                items = p.items;
                index = 0;
                cmd = p.command;
                draw(p.clientRect?.() ?? null);
              },
              onUpdate: (p) => {
                items = p.items;
                index = Math.min(index, Math.max(0, items.length - 1));
                cmd = p.command;
                draw(p.clientRect?.() ?? null);
              },
              onKeyDown: ({ event }) => {
                if (!items.length) return false;
                if (event.key === 'ArrowDown') index = (index + 1) % items.length;
                else if (event.key === 'ArrowUp') index = (index - 1 + items.length) % items.length;
                else if (event.key === 'Enter' || event.key === 'Tab') {
                  cmd?.(items[index]);
                  return true;
                } else return false;
                draw(null);
                return true;
              },
              onExit: () => {
                el?.remove();
                el = null;
              },
            };
          },
        }),
      ];
    },
  });
}

export function createEditor(element: HTMLElement, host: EditorHost): Editor {
  return new Editor({
    element,
    extensions: [
      Document.extend({ content: 'sceneTitle block*' }),
      Text,
      makeSceneTitle(host),
      makeBlock(host),
      makeMention(host),
      makeSuggestion(host),
    ],
    onUpdate: () => host.onChange(),
    editorProps: {
      attributes: { class: 'script-doc', spellcheck: 'true' },
      handleDOMEvents: {
        // Menus nativos (macOS) e atalhos do sistema: o histórico é sempre o do projeto.
        beforeinput: (_view, e) => {
          const t = (e as InputEvent).inputType;
          if (t === 'historyUndo') {
            e.preventDefault();
            host.undo();
            return true;
          }
          if (t === 'historyRedo') {
            e.preventDefault();
            host.redo();
            return true;
          }
          return false;
        },
      },
    },
  });
}

/** Nova cena a seguir à cena onde está o cursor. */
export function insertScene(editor: Editor, host: EditorHost): boolean {
  return editor.commands.command(({ state, tr }) => {
    const doc = state.doc;
    const idx = state.selection.$from.index(0);
    // fim da cena atual = início do próximo título (ou fim do documento)
    let end = doc.content.size;
    let scenes = 0;
    doc.forEach((node, off, i) => {
      if (node.type.name !== 'sceneTitle') return;
      scenes++;
      if (i > idx && end === doc.content.size) end = off;
    });
    const kinds = host.kinds();
    const kind = kinds.includes('heading') ? 'heading' : kinds[0];
    const title = state.schema.nodes.sceneTitle.create({ uid: null }, state.schema.text(`${tl(host.unitLabel())} ${scenes + 1}`));
    const block = state.schema.nodes.scriptBlock.create({ kind, bid: null });
    tr.insert(end, [title, block]);
    tr.setSelection(TextSelection.create(tr.doc, end + title.nodeSize + 1));
    tr.scrollIntoView();
    return true;
  });
}

/** Onde está o cursor, em termos que sobrevivem a recarregar o documento. */
export interface SelectionMemo {
  id: string | null;
  offset: number;
  pos: number;
}

export function captureSelection(editor: Editor): SelectionMemo {
  const { $from } = editor.state.selection;
  const a = $from.parent.attrs;
  return { id: (a.bid ?? a.uid ?? null) as string | null, offset: $from.parentOffset, pos: $from.pos };
}

export function restoreSelection(editor: Editor, memo: SelectionMemo) {
  const { doc } = editor.state;
  let target = Math.min(memo.pos, doc.content.size);
  if (memo.id) {
    doc.descendants((node, pos) => {
      if (node.attrs.bid === memo.id || node.attrs.uid === memo.id) {
        target = pos + 1 + Math.min(memo.offset, node.content.size);
        return false;
      }
      return true;
    });
  }
  const tr = editor.state.tr.setSelection(TextSelection.near(doc.resolve(target)));
  editor.view.dispatch(tr);
}

/** Posição (e nó DOM) do título da cena `uid`. */
export function findScene(editor: Editor, uid: Id): { pos: number; dom: HTMLElement | null } | null {
  let found: { pos: number } | null = null;
  editor.state.doc.descendants((node, pos) => {
    if (node.type.name === 'sceneTitle' && node.attrs.uid === uid) {
      found = { pos };
      return false;
    }
    return !found;
  });
  if (!found) return null;
  const { pos } = found as { pos: number };
  return { pos, dom: editor.view.nodeDOM(pos) as HTMLElement | null };
}

export function currentSceneUid(editor: Editor): Id | null {
  const { doc, selection } = editor.state;
  for (let i = selection.$from.index(0); i >= 0; i--) {
    const n = doc.child(i);
    if (n.type.name === 'sceneTitle') return n.attrs.uid as Id;
  }
  return null;
}

// ---- conversão documento <-> blocos do domínio --------------------------------------

type PMNode = { type: string; attrs?: Record<string, unknown>; content?: PMNode[]; text?: string };

function blockFrom(b: PMNode): Block {
  const content: Inline[] = [];
  for (const n of b.content ?? []) {
    if (n.type === 'text' && n.text) {
      const last = content[content.length - 1];
      if (last && last.type === 'text') last.text += n.text;
      else content.push({ type: 'text', text: n.text });
    } else if (n.type === 'mention' && n.attrs?.id) {
      content.push({ type: 'ref', target: n.attrs.id as Id });
    }
  }
  // Espaços no fim do bloco (ex.: o que sobra depois de uma menção) não são conteúdo.
  const tail = content[content.length - 1];
  if (tail && tail.type === 'text') {
    tail.text = tail.text.replace(/\s+$/, '');
    if (!tail.text) content.pop();
  }
  const tc = b.attrs?.tc as Block['tc'];
  return tc ? { id: b.attrs?.bid as Id, kind: b.attrs?.kind as string, content, tc } : { id: b.attrs?.bid as Id, kind: b.attrs?.kind as string, content };
}

/** Documento contínuo -> unidades do domínio. Cada título de cena abre uma unidade. */
export function docToUnits(json: unknown): Unit[] {
  return unitsFromJson(json as PMNode);
}

function unitsFromJson(json: PMNode): Unit[] {
  const units: Unit[] = [];
  let cur: Unit | null = null;
  for (const n of json.content ?? []) {
    if (n.type === 'sceneTitle') {
      const title = (n.content ?? []).map((t) => t.text ?? '').join('').trim();
      cur = { id: n.attrs?.uid as Id, title, blocks: [] };
      units.push(cur);
    } else if (n.type === 'scriptBlock' && cur) {
      cur.blocks.push(blockFrom(n));
    }
  }
  return units;
}

export function unitsToDoc(units: Unit[], newId: () => Id): PMNode {
  const list = units.length ? units : [{ id: newId(), title: '', blocks: [] }];
  const content: PMNode[] = [];
  for (const u of list) {
    content.push({
      type: 'sceneTitle',
      attrs: { uid: u.id },
      content: u.title ? [{ type: 'text', text: u.title }] : [],
    });
    for (const b of u.blocks) {
      content.push({
        type: 'scriptBlock',
        attrs: { kind: b.kind, bid: b.id, tc: b.tc ?? null },
        content: b.content.map((i) =>
          i.type === 'text' ? { type: 'text', text: i.text } : { type: 'mention', attrs: { id: i.target } },
        ),
      });
    }
  }
  return { type: 'doc', content };
}

export { TextSelection };
