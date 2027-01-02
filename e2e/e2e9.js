// Atualizações (desktop): o shell Tauri é simulado com `window.__TAURI_INTERNALS__`, que encaminha
// `api` para o dev-server e responde aos comandos de atualização. Porta 8794, projeto novo.
const { chromium } = require('playwright');
const assert = require('assert');
const BASE = 'http://127.0.0.1:8794';

const MOCK = (init) => {
  const m = (window.__mock = { calls: [], scenario: 'available', failInstall: false, p: { phase: 'idle', downloaded: 0, total: null, error: null }, ...init });
  try { localStorage.setItem('sf.tour', 'done'); } catch {}
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  window.__TAURI_INTERNALS__ = {
    invoke: async (cmd, args) => {
      m.calls.push(cmd);
      if (cmd === 'api') {
        const r = await fetch('/api', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: args.body });
        return await r.text();
      }
      if (cmd === 'app_version') return '0.0.1';
      if (cmd === 'update_check') {
        if (m.scenario === 'error') throw 'Não consegui contactar o GitHub. Verifica a ligação à internet e tenta outra vez.';
        if (m.scenario === 'unconfigured') return { status: 'unconfigured', current: '0.0.1' };
        if (m.scenario === 'current') return { status: 'current', current: '0.0.1' };
        return { status: 'available', current: '0.0.1', version: '0.2.0', notes: '- Novo A\n- <b>não é html</b>', date: '2026-12-30' };
      }
      if (cmd === 'update_progress') return m.p;
      if (cmd === 'update_install') {
        // o que o disco tem no instante em que a instalação começa (a app pode fechar logo a seguir)
        m.atInstall = await (await fetch('/api', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ op: 'snapshot' }) })).text();
        m.p = { phase: 'downloading', downloaded: 0, total: 1000, error: null };
        await wait(300); m.p = { phase: 'downloading', downloaded: 400, total: 1000, error: null };
        await wait(700);
        if (m.failInstall) {
          m.p = { phase: 'failed', downloaded: 400, total: 1000, error: 'x' };
          throw 'A assinatura da atualização não confere, por isso não instalei nada.';
        }
        m.p = { phase: 'installing', downloaded: 1000, total: 1000, error: null };
        return new Promise(() => {}); // a app reinicia: a chamada nunca volta
      }
      throw new Error('comando desconhecido: ' + cmd);
    },
  };
};

const count = (page, cmd) => page.evaluate((c) => window.__mock.calls.filter((x) => x === c).length, cmd);
const api = async (page, data) => (await page.request.post(BASE + '/api', { data })).json();

