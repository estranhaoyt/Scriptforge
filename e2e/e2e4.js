// Fase 2: tudo o que se cria fica disponível em todos os separadores (guião, fichas, mapa mental, lixo).
const { chromium } = require('playwright');
const assert = require('assert');
const base = 'http://127.0.0.1:8789';
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==', 'base64');
(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1360, height: 860 } });
  await page.addInitScript(() => { try { localStorage.setItem('sf.tour', 'done'); } catch {} });
  const errors = [];
  page.on('pageerror', (e) => errors.push('pageerror: ' + e.message));
  const api = async (data) => (await (await page.request.post(base + '/api', { data })).json());
  const tab = (name) => page.click(`.rail .tab[aria-label="${name}"]`);
  const doc = () => page.textContent('.script-doc');
  const mmText = () => page.textContent('.mm-canvas svg');
  await page.goto(base + '/');
  await page.waitForSelector('text=Ainda não tens nenhum guião');

  // ---- guião com uma personagem e um local, ambos por @ ----
  await page.fill('input[placeholder="O meu primeiro guião"]', 'A Praia');
  await page.click('button:has-text("Criar guião")');
  await page.waitForSelector('.script-doc');
  await page.click('.script-doc h2[data-scene]');
  await page.keyboard.press('End');
  await page.keyboard.press('Enter');
  await page.keyboard.type('int. ');
  await page.keyboard.type('@Praia');
  await page.waitForSelector('.sug-item.create:has-text("local")');
  await page.click('.sug-item.create:has-text("local")');
  await page.waitForSelector('.script-doc .mention.loc');
  await page.keyboard.type('- noite');
  await page.keyboard.press('Enter');
  await page.keyboard.press('Enter');
  await page.keyboard.press('Tab');
  await page.keyboard.type('@Maria');
  await page.waitForSelector('.sug-item.create:has-text("personagem")');
  await page.click('.sug-item.create:has-text("personagem")');
  await page.waitForSelector('.script-doc .mention:not(.loc)');
  await page.waitForTimeout(900);
  console.log('guião:', (await doc()).trim().slice(0, 60));

  // ---- fichas: local com descrição e imagem, nota ----
  await tab('Locais');
  await page.waitForSelector('.name-input');
  assert.strictEqual(await page.inputValue('.name-input'), 'Praia');
  await page.fill('textarea', 'Areia fria, farol ao fundo.');
  await page.click('.name-input'); // tira o foco
  await page.setInputFiles('.gallery-section input[type=file]', { name: 'praia.png', mimeType: 'image/png', buffer: PNG });
  await page.waitForSelector('.gallery .thumb img');
  await page.waitForFunction(() => document.querySelector('.name-input') && document.querySelectorAll('.gallery .thumb').length === 1);
  await tab('Notas');
  await page.click('.empty-state button:has-text("Nova nota")');
  await page.fill('.name-input', 'Regras do mundo');
  await page.keyboard.press('Enter');
  await page.waitForFunction(() => document.querySelector('.entity-list')?.textContent.includes('Regras do mundo'));
  console.log('fichas OK');

  // ---- mapa mental: personagens, locais, notas e ideias livres no mesmo mapa ----
  await tab('Mapa mental');
  await page.click('.empty-state button:has-text("Novo mapa")');
  await page.waitForSelector('.mm-canvas svg');
  for (const n of ['Maria', 'Praia', 'Regras do mundo']) await page.click(`.pal-item:has-text("${n}")`);
  await page.waitForFunction(() => document.querySelectorAll('.mm-node').length === 3);
  await page.click('button:has-text("+ Ideia")');
  await page.waitForFunction(() => document.querySelectorAll('.mm-node').length === 4);
  await page.fill('.mm-inspector textarea', 'Capitão do farol');
  await page.click('.mm-canvas svg', { position: { x: 5, y: 5 } }); // blur grava
  await page.waitForFunction(() => document.querySelector('.mm-canvas svg').textContent.includes('Capitão do farol'));

  const node = (t) => page.locator('.mm-node', { hasText: t }).first();
  // leva cada nó para um canto livre do ecrã: pega-se no canto do cartão, que nunca fica tapado por outro
  async function dragNodeTo(t, x, y) {
    const b = await node(t).locator('.card').boundingBox();
    const gx = b.x + 12, gy = b.y + 10;
    await page.mouse.move(gx, gy);
    await page.mouse.down();
    await page.mouse.move((gx + x - b.width / 2 + 12) / 2, (gy + y - b.height / 2 + 10) / 2, { steps: 4 });
    await page.mouse.move(x - b.width / 2 + 12, y - b.height / 2 + 10, { steps: 4 });
    await page.mouse.up();
  }
  let before = (await api({ op: 'snapshot' })).snapshot.entries.find((e) => e.entity.entity === 'mind_map').entity.nodes.map((n) => [n.x, n.y]);
  await dragNodeTo('Maria', 520, 260);
  await dragNodeTo('Praia', 700, 730);
  await dragNodeTo('Regras do', 980, 260);
  await page.waitForTimeout(300);
  let snap = (await api({ op: 'snapshot' })).snapshot;
  let m = snap.entries.find((e) => e.entity.entity === 'mind_map').entity;
  const maria = snap.entries.find((e) => e.entity.entity === 'character');
  const mn = m.nodes.find((n) => n.target.entity === maria.id);
  console.log('nó Maria em', mn.x, mn.y);
  const i0 = m.nodes.findIndex((n) => n.target.entity === maria.id);
  assert.ok(Math.abs(mn.x - before[i0][0]) + Math.abs(mn.y - before[i0][1]) > 40, 'arrastar o nó não o moveu');

  // ligar Maria -> Praia arrastando o círculo
  await node('Maria').locator('.card').click();
  const h = await node('Maria').locator('.handle').boundingBox();
  const target = await node('Praia').locator('.card').boundingBox();
  await page.mouse.move(h.x + h.width / 2, h.y + h.height / 2);
  await page.mouse.down();
  await page.mouse.move(target.x + 40, target.y + 30, { steps: 8 });
  await page.mouse.up();
  await page.waitForSelector('.mm-edge');
  await page.fill('.mm-inspector input:not([type=checkbox])', 'passeia em');
  await page.keyboard.press('Enter');
  await page.waitForFunction(() => document.querySelector('.edge-label')?.textContent.includes('passeia em'));
  m = (await api({ op: 'snapshot' })).snapshot.entries.find((e) => e.entity.entity === 'mind_map').entity;
  assert.strictEqual(m.edges.length, 1);
  assert.strictEqual(m.edges[0].label, 'passeia em');
  console.log('ligação OK');

  await page.screenshot({ path: 'shot-mm.png' });
  // promover a ideia livre a personagem: passa a existir em todo o projeto
  await node('Capitão do farol').locator('.card').click();
  await page.click('.mm-inspector button:has-text("Personagem")');
  await page.waitForFunction(() => document.querySelector('.mm-canvas svg').textContent.includes('Personagem') && !document.querySelector('.mm-canvas svg').textContent.includes('Ideia'));
  await tab('Personagens');
  await page.waitForFunction(() => document.querySelector('.entity-list').textContent.includes('Capitão do farol'));
  console.log('promoção OK');

  // ---- aceitação: renomear a Maria atualiza guião, mapa e painel ----
  await page.click('.entity:has-text("Maria")');
  await page.fill('.name-input', 'Maria José');
  await page.keyboard.press('Enter');
  await page.waitForFunction(() => document.querySelector('.sheet-head .name-input').value === 'Maria José');
  await page.waitForSelector('.appears .chip.map'); // aparece em: mapa mental
  await tab('Guião');
  await page.waitForFunction(() => document.querySelector('.script-doc').textContent.includes('Maria José'));
  await page.click('.script-doc .mention:not(.loc)');
  await page.waitForSelector('.peek h3:has-text("Maria José")');
  await page.keyboard.press('Escape');
  await tab('Mapa mental');
  await page.waitForFunction(() => document.querySelector('.mm-canvas svg').textContent.includes('Maria José'));
  console.log('renomear em todo o lado OK');

  // ---- lixo: apagar o local deixa "em falta" no guião e no mapa; restaurar repõe ----
  await tab('Locais');
  await page.click('button:has-text("Mover para o lixo")');
  await tab('Guião');
  await page.waitForSelector('.script-doc .mention.missing');
  await tab('Mapa mental');
  await page.waitForSelector('.mm-node.missing');
  await tab('Lixo');
  await page.waitForSelector('.trash-list li:has-text("Praia")');
  await page.click('.trash-list li:has-text("Praia") button:has-text("Restaurar")');
  await tab('Mapa mental');
  await page.waitForFunction(() => !document.querySelector('.mm-node.missing'));
  await tab('Guião');
  await page.waitForFunction(() => !document.querySelector('.script-doc .mention.missing'));
  console.log('lixo OK');

  // ---- undo do projeto: desfaz o restauro, depois refaz ----
  await page.click('.script-doc');
  await page.keyboard.press('Control+z');
  await page.waitForSelector('.script-doc .mention.missing');
  await page.keyboard.press('Control+Shift+z');
  await page.waitForFunction(() => !document.querySelector('.script-doc .mention.missing'));
  console.log('undo OK');

  // ---- purge: só do lixo, e as referências ficam em falta ----
  await tab('Locais');
  await page.click('button:has-text("Mover para o lixo")');
  await tab('Lixo');
  page.once('dialog', (d) => d.accept());
  await page.click('.trash-list li:has-text("Praia") button:has-text("Apagar para sempre")');
  await page.waitForFunction(() => !document.querySelector('.trash-list li')?.textContent.includes('Praia'));
  await tab('Guião');
  await page.waitForSelector('.script-doc .mention.missing');

  assert.deepStrictEqual(errors, []);
  await browser.close();
  console.log('E2E4 OK');
})().catch((e) => { console.error(e); process.exit(1); });
