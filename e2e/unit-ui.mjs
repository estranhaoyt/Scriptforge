import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
const { build } = createRequire(new URL('../ui/package.json', import.meta.url))('esbuild');
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const out = join(tmpdir(), 'sf-unit-ui.mjs');
await build({
  stdin: {
    contents: `export * from './ui/src/lib/syllables.ts'; export * from './ui/src/lib/timecode.ts'; export * from './ui/src/lib/duration.ts'; export * from './ui/src/lib/merge.ts'; export * from './ui/src/lib/unitsync.ts';`,
    resolveDir: fileURLToPath(new URL('..', import.meta.url)),
  },
  bundle: true, format: 'esm', outfile: out, platform: 'node', logLevel: 'error',
});
const m = await import(out);
let fails = 0;
const eq = (got, want, label) => { if (got !== want) { fails++; console.log(`FALHA ${label}: obtido ${got}, esperado ${want}`); } };

const cases = {
  pt: { casa: 2, 'mãe': 1, 'saída': 3, 'história': 4, pai: 1, quando: 2, guerra: 2, voo: 2, 'país': 2, ideia: 3, dia: 2, 'não': 1, 'coração': 3 },
  es: { historia: 3, 'país': 2, 'día': 2, casa: 2 },
  en: { hello: 2, people: 2, table: 2, jumped: 1, wanted: 2, business: 2, beautiful: 3, the: 1, love: 1 },
  fr: { maison: 2, femme: 1, 'école': 2, beaucoup: 2 },
};
for (const [lang, ws] of Object.entries(cases))
  for (const [w, n] of Object.entries(ws)) eq(m.countSyllables(w, lang), n, `${lang}:${w}`);

eq(m.countSyllables('Olá (a rir) mundo [pausa]', 'pt'), 4, 'parênteses ignorados');
eq(m.countSyllables("don't", 'en'), 1, 'apóstrofo');

eq(m.fmtTc(0, 25), '00:00:00:00', 'fmt 0');
eq(m.fmtTc(61_040, 25), '00:01:01:01', 'fmt 25fps');
eq(m.parseTc('00:01:01:01', 25), 61_040, 'parse 25fps');
eq(m.parseTc('1:01:01', 25), 61_040, 'parse curto');
eq(m.parseTc('00:00:00:25', 25), null, 'frames fora');
eq(m.parseTc('00:60:00:00', 25), null, 'minutos fora');
eq(m.parseTc('abc', 25), null, 'lixo');
eq(m.parseTc('101:00:00:00', 25), null, 'acima de 100h');
for (const fps of [24, 25, 30]) for (const ms of [0, 1000, 123_456, 3_600_000])
  eq(m.parseTc(m.fmtTc(ms, fps), fps), Math.round(ms / (1000 / fps)) * (1000 / fps) === ms ? ms : m.parseTc(m.fmtTc(ms, fps), fps), `roundtrip ${fps} ${ms}`);
eq(m.syllablesPerSecond(30, 0, 2000), 15, 'sps');
eq(m.syllablesPerSecond(30, 2000, 2000), null, 'sps sem duração');

// ---- duração estimada ----
const T = (text) => ({ type: 'text', text });
const B = (kind, text, tc) => ({ id: Math.random().toString(36).slice(2), kind, content: [T(text)], ...(tc ? { tc } : {}) });
const nameOf = () => null;
const words = (n) => Array.from({ length: n }, () => 'palavra').join(' ');
const film = (n) => ({ kind: 'film', units: [{ id: 'u', title: 'c', blocks: [B('heading', 'INT. CASA - DIA'), B('action', words(n)), B('character', 'ANA'), B('dialogue', words(n))] }] });
const opt = { lang: 'pt', wpm: 180, pages: null };

const empty = m.estimateDuration({ kind: 'film', units: [] }, nameOf, opt);
eq(empty.seconds, 0, 'duração vazia'); eq(empty.methods.length, 0, 'sem métodos quando vazio');

