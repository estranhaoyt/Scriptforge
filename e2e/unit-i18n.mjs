// Cobertura da tradução: todas as chaves usadas no código têm inglês, os {parâmetros} batem certo,
// e não sobra texto português solto nos ecrãs (fora de t()).
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
const esbuild = createRequire(new URL('../ui/package.json', import.meta.url))('esbuild');

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'ui', 'src');
const enSrc = fs.readFileSync(path.join(root, 'lib/i18n.en.ts'), 'utf8').replace('export const EN: Record<string, string> =', 'module.exports.EN =');
const EN = (() => { const m = { exports: {} }; new Function('module', esbuild.transformSync(enSrc, { loader: 'ts' }).code)(m); return m.exports.EN; })();

let fails = 0;
const fail = (m) => { fails++; console.log('FALHA:', m); };

const files = [];
const walk = (d) => { for (const f of fs.readdirSync(d)) { const p = path.join(d, f); fs.statSync(p).isDirectory() ? walk(p) : /\.(svelte|ts)$/.test(f) && files.push(p); } };
walk(root);

const STR = `'((?:[^'\\\\]|\\\\.)*)'`;
const keys = new Map();
const add = (k, f) => { k = k.replace(/\\'/g, "'"); if (k.trim()) (keys.get(k) ?? keys.set(k, new Set()).get(k)).add(path.basename(f)); };
for (const f of files) {
  if (/i18n(\.en|\.svelte|-core)\.ts$/.test(f)) continue;
  const s = fs.readFileSync(f, 'utf8');
  for (const m of s.matchAll(new RegExp(`(?<![A-Za-z0-9_.$])(?:t|tr|tl)\\(\\s*${STR}`, 'g'))) add(m[1], f);
  for (const m of s.matchAll(new RegExp(`\\btn\\([^,]+,\\s*${STR}\\s*,\\s*${STR}`, 'g'))) { add(m[1], f); add(m[2], f); }
  for (const m of s.matchAll(new RegExp(`\\b(?:plural|pl)\\([^,]+,\\s*${STR}\\s*,\\s*${STR}`, 'g'))) { add(m[1], f); add(m[2], f); }
  for (const m of s.matchAll(/(?<![A-Za-z0-9_.$])t\(([^()]*\?[^()]*)\)/g)) for (const q of m[1].matchAll(new RegExp(STR, 'g'))) add(q[1], f);
  for (const blk of s.matchAll(/translated\(\{([\s\S]*?)\}\)/g)) for (const m of blk[1].matchAll(new RegExp(`:\\s*${STR}`, 'g'))) add(m[1], f);
  if (f.endsWith('labels.ts')) for (const m of s.matchAll(new RegExp(`:\\s*${STR},?\\s*(?:\\n|\\}|$)`, 'gm'))) add(m[1], f);
  if (f.endsWith('where.ts')) for (const m of s.matchAll(new RegExp(`:\\s*${STR}`, 'g'))) add(m[1], f);
  if (f.endsWith('tour.svelte.ts')) for (const m of s.matchAll(new RegExp(`\\b(?:title|body|hint):\\s*\\n?\\s*${STR}`, 'g'))) add(m[1], f);
}
for (const k of ['Cena', 'Cenas', 'Take', 'Takes', 'Página', 'Páginas', 'Ato', 'Atos', 'Segmento', 'Segmentos']) add(k, 'unidades');

// Palavras que ficam iguais nas duas línguas.
const SAME = new Set(['ScriptForge', 'SF', 'Starc', 'Fountain', 'Final Draft', 'PDF', 'A4', 'English', '×', 'Tab', 'Ctrl', 'Z', 'Ctrl+Enter', 'http://', '?join=…', 'Take', 'BD', 's', 'online', 'Tutorial', 'Slides', '+ Slide', 'Original', 'Timecodes', 'Takes']);
let missing = 0;
for (const [k, where] of keys) {
  if (!(k in EN)) {
    if (SAME.has(k) || !/[A-Za-zÀ-ú]{3,}/.test(k)) continue;
    missing++; fail(`sem inglês: ${JSON.stringify(k.slice(0, 90))} (${[...where].join(', ')})`);
  }
}
const params = (s) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join(',');
for (const [k, v] of Object.entries(EN)) {
  if (params(k) !== params(v)) fail(`parâmetros diferentes: ${JSON.stringify(k.slice(0, 70))}`);
  if (!keys.has(k)) fail(`chave do inglês que já ninguém usa: ${JSON.stringify(k.slice(0, 70))}`);
  if (k === v && !SAME.has(k)) fail(`inglês igual ao português: ${JSON.stringify(k.slice(0, 70))}`);
}
console.log(`${keys.size} chaves no código, ${Object.keys(EN).length} no dicionário, ${missing} sem inglês`);

// Texto português solto nos ecrãs (fora de t()).
const loose = [];
for (const f of files.filter((f) => f.endsWith('.svelte'))) {
  let s = fs.readFileSync(f, 'utf8').replace(/<script[\s\S]*?<\/script>/g, '').replace(/<style[\s\S]*?<\/style>/g, '');
  let prev;
  do { prev = s; s = s.replace(/\{[^{}]*\}/g, ' '); } while (s !== prev);
  for (const m of s.matchAll(/>([^<>]+)</g)) {
    const tx = m[1].replace(/\s+/g, ' ').trim();
    if (/[A-Za-zÀ-ú]{3,}/.test(tx)) loose.push(`${path.basename(f)}: texto «${tx.slice(0, 60)}»`);
  }
  for (const m of s.matchAll(/\b(title|aria-label|placeholder|alt)="([^"{]+)"/g)) if (/[A-Za-zÀ-ú]{3,}/.test(m[2]) && !/^[\d:]+$/.test(m[2].trim())) loose.push(`${path.basename(f)}: ${m[1]} «${m[2].trim().slice(0, 60)}»`);
}
// fragmentos conhecidos que não são texto de interface (restos de interpolações já traduzidas)
const OK = /^(Editor.svelte: (síl\/s|00:00:00:00)|.*«[\s·()|›.:,-]*»)$/;
for (const l of loose) console.log('solto:', l);
if (loose.length) fail(`${loose.length} texto(s) português solto(s) nos ecrãs`);
console.log(fails ? `${fails} falhas` : 'unit-i18n OK');
process.exit(fails ? 1 : 0);
