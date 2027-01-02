import { tCore as tr } from './i18n-core';
import type { ApiResponse } from './types';

declare global {
  interface Window {
    __TAURI_INTERNALS__?: { invoke: (cmd: string, args?: unknown) => Promise<unknown> };
  }
}

/**
 * Convidado: a chave secreta que o servidor deu ao entrar. Vive só neste separador (sessionStorage):
 * fechar o separador sai da sessão, e duas pessoas no mesmo computador não partilham a chave.
 */
const KEY = 'sf_key';
function storage(): Storage | null {
  try {
    return window.sessionStorage;
  } catch {
    return null;
  }
}
export const actorKey = {
  get: (): string | null => storage()?.getItem(KEY) ?? null,
  set: (k: string) => storage()?.setItem(KEY, k),
  clear: () => storage()?.removeItem(KEY),
};

/** Comandos próprios do shell desktop (atualizações). No navegador não existem: devolve `null`. */
export async function native<T = unknown>(cmd: string, args?: Record<string, unknown>): Promise<T | null> {
  if (!window.__TAURI_INTERNALS__) return null;
  return (await window.__TAURI_INTERNALS__.invoke(cmd, args)) as T;
}

/** Mesma API em dois transportes: `invoke` no Tauri, HTTP no servidor (de desenvolvimento ou de partilha). */
export async function call<T = unknown>(request: Record<string, unknown>): Promise<ApiResponse<T>> {
  const body = JSON.stringify(request);
  if (window.__TAURI_INTERNALS__) {
    const out = await window.__TAURI_INTERNALS__.invoke('api', { body });
    return JSON.parse(out as string);
  }
  const headers: Record<string, string> = { 'Content-Type': 'application/json' };
  const key = actorKey.get();
  if (key) headers['X-Actor-Key'] = key;
  const res = await fetch('/api', { method: 'POST', headers, body });
  // 401/403/413 trazem JSON com `code` e `error`: a interface mostra a mensagem em vez de "HTTP 401".
  try {
    return (await res.json()) as ApiResponse<T>;
  } catch {
    throw new Error(tr('O servidor não respondeu como esperado (HTTP {status}).', { status: res.status }));
  }
}

export interface Joined { key: string; id: number; role: 'editor' | 'viewer'; name: string; color: string }

/** Entrar num projeto partilhado com o convite do endereço. Guarda a chave neste separador. */
export async function joinSession(token: string, name: string): Promise<ApiResponse<Joined>> {
  const res = await fetch('/join', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ token, name }) });
  let r: ApiResponse<Joined>;
  try {
    r = await res.json();
  } catch {
    throw new Error(tr('O servidor não respondeu como esperado (HTTP {status}).', { status: res.status }));
  }
  if (r.ok && r.data) actorKey.set(r.data.key);
  return r;
}

/** No Tauri as imagens vêm do esquema `sfasset` (Windows: http://sfasset.localhost); no dev-server, de /asset. */
export function assetUrl(hash: string): string {
  if (window.__TAURI_INTERNALS__) {
    return navigator.userAgent.includes('Windows') ? `http://sfasset.localhost/${hash}` : `sfasset://localhost/${hash}`;
  }
  return `/asset/${hash}`;
}

export function fileToBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onerror = () => reject(r.error);
    r.onload = () => resolve(String(r.result).split(',')[1] ?? '');
    r.readAsDataURL(file);
  });
}