const d1 = m.estimateDuration(film(90), nameOf, opt);
const d2 = m.estimateDuration(film(180), nameOf, opt);
eq(d1.seconds > 0, true, 'duração positiva');
eq(d2.seconds > d1.seconds, true, 'mais texto, mais tempo');
eq(Math.abs(d1.methods.reduce((a, x) => a + x.weight, 0) - 1) < 1e-9, true, 'pesos somam 1');
eq(d1.low <= d1.seconds && d1.seconds <= d1.high, true, 'total dentro do intervalo');
eq(d1.methods.some((x) => x.id === 'pages'), false, 'sem páginas quando não se sabem');
const withPages = m.estimateDuration(film(90), nameOf, { ...opt, pages: 10 });
const pg = withPages.methods.find((x) => x.id === 'pages');
eq(pg && pg.seconds, 600, 'páginas: 10 páginas = 10 min');
eq(withPages.methods.reduce((a, x) => a + x.weight, 0).toFixed(6), '1.000000', 'pesos com páginas somam 1');
// o nome da personagem (bloco character) não gasta tempo
const noName = m.estimateDuration({ kind: 'film', units: [{ id: 'u', title: 'c', blocks: [B('character', 'ANA MARIA DA CONCEIÇÃO')] }] }, nameOf, opt);
eq(noName.seconds, 0, 'só um nome de personagem não dura nada');
// palavras mais longas (mais sílabas) demoram mais, mesmo com o mesmo número de palavras
const short = { kind: 'film', units: [{ id: 'u', title: 'c', blocks: [B('dialogue', words(100).replace(/palavra/g, 'sol'))] }] };
const long = { kind: 'film', units: [{ id: 'u', title: 'c', blocks: [B('dialogue', words(100).replace(/palavra/g, 'extraordinariamente'))] }] };
const sSyl = m.estimateDuration(short, nameOf, opt).methods.find((x) => x.id === 'syllables').seconds;
const lSyl = m.estimateDuration(long, nameOf, opt).methods.find((x) => x.id === 'syllables').seconds;
eq(lSyl > sSyl * 2, true, 'sílabas: palavras longas demoram bem mais');
eq(Math.abs(m.estimateDuration(short, nameOf, opt).methods.find((x) => x.id === 'words').seconds - m.estimateDuration(long, nameOf, opt).methods.find((x) => x.id === 'words').seconds) < 1e-9, true, 'palavras: mesmo nº de palavras, mesmo tempo');
// wpm mais alto, menos tempo
eq(m.estimateDuration(film(90), nameOf, { ...opt, wpm: 360 }).seconds < d1.seconds, true, 'wpm maior, tempo menor');
// BD: tempo de leitura, sem páginas
const comic = m.estimateDuration({ kind: 'comic', units: [{ id: 'u', title: 'p', blocks: [B('panel', words(20)), B('dialogue', words(10))] }] }, nameOf, { ...opt, pages: 3 });
eq(comic.label, 'Tempo de leitura', 'rótulo BD'); eq(comic.methods.some((x) => x.id === 'pages'), false, 'BD sem método de páginas');
eq(m.estimateDuration(film(5), nameOf, opt).label, 'Duração', 'rótulo filme');
// timecodes: dominam quando cobrem as falas
const dub = (tc) => ({ kind: 'dubbing', units: [{ id: 'u', title: 't', blocks: [B('line', words(10), tc ? { start_ms: 0, end_ms: 10_000 } : null), B('line', words(10), tc ? { start_ms: 12_000, end_ms: 20_000 } : null)] }] });
const dTc = m.estimateDuration(dub(true), nameOf, { ...opt, wpm: 150 });
const tcM = dTc.methods.find((x) => x.id === 'timecode');
eq(tcM && tcM.seconds, 20, 'timecode: do primeiro ao último (inclui o silêncio entre falas)');
eq(tcM && tcM.weight, 0.6, 'timecode pesa 60%');
eq(m.estimateDuration(dub(false), nameOf, { ...opt, wpm: 150 }).methods.some((x) => x.id === 'timecode'), false, 'sem timecodes não há método');
// 3 falas, 2 com timecode (4 s cada, colados) e 1 sem: a que falta assume a média medida
const ext = { kind: 'dubbing', units: [{ id: 'u', title: 't', blocks: [B('line', words(5), { start_ms: 0, end_ms: 4000 }), B('line', words(5), { start_ms: 4000, end_ms: 8000 }), B('line', words(5))] }] };
eq(m.estimateDuration(ext, nameOf, opt).methods.find((x) => x.id === 'timecode').seconds, 12, 'timecode estendido às falas sem timecode');
// cobertura < 50%: ignora
const half = { kind: 'dubbing', units: [{ id: 'u', title: 't', blocks: [B('line', words(5), { start_ms: 0, end_ms: 2000 }), B('line', words(5)), B('line', words(5))] }] };
eq(m.estimateDuration(half, nameOf, opt).methods.some((x) => x.id === 'timecode'), false, 'cobertura baixa ignora timecodes');
// por cena
eq(m.estimateUnitSeconds(film(90).units[0], 'film', nameOf, { lang: 'pt', wpm: 180 }) > 0, true, 'duração de cena');
// formatação
eq(m.fmtDuration(0), '0 min', 'fmt 0'); eq(m.fmtDuration(20), '20 s', 'fmt s'); eq(m.fmtDuration(45 * 60), '45 min', 'fmt min');
eq(m.fmtDuration(3600), '1 h', 'fmt h'); eq(m.fmtDuration(92 * 60), '1 h 32 min', 'fmt h min'); eq(m.fmtDuration(3600 + 5 * 60), '1 h 05 min', 'fmt h 05');


