import type { Id } from './types';

export type Tab = 'script' | 'board' | 'characters' | 'locations' | 'notes' | 'mindmap' | 'presentations' | 'stats' | 'trash';

class Nav {
  tab = $state<Tab>('script');
  scriptId = $state<Id | null>(null);
  unitId = $state<Id | null>(null);
  characterId = $state<Id | null>(null);
  locationId = $state<Id | null>(null);
  noteId = $state<Id | null>(null);
  mapId = $state<Id | null>(null);
  /** Nó do mapa a destacar ao chegar de outro separador. */
  nodeId = $state<Id | null>(null);
  presentationId = $state<Id | null>(null);
  /** Pesquisa global aberta (Ctrl+K). */
  searching = $state(false);
  peekId = $state<Id | null>(null);

  reset() {
    this.tab = 'script';
    this.scriptId = this.unitId = this.characterId = this.locationId = this.noteId = this.mapId = this.nodeId = this.presentationId = this.peekId = null;
  }
  openCharacter(id: Id) {
    this.characterId = id;
    this.tab = 'characters';
  }
  openLocation(id: Id) {
    this.locationId = id;
    this.tab = 'locations';
  }
  openNote(id: Id) {
    this.noteId = id;
    this.tab = 'notes';
  }
  openMap(id: Id, node: Id | null = null) {
    this.mapId = id;
    this.nodeId = node;
    this.tab = 'mindmap';
  }
  /** Abre qualquer entidade no separador certo. */
  openEntity(id: Id, kind: string) {
    if (kind === 'character') this.openCharacter(id);
    else if (kind === 'location') this.openLocation(id);
    else if (kind === 'note') this.openNote(id);
    else if (kind === 'mind_map') this.openMap(id);
    else if (kind === 'presentation') {
      this.presentationId = id;
      this.tab = 'presentations';
    }
    else if (kind === 'script') this.openScene(id, null);
  }
  openScene(script: Id, unit: Id | null) {
    this.scriptId = script;
    this.unitId = unit;
    this.tab = 'script';
  }
}
export const nav = new Nav();
