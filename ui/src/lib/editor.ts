import { Editor, Extension, Node, mergeAttributes } from '@tiptap/core';
import Document from '@tiptap/extension-document';
import Text from '@tiptap/extension-text';
import History from '@tiptap/extension-history';
import Suggestion from '@tiptap/suggestion';
import { Plugin, PluginKey, TextSelection } from '@tiptap/pm/state';
import { splitBlockAs } from '@tiptap/pm/commands';
import type { Block, Id, Inline } from './types';
import { blockLabel } from './labels';

export interface EditorHost {
  /** Tipos de bloco permitidos (vêm do perfil do guião). */
  kinds: () => string[];
  nameOf: (id: Id) => string | null;
  isMissing: (id: Id) => boolean;
  subscribe: (fn: () => void) => () => void;
  openMention: (id: Id) => void;
  candidates: (query: string) => { id: Id; name: string }[];
  createCharacter: (name: string) => Promise<Id | null>;
  newId: () => Id;
  onChange: () => void;
}

const FOLLOW: Record<string, string> = {
  heading: 'action',
  character: 'dialogue',
  parenthetical: 'dialogue',
  dialogue: 'action',
  transition: 'heading',
  take_header: 'character',
  line: 'character',
  panel: 'dialogue',
  stage_direction: 'character',
  act_heading: 'stage_direction',
  cue: 'narration',
};

function nextKind(kind: string, kinds: string[]): string {
  const want = FOLLOW[kind] ?? kind;
  return kinds.includes(want) ? want : kinds.includes(kind) ? kind : kinds[0];
}

/** Um bloco do guião: o tipo (ação, diálogo...) é um atributo, as regras vêm do perfil. */
function makeBlock(host: EditorHost) {
  return Node.create({
    name: 'scriptBlock',
    group: 'block',
    content: 'inline*',
    defining: true,
    addAttributes() {
      return { kind: { default: 'action' }, bid: { default: null } };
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
          'data-label': blockLabel[node.attrs.kind] ?? node.attrs.kind,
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
        Tab: cycle(1),
        'Shift-Tab': cycle(-1),
        Enter: () => {
          const { state, view } = this.editor;
          const kinds = host.kinds();
          return splitBlockAs((node, atEnd) =>
            atEnd
              ? { type: node.type, attrs: { kind: nextKind(node.attrs.kind, kinds), bid: null } }
              : null,
          )(state, view.dispatch);
        },
      };
    },
    addProseMirrorPlugins() {
      // Garante um `bid` único e não nulo em cada bloco (ao dividir um bloco o ID era copiado).
      return [
        new Plugin({
          key: new PluginKey('uniqueBlockIds'),
          appendTransaction: (trs, _old, state) => {
            if (!trs.some((t) => t.docChanged)) return null;
            const seen = new Set<string>();
            const fixes: { pos: number; attrs: Record<string, unknown> }[] = [];
            state.doc.descendants((node, pos) => {
              if (node.type.name !== 'scriptBlock') return;
              const id = node.attrs.bid as string | null;
              if (!id || seen.has(id)) {
                fixes.push({ pos, attrs: { ...node.attrs, bid: host.newId() } });
              } else seen.add(id);
            });
            if (!fixes.length) return null;
            const tr = state.tr;
            fixes.forEach((f) => tr.setNodeMarkup(f.pos, undefined, f.attrs));
            return tr;
          },
        }),
      ];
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
          dom.textContent = host.nameOf(id) ?? 'em falta';
          dom.classList.toggle('missing', host.isMissing(id));
          dom.title = 'Abrir ficha';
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
  create?: boolean;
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
            const found: Item[] = host.candidates(q).map((c) => ({ id: c.id, name: c.name }));
            const exact = found.some((f) => f.name.toLowerCase() === q.toLowerCase());
            if (q && !exact) found.push({ id: null, name: q, create: true });
            return found.slice(0, 8);
          },
          command: ({ editor, range, props }) => {
            const insert = (id: Id) =>
              editor
                .chain()
                .focus()
                .insertContentAt(range, [{ type: 'mention', attrs: { id } }, { type: 'text', text: ' ' }])
                .run();
            if (props.create) host.createCharacter(props.name).then((id) => id && insert(id));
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
                empty.textContent = 'Escreve um nome para criar uma personagem';
                el.append(empty);
              }
              items.forEach((it, i) => {
                const row = document.createElement('button');
                row.type = 'button';
                row.className = 'sug-item' + (i === index ? ' active' : '') + (it.create ? ' create' : '');
                row.textContent = it.create ? `Criar personagem “${it.name}”` : it.name;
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
      Document.extend({ content: 'scriptBlock+' }),
      Text,
      History,
      makeBlock(host),
      makeMention(host),
      makeSuggestion(host),
    ],
    onUpdate: () => host.onChange(),
    editorProps: { attributes: { class: 'script-doc', spellcheck: 'true' } },
  });
}

// ---- conversão documento <-> blocos do domínio --------------------------------------

type PMNode = { type: string; attrs?: Record<string, unknown>; content?: PMNode[]; text?: string };

export function docToBlocks(json: PMNode): Block[] {
  const blocks: Block[] = [];
  for (const b of json.content ?? []) {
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
    blocks.push({ id: b.attrs?.bid as Id, kind: b.attrs?.kind as string, content });
  }
  return normalize(blocks);
}

/** Um documento com um único bloco vazio é o mesmo que "sem blocos". */
export function normalize(blocks: Block[]): Block[] {
  if (blocks.length === 1 && blocks[0].content.length === 0) return [];
  return blocks;
}

export function blocksToDoc(blocks: Block[], kinds: string[], newId: () => Id): PMNode {
  const list = blocks.length ? blocks : [{ id: newId(), kind: kinds.includes('action') ? 'action' : kinds[0], content: [] }];
  return {
    type: 'doc',
    content: list.map((b) => ({
      type: 'scriptBlock',
      attrs: { kind: b.kind, bid: b.id },
      content: b.content.map((i) =>
        i.type === 'text' ? { type: 'text', text: i.text } : { type: 'mention', attrs: { id: i.target } },
      ),
    })),
  };
}

export { TextSelection };