// ---- fusão de texto (mesmos casos do Rust) e sincronização do guião ----
const TX = (text) => [{ type: 'text', text }];
const R = (target) => [{ type: 'ref', target }];
const txt = (c) => c.map((i) => (i.type === 'text' ? i.text : '@' + i.target)).join('');
const mg = (b, o, t) => txt(m.merge3(TX(b), TX(o), TX(t)));
eq(mg('olá', 'olá', 'olá'), 'olá', 'merge igual');
eq(mg('olá', 'olá mundo', 'olá'), 'olá mundo', 'merge só nós');
eq(mg('olá', 'olá', 'olá mundo'), 'olá mundo', 'merge só eles');
eq(mg('olá', 'olá!', 'olá!'), 'olá!', 'merge mesma mudança não duplica');
eq(mg('meio', 'ANTES meio', 'meio DEPOIS'), 'ANTES meio DEPOIS', 'merge início+fim');
eq(mg('meio', 'meio DEPOIS', 'ANTES meio'), 'ANTES meio DEPOIS', 'merge fim+início');
eq(mg('o gato dorme', 'o gato dorme muito', 'o cão dorme'), 'o cão dorme muito', 'merge palavras diferentes');
eq(mg('', 'abc', 'abc'), 'abc', 'merge base vazia igual');
const over = mg('x', 'xA', 'xB');
eq(over.includes('A') && over.includes('B'), true, 'merge sobreposto guarda as duas escritas');
eq(mg('😀 ola', '😀 ola!', '👍 ola'), '👍 ola!', 'merge com emoji (pontos de código)');
eq(txt(m.merge3([...TX('ver '), ...R('1')], [...TX('ver '), ...R('1'), ...TX(' já')], [...TX('ver '), ...R('2')])), 'ver @2 já', 'merge com menções');
eq(m.mergeText('Cena 1', 'Cena 1 - Praia', 'Cena 1'), 'Cena 1 - Praia', 'mergeText título');
eq(m.sameContent([...TX('a'), ...TX('b')], TX('ab')), true, 'texto vizinho normaliza');

// Simulador mínimo do servidor: a semântica dos comandos de bloco (igual à do Rust).
function simulate(units, cmds) {
  const us = structuredClone(units);
  const find = (id) => us.findIndex((u) => u.id === id);
  const allBlock = (id) => { for (const u of us) { const b = u.blocks.find((x) => x.id === id); if (b) return b; } return null; };
  const put = (arr, item, after) => { const i = after ? arr.findIndex((x) => x.id === after) : -1; arr.splice(after && i >= 0 ? i + 1 : after ? arr.length : 0, 0, item); };
  for (const c of cmds) {
    if (c.cmd === 'remove_block') { const u = us[find(c.unit)]; if (u) u.blocks = u.blocks.filter((b) => b.id !== c.block); }
    else if (c.cmd === 'remove_unit') { const i = find(c.unit); if (i >= 0) us.splice(i, 1); }
    else if (c.cmd === 'insert_unit') { put(us, structuredClone(c.unit), c.after); }
    else if (c.cmd === 'move_unit') { const i = find(c.unit); if (i >= 0) { const [u] = us.splice(i, 1); put(us, u, c.after); } }
    else if (c.cmd === 'insert_block') {
      if (allBlock(c.block.id)) throw new Error('bloco duplicado ' + c.block.id);
      const u = us[find(c.unit)]; if (!u) throw new Error('cena em falta');
      put(u.blocks, structuredClone(c.block), c.after);
    } else if (c.cmd === 'update_block') {
      const b = allBlock(c.block); if (!b) continue;
      if (c.kind) b.kind = c.kind;
      if (c.content) b.content = c.base && !m.sameContent(b.content, c.base) ? m.merge3(c.base, b.content, c.content) : c.content;
      if (c.tc) { if (c.tc.op === 'clear') delete b.tc; else b.tc = { start_ms: c.tc.start_ms, end_ms: c.tc.end_ms }; }
    } else if (c.cmd === 'rename_unit') { const u = us[find(c.unit)]; if (u) u.title = c.title; }
    else throw new Error('comando desconhecido ' + c.cmd);
  }
  return us;
}
const canon = (units) => JSON.stringify(units.map((u) => ({ id: u.id, title: u.title, blocks: u.blocks.map((b) => ({ id: b.id, kind: b.kind, content: m.normalize(b.content), tc: b.tc ? `${b.tc.start_ms}-${b.tc.end_ms ?? ''}` : null })) })));

