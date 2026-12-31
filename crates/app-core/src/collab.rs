//! Colaboração: quem está no projeto, o que pode fazer, onde está a trabalhar e o que mudou desde a
//! última vez que cada pessoa perguntou. Vive dentro da `Session`, por isso partilha o mesmo estado e o
//! mesmo histórico; o transporte (HTTP, Tauri) só leva e traz pedidos.

use domain::Id;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};
use store::{Author, LOCAL};

/// O que cada pessoa pode fazer. O dono é quem tem o projeto aberto na sua app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Owner,
    Editor,
    Viewer,
}

impl Role {
    pub fn can_write(self) -> bool {
        !matches!(self, Role::Viewer)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Actor {
    pub id: Author,
    pub role: Role,
}

impl Actor {
    /// A pessoa que está na app onde o projeto está aberto.
    pub const OWNER: Actor = Actor {
        id: LOCAL,
        role: Role::Owner,
    };
}

/// Onde a pessoa está a trabalhar. É efémero: nunca se grava no projeto.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Presence {
    #[serde(default)]
    pub tab: Option<String>,
    #[serde(default)]
    pub script: Option<Id>,
    #[serde(default)]
    pub unit: Option<Id>,
    #[serde(default)]
    pub block: Option<Id>,
}

impl Presence {
    fn sanitize(mut self) -> Self {
        self.tab = self.tab.map(|t| t.chars().take(24).collect());
        self
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Invite {
    pub role: Role,
    pub token: String,
}

struct Participant {
    name: String,
    role: Role,
    key: String,
    last_seen: Instant,
    presence: Presence,
}

#[derive(Serialize)]
pub struct Peer {
    pub id: Author,
    pub name: String,
    pub color: &'static str,
    pub role: Role,
    pub online: bool,
    pub me: bool,
    pub presence: Presence,
}

pub const MAX_PEOPLE: usize = 16;
const LOG_CAP: usize = 4096;
const ONLINE_TTL: Duration = Duration::from_secs(8);

/// Cores distinguíveis nos dois temas; a cor de cada pessoa depende só do seu número.
const COLORS: [&str; 8] = [
    "#e5734a", "#3fa796", "#6c8ee8", "#c76bd1", "#d4a23a", "#d9577a", "#5db35d", "#8a7be0",
];

fn random_hex() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

fn clean_name(name: &str, fallback: String) -> String {
    let n: String = name
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(32)
        .collect();
    if n.is_empty() {
        fallback
    } else {
        n
    }
}

pub struct Collab {
    sharing: bool,
    invites: Vec<Invite>,
    people: BTreeMap<Author, Participant>,
    next: Author,
    /// Número do último evento do projeto. Cresce a cada alteração, de quem for.
    ev: u64,
    log: VecDeque<(u64, Vec<Id>)>,
    ttl: Duration,
}

impl Default for Collab {
    fn default() -> Self {
        Collab {
            sharing: false,
            invites: vec![],
            people: BTreeMap::new(),
            next: 1,
            ev: 0,
            log: VecDeque::new(),
            ttl: ONLINE_TTL,
        }
    }
}

pub enum Delta {
    /// O que mudou desde `since`: entradas atuais e entradas que já não existem.
    Changes { changed: Vec<Id> },
    /// O registo já não chega (ou o servidor reiniciou): é preciso o projeto inteiro.
    Reset,
}

impl Collab {
    pub fn ev(&self) -> u64 {
        self.ev
    }
    pub fn sharing(&self) -> bool {
        self.sharing
    }
    #[cfg(test)]
    pub fn set_ttl(&mut self, ttl: Duration) {
        self.ttl = ttl;
    }

    /// Regista que estes IDs mudaram. Chamado depois de cada evento do `Store`.
    pub fn record(&mut self, changed: Vec<Id>) {
        if changed.is_empty() {
            return;
        }
        self.ev += 1;
        self.log.push_back((self.ev, changed));
        while self.log.len() > LOG_CAP {
            self.log.pop_front();
        }
    }

    pub fn delta(&self, since: u64) -> Delta {
        if since == self.ev {
            return Delta::Changes { changed: vec![] };
        }
        let gap = self.log.front().is_none_or(|(first, _)| *first > since + 1);
        if since > self.ev || gap {
            return Delta::Reset;
        }
        let mut ids: Vec<Id> = self
            .log
            .iter()
            .filter(|(n, _)| *n > since)
            .flat_map(|(_, ids)| ids.iter().copied())
            .collect();
        ids.sort();
        ids.dedup();
        Delta::Changes { changed: ids }
    }

    // ---- partilha ----

    pub fn start(&mut self, owner_name: &str) {
        if !self.sharing {
            self.sharing = true;
            self.invites = vec![
                Invite {
                    role: Role::Editor,
                    token: random_hex(),
                },
                Invite {
                    role: Role::Viewer,
                    token: random_hex(),
                },
            ];
        }
        let name = clean_name(owner_name, "Anfitrião".into());
        self.people
            .entry(LOCAL)
            .and_modify(|p| p.name = name.clone())
            .or_insert(Participant {
                name,
                role: Role::Owner,
                key: String::new(),
                last_seen: Instant::now(),
                presence: Presence::default(),
            });
    }

    /// Termina a partilha: ninguém além do dono continua com acesso.
    pub fn stop(&mut self) {
        self.sharing = false;
        self.invites.clear();
        self.people.retain(|id, _| *id == LOCAL);
        self.people.remove(&LOCAL);
    }

    /// Troca os convites; quem já entrou mantém o acesso.
    pub fn regenerate_invites(&mut self) {
        if self.sharing {
            for i in &mut self.invites {
                i.token = random_hex();
            }
        }
    }

    pub fn invites(&self) -> &[Invite] {
        &self.invites
    }

    /// Entra com um convite. Devolve (ator, chave secreta, nome, cor).
    pub fn join(
        &mut self,
        token: &str,
        name: &str,
    ) -> Result<(Actor, String, String, &'static str), String> {
        if !self.sharing {
            return Err("Esta partilha já terminou.".into());
        }
        let role = self
            .invites
            .iter()
            .find(|i| constant_time_eq(i.token.as_bytes(), token.as_bytes()))
            .map(|i| i.role)
            .ok_or("Esta ligação já não é válida. Pede uma nova.")?;
        if self.people.len() >= MAX_PEOPLE {
            return Err(format!("O projeto já tem {MAX_PEOPLE} pessoas."));
        }
        let id = self.next;
        self.next += 1;
        let key = random_hex();
        let name = clean_name(name, format!("Convidado {id}"));
        self.people.insert(
            id,
            Participant {
                name: name.clone(),
                role,
                key: key.clone(),
                last_seen: Instant::now(),
                presence: Presence::default(),
            },
        );
        Ok((Actor { id, role }, key, name, color_of(id)))
    }

    pub fn authenticate(&self, key: &str) -> Option<Actor> {
        if key.is_empty() || !self.sharing {
            return None;
        }
        self.people
            .iter()
            .find(|(_, p)| !p.key.is_empty() && constant_time_eq(p.key.as_bytes(), key.as_bytes()))
            .map(|(id, p)| Actor {
                id: *id,
                role: p.role,
            })
    }

    /// Quando a pessoa deu sinal de vida e onde está. A partilha tem de estar ativa para o dono contar.
    pub fn touch(&mut self, id: Author, presence: Option<Presence>) {
        if let Some(p) = self.people.get_mut(&id) {
            p.last_seen = Instant::now();
            if let Some(pr) = presence {
                p.presence = pr.sanitize();
            }
        }
    }

    pub fn kick(&mut self, id: Author) -> bool {
        id != LOCAL && self.people.remove(&id).is_some()
    }

    pub fn set_role(&mut self, id: Author, role: Role) -> bool {
        if id == LOCAL || role == Role::Owner {
            return false;
        }
        self.people.get_mut(&id).map(|p| p.role = role).is_some()
    }

    pub fn leave(&mut self, id: Author) {
        if id != LOCAL {
            self.people.remove(&id);
        }
    }

    pub fn peers(&self, me: Author) -> Vec<Peer> {
        let now = Instant::now();
        self.people
            .iter()
            .map(|(id, p)| Peer {
                id: *id,
                name: p.name.clone(),
                color: color_of(*id),
                role: p.role,
                online: now.duration_since(p.last_seen) < self.ttl,
                me: *id == me,
                presence: p.presence.clone(),
            })
            .collect()
    }

    pub fn name_of(&self, id: Author) -> Option<&str> {
        self.people.get(&id).map(|p| p.name.as_str())
    }
}

pub fn color_of(id: Author) -> &'static str {
    COLORS[id as usize % COLORS.len()]
}

/// Comparação sem sair mais cedo, para a chave não se descobrir pelo tempo de resposta.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Id {
        Id::from_u128(n)
    }

