const { chromium } = require('playwright');
const crypto = require('crypto');
const base = 'http://127.0.0.1:8797';
(async () => {
  const browser = await chromium.launch();
  const mk = async (w = 1360, h = 800, scheme = 'light') => {
    const ctx = await browser.newContext({ viewport: { width: w, height: h }, deviceScaleFactor: 1, colorScheme: scheme });
    await ctx.addInitScript(() => { try { localStorage.setItem('sf.tour', 'done'); } catch {} });
    return ctx.newPage();
  };
  const A = await mk();
  const owner = async (data) => (await (await A.request.post(base + '/api', { data })).json());
  await owner({ op: 'project_create', name: 'A Maré' });
  const sid = crypto.randomUUID(), T = (t) => [{ type: 'text', text: t }], id = () => crypto.randomUUID();
  await owner({ op: 'dispatch', command: { cmd: 'create_script', id: sid, name: 'Filme', kind: 'film' } });
  const [a1, a2] = [id(), id()];
  await owner({ op: 'dispatch', command: { cmd: 'set_units', script: sid, units: [{ id: id(), title: 'CENA 1', blocks: [
    { id: id(), kind: 'heading', content: T('EXT. PRAIA - AMANHECER') },
    { id: a1, kind: 'action', content: T('A maré recua devagar. Maria caminha sozinha na areia molhada.') },
    { id: id(), kind: 'character', content: T('MARIA') },
    { id: a2, kind: 'dialogue', content: T('Ainda ouço o mar.') } ] }] } });
  await A.goto(base + '/'); await A.waitForSelector('.script-doc');
  await A.click('button:has-text("Partilhar")');
  await A.fill('.share-box input[placeholder^="Como os outros"]', 'Ana');
  await A.screenshot({ path: '/tmp/s10-share-start.png' });
  await A.click('.share-box button:has-text("Começar a partilhar")');
  await A.waitForSelector('.invite input[data-link="editor"]');
  const ed = await A.inputValue('input[data-link="editor"]'), vw = await A.inputValue('input[data-link="viewer"]');
  await A.screenshot({ path: '/tmp/s10-share-links.png' });
  await A.keyboard.press('Escape');
  const B = await mk(); await B.goto(ed);
  await B.screenshot({ path: '/tmp/s10-join.png' });
  await B.fill('.launch-card input', 'Rui'); await B.click('.launch-card button[type=submit]'); await B.waitForSelector('.script-doc');
  const C = await mk(); await C.goto(vw); await C.fill('.launch-card input', 'Marta'); await C.click('.launch-card button[type=submit]'); await C.waitForSelector('.script-doc');
  await B.locator('.script-doc [data-block]', { hasText: 'Ainda ouço' }).click();
  await B.keyboard.press('End'); await B.keyboard.type(' E tu?', { delay: 20 });
  await C.locator('.script-doc [data-block]', { hasText: 'maré recua' }).click();
  await A.waitForTimeout(1200);
  await A.screenshot({ path: '/tmp/s10-owner.png' });
  await A.click('.peers'); await A.waitForSelector('.people li'); await A.waitForTimeout(300);
  await A.screenshot({ path: '/tmp/s10-share-open.png' });
  await A.keyboard.press('Escape');
  await B.screenshot({ path: '/tmp/s10-guest.png' });
  await C.screenshot({ path: '/tmp/s10-viewer.png' });
  // estreito
  const N = await mk(420, 820); await N.goto(ed.replace('?join', '?join')); 
  await N.fill('.launch-card input', 'Telm'); await N.click('.launch-card button[type=submit]'); await N.waitForSelector('.script-doc');
  await N.waitForTimeout(600); await N.screenshot({ path: '/tmp/s10-narrow.png' });
  const A2 = await mk(420, 820, 'dark'); await A2.goto(base + '/'); await A2.waitForSelector('.script-doc'); await A2.waitForTimeout(500); await A2.screenshot({ path: '/tmp/s10-owner-narrow-dark.png' });
  await A.click('.peers'); await A.waitForSelector('.people li');
  await A.locator('.people li', { hasText: 'Rui' }).locator('button:has-text("Remover")').click();
  await B.waitForSelector('.launch-card h1:has-text("Sessão terminada")'); await B.screenshot({ path: '/tmp/s10-ended.png' });
  await browser.close();
})().catch((e) => { console.error('FALHOU', e.message); process.exit(1); });