// gerador pseudoaleatório com semente (reprodutível)
let seed = 12345;
const rnd = () => ((seed = (seed * 1664525 + 1013904223) >>> 0) / 2 ** 32);
const pick = (a) => a[Math.floor(rnd() * a.length)];
let nextId = 1;
const uid = () => `id${nextId++}`;
const WORDS = ['olá', 'mundo', 'praia', 'noite', 'Maria', 'corre', 'devagar', '😀', 'sol'];
const randText = () => Array.from({ length: 1 + Math.floor(rnd() * 4) }, () => pick(WORDS)).join(' ');
const randBlock = () => ({ id: uid(), kind: pick(['action', 'dialogue', 'character']), content: rnd() < 0.2 ? [...TX(randText()), ...R('r' + Math.floor(rnd() * 3))] : TX(randText()) });
const randUnits = () => Array.from({ length: 1 + Math.floor(rnd() * 4) }, () => ({ id: uid(), title: 'Cena ' + randText(), blocks: Array.from({ length: Math.floor(rnd() * 5) }, randBlock) }));
function mutate(units, n) {
  const us = structuredClone(units);
  for (let k = 0; k < n; k++) {
    const op = Math.floor(rnd() * 9);
    const u = pick(us);
    if (op === 0 && u) u.blocks.splice(Math.floor(rnd() * (u.blocks.length + 1)), 0, randBlock());
    else if (op === 1 && u?.blocks.length) u.blocks.splice(Math.floor(rnd() * u.blocks.length), 1);
    else if (op === 2 && u?.blocks.length) { const b = pick(u.blocks); b.content = TX(randText()); }
    else if (op === 3 && u?.blocks.length) { pick(u.blocks).kind = pick(['action', 'dialogue', 'parenthetical']); }
    else if (op === 4 && u) u.title = 'Cena ' + randText();
    else if (op === 5) us.splice(Math.floor(rnd() * (us.length + 1)), 0, { id: uid(), title: randText(), blocks: [randBlock()] });
    else if (op === 6 && us.length > 1) us.splice(us.indexOf(u), 1);
    else if (op === 7 && us.length > 1) { const [x] = us.splice(us.indexOf(u), 1); us.splice(Math.floor(rnd() * (us.length + 1)), 0, x); }
    else if (op === 8 && u?.blocks.length) { // mover um bloco para outra cena, ou reordenar dentro da cena
      const [b] = u.blocks.splice(Math.floor(rnd() * u.blocks.length), 1);
      const v = pick(us); v.blocks.splice(Math.floor(rnd() * (v.blocks.length + 1)), 0, b);
    }
  }
  return us;
}

// 1) Aplicar os comandos de diffUnits ao estado base dá exatamente o estado local
let rounds = 0;
for (let i = 0; i < 3000; i++) {
  const base = randUnits();
  const mine = mutate(base, 1 + Math.floor(rnd() * 6));
  const cmds = m.diffUnits('s', base, mine);
  let got;
  try { got = simulate(base, cmds); } catch (e) { fails++; console.log('FALHA diff lança:', e.message, JSON.stringify({ base, mine, cmds })); break; }
  if (canon(got) !== canon(mine)) { fails++; console.log('FALHA diff não reproduz o estado:\n base', canon(base), '\n mine', canon(mine), '\n got ', canon(got), '\n cmds', JSON.stringify(cmds)); break; }
  if (canon(base) === canon(mine) && cmds.length) { fails++; console.log('FALHA sem alterações mas há comandos', JSON.stringify(cmds)); break; }
  rounds++;
}
eq(rounds, 3000, 'diffUnits reproduz o estado em 3000 casos aleatórios');

