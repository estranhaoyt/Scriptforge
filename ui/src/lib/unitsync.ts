// Sincronização do guião entre pessoas, só com funções puras (testáveis sem navegador).
//
// `diffUnits`: o que mudei desde a última vez que estive sincronizado -> comandos pequenos (por bloco),
//   em vez de reenviar o guião inteiro. Assim duas pessoas a escrever em blocos diferentes nunca se pisam.
// `reconcile`: o que veio de fora (`theirs`) + o que eu tenho no editor (`mine`), tendo como ponto de
//   partida comum `base` -> o estado que o editor deve mostrar. Nunca perde texto que escrevi.
import type { Block, Command, Id, Timecode, Unit } from './types';
import { merge3, mergeText, sameContent } from './merge';

const tcOf = (t?: Timecode | null) => (t ? `${t.start_ms}-${t.end_ms ?? ''}` : '');
export const sameBlock = (a: Block, b: Block) => a.kind === b.kind && tcOf(a.tc) === tcOf(b.tc) && sameContent(a.content, b.content);
const sameUnit = (a: Unit, b: Unit) =>
  a.title === b.title && a.blocks.length === b.blocks.length && a.blocks.every((x, i) => x.id === b.blocks[i].id && sameBlock(x, b.blocks[i]));

/** Posições (no array dado) de uma subsequência crescente mais longa: o que pode ficar onde está. */
export function lis(vals: number[]): Set<number> {
  const tails: number[] = [];
  const prev: number[] = new Array(vals.length).fill(-1);
  for (let i = 0; i < vals.length; i++) {
    let lo = 0;
    let hi = tails.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (vals[tails[mid]] < vals[i]) lo = mid + 1;
      else hi = mid;
    }
    if (lo > 0) prev[i] = tails[lo - 1];
    tails[lo] = i;
  }
  const out = new Set<number>();
  for (let k = tails.length ? tails[tails.length - 1] : -1; k >= 0; k = prev[k]) out.add(k);
  return out;
}

export function diffUnits(script: Id, base: Unit[], mine: Unit[]): Command[] {
  const cmds: Command[] = [];
  const baseU = new Map(base.map((u) => [u.id, u]));
  const mineIds = new Set(mine.map((u) => u.id));
  const mineBlocks = new Set(mine.flatMap((u) => u.blocks.map((b) => b.id)));

  // Blocos que ficam onde estão (por cena): os outros saem e voltam a entrar no sítio certo.
  const kept = new Map<Id, Set<Id>>();
  for (const u of mine) {
    const bu = baseU.get(u.id);
    if (!bu) continue;
    const pos = new Map(bu.blocks.map((b, i) => [b.id, i]));
    const cand = u.blocks.filter((b) => pos.has(b.id));
    const keep = lis(cand.map((b) => pos.get(b.id)!));
    kept.set(u.id, new Set(cand.filter((_, i) => keep.has(i)).map((b) => b.id)));
  }

  // 1. blocos que saem (apagados, mudados de cena ou de ordem)
  for (const bu of base) {
    const stay = kept.get(bu.id);
    for (const b of bu.blocks) {
      if (stay?.has(b.id)) continue;
      if (!stay && !mineBlocks.has(b.id)) continue; // a cena inteira desaparece e o bloco com ela
      cmds.push({ cmd: 'remove_block', script, unit: bu.id, block: b.id });
    }
  }
  // 2. cenas que saem
  for (const bu of base) if (!mineIds.has(bu.id)) cmds.push({ cmd: 'remove_unit', script, unit: bu.id });

  // 3. cenas novas e cenas que mudaram de sítio
  const keptUnits = mine.filter((u) => baseU.has(u.id));
  const basePos = new Map(base.map((u, i) => [u.id, i]));
  const stable = lis(keptUnits.map((u) => basePos.get(u.id)!));
  const stableIds = new Set(keptUnits.filter((_, i) => stable.has(i)).map((u) => u.id));
  mine.forEach((u, i) => {
    const after = i > 0 ? mine[i - 1].id : null;
    if (!baseU.has(u.id)) cmds.push({ cmd: 'insert_unit', script, unit: u, after });
    else if (!stableIds.has(u.id)) cmds.push({ cmd: 'move_unit', script, unit: u.id, after });
  });

  // 4. blocos novos e blocos alterados, e títulos
  for (const u of mine) {
    const bu = baseU.get(u.id);
    if (!bu) continue;
    const stay = kept.get(u.id)!;
    const old = new Map(bu.blocks.map((b) => [b.id, b]));
    u.blocks.forEach((b, i) => {
      const after = i > 0 ? u.blocks[i - 1].id : null;
      if (!stay.has(b.id)) {
        cmds.push({ cmd: 'insert_block', script, unit: u.id, block: b, after });
        return;
      }
      const o = old.get(b.id)!;
      const upd: Command = { cmd: 'update_block', script, unit: u.id, block: b.id };
      let changed = false;
      if (o.kind !== b.kind) ((upd.kind = b.kind), (changed = true));
      if (!sameContent(o.content, b.content)) ((upd.content = b.content), (upd.base = o.content), (changed = true));
      if (tcOf(o.tc) !== tcOf(b.tc)) ((upd.tc = b.tc ? { op: 'set', ...b.tc } : { op: 'clear' }), (changed = true));
      if (changed) cmds.push(upd);
    });
    if (bu.title !== u.title) cmds.push({ cmd: 'rename_unit', script, unit: u.id, title: u.title });
  }
  return cmds;
}

