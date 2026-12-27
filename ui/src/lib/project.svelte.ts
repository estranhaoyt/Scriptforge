import { call } from './backend';
import type { ApiResponse, Backlink, Character, Command, Entry, Id, Location, Media, MindMap, Note, Presentation, Profile, Script, Snapshot } from './types';

type Listener = () => void;

/** Estado do projeto na interface: espelho só de leitura do store Rust. Toda a escrita é por comando. */
class ProjectState {
  snap = $state<Snapshot | null>(null);
  error = $state<string | null>(null);
  busy = $state(0);
  private listeners = new Set<Listener>();

  entries = $derived(this.snap?.entries ?? []);
  byId = $derived(new Map<Id, Entry>(this.entries.map((e) => [e.id, e])));
  profiles = $derived<Profile[]>(this.snap?.profiles ?? []);
  characters = $derived(
    this.entries
      .filter((e) => e.entity.entity === 'character' && !e.deleted)
      .sort((a, b) => (a.entity as Character).name.localeCompare((b.entity as Character).name, 'pt')),
  );
  locations = $derived(
    this.entries
      .filter((e) => e.entity.entity === 'location' && !e.deleted)
      .sort((a, b) => (a.entity as Location).name.localeCompare((b.entity as Location).name, 'pt')),
  );
  notes = $derived(
    this.entries
      .filter((e) => e.entity.entity === 'note' && !e.deleted)
      .sort((a, b) => (a.entity as Note).title.localeCompare((b.entity as Note).title, 'pt')),
  );
  maps = $derived(
    this.entries
      .filter((e) => e.entity.entity === 'mind_map' && !e.deleted)
      .sort((a, b) => (a.entity as MindMap).name.localeCompare((b.entity as MindMap).name, 'pt')),
  );
  presentations = $derived(
    this.entries
      .filter((e) => e.entity.entity === 'presentation' && !e.deleted)
      .sort((a, b) => (a.entity as Presentation).name.localeCompare((b.entity as Presentation).name, 'pt')),
  );
  /** Todas as etiquetas em uso (de itens vivos), com quantas vezes aparecem. */
  allTags = $derived.by(() => {
    const m = new Map<string, number>();
    for (const e of this.entries) if (!e.deleted) for (const t of e.tags ?? []) m.set(t, (m.get(t) ?? 0) + 1);
    return [...m.entries()].sort((a, b) => a[0].localeCompare(b[0], 'pt')).map(([tag, count]) => ({ tag, count }));
  });
  tagsOf = (id: Id): string[] => this.byId.get(id)?.tags ?? [];
  /** O que está no lixo (as imagens ficam de fora: vivem na galeria de quem as usa). */
  trashed = $derived(this.entries.filter((e) => e.deleted && e.entity.entity !== 'media'));
  kindOf = (id: Id): string | null => this.byId.get(id)?.entity.entity ?? null;
  scripts = $derived(this.entries.filter((e) => e.entity.entity === 'script' && !e.deleted));

  /** Nome atual de uma entidade (ou null se não existe). Fonte única: renomear muda-o em todo o lado. */
  nameOf = (id: Id): string | null => {
    const e = this.byId.get(id);
    if (!e) return null;
    const en = e.entity;
    return en.entity === 'note' ? en.title : (en as { name: string }).name;
  };
  isMissing = (id: Id): boolean => {
    const e = this.byId.get(id);
    return !e || e.deleted;
  };
  media = (id: Id): Media | null => {
    const e = this.byId.get(id)?.entity;
    return e && e.entity === 'media' ? e : null;
  };
  script = (id: Id | null): { id: Id; script: Script } | null => {
    if (!id) return null;
    const e = this.byId.get(id);
    return e && e.entity.entity === 'script' && !e.deleted ? { id, script: e.entity } : null;
  };
  profileOf = (kind: string): Profile | undefined => this.profiles.find((p) => p.kind === kind);

  /** Notifica quem precisa de reagir a mudanças fora do ciclo do Svelte (nós do editor). */
  subscribe(fn: Listener) {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  private apply<T>(res: ApiResponse<T>): ApiResponse<T> {
    // As respostas podem chegar fora de ordem: nunca voltar a um estado mais antigo.
    if (res.snapshot && res.snapshot.seq >= (this.snap?.seq ?? -1)) {
      this.snap = res.snapshot;
      this.listeners.forEach((l) => l());
    }
    this.error = res.ok ? null : (res.error ?? 'erro desconhecido');
    return res;
  }

  async send<T = unknown>(request: Record<string, unknown>): Promise<ApiResponse<T>> {
    this.busy++;
    try {
      return this.apply(await call<T>(request));
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
      return { ok: false, error: this.error };
    } finally {
      this.busy--;
    }
  }

  load = () => this.send({ op: 'snapshot' });
  /** Larga o projeto atual (ao trocar ou fechar). */
  reset() {
    this.snap = null;
    this.error = null;
    this.epoch++;
    this.historyMoves = 0;
    this.flushers.clear();
  }
  dispatch = (command: Command) => this.send({ op: 'dispatch', command });
  transaction = (commands: Command[]) => this.send({ op: 'transaction', commands });
  /** Quantas vezes o utilizador desfez/refez (o tutorial usa isto). */
  historyMoves = $state(0);
  /** Sobe quando o histórico muda o conteúdo de fora (undo/redo): é o único momento em que o editor recarrega. */
  epoch = $state(0);
  undo = async () => {
    await this.flushAll();
    const r = await this.send({ op: 'undo' });
    if (r.ok) {
      this.historyMoves++;
      this.epoch++;
    }
    return r;
  };
  redo = async () => {
    await this.flushAll();
    const r = await this.send({ op: 'redo' });
    if (r.ok) {
      this.historyMoves++;
      this.epoch++;
    }
    return r;
  };
  /** Consulta pura: não mexe no snapshot, por isso pode ser chamada de dentro de efeitos. */
  backlinks = async (id: Id): Promise<Backlink[]> => {
    try {
      const r = await call<Backlink[]>({ op: 'backlinks', id });
      return r.data ?? [];
    } catch {
      return [];
    }
  };

  notice = $state<{ text: string; undo: boolean } | null>(null);
  private noticeTimer: ReturnType<typeof setTimeout> | undefined;
  notify(text: string, undo = false) {
    this.notice = { text, undo };
    clearTimeout(this.noticeTimer);
    this.noticeTimer = setTimeout(() => (this.notice = null), 6000);
  }

  /** O editor regista aqui como gravar o que está pendente antes de um undo global. */
  flushers = new Set<() => Promise<void>>();
  flushAll = () => Promise.all([...this.flushers].map((f) => f()));
}

export const project = new ProjectState();
export const newId = () => crypto.randomUUID();
