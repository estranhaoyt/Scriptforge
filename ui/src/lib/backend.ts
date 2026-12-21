import type { ApiResponse } from './types';

declare global {
  interface Window {
    __TAURI_INTERNALS__?: { invoke: (cmd: string, args?: unknown) => Promise<unknown> };
  }
}

/** Mesma API em dois transportes: `invoke` no Tauri, HTTP no servidor de desenvolvimento. */
export async function call<T = unknown>(request: Record<string, unknown>): Promise<ApiResponse<T>> {
  const body = JSON.stringify(request);
  if (window.__TAURI_INTERNALS__) {
    const out = await window.__TAURI_INTERNALS__.invoke('api', { body });
    return JSON.parse(out as string);
  }
  const res = await fetch('/api', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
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
