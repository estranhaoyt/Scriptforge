// Tradução da interface: mudar para inglês nas definições, ver os ecrãs principais em inglês, e voltar ao português.
// Porta 8797, projeto novo.
const { chromium } = require('playwright');
const assert = require('assert');
const base = 'http://127.0.0.1:8797';

(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1360, height: 860 } });
  await page.addInitScript(() => { try { localStorage.setItem('sf.tour', 'done'); } catch {} });
  const errors = [];
  page.on('pageerror', (e) => errors.push('pageerror: ' + e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push('console: ' + m.text()));
  const api = async (data) => (await page.request.post(base + '/api', { data })).json();
  const until = async (fn, what = '') => { for (let i = 0; i < 60; i++) { if (await fn()) return; await page.waitForTimeout(100); } throw new Error('condição não cumprida ' + what); };
  const reset = async () => { const d = await api({ op: 'settings_defaults' }); assert.ok((await api({ op: 'settings_set', settings: d.data })).ok); };
  const bodyText = async () => page.locator('body').innerText();

  await reset();
  await page.goto(base + '/');
  await page.waitForSelector('.topbar');

  // português por omissão
  assert.match(await page.locator('.rail').innerText(), /Personagens/);

  // ---- mudar para inglês ----
  await page.click('.topbar button:has-text("Definições")');
  const dlgPt = page.locator('[role=dialog][aria-label="Definições"]');
  await dlgPt.waitFor();
  await dlgPt.locator('select').first().selectOption('en');
  await dlgPt.locator('button:has-text("Guardar")').click();
  await until(async () => (await page.locator('.rail').innerText()).includes('Characters'), 'separadores em inglês');
  const topbar = (await page.locator('.rail').innerText()) + '\n' + (await page.locator('.topbar').innerText());
  for (const w of ['Script', 'Board', 'Characters', 'Locations', 'Notes', 'Mind map', 'Presentations', 'Statistics', 'Trash', 'Settings', 'Undo', 'Redo']) assert.ok(topbar.includes(w), 'falta «' + w + '» na barra: ' + topbar.replace(/\n/g, ' | '));
  for (const w of ['Personagens', 'Locais', 'Apresentações', 'Estatísticas', 'Lixo', 'Definições', 'Desfazer']) assert.ok(!topbar.includes(w), 'português na barra: ' + w);
  assert.strictEqual((await api({ op: 'app_state' })).data.settings.ui_language, 'en', 'a língua ficou gravada');

  // separadores principais em inglês
  await page.click('.rail button:has-text("Characters")');
  await until(async () => /No characters yet|New character|Search characters/.test(await bodyText()), 'personagens em inglês');
  assert.ok(!/Ainda não há personagens|Procurar personagens/.test(await bodyText()));
  await page.click('.rail button:has-text("Statistics")');
  await until(async () => /Project summary|Create a script to see the counts here/.test(await bodyText()), 'estatísticas em inglês');
  await page.click('.rail button:has-text("Trash")');
  await until(async () => /The trash is empty\./.test(await bodyText()), 'lixo em inglês');
  await page.click('.rail button:has-text("Mind map")');
  await until(async () => /Maps|No maps yet/.test(await bodyText()), 'mapa em inglês');
  await page.click('.rail button:has-text("Presentations")');
  await until(async () => /No presentations yet|New presentation/.test(await bodyText()), 'apresentações em inglês');

  // ecrã de definições e tutorial em inglês
  await page.click('.topbar button:has-text("Settings")');
  const dlgEn = page.locator('[role=dialog][aria-label="Settings"]');
  await dlgEn.waitFor();
  const dtxt = await dlgEn.innerText();
  for (const w of ['General', 'Script types', 'Interface language', 'Save', 'Cancel']) assert.ok(dtxt.includes(w), 'definições sem «' + w + '»');
  await dlgEn.locator('.settings-tab:has-text("Script types")').click();
  await dlgEn.locator('button[role=tab]:has-text("Comic")').click();
  const comic = await dlgEn.innerText();
  for (const w of ['Panel', 'Caption', 'Thought']) assert.ok(comic.includes(w), 'nome de bloco em inglês: ' + w);
  assert.ok(!comic.includes('Vinheta') && !comic.includes('Legenda'), 'nomes de blocos ainda em português');
  await dlgEn.locator('button:has-text("Cancel")').click();
  await page.click('.topbar button:has-text("Tutorial")');
  await until(async () => /step 1 of/i.test(await bodyText()), 'tutorial em inglês');
  assert.match(await bodyText(), /Welcome to ScriptForge/);
  await page.click('button:has-text("Exit the tutorial")');

  // criar um guião em inglês: unidade e nomes por omissão também ficam em inglês
  await page.click('.rail button:has-text("Script")');
  await until(async () => /New script|You have no scripts yet|Create script/.test(await bodyText()), 'ecrã do guião em inglês');
  assert.ok(!/Ainda não tens nenhum guião/.test(await bodyText()));
  await page.getByPlaceholder('My first script').fill('Teste EN');
  await page.locator('select').filter({ has: page.locator('option:has-text("Comic")') }).first().selectOption('comic');
  await page.click('button:has-text("Create script")');
  await until(async () => /Page 1/.test(await bodyText()), 'primeira unidade em inglês («Page 1»)');
  assert.ok(!/Página 1/.test(await bodyText()), 'unidade em português');
  const unitTitle = await page.locator('.scene-list .t, .scene-row .t').first().innerText().catch(() => '');
  const snap = (await api({ op: 'snapshot' })).snapshot.entries.find((e) => e.entity?.entity === 'script' || e.entity === 'script');
  // aviso de vinhetas a mais numa página de BD (o limite vem das definições do tipo de guião)
  const scrEntry = (await api({ op: 'snapshot' })).snapshot.entries.find((e) => !e.deleted && e.entity.entity === 'script' && e.entity.name === 'Teste EN');
  const mk = (i) => ({ id: '00000000-0000-4000-8000-' + String(i).padStart(12, '0'), kind: 'panel', content: [{ type: 'text', text: 'Vinheta ' + i }] });
  const put = await api({ op: 'dispatch', command: { cmd: 'set_blocks', script: scrEntry.id, unit: scrEntry.entity.units[0].id, blocks: [1, 2, 3, 4, 5, 6, 7].map(mk) } });
  assert.ok(put.ok, JSON.stringify(put).slice(0, 300));
  await until(async () => (await page.locator('.panel-flag').count()) === 1, 'aviso de vinhetas a mais');
  assert.strictEqual((await page.locator('.panel-flag').innerText()).trim(), '7/6');
  assert.match(await page.locator('.panel-flag').getAttribute('title'), /7 panels; above the limit of 6 per page/);
  const st = (await api({ op: 'app_state' })).data.settings;
  st.kinds.comic = { ...st.kinds.comic, panels_per_page: 8 };
  assert.ok((await api({ op: 'settings_set', settings: st })).ok);
  await page.reload();
  await page.waitForSelector('.rail');
  await page.click('.rail button:has-text("Script")');
  await until(async () => /Page 1/.test(await bodyText()), 'guião recarregado');
  assert.strictEqual(await page.locator('.panel-flag').count(), 0, 'o aviso sai quando o limite sobe');
  await page.click('.rail button:has-text("Board")');
  await until(async () => /Page 1|cards|Cards|Timeline/.test(await bodyText()), 'quadro em inglês');
  assert.ok(!/Cartões|Linha do tempo/.test(await bodyText()), 'quadro ainda em português');
  await page.click('.rail button:has-text("Statistics")');
  await until(async () => /who speaks most/i.test(await bodyText()), 'estatísticas com guião em inglês');
  assert.ok(!/quem fala mais|locais mais usados/i.test(await bodyText()), 'estatísticas ainda em português');
  await page.click('.rail button:has-text("Script")');

  // ---- voltar ao português ----
  await page.click('.topbar button:has-text("Settings")');
  await dlgEn.waitFor();
  await dlgEn.locator('select').first().selectOption('pt-PT');
  await dlgEn.locator('button:has-text("Save")').click();
  await until(async () => (await page.locator('.rail').innerText()).includes('Personagens'), 'separadores de volta ao português');
  assert.ok(!(await page.locator('.rail').innerText()).includes('Characters'));
  assert.strictEqual((await api({ op: 'app_state' })).data.settings.ui_language, 'pt-PT');

  await reset();
  assert.deepStrictEqual(errors, [], 'erros no browser: ' + errors.join(' | '));
  await browser.close();
  console.log('e2e11 OK');
})().catch(async (e) => {
  console.error(e);
  try { const d = await (await fetch(base + '/api', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ op: 'settings_defaults' }) })).json(); await fetch(base + '/api', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ op: 'settings_set', settings: d.data }) }); } catch {}
  process.exit(1);
});
