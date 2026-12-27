// Mapa mental: grupos (mover com os nós, redimensionar), seta opcional, toque (duplo toque, pinça, arrastar).
const { chromium, devices } = require('playwright');
const assert = require('assert');
const base = 'http://127.0.0.1:8790';
(async () => {
  const browser = await chromium.launch();
  const ctx = await browser.newContext({ viewport: { width: 1100, height: 800 }, hasTouch: true, isMobile: false });
  const page = await ctx.newPage();
  await page.addInitScript(() => { try { localStorage.setItem('sf.tour', 'done'); } catch {} });
  const errors = [];
  page.on('pageerror', (e) => errors.push('pageerror: ' + e.message));
  const api = async (data) => (await (await page.request.post(base + '/api', { data })).json());
  const map = async () => (await api({ op: 'snapshot' })).snapshot.entries.find((e) => e.entity.entity === 'mind_map')?.entity;
  const cdp = await ctx.newCDPSession(page);
  const touch = (type, pts) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: pts.map((p, i) => ({ x: p.x, y: p.y, id: i })) });

  await page.goto(base + '/');
  await page.waitForSelector('text=Ainda não tens nenhum guião').catch(() => {});
  await page.click('.rail .tab[aria-label="Mapa mental"]');
  await page.click('.empty-state button:has-text("Novo mapa")');
  await page.waitForSelector('.mm-canvas svg');
  const box = await page.locator('.mm-canvas svg').boundingBox();
  const at = (fx, fy) => ({ x: box.x + box.width * fx, y: box.y + box.height * fy });

  // ---- duplo toque no fundo cria uma ideia ----
  const p1 = at(0.3, 0.45);
  await page.touchscreen.tap(p1.x, p1.y);
  await page.waitForTimeout(120);
  await page.touchscreen.tap(p1.x, p1.y);
  await page.waitForFunction(() => document.querySelectorAll('.mm-node').length === 1);
  console.log('duplo toque OK');

  // ---- arrastar com o dedo move o nó ----
  let m = await map();
  const n0 = m.nodes[0];
  const c = await page.locator('.mm-node .card').boundingBox();
  const from = { x: c.x + 14, y: c.y + 12 };
  await touch('touchStart', [from]);
  for (let i = 1; i <= 6; i++) await touch('touchMove', [{ x: from.x + 20 * i, y: from.y + 12 * i }]);
  await touch('touchEnd', []);
  await page.waitForTimeout(300);
  m = await map();
  assert.ok(Math.abs(m.nodes[0].x - n0.x) > 80, 'o dedo não arrastou o nó');
  console.log('arrastar com o dedo OK');

  // ---- pinça: zoom com dois dedos ----
  const k0 = await page.evaluate(() => document.querySelector('.mm-canvas svg > g').getAttribute('transform'));
  const mid = at(0.6, 0.6);
  await touch('touchStart', [{ x: mid.x - 40, y: mid.y }, { x: mid.x + 40, y: mid.y }]);
  for (let i = 1; i <= 8; i++) await touch('touchMove', [{ x: mid.x - 40 - 12 * i, y: mid.y }, { x: mid.x + 40 + 12 * i, y: mid.y }]);
  await touch('touchEnd', []);
  const k1 = await page.evaluate(() => document.querySelector('.mm-canvas svg > g').getAttribute('transform'));
  const scale = (t) => parseFloat(/scale\(([\d.]+)\)/.exec(t)[1]);
  assert.ok(scale(k1) > scale(k0) * 1.5, `a pinça não fez zoom: ${k0} -> ${k1}`);
  assert.strictEqual((await map()).nodes.length, 1, 'a pinça criou ou moveu nós');
  console.log('pinça OK');

  // ---- grupos ----
  await page.click('button:has-text("Enquadrar")');
  await page.click('button:has-text("+ Grupo")');
  await page.waitForSelector('.mm-group');
  await page.fill('.mm-inspector input[aria-label="Nome do grupo"]', 'Ato 1');
  await page.keyboard.press('Enter');
  await page.waitForFunction(() => document.querySelector('.gname')?.textContent.includes('Ato 1'));
  m = await map();
  assert.strictEqual(m.groups[0].name, 'Ato 1');

  // põe a ideia dentro do grupo (arrastando o cartão), depois move o grupo e vê o nó ir junto
  const gb = await page.locator('.mm-group .head').boundingBox();
  const nb = await page.locator('.mm-node .card').boundingBox();
  await page.mouse.move(nb.x + 14, nb.y + 12);
  await page.mouse.down();
  await page.mouse.move(gb.x + 60, gb.y + 90, { steps: 8 });
  await page.mouse.up();
  await page.waitForTimeout(300);
  m = await map();
  const g0 = m.groups[0], nIn = m.nodes[0];
  assert.ok(nIn.x + 88 >= g0.x && nIn.x + 88 <= g0.x + g0.w && nIn.y + 32 >= g0.y && nIn.y + 32 <= g0.y + g0.h, 'o nó não ficou dentro do grupo');
  const gb2 = await page.locator('.mm-group .head').boundingBox();
  await page.mouse.move(gb2.x + 110, gb2.y + 12);
  await page.mouse.down();
  await page.mouse.move(gb2.x + 110 + 60, gb2.y + 12 + 50, { steps: 8 });
  await page.mouse.up();
  await page.waitForTimeout(300);
  const m2 = await map();
  const dg = [m2.groups[0].x - g0.x, m2.groups[0].y - g0.y];
  const dn = [m2.nodes[0].x - nIn.x, m2.nodes[0].y - nIn.y];
  assert.ok(Math.abs(dg[0]) > 20, 'o grupo não se moveu');
  assert.deepStrictEqual(dn, dg, 'o nó não acompanhou o grupo');
  console.log('mover grupo com os nós OK');

  // redimensionar
  const grip = await page.locator('.mm-group .grip').boundingBox();
  await page.mouse.move(grip.x + 6, grip.y + 6);
  await page.mouse.down();
  await page.mouse.move(grip.x + 6 + 80, grip.y + 6 + 40, { steps: 6 });
  await page.mouse.up();
  await page.waitForTimeout(300);
  const m3 = await map();
  assert.ok(m3.groups[0].w > m2.groups[0].w + 30, 'o grupo não cresceu');
  console.log('redimensionar OK');

  // desfazer: um passo desfaz o redimensionar, outro o movimento (grupo e nó voltam juntos)
  await page.keyboard.press('Control+z');
  await page.waitForFunction(async () => true);
  await page.waitForTimeout(300);
  assert.strictEqual((await map()).groups[0].w, m2.groups[0].w);
  await page.keyboard.press('Control+z');
  await page.waitForTimeout(300);
  const m4 = await map();
  assert.deepStrictEqual([m4.groups[0].x, m4.nodes[0].x], [g0.x, nIn.x], 'o undo do movimento tem de repor grupo e nó num só passo');
  console.log('undo de grupo OK');

  // ---- seta opcional ----
  await page.click('button:has-text("+ Ideia")');
  await page.waitForFunction(() => document.querySelectorAll('.mm-node').length === 2);
  const [a, b] = await page.locator('.mm-node').all();
  const ha = await a.locator('.handle').boundingBox();
  const cb = await b.locator('.card').boundingBox();
  await page.mouse.move(ha.x + ha.width / 2, ha.y + ha.height / 2);
  await page.mouse.down();
  await page.mouse.move(cb.x + 40, cb.y + 30, { steps: 8 });
  await page.mouse.up();
  await page.waitForSelector('.mm-edge');
  assert.ok(await page.locator('.mm-edge .vis[marker-end]').count(), 'por omissão a ligação tem seta');
  await page.uncheck('.mm-inspector input[type=checkbox]');
  await page.waitForFunction(() => !document.querySelector('.mm-edge .vis').hasAttribute('marker-end'));
  assert.strictEqual((await map()).edges[0].directed, false);
  console.log('seta opcional OK');

  assert.deepStrictEqual(errors, []);
  await browser.close();
  console.log('E2E5 OK');
})().catch((e) => { console.error(e); process.exit(1); });
