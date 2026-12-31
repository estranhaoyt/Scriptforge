// Espelho dos tipos Rust (crate `domain`). As regras vivem no Rust; aqui só a forma dos dados.

export type Id = string;
export type ScriptKind = 'film' | 'series' | 'dubbing' | 'comic' | 'stage' | 'video' | 'radio';
export type GallerySection = 'references' | 'expressions' | 'wardrobe' | { other: string };

export type Inline = { type: 'text'; text: string } | { type: 'ref'; target: Id };
/** Tempo de entrada e saída de uma fala, em milissegundos desde o início do material. */
export interface Timecode { start_ms: number; end_ms?: number | null }
export interface Block { id: Id; kind: string; content: Inline[]; tc?: Timecode | null }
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
  /** Último evento do projeto que este estado já inclui. */
  ev?: number;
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

export type Role = 'owner' | 'editor' | 'viewer';
export interface Presence { tab?: string | null; script?: Id | null; unit?: Id | null; block?: Id | null }
export interface Peer { id: number; name: string; color: string; role: Role; online: boolean; me: boolean; presence: Presence }
export interface Invite { role: Role; token: string }
/** Quem está a partilhar o projeto: vem em todas as respostas. */
export interface CollabInfo {
  sharing: boolean;
  ev: number;
  me?: { id: number; role: Role; color: string };
  peers: Peer[];
  /** Só o dono as vê. */
  invites?: Invite[];
}
/** O que mudou desde o último evento que a interface viu. */
export interface Delta { seq: number; ev: number; entries: Entry[]; removed: Id[] }

export interface ApiResponse<T = unknown> {
  ok: boolean;
  error?: string;
  /** `forbidden`: sem permissão. `unauthorized`: a sessão terminou ou falta o convite. */
  code?: 'forbidden' | 'unauthorized' | string;
  seq?: number;
  snapshot?: Snapshot;
  data?: T;
  collab?: CollabInfo;
  delta?: Delta;
  /** O servidor já não tem o registo do que mudou: `snapshot` traz o projeto inteiro. */
  reset?: boolean;
  /** Só na resposta a `share_start`: onde o servidor de rede escuta. */
  net?: { port: number; addrs: string[] };
}
