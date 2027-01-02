#!/usr/bin/env node
// Põe a versão da tag (v1.2.3) no Tauri e no Cargo, para o instalador e a app dizerem o mesmo.
// Uso: node scripts/set-version.mjs v1.2.3 [pasta-raiz]
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

// MAJOR.MINOR.PATCH, com pré-lançamento opcional (-beta.1). Igual a `app_core::updates::version_from_tag`.
const SEMVER = /^(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})(?:-[0-9A-Za-z.-]+)?$/;

export function versionFromTag(tag) {
  const v = tag.startsWith('v') ? tag.slice(1) : tag;
  return SEMVER.test(v) ? v : null;
}

export function patchConf(text, version) {
  const conf = JSON.parse(text);
  conf.version = version;
  return JSON.stringify(conf, null, 2) + '\n';
}

/** Só mexe na linha `version` da secção [package]; o resto do ficheiro fica igual. */
export function patchCargo(text, version) {
  const lines = text.split('\n');
  let inPackage = false;
  let done = false;
  const out = lines.map((line) => {
    const section = line.match(/^\s*\[(.+)\]\s*$/);
    if (section) inPackage = section[1] === 'package';
    if (inPackage && !done && /^version\s*=/.test(line)) {
      done = true;
      return `version = "${version}"`;
    }
    return line;
  });
  if (!done) throw new Error('Não encontrei `version` na secção [package] do Cargo.toml.');
  return out.join('\n');
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [tag, root = '.'] = process.argv.slice(2);
  const version = tag && versionFromTag(tag);
  if (!version) {
    console.error(`A tag «${tag ?? ''}» não é uma versão válida (esperava v1.2.3).`);
    process.exit(1);
  }
  const confPath = join(root, 'src-tauri', 'tauri.conf.json');
  const cargoPath = join(root, 'src-tauri', 'Cargo.toml');
  writeFileSync(confPath, patchConf(readFileSync(confPath, 'utf8'), version));
  writeFileSync(cargoPath, patchCargo(readFileSync(cargoPath, 'utf8'), version));
  console.log(`Versão ${version}`);
}
