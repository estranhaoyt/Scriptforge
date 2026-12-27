// Fase 3: etiquetas, pesquisa global, quadro de cenas, estatísticas e apresentações.
const { chromium } = require('playwright');
const assert = require('assert');
const crypto = require('crypto');
const base = 'http://127.0.0.1:8791';
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==', 'base64');
const uid = () => crypto.randomUUID();
(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1360, height: 860 } });
  await page.addInitScript(() => { try { localStorage.setItem('sf.tour', 'done'); } catch {} });
  const errors = [];
  page.on('pageerror', (e) => errors.push('pageerror: ' + e.message));
  const api = async (data) => (await (await page.request.post(base + '/api', { data })).json());
  const dispatch = async (command) => { const r = await api({ op: 'dispatch', command }); assert.ok(r.ok, JSON.stringify(r)); return r; };
  const snapshot = async () => (await api({ op: 'snapshot' })).snapshot;
  const tab = (name) => page.click(`.rail .tab[aria-label="${name}"]`);

  // ---- dados: duas personagens, um local, um guião de filme com 3 cenas ----
  const ana = uid(), rui = uid(), cais = uid(), script = uid();
  await dispatch({ cmd: 'create_character', id: ana, name: 'Ana' });
  await dispatch({ cmd: 'create_character', id: rui, name: 'Rui' });
  await dispatch({ cmd: 'create_location', id: cais, name: 'Cais' });
  await dispatch({ cmd: 'create_script', id: script, name: 'Maré', kind: 'film' });
  const t = (text) => ({ type: 'text', text });
  const r = (target) => ({ type: 'ref', target });
  const blk = (kind, ...content) => ({ id: uid(), kind, content });
  const units = [
    { id: uid(), title: 'Chegada', blocks: [blk('heading', t('EXT. '), r(cais), t(' - DIA')), blk('action', t('O vento levanta as velas.')), blk('character', r(ana)), blk('dialogue', t('Chegámos tarde demais para isto tudo.')), blk('character', r(rui)), blk('dialogue', t('Nunca é tarde.'))] },
    { id: uid(), title: 'Discussão', blocks: [blk('heading', t('INT. TASCA - NOITE')), blk('character', r(rui)), blk('dialogue', t('Disseste que voltavas antes do inverno e já cá estamos outra vez.'))] },
    { id: uid(), title: 'Partida', blocks: [blk('heading', t('EXT. '), r(cais), t(' - AMANHECER')), blk('action', t('Silêncio.'))] },
  ];
  await dispatch({ cmd: 'set_units', script, units });

  await page.goto(base + '/');
  await page.waitForSelector('.script-doc');

  // ---- etiquetas: ficha, filtro da lista, pesquisa ----
  await tab('Personagens');
  await page.click('.entity:has-text("Ana")');
  await page.fill('.tag-input', 'Protagonista');
  await page.keyboard.press('Enter');
  try { await page.waitForSelector('.tag-list .tag:has-text("Protagonista")', { timeout: 5000 }); } catch (e) { await page.screenshot({ path: '/tmp/e6.png' }); console.log(await page.evaluate(() => document.querySelector('.sheet')?.innerText)); throw e; }
  await page.click('.entity:has-text("Rui")');
  await page.fill('.tag-input', 'Secundária, Flashback');
  await page.keyboard.press('Enter');
  await page.waitForFunction(() => document.querySelectorAll('.tag-list .tag').length === 2);
  await page.click('.tag.filter:has-text("Protagonista")');
  await page.waitForFunction(() => document.querySelectorAll('.entity-list .entity').length === 1);
  assert.ok((await page.textContent('.entity-list')).includes('Ana'));
  await page.click('.tag.filter:has-text("Protagonista")'); // limpa
  await page.waitForFunction(() => document.querySelectorAll('.entity-list .entity').length === 2);
  console.log('etiquetas OK');

  // ---- pesquisa global: Ctrl+K por nome, por etiqueta e por texto ----
  await page.keyboard.press('Control+k');
  await page.waitForSelector('.search-box');
  await page.keyboard.type('flashback');
  await page.waitForSelector('.search-hit:has-text("Rui")');
  await page.keyboard.press('Enter');
  await page.waitForFunction(() => document.querySelector('.sheet-head .name-input')?.value === 'Rui');
  await page.keyboard.press('Control+k');
  await page.keyboard.type('inverno');
  await page.waitForSelector('.search-hit:has-text("Disseste que voltavas")');
  assert.ok((await page.textContent('.search-hit')).includes('Texto'), 'o texto do guião aparece como Texto');
  await page.keyboard.press('Enter');
  await page.waitForSelector('.script-doc');
  await page.keyboard.press('Control+k');
  await page.keyboard.type('zzzz');
  await page.waitForSelector('.search-box :text("Nada encontrado")');
  await page.keyboard.press('Escape');
  await page.waitForSelector('.search-box', { state: 'detached' });
  console.log('pesquisa OK');

  // ---- quadro de cenas ----
  await tab('Quadro');
  await page.waitForFunction(() => document.querySelectorAll('.scene-card').length === 3);
  assert.ok((await page.textContent('.scene-card')).includes('O vento levanta as velas'), 'o resumo prefere a ação à fala');
  await page.selectOption('select[aria-label="Destacar onde aparece"]', { label: 'Cais' });
  await page.waitForFunction(() => document.querySelectorAll('.scene-card.lit').length === 2 && document.querySelectorAll('.scene-card.dim').length === 1);
  // mover a 3.ª cena para o início
  await page.locator('.scene-card').nth(2).locator('button[aria-label="Mover para trás"]').click({ force: true });
  await page.waitForFunction(() => document.querySelectorAll('.card-title')[1].value === 'Partida');
  await page.locator('.scene-card').nth(1).locator('button[aria-label="Mover para trás"]').click({ force: true });
  await page.waitForFunction(() => document.querySelectorAll('.card-title')[0].value === 'Partida');
  let sn = await snapshot();
  assert.deepStrictEqual(sn.entries.find((e) => e.id === script).entity.units.map((u) => u.title), ['Partida', 'Chegada', 'Discussão']);
  // reordenar por arrastar: Discussão para o início (um passo)
  await page.dragAndDrop('.scene-card:nth-child(3) .card-body', '.scene-card:nth-child(1) .card-body');
  await page.waitForFunction(() => document.querySelectorAll('.card-title')[0].value === 'Discussão');
  await page.keyboard.press('Control+z');
  await page.waitForFunction(() => document.querySelectorAll('.card-title')[0].value === 'Partida');
  await page.click('button:has-text("Linha do tempo")');
  await page.waitForFunction(() => document.querySelectorAll('.seg-bar').length === 3 && document.querySelectorAll('.seg-bar.lit').length === 2);
  await page.click('button:has-text("Cartões")');
  await page.click('button:has-text("+ Cena")');
  await page.waitForFunction(() => document.querySelectorAll('.scene-card').length === 4);
  console.log('quadro OK');

  // ---- estatísticas ----
  await tab('Estatísticas');
  await page.waitForSelector('.bars');
  const bars = await page.locator('.bars').first().locator('li').allTextContents();
  console.log('quem fala:', bars.map((b) => b.replace(/\s+/g, ' ').trim()).join(' | '));
  assert.ok(bars[0].includes('Rui') && bars[0].includes('2 falas'), 'o Rui fala mais (2 falas)');
  assert.ok(bars[1].includes('Ana') && bars[1].includes('1 fala'));
  const places = await page.locator('.bars').nth(1).locator('li').allTextContents();
  assert.ok(places[0].includes('Cais') && places[0].includes('2'), 'o Cais aparece em 2 cenas');
  console.log('estatísticas OK');

  // ---- apresentações ----
  await tab('Apresentações');
  await page.click('.empty-state button:has-text("Nova apresentação")');
  await page.waitForSelector('.slide-frame .slide.title');
  await page.click('button:has-text("+ Slide")');
  await page.waitForFunction(() => document.querySelectorAll('.thumb-slide').length === 2);
  await page.click('.adder-list .pal-item:has-text("Ana")');
  await page.click('.adder-list .pal-item:has-text("Cais")');
  await page.setInputFiles('.adder input[type=file]', { name: 'x.png', mimeType: 'image/png', buffer: PNG }).catch(() => {});
  await page.click('.adder .seg button:has-text("Imagens")');
  await page.setInputFiles('.adder input[type=file]', { name: 'x.png', mimeType: 'image/png', buffer: PNG });
  await page.waitForSelector('.slide-frame .s-image');
  await page.click('.adder .seg button:has-text("Texto")');
  await page.fill('.adder textarea', 'Moodboard do cais');
  await page.click('button:has-text("Adicionar texto")');
  await page.waitForSelector('.slide-frame .s-text');
  assert.strictEqual(await page.locator('.slide-frame .s-entity').count(), 2);
  await page.selectOption('select[aria-label="Disposição"]', 'focus');
  try { await page.waitForSelector('.slide-frame .slide.focus', { timeout: 5000 }); } catch (e) { await page.screenshot({ path: '/tmp/e6b.png' }); console.log(await page.evaluate(() => document.querySelector('.slide-frame')?.outerHTML.slice(0, 600))); throw e; }
  sn = await snapshot();
  const deck = sn.entries.find((e) => e.entity.entity === 'presentation');
  assert.strictEqual(deck.entity.slides.length, 2);
  assert.strictEqual(deck.entity.slides[1].items.length, 4);
  // as fichas refletem-se no slide: renomear a Ana muda o slide
  await dispatch({ cmd: 'rename', id: ana, name: 'Ana Maria' });
  await page.reload();
  await tab('Apresentações');
  await page.waitForSelector('.slide-frame');
  await page.click('.thumb-slide:nth-child(2)');
  await page.waitForFunction(() => document.querySelector('.slide-frame').textContent.includes('Ana Maria'));
  // modo apresentar: setas, contador e Esc
  await page.click('button:has-text("▶ Apresentar")');
  await page.waitForSelector('.present');
  assert.ok((await page.textContent('.present-hud')).includes('2 / 2'));
  await page.keyboard.press('ArrowLeft');
  await page.waitForFunction(() => document.querySelector('.present-hud').textContent.includes('1 / 2'));
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Escape');
  await page.waitForSelector('.present', { state: 'detached' });
  // "aparece em" na personagem; apagar a personagem deixa "em falta" no slide
  await tab('Personagens');
  await page.click('.entity:has-text("Ana Maria")');
  await page.waitForSelector('.appears .chip:has-text("Apresentação")');
  await page.click('button:has-text("Mover para o lixo")');
  await tab('Apresentações');
  await page.waitForSelector('.s-entity.missing');
  // undo do slide
  await tab('Lixo');
  await page.click('.trash-list li:has-text("Ana Maria") button:has-text("Restaurar")');
  await tab('Apresentações');
  await page.waitForFunction(() => !document.querySelector('.s-entity.missing'));
  console.log('apresentações OK');

  assert.deepStrictEqual(errors, []);
  await browser.close();
  console.log('E2E6 OK');
})().catch((e) => { console.error(e); process.exit(1); });
