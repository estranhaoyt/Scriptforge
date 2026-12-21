<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import type { Editor } from '@tiptap/core';
  import { blocksToDoc, createEditor, docToBlocks, type EditorHost } from '../lib/editor';
  import { project, newId } from '../lib/project.svelte';
  import { nav } from '../lib/nav.svelte';
  import { blockLabel } from '../lib/labels';
  import type { Block } from '../lib/types';

  let {
    blocks,
    kinds,
    onsave,
  }: { blocks: Block[]; kinds: string[]; onsave: (blocks: Block[]) => Promise<void> } = $props();

  let el: HTMLDivElement;
  let editor: Editor | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let kindNow = $state('');
  let empty = $state(true);

  const sig = (b: Block[]) => JSON.stringify(b);
  const plain = (s: string) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();

  const host: EditorHost = {
    kinds: () => kinds,
    nameOf: project.nameOf,
    isMissing: project.isMissing,
    subscribe: (fn) => project.subscribe(fn),
    openMention: (id) => (nav.peekId = id),
    candidates: (q) =>
      project.characters
        .map((c) => ({ id: c.id, name: project.nameOf(c.id) ?? '' }))
        .filter((c) => !q || plain(c.name).includes(plain(q))),
    createCharacter: async (name) => {
      const id = newId();
      const r = await project.dispatch({ cmd: 'create_character', id, name });
      if (r.ok) project.notify(`Personagem “${name}” criada`, true);
      return r.ok ? id : null;
    },
    newId,
    onChange: () => {
      refreshState();
      clearTimeout(timer);
      timer = setTimeout(flush, 500);
    },
  };

  function refreshState() {
    if (!editor) return;
    const sel = editor.state.selection.$from;
    kindNow = sel.parent.type.name === 'scriptBlock' ? sel.parent.attrs.kind : '';
    empty = editor.state.doc.childCount === 1 && editor.state.doc.firstChild!.content.size === 0;
  }

  function current(): Block[] {
    return docToBlocks(editor!.getJSON() as never);
  }

  async function flush() {
    clearTimeout(timer);
    timer = undefined;
    if (!editor) return;
    const now = current();
    if (sig(now) !== sig(blocks)) await onsave(now);
  }

  function build() {
    editor?.destroy();
    editor = createEditor(el, host);
    editor.commands.setContent(blocksToDoc(blocks, kinds, newId) as never, false);
    editor.on('selectionUpdate', refreshState);
    editor.on('focus', refreshState);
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

  onMount(() => {
    build();
    project.flushers.add(flush);
  });

  // Mudanças vindas de fora (undo global, outra aba) recarregam o editor — nunca a meio de uma escrita.
  $effect(() => {
    const incoming = sig(blocks);
    if (!editor || timer !== undefined) return;
    if (sig(current()) !== incoming) build();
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
        onclick={() => setKind(k)}>{blockLabel[k] ?? k}</button
      >
    {/each}
    <span class="hint"><kbd>Tab</kbd> muda o tipo · <kbd>@</kbd> menciona uma personagem</span>
  </div>
  <div class="page">
    {#if empty}
      <div class="placeholder">Começa a escrever. Usa <kbd>@</kbd> para ligar uma personagem.</div>
    {/if}
    <div bind:this={el} class="editor-host"></div>
  </div>
</div>
