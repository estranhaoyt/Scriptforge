<script lang="ts">
  import { translated } from '../lib/labels';
  import { t } from '../lib/i18n.svelte';
  import { tick, untrack } from 'svelte';
  import { project, newId } from '../lib/project.svelte';
  import { nav } from '../lib/nav.svelte';
  import { assetUrl } from '../lib/backend';
  import type { Character, Id, Location, MindEdge, MindGroup, MindMap, MindNode } from '../lib/types';

  const W = 176;
  const H = 64;
  const kindLabel = translated({ character: 'Personagem', location: 'Local', note: 'Nota', script: 'Guião', mind_map: 'Mapa' });

  // ---- mapa atual ----
  const current = $derived(nav.mapId ? project.byId.get(nav.mapId) : undefined);
  const map = $derived(current && !current.deleted && current.entity.entity === 'mind_map' ? (current.entity as MindMap) : null);
  const mapId = $derived(map ? nav.mapId : null);

  $effect(() => {
    if (!map && project.maps.length) nav.mapId = project.maps[0].id;
  });

  // ---- vista (pan/zoom) ----
  let box = $state<HTMLDivElement>();
  let svg = $state<SVGSVGElement>();
  let view = $state({ tx: 40, ty: 40, k: 1 });
  let size = $state({ w: 800, h: 600 });

  function fit() {
    const ns = map?.nodes ?? [];
    if (!ns.length) {
      view = { tx: 40, ty: 40, k: 1 };
      return;
    }
    const x0 = Math.min(...ns.map((n) => n.x)), y0 = Math.min(...ns.map((n) => n.y));
    const x1 = Math.max(...ns.map((n) => n.x + W)), y1 = Math.max(...ns.map((n) => n.y + H));
    const k = Math.min(1.2, Math.max(0.3, Math.min((size.w - 80) / (x1 - x0), (size.h - 80) / (y1 - y0))));
    view = { k, tx: (size.w - (x1 - x0) * k) / 2 - x0 * k, ty: (size.h - (y1 - y0) * k) / 2 - y0 * k };
  }
  // Ao trocar de mapa, enquadra o conteúdo e limpa a seleção.
  let shownMap: Id | null = null;
  $effect(() => {
    const id = mapId;
    if (id === shownMap) return;
    shownMap = id;
    untrack(() => {
      sel = null;
      fit();
    });
  });

  function toWorld(cx: number, cy: number) {
    const r = svg!.getBoundingClientRect();
    return { x: (cx - r.left - view.tx) / view.k, y: (cy - r.top - view.ty) / view.k };
  }
  function centerWorld() {
    return { x: (size.w / 2 - view.tx) / view.k, y: (size.h / 2 - view.ty) / view.k };
  }
  function onwheel(e: WheelEvent) {
    e.preventDefault();
    const r = svg!.getBoundingClientRect();
    const px = e.clientX - r.left, py = e.clientY - r.top;
    const k = Math.min(2.5, Math.max(0.25, view.k * Math.exp(-e.deltaY * 0.0015)));
    view = { k, tx: px - ((px - view.tx) / view.k) * k, ty: py - ((py - view.ty) / view.k) * k };
  }

  // ---- seleção ----
  let sel = $state<{ type: 'node' | 'edge' | 'group'; id: Id } | null>(null);
  const selNode = $derived(sel?.type === 'node' ? (map?.nodes.find((n) => n.id === sel!.id) ?? null) : null);
  const selGroup = $derived(sel?.type === 'group' ? (map?.groups.find((g) => g.id === sel!.id) ?? null) : null);
  const selEdge = $derived(sel?.type === 'edge' ? (map?.edges.find((e) => e.id === sel!.id) ?? null) : null);

  // Chegar de outro separador ("Aparece em") destaca e centra o nó.
  $effect(() => {
    const target = nav.nodeId;
    if (!target || !map) return;
    const n = map.nodes.find((x) => x.id === target);
    if (n) {
      untrack(() => {
        sel = { type: 'node', id: n.id };
        view = { ...view, tx: size.w / 2 - (n.x + W / 2) * view.k, ty: size.h / 2 - (n.y + H / 2) * view.k };
      });
    }
    nav.nodeId = null;
  });

  // ---- nós: o que mostram ----
  interface Shown {
    node: MindNode;
    x: number;
    y: number;
    kind: string; // character | location | note | free | missing
    title: string;
    sub: string;
    hash: string | null;
    entity: Id | null;
  }
  let drag = $state<{ id: Id; x: number; y: number } | null>(null);
  /** Moldura a ser arrastada: os nós de dentro acompanham-na enquanto se arrasta. */
  let gdrag = $state<{ id: Id; x: number; y: number; dx: number; dy: number; members: Set<Id> } | null>(null);
  let gresize = $state<{ id: Id; w: number; h: number } | null>(null);

  function describe(n: MindNode): Shown {
    const along = gdrag?.members.has(n.id) ? gdrag : null;
    const x = drag?.id === n.id ? drag.x : n.x + (along?.dx ?? 0);
    const y = drag?.id === n.id ? drag.y : n.y + (along?.dy ?? 0);
    if (n.target.type === 'free') return { node: n, x, y, kind: 'free', title: n.target.text, sub: 'Ideia', hash: null, entity: null };
    const id = n.target.entity;
    const e = project.byId.get(id);
    const missing = !e || e.deleted;
    const k = e?.entity.entity ?? 'missing';
    let hash: string | null = null;
    if (e && !missing && (k === 'character' || k === 'location')) {
      const g = (e.entity as Character | Location).gallery[0];
      hash = g ? (project.media(g.media)?.hash ?? null) : null;
    }
    return {
      node: n,
      x,
      y,
      kind: missing ? 'missing' : k,
      title: project.nameOf(id) ?? t('em falta'),
      sub: missing ? t('em falta') : (kindLabel[k] ?? k),
      hash,
      entity: id,
    };
  }
  const shown = $derived((map?.nodes ?? []).map(describe));
  const byNode = $derived(new Map(shown.map((s) => [s.node.id, s])));

  const clip = (s: string, n: number) => (s.length > n ? s.slice(0, n - 1) + '…' : s);

  interface Line {
    edge: MindEdge;
    x1: number;
    y1: number;
    x2: number;
    y2: number;
  }
  function edgeLine(e: MindEdge): Line | null {
    const a = byNode.get(e.from), b = byNode.get(e.to);
    if (!a || !b) return null;
    const ax = a.x + W / 2, ay = a.y + H / 2, bx = b.x + W / 2, by = b.y + H / 2;
    const dx = bx - ax, dy = by - ay;
    if (!dx && !dy) return null;
    const t = Math.min(dx ? W / 2 / Math.abs(dx) : Infinity, dy ? H / 2 / Math.abs(dy) : Infinity);
    return { edge: e, x1: ax + dx * t, y1: ay + dy * t, x2: bx - dx * t, y2: by - dy * t };
  }
  const lines = $derived((map?.edges ?? []).map(edgeLine).filter((l): l is Line => l !== null));

  const groups = $derived(
    (map?.groups ?? []).map((g) => ({
      g,
      x: gdrag?.id === g.id ? gdrag.x : g.x,
      y: gdrag?.id === g.id ? gdrag.y : g.y,
      w: gresize?.id === g.id ? gresize.w : g.w,
      h: gresize?.id === g.id ? gresize.h : g.h,
    })),
  );
  const MIN_GW = 120;
  const MIN_GH = 80;

  // ---- gestos ----
  // Vários dedos: a pinça faz zoom e desloca; qualquer outro gesto em curso é cancelado.
  const pointers = new Map<number, { x: number; y: number }>();
  let pinch: { dist: number; mx: number; my: number; view: { tx: number; ty: number; k: number } } | null = null;
  let tap: { t: number; x: number; y: number } | null = null;
  const coarse = typeof matchMedia === 'function' && matchMedia('(pointer: coarse)').matches;

  let lastPointer = 'mouse';
  function trackDown(e: PointerEvent) {
    lastPointer = e.pointerType;
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (pointers.size === 2) {
      pan = moving = link = null;
      drag = gdrag = gresize = null;
      const [a, b] = [...pointers.values()];
      const r = svg!.getBoundingClientRect();
      pinch = { dist: Math.hypot(a.x - b.x, a.y - b.y) || 1, mx: (a.x + b.x) / 2 - r.left, my: (a.y + b.y) / 2 - r.top, view: { ...view } };
    }
  }
  function trackMove(e: PointerEvent) {
    if (!pointers.has(e.pointerId)) return;
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (!pinch || pointers.size < 2) return;
    const [a, b] = [...pointers.values()];
    const r = svg!.getBoundingClientRect();
    const mx = (a.x + b.x) / 2 - r.left, my = (a.y + b.y) / 2 - r.top;
    const k = Math.min(2.5, Math.max(0.25, pinch.view.k * (Math.hypot(a.x - b.x, a.y - b.y) / pinch.dist)));
    view = { k, tx: mx - ((pinch.mx - pinch.view.tx) / pinch.view.k) * k, ty: my - ((pinch.my - pinch.view.ty) / pinch.view.k) * k };
  }
  function trackUp(e: PointerEvent) {
    pointers.delete(e.pointerId);
    if (pointers.size < 2) pinch = null;
  }
  /** Duplo toque (ou duplo clique): o `dblclick` não é fiável em ecrãs de toque. */
  function isDoubleTap(e: PointerEvent): boolean {
    const now = e.timeStamp;
    const hit = tap !== null && now - tap.t < 380 && Math.hypot(e.clientX - tap.x, e.clientY - tap.y) < 28;
    tap = hit ? null : { t: now, x: e.clientX, y: e.clientY };
    return hit;
  }

  let pan: { sx: number; sy: number; tx: number; ty: number } | null = null;
  let moving: { id: Id; ox: number; oy: number; sx: number; sy: number; moved: boolean } | null = null;
  let link = $state<{ from: Id; x: number; y: number } | null>(null);

  function nodeAt(x: number, y: number, except?: Id): Id | null {
    for (const s of [...shown].reverse()) {
      if (s.node.id !== except && x >= s.x && x <= s.x + W && y >= s.y && y <= s.y + H) return s.node.id;
    }
    return null;
  }

  function bgDown(e: PointerEvent) {
    if (e.button !== 0 || pinch) return;
    svg!.focus();
    sel = null;
    if (e.pointerType === 'touch' && isDoubleTap(e)) {
      const w = toWorld(e.clientX, e.clientY);
      void addFree(w.x, w.y, 'Nova ideia', true);
      return;
    }
    pan = { sx: e.clientX, sy: e.clientY, tx: view.tx, ty: view.ty };
    svg!.setPointerCapture(e.pointerId);
  }
  function nodeDown(e: PointerEvent, s: Shown) {
    if (e.button !== 0 || pinch) return;
    e.stopPropagation();
    svg!.focus();
    sel = { type: 'node', id: s.node.id };
    if (e.pointerType === 'touch' && isDoubleTap(e)) {
      nodeOpen(s);
      return;
    }
    const w = toWorld(e.clientX, e.clientY);
    moving = { id: s.node.id, ox: w.x - s.x, oy: w.y - s.y, sx: e.clientX, sy: e.clientY, moved: false };
    svg!.setPointerCapture(e.pointerId);
  }
  function handleDown(e: PointerEvent, s: Shown) {
    if (e.button !== 0 || pinch) return;
    e.stopPropagation();
    const w = toWorld(e.clientX, e.clientY);
    link = { from: s.node.id, x: w.x, y: w.y };
    svg!.setPointerCapture(e.pointerId);
  }
  function groupDown(e: PointerEvent, g: MindGroup) {
    if (e.button !== 0 || pinch) return;
    e.stopPropagation();
    svg!.focus();
    sel = { type: 'group', id: g.id };
    const w = toWorld(e.clientX, e.clientY);
    const members = new Set(
      (map?.nodes ?? [])
        .filter((n) => n.x + W / 2 >= g.x && n.x + W / 2 <= g.x + g.w && n.y + H / 2 >= g.y && n.y + H / 2 <= g.y + g.h)
        .map((n) => n.id),
    );
    gmoving = { id: g.id, ox: w.x - g.x, oy: w.y - g.y, sx: e.clientX, sy: e.clientY, moved: false, members, gx: g.x, gy: g.y };
    svg!.setPointerCapture(e.pointerId);
  }
  function resizeDown(e: PointerEvent, g: MindGroup) {
    if (e.button !== 0 || pinch) return;
    e.stopPropagation();
    sel = { type: 'group', id: g.id };
    gsizing = { id: g.id, sx: e.clientX, sy: e.clientY, w: g.w, h: g.h };
    svg!.setPointerCapture(e.pointerId);
  }
  let gmoving: { id: Id; ox: number; oy: number; sx: number; sy: number; moved: boolean; members: Set<Id>; gx: number; gy: number } | null = null;
  let gsizing: { id: Id; sx: number; sy: number; w: number; h: number } | null = null;

  function move(e: PointerEvent) {
    trackMove(e);
    if (pinch) return;
    if (gsizing) {
      gresize = {
        id: gsizing.id,
        w: Math.round(Math.max(MIN_GW, gsizing.w + (e.clientX - gsizing.sx) / view.k)),
        h: Math.round(Math.max(MIN_GH, gsizing.h + (e.clientY - gsizing.sy) / view.k)),
      };
    } else if (gmoving) {
      if (!gmoving.moved && Math.hypot(e.clientX - gmoving.sx, e.clientY - gmoving.sy) < 4) return;
      gmoving.moved = true;
      const w = toWorld(e.clientX, e.clientY);
      const x = Math.round(w.x - gmoving.ox), y = Math.round(w.y - gmoving.oy);
      gdrag = { id: gmoving.id, x, y, dx: x - gmoving.gx, dy: y - gmoving.gy, members: gmoving.members };
    } else if (link) {
      const w = toWorld(e.clientX, e.clientY);
      link = { ...link, x: w.x, y: w.y };
    } else if (moving) {
      if (!moving.moved && Math.hypot(e.clientX - moving.sx, e.clientY - moving.sy) < 4) return;
      moving.moved = true;
      const w = toWorld(e.clientX, e.clientY);
      drag = { id: moving.id, x: Math.round(w.x - moving.ox), y: Math.round(w.y - moving.oy) };
    } else if (pan) {
      view = { ...view, tx: pan.tx + e.clientX - pan.sx, ty: pan.ty + e.clientY - pan.sy };
    }
  }
  async function up(e: PointerEvent) {
    trackUp(e);
    if (svg?.hasPointerCapture(e.pointerId)) svg.releasePointerCapture(e.pointerId);
    const m = mapId;
    if (e.type === 'pointercancel') {
      pan = moving = link = gmoving = gsizing = null;
      drag = gdrag = gresize = null;
      return;
    }
    if (gsizing && m) {
      const r = gresize;
      const id = gsizing.id;
      gsizing = null;
      if (r) await project.dispatch({ cmd: 'resize_mind_group', map: m, group: id, w: r.w, h: r.h });
      gresize = null;
    } else if (gmoving && m) {
      const d = gdrag;
      const was = gmoving;
      gmoving = null;
      if (was.moved && d) await project.dispatch({ cmd: 'move_mind_group', map: m, group: was.id, x: d.x, y: d.y });
      gdrag = null;
    } else if (link && m) {
      const w = toWorld(e.clientX, e.clientY);
      const to = nodeAt(w.x, w.y, link.from);
      const from = link.from;
      link = null;
      if (to && !(map?.edges ?? []).some((x) => (x.from === from && x.to === to) || (x.from === to && x.to === from))) {
        const edge = newId();
        const r = await project.dispatch({ cmd: 'add_mind_edge', map: m, edge, from, to, label: null });
        if (r.ok) sel = { type: 'edge', id: edge };
      }
    } else if (moving && m) {
      const d = drag;
      const was = moving;
      moving = null;
      if (was.moved && d) await project.dispatch({ cmd: 'move_mind_node', map: m, node: was.id, x: d.x, y: d.y });
      drag = null;
    }
    pan = null;
    moving = null;
  }

  /** Primeiro lugar livre à volta de um ponto, em anéis, para os nós novos nunca ficarem em cima de outros. */
  const reserved: { x: number; y: number }[] = []; // nós a caminho: cliques rápidos não os sobrepõem
  function freeSpot(cx: number, cy: number) {
    const taken = (x: number, y: number) =>
      [...(map?.nodes ?? []), ...reserved].some((n) => Math.abs(n.x - x) < W + 12 && Math.abs(n.y - y) < H + 12);
    for (let r = 0; r < 12; r++) {
      for (let dy = -r; dy <= r; dy++) {
        for (let dx = -r; dx <= r; dx++) {
          if (Math.max(Math.abs(dx), Math.abs(dy)) !== r) continue;
          const x = Math.round(cx - W / 2 + dx * (W + 28));
          const y = Math.round(cy - H / 2 + dy * (H + 28));
          if (!taken(x, y)) return { x, y };
        }
      }
    }
    return { x: Math.round(cx - W / 2), y: Math.round(cy - H / 2) };
  }

  async function addFree(x: number, y: number, text = 'Nova ideia', exact = false) {
    if (!mapId) return;
    const at = exact ? { x: Math.round(x - W / 2), y: Math.round(y - H / 2) } : freeSpot(x, y);
    reserved.push(at);
    const node = newId();
    const r = await project.dispatch({ cmd: 'add_mind_node', map: mapId, node, target: { type: 'free', text }, x: at.x, y: at.y });
    reserved.splice(reserved.indexOf(at), 1);
    if (r.ok) {
      sel = { type: 'node', id: node };
      await tick();
      textInput?.select();
    }
  }
  function bgDouble(e: MouseEvent) {
    if (lastPointer === 'touch') return; // o duplo toque já foi tratado no pointerdown
    const w = toWorld(e.clientX, e.clientY);
    void addFree(w.x, w.y, 'Nova ideia', true);
  }
  function nodeOpen(s: Shown) {
    if (s.entity && s.kind !== 'missing') nav.openEntity(s.entity, s.kind);
    else if (s.kind === 'free') textInput?.select();
  }
  function nodeDouble(e: MouseEvent, s: Shown) {
    e.stopPropagation();
    if (lastPointer === 'touch') return;
    nodeOpen(s);
  }

  async function addGroup() {
    if (!mapId) return;
    const c = centerWorld();
    const group = newId();
    const r = await project.dispatch({ cmd: 'add_mind_group', map: mapId, group, name: 'Grupo', x: Math.round(c.x - 190), y: Math.round(c.y - 120), w: 380, h: 240 });
    if (r.ok) {
      sel = { type: 'group', id: group };
      await tick();
      groupInput?.select();
    }
  }

  async function addEntity(id: Id) {
    if (!mapId || !map) return;
    const existing = map.nodes.find((n) => n.target.type === 'ref' && n.target.entity === id);
    if (existing) {
      sel = { type: 'node', id: existing.id };
      view = { ...view, tx: size.w / 2 - (existing.x + W / 2) * view.k, ty: size.h / 2 - (existing.y + H / 2) * view.k };
      return;
    }
    const c = centerWorld();
    const at = freeSpot(c.x, c.y);
    reserved.push(at);
    const node = newId();
    const r = await project.dispatch({
      cmd: 'add_mind_node',
      map: mapId,
      node,
      target: { type: 'ref', entity: id },
      x: at.x,
      y: at.y,
    });
    reserved.splice(reserved.indexOf(at), 1);
    if (r.ok) sel = { type: 'node', id: node };
  }

  async function removeSelected() {
    if (!mapId || !sel) return;
    const s = sel;
    sel = null;
    await project.dispatch(
      s.type === 'node'
        ? { cmd: 'remove_mind_node', map: mapId, node: s.id }
        : s.type === 'group'
          ? { cmd: 'remove_mind_group', map: mapId, group: s.id }
          : { cmd: 'remove_mind_edge', map: mapId, edge: s.id },
    );
  }
  function key(e: KeyboardEvent) {
    if ((e.key === 'Delete' || e.key === 'Backspace') && sel && !(e.target as HTMLElement).closest('input, textarea')) {
      e.preventDefault();
      void removeSelected();
    }
    if (e.key === 'Escape') {
      link = null;
      sel = null;
    }
  }

  // ---- inspetor ----
  let textInput = $state<HTMLTextAreaElement>();
  let nodeText = $state('');
  let edgeLabel = $state('');
  let groupInput = $state<HTMLInputElement>();
  let groupName = $state('');
  const mGroup = $derived(selGroup?.name ?? '');
  $effect(() => {
    groupName = mGroup;
  });
  async function commitGroupName() {
    if (!mapId || !selGroup) return;
    const v = groupName.trim();
    if (v === selGroup.name) return;
    await project.dispatch({ cmd: 'rename_mind_group', map: mapId, group: selGroup.id, name: v });
  }
  async function toggleArrow(directed: boolean) {
    if (!mapId || !selEdge) return;
    await project.dispatch({ cmd: 'set_mind_edge_directed', map: mapId, edge: selEdge.id, directed });
  }
  const mText = $derived(selNode?.target.type === 'free' ? selNode.target.text : '');
  const mLabel = $derived(selEdge?.label ?? '');
  $effect(() => {
    nodeText = mText;
  });
  $effect(() => {
    edgeLabel = mLabel;
  });
  async function commitText() {
    if (!mapId || !selNode || selNode.target.type !== 'free') return;
    const v = nodeText.trim();
    if (!v || v === selNode.target.text) return void (nodeText = mText);
    await project.dispatch({ cmd: 'set_mind_node_text', map: mapId, node: selNode.id, text: v });
  }
  async function commitLabel() {
    if (!mapId || !selEdge) return;
    const v = edgeLabel.trim();
    if (v === (selEdge.label ?? '')) return;
    await project.dispatch({ cmd: 'set_mind_edge_label', map: mapId, edge: selEdge.id, label: v || null });
  }
  async function promote(to: 'character' | 'location' | 'note') {
    if (!mapId || !selNode) return;
    await commitText();
    const entity = newId();
    const r = await project.dispatch({ cmd: 'promote_node', map: mapId, node: selNode.id, entity, to });
    if (r.ok) project.notify(to === 'character' ? t('Agora é uma personagem do projeto, disponível em todos os separadores') : to === 'location' ? t('Agora é um local do projeto, disponível em todos os separadores') : t('Agora é uma nota do projeto, disponível em todos os separadores'), true);
  }

  // ---- lista de mapas e paleta ----
  let search = $state('');
  const plain = (s: string) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  const pool = $derived(
    [...project.characters, ...project.locations, ...project.notes]
      .map((e) => ({ id: e.id, name: project.nameOf(e.id) ?? '', kind: e.entity.entity }))
      .filter((e) => !search || plain(e.name).includes(plain(search))),
  );
  const onMap = $derived(new Set((map?.nodes ?? []).flatMap((n) => (n.target.type === 'ref' ? [n.target.entity] : []))));

  let mapName = $state('');
  const mMapName = $derived(map?.name ?? '');
  $effect(() => {
    mapName = mMapName;
  });
  async function createMap() {
    const id = newId();
    const taken = new Set(project.maps.map((m) => (m.entity as MindMap).name));
    let n = t('Novo mapa');
    for (let i = 2; taken.has(n); i++) n = t('Novo mapa {n}', { n: i });
    if ((await project.dispatch({ cmd: 'create_mind_map', id, name: n })).ok) nav.mapId = id;
  }
  async function renameMap() {
    if (!map || !nav.mapId) return;
    const v = mapName.trim();
    if (!v || v === map.name) return void (mapName = map.name);
    await project.dispatch({ cmd: 'rename', id: nav.mapId, name: v });
  }
  async function trashMap() {
    if (!map || !nav.mapId) return;
    const label = map.name;
    if ((await project.dispatch({ cmd: 'delete', id: nav.mapId })).ok) {
      nav.mapId = null;
      project.notify(t('Mapa “{label}” foi para o lixo', { label }), true);
    }
  }