    #[test]
    fn invites_roles_keys_and_limits() {
        let mut c = Collab::default();
        assert!(c.join("x", "Ana").is_err(), "sem partilha não se entra");
        c.start("Eu");
        let editor = c
            .invites()
            .iter()
            .find(|i| i.role == Role::Editor)
            .unwrap()
            .token
            .clone();
        let viewer = c
            .invites()
            .iter()
            .find(|i| i.role == Role::Viewer)
            .unwrap()
            .token
            .clone();
        assert_ne!(editor, viewer);
        assert!(c.join("token-errado", "Ana").is_err());

        let (ana, ana_key, name, color) = c.join(&editor, "  Ana\n").unwrap();
        assert_eq!((ana.role, name.as_str()), (Role::Editor, "Ana"));
        assert!(color.starts_with('#'));
        let (rui, rui_key, ..) = c.join(&viewer, "").unwrap();
        assert_eq!(rui.role, Role::Viewer);
        assert_eq!(c.name_of(rui.id), Some("Convidado 2"));
        assert!(!rui.role.can_write() && ana.role.can_write());

        assert_eq!(c.authenticate(&ana_key), Some(ana));
        assert_eq!(c.authenticate(&rui_key), Some(rui));
        assert_eq!(c.authenticate("nao-existe"), None);
        assert_eq!(c.authenticate(""), None, "o dono não tem chave");

        // o dono promove o leitor a editor e depois expulsa a Ana
        assert!(c.set_role(rui.id, Role::Editor));
        assert!(c.authenticate(&rui_key).unwrap().role.can_write());
        assert!(!c.set_role(LOCAL, Role::Viewer) && !c.set_role(rui.id, Role::Owner));
        assert!(c.kick(ana.id));
        assert_eq!(c.authenticate(&ana_key), None);
        assert!(!c.kick(LOCAL), "o dono não se expulsa");

        // novos convites não tiram quem já entrou, mas tornam as ligações antigas inválidas
        c.regenerate_invites();
        assert!(c.join(&editor, "X").is_err());
        assert_eq!(
            c.authenticate(&rui_key),
            Some(Actor {
                id: rui.id,
                role: Role::Editor
            })
        );

        // parar a partilha tira o acesso a todos
        c.stop();
        assert_eq!(c.authenticate(&rui_key), None);
        assert!(c.peers(LOCAL).is_empty() && !c.sharing());
    }

