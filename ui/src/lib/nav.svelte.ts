import type { Id } from './types';

class Nav {
  tab = $state<'script' | 'characters'>('script');
  scriptId = $state<Id | null>(null);
  unitId = $state<Id | null>(null);
  characterId = $state<Id | null>(null);
  peekId = $state<Id | null>(null);

  openCharacter(id: Id) {
    this.characterId = id;
    this.tab = 'characters';
  }
  openScene(script: Id, unit: Id | null) {
    this.scriptId = script;
    this.unitId = unit;
    this.tab = 'script';
  }
}
export const nav = new Nav();
