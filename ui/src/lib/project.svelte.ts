import { call } from './backend';
import type { ApiResponse, Backlink, Character, Command, Entry, Id, Media, Profile, Script, Snapshot } from './types';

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
  dispatch = (command: Command) => this.send({ op: 'dispatch', command });
  transaction = (commands: Command[]) => this.send({ op: 'transaction', commands });
  undo = async () => {
    await this.flushAll();
    return this.send({ op: 'undo' });
  };
  redo = async () => {
    await this.flushAll();
    return this.send({ op: 'redo' });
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
  private flushAll = () => Promise.all([...this.flushers].map((f) => f()));
}

export const project = new ProjectState();
export const newId = () => crypto.randomUUID();
