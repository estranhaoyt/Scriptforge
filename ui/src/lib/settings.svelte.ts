import { host } from './host.svelte';
import { blockLabelFor } from './labels';
import { defaultSettings, kindSettings, languageFor, type KindSettings, type ScriptLang, type Settings } from './settings';
import type { ScriptKind } from './types';

/** As definições em uso: vêm do Rust com o estado da aplicação; sem elas (modo de desenvolvimento) valem as predefinidas. */
class SettingsState {
  value = $derived<Settings>(host.app?.settings ?? defaultSettings());
  forKind = (kind: ScriptKind): KindSettings => kindSettings(this.value, kind);
  langFor = (kind: ScriptKind): ScriptLang => languageFor(this.value, kind);
  /** Nome de um tipo de bloco: o que a pessoa definiu, ou o nome de origem. */
  blockLabel = (kind: ScriptKind | string, block: string): string => this.value.kinds?.[kind]?.labels?.[block]?.trim() || blockLabelFor(kind, block);
  /** Os tipos de bloco que entram no Tab: os do perfil menos os escondidos nas definições. */
  visibleBlocks = (kind: ScriptKind | string, all: string[]): string[] => {
    const hidden = this.value.kinds?.[kind]?.hidden_blocks ?? [];
    const shown = all.filter((b) => !hidden.includes(b));
    return shown.length ? shown : all;
  };
  /** O ecrã de definições está aberto. */
  open = $state(false);
}

export const settings = new SettingsState();
