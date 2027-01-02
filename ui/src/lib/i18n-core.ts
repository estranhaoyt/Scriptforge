// Núcleo da tradução, sem runas do Svelte, para poder ser usado também em módulos puros (testados em node).
// Os componentes usam `t` de `i18n.svelte.ts`, que faz o mesmo mas também avisa o Svelte quando a língua muda.
import { EN } from './i18n.en';

export type UiLang = 'pt-PT' | 'en';

let current: UiLang = 'pt-PT';
export const getUiLang = (): UiLang => current;
export const setUiLangCore = (lang: string | undefined) => {
  current = lang === 'en' ? 'en' : 'pt-PT';
};

export function tCore(key: string, params?: Record<string, string | number>): string {
  let s = current === 'en' ? (EN[key] ?? key) : key;
  if (params) s = s.replace(/\{(\w+)\}/g, (m, k: string) => (k in params ? String(params[k]) : m));
  return s;
}
