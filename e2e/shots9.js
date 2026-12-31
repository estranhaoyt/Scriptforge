const { chromium } = require('playwright');
const path = require('path');
const base = 'http://127.0.0.1:8795';
(async () => {
  const b = await chromium.launch();
  const page = await b.newPage({ viewport: { width: 900, height: 600 }, deviceScaleFactor: 1 });
  await page.addInitScript(() => { try { localStorage.setItem('sf.tour', 'done'); } catch {} });
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.goto(base + '/');
  await page.waitForSelector('.launcher');
  // projeto com nome longo, como na captura
  await page.fill('.new-project input', 'In Absentia.fountain com um nome bastante comprido');
  await page.click('.new-project .btn');
  await page.waitForSelector('.rail');
  await page.click('.topbar .btn:has-text("Projetos")');
  await page.waitForSelector('.launcher');
  const over = await page.evaluate(() => {
    const c = document.querySelector('.launch-card').getBoundingClientRect();
    return [...document.querySelectorAll('.launch-card *')].filter(e => { const r = e.getBoundingClientRect(); return r.width && (r.right > c.right + 0.5 || r.left < c.left - 0.5); }).map(e => e.className || e.tagName);
  });
  console.log('lançador: elementos fora do cartão =', JSON.stringify(over));
  await page.screenshot({ path: '/tmp/s9-launcher.png' });
  await page.setInputFiles('input[aria-label="Importar ficheiro para um projeto novo"]', path.join(__dirname, 'fixtures', 'projeto.starc'));
  await page.waitForSelector('.import-scripts li');
  const cb = await page.evaluate(() => [...document.querySelectorAll('.import-box input[type=checkbox]')].map(i => Math.round(i.getBoundingClientRect().width)));
  console.log('checkboxes largura (px) =', JSON.stringify(cb));
  await page.screenshot({ path: '/tmp/s9-import.png' });
  await page.click('.import-box .btn.primary');
  await page.waitForSelector('.rail', { timeout: 8000 }).catch(() => {});
  await page.waitForTimeout(500);
  for (const w of [1200, 760]) {
    await page.setViewportSize({ width: w, height: 420 });
    const r = await page.evaluate(() => { const e = document.querySelector('.rail'); return e ? { sw: e.scrollWidth, cw: e.clientWidth, sh: e.scrollHeight, ch: e.clientHeight } : null; });
    console.log('rail', w, JSON.stringify(r));
  }
  await page.screenshot({ path: '/tmp/s9-rail.png' });
  await b.close();
})();