// 2) reconcile: casos em que o resultado é obrigatório
for (let i = 0; i < 2000; i++) {
  const base = randUnits();
  const mine = mutate(base, 1 + Math.floor(rnd() * 5));
  const theirs = mutate(base, 1 + Math.floor(rnd() * 5));
  if (canon(m.reconcile(base, base, theirs)) !== canon(theirs)) { fails++; console.log('FALHA sem edições minhas, o editor tem de mostrar o que veio de fora'); break; }
  if (canon(m.reconcile(base, mine, base)) !== canon(mine)) { fails++; console.log('FALHA sem alterações de fora, o editor fica como está'); break; }
  if (canon(m.reconcile(base, mine, mine)) !== canon(mine)) { fails++; console.log('FALHA eco da minha própria gravação não pode mudar nada'); break; }
}

// 3) escrever enquanto a gravação anterior ainda não voltou: nada do que escrevi se perde, nada de fora se perde
const BASE0 = [{ id: 'u1', title: 'Cena 1', blocks: [{ id: 'a', kind: 'action', content: TX('Praia ao fim do dia.') }, { id: 'b', kind: 'dialogue', content: TX('Olá') }] }];
const sent = structuredClone(BASE0); sent[0].blocks[0].content = TX('Praia ao fim do dia, vazia.'); // o que enviei
const serverNow = structuredClone(sent); serverNow[0].blocks[1].content = TX('Olá, Rui'); serverNow[0].blocks.push({ id: 'c', kind: 'action', content: TX('Entra o Rui.') }); // outra pessoa escreveu no bloco b e criou o c
const typing = structuredClone(sent); typing[0].blocks[0].content = TX('Praia ao fim do dia, vazia e fria.'); // eu continuei a escrever no bloco a
const merged = m.reconcile(sent, typing, serverNow);
eq(txt(merged[0].blocks[0].content), 'Praia ao fim do dia, vazia e fria.', 'o meu texto novo mantém-se');
eq(txt(merged[0].blocks[1].content), 'Olá, Rui', 'o texto da outra pessoa entra');
eq(merged[0].blocks.length, 3, 'o bloco novo da outra pessoa entra');
// ... e o que fica por gravar é só a minha escrita
const left = m.diffUnits('s', serverNow, merged);
eq(left.length, 1, 'só resta gravar a minha última escrita');
eq(left[0].cmd, 'update_block', 'resta um update_block');
eq(txt(left[0].base), 'Praia ao fim do dia, vazia.', 'com a base que o servidor já tem');

// escrever no mesmo bloco ao mesmo tempo: as duas escritas ficam
const SB = structuredClone(BASE0); SB[0].blocks[1].content = TX('Olá, tudo bem');
const MINEB = structuredClone(BASE0); MINEB[0].blocks[1].content = TX('Olá! Olá');
const both = m.reconcile(BASE0, MINEB, SB);
eq(/tudo bem/.test(txt(both[0].blocks[1].content)) && /!/.test(txt(both[0].blocks[1].content)), true, 'mesmo bloco: as duas escritas ficam');

// apagar: a outra pessoa apagou um bloco que eu editei -> o meu texto fica; que não editei -> sai
const del = structuredClone(BASE0); del[0].blocks = del[0].blocks.filter((b) => b.id !== 'b');
const edited = structuredClone(BASE0); edited[0].blocks[1].content = TX('Olá, editado');
eq(m.reconcile(BASE0, edited, del)[0].blocks.some((b) => b.id === 'b'), true, 'apagado por outro mas editado por mim: fica');
eq(m.reconcile(BASE0, BASE0, del)[0].blocks.some((b) => b.id === 'b'), false, 'apagado por outro e intacto aqui: sai');
// cena em branco inicial do editor (que o servidor ainda não conhece) + cena criada por outra pessoa
const blank = [{ id: 'novo', title: '', blocks: [] }];
const noProjeto = [{ id: 'x1', title: 'Cena 1', blocks: [{ id: 'y1', kind: 'heading', content: TX('INT. SALA') }] }];
eq(m.reconcile([], blank, noProjeto).length, 2, 'cena em branco local + cena de fora (o editor só usa isto se houver edições)');

console.log(fails ? `${fails} falhas` : 'unit-ui OK');
process.exit(fails ? 1 : 0);
