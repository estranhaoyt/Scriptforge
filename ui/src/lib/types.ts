// Espelho dos tipos Rust (crate `domain`). As regras vivem no Rust; aqui só a forma dos dados.

export type Id = string;
export type ScriptKind = 'film' | 'series' | 'dubbing' | 'comic' | 'stage' | 'video' | 'radio';
export type GallerySection = 'references' | 'expressions' | 'wardrobe' | { other: string };

export type Inline = { type: 'text'; text: string } | { type: 'ref'; target: Id };
export interface Block { id: Id; kind: string; content: Inline[] }
export interface Unit { id: Id; title: string; blocks: Block[] }

export interface Character {
  entity: 'character';
  name: string;
  description: string;
  arc: string;
  gallery: { media: Id; section: GallerySection }[];
}
export interface Location { entity: 'location'; name: string; description: string }
export interface Note { entity: 'note'; title: string; body: string }
export interface Script { entity: 'script'; name: string; kind: ScriptKind; units: Unit[] }
export interface MindMap { entity: 'mind_map'; name: string }
export interface Media { entity: 'media'; hash: string; name: string; mime: string }
export type Entity = Character | Location | Note | Script | MindMap | Media;

export interface Entry { id: Id; rev: number; deleted: boolean; entity: Entity }
export interface Profile { kind: ScriptKind; unit_label: string; block_kinds: string[] }

export interface Snapshot {
  seq: number;
  name: string;
  can_undo: boolean;
  can_redo: boolean;
  profiles: Profile[];
  entries: Entry[];
}

export interface Backlink {
  source: Id;
  place: 'script' | 'mindmap' | 'gallery';
  unit: Id | null;
  block: Id | null;
  node: Id | null;
}

export type Command = { cmd: string } & Record<string, unknown>;

export interface ApiResponse<T = unknown> {
  ok: boolean;
  error?: string;
  snapshot?: Snapshot;
  data?: T;
}
