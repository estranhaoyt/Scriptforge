<script lang="ts">
  import { translated } from '../lib/labels';
  import { t } from '../lib/i18n.svelte';
  import { tick } from 'svelte';
  import { project, newId } from '../lib/project.svelte';
  import { nav } from '../lib/nav.svelte';
  import { assetUrl, fileToBase64 } from '../lib/backend';
  import SlideRender from './SlideRender.svelte';
  import Tags from './Tags.svelte';
  import AppearsIn from './AppearsIn.svelte';
  import type { Id, Presentation, Slide, SlideItem, SlideLayout } from '../lib/types';

  const layoutLabel = translated({ title: 'Título', grid: 'Grelha (moodboard)', focus: 'Destaque' });
  const kindLabel: Record<string, string> = { character: 'Personagem', location: 'Local', note: 'Nota' };

  const current = $derived(nav.presentationId ? project.byId.get(nav.presentationId) : undefined);
  const pres = $derived(current && !current.deleted && current.entity.entity === 'presentation' ? (current.entity as Presentation) : null);
  $effect(() => {
    if (!pres && project.presentations.length) nav.presentationId = project.presentations[0].id;
  });

  let cur = $state(0);
  const slides = $derived(pres?.slides ?? []);
  const slide = $derived(slides[Math.min(cur, slides.length - 1)] ?? null);
  $effect(() => {
    if (cur > slides.length - 1) cur = Math.max(0, slides.length - 1);
  });

  // ---- guardar: cada alteração é um passo de histórico (set_slides com tudo) ----
  // As gravações correm em fila e cada uma parte do estado mais recente: dois cliques seguidos
  // (por exemplo, juntar duas fichas) não se atropelam.
  let chain: Promise<unknown> = Promise.resolve();
  const serial = <T,>(job: () => Promise<T>): Promise<T> => {
    const r = chain.then(job);
    chain = r.catch(() => undefined);
    return r;
  };
  const save = (next: Slide[]) => serial(() => project.dispatch({ cmd: 'set_slides', id: nav.presentationId!, slides: next }));
  const patch = (i: number, fn: (s: Slide) => Slide) =>
    serial(() => project.dispatch({ cmd: 'set_slides', id: nav.presentationId!, slides: slides.map((s, k) => (k === i ? fn(s) : s)) }));
  const newSlide = (n: number, layout: SlideLayout = 'grid'): Slide => ({ id: newId(), layout, title: `Slide ${n}`, items: [] });

  async function createPresentation() {
    const id = newId();
    const taken = new Set(project.presentations.map((p) => (p.entity as Presentation).name));
    let name = t('Nova apresentação');
    for (let i = 2; taken.has(name); i++) name = t('Nova apresentação {n}', { n: i });
    const r = await project.transaction([
      { cmd: 'create_presentation', id, name },
      { cmd: 'set_slides', id, slides: [{ ...newSlide(1, 'title'), title: name }] },
    ]);
    if (r.ok) {
      nav.presentationId = id;
      cur = 0;
    }
  }
  async function addSlide() {
    const s = newSlide(slides.length + 1);
    if ((await save([...slides, s])).ok) cur = slides.length;
  }
  async function removeSlide() {
    if (!slide || slides.length <= 1) return;
    const i = cur;
    if ((await save(slides.filter((_, k) => k !== i))).ok) cur = Math.max(0, i - 1);
  }
  async function moveSlide(delta: number) {
    const i = cur, j = i + delta;
    if (j < 0 || j >= slides.length) return;
    const next = [...slides];
    [next[i], next[j]] = [next[j], next[i]];
    if ((await save(next)).ok) cur = j;
  }
  const addItem = (item: SlideItem) => slide && patch(cur, (s) => ({ ...s, items: [...s.items, item] }));
  const removeItem = (k: number) => patch(cur, (s) => ({ ...s, items: s.items.filter((_, x) => x !== k) }));
  function moveItem(k: number, delta: number) {
    const j = k + delta;
    return patch(cur, (s) => {
      if (j < 0 || j >= s.items.length) return s;
      const items = [...s.items];
      [items[k], items[j]] = [items[j], items[k]];
      return { ...s, items };
    });
  }
  const editText = (k: number, text: string) => patch(cur, (s) => ({ ...s, items: s.items.map((it, x) => (x === k && it.type === 'text' ? { ...it, text } : it)) }));

  let title = $state('');
  const mTitle = $derived(slide?.title ?? '');
  $effect(() => {
    title = mTitle;
  });
  async function commitTitle() {
    if (slide && title !== slide.title) await patch(cur, (s) => ({ ...s, title }));
  }
  let name = $state('');
  const mName = $derived(pres?.name ?? '');
  $effect(() => {
    name = mName;
  });
  async function commitName() {
    if (!pres || !nav.presentationId) return;
    const v = name.trim();
    if (!v || v === pres.name) return void (name = pres.name);
    await project.dispatch({ cmd: 'rename', id: nav.presentationId, name: v });
  }
  async function trash() {
    if (!pres || !nav.presentationId) return;
    const label = pres.name;
    if ((await project.dispatch({ cmd: 'delete', id: nav.presentationId })).ok) {
      nav.presentationId = null;
      project.notify(t('“{label}” foi para o lixo.', { label }), true);
    }
  }

  // ---- o que se pode pôr num slide ----
  let source = $state<'project' | 'images' | 'text'>('project');
  let search = $state('');
  const plain = (s: string) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  const pool = $derived(
    [...project.characters, ...project.locations, ...project.notes]
      .map((e) => ({ id: e.id, name: project.nameOf(e.id) ?? '', kind: e.entity.entity }))
      .filter((e) => !search || plain(e.name).includes(plain(search))),
  );
  const images = $derived(project.entries.filter((e) => e.entity.entity === 'media' && !e.deleted).map((e) => ({ id: e.id, hash: (e.entity as { hash: string }).hash, name: (e.entity as { name: string }).name })));
  let newText = $state('');
  async function addText() {
    const t = newText.trim();
    if (!t) return;
    newText = '';
    await addItem({ type: 'text', text: t });
  }
  async function upload(files: FileList | null) {
    if (!files || !slide) return;
    const added: SlideItem[] = [];
    for (const f of Array.from(files)) {
      if (!f.type.startsWith('image/')) continue;
      const r = await project.send<{ media: Id }>({ op: 'import_asset', name: f.name, mime: f.type, data_b64: await fileToBase64(f) });
      if (r.ok && r.data) added.push({ type: 'image', media: r.data.media });
    }
    if (added.length) await patch(cur, (s) => ({ ...s, items: [...s.items, ...added] }));
  }
  const itemLabel = (it: SlideItem) => (it.type === 'text' ? `“${it.text.slice(0, 40)}”` : it.type === 'image' ? (project.media(it.media)?.name ?? t('imagem')) : (project.nameOf(it.target) ?? t('em falta')));

  // ---- modo apresentação ----
  let presenting = $state(false);
  let at = $state(0);
  async function present() {
    if (!slides.length) return;
    at = cur;
    presenting = true;
    await tick();
    document.querySelector<HTMLElement>('.present')?.focus();
    document.querySelector('.present')?.requestFullscreen?.().catch(() => {});
  }
  function stop() {
    presenting = false;
    if (document.fullscreenElement) void document.exitFullscreen().catch(() => {});
    cur = Math.min(at, slides.length - 1);
  }
  function presentKey(e: KeyboardEvent) {
    if (!presenting) return;
    if (['ArrowRight', 'ArrowDown', 'PageDown', ' ', 'Enter'].includes(e.key)) at = Math.min(at + 1, slides.length - 1);
    else if (['ArrowLeft', 'ArrowUp', 'PageUp', 'Backspace'].includes(e.key)) at = Math.max(at - 1, 0);
    else if (e.key === 'Escape') stop();
    else if (e.key === 'Home') at = 0;
    else if (e.key === 'End') at = slides.length - 1;
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
  function onFullscreenChange() {
    if (presenting && !document.fullscreenElement) presenting = false;
  }
</script>

<svelte:window onkeydowncapture={presentKey} />
<svelte:document onfullscreenchange={onFullscreenChange} />

<div class="two-col pres">
  <aside class="list-col">
    <div class="list-head">
      <strong>{t('Apresentações')}</strong>
      <button class="btn primary" onclick={createPresentation}>{t('Nova')}</button>
    </div>
    <ul class="entity-list">
      {#each project.presentations as p (p.id)}
        <li>
          <button class="entity" class:active={p.id === nav.presentationId} onclick={() => { nav.presentationId = p.id; cur = 0; }}>
            <span class="avatar square">▤</span>
            <span class="t">{(p.entity as Presentation).name}</span>
          </button>
        </li>
      {:else}
        <li class="muted pad">{t('Ainda não há apresentações. Monta moodboards e pitches com as personagens, locais e imagens do projeto.')}</li>
      {/each}
    </ul>
  </aside>

  <section class="pres-main">
    {#if pres && nav.presentationId}
      <header class="mm-bar">
        <input class="name-input small" bind:value={name} onblur={commitName} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} aria-label={t('Nome da apresentação')} />
        <div class="row">
          <button class="btn primary" onclick={present} disabled={!slides.length}>{t('▶ Apresentar')}</button>
          <button class="btn danger-ghost" onclick={trash}>{t('Mover para o lixo')}</button>
        </div>
      </header>
      <div class="pres-body">
        <div class="slide-strip" role="listbox" aria-label={t('Slides')}>
          {#each slides as s, i (s.id)}
            <button type="button" role="option" aria-selected={i === cur} class="thumb-slide" class:on={i === cur} onclick={() => (cur = i)}>
              <span class="idx">{i + 1}</span>
              <span class="mini"><SlideRender slide={s} /></span>
            </button>
          {/each}
          <button class="btn" onclick={addSlide}>{t('+ Slide')}</button>
        </div>

        {#if slide}
          <div class="pres-stage">
            <div class="slide-frame"><SlideRender {slide} /></div>
            <div class="slide-props">
              <input bind:value={title} placeholder={t('Título do slide')} aria-label={t('Título do slide')} onblur={commitTitle} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
              <select aria-label={t('Disposição')} value={slide.layout} onchange={(e) => { const layout = e.currentTarget.value as SlideLayout; void patch(cur, (s) => ({ ...s, layout })); }}>
                {#each Object.entries(layoutLabel) as [v, l]}<option value={v}>{l}</option>{/each}
              </select>
              <button class="btn small" disabled={cur === 0} onclick={() => moveSlide(-1)} aria-label={t('Slide para trás')}>←</button>
              <button class="btn small" disabled={cur === slides.length - 1} onclick={() => moveSlide(1)} aria-label={t('Slide para a frente')}>→</button>
              <button class="btn small danger-ghost" disabled={slides.length <= 1} onclick={removeSlide}>{t('Apagar slide')}</button>
            </div>
            <ul class="item-list" aria-label={t('Itens do slide')}>
              {#each slide.items as it, k (k)}
                <li>
                  {#if it.type === 'text'}
                    <input class="item-text" value={it.text} aria-label={t('Texto')} onblur={(e) => e.currentTarget.value !== it.text && editText(k, e.currentTarget.value)} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
                  {:else}
                    <span class="item-name"><span class="kind-tag">{it.type === 'image' ? t('Imagem') : (kindLabel[project.kindOf(it.target) ?? ''] ?? t('Em falta'))}</span> {itemLabel(it)}</span>
                  {/if}
                  <span class="move on">
                    <button type="button" aria-label={t('Item para trás')} disabled={k === 0} onclick={() => moveItem(k, -1)}>↑</button>
                    <button type="button" aria-label={t('Item para a frente')} disabled={k === slide.items.length - 1} onclick={() => moveItem(k, 1)}>↓</button>
                    <button type="button" aria-label={t('Tirar do slide')} onclick={() => removeItem(k)}>{t('×')}</button>
                  </span>
                </li>
              {:else}
                <li class="muted">{t('Slide sem itens. Escolhe à direita o que queres mostrar.')}</li>
              {/each}
            </ul>
            <Tags id={nav.presentationId} />
            <AppearsIn id={nav.presentationId} />
          </div>

          <aside class="adder">
            <div class="seg" role="group" aria-label={t('Origem')}>
              <button class:on={source === 'project'} onclick={() => (source = 'project')}>{t('Do projeto')}</button>
              <button class:on={source === 'images'} onclick={() => (source = 'images')}>{t('Imagens')}</button>
              <button class:on={source === 'text'} onclick={() => (source = 'text')}>{t('Texto')}</button>
            </div>
            {#if source === 'project'}
              <input type="search" placeholder={t('Procurar personagens, locais, notas')} bind:value={search} />
              <ul class="adder-list">
                {#each pool as e (e.id)}
                  <li><button class="pal-item {e.kind}" onclick={() => addItem({ type: 'entity', target: e.id })}><span class="dot"></span><span class="t">{e.name}</span><span class="muted small-note">{kindLabel[e.kind]}</span></button></li>
                {:else}
                  <li class="muted pad">{t('Nada para mostrar.')}</li>
                {/each}
              </ul>
            {:else if source === 'images'}
              <label class="btn">
                {t('+ Carregar imagens')}
                <input type="file" accept="image/*" multiple hidden onchange={(e) => { void upload(e.currentTarget.files); e.currentTarget.value = ''; }} />
              </label>
              <div class="adder-images">
                {#each images as m (m.id)}
                  <button type="button" class="img-btn" title={m.name} onclick={() => addItem({ type: 'image', media: m.id })}><img src={assetUrl(m.hash)} alt={m.name} loading="lazy" /></button>
                {:else}
                  <p class="muted">{t('Ainda não há imagens. Carrega ou adiciona-as às galerias das fichas: aparecem aqui sozinhas.')}</p>
                {/each}
              </div>
            {:else}
              <textarea rows="4" placeholder={t('Texto para o slide')} bind:value={newText}></textarea>
              <button class="btn" disabled={!newText.trim()} onclick={addText}>{t('Adicionar texto')}</button>
            {/if}
          </aside>
        {/if}
      </div>
    {:else}
      <div class="empty-state">
        <h2>{t('Apresentações')}</h2>
        <p class="muted">{t('Monta pitches, moodboards e fichas de personagem com o que já existe no projeto. Nada é copiado: se mudares uma ficha, o slide muda.')}</p>
        <button class="btn primary" onclick={createPresentation}>{t('Nova apresentação')}</button>
      </div>
    {/if}
  </section>
</div>

{#if presenting && slides[at]}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_click_events_have_key_events -->
  <div class="present" tabindex="0" role="dialog" aria-label={t('Apresentação')} onclick={(e) => { const r = e.currentTarget.getBoundingClientRect(); if (e.clientX - r.left < r.width / 3) at = Math.max(at - 1, 0); else at = Math.min(at + 1, slides.length - 1); }}>
    <div class="present-frame"><SlideRender slide={slides[at]} /></div>
    <div class="present-hud"><span>{at + 1} / {slides.length}</span><button type="button" onclick={(e) => { e.stopPropagation(); stop(); }}>{t('Sair (Esc)')}</button></div>
  </div>
{/if}