    #[test]
    fn at_most_sixteen_people() {
        let mut c = Collab::default();
        c.start("Eu");
        let t = c.invites()[0].token.clone();
        for n in 0..MAX_PEOPLE - 1 {
            c.join(&t, &format!("p{n}")).unwrap();
        }
        assert!(c.join(&t, "um a mais").is_err());
    }

    #[test]
    fn presence_and_online_status() {
        let mut c = Collab::default();
        c.start("Eu");
        c.set_ttl(Duration::from_millis(30));
        let t = c.invites()[0].token.clone();
        let (a, ..) = c.join(&t, "Ana").unwrap();
        c.touch(
            a.id,
            Some(Presence {
                tab: Some("script".into()),
                script: Some(id(1)),
                unit: Some(id(2)),
                block: Some(id(3)),
            }),
        );
        let peers = c.peers(LOCAL);
        let ana = peers.iter().find(|p| p.id == a.id).unwrap();
        assert!(ana.online && !ana.me);
        assert_eq!(ana.presence.block, Some(id(3)));
        assert!(peers.iter().find(|p| p.id == LOCAL).unwrap().me);
        std::thread::sleep(Duration::from_millis(60));
        assert!(!c.peers(LOCAL).iter().find(|p| p.id == a.id).unwrap().online);
        // um "touch" sem presença mantém a última posição
        c.touch(a.id, None);
        let p = &c.peers(a.id).into_iter().find(|p| p.id == a.id).unwrap();
        assert!(p.online && p.me && p.presence.unit == Some(id(2)));
        // o nome da aba é limitado
        c.touch(
            a.id,
            Some(Presence {
                tab: Some("x".repeat(100)),
                ..Default::default()
            }),
        );
        assert_eq!(
            c.peers(LOCAL)
                .iter()
                .find(|p| p.id == a.id)
                .unwrap()
                .presence
                .tab
                .as_ref()
                .unwrap()
                .len(),
            24
        );
    }

    #[test]
    fn change_log_deltas_and_resets() {
        let mut c = Collab::default();
        assert!(matches!(c.delta(0), Delta::Changes { changed } if changed.is_empty()));
        c.record(vec![]);
        assert_eq!(c.ev(), 0, "sem alterações não há evento");
        c.record(vec![id(1), id(2)]);
        c.record(vec![id(2), id(3)]);
        assert_eq!(c.ev(), 2);
        let Delta::Changes { changed } = c.delta(0) else {
            panic!()
        };
        assert_eq!(changed, [id(1), id(2), id(3)], "união sem repetidos");
        let Delta::Changes { changed } = c.delta(1) else {
            panic!()
        };
        assert_eq!(changed, [id(2), id(3)]);
        assert!(matches!(c.delta(2), Delta::Changes { changed } if changed.is_empty()));
        // o cliente está à frente do servidor (o servidor reiniciou): recomeça do zero
        assert!(matches!(c.delta(99), Delta::Reset));
        // registo cheio: quem ficou muito para trás recomeça
        for n in 0..LOG_CAP as u128 + 10 {
            c.record(vec![id(100 + n)]);
        }
        assert!(matches!(c.delta(1), Delta::Reset));
        assert!(matches!(c.delta(c.ev() - 1), Delta::Changes { .. }));
    }
}