/**
 * Junta três versões de uma lista com ids. Cada elemento é decidido por `combine` (nulo = fica de fora).
 * A ordem é a de quem a mexeu: se a outra pessoa reordenou, a dela; senão, a minha (nunca desfaço
 * uma reordenação minha só porque chegou uma gravação sem relação). O que só uma das listas tem entra
 * a seguir ao vizinho que tinha.
 */
function weave<T extends { id: Id }>(
  base: T[],
  mine: T[],
  theirs: T[],
  combine: (b: T | undefined, m: T | undefined, t: T | undefined) => T | null,
): T[] {
  const bm = new Map(base.map((x) => [x.id, x]));
  const mm = new Map(mine.map((x) => [x.id, x]));
  const tm = new Map(theirs.map((x) => [x.id, x]));
  const res = new Map<Id, T>();
  for (const id of new Set([...mm.keys(), ...tm.keys()])) {
    const r = combine(bm.get(id), mm.get(id), tm.get(id));
    if (r) res.set(id, r);
  }
  const baseCommon = base.filter((x) => tm.has(x.id)).map((x) => x.id);
  const theirsCommon = theirs.filter((x) => bm.has(x.id)).map((x) => x.id);
  const remoteReordered = baseCommon.join('|') !== theirsCommon.join('|');
  const [lead, follow] = remoteReordered ? [theirs, mine] : [mine, theirs];
  const out = lead.filter((x) => res.has(x.id)).map((x) => res.get(x.id)!);
  const present = new Set(out.map((x) => x.id));
  let anchor: Id | null = null;
  for (const f of follow) {
    if (present.has(f.id)) {
      anchor = f.id;
      continue;
    }
    if (!res.has(f.id)) continue;
    const at: number = anchor ? out.findIndex((x) => x.id === anchor) + 1 : 0;
    out.splice(at, 0, res.get(f.id)!);
    present.add(f.id);
    anchor = f.id;
  }
  return out;
}

function combineBlock(b: Block | undefined, m: Block | undefined, t: Block | undefined): Block | null {
  if (m && t) {
    const root = b ?? { id: t.id, kind: t.kind, content: [] as Block['content'] };
    return {
      id: t.id,
      kind: b && m.kind !== b.kind ? m.kind : t.kind,
      content: merge3(root.content, m.content, t.content),
      tc: b && tcOf(m.tc) !== tcOf(b.tc) ? m.tc : t.tc,
    };
  }
  // só eu tenho: novo, ou editado por mim e apagado pela outra pessoa (o meu texto nunca se perde)
  if (m) return !b || !sameBlock(m, b) ? m : null;
  // só a outra pessoa tem: eu apaguei-o, e fica apagado a não ser que ela o tenha mexido entretanto
  if (t) return b && sameBlock(b, t) ? null : t;
  return null;
}

function combineUnit(b: Unit | undefined, m: Unit | undefined, t: Unit | undefined): Unit | null {
  if (m && t) {
    const root = b ?? { id: t.id, title: '', blocks: [] as Block[] };
    return { id: t.id, title: mergeText(root.title, m.title, t.title), blocks: weave(root.blocks, m.blocks, t.blocks, combineBlock) };
  }
  if (m) return !b || !sameUnit(m, b) ? m : null;
  if (t) return b && sameUnit(b, t) ? null : t;
  return null;
}

/** `base`: o ponto comum. `mine`: o que está no editor. `theirs`: o que veio de fora. Devolve o que o editor deve mostrar. */
export function reconcile(base: Unit[], mine: Unit[], theirs: Unit[]): Unit[] {
  return weave(base, mine, theirs, combineUnit);
}
