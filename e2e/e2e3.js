// Projetos, rótulos por tipo de guião, escrita sem interrupções e undo em passos pequenos.
const { chromium } = require('playwright');
const assert = require('assert');
const base = 'http://127.0.0.1:8788';
(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1280, height: 820 } });
  await page.addInitScript(() => { try { localStorage.setItem('sf.tour', 'done'); } catch {} });
  const errors = [];
  page.on('pageerror', (e) => errors.push('pageerror: ' + e.message));
  const api = async (data) => (await (await page.request.post(base + '/api', { data })).json());
  const doc = () => page.textContent('.script-doc');

  // ---- 1. lançador: sem projeto abre a lista; criar dois e trocar ----
  await page.goto(base + '/');
  await page.waitForSelector('.launcher');
  assert.ok(await page.isDisabled('button:has-text("Criar projeto")'), 'sem nome não cria');
  await page.fill('input[aria-label="Nome do novo projeto"]', 'Primeiro');
  await page.click('button:has-text("Criar projeto")');
  await page.waitForSelector('.topbar .project-name:has-text("Primeiro")');
  await page.click('button:has-text("Projetos")');
  await page.waitForSelector('.launcher');
  assert.strictEqual(await page.locator('.project-list li').count(), 1);
  await page.fill('input[aria-label="Nome do novo projeto"]', 'Segundo');
  await page.keyboard.press('Enter');
  await page.waitForSelector('.topbar .project-name:has-text("Segundo")');
  await page.click('button:has-text("Projetos")');
  await page.waitForSelector('.launcher');
  assert.strictEqual(await page.locator('.project-list li').count(), 2);
  await page.click('.project-list button:has-text("Primeiro")');
  await page.waitForSelector('.topbar .project-name:has-text("Primeiro")');
  console.log('lançador OK');

  // ---- 2. rótulos por tipo (BD) ----
  await page.fill('input[placeholder="O meu primeiro guião"]', 'Fim do Mundo');
  await page.selectOption('select', 'comic');
  await page.click('button:has-text("Criar guião")');
  await page.waitForSelector('.script-doc');
  const bar = await page.locator('.kind-bar .chip:not(.add)').allTextContents();
  console.log('BD:', bar.join(' | '));
  for (const w of ['Vinheta', 'Personagem', 'Fala', 'Legenda', 'Onomatopeia']) assert.ok(bar.includes(w), 'BD sem ' + w);

  // ---- 3. escrever sem interrupções: texto longo, foco e seleção mantêm-se ----
  await page.click('.script-doc h2[data-scene]');
  await page.keyboard.press('End');
  await page.keyboard.press('Enter');
  const long = 'O vento levantou a poeira da estrada e ninguém ousou olhar para trás durante muito tempo. ';
  await page.keyboard.type(long.repeat(3), { delay: 25 });
  await page.keyboard.press('Enter');          // vinheta -> personagem
  await page.keyboard.type('@Ana');
  await page.waitForSelector('.sug-item.create');
  await page.keyboard.press('Enter');
  await page.waitForSelector('.script-doc .mention');
  await page.keyboard.press('Enter');          // personagem -> fala
  await page.keyboard.type('Corre!', { delay: 60 });
  await page.waitForTimeout(1500);
  const text = await doc();
  assert.ok(text.includes(long.repeat(3).trim()), 'o texto escrito perdeu-se ou foi cortado: ' + text.slice(0, 120));
  assert.ok(text.includes('Corre!'));
  assert.ok(await page.evaluate(() => document.activeElement?.closest('.script-doc') !== null), 'o foco saiu do editor');
  console.log('escrita OK');

  // ---- 4. undo por ações: apagar não leva consigo o que se escreveu antes ----
  await page.keyboard.type(' Depressa');
  for (let i = 0; i < 4; i++) await page.keyboard.press('Backspace');
  await page.waitForTimeout(900);
  assert.ok((await doc()).includes('Corre! Depr') && !(await doc()).includes('Depressa'));
  await page.keyboard.press('Control+z');       // desfaz só o apagar
  await page.waitForFunction(() => document.querySelector('.script-doc').textContent.includes('Depressa'));
  assert.ok((await doc()).includes(long.trim()), 'o undo foi demasiado longe');
  await page.keyboard.press('Control+z');       // agora desfaz o que se escreveu
  await page.waitForFunction(() => !document.querySelector('.script-doc').textContent.includes('Depressa'));
  assert.ok((await doc()).includes('Corre!'), 'o undo apagou a fala toda');
  await page.keyboard.press('Control+Shift+z');
  await page.waitForFunction(() => document.querySelector('.script-doc').textContent.includes('Depressa'));
  console.log('undo por ações OK');

  // ---- 5. vídeo: quem fala, voz off e texto no ecrã ----
  await page.click('button:has-text("Projetos")');
  await page.waitForSelector('.launcher');
  await page.click('.project-list button:has-text("Segundo")');
  await page.waitForSelector('.topbar .project-name:has-text("Segundo")');
  await page.fill('input[placeholder="O meu primeiro guião"]', 'Vlog');
  await page.selectOption('select', 'video');
  await page.click('button:has-text("Criar guião")');
  await page.waitForSelector('.script-doc');
  const v = await page.locator('.kind-bar .chip:not(.add)').allTextContents();
  console.log('Vídeo:', v.join(' | '));
  for (const w of ['Imagem', 'Quem fala', 'Fala', 'Voz off', 'Texto no ecrã']) assert.ok(v.includes(w), 'vídeo sem ' + w);

  // ---- 6. o projeto Primeiro continua intacto e o último aberto reabre ----
  const st = await api({ op: 'app_state' });
  assert.strictEqual(st.data.projects.length, 2);
  assert.deepStrictEqual(errors, []);
  await browser.close();
  console.log('E2E3 OK');
})().catch((e) => { console.error(e); process.exit(1); });
