// Testes dos scripts de release (versão e latest.json), sem rede nem GitHub.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, writeFileSync, cpSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { versionFromTag, patchCargo, patchConf } from '../scripts/set-version.mjs';
import { buildLatest } from '../scripts/make-latest-json.mjs';

const root = resolve(fileURLToPath(new URL('..', import.meta.url)));
let fails = 0;
const t = (name, fn) => { try { fn(); } catch (e) { fails++; console.error('FALHOU', name, '\n ', e.message); } };

t('tags válidas e inválidas', () => {
  assert.equal(versionFromTag('v1.2.3'), '1.2.3');
  assert.equal(versionFromTag('0.10.0'), '0.10.0');
  assert.equal(versionFromTag('v1.2.3-beta.1'), '1.2.3-beta.1');
  for (const bad of ['', 'v1', 'v1.2', 'v1.2.3.4', 'va.b.c', 'v1.2.3 ', ' v1.2.3', 'v01.2.3', 'v1.2.3-', 'v1.2.3-a b', 'v1.2.3;rm']) {
    assert.equal(versionFromTag(bad), null, JSON.stringify(bad));
  }
});

t('Cargo: só muda a versão do pacote', () => {
  const src = '[package]\nname = "x"\nversion = "0.0.1"\n\n[dependencies]\nserde = { version = "1" }\nversion = "9"\n\n[build-dependencies]\nversion = "3"\n';
  const out = patchCargo(src, '1.2.3');
  assert.equal(out, src.replace('version = "0.0.1"', 'version = "1.2.3"'));
  assert.throws(() => patchCargo('[dependencies]\nversion = "1"\n', '1.0.0'), /version/);
});

t('tauri.conf: muda a versão e mantém o resto', () => {
  const out = JSON.parse(patchConf('{"productName":"A","version":"0.0.1","plugins":{"updater":{"pubkey":""}}}', '2.0.0'));
  assert.deepEqual(out, { productName: 'A', version: '2.0.0', plugins: { updater: { pubkey: '' } } });
});

t('set-version no projeto real (cópia)', () => {
  const dir = mkdtempSync(join(tmpdir(), 'sfrel-'));
  mkdirSync(join(dir, 'src-tauri'));
  for (const f of ['tauri.conf.json', 'Cargo.toml']) cpSync(join(root, 'src-tauri', f), join(dir, 'src-tauri', f));
  execFileSync('node', [join(root, 'scripts/set-version.mjs'), 'v3.4.5', dir]);
  assert.equal(JSON.parse(readFileSync(join(dir, 'src-tauri/tauri.conf.json'), 'utf8')).version, '3.4.5');
  assert.match(readFileSync(join(dir, 'src-tauri/Cargo.toml'), 'utf8'), /^version = "3\.4\.5"$/m);
  const bad = spawnSync('node', [join(root, 'scripts/set-version.mjs'), 'main', dir]);
  assert.notEqual(bad.status, 0);
  assert.match(bad.stderr.toString(), /não é uma versão válida/);
});

t('latest.json: formato que o Tauri espera', () => {
  const j = buildLatest({ repo: 'ana/sf', tag: 'v1.2.3', installerName: 'ScriptForge_1.2.3_x64-setup.exe', signature: ' dW50cnVzdGVk\n', notes: '  - novo\n', now: new Date('2026-12-31T10:00:00Z') });
  assert.deepEqual(j, {
    version: '1.2.3',
    notes: '- novo',
    pub_date: '2026-12-31T10:00:00.000Z',
    platforms: { 'windows-x86_64': { signature: 'dW50cnVzdGVk', url: 'https://github.com/ana/sf/releases/download/v1.2.3/ScriptForge_1.2.3_x64-setup.exe' } },
  });
  assert.equal(buildLatest({ repo: 'a/b', tag: 'v1.0.0', installerName: 'a.exe', signature: 's', notes: 'x'.repeat(9000) }).notes.length, 4000);
});

t('latest.json recusa entradas perigosas', () => {
  const ok = { repo: 'ana/sf', tag: 'v1.2.3', installerName: 'a-setup.exe', signature: 's' };
  for (const bad of [
    { repo: 'ana' }, { repo: 'ana/sf/x' }, { repo: '../sf' }, { repo: 'ana/..' }, { repo: 'ana/sf?x=1' },
    { tag: 'main' }, { tag: 'v1.2' }, { installerName: 'Script Forge setup.exe' }, { installerName: '../a.exe' }, { installerName: 'a.exe?x' },
    { signature: '  ' },
  ]) assert.throws(() => buildLatest({ ...ok, ...bad }), Error, JSON.stringify(bad));
});

t('latest.json pela linha de comandos', () => {
  const dir = mkdtempSync(join(tmpdir(), 'sflatest-'));
  writeFileSync(join(dir, 'x-setup.exe.sig'), 'c2lnbmF0dXJl\n');
  writeFileSync(join(dir, 'notes.md'), '## Novidades\n- A\n');
  execFileSync('node', [join(root, 'scripts/make-latest-json.mjs'), '--repo', 'ana/sf', '--tag', 'v0.2.0', '--installer', join(dir, 'x-setup.exe'), '--signature', join(dir, 'x-setup.exe.sig'), '--notes', join(dir, 'notes.md'), '--out', join(dir, 'latest.json')]);
  const j = JSON.parse(readFileSync(join(dir, 'latest.json'), 'utf8'));
  assert.equal(j.version, '0.2.0');
  assert.equal(j.platforms['windows-x86_64'].signature, 'c2lnbmF0dXJl');
  assert.equal(j.platforms['windows-x86_64'].url, 'https://github.com/ana/sf/releases/download/v0.2.0/x-setup.exe');
  const missing = spawnSync('node', [join(root, 'scripts/make-latest-json.mjs'), '--repo', 'ana/sf']);
  assert.notEqual(missing.status, 0);
});

console.log(fails ? `${fails} falhas` : 'unit-release OK');
process.exit(fails ? 1 : 0);
