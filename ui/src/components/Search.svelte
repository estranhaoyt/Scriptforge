<script lang="ts">
  import { translated } from '../lib/labels';
  import { t } from '../lib/i18n.svelte';
  import { tCore as tr } from '../lib/i18n-core';
  import { tick } from 'svelte';
  import { project } from '../lib/project.svelte';
  import { nav } from '../lib/nav.svelte';
  import type { Block, Character, Entry, Location, Note, Presentation, Script } from '../lib/types';

  /** Pesquisa global (Ctrl+K): personagens, locais, notas, guiões, cenas, texto dos guiões, mapas, apresentações e etiquetas. */
  const plain = (s: string) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  const kindLabel = translated({
    character: 'Personagem',
    location: 'Local',
    note: 'Nota',
    script: 'Guião',
    scene: 'Cena',
    text: 'Texto',
    mind_map: 'Mapa mental',
    presentation: 'Apresentação',
  });

  interface Hit {
    key: string;
    kind: string;
    title: string;
    sub: string;
    tags: string[];
    score: number;
    open: () => void;
  }

  let query = $state('');
  let active = $state(0);
  let input = $state<HTMLInputElement>();

  const blockText = (b: Block) => b.content.map((i) => (i.type === 'text' ? i.text : (project.nameOf(i.target) ?? ''))).join('');

  // Índice em memória: refaz-se quando o projeto muda, não a cada tecla.
  const index = $derived.by(() => {
    const out: { key: string; kind: string; title: string; sub: string; tags: string[]; hay: string; open: () => void }[] = [];
    const add = (e: Entry, kind: string, title: string, extra = '', sub = '') =>
      out.push({ key: e.id, kind, title, sub, tags: e.tags ?? [], hay: plain(`${title} ${extra} ${(e.tags ?? []).join(' ')}`), open: () => nav.openEntity(e.id, kind) });
    for (const e of project.entries) {
      if (e.deleted) continue;
      const en = e.entity;
      if (en.entity === 'character') add(e, 'character', (en as Character).name, `${(en as Character).description} ${(en as Character).arc}`);
      else if (en.entity === 'location') add(e, 'location', (en as Location).name, (en as Location).description);
      else if (en.entity === 'note') add(e, 'note', (en as Note).title, (en as Note).body);
      else if (en.entity === 'mind_map') add(e, 'mind_map', en.name);
      else if (en.entity === 'presentation') add(e, 'presentation', (en as Presentation).name);
      else if (en.entity === 'script') {
        const sc = en as Script;
        add(e, 'script', sc.name);
        for (const u of sc.units) {
          out.push({ key: `${e.id}:${u.id}`, kind: 'scene', title: u.title || t('Sem título'), sub: sc.name, tags: [], hay: plain(u.title), open: () => nav.openScene(e.id, u.id) });
          for (const b of u.blocks) {
            const t = blockText(b);
            if (t.trim().length > 2) out.push({ key: `${e.id}:${u.id}:${b.id}`, kind: 'text', title: t.length > 90 ? t.slice(0, 89) + '…' : t, sub: `${sc.name} › ${u.title || tr('Sem título')}`, tags: [], hay: plain(t), open: () => nav.openScene(e.id, u.id) });
          }
        }
      }
    }
    return out;
  });

  const hits = $derived.by((): Hit[] => {
    const terms = plain(query).split(/\s+/).filter(Boolean);
    if (!terms.length) return [];
    const res: Hit[] = [];
    for (const it of index) {
      if (!terms.every((t) => it.hay.includes(t))) continue;
      const title = plain(it.title);
      // Nome exato ou a começar pela pesquisa sobe; texto corrido desce.
      let score = it.kind === 'text' ? 1 : 3;
      if (terms.every((t) => title.includes(t))) score += 2;
      if (title.startsWith(terms[0])) score += 2;
      if (title === terms.join(' ')) score += 4;
      res.push({ key: it.key, kind: it.kind, title: it.title, sub: it.sub, tags: it.tags, score, open: it.open });
    }
    return res.sort((a, b) => b.score - a.score || a.title.localeCompare(b.title, 'pt')).slice(0, 40);
  });

  $effect(() => {
    void query;
    active = 0;
  });
  $effect(() => {
    if (nav.searching) tick().then(() => input?.focus());
    else query = '';
  });

  function close() {
    nav.searching = false;
  }
  function choose(h: Hit | undefined) {
    if (!h) return;
    close();
    h.open();
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      active = Math.min(active + 1, hits.length - 1);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      active = Math.max(active - 1, 0);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      choose(hits[active]);
    } else if (e.key === 'Escape') {
      close();
    }
    queueMicrotask(() => document.querySelector('.search-hit.active')?.scrollIntoView({ block: 'nearest' }));
  }
</script>

{#if nav.searching}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="search-backdrop" onclick={close}>
    <div class="search-box" role="dialog" aria-label={t('Pesquisa')} onclick={(e) => e.stopPropagation()}>
      <input
        bind:this={input}
        bind:value={query}
        onkeydown={key}
        placeholder={t('Pesquisar personagens, locais, notas, cenas, texto, etiquetas…')}
        aria-label={t('Pesquisar')}
        role="combobox"
        aria-expanded={hits.length > 0}
        aria-controls="search-results"
      />
      <ul id="search-results" role="listbox">
        {#each hits as h, i (h.key)}
          <li role="option" aria-selected={i === active}>
            <button type="button" class="search-hit" class:active={i === active} onmousemove={() => (active = i)} onclick={() => choose(h)}>
              <span class="kind-tag">{kindLabel[h.kind] ?? h.kind}</span>
              <span class="hit-title">{h.title}</span>
              {#if h.sub}<span class="muted hit-sub">{h.sub}</span>{/if}
              {#each h.tags.slice(0, 3) as t}<span class="tag mini">{t}</span>{/each}
            </button>
          </li>
        {/each}
        {#if query.trim() && !hits.length}<li class="muted pad">{t('Nada encontrado para “{q}”.', { q: query.trim() })}</li>{/if}
        {#if !query.trim()}<li class="muted pad">{t('Escreve para pesquisar em todo o projeto. ↑ ↓ para escolher, Enter para abrir, Esc para fechar.')}</li>{/if}
      </ul>
    </div>
  </div>
{/if}
