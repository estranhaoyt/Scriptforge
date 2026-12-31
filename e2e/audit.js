// Auditoria de UI: percorre todos os separadores e diálogos em várias larguras e nos dois temas.
const { chromium } = require('playwright');
const crypto = require('crypto');
const fs = require('fs');
const base = process.env.BASE || 'http://127.0.0.1:8796';
const outDir = process.env.OUT || '/tmp/audit';
fs.mkdirSync(outDir, { recursive: true });
const uid = () => crypto.randomUUID();
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==', 'base64');

(async () => {
  const browser = await chromium.launch();
  const ctx = await browser.newContext({ viewport: { width: 1360, height: 800 } });
  const page = await ctx.newPage();
  await page.addInitScript(() => { try { localStorage.setItem('sf.tour', 'done'); } catch {} });
  const consoleErrors = [];
  page.on('pageerror', (e) => consoleErrors.push('pageerror: ' + e.message));
  page.on('console', (m) => { if (m.type() === 'error') consoleErrors.push('console: ' + m.text()); });
  const api = async (data) => (await (await page.request.post(base + '/api', { data })).json());
  const dispatch = async (command) => { const r = await api({ op: 'dispatch', command }); if (!r.ok) throw new Error(JSON.stringify(r) + JSON.stringify(command)); return r; };

  // ---- dados ----
  const ana = uid(), rui = uid(), cais = uid(), tasca = uid(), nota = uid(), nota2 = uid();
  await dispatch({ cmd: 'create_character', id: ana, name: 'Ana Maria da Conceição Albuquerque' });
  await dispatch({ cmd: 'create_character', id: rui, name: 'Rui' });
  await dispatch({ cmd: 'create_location', id: cais, name: 'Cais' });
  await dispatch({ cmd: 'create_location', id: tasca, name: 'Tasca do Zé' });
  await dispatch({ cmd: 'create_note', id: nota, title: 'Tema: o regresso' });
  await dispatch({ cmd: 'create_note', id: nota2, title: 'Pesquisa sobre faróis e marés vivas no inverno de 1974' });
  await dispatch({ cmd: 'set_tags', id: ana, tags: ['Protagonista', 'Flashback', 'Muito longa etiqueta de teste'] });
  const t = (text) => ({ type: 'text', text });
  const r = (target) => ({ type: 'ref', target });
  const blk = (kind, ...content) => ({ id: uid(), kind, content });
  const kinds = { film: 'Maré', series: 'Série', dubbing: 'Dobragem', comic: 'BD', stage: 'Teatro', video: 'Vídeo', radio: 'Rádio' };
  const scripts = {};
  for (const [k, name] of Object.entries(kinds)) {
    const id = uid(); scripts[k] = id;
    await dispatch({ cmd: 'create_script', id, name, kind: k });
  }
  const long = 'Disseste que voltavas antes do inverno e já cá estamos outra vez, com o mesmo vento, as mesmas redes, os mesmos cães a ladrar à chuva. '.repeat(3);
  await dispatch({ cmd: 'set_units', script: scripts.film, units: [
    { id: uid(), title: 'Chegada', blocks: [blk('heading', t('EXT. '), r(cais), t(' - DIA')), blk('action', t('O vento levanta as velas. ' + long)), blk('character', r(ana)), blk('dialogue', t('Chegámos tarde demais para isto tudo.')), blk('character', r(rui)), blk('dialogue', t('Nunca é tarde.'))] },
    { id: uid(), title: 'Discussão numa cena com um título extremamente comprido para testar o corte', blocks: [blk('heading', t('INT. '), r(tasca), t(' - NOITE')), blk('character', r(rui)), blk('dialogue', t(long))] },
    { id: uid(), title: 'Partida', blocks: [blk('heading', t('EXT. '), r(cais), t(' - AMANHECER')), blk('action', t('Silêncio.'))] },
  ] });
  await dispatch({ cmd: 'set_units', script: scripts.comic, units: [
    { id: uid(), title: 'Página 1', blocks: [blk('panel', t('Vinheta 1: o cais ao amanhecer.')), blk('character', r(ana)), blk('dialogue', t('Chegámos.')), blk('caption', t('Três dias depois…'))] },
  ] });
  // média + galeria
  const hash = crypto.createHash('sha256').update(PNG).digest('hex');
  await api({ op: 'put_asset', data_b64: PNG.toString('base64'), name: 'ref.png', mime: 'image/png' }).catch(() => {});
  // mapa mental
  const map = uid(), n1 = uid(), n2 = uid(), n3 = uid(), n4 = uid();
  await dispatch({ cmd: 'create_mind_map', id: map, name: 'Ideias' });
  await dispatch({ cmd: 'add_mind_node', map, node: n1, target: { type: 'ref', entity: ana }, x: 80, y: 80 });
  await dispatch({ cmd: 'add_mind_node', map, node: n2, target: { type: 'ref', entity: cais }, x: 380, y: 120 });
  await dispatch({ cmd: 'add_mind_node', map, node: n3, target: { type: 'free', text: 'E se o Rui nunca tivesse partido?' }, x: 220, y: 300 });
  await dispatch({ cmd: 'add_mind_edge', map, edge: uid(), from: n1, to: n2, label: 'chega a' });
  await dispatch({ cmd: 'add_mind_edge', map, edge: uid(), from: n3, to: n1, label: null });
  // apresentação
  const pres = uid();
  await dispatch({ cmd: 'create_presentation', id: pres, name: 'Pitch do projeto' });
  await dispatch({ cmd: 'set_slides', id: pres, slides: [
    { id: uid(), layout: 'title', title: 'Maré', items: [{ type: 'text', text: 'Um filme sobre voltar' }] },
    { id: uid(), layout: 'grid', title: 'Personagens', items: [{ type: 'entity', target: ana }, { type: 'entity', target: rui }, { type: 'entity', target: cais }] },
  ] });

  const tabs = ['Guião', 'Quadro', 'Personagens', 'Locais', 'Notas', 'Mapa mental', 'Apresentações', 'Estatísticas', 'Lixo'];
  const sizes = [[1360, 800], [900, 600], [640, 700]];
  const findings = [];

  const check = async (label) => page.evaluate((label) => {
    const out = [];
    const vw = window.innerWidth, vh = window.innerHeight;
    const de = document.documentElement;
    if (de.scrollWidth > vw + 1) out.push(`página com scroll horizontal (${de.scrollWidth} > ${vw})`);
    const vis = (e) => { const s = getComputedStyle(e); const rc = e.getBoundingClientRect(); return s.visibility !== 'hidden' && s.display !== 'none' && rc.width > 0 && rc.height > 0; };
    const name = (e) => (e.tagName.toLowerCase() + (e.id ? '#' + e.id : '') + (e.className && typeof e.className === 'string' ? '.' + e.className.trim().split(/\s+/).slice(0, 2).join('.') : ''));
    const scrollers = (e) => { for (let p = e.parentElement; p; p = p.parentElement) { const s = getComputedStyle(p); if (/(auto|scroll|hidden)/.test(s.overflowX)) return p; } return null; };
    const seen = new Set();
    for (const e of document.querySelectorAll('body *')) {
      if (!vis(e)) continue;
      if (e.closest('svg') && e.tagName.toLowerCase() !== 'svg') continue;
      const rc = e.getBoundingClientRect();
      // controles sem nome acessível
      const tag = e.tagName.toLowerCase();
      if (['button', 'input', 'select', 'textarea'].includes(tag) && e.type !== 'hidden') {
        const n = (e.getAttribute('aria-label') || e.getAttribute('title') || (e.labels && e.labels.length ? e.labels[0].textContent : '') || e.textContent || e.getAttribute('placeholder') || '').trim();
        if (!n) { const k = 'sem-nome:' + name(e); if (!seen.has(k)) { seen.add(k); out.push(`controlo sem nome acessível: ${name(e)}`); } }
      }
      // checkbox/radio esticados
      if (tag === 'input' && (e.type === 'checkbox' || e.type === 'radio') && rc.width > 30) out.push(`checkbox esticada (${Math.round(rc.width)}px): ${name(e)}`);
      // fora do ecrã (à direita/esquerda) sem estar dentro de um contentor com scroll
      if ((rc.right > vw + 1 || rc.left < -1) && !scrollers(e)) { const k = 'fora:' + name(e); if (!seen.has(k)) { seen.add(k); out.push(`fora do ecrã: ${name(e)} (${Math.round(rc.left)}..${Math.round(rc.right)} de ${vw})`); } }
      // texto cortado sem reticências nem scroll (apenas elementos folha)
      if (e.children.length === 0 && e.scrollWidth > e.clientWidth + 2 && e.clientWidth > 0) {
        const s = getComputedStyle(e);
        if (s.overflowX === 'visible' && !/svg|path|input|textarea|select/.test(tag)) {
          const p = scrollers(e);
          if (p && p.getBoundingClientRect().right < rc.left + e.scrollWidth - 1) { const k = 'corte:' + name(e); if (!seen.has(k)) { seen.add(k); out.push(`texto cortado pelo contentor: ${name(e)} (${e.scrollWidth} > ${e.clientWidth})`); } }
        }
      }
      // alvos de toque pequenos (botões) só em ecrãs estreitos
      if (vw <= 700 && ['button'].includes(tag) && (rc.height < 24 || rc.width < 24) && !e.closest('.mm-node')) { const k = 'alvo:' + name(e) + e.textContent.trim().slice(0, 12); if (!seen.has(k)) { seen.add(k); out.push(`alvo de toque pequeno (${Math.round(rc.width)}x${Math.round(rc.height)}): ${name(e)} "${e.textContent.trim().slice(0, 20)}"`); } }
    }
    return out.map((m) => `${label}: ${m}`);
  }, label);

  for (const scheme of ['dark', 'light']) {
    await page.emulateMedia({ colorScheme: scheme });
    for (const [w, h] of sizes) {
      await page.setViewportSize({ width: w, height: h });
      await page.goto(base + '/');
      await page.waitForSelector('.rail');
      for (const tb of tabs) {
        await page.click(`.rail .tab[aria-label="${tb}"]`);
        await page.waitForTimeout(250);
        const label = `${scheme} ${w}px [${tb}]`;
        findings.push(...(await check(label)));
        await page.screenshot({ path: `${outDir}/${scheme}-${w}-${tb.replace(/\s/g, '_')}.png` });
      }
      // diálogos
      await page.click('.rail .tab[aria-label="Guião"]');
      await page.keyboard.press('Control+k'); await page.waitForSelector('.search-box');
      await page.keyboard.type('ana'); await page.waitForTimeout(250);
      findings.push(...(await check(`${scheme} ${w}px [pesquisa]`)));
      await page.screenshot({ path: `${outDir}/${scheme}-${w}-pesquisa.png` });
      await page.keyboard.press('Escape');
      await page.click('.topbar .btn:has-text("Importar")'); await page.waitForSelector('.import-box');
      findings.push(...(await check(`${scheme} ${w}px [importar-vazio]`)));
      await page.screenshot({ path: `${outDir}/${scheme}-${w}-importar.png` });
      await page.keyboard.press('Escape'); if (await page.$('.import-box')) await page.click('.import-head .btn');
      await page.click('.topbar .btn:has-text("Tutorial")'); await page.waitForSelector('.tour-card, .tour');
      findings.push(...(await check(`${scheme} ${w}px [tutorial]`)));
      await page.screenshot({ path: `${outDir}/${scheme}-${w}-tutorial.png` });
      await page.keyboard.press('Escape');
      await page.evaluate(() => { try { localStorage.setItem('sf.tour', 'done'); } catch {} });
      await page.reload(); await page.waitForSelector('.rail');
    }
  }
  const uniq = [...new Set(findings)];
  console.log(uniq.length ? uniq.join('\n') : 'sem problemas detetados');
  console.log('--- erros na consola:', consoleErrors.length ? '\n' + [...new Set(consoleErrors)].join('\n') : 'nenhum');
  fs.writeFileSync(`${outDir}/findings.txt`, uniq.join('\n'));
  await browser.close();
})().catch((e) => { console.error('FALHOU:', e.message); process.exit(1); });
