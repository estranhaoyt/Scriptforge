<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import type { Editor } from '@tiptap/core';
  import {
    captureSelection,
    createEditor,
    currentSceneUid,
    docToUnits,
    findScene,
    insertScene,
    restoreSelection,
    unitsToDoc,
    type EditorHost,
  } from '../lib/editor';
  import { project, newId } from '../lib/project.svelte';
  import { nav } from '../lib/nav.svelte';
  import { blockLabelFor } from '../lib/labels';
  import type { Id, Unit } from '../lib/types';

  let {
    scriptId,
    units,
    kinds,
    unitLabel,
    scriptKind,
    oncurrent,
  }: {
    scriptId: Id;
    units: Unit[];
    kinds: string[];
    unitLabel: string;
    scriptKind: string;
    oncurrent?: (uid: Id | null) => void;
  } = $props();

  const SAVE_AFTER = 600; // ms de pausa
  const SAVE_MAX = 1500; // ms no máximo sem gravar enquanto se escreve (cada gravação é um passo de undo)

  let el: HTMLDivElement;
  let page: HTMLDivElement;
  let editor: Editor | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let maxTimer: ReturnType<typeof setTimeout> | undefined;
  let kindNow = $state('');
  let empty = $state(true);
  /** Há texto escrito aqui que ainda não foi gravado no projeto. Só então se grava. */
  let dirty = false;
  /** O que o projeto já tem deste guião (assinatura), para não gravar o mesmo duas vezes. */
  let saved = '';
  /** Gravações em fila: nunca se cruzam, por isso a ordem dos passos de histórico é a da escrita. */
  let chain: Promise<void> = Promise.resolve();
  let flushSoon = false;

  const sig = (u: Unit[]) => JSON.stringify(u);
  const plain = (s: string) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();

  const host: EditorHost = {
    kinds: () => kinds,
    unitLabel: () => unitLabel,
    undo: () => void project.undo(),
    redo: () => void project.redo(),
    scriptKind: () => scriptKind,
    beforeChange: (prev, boundary, structural) => {
      // A ação mudou (escrever -> apagar, Enter, trocar de tipo...): fecha o passo anterior com o estado de antes.
      if (boundary && dirty) save(docToUnits(prev));
      flushSoon = structural;
    },
    nameOf: project.nameOf,
    isMissing: project.isMissing,
    subscribe: (fn) => project.subscribe(fn),
    openMention: (id) => (nav.peekId = id),
    kindOf: project.kindOf,
    candidates: (q) =>
      [...project.characters, ...project.locations]
        .map((c) => ({ id: c.id, name: project.nameOf(c.id) ?? '', kind: c.entity.entity }))
        .filter((c) => !q || plain(c.name).includes(plain(q)))
        .sort((a, b) => a.name.localeCompare(b.name, 'pt')),
    createEntity: async (kind, name) => {
      const id = newId();
      const r = await project.dispatch(kind === 'location' ? { cmd: 'create_location', id, name } : { cmd: 'create_character', id, name });
      if (r.ok) project.notify(`${kind === 'location' ? 'Local' : 'Personagem'} “${name}” ${kind === 'location' ? 'criado' : 'criada'}`, true);
      return r.ok ? id : null;
    },
    newId,
    onChange: () => {
      dirty = true;
      refreshState();
      clearTimeout(timer);
      timer = setTimeout(flush, flushSoon ? 0 : SAVE_AFTER);
      maxTimer ??= setTimeout(flush, SAVE_MAX);
    },
  };

  function refreshState() {
    if (!editor) return;
    const sel = editor.state.selection.$from;
    kindNow = sel.parent.type.name === 'scriptBlock' ? sel.parent.attrs.kind : '';
    empty = editor.state.doc.childCount <= 2 && editor.state.doc.textContent.length === 0;
    oncurrent?.(currentSceneUid(editor));
  }

  function current(): Unit[] {
    return docToUnits(editor!.getJSON() as never);
  }

  function save(units: Unit[]) {
    chain = chain.then(async () => {
      const key = sig(units);
      if (key === saved) return;
      saved = key;
      await project.dispatch({ cmd: 'set_units', script: scriptId, units });
    });
    return chain;
  }

  function flush(): Promise<void> {
    clearTimeout(timer);
    clearTimeout(maxTimer);
    timer = maxTimer = undefined;
    // Sem edições locais não se grava: um undo a meio nunca pode ser "reescrito" por um estado velho.
    if (!editor || !dirty) return chain;
    dirty = false;
    return save(current());
  }

  /** (Re)carrega o documento a partir do modelo, mantendo o cursor e o scroll onde estavam. */
  function load() {
    if (!editor) return;
    const memo = editor.isFocused || editor.state.selection.from > 1 ? captureSelection(editor) : null;
    const top = page?.scrollTop ?? 0;
    editor.commands.setContent(unitsToDoc(units, newId) as never, false);
    saved = sig(units);
    dirty = false;
    if (memo) restoreSelection(editor, memo);
    if (page) page.scrollTop = top;
    refreshState();
  }

  function setKind(kind: string) {
    if (!editor) return;
    const sel = editor.state.selection.$from;
    const node = sel.parent;
    if (node.type.name !== 'scriptBlock') return;
    editor
      .chain()
      .focus()
      .command(({ tr }) => {
        tr.setNodeMarkup(sel.before(), undefined, { ...node.attrs, kind });
        return true;
      })
      .run();
    refreshState();
  }

  export function scrollToScene(uid: Id) {
    if (!editor) return;
    const f = findScene(editor, uid);
    if (!f) return;
    f.dom?.scrollIntoView({ block: 'start', behavior: 'smooth' });
    editor.chain().setTextSelection(f.pos + 1).run();
  }
  export function newScene() {
    if (editor) insertScene(editor, host);
    editor?.commands.focus();
  }
  export function removeScene(uid: Id) {
    if (!editor) return;
    const f = findScene(editor, uid);
    if (!f) return;
    const doc = editor.state.doc;
    let to = doc.content.size;
    let seenSelf = false;
    doc.forEach((node, off) => {
      if (node.type.name !== 'sceneTitle') return;
      if (off === f.pos) seenSelf = true;
      else if (seenSelf && to === doc.content.size) to = off;
    });
    editor.chain().command(({ tr }) => (tr.delete(f.pos, to), true)).run();
  }

  onMount(() => {
    editor = createEditor(el, host);
    editor.on('selectionUpdate', refreshState);
    editor.on('focus', refreshState);
    load();
    project.flushers.add(flush);
  });

  // O editor só recarrega quando o histórico (undo/redo) muda o conteúdo por fora, ou quando ainda está
  // vazio e o projeto acabou de criar a primeira cena. Em qualquer outro caso, quem manda é o que se escreve.
  let epoch = project.epoch;
  $effect(() => {
    const e = project.epoch;
    const incoming = sig(units);
    if (!editor) return;
    if (e !== epoch) {
      epoch = e;
      load();
    } else if (editor.state.doc.textContent.length === 0 && editor.state.doc.childCount <= 2 && incoming !== saved && !dirty) {
      load();
    }
  });

  onDestroy(() => {
    project.flushers.delete(flush);
    flush();
    editor?.destroy();
  });
</script>

<div class="editor-wrap">
  <div class="kind-bar" role="toolbar" aria-label="Tipo de bloco">
    {#each kinds as k}
      <button
        type="button"
        class="chip"
        class:active={kindNow === k}
        onmousedown={(e) => e.preventDefault()}
        onclick={() => setKind(k)}>{blockLabelFor(scriptKind, k)}</button
      >
    {/each}
    <button type="button" class="chip add" onmousedown={(e) => e.preventDefault()} onclick={newScene} title="Ctrl+Enter">+ {unitLabel}</button>
    <span class="hint"><kbd>Tab</kbd> tipo · <kbd>@</kbd> personagem ou local · <kbd>Ctrl</kbd>+<kbd>Z</kbd> desfaz</span>
  </div>
  <div class="page" bind:this={page}>
    {#if empty}
      <div class="placeholder">Carrega Enter no título e começa a escrever. Usa <kbd>@</kbd> para ligar uma personagem ou um local.</div>
    {/if}
    <div bind:this={el} class="editor-host"></div>
  </div>
</div>
