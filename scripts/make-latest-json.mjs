#!/usr/bin/env node
// Gera o `latest.json` que a app lê para saber se há versão nova.
// Uso: node scripts/make-latest-json.mjs --repo dono/repo --tag v1.2.3 --installer <ficheiro-setup.exe> \
//        --signature <ficheiro.sig> [--notes <ficheiro.md>] [--out latest.json]
import { readFileSync, writeFileSync } from 'node:fs';
import { basename } from 'node:path';
import { pathToFileURL } from 'node:url';
import { versionFromTag } from './set-version.mjs';

const REPO = /^[A-Za-z0-9_.-]{1,100}\/[A-Za-z0-9_.-]{1,100}$/;
// O GitHub troca espaços e outros caracteres no nome dos ficheiros ao carregá-los: recusa-se o que mudaria.
const ASSET = /^[A-Za-z0-9_.-]+$/;

export function buildLatest({ repo, tag, installerName, signature, notes = '', now = new Date() }) {
  if (!REPO.test(repo) || repo.split('/').some((p) => p === '.' || p === '..')) throw new Error(`Repositório inválido: «${repo}».`);
  const version = versionFromTag(tag);
  if (!version) throw new Error(`A tag «${tag}» não é uma versão válida (esperava v1.2.3).`);
  if (!ASSET.test(installerName)) throw new Error(`O nome do instalador «${installerName}» tem caracteres que o GitHub altera ao carregar.`);
  const sig = signature.trim();
  if (!sig) throw new Error('A assinatura está vazia.');
  return {
    version,
    notes: notes.trim().slice(0, 4000),
    pub_date: now.toISOString(),
    platforms: {
      'windows-x86_64': {
        signature: sig,
        url: `https://github.com/${repo}/releases/download/${encodeURIComponent(tag)}/${encodeURIComponent(installerName)}`,
      },
    },
  };
}

function arg(name) {
  const i = process.argv.indexOf(`--${name}`);
  return i > 0 ? process.argv[i + 1] : undefined;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const need = (n) => arg(n) ?? (() => { throw new Error(`Falta --${n}.`); })();
    const installer = need('installer');
    const json = buildLatest({
      repo: need('repo'),
      tag: need('tag'),
      installerName: basename(installer),
      signature: readFileSync(need('signature'), 'utf8'),
      notes: arg('notes') ? readFileSync(arg('notes'), 'utf8') : '',
    });
    writeFileSync(arg('out') ?? 'latest.json', JSON.stringify(json, null, 2) + '\n');
    console.log(`latest.json: versão ${json.version}`);
  } catch (e) {
    console.error(e.message);
    process.exit(1);
  }
}
