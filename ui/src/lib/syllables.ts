/** Contagem de sílabas aproximada por regras (pt, es, en, fr). Serve para estimar ritmo de dobragem, não para versificação. */

export type Lang = 'pt' | 'en' | 'es' | 'fr';

const ACCENTED = 'áàâãäéèêëíìîïóòôõöúùûüý';
const VOWELS = 'aeiouy' + ACCENTED;
const isV = (c: string) => VOWELS.includes(c);

const EN_EXCEPT: Record<string, number> = {
  business: 2, people: 2, beautiful: 3, every: 2, different: 2, family: 3, camera: 3, chocolate: 3,
  evening: 2, interesting: 3, comfortable: 3, favorite: 3, vegetable: 3, restaurant: 3, library: 3,
  the: 1, are: 1, were: 1, one: 1, once: 1, queue: 1, fire: 1, hour: 1, our: 1, being: 2, doing: 2,
  going: 2, seeing: 2, idea: 3, real: 1, really: 2, area: 3, create: 2, science: 2, quiet: 2, poem: 2,
};

function stripBrackets(t: string): string {
  return t.replace(/\([^)]*\)|\[[^\]]*\]/g, ' ');
}

function words(t: string): string[] {
  return stripBrackets(t)
    .toLowerCase()
    .replace(/[’']/g, '')
    .split(/[^a-z0-9\u00e0-\u00ff]+/)
    .filter(Boolean);
}

function digitsSyllables(w: string): number {
  // estimativa grosseira: ~1 sílaba por 1–2 dígitos
  return Math.max(1, Math.ceil(w.length / 1.5));
}

// Ditongos/hiatos para pt/es: grupos de vogais → sílabas.
const WEAK = 'iuü';
const ACCENTED_STRONG = 'áàâãéèêíìîóòôõúùû';

function romanceGroup(g: string, endsWord: boolean, lang: 'pt' | 'es'): number {
  // vogal acentuada tónica cria hiato com vogal adjacente fraca: "saída" (a-í), "país" (a-í), "dia" (í-a)
  let count = 1;
  for (let i = 1; i < g.length; i++) {
    const a = g[i - 1];
    const b = g[i];
    const aStrong = 'aeoáàâãéèêóòôõ'.includes(a);
    const bStrong = 'aeoáàâãéèêóòôõ'.includes(b);
    const hiatus =
      (aStrong && bStrong && !(a === 'ã' || a === 'õ') && a !== b ? true : a === b && 'aeo'.includes(a)) ||
      (WEAK.includes(a) && ACCENTED_STRONG.includes(b) && 'íú'.includes(a)) ||
      ('íú'.includes(a) && 'aeo'.includes(b) && false) ||
      (aStrong && 'íú'.includes(b)) ||
      ('íú'.includes(a) && bStrong) ||
      ('íú'.includes(b) && aStrong) ||
      (a === 'ã' && 'oe'.includes(b) && false);
    // ditongos nasais pt (ão, ãe, õe) contam como 1: tratados como não-hiato
    const nasal = (a === 'ã' && 'oe'.includes(b)) || (a === 'õ' && b === 'e');
    if (hiatus && !nasal) count++;
  }
  // pt: "-ia"/"-ua" final é hiato (his-tó-ri-a, di-a, lu-a); em espanhol é ditongo (his-to-ria)
  if (lang === 'pt' && endsWord && /[iu]a$/.test(g)) count++;
  return count;
}

function romanceSyllables(w: string, lang: 'pt' | 'es'): number {
  let n = 0;
  let i = 0;
  while (i < w.length) {
    if (isV(w[i])) {
      let j = i;
      while (j < w.length && isV(w[j])) j++;
      let g = w.slice(i, j);
      // "qu"/"gu" + e/i: o u é mudo
      if (i > 0 && w[i - 1] === 'q' && g[0] === 'u') g = g.slice(1) || '';
      else if (i > 0 && w[i - 1] === 'g' && g[0] === 'u' && g.length > 1 && 'eiéí'.includes(g[1])) g = g.slice(1);
      if (g.length) n += romanceGroup(g, j === w.length, lang);
      i = j;
    } else i++;
  }
  return Math.max(1, n);
}

function frenchSyllables(w: string): number {
  let s = w.replace(/(?:es|e|ent)$/, (m) => (w.length > 3 && !isV(w[w.length - m.length - 1] ?? 'a') ? '' : m));
  s = s.replace(/eau|ai|au|ou|oi|eu|ei|ie|ue|[éèêë]|[aeiouyàâîïôûù]/g, 'V');
  const n = (s.match(/V/g) ?? []).length;
  return Math.max(1, n);
}

function englishSyllables(w: string): number {
  if (EN_EXCEPT[w] !== undefined) return EN_EXCEPT[w];
  if (w.length <= 3) return 1;
  let s = w.replace(/(?:[^laeiouy]es|ed|[^laeiouy]e)$/, (m) => (/^(?:[^laeiouy]es|ed)$/.test(m) && /[td]ed$/.test(w) ? m : m.slice(0, -1) === '' ? m : m.replace(/e?s$|e?d$|e$/, '')));
  s = s.replace(/^y/, '');
  const groups = s.match(/[aeiouy]{1,2}/g) ?? [];
  let n = groups.length;
  if (/[^aeiou]le$/.test(w) && !/[aeiouy]$/.test(s)) n++; // "table", "people"
  if (/ing$/.test(w) && /[aeiouy]$/.test(w.slice(0, -3))) n = Math.max(n, 2);
  return Math.max(1, n);
}

export function countSyllables(text: string, lang: Lang = 'pt'): number {
  let total = 0;
  for (const w of words(text)) {
    if (/\d/.test(w)) {
      total += digitsSyllables(w);
      continue;
    }
    switch (lang) {
      case 'en':
        total += englishSyllables(w);
        break;
      case 'fr':
        total += frenchSyllables(w);
        break;
      default:
        total += romanceSyllables(w, lang);
    }
  }
  return total;
}

/** Sílabas por segundo; null se não há duração válida. */
export function syllablesPerSecond(syllables: number, startMs: number, endMs: number | null | undefined): number | null {
  if (endMs == null || endMs <= startMs) return null;
  return syllables / ((endMs - startMs) / 1000);
}
