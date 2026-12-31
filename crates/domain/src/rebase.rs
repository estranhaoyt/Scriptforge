//! Re-aplicar uma alteração (de undo ou de redo) sobre o estado atual, mesmo que outras pessoas tenham
//! mexido no mesmo guião entretanto. Compara-se o antes e o depois da alteração, bloco a bloco, e só se
//! mexe nos blocos que a alteração mexeu; o resto, incluindo o que os outros escreveram, fica como está.

use crate::{merge3, normalize, Block, Id, Script, Unit};
use std::collections::BTreeSet;

fn block_ids(units: &[Unit]) -> BTreeSet<Id> {
    units
        .iter()
        .flat_map(|u| u.blocks.iter().map(|b| b.id))
        .collect()
}

/// Posição logo a seguir ao irmão anterior (em `wanted`) que ainda exista em `have`; senão, no fim.
fn slot_after<T>(wanted: &[T], index: usize, have: &[T], id_of: impl Fn(&T) -> Id) -> usize {
    if index == 0 {
        return 0;
    }
    for prev in wanted[..index].iter().rev() {
        let pid = id_of(prev);
        if let Some(p) = have.iter().position(|x| id_of(x) == pid) {
            return p + 1;
        }
    }
    have.len()
}

/// `s0` → `s1` é a alteração; `sc` é o estado atual. Devolve `sc` com a alteração aplicada.
pub fn rebase_script(s0: &Script, s1: &Script, sc: &Script) -> Script {
    let mut out = sc.clone();
    if s1.name != s0.name && sc.name == s0.name {
        out.name = s1.name.clone();
    }

    // ---- cenas ----
    let (u0, u1): (BTreeSet<Id>, BTreeSet<Id>) = (
        s0.units.iter().map(|u| u.id).collect(),
        s1.units.iter().map(|u| u.id).collect(),
    );
    out.units
        .retain(|u| !(u0.contains(&u.id) && !u1.contains(&u.id)));
    for (i, u) in s1.units.iter().enumerate() {
        if !u0.contains(&u.id) && !out.units.iter().any(|x| x.id == u.id) {
            let at = slot_after(&s1.units, i, &out.units, |x| x.id);
            out.units.insert(at, u.clone());
        }
    }
    // ordem das cenas que já existiam: só se a alteração mudou a ordem entre elas
    let order = |units: &[Unit], keep: &BTreeSet<Id>| -> Vec<Id> {
        units
            .iter()
            .map(|u| u.id)
            .filter(|id| keep.contains(id))
            .collect()
    };
    let kept: BTreeSet<Id> = u0.intersection(&u1).copied().collect();
    if order(&s0.units, &kept) != order(&s1.units, &kept) {
        let wanted = order(&s1.units, &kept);
        for (i, id) in wanted.iter().enumerate() {
            let Some(from) = out.units.iter().position(|u| u.id == *id) else {
                continue;
            };
            let unit = out.units.remove(from);
            let at = if i == 0 {
                0
            } else {
                out.units
                    .iter()
                    .position(|u| u.id == wanted[i - 1])
                    .map_or(out.units.len(), |p| p + 1)
            };
            out.units.insert(at.min(out.units.len()), unit);
        }
    }

    // ---- blocos ----
    let (b0, b1) = (block_ids(&s0.units), block_ids(&s1.units));
    for u in &mut out.units {
        u.blocks
            .retain(|b| !(b0.contains(&b.id) && !b1.contains(&b.id)));
    }
    for u1c in &s1.units {
        let Some(uc) = out.units.iter_mut().find(|u| u.id == u1c.id) else {
            continue;
        };
        if let Some(u0c) = s0.units.iter().find(|u| u.id == u1c.id) {
            if u1c.title != u0c.title && uc.title == u0c.title {
                uc.title = u1c.title.clone();
            }
        }
        for (i, b) in u1c.blocks.iter().enumerate() {
            if !b0.contains(&b.id) {
                let present = block_ids(&[Unit {
                    id: uc.id,
                    title: String::new(),
                    blocks: uc.blocks.clone(),
                }]);
                if !present.contains(&b.id) {
                    let at = slot_after(&u1c.blocks, i, &uc.blocks, |x: &Block| x.id);
                    uc.blocks.insert(at, b.clone());
                }
            }
        }
    }
    // blocos que a alteração mudou (texto, tipo, timecode), onde quer que estejam agora
    let old_blocks: Vec<&Block> = s0.units.iter().flat_map(|u| u.blocks.iter()).collect();
    for nb in s1.units.iter().flat_map(|u| u.blocks.iter()) {
        let Some(ob) = old_blocks.iter().find(|b| b.id == nb.id) else {
            continue;
        };
        if ob.kind == nb.kind && ob.tc == nb.tc && normalize(&ob.content) == normalize(&nb.content)
        {
            continue;
        }
        let Some(cur) = out
            .units
            .iter_mut()
            .flat_map(|u| u.blocks.iter_mut())
            .find(|b| b.id == nb.id)
        else {
            continue;
        };
        if ob.kind != nb.kind && cur.kind == ob.kind {
            cur.kind = nb.kind.clone();
        }
        if ob.tc != nb.tc && cur.tc == ob.tc {
            cur.tc = nb.tc;
        }
        if normalize(&ob.content) != normalize(&nb.content) {
            cur.content = merge3(&ob.content, &cur.content, &nb.content);
        }
    }
    out
}
