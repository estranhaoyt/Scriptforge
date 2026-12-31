import { host } from './host.svelte';
import { defaultSettings, kindSettings, languageFor, type KindSettings, type ScriptLang, type Settings } from './settings';
import type { ScriptKind } from './types';

/** As definições em uso: vêm do Rust com o estado da aplicação; sem elas (modo de desenvolvimento) valem as predefinidas. */
class SettingsState {
  value = $derived<Settings>(host.app?.settings ?? defaultSettings());
  forKind = (kind: ScriptKind): KindSettings => kindSettings(this.value, kind);
  langFor = (kind: ScriptKind): ScriptLang => languageFor(this.value, kind);
}

export const settings = new SettingsState();
