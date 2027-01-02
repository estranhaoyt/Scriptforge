import { tCore as tr } from './i18n-core';
import type { Peer } from './types';
import { project } from './project.svelte';

const TABS: Record<string, string> = {
  script: 'no guião',
  board: 'no quadro',
  characters: 'nas personagens',
  locations: 'nos locais',
  notes: 'nas notas',
  mindmap: 'no mapa mental',
  presentations: 'nas apresentações',
  stats: 'nas estatísticas',
  trash: 'no lixo',
};

/** "Rui — no guião, Cena 3": o sítio onde a pessoa está a trabalhar. */
export function whereIs(p: Peer): string {
  if (!p.online) return tr('sem ligação');
  const tab = p.presence.tab ? tr(TABS[p.presence.tab] ?? '') : '';
  const sc = project.script(p.presence.script ?? null);
  const unit = p.presence.unit ? sc?.script.units.find((u) => u.id === p.presence.unit)?.title : '';
  return [tab || tr('online'), p.presence.tab === 'script' && unit ? unit : ''].filter(Boolean).join(', ');
}

export const initials = (name: string) =>
  name
    .trim()
    .split(/\s+/)
    .slice(0, 2)
    .map((w) => Array.from(w)[0]?.toUpperCase() ?? '')
    .join('') || '?';
