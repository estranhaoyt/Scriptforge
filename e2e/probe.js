const { chromium } = require('playwright');
(async () => {
  const b = await chromium.launch(); const page = await b.newPage({ viewport: { width: 1360, height: 800 } });
  await page.addInitScript(() => { try { localStorage.setItem('sf.tour', 'done'); } catch {} });
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.goto('http://127.0.0.1:8796/'); await page.waitForSelector('.rail');
  for (const [tab, root] of [['Apresentações', '.adder'], ['Mapa mental', '.mm > :first-child']]) {
    await page.click(`.rail .tab[aria-label="${tab}"]`); await page.waitForTimeout(300);
    const res = await page.evaluate((root) => {
      const r = document.querySelector(root); if (!r) return 'sem ' + root;
      const rb = r.getBoundingClientRect(); const out = [`${root}: ${Math.round(rb.left)}..${Math.round(rb.right)} cs=${r.clientWidth} sw=${r.scrollWidth} overflow-x=${getComputedStyle(r).overflowX}`];
      for (const e of r.querySelectorAll('*')) { const c = e.getBoundingClientRect(); if (c.width && c.right > rb.right + 1) out.push(`  ${e.tagName.toLowerCase()}.${e.className && e.className.baseVal === undefined ? e.className : ''} right=${Math.round(c.right)} w=${Math.round(c.width)}`); }
      return out.slice(0, 14).join('\n');
    }, root);
    console.log(tab + '\n' + res);
  }
  await b.close();
})();
