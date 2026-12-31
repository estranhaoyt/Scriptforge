// Fusão a três vias de texto, igual à do Rust (`domain::merge`): quando duas pessoas escrevem no mesmo
// bloco, as duas escritas ficam. O conteúdo é uma sequência de letras e menções (cada menção é um átomo).
import type { Id, Inline } from './types';

type Tok = string | { ref: Id };

const isRef = (t: Tok): t is { ref: Id } => typeof t !== 'string';
const same = (a: Tok, b: Tok) => (isRef(a) || isRef(b) ? isRef(a) && isRef(b) && a.ref === b.ref : a === b);
const eq = (a: Tok[], b: Tok[]) => a.length === b.length && a.every((t, i) => same(t, b[i]));

export function tokens(content: Inline[]): Tok[] {
  const out: Tok[] = [];
  for (const i of content) {
    if (i.type === 'text') out.push(...Array.from(i.text)); // por pontos de código, como o Rust
    else out.push({ ref: i.target });
  }
  return out;
}

export function inlines(toks: Tok[]): Inline[] {
  const out: Inline[] = [];
  let text = '';
  for (const t of toks) {
    if (isRef(t)) {
      if (text) out.push({ type: 'text', text }), (text = '');
      out.push({ type: 'ref', target: t.ref });
    } else text += t;
  }
  if (text) out.push({ type: 'text', text });
  return out;
}

/** Junta textos vizinhos e tira vazios: duas formas de escrever o mesmo conteúdo ficam iguais. */
export const normalize = (content: Inline[]): Inline[] => inlines(tokens(content));

export const sameContent = (a: Inline[], b: Inline[]) => eq(tokens(a), tokens(b));

function hunk(base: Tok[], now: Tok[]): [number, number, Tok[]] {
  const max = Math.min(base.length, now.length);
  let p = 0;
  while (p < max && same(base[p], now[p])) p++;
  let s = 0;
  while (s < max - p && same(base[base.length - 1 - s], now[now.length - 1 - s])) s++;
  return [p, base.length - s, now.slice(p, now.length - s)];
}

function merge(b: Tok[], o: Tok[], t: Tok[]): Tok[] {
  if (eq(o, b) || eq(o, t)) return t;
  if (eq(t, b)) return o;
  const [a1, a2, x] = hunk(b, o);
  const [b1, b2, y] = hunk(b, t);
  if (a2 <= b1) return [...b.slice(0, a1), ...x, ...b.slice(a2, b1), ...y, ...b.slice(b2)];
  if (b2 <= a1) return [...b.slice(0, b1), ...y, ...b.slice(b2, a1), ...x, ...b.slice(a2)];
  // sobrepõem-se: ficam as duas escritas, uma a seguir à outra
  return [...b.slice(0, a1), ...x, ...(eq(x, y) ? [] : y), ...b.slice(a2)];
}

/** `base`: o que as duas pessoas viam. `ours`: a minha versão. `theirs`: a que veio de fora. */
export function merge3(base: Inline[], ours: Inline[], theirs: Inline[]): Inline[] {
  return inlines(merge(tokens(base), tokens(ours), tokens(theirs)));
}

/** O mesmo para texto simples (títulos de cena). */
export function mergeText(base: string, ours: string, theirs: string): string {
  return inlines(merge(tokens([{ type: 'text', text: base }]), tokens([{ type: 'text', text: ours }]), tokens([{ type: 'text', text: theirs }])))
    .map((i) => (i.type === 'text' ? i.text : ''))
    .join('');
}
