// Fase 4: importar Starc / Fountain / txt (pelo lançador e pelo projeto) e exportar PDF.
const { chromium } = require('playwright');
const assert = require('assert');
const fs = require('fs');
const path = require('path');
const base = 'http://127.0.0.1:8792';
const fx = (n) => path.join(__dirname, 'fixtures', n);
(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1360, height: 860 }, acceptDownloads: true });
  await page.addInitScript(() => { try { localStorage.setItem('sf.tour', 'done'); } catch {} });
  const errors = [];
  page.on('pageerror', (e) => errors.push('pageerror: ' + e.message));
  const api = async (data) => (await (await page.request.post(base + '/api', { data })).json());
  const entries = async () => (await api({ op: 'snapshot' })).snapshot.entries.filter((e) => !e.deleted);
  const until = async (fn) => { for (let i = 0; i < 40; i++) { if (await fn()) return; await page.waitForTimeout(100); } throw new Error('condição não cumprida: ' + fn); };
  const tab = (name) => page.click(`.rail .tab[aria-label="${name}"]`);

  // ---- 1. a partir do lançador: ficheiro .starc cria um projeto novo ----
  await page.goto(base + '/');
  await page.waitForSelector('.launcher');
  await page.setInputFiles('input[aria-label="Importar ficheiro para um projeto novo"]', fx('projeto.starc'));
  await page.waitForSelector('.import-box');
  await page.waitForSelector('.import-scripts li');
  assert.strictEqual(await page.locator('.import-scripts li').count(), 2);
  const dlg = await page.textContent('.import-box');
  assert.ok(dlg.includes('Projeto Starc') && dlg.includes('Mar&é') && dlg.includes('Tiras'), dlg);
  assert.ok(dlg.includes('1 personagem') && dlg.includes('1 local') && dlg.includes('1 nota') && dlg.includes('1 imagem'), dlg);
  assert.ok(dlg.includes('mapas mentais'), 'avisa o que não é importado');
  assert.strictEqual(await page.textContent('.topbar .project-name'), 'projeto');

  // desmarcar a BD: só o filme entra
  await page.uncheck('.import-scripts li:nth-child(2) input');
  await page.click('.import-foot .btn.primary');
  await page.waitForSelector('.import-done');
  const done = await page.textContent('.import-done');
  assert.ok(done.includes('1 guião') && done.includes('2 personagens novas') && done.includes('2 locais novos'), done);
  let es = await entries();
  assert.strictEqual(es.filter((e) => e.entity.entity === 'script').length, 1);
  // Maria (do Starc) e Zé (só do guião); Cais (do Starc) e Tasca (do cabeçalho)
  const names = (kind) => es.filter((e) => e.entity.entity === kind).map((e) => e.entity.name).sort();
  assert.deepStrictEqual(names('character'), ['Maria', 'Zé']);
  assert.deepStrictEqual(names('location'), ['Cais', 'Tasca']);
  await page.click('.import-foot button:has-text("Abrir guião")');
  await page.waitForSelector('.import-box', { state: 'detached' });
  await page.waitForSelector('.script-doc .mention');
  const mentions = await page.locator('.script-doc .mention').allTextContents();
  assert.ok(mentions.some((m) => m.includes('Maria')) && mentions.some((m) => m.includes('Zé')) && mentions.some((m) => m.includes('Cais')), mentions.join('|'));
  console.log('starc pelo lançador OK');

  // as fichas trazem descrição e foto
  await tab('Personagens');
  await page.click('.entity:has-text("Maria")');
  await page.waitForFunction(() => [...document.querySelectorAll('.sheet textarea')].some((t) => t.value.includes('Capitã do cais')));
  await page.waitForFunction(() => document.querySelectorAll('.gallery img').length >= 1);
  await page.waitForSelector('.appears');
  // renomear a ficha muda o guião importado: só há IDs
  await page.fill('.sheet-head .name-input', 'Maria José');
  await page.keyboard.press('Enter');
  await tab('Guião');
  await page.waitForFunction(() => [...document.querySelectorAll('.script-doc .mention')].some((m) => m.textContent.includes('Maria José')));
  console.log('fichas e renomear OK');

  // ---- 2. a partir do projeto aberto: Fountain, e um só Desfazer reverte ----
  const before = (await entries()).length;
  await page.click('.topbar button:has-text("Importar")');
  await page.waitForSelector('.import-box');
  await page.setInputFiles('input[aria-label="Ficheiro a importar"]', fx('mare.fountain'));
  await page.waitForSelector('.import-scripts li');
  const fd = await page.textContent('.import-box');
  assert.ok(fd.includes('Fountain') && fd.includes('Maré') && fd.includes('2 unidades'), fd);
  // Fountain só permite filme/série
  assert.deepStrictEqual(await page.locator('select[aria-label="Tipo de guião"] option').allTextContents(), ['Filme', 'Série']);
  await page.selectOption('select[aria-label="Tipo de guião"]', 'series');
  await page.click('.import-foot .btn.primary');
  await page.waitForSelector('.import-done');
  es = await entries();
  const mare = es.find((e) => e.entity.entity === 'script' && e.entity.name === 'Maré');
  assert.ok(mare && mare.entity.kind === 'series', 'o tipo escolhido aplica-se');
  // "Ana" e "Rui" são novas; "Tasca" já existia e é reutilizada
  assert.ok(es.some((e) => e.entity.entity === 'character' && e.entity.name === 'Ana'));
  assert.strictEqual(es.filter((e) => e.entity.entity === 'location' && e.entity.name === 'Tasca').length, 1);
  await page.click('.import-foot button:has-text("Fechar")');
  await page.click('.topbar .btn:has-text("Desfazer")');
  await until(async () => (await entries()).length === before);
  es = await entries();
  assert.strictEqual(es.length, before, 'um só Desfazer reverte a importação inteira');
  assert.ok(!es.some((e) => e.entity.entity === 'script' && e.entity.name === 'Maré'));
  await page.click('.topbar .btn:has-text("Refazer")');
  await until(async () => (await entries()).some((e) => e.entity.entity === 'script' && e.entity.name === 'Maré'));
  console.log('fountain + desfazer OK');

  // ---- 3. txt simples e erros ----
  await page.click('.topbar button:has-text("Importar")');
  await page.setInputFiles('input[aria-label="Ficheiro a importar"]', fx('ideias.txt'));
  await page.waitForSelector('.import-scripts li');
  await page.selectOption('select[aria-label="Tipo de guião"]', 'comic');
  await page.click('.import-foot .btn.primary');
  await page.waitForSelector('.import-done');
  es = await entries();
  const txt = es.find((e) => e.entity.entity === 'script' && e.entity.name === 'ideias');
  assert.strictEqual(txt.entity.kind, 'comic');
  assert.deepStrictEqual(txt.entity.units[0].blocks.map((b) => b.kind), ['panel', 'panel']);
  await page.click('.import-foot button:has-text("Fechar")');

  await page.click('.topbar button:has-text("Importar")');
  await page.setInputFiles('input[aria-label="Ficheiro a importar"]', fx('falso.starc'));
  await page.waitForSelector('.import-box [role=alert]');
  assert.ok((await page.textContent('.import-box [role=alert]')).includes('SQLite'));
  await page.keyboard.press('Escape');
  await page.waitForSelector('.import-box', { state: 'detached' });
  console.log('txt e erros OK');

  // ---- 4. exportar PDF ----
  await tab('Guião');
  await page.waitForSelector('button:has-text("Exportar PDF")');
  const [dl] = await Promise.all([page.waitForEvent('download'), page.click('button:has-text("Exportar PDF")')]);
  const file = await dl.path();
  const bytes = fs.readFileSync(file);
  assert.ok(bytes.subarray(0, 8).toString() === '%PDF-1.4', 'é um PDF');
  assert.strictEqual(dl.suggestedFilename(), 'Mar&é.pdf');
  assert.ok(bytes.toString('latin1').includes('MARIA JOS'), 'o PDF usa o nome atual da ficha (renomeada), em maiúsculas');
  console.log('pdf OK', dl.suggestedFilename(), bytes.length, 'bytes');

  assert.deepStrictEqual(errors, []);
  await browser.close();
  console.log('E2E7 OK');
})().catch((e) => { console.error(e); process.exit(1); });
