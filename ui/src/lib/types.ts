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
export interface Location { entity: 'location'; name: string; description: string; gallery: { media: Id; section: GallerySection }[] }
export interface Note { entity: 'note'; title: string; body: string }
export interface Script { entity: 'script'; name: string; kind: ScriptKind; units: Unit[] }
export type NodeTarget = { type: 'ref'; entity: Id } | { type: 'free'; text: string };
export interface MindNode { id: Id; target: NodeTarget; x: number; y: number }
export interface MindEdge { id: Id; from: Id; to: Id; label: string | null; directed: boolean }
export interface MindGroup { id: Id; name: string; x: number; y: number; w: number; h: number }
export interface MindMap { entity: 'mind_map'; name: string; nodes: MindNode[]; edges: MindEdge[]; groups: MindGroup[] }
export interface Media { entity: 'media'; hash: string; name: string; mime: string }
export type SlideLayout = 'title' | 'grid' | 'focus';
export type SlideItem = { type: 'entity'; target: Id } | { type: 'image'; media: Id } | { type: 'text'; text: string };
export interface Slide { id: Id; layout: SlideLayout; title: string; items: SlideItem[] }
export interface Presentation { entity: 'presentation'; name: string; slides: Slide[] }
export type Entity = Character | Location | Note | Script | MindMap | Presentation | Media;

export interface Entry { id: Id; rev: number; deleted: boolean; entity: Entity; tags: string[] }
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
  place: 'script' | 'mindmap' | 'gallery' | 'slide';
  unit: Id | null;
  block: Id | null;
  node: Id | null;
  slide: Id | null;
}

export type Command = { cmd: string } & Record<string, unknown>;

export interface ApiResponse<T = unknown> {
  ok: boolean;
  error?: string;
  snapshot?: Snapshot;
  data?: T;
}
