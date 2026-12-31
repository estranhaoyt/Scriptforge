// Fase 5: editar em conjunto. Três navegadores independentes (dono, editor, leitor) no mesmo projeto.
const { chromium } = require('playwright');
const assert = require('assert');
const crypto = require('crypto');
const base = 'http://127.0.0.1:8793';
const uuid = () => crypto.randomUUID();

(async () => {
  const browser = await chromium.launch();
  const errors = [];
  const open = async (label) => {
    const ctx = await browser.newContext({ viewport: { width: 1360, height: 860 } });
    await ctx.addInitScript(() => { try { localStorage.setItem('sf.tour', 'done'); } catch {} });
    const page = await ctx.newPage();
    page.on('pageerror', (e) => errors.push(`${label} pageerror: ${e.message}`));
    // qualquer pedido da interface à API que falhe é um defeito (o 401 depois de ser removido é o esperado)
    page.on('response', async (r) => {
      if (!r.url().endsWith('/api') || r.request().method() !== 'POST') return;
      try {
        const j = await r.json();
        if (!j.ok && j.code !== 'unauthorized') errors.push(`${label} pedido falhou: ${r.request().postData().slice(0, 160)} -> ${j.error}`);
      } catch { /* corpo não lido */ }
    });
    page.on('console', (m) => { if (m.type() === 'error' && !/Failed to load resource/.test(m.text())) errors.push(`${label} console: ${m.text()}`); });
    return page;
  };
  const until = async (fn, what, ms = 8000) => {
    const t0 = Date.now();
    let last;
    while (Date.now() - t0 < ms) { try { last = await fn(); if (last) return last; } catch (e) { last = e; } await new Promise((r) => setTimeout(r, 100)); }
    throw new Error('Não aconteceu a tempo: ' + what + (last instanceof Error ? ' — ' + last.message : ''));
  };
  const A = await open('dono');

  // ---- projeto com um guião de duas cenas, criado pelo dono ----
  const owner = async (data) => (await (await A.request.post(base + '/api', { data })).json());
  assert.strictEqual((await owner({ op: 'project_create', name: 'Colab' })).ok, true);
  const sid = uuid();
  const id = { u1: uuid(), u2: uuid(), h1: uuid(), a1: uuid(), c1: uuid(), d1: uuid(), h2: uuid(), a2: uuid() };
  const T = (text) => [{ type: 'text', text }];
  await owner({ op: 'dispatch', command: { cmd: 'create_script', id: sid, name: 'Filme', kind: 'film' } });
  const seeded = await owner({
    op: 'dispatch',
    command: {
      cmd: 'set_units', script: sid,
      units: [
        { id: id.u1, title: 'CENA 1', blocks: [
          { id: id.h1, kind: 'heading', content: T('INT. SALA - DIA') },
          { id: id.a1, kind: 'action', content: T('Praia ao fim do dia.') },
          { id: id.c1, kind: 'character', content: T('MARIA') },
          { id: id.d1, kind: 'dialogue', content: T('Olá a todos.') } ] },
        { id: id.u2, title: 'CENA 2', blocks: [
          { id: id.h2, kind: 'heading', content: T('EXT. RUA - NOITE') },
          { id: id.a2, kind: 'action', content: T('A rua está vazia.') } ] },
      ],
    },
  });
  assert.strictEqual(seeded.ok, true, JSON.stringify(seeded));

  const server = async () => {
    const snap = (await owner({ op: 'snapshot' })).snapshot;
    const sc = snap.entries.find((e) => e.id === sid).entity;
    const text = Object.fromEntries(sc.units.flatMap((u) => u.blocks.map((b) => [b.id, b.content.map((i) => (i.type === 'text' ? i.text : '@')).join('')])));
    return { sc, text, snap };
  };
  const blocks = (page) => page.locator('.script-doc [data-block]');
  const block = (page, text) => blocks(page).filter({ hasText: text }).first();
  const docText = (page) => page.evaluate(() => [...document.querySelectorAll('.script-doc [data-block]')].map((b) => b.textContent));
  const docHas = async (page, s) => (await docText(page)).some((t) => t.includes(s));

  // ---- 1. o dono começa a partilhar ----
  await A.goto(base + '/');
  await A.waitForSelector('.script-doc');
  await A.click('button:has-text("Partilhar")');
  await A.waitForSelector('.share-box');
  await A.fill('.share-box input[placeholder^="Como os outros"]', 'Ana');
  await A.click('.share-box button:has-text("Começar a partilhar")');
  await A.waitForSelector('.invite input[data-link="editor"]');
  const links = { editor: await A.inputValue('input[data-link="editor"]'), viewer: await A.inputValue('input[data-link="viewer"]') };
  assert.ok(/^http:\/\/127\.0\.0\.1:8793\/\?join=[0-9a-f]{32}$/.test(links.editor), links.editor);
  assert.notStrictEqual(links.editor, links.viewer);
  await A.keyboard.press('Escape');
  assert.ok((await A.textContent('.topbar')).includes('A partilhar'));

  // ---- 2. o Rui entra com a ligação de editor ----
  const B = await open('Rui');
  await B.goto(links.editor);
  await B.waitForSelector('.launch-card h1:has-text("Entrar no projeto")');
  await B.fill('.launch-card input', 'Rui');
  await B.click('.launch-card button[type=submit]');
  await B.waitForSelector('.script-doc');
  assert.ok(!B.url().includes('join='), 'o convite sai do endereço: ' + B.url());
  const topB = await B.textContent('.topbar');
  assert.ok(topB.includes('Sair') && !topB.includes('Projetos') && !topB.includes('Importar') && !topB.includes('Tutorial'), topB);
  assert.strictEqual(await B.locator('.tour, .tour-card').count(), 0, 'o tutorial não arranca para convidados');
  const keyB = await B.evaluate(() => sessionStorage.getItem('sf_key'));
  assert.ok(/^[0-9a-f]{32}$/.test(keyB));
  await until(async () => (await A.locator('.peers .avatar').count()) === 2, 'a Ana vê o Rui');
  await until(async () => (await B.locator('.peers .avatar').count()) === 2, 'o Rui vê a Ana');
  const guest = async (data, key = keyB) => (await (await B.request.post(base + '/api', { data, headers: { 'X-Actor-Key': key } })).json());

  // recarregar o separador mantém a sessão
  await B.reload();
  await B.waitForSelector('.script-doc');
  assert.ok((await B.textContent('.topbar')).includes('Sair'));

  // ---- 3. escrever em blocos diferentes ao mesmo tempo ----
  await block(A, 'Praia').click();
  await A.keyboard.press('End');
  await block(B, 'A rua está vazia').click();
  await B.keyboard.press('End');
  await Promise.all([A.keyboard.type(' E uma gaivota.', { delay: 35 }), B.keyboard.type(' Nem um carro.', { delay: 35 })]);
  await until(async () => (await docHas(A, 'Nem um carro.')) && (await docHas(B, 'E uma gaivota.')), 'os dois veem as duas frases');
  let sv = await server();
  assert.strictEqual(sv.text[id.a1], 'Praia ao fim do dia. E uma gaivota.');
  assert.strictEqual(sv.text[id.a2], 'A rua está vazia. Nem um carro.');
  assert.ok((await docText(B)).includes('Praia ao fim do dia. E uma gaivota.'), 'o texto da Ana chegou ao Rui sem se estragar');

  // ---- 4. presença: cada um vê onde o outro está ----
  await until(async () => (await A.locator('.peer-here[data-peer="Rui"]').count()) === 1, 'a Ana vê o Rui na cena 2');
  const rui = A.locator('.peer-here[data-peer="Rui"]');
  assert.ok((await rui.textContent()).includes('A rua está vazia'), 'a marca está no bloco certo');
  await until(async () => (await B.locator('.peer-here[data-peer="Ana"]').count()) === 1, 'o Rui vê a Ana');
  // quem não tem o cursor no editor não aparece num bloco
  await B.locator('.script-doc').evaluate((el) => el.blur?.());


  // ---- 5. o mesmo bloco ao mesmo tempo: as duas escritas ficam ----
  await block(A, 'Praia').click();
  await A.keyboard.press('Home');
  await block(B, 'Praia').click();
  await B.keyboard.press('End');
  await Promise.all([A.keyboard.type('Ontem: ', { delay: 40 }), B.keyboard.type(' Fim.', { delay: 40 })]);
  const want = 'Ontem: Praia ao fim do dia. E uma gaivota. Fim.';
  await until(async () => (await docText(A)).includes(want) && (await docText(B)).includes(want), 'mesmo bloco: as duas escritas nos dois ecrãs');
  assert.strictEqual((await server()).text[id.a1], want);

  // ---- 6. desfazer é de cada pessoa ----
  await B.keyboard.press('Control+z');
  await until(async () => (await server()).text[id.a1] === 'Ontem: Praia ao fim do dia. E uma gaivota.', 'o Rui desfez só o que escreveu');
  await until(async () => (await docText(A)).includes('Ontem: Praia ao fim do dia. E uma gaivota.'), 'a Ana vê o desfazer do Rui');
  assert.ok(!(await server()).text[id.a1].includes('Fim.'));
  assert.ok((await server()).text[id.a1].startsWith('Ontem: '), 'o texto da Ana não foi desfeito');
  await B.keyboard.press('Control+Shift+z');
  await until(async () => (await server()).text[id.a1].endsWith('Fim.'), 'o Rui refez');

  // ---- 7. o cursor de quem escreve não se mexe quando os outros escrevem ----
  await block(B, 'Olá a todos').click();
  await B.keyboard.press('Home');
  for (let i = 0; i < 4; i++) await B.keyboard.press('ArrowRight'); // depois de "Olá "
  await block(A, 'A rua está vazia').click();
  await A.keyboard.press('End');
  const typingB = B.keyboard.type('ABCDEFGHIJ', { delay: 70 });
  const typingA = A.keyboard.type(' Silêncio total, mesmo.', { delay: 30 });
  await Promise.all([typingB, typingA]);
  try {
    await until(async () => (await docText(A)).includes('Olá ABCDEFGHIJa todos.') && (await docText(B)).includes('A rua está vazia. Nem um carro. Silêncio total, mesmo.'), 'cada um escreveu sem perder letras');
  } catch (e) {
    console.log('A vê:', JSON.stringify(await docText(A)));
    console.log('B vê:', JSON.stringify(await docText(B)));
    console.log('servidor:', JSON.stringify((await server()).text));
    throw e;
  }
  sv = await server();
  assert.strictEqual(sv.text[id.d1], 'Olá ABCDEFGHIJa todos.', 'sem letras perdidas nem trocadas');
  assert.strictEqual(sv.text[id.a2], 'A rua está vazia. Nem um carro. Silêncio total, mesmo.');
  const focusB = await B.evaluate(() => ({ inEditor: !!document.activeElement?.closest('.script-doc'), where: getSelection()?.anchorNode?.parentElement?.closest('[data-block]')?.textContent }));
  assert.ok(focusB.inEditor && focusB.where.includes('Olá ABCDEFGHIJa todos.'), 'o foco do Rui ficou onde estava: ' + JSON.stringify(focusB));

  // ---- 8. estrutura: novo bloco, apagar bloco, nova cena ----
  await block(A, 'Olá ABCDEFGHIJa').click();
  await A.keyboard.press('End');
  await A.keyboard.press('Enter');
  await A.keyboard.type('Eles chegam.', { delay: 20 });
  await until(async () => (await docHas(B, 'Eles chegam.')), 'o Rui vê o bloco novo');
  sv = await server();
  assert.strictEqual(sv.sc.units[0].blocks.length, 5);
  assert.deepStrictEqual(sv.sc.units[0].blocks.map((b) => b.id).slice(0, 4), [id.h1, id.a1, id.c1, id.d1]);
  // o Rui apaga a linha de personagem
  await block(B, 'MARIA').click();
  await B.keyboard.press('Home');
  await B.keyboard.press('Shift+End');
  await B.keyboard.press('Backspace');
  await B.keyboard.press('Backspace');
  await until(async () => !(await server()).sc.units[0].blocks.some((b) => b.id === id.c1) || (await server()).text[id.c1] === '', 'o bloco MARIA foi esvaziado/apagado');
  await A.keyboard.press('Control+Enter');
  await until(async () => (await server()).sc.units.length === 3, 'a Ana criou a cena 3');
  await until(async () => (await B.locator('.script-doc h2').count()) === 3, 'o Rui vê a cena 3');

  // ---- 9. as outras abas também são em tempo real ----
  const maria = uuid();
  await owner({ op: 'dispatch', command: { cmd: 'create_character', id: maria, name: 'Joana' } });
  await B.click('.rail .tab[aria-label="Personagens"]');
  await until(async () => (await B.locator('.entity-list').textContent()).includes('Joana'), 'o Rui vê a personagem nova');
  const ren = await guest({ op: 'dispatch', command: { cmd: 'rename', id: maria, name: 'Joana Silva' } });
  assert.strictEqual(ren.ok, true, JSON.stringify(ren));
  await A.click('.rail .tab[aria-label="Personagens"]');
  await until(async () => (await A.locator('.entity-list').textContent()).includes('Joana Silva'), 'a Ana vê o novo nome');
  await B.click('.rail .tab[aria-label="Guião"]');
  await A.click('.rail .tab[aria-label="Guião"]');

  // ---- 10. o leitor só vê ----
  const C = await open('Leitor');
  await C.goto(links.viewer);
  await C.fill('.launch-card input', 'Marta');
  await C.click('.launch-card button[type=submit]');
  await C.waitForSelector('.script-doc');
  assert.strictEqual(await C.locator('.script-doc').getAttribute('contenteditable'), 'false', 'o editor do leitor não edita');
  assert.ok((await C.textContent('.collab-banner')).includes('só a ver'));
  assert.strictEqual(await C.locator('.toast').count(), 0, 'o leitor não vê mensagens de erro ao entrar');
  const unitsBefore = (await server()).sc.units.length;
  const before = await docText(C);
  await block(C, 'Praia').click();
  await C.keyboard.type('xxx');
  assert.deepStrictEqual(await docText(C), before, 'escrever não muda nada');
  await C.waitForTimeout(1200);
  assert.strictEqual((await server()).sc.units.length, unitsBefore, 'o leitor não altera o projeto');
  assert.strictEqual(await C.locator('.toast').count(), 0);
  const keyC = await C.evaluate(() => sessionStorage.getItem('sf_key'));
  const denied = await guest({ op: 'dispatch', command: { cmd: 'create_character', id: uuid(), name: 'Clandestina' } }, keyC);
  assert.strictEqual(denied.ok, false);
  assert.strictEqual(denied.code, 'forbidden');
  assert.ok(!JSON.stringify((await server()).snap).includes('Clandestina'));
  // vê em tempo real o que os outros escrevem
  await block(A, 'Praia').click();
  await A.keyboard.press('End');
  await A.keyboard.type(' (ao vivo)', { delay: 20 });
  await until(async () => (await docHas(C, '(ao vivo)')), 'o leitor vê o texto em tempo real');
  // um convidado não faz coisas do dono
  const ownerOnly = await guest({ op: 'share_stop' });
  assert.strictEqual(ownerOnly.code, 'forbidden');
  assert.strictEqual((await guest({ op: 'project_create', name: 'X' })).code, 'forbidden');
  assert.strictEqual((await guest({ op: 'app_state' })).data.path, null, 'o convidado não vê caminhos');

  // ---- 11. o dono remove o Rui; a seguir, para a partilha ----
  await A.click('.peers');
  await A.waitForSelector('.share-box .people');
  await A.locator('.people li', { hasText: 'Rui' }).locator('button:has-text("Remover")').click();
  await B.waitForSelector('.launch-card h1:has-text("Sessão terminada")', { timeout: 8000 });
  assert.ok((await B.textContent('.launch-card')).includes('removido') || (await B.textContent('.launch-card')).includes('terminou'));
  assert.strictEqual((await guest({ op: 'snapshot' })).code, 'unauthorized');
  await until(async () => (await A.locator('.people li').count()) === 2, 'só ficam a Ana e a Marta');
  await A.click('.share-box button:has-text("Parar de partilhar")');
  await A.click('.share-box button:has-text("Parar mesmo")');
  await C.waitForSelector('.launch-card h1:has-text("Sessão terminada")', { timeout: 8000 });
  assert.strictEqual((await owner({ op: 'snapshot' })).ok, true, 'o dono continua com o projeto');
  assert.ok((await server()).text[id.a1].includes('(ao vivo)'), 'tudo o que foi escrito ficou gravado');

  assert.deepStrictEqual(errors, [], errors.join('\n'));
  await browser.close();
  console.log('e2e8 (editar em conjunto) OK');
})().catch((e) => { console.error('FALHOU:', e.message); process.exit(1); });
