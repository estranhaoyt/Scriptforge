<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import type { Editor } from '@tiptap/core';
  import {
    captureSelection,
    createEditor,
    currentSceneUid,
    docToUnits,
    findScene,
    insertScene,
    patchDoc,
    refreshPresence,
    restoreSelection,
    unitsToDoc,
    type EditorHost,
  } from '../lib/editor';
  import { project, newId } from '../lib/project.svelte';
  import { collab } from '../lib/collab.svelte';
  import { diffUnits, reconcile } from '../lib/unitsync';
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
    readonly = false,
  }: {
    scriptId: Id;
    units: Unit[];
    kinds: string[];
    unitLabel: string;
    scriptKind: string;
    oncurrent?: (uid: Id | null) => void;
    /** Só leitura (função de leitor numa partilha). */
    readonly?: boolean;
  } = $props();

  // Gravar mais depressa quando há mais pessoas no projeto: os outros veem o que escreves em menos de meio segundo.
  // (Cada gravação é um passo de undo, por isso a pausa só encurta quando há partilha.)
  const shared = () => collab.sharing || collab.guest;
  const SAVE_AFTER = () => (shared() ? 300 : 600); // ms de pausa
  const SAVE_MAX = () => (shared() ? 1000 : 1500); // ms no máximo sem gravar enquanto se escreve

  let el: HTMLDivElement;
  let page: HTMLDivElement;
  let editor: Editor | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let maxTimer: ReturnType<typeof setTimeout> | undefined;
  let kindNow = $state('');
  let empty = $state(true);
  /** Há texto escrito aqui que ainda não foi gravado no projeto. Só então se grava. */
  let dirty = false;
  /**
   * O estado do guião com que o editor está sincronizado (o último que o projeto confirmou). As minhas
   * gravações são a diferença entre isto e o que está no editor; o que vem de outras pessoas funde-se por cima.
   */
  let base: Unit[] = [];
  let baseSig = '';
  /** Gravações em curso ou em fila. Enquanto houver, não se aplica o que vem de fora (a resposta da gravação trata disso). */
  let pending = 0;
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
    peerBlocks: () => {
      const m = new Map<Id, { name: string; color: string }[]>();
      for (const [bid, who] of collab.peersAtBlock) m.set(bid, who.map((p) => ({ name: p.name, color: p.color })));
      return m;
    },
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
      if (readonly) return;
      dirty = true;
      refreshState();
      clearTimeout(timer);
      timer = setTimeout(flush, flushSoon ? 0 : SAVE_AFTER());
      maxTimer ??= setTimeout(flush, SAVE_MAX());
    },
  };

  function refreshState() {
    if (!editor) return;
    const sel = editor.state.selection.$from;
    kindNow = sel.parent.type.name === 'scriptBlock' ? sel.parent.attrs.kind : '';
    empty = editor.state.doc.childCount <= 2 && editor.state.doc.textContent.length === 0;
    const uid = currentSceneUid(editor);
    oncurrent?.(uid);
    collab.setPresence({ script: scriptId, unit: uid, block: editor.isFocused && sel.parent.type.name === 'scriptBlock' ? (sel.parent.attrs.bid ?? null) : null });
  }

  function current(): Unit[] {
    return docToUnits(editor!.getJSON() as never);
  }

  function save(units: Unit[]) {
    pending++;
    chain = chain.then(async () => {
      try {
        // Nunca enviar nada se não posso escrever, nem um documento com ids por preencher (editor ainda a arrancar).
        if (readonly || !units.every((u) => u.id && u.blocks.every((b) => b.id))) return;
        const cmds = diffUnits(scriptId, base, units);
        if (!cmds.length) return;
        const r = await project.transaction(cmds);
        if (!r.ok) {
          dirty = true; // fica por gravar: tenta-se de novo na próxima escrita
          return;
        }
        // O servidor já tem o que enviei (e talvez o que outras pessoas escreveram entretanto).
        applyTheirs(units);
      } finally {
        pending--;
      }
    });
    return chain;
  }

  /**
   * Junta o que está no projeto (`theirs`) ao que está no editor. `from` é o ponto comum: o que acabei de
   * enviar, ou o último estado sincronizado. O que escrevi mantém-se; o que os outros escreveram entra.
   */
  let retry: ReturnType<typeof setTimeout> | undefined;
  function applyTheirs(from: Unit[]) {
    const theirs = project.script(scriptId)?.script.units;
    if (!editor || !theirs) return;
    if (editor.view.composing) {
      // a meio de uma composição (acentos, IME): não mexer no texto agora
      clearTimeout(retry);
      retry = setTimeout(() => applyTheirs(from), 200);
      return;
    }
    const mine = current();
    // Editor ainda em branco (nunca escrevi nada): não há nada meu para proteger.
    const blank = !dirty && pending <= 1 && base.length === 0 && mine.length === 1 && !mine[0].title && !mine[0].blocks.length;
    const merged = blank ? theirs : reconcile(from, mine, theirs);
    if (sig(merged) !== sig(mine)) patchDoc(editor, merged, newId);
    base = theirs;
    baseSig = sig(theirs);
    dirty = sig(current()) !== baseSig;
    refreshState();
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
    base = units;
    baseSig = sig(units);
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
    editor.setEditable(!readonly, false); // `false`: mudar o modo não é uma edição do utilizador
    // a presença só conta quando o cursor está mesmo no editor
    editor.on('focus', () => refreshState());
    editor.on('blur', () => refreshState());
    editor.on('selectionUpdate', refreshState);
    editor.on('focus', refreshState);
    load();
    project.flushers.add(flush);
  });

  // O editor só recarrega por inteiro quando o histórico (undo/redo) muda o conteúdo por fora. Tudo o que vem de
  // outras pessoas funde-se por cima do que está escrito, sem tirar o cursor do sítio.
  let epoch = project.epoch;
  $effect(() => {
    const e = project.epoch;
    const incoming = units;
    untrack(() => {
      if (!editor) return;
      if (e !== epoch) {
        epoch = e;
        load();
        return;
      }
      if (pending > 0) return; // a resposta da gravação em curso trata disto
      if (sig(incoming) === baseSig) return;
      applyTheirs(base);
    });
  });

  $effect(() => {
    editor?.setEditable(!readonly, false);
  });

  // redesenha as marcas das outras pessoas quando elas se mexem
  $effect(() => {
    void collab.peersAtBlock;
    untrack(() => editor && refreshPresence(editor));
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
