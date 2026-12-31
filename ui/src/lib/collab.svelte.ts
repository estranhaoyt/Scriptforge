import { actorKey, call } from './backend';
import { project } from './project.svelte';
import type { CollabInfo, Id, Invite, Peer, Presence, Role } from './types';

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** Quem está a trabalhar neste projeto e como a interface se mantém em sintonia com essas pessoas. */
class Collab {
  /** O projeto está partilhado (para o dono) ou eu entrei num partilhado (convidado). */
  sharing = $state(false);
  me = $state<{ id: number; role: Role; color: string } | null>(null);
  peers = $state<Peer[]>([]);
  /** Só o dono as vê. */
  invites = $state<Invite[]>([]);
  /** Onde o servidor de rede escuta (para montar as ligações de convite). */
  net = $state<{ port: number; addrs: string[] } | null>(null);
  /** Esta janela é de um convidado (tem chave), não do dono. */
  guest = $state(false);
  /** A sessão terminou (foste removido, ou a partilha acabou). Mostra o motivo. */
  ended = $state<string | null>(null);
  /** Sem rede ou o anfitrião desligou: a interface mostra "a tentar ligar…". */
  offline = $state(false);

  /** Último evento do projeto que a interface já incorporou. */
  ev = 0;
  /** Onde estou a trabalhar (vai com cada pergunta ao servidor). */
  private presence: Presence = {};
  private running = false;
  private fails = 0;
  private epoch = 0;

  readonly canWrite = $derived(this.me?.role !== 'viewer');
  readonly others = $derived(this.peers.filter((p) => !p.me));
  readonly others_online = $derived(this.others.filter((p) => p.online));

  ingest(c: CollabInfo) {
    this.sharing = c.sharing;
    if (c.me) this.me = c.me;
    this.peers = c.peers;
    this.invites = c.invites ?? [];
  }

  /** O estado que a interface já tem inclui os eventos até `ev`. */
  seen(ev: number | undefined) {
    if (ev !== undefined && ev > this.ev) this.ev = ev;
  }

  setPresence(p: Partial<Presence>) {
    const next = { ...this.presence, ...p };
    if (JSON.stringify(next) !== JSON.stringify(this.presence)) this.presence = next;
  }

  /** O que cada pessoa está a editar num bloco (para marcar o cursor dos outros no guião). */
  peersAtBlock = $derived.by(() => {
    const m = new Map<Id, Peer[]>();
    for (const p of this.others) {
      const b = p.presence.block;
      if (b && p.online) m.set(b, [...(m.get(b) ?? []), p]);
    }
    return m;
  });

  end(reason: string) {
    this.ended = reason;
    this.running = false;
    actorKey.clear();
  }

  /** Começa a perguntar ao servidor o que mudou (só faz perguntas enquanto há partilha). */
  start() {
    if (this.running) return;
    this.running = true;
    const epoch = ++this.epoch;
    void this.loop(epoch);
  }
  stop() {
    this.running = false;
    this.epoch++;
  }
  /** Ao fechar ou trocar de projeto. */
  reset() {
    this.stop();
    this.sharing = false;
    this.me = null;
    this.peers = [];
    this.invites = [];
    this.ev = 0;
    this.offline = false;
    this.fails = 0;
    this.presence = {};
  }

  private async loop(epoch: number) {
    while (this.running && epoch === this.epoch) {
      if (!this.sharing && !this.guest) {
        await sleep(500);
        continue;
      }
      try {
        const r = await call({ op: 'presence_set', presence: this.presence, since: this.ev });
        if (!this.running || epoch !== this.epoch) return;
        project.ingest(r);
        this.offline = false;
        this.fails = 0;
      } catch {
        this.offline = true;
        this.fails++;
      }
      // rápido enquanto se vê o ecrã; devagar em segundo plano; a recuar quando falha
      const wait = this.fails ? Math.min(5000, 400 * 2 ** this.fails) : document.hidden ? 1500 : 250;
      await sleep(wait);
    }
  }

  // ---- ações do dono ----
  shareStart = async (name: string) => {
    const r = await project.send({ op: 'share_start', name });
    if (r.ok && r.net) this.net = r.net;
    return r;
  };
  shareStop = () => project.send({ op: 'share_stop' });
  regenerate = () => project.send({ op: 'share_regenerate' });
  kick = (id: number) => project.send({ op: 'kick', id });
  setRole = (id: number, role: Role) => project.send({ op: 'set_role', id, role });
  leave = async () => {
    await project.send({ op: 'leave' });
    actorKey.clear();
  };

  /** Ligação de convite para uma função (o anfitrião escolhe o endereço da rede que quer usar). */
  linkFor(token: string, addr?: string): string {
    const net = this.net;
    const host = addr ?? net?.addrs[0] ?? location.hostname;
    const port = net?.port ?? (location.port || '80');
    return `http://${host}:${port}/?join=${token}`;
  }
}

export const collab = new Collab();
