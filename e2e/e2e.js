const { chromium } = require('playwright');
const assert = require('assert');
(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1280, height: 820 }, deviceScaleFactor: 1 });
  await page.addInitScript(() => { try { localStorage.setItem('sf.tour', 'done'); } catch {} });
  const errors = [];
  page.on('pageerror', e => errors.push('pageerror: ' + e.message));
  await page.goto('http://127.0.0.1:8787/');
  await page.waitForSelector('text=Ainda não tens nenhum guião');

  // criar guião
  await page.fill('input[placeholder="O meu primeiro guião"]', 'O Regresso');
  await page.click('button:has-text("Criar guião")');
  await page.waitForSelector('.script-doc');

  // escrever: o título da cena abre o documento; Enter cria o primeiro bloco (cena)
  await page.click('.script-doc h2[data-scene]');
  await page.keyboard.press('End');
  await page.keyboard.press('Enter');
  await page.keyboard.type('int. casa - dia');
  await page.keyboard.press('Enter');             // heading -> action
  await page.keyboard.type('A chuva bate na janela.');
  await page.keyboard.press('Enter');             // action -> action
  await page.keyboard.press('Tab');               // -> character
  await page.keyboard.type('@Maria');
  await page.waitForSelector('.sug-item.create');
  await page.keyboard.press('Enter');             // cria + insere
  await page.waitForSelector('.script-doc .mention');
  await page.keyboard.press('Enter');             // character -> dialogue
  await page.keyboard.type('Cheguei finalmente.');
  await page.waitForTimeout(1000);                // autosave

  let snap = await (await page.request.post('http://127.0.0.1:8787/api', { data: { op: 'snapshot' } })).json();
  const script = snap.snapshot.entries.find(e => e.entity.entity === 'script');
  const kinds = script.entity.units[0].blocks.map(b => b.kind);
  console.log('block kinds:', kinds.join(','));
  assert.deepStrictEqual(kinds, ['heading', 'action', 'character', 'dialogue']);
  const maria = snap.snapshot.entries.find(e => e.entity.entity === 'character');
  assert.strictEqual(maria.entity.name, 'Maria');
  assert.deepStrictEqual(script.entity.units[0].blocks[2].content, [{ type: 'ref', target: maria.id }]);
  await page.screenshot({ path: 'shot-editor.png' });

  // ---- editor contínuo: segunda cena no mesmo documento (Ctrl+Enter) ----
  await page.keyboard.press('Control+Enter');
  await page.keyboard.type('Zeca ');
  await page.waitForTimeout(1000);
  assert.strictEqual(await page.locator('.script-doc h2[data-scene]').count(), 2);
  snap = await (await page.request.post('http://127.0.0.1:8787/api', { data: { op: 'snapshot' } })).json();
  assert.strictEqual(snap.snapshot.entries.find(e => e.entity.entity === 'script').entity.units.length, 2);
  assert.ok((await page.locator('.scenes li').count()) === 2);

  // ---- histórico único: Ctrl+Z desfaz texto (o último bloco gravado), Ctrl+Shift+Z refaz ----
  const doc = () => page.textContent('.script-doc');
  assert.ok((await doc()).includes('Zeca'));
  await page.keyboard.press('Control+z');
  await page.waitForFunction(() => !document.querySelector('.script-doc').textContent.includes('Zeca'));
  assert.ok((await doc()).includes('Cheguei finalmente.'));       // o resto não se perdeu
  await page.keyboard.press('Control+Shift+z');
  await page.waitForFunction(() => document.querySelector('.script-doc').textContent.includes('Zeca'));
  // desfazer várias vezes e voltar atrás: andar para trás e para a frente
  for (let i = 0; i < 3; i++) await page.keyboard.press('Control+z');
  await page.waitForTimeout(300);
  for (let i = 0; i < 3; i++) await page.keyboard.press('Control+y');
  try {
    await page.waitForFunction(() => document.querySelector('.script-doc').textContent.includes('Zeca'), null, { timeout: 4000 });
  } catch (e) {
    console.log('DEBUG doc:', JSON.stringify(await doc()), 'toasts:', JSON.stringify(await page.locator('.toast').allTextContents()), 'undo/redo disabled:', await page.locator('.topbar .btn').evaluateAll(b => b.map(x => x.disabled)));
    throw e;
  }
  assert.ok((await doc()).includes('Cheguei finalmente.'));
  assert.strictEqual(await page.locator('.script-doc h2[data-scene]').count(), 2);

  // ir às personagens, renomear, galeria
  await page.click('button[aria-label="Personagens"]');
  await page.waitForSelector('.name-input');
  await page.fill('.name-input', 'Maria José');
  await page.press('.name-input', 'Enter');
  await page.waitForFunction(() => document.querySelector('.entity.active')?.textContent.includes('Maria José'));
  // Ctrl+Z fora dos campos desfaz a alteração do projeto (e Ctrl+Shift+Z refaz)
  await page.click('.project-name');
  await page.keyboard.press('Control+z');
  await page.waitForFunction(() => (t => t && t.includes('Maria') && !t.includes('José'))(document.querySelector('.entity.active')?.textContent));
  await page.keyboard.press('Control+Shift+z');
  await page.waitForFunction(() => document.querySelector('.entity.active')?.textContent.includes('Maria José'));
  await page.fill('textarea >> nth=0', 'Professora reformada, voz calma.');
  await page.click('.name-input');
  await page.setInputFiles('.gallery-section:nth-child(1) input[type=file]', ['a.png', 'b.png']);
  await page.waitForSelector('.gallery-section:nth-child(1) .thumb');
  await page.waitForTimeout(800);
  const sn = await (await page.request.post('http://127.0.0.1:8787/api', { data: { op: 'snapshot' } })).json();
  console.log('gallery in model:', JSON.stringify(sn.snapshot.entries.find(e=>e.entity.entity==='character').entity.gallery.map(g=>g.section)));
  await page.screenshot({ path: 'shot-fail.png' });
  assert.strictEqual(await page.locator('.gallery-section:nth-child(1) .thumb').count(), 2);
  await page.setInputFiles('.gallery-section:nth-child(3) input[type=file]', ['c.png']);
  await page.waitForSelector('.gallery-section:nth-child(3) .thumb');
  // a mesma imagem não entra duas vezes na galeria (nem duplica o ficheiro)
  await page.setInputFiles('.gallery-section:nth-child(2) input[type=file]', ['a.png']);
  await page.waitForTimeout(700);
  assert.strictEqual(await page.locator('.gallery-section:nth-child(2) .thumb').count(), 0);
  assert.strictEqual(await page.locator('.thumb').count(), 3);
  await page.waitForSelector('.appears .chip');
  console.log('aparece em:', await page.textContent('.appears .chip'));
  await page.screenshot({ path: 'shot-characters.png' });

  // o nome novo aparece no guião sem tocar no guião (referência por ID)
  await page.click('button[aria-label="Guião"]');
  await page.waitForSelector('.script-doc .mention');
  assert.strictEqual((await page.textContent('.script-doc .mention')).trim(), 'Maria José');

  // peek: clicar na menção abre a ficha rápida
  await page.click('.script-doc .mention');
  await page.waitForSelector('.peek');
  const pk = await page.textContent('.peek');
  const sn2 = await (await page.request.post('http://127.0.0.1:8787/api', { data: { op: 'snapshot' } })).json();
  console.log('PEEK:', pk.slice(0,160), '| MODEL desc:', JSON.stringify(sn2.snapshot.entries.find(e=>e.entity.entity==='character').entity.description));
  assert.ok(pk.includes('Professora reformada'));
  await page.screenshot({ path: 'shot-peek.png' });
  await page.keyboard.press('Escape');

  // exportar fountain
  const [dl] = await Promise.all([page.waitForEvent('download'), page.click('button:has-text("Exportar .fountain")')]);
  const text = require('fs').readFileSync(await dl.path(), 'utf8');
  console.log('--- fountain ---\n' + text);
  assert.ok(text.includes('\nMARIA JOSÉ\nCheguei finalmente.\n'));

  // lixo: a menção passa a "em falta" e o desfazer restaura
  await page.click('button[aria-label="Personagens"]');
  await page.click('button:has-text("Mover para o lixo")');
  await page.click('button[aria-label="Guião"]');
  await page.waitForSelector('.mention.missing');
  await page.click('.toast button:has-text("Desfazer")');
  await page.waitForFunction(() => !document.querySelector('.mention.missing') && document.querySelector('.mention'));

  // persistência: recarregar a página mantém tudo
  await page.reload();
  await page.waitForSelector('.script-doc .mention');
  assert.strictEqual((await page.textContent('.script-doc .mention')).trim(), 'Maria José');

  assert.deepStrictEqual(errors, []);
  console.log('E2E OK');
  await browser.close();
})().catch(async e => { console.error('E2E FAIL:', e.message, (e.stack||'').split('\n').slice(1,3).join(' | ')); process.exit(1); });