(async () => {
  const browser = await chromium.launch();
  // as definições ficam fora da pasta do projeto: o teste repõe-nas no início e no fim
  const setAuto = async (on) => {
    const p = await browser.newPage();
    const r = await api(p, { op: 'app_state' });
    const ok = await api(p, { op: 'settings_set', settings: { ...r.data.settings, auto_check_updates: on } });
    assert.ok(ok.ok, JSON.stringify(ok));
    assert.strictEqual(ok.data.settings.auto_check_updates, on);
    await p.close();
  };
  await setAuto(true);
  const mk = async (init, { mock = true } = {}) => {
    const page = await browser.newPage({ viewport: { width: 1280, height: 820 } });
    const errors = [];
    page.on('pageerror', (e) => errors.push('pageerror: ' + e.message));
    page.on('console', (m) => m.type() === 'error' && errors.push('console: ' + m.text()));
    if (mock) await page.addInitScript(MOCK, init ?? {});
    else await page.addInitScript(() => { try { localStorage.setItem('sf.tour', 'done'); } catch {} });
    await page.goto(BASE + '/');
    return { page, errors };
  };
  const dialog = (page) => page.locator('[role=dialog][aria-label="Atualizações"]');

  // 0) no navegador (sem Tauri) não há botão nem verificação
  {
    const { page, errors } = await mk(null, { mock: false });
    await page.waitForSelector('text=Ainda não tens nenhum guião');
    assert.strictEqual(await page.locator('.update-btn').count(), 0, 'sem Tauri não há botão de atualizações');
    assert.deepStrictEqual(errors, []);
    await page.close();
  }

  // 1) há versão nova: verificação automática silenciosa, ponto no botão, nada se abre sozinho
  {
    const { page, errors } = await mk({ scenario: 'available' });
    await page.waitForSelector('text=Ainda não tens nenhum guião');
    await page.waitForSelector('.update-btn');
    assert.match(await page.locator('.update-btn').innerText(), /v0\.0\.1/);
    assert.strictEqual(await count(page, 'update_check'), 0, 'não procura antes do atraso');
    await page.waitForSelector('.update-btn.has-update', { timeout: 8000 });
    assert.strictEqual(await count(page, 'update_check'), 1, 'procura uma vez ao arrancar');
    assert.match(await page.locator('.update-btn').innerText(), /Atualizar para 0\.2\.0/);
    assert.strictEqual(await dialog(page).count(), 0, 'a verificação automática não interrompe com um diálogo');

    // escreve e carrega logo em instalar: o que está por gravar tem de ir para o disco
    await page.fill('input[placeholder="O meu primeiro guião"]', 'Atualizar');
    await page.click('button:has-text("Criar guião")');
    await page.waitForSelector('.script-doc');
    await page.click('.script-doc h2[data-scene]');
    await page.keyboard.press('End');
    await page.keyboard.press('Enter');
    await page.keyboard.type('int. sala - dia');
    await page.keyboard.press('Enter');
    await page.keyboard.type('ZZQQ antes de instalar.');
    await page.click('.update-btn');
    await dialog(page).waitFor();
    const text = await dialog(page).innerText();
    assert.match(text, /Há uma versão nova: 0\.2\.0/);
    assert.match(text, /2026-12-30/);
    // notas são texto, nunca HTML
    assert.strictEqual(await dialog(page).locator('b').count(), 0, 'as notas não são interpretadas como HTML');
    assert.match(await dialog(page).locator('textarea').inputValue(), /<b>não é html<\/b>/);

    await dialog(page).locator('button:has-text("Instalar e reiniciar")').click();
    await dialog(page).locator('progress').waitFor();
    await page.waitForFunction(() => /40%/.test(document.querySelector('[role=dialog]')?.textContent ?? ''), null, { timeout: 4000 });
    assert.strictEqual(await count(page, 'update_install'), 1);
    await page.waitForFunction(() => /A instalar/.test(document.querySelector('[role=dialog]')?.textContent ?? ''), null, { timeout: 4000 });
    // durante a instalação não se fecha (nem com Esc) e não há segundo clique possível
    await page.keyboard.press('Escape');
    assert.strictEqual(await dialog(page).count(), 1, 'a meio da instalação o diálogo não fecha');
    assert.strictEqual(await dialog(page).locator('button:has-text("Instalar")').count(), 0);
    const atInstall = await page.evaluate(() => window.__mock.atInstall);
    assert.ok(atInstall.includes('ZZQQ antes de instalar'), 'o texto por gravar foi gravado ANTES de a instalação começar');
    assert.deepStrictEqual(errors, []);
    await page.close();
  }

  // 2) a instalação falha (assinatura): mostra o erro e deixa tentar de novo
  {
    const { page, errors } = await mk({ scenario: 'available', failInstall: true });
    await page.waitForSelector('.update-btn.has-update', { timeout: 8000 });
    await page.click('.update-btn');
    await dialog(page).locator('button:has-text("Instalar e reiniciar")').click();
    await dialog(page).locator('[role=alert]').waitFor({ timeout: 5000 });
    assert.match(await dialog(page).locator('[role=alert]').innerText(), /assinatura/);
    await dialog(page).locator('button:has-text("Procurar atualizações")').waitFor();
    assert.strictEqual(await dialog(page).locator('button:has-text("Fechar"):not([aria-label])').isEnabled(), true);
    await page.keyboard.press('Escape');
    assert.strictEqual(await dialog(page).count(), 0);
    assert.deepStrictEqual(errors, []);
    await page.close();
  }

  // 3) já está na última versão; 4) não configurado; 5) erro de rede (silencioso no arranque, visível ao pedir)
  for (const [scenario, expect] of [['current', /mais recente/], ['unconfigured', /não está ligada/]]) {
    const { page, errors } = await mk({ scenario });
    await page.waitForFunction(() => window.__mock.calls.includes('update_check'), null, { timeout: 8000 });
    await page.click('.update-btn');
    await dialog(page).waitFor();
    assert.match(await dialog(page).innerText(), expect, scenario);
    assert.strictEqual(await page.locator('.update-btn.has-update').count(), 0);
    assert.deepStrictEqual(errors, [], scenario);
    await page.close();
  }
  {
    const { page, errors } = await mk({ scenario: 'error' });
    await page.waitForFunction(() => window.__mock.calls.includes('update_check'), null, { timeout: 8000 });
    await page.waitForTimeout(300);
    assert.strictEqual(await page.locator('[role=alert]').count(), 0, 'falha de rede ao arrancar não incomoda');
    await page.click('.update-btn'); // volta a procurar porque o estado continua "por verificar"
    await dialog(page).locator('[role=alert]').waitFor({ timeout: 4000 });
    assert.match(await dialog(page).locator('[role=alert]').innerText(), /GitHub/);
    // com a rede de volta, o botão do diálogo procura outra vez e encontra
    await page.evaluate(() => (window.__mock.scenario = 'available'));
    await dialog(page).locator('button:has-text("Procurar atualizações")').click();
    await dialog(page).locator('text=Há uma versão nova: 0.2.0').waitFor({ timeout: 4000 });
    assert.deepStrictEqual(errors, []);
    await page.close();
  }

  // 6) a definição desliga a verificação automática
  {
    await setAuto(false);
    const { page, errors } = await mk({ scenario: 'available' });
    await page.waitForSelector('.update-btn');
    await page.waitForTimeout(5000);
    assert.strictEqual(await count(page, 'update_check'), 0, 'com a verificação desligada não procura sozinha');
    // continua a poder procurar à mão
    await page.click('.update-btn');
    await dialog(page).locator('text=Há uma versão nova').waitFor({ timeout: 4000 });
    assert.deepStrictEqual(errors, []);
    await page.close();
    await setAuto(true);
  }

  // 7) o botão novo só existe no desktop: a barra de cima não pode transbordar em janelas estreitas
  {
    const { page, errors } = await mk({ scenario: 'available' });
    await page.waitForSelector('.topbar', { timeout: 8000 });
    await page.waitForSelector('.update-btn.has-update', { timeout: 8000 });
    for (const w of [1280, 900, 640, 420]) {
      await page.setViewportSize({ width: w, height: 800 });
      await page.waitForTimeout(150);
      const m = await page.evaluate(() => {
        const bar = document.querySelector('.topbar');
        const btn = document.querySelector('.topbar .update-btn');
        const r = btn.getBoundingClientRect();
        return { page: document.documentElement.scrollWidth - document.documentElement.clientWidth, bar: bar.scrollWidth - bar.clientWidth, btnRight: r.right, vw: window.innerWidth, btnW: r.width };
      });
      assert.ok(m.page <= 0, `largura ${w}: a página tem scroll horizontal (${m.page}px)`);
      assert.ok(m.bar <= 0, `largura ${w}: a barra de cima transborda (${m.bar}px)`);
      assert.ok(m.btnRight <= m.vw + 0.5 && m.btnW > 20, `largura ${w}: o botão sai da janela`);
    }
    assert.deepStrictEqual(errors, []);
    await page.close();
  }

  await browser.close();
  console.log('e2e9 OK');
})().catch((e) => { console.error(e); process.exit(1); });
