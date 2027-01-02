// Tradução da interface. O texto original (português) é a própria chave: `t('Guardar')`.
// Em inglês procura-se no dicionário (`i18n.en.ts`); se faltar, mostra-se o português e não há erro.
// Parâmetros: `t('Há {n} cenas', { n: 3 })`. Não importa mais nada da app, para poder ser usado em qualquer ficheiro.
// Quando a língua muda, a app recria a árvore de componentes (`{#key i18n.lang}` em App.svelte), por isso
// também os textos calculados fora dos componentes (tutorial, estatísticas) aparecem na língua certa.
import { tCore, setUiLangCore, type UiLang } from './i18n-core';

export type { UiLang };

class I18n {
  /** Língua da interface; quem lê as definições põe-na aqui. */
  lang = $state<UiLang>('pt-PT');
}
export const i18n = new I18n();

export function setUiLanguage(lang: string | undefined) {
  setUiLangCore(lang);
  const next: UiLang = lang === 'en' ? 'en' : 'pt-PT';
  if (i18n.lang !== next) i18n.lang = next;
}

export function t(key: string, params?: Record<string, string | number>): string {
  void i18n.lang; // dependência reativa
  return tCore(key, params);
}

/** Singular/plural: `tn(n, '{n} cena', '{n} cenas')`. */
export function tn(n: number, one: string, other: string): string {
  return t(n === 1 ? one : other, { n });
}
