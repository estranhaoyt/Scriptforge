const { chromium } = require('playwright');
const assert = require('assert');
(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1280, height: 820 } });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  await page.goto('http://127.0.0.1:8787/');
  const title = () => page.textContent('.tour-title');
  const count = () => page.textContent('.tour-count');

  // abre sozinho no primeiro arranque
  await page.waitForSelector('.tour-card');
  assert.strictEqual(await title(), 'Bem-vindo ao ScriptForge');
  await page.screenshot({ path: 'shot-tour-1.png' });
  await page.click('.tour-card button:has-text("Começar")');

  // passo interativo: criar guião (o formulário continua utilizável com o tutorial aberto)
  await page.waitForFunction(() => document.querySelector('.tour-title')?.textContent.includes('primeiro guião'));
  await page.screenshot({ path: 'shot-tour-2.png' });
  await page.fill('input[placeholder="O meu primeiro guião"]', 'Mini');
  await page.click('button:has-text("Criar guião")');
  await page.waitForFunction(() => document.querySelector('.tour-title')?.textContent.includes('diretamente no guião'));

  // escrever: avança sozinho quando há texto
  await page.click('.script-doc h2[data-scene]');
  await page.keyboard.press('End');
  await page.keyboard.press('Enter');
  await page.keyboard.type('int. casa - dia');
  await page.waitForFunction(() => document.querySelector('.tour-title')?.textContent.includes('@'), null, { timeout: 8000 });
  await page.screenshot({ path: 'shot-tour-3.png' });

  // menção
  await page.keyboard.press('Enter');
  await page.keyboard.press('Tab');
  await page.keyboard.press('Tab');
  await page.keyboard.type('@Ana');
  await page.waitForSelector('.sug-item.create');
  await page.keyboard.press('Enter');
  await page.waitForFunction(() => document.querySelector('.tour-title')?.textContent.includes('Ficha rápida'), null, { timeout: 8000 });

  // espreitar
  await page.click('.script-doc .mention');
  await page.waitForFunction(() => document.querySelector('.tour-title')?.textContent.includes('Personagens e galeria'), null, { timeout: 8000 });
  await page.keyboard.press('Escape');

  // abrir Personagens
  await page.click('button[aria-label="Personagens"]');
  await page.waitForFunction(() => document.querySelector('.tour-title')?.textContent.includes('Uma ficha'), null, { timeout: 8000 });
  await page.screenshot({ path: 'shot-tour-4.png' });
  await page.click('.tour-card button:has-text("Seguinte")');

  // locais/notas e mapa mental (informativos)
  await page.waitForFunction(() => document.querySelector('.tour-title')?.textContent.includes('Locais e notas'));
  await page.click('.tour-card button:has-text("Seguinte")');
  await page.waitForFunction(() => document.querySelector('.tour-title')?.textContent.includes('Mapa mental'));
  await page.click('.tour-card button:has-text("Seguinte")');
  await page.waitForFunction(() => document.querySelector('.tour-title')?.textContent.includes('Quadro de cenas'));
  await page.click('.tour-card button:has-text("Seguinte")');
  await page.waitForFunction(() => document.querySelector('.tour-title')?.textContent.includes('Pesquisa e etiquetas'));
  await page.click('.tour-card button:has-text("Seguinte")');

  // desfazer (interativo)
  await page.waitForFunction(() => document.querySelector('.tour-title')?.textContent.includes('Desfazer'));
  await page.click('.topbar .btn:has-text("Desfazer")');
  await page.waitForFunction(() => document.querySelector('.tour-title')?.textContent.includes('Já sabes'), null, { timeout: 8000 });
  assert.strictEqual(await count(), 'Passo 13 de 13');
  await page.click('.tour-card button:has-text("Concluir")');
  await page.waitForSelector('.tour-card', { state: 'detached' });

  // não volta a aparecer, mas pode ser revisto
  await page.reload();
  await page.waitForSelector('.topbar');
  await page.waitForTimeout(600);
  assert.strictEqual(await page.locator('.tour-card').count(), 0);
  await page.click('button:has-text("Tutorial")');
  await page.waitForSelector('.tour-card');
  assert.strictEqual(await title(), 'Bem-vindo ao ScriptForge');
  await page.click('.tour-card button:has-text("Sair do tutorial")');
  await page.waitForSelector('.tour-card', { state: 'detached' });

  assert.deepStrictEqual(errors, []);
  console.log('TOUR OK');
  await browser.close();
})().catch(e => { console.error('TOUR FAIL:', e.message, (e.stack || '').split('\n').slice(1, 3).join(' | ')); process.exit(1); });