</script>

<svelte:window onkeydown={key} />

<div class="two-col mm">
  <aside class="list-col">
    <div class="list-head">
      <strong>{t('Mapas')}</strong>
      <button class="btn primary" onclick={createMap}>{t('Novo')}</button>
    </div>
    <ul class="entity-list maps">
      {#each project.maps as m (m.id)}
        <li>
          <button class="entity" class:active={m.id === nav.mapId} onclick={() => (nav.mapId = m.id)}>
            <span class="avatar square">◎</span>
            <span class="t">{(m.entity as MindMap).name}</span>
          </button>
        </li>
      {:else}
        <li class="muted pad">{t('Ainda não há mapas.')}</li>
      {/each}
    </ul>
    {#if map}
      <div class="palette">
        <h3>{t('Pôr no mapa')}</h3>
        <input type="search" placeholder={t('Procurar personagens, locais, notas')} bind:value={search} />
        <ul>
          {#each pool as e (e.id)}
            <li>
              <button class="pal-item {e.kind}" class:used={onMap.has(e.id)} onclick={() => addEntity(e.id)} title={onMap.has(e.id) ? t('Já está no mapa: mostrar') : t('Adicionar ao mapa')}>
                <span class="dot"></span>
                <span class="t">{e.name}</span>
                <span class="muted small-note">{onMap.has(e.id) ? 'no mapa' : kindLabel[e.kind]}</span>
              </button>
            </li>
          {:else}
            <li class="muted pad">{t('Nada para mostrar. Cria personagens, locais ou notas nos outros separadores: aparecem aqui sozinhos.')}</li>
          {/each}
        </ul>
      </div>
    {/if}
  </aside>

  <section class="mm-main">
    {#if map && mapId}
      <header class="mm-bar">
        <input class="name-input small" bind:value={mapName} onblur={renameMap} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} aria-label={t('Nome do mapa')} />
        <div class="row">
          <button class="btn" onclick={() => addFree(centerWorld().x, centerWorld().y)}>{t('+ Ideia')}</button>
          <button class="btn" onclick={addGroup}>{t('+ Grupo')}</button>
          <button class="btn" onclick={fit}>{t('Enquadrar')}</button>
          <button class="btn danger-ghost" onclick={trashMap}>{t('Mover para o lixo')}</button>
        </div>
      </header>
      <div class="mm-canvas" bind:this={box} bind:clientWidth={size.w} bind:clientHeight={size.h}>
        <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
        <svg
          bind:this={svg}
          tabindex="0"
          role="application"
          aria-label={t('Mapa mental')}
          onpointerdowncapture={trackDown}
          onpointerdown={bgDown}
          onpointermove={move}
          onpointerup={up}
          onpointercancel={up}
          ondblclick={bgDouble}
          {onwheel}
        >
          <defs>
            <marker id="arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="8" markerHeight="8" orient="auto-start-reverse">
              <path d="M0,0 L10,5 L0,10 z" class="arrow-head" />
            </marker>
          </defs>
          <g transform={`translate(${view.tx} ${view.ty}) scale(${view.k})`}>
            {#each groups as gr (gr.g.id)}
              {@const on = sel?.type === 'group' && sel.id === gr.g.id}
              <g class="mm-group" class:sel={on} transform={`translate(${gr.x} ${gr.y})`}>
                <rect class="body" width={gr.w} height={gr.h} rx="16" />
                <rect class="head" width={gr.w} height="30" rx="16" role="presentation" onpointerdown={(e) => groupDown(e, gr.g)} />
                <text class="gname" x="14" y="20" pointer-events="none">{clip(gr.g.name || t('Grupo'), Math.max(6, Math.floor(gr.w / 8)))}</text>
                <rect class="grip" x={gr.w - 18} y={gr.h - 18} width={coarse ? 28 : 18} height={coarse ? 28 : 18} transform={coarse ? 'translate(-10 -10)' : ''} rx="5" role="presentation" onpointerdown={(e) => resizeDown(e, gr.g)}>
                  <title>{t('Arrasta para mudar o tamanho')}</title>
                </rect>
              </g>
            {/each}

            {#each lines as l (l.edge.id)}
              {@const on = sel?.type === 'edge' && sel.id === l.edge.id}
              <g class="mm-edge" class:sel={on}>
                <line class="hit" x1={l.x1} y1={l.y1} x2={l.x2} y2={l.y2}
                  onpointerdown={(e) => { e.stopPropagation(); svg?.focus(); sel = { type: 'edge', id: l.edge.id }; }} role="presentation" />
                <line class="vis" x1={l.x1} y1={l.y1} x2={l.x2} y2={l.y2} marker-end={l.edge.directed ? 'url(#arrow)' : undefined} />
                {#if l.edge.label}
                  <g transform={`translate(${(l.x1 + l.x2) / 2} ${(l.y1 + l.y2) / 2})`} class="edge-label">
                    <rect x={-(l.edge.label.length * 3.4 + 8)} y="-10" width={l.edge.label.length * 6.8 + 16} height="20" rx="10" />
                    <text text-anchor="middle" dy="4">{clip(l.edge.label, 28)}</text>
                  </g>
                {/if}
              </g>
            {/each}

            {#each shown as s (s.node.id)}
              {@const on = sel?.type === 'node' && sel.id === s.node.id}
              <g class="mm-node {s.kind}" class:sel={on} transform={`translate(${s.x} ${s.y})`} role="presentation"
                onpointerdown={(e) => nodeDown(e, s)} ondblclick={(e) => nodeDouble(e, s)}>
                <title>{s.title}</title>
                <rect class="card" width={W} height={H} rx="12" />
                <rect class="band" width="6" height={H} rx="3" />
                {#if s.kind === 'free'}
                  <text class="title" x="16" y="28">{clip(s.title, 22)}</text>
                  <text class="sub" x="16" y="47">{s.sub}</text>
                {:else}
                  {#if s.hash}
                    <clipPath id={`c${s.node.id}`}><rect x="14" y="10" width="44" height="44" rx="9" /></clipPath>
                    <image href={assetUrl(s.hash)} x="14" y="10" width="44" height="44" preserveAspectRatio="xMidYMid slice" clip-path={`url(#c${s.node.id})`} />
                  {:else}
                    <rect class="ph" x="14" y="10" width="44" height="44" rx="9" />
                    <text class="ph-letter" x="36" y="39" text-anchor="middle">{s.title.slice(0, 1).toUpperCase()}</text>
                  {/if}
                  <text class="title" x="68" y="28">{clip(s.title, 13)}</text>
                  <text class="sub" x="68" y="47">{s.sub}</text>
                {/if}
                <circle class="handle" cx={W} cy={H / 2} r={coarse ? 15 : 8} onpointerdown={(e) => handleDown(e, s)} role="presentation">
                  <title>{t('Arrasta até outro nó para ligar')}</title>
                </circle>
              </g>
            {/each}

            {#if link}
              {@const a = byNode.get(link.from)}
              {#if a}<line class="link-preview" x1={a.x + W} y1={a.y + H / 2} x2={link.x} y2={link.y} />{/if}
            {/if}
          </g>
        </svg>

        {#if !map.nodes.length}
          <div class="mm-empty">
            <strong>{t('Mapa vazio')}</strong>
            <p class="muted">{t('Escolhe à esquerda uma personagem, local ou nota para pôr aqui, ou faz duplo clique no fundo para criar uma ideia.')}</p>
          </div>
        {/if}

        <div class="mm-inspector" aria-live="polite">
          {#if selNode}
            {#if selNode.target.type === 'free'}
              <h4>{t('Ideia livre')}</h4>
              <textarea bind:this={textInput} rows="3" bind:value={nodeText} onblur={commitText} aria-label={t('Texto da ideia')}></textarea>
              <p class="muted">{t('Promove-a para ficar disponível em todo o projeto:')}</p>
              <div class="row wrap">
                <button class="btn small" onclick={() => promote('character')}>{t('Personagem')}</button>
                <button class="btn small" onclick={() => promote('location')}>{t('Local')}</button>
                <button class="btn small" onclick={() => promote('note')}>{t('Nota')}</button>
              </div>
            {:else}
              {@const s = byNode.get(selNode.id)}
              <h4>{s?.sub}</h4>
              <p class="insp-title">{s?.title}</p>
              {#if s && s.kind !== 'missing' && s.entity}
                <button class="btn small" onclick={() => nav.openEntity(s.entity!, s.kind)}>{t('Abrir ficha')}</button>
                <p class="muted">{t('O nome e as imagens vêm da ficha: se os mudares lá, mudam aqui.')}</p>
              {:else}
                <p class="muted">{t('Esta entidade está no lixo. Restaura-a no separador Lixo.')}</p>
              {/if}
            {/if}
            <button class="btn small danger-ghost" onclick={removeSelected}>{t('Tirar do mapa')}</button>
          {:else if selGroup}
            <h4>{t('Grupo')}</h4>
            <input bind:this={groupInput} bind:value={groupName} placeholder={t('Nome do grupo')} onblur={commitGroupName} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} aria-label={t('Nome do grupo')} />
            <p class="muted">{t('Arrasta a barra de cima para mover o grupo com os nós que tem dentro. O canto de baixo muda o tamanho.')}</p>
            <button class="btn small danger-ghost" onclick={removeSelected}>{t('Tirar o grupo (os nós ficam)')}</button>
          {:else if selEdge}
            <h4>{t('Ligação')}</h4>
            <label class="check"><input type="checkbox" checked={selEdge.directed} onchange={(e) => toggleArrow(e.currentTarget.checked)} /> {t('Com seta')}</label>
            <input bind:value={edgeLabel} placeholder={t('Legenda (opcional)')} onblur={commitLabel} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} aria-label={t('Legenda da ligação')} />
            <button class="btn small danger-ghost" onclick={removeSelected}>{t('Remover ligação')}</button>
          {:else}
            <p class="muted">{t('Arrasta um nó para o mover. Arrasta o círculo à direita de um nó até outro para os ligar. Duplo clique (ou duplo toque) no fundo cria uma ideia; com dois dedos fazes zoom.')}</p>
          {/if}
        </div>
      </div>
    {:else}
      <div class="empty-state">
        <h2>{t('Mapa mental')}</h2>
        <p class="muted">{t('Liga personagens, locais, notas e ideias soltas. Tudo o que pões aqui é o mesmo que existe nos outros separadores.')}</p>
        <button class="btn primary" onclick={createMap}>{t('Novo mapa')}</button>
      </div>
    {/if}
  </section>
</div>
