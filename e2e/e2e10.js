// Fase 5b: definições (ecrã, validação, nomes e blocos por tipo), timecode no editor, PDF das definições e Final Draft.
// Porta 8795, projeto novo.
const { chromium } = require('playwright');
const assert = require('assert');
const fs = require('fs');
const path = require('path');
const base = 'http://127.0.0.1:8795';

(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1360, height: 860 }, acceptDownloads: true });
  await page.addInitScript(() => { try { localStorage.setItem('sf.tour', 'done'); } catch {} });
  const errors = [];
  page.on('pageerror', (e) => errors.push('pageerror: ' + e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push('console: ' + m.text()));
  const api = async (data) => (await page.request.post(base + '/api', { data })).json();
  const until = async (fn, what = '') => { for (let i = 0; i < 50; i++) { if (await fn()) return; await page.waitForTimeout(100); } throw new Error('condição não cumprida ' + what); };
  const settingsNow = async () => (await api({ op: 'app_state' })).data.settings;
  const entries = async () => (await api({ op: 'snapshot' })).snapshot.entries.filter((e) => !e.deleted);
  const dlg = page.locator('[role=dialog][aria-label="Definições"]');
  const resetSettings = async () => {
    const d = await api({ op: 'settings_defaults' });
    assert.ok((await api({ op: 'settings_set', settings: d.data })).ok);
  };
  const setNum = async (loc, v) => { await loc.fill(String(v)); await loc.press('Tab'); };

  await resetSettings();
  await page.goto(base + '/');
  await page.waitForSelector('.topbar');

  // ---- 1. abrir, validar e cancelar ----
  await page.click('.topbar button:has-text("Definições")');
  await dlg.waitFor();
  await dlg.locator('.settings-tab:has-text("Tipos de guião")').click();
  await dlg.locator('button[role=tab]:has-text("Filme")').click();
  await setNum(dlg.getByLabel('Palavras por minuto (estimativa de duração)'), 5);
  const save = dlg.locator('button:has-text("Guardar")');
  await save.click();
  await dlg.locator('[role=alert]').waitFor();
  assert.match(await dlg.locator('[role=alert]').innerText(), /Palavras por minuto/);
  assert.strictEqual(await dlg.count(), 1, 'com um valor inválido o ecrã não fecha');
  await dlg.locator('button:has-text("Cancelar")').click();
  assert.strictEqual(await dlg.count(), 0);
  assert.strictEqual((await settingsNow()).kinds.film.reading_wpm, 180, 'cancelar não grava nada');

  // ---- 2. alterar: tipo por omissão, nomes e blocos da dobragem, limite de sílabas, PDF ----
  await page.click('.topbar button:has-text("Definições")');
  await dlg.waitFor();
  assert.strictEqual(await dlg.locator('button:has-text("Guardar")').isDisabled(), true, 'sem alterações não há nada a guardar');
  await dlg.getByLabel('Tipo de guião sugerido ao criar um novo').selectOption('dubbing');
  await dlg.locator('.settings-tab:has-text("Tipos de guião")').click();
  await dlg.locator('button[role=tab]:has-text("Dobragem")').click();
  // na dobragem o timecode vem ligado: aparecem os campos dos fotogramas e do limite
  assert.strictEqual(await dlg.getByLabel('Tempo (timecode) em cada bloco e sílabas por segundo').isChecked(), true);
  assert.ok(await dlg.getByLabel('Fotogramas por segundo').isVisible());
  await dlg.locator('input[aria-label="Nome de Fala"]').fill('Réplica');
  await dlg.locator('input[aria-label="Indicação entra no Tab"]').uncheck();
  await setNum(dlg.getByLabel('Limite de sílabas por segundo'), 8);
  await dlg.locator('.settings-tab:has-text("PDF")').click();
  await dlg.getByLabel('Papel').selectOption('letter');
  await setNum(dlg.getByLabel('Tamanho da letra (8 a 16)'), 14);
  await dlg.locator('button:has-text("Guardar")').click();
  await dlg.waitFor({ state: 'detached' });
  const s = await settingsNow();
  assert.strictEqual(s.default_kind, 'dubbing');
  assert.strictEqual(s.kinds.dubbing.labels.line, 'Réplica');
  assert.deepStrictEqual(s.kinds.dubbing.hidden_blocks, ['direction']);
  assert.strictEqual(s.kinds.dubbing.max_syllables_per_second, 8);
  assert.deepStrictEqual([s.pdf.paper, s.pdf.font_size], ['letter', 14]);

  // ---- 3. um guião de dobragem usa o que foi definido ----
  await page.reload();
  await page.waitForSelector('.topbar');
  if (await page.locator('button:has-text("Novo guião")').count()) await page.click('button:has-text("Novo guião")');
  await page.waitForSelector('.empty-state form select');
  assert.strictEqual(await page.locator('.empty-state form select').inputValue(), 'dubbing', 'o tipo sugerido vem das definições');
  await page.fill('input[placeholder="O meu primeiro guião"]', 'Dobragem 1');
  await page.click('button:has-text("Criar guião")');
  await page.waitForSelector('.script-doc');
  const chips = await page.locator('.kind-bar .chip:not(.add)').allTextContents();
  assert.ok(chips.includes('Réplica') && !chips.includes('Fala'), 'renomeado: ' + chips);
  assert.ok(!chips.includes('Indicação'), 'escondido do Tab: ' + chips);
  assert.ok(chips.includes('Personagem') && chips.includes('Take'));

  await page.click('.script-doc h2[data-scene]');
  await page.keyboard.press('End');
  await page.keyboard.press('Enter');
  await page.locator('.kind-bar .chip:has-text("Personagem")').click();
  await page.keyboard.type('Ana');
  await page.keyboard.press('Enter');           // personagem -> fala
  await page.keyboard.type('Eu não sei o que dizer a esta hora da noite meu Deus.');
  assert.strictEqual(await page.locator('.script-doc [data-block]').last().getAttribute('data-label'), 'Réplica');

  // ---- 4. tempo da fala: aplicar, ver a taxa, recusar o inválido, limpar ----
  const bar = page.locator('.tc-bar');
  await bar.waitFor();
  await bar.getByLabel('Início').fill('00:00:10:00');
  await bar.getByLabel('Início').press('Tab');   // sair do campo aplica o início
  await page.waitForSelector('.script-doc [data-block][data-tc]');
  await bar.getByLabel('Fim').fill('00:00:11:00');
  await bar.getByLabel('Fim').press('Enter');
  await until(async () => /00:00:10:00 → 00:00:11:00/.test((await page.locator('.script-doc [data-block][data-tc]').first().getAttribute('data-tc').catch(() => '')) ?? ''), 'início e fim');
  await page.waitForSelector('.script-doc [data-block][data-fast]');
  const rate = await bar.locator('.tc-rate').innerText();
  assert.match(rate, /síl\/s/);
  assert.match(rate, /acima do limite \(8\)/);
  const tcInApi = async () => {
    const dub = (await entries()).find((e) => e.entity.entity === 'script');
    return dub.entity.units.flatMap((u) => u.blocks).find((b) => b.kind === 'line')?.tc ?? null;
  };
  await until(async () => (await tcInApi())?.end_ms === 11000, 'tc gravado');
  assert.deepStrictEqual(await tcInApi(), { start_ms: 10000, end_ms: 11000 });
  // fim antes do início: erro visível e nada muda
  await bar.getByLabel('Fim').fill('00:00:09:00');
  await bar.getByLabel('Fim').press('Enter');
  assert.match(await bar.locator('[role=alert]').innerText(), /depois do início/);
  await page.waitForTimeout(900);
  assert.deepStrictEqual(await tcInApi(), { start_ms: 10000, end_ms: 11000 });
  await bar.getByLabel('Fim').fill('hoje');
  await bar.getByLabel('Fim').press('Enter');
  assert.match(await bar.locator('[role=alert]').innerText(), /Fim inválido/);
  // um tempo mais folgado já não é assinalado
  await bar.getByLabel('Fim').fill('00:00:15:00');
  await bar.getByLabel('Fim').press('Enter');
  await until(async () => (await page.locator('.script-doc [data-block][data-fast]').count()) === 0, 'sem assinalar');
  // limpar
  await bar.locator('button:has-text("Limpar")').click();
  await until(async () => (await tcInApi()) === null, 'tc limpo');
  assert.strictEqual(await page.locator('.script-doc [data-block][data-tc]').count(), 0);
  await bar.getByLabel('Início').fill('00:00:02:00');
  await bar.getByLabel('Início').press('Enter');
  await until(async () => (await tcInApi())?.start_ms === 2000, 'só início');
  const only = await tcInApi();
  assert.ok(only.start_ms === 2000 && only.end_ms == null, JSON.stringify(only));

  // ---- 5. PDF e páginas seguem as definições ----
  const sid = (await entries()).find((e) => e.entity.entity === 'script').id;
  const pdf = Buffer.from((await api({ op: 'export_pdf', script: sid })).data.data_b64, 'base64').toString('latin1');
  assert.ok(pdf.includes('/MediaBox [0 0 612 792]'), 'papel Carta');
  assert.ok(pdf.includes(' 14 Tf'), 'letra 14');

  // ---- 6. Final Draft: importar (pré-visualização, tipos permitidos) e exportar ----
  await page.click('.topbar button:has-text("Importar")');
  await page.waitForSelector('.import-box');
  await page.setInputFiles('input[aria-label="Ficheiro a importar"]', path.join(__dirname, 'fixtures', 'mare.fdx'));
  await page.waitForSelector('.import-scripts li');
  const box = await page.textContent('.import-box');
  assert.ok(box.includes('Final Draft') && box.includes('Maré FDX'), box);
  const kindOpts = await page.locator('.import-box select[aria-label="Tipo de guião"] option').evaluateAll((o) => o.map((x) => x.value));
  assert.deepStrictEqual(kindOpts.sort(), ['film', 'series', 'stage']);
  await page.click('.import-foot .btn.primary');
  await page.waitForSelector('.import-done');
  assert.match(await page.textContent('.import-done'), /2 personagens/);
  await page.click('.import-foot button:has-text("Abrir guião")');
  await page.waitForSelector('.script-doc');
  const fdxBtn = page.locator('button:has-text("Exportar .fdx")');
  assert.strictEqual(await fdxBtn.isEnabled(), true);
  const [dl] = await Promise.all([page.waitForEvent('download'), fdxBtn.click()]);
  assert.match(dl.suggestedFilename(), /\.fdx$/);
  const xml = fs.readFileSync(await dl.path(), 'utf8');
  assert.ok(xml.startsWith('<?xml') && xml.includes('Paragraph Type="Scene Heading"') && xml.includes('<Text>EXT. CAIS - DIA</Text>') && xml.includes('<Text>ANA</Text>'), xml.slice(0, 300));
  // o guião de dobragem não tem equivalente em Final Draft
  assert.strictEqual((await api({ op: 'export_fdx', script: sid })).ok, false, 'dobragem recusa FDX');

  // ---- 7. repor ----
  await page.click('.topbar button:has-text("Definições")');
  await dlg.waitFor();
  await dlg.locator('button:has-text("Repor tudo")').click();
  await dlg.locator('button:has-text("Guardar")').click();
  await dlg.waitFor({ state: 'detached' });
  const d = await settingsNow();
  assert.strictEqual(d.default_kind, 'film');
  assert.strictEqual(d.kinds.dubbing.labels.line, undefined);
  assert.deepStrictEqual(d.kinds.dubbing.hidden_blocks, []);
  assert.strictEqual(d.pdf.paper, 'a4');

  assert.deepStrictEqual(errors, []);
  await browser.close();
  console.log('e2e10 OK');
})().catch((e) => { console.error(e); process.exit(1); });
