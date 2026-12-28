//! The galaxy map's box of task forces (`MainUI_Fleets_Panel`): what its
//! lines and details say, which lines a click picks and what its buttons
//! do (`0x44b5f0`, `0x44c0a0`, `0x44bd70`, `0x44bf10`).

use moo3_core::{EmpireId, ShipId, StarId, TaskForceId};
use moo3_sim::fleet::TaskForce;
use moo3_sim::{Command, GameState};

use crate::main_screen::{fleet_marks, Names};
use crate::orders;
use crate::screen::colour_15;

/// The order of a task force on its way to settle a planet (order 73's
/// kind 1), which the port keeps as [`TaskForce::colonize`].
const SETTLE: u8 = 1;
/// A name's colour with an order from the computer or in retreat
/// (`0x769330`: 0, 15, 0 of 31), and marked to be disbanded.
const ORDERED: u16 = 15 << 5;
const DISBANDING: u16 = 31 << 10;

/// What a line says: its name with its colour where it is not the
/// template's black, and under it where it goes and in how many turns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub name: String,
    pub colour: Option<[u8; 3]>,
    pub to: String,
    pub turns: String,
}

/// What the buttons can do for the picked lines.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Buttons {
    /// Whether DISBAND can be pressed, and whether it takes the mark off.
    pub disband: bool,
    pub marked: bool,
    pub clear: bool,
}

fn force(state: &GameState, id: TaskForceId) -> Option<&TaskForce> {
    state.fleets.task_forces.get(id.0 as usize)
}

/// The kind of the order 73 a task force has (`+0x20`) once this turn's
/// orders are in.
pub fn ai_order(state: &GameState, id: TaskForceId, queued: &[Command]) -> Option<u8> {
    let t = force(state, id)?;
    let own = t.duty.as_ref().map(|d| d.kind);
    let start = own.or(t.colonize.map(|_| SETTLE));
    queued.iter().fold(start, |now, c| match c {
        Command::CallBackSettlers { task_force } if *task_force == id && now == Some(SETTLE) => {
            None
        }
        Command::ClearDuty { task_force } if *task_force == id => None,
        Command::Colonize { task_force, .. } if *task_force == id => Some(SETTLE),
        _ => now,
    })
}

/// Whether the map gives a task force no way and no order: it is in
/// retreat, has an order from the computer or is marked to be disbanded.
/// One such among those picked stops them all (`0x44d290`).
pub fn held(state: &GameState, id: TaskForceId, queued: &[Command]) -> bool {
    force(state, id).is_none_or(|t| t.blocked)
        || ai_order(state, id, queued).is_some()
        || fleet_marks(state, id, queued).0
}

/// Picks the line of `id` (`tToggleRectListHook`, `0x7006c0`): alone, or
/// off again when it was the only one. With Ctrl it is added to the others
/// or taken out.
pub fn pick(picked: &mut Vec<TaskForceId>, id: TaskForceId, ctrl: bool) {
    let was = picked.contains(&id);
    if ctrl {
        picked.retain(|&p| p != id);
        if !was {
            picked.push(id);
        }
    } else {
        let only = was && picked.len() == 1;
        picked.clear();
        if !only {
            picked.push(id);
        }
    }
}

/// The buttons for the player's own `picked` lines (`0x44c0a0`): DISBAND
/// when all have the same mark, CLEAR AI ORDERS when every one has an
/// order.
pub fn buttons(state: &GameState, picked: &[TaskForceId], queued: &[Command]) -> Buttons {
    let mark = |id: &TaskForceId| fleet_marks(state, *id, queued).0;
    let Some(marked) = picked.first().map(mark) else {
        return Buttons::default();
    };
    Buttons {
        disband: picked.iter().all(|id| mark(id) == marked),
        marked,
        clear: picked
            .iter()
            .all(|id| ai_order(state, *id, queued).is_some()),
    }
}

/// DISBAND's orders (`0x44bd70`): each picked one's mark is turned round.
pub fn disband(state: &GameState, picked: &[TaskForceId], queued: &[Command]) -> Vec<Command> {
    let turn = |&task_force: &TaskForceId| {
        if fleet_marks(state, task_force, queued).0 {
            Command::KeepTaskForce { task_force }
        } else {
            Command::DisbandTaskForce { task_force }
        }
    };
    picked.iter().map(turn).collect()
}

/// CLEAR AI ORDERS' (`0x44bf10`).
pub fn clear(picked: &[TaskForceId]) -> Vec<Command> {
    let order = |&task_force: &TaskForceId| Command::ClearDuty { task_force };
    picked.iter().map(order).collect()
}

fn word(names: &Names, key: &str, or: &str) -> String {
    names.strings.get(key).unwrap_or(or).to_owned()
}

/// A star's name, which one not explored does not give (a neutron star or
/// a black hole always does).
pub fn star_name(
    state: &GameState,
    viewer: Option<EmpireId>,
    names: &Names,
    star: StarId,
) -> String {
    let normal = |s: &moo3_sim::galaxy::Star| s.kind == moo3_sim::galaxy::StarKind::Normal;
    let stars = &state.galaxy.stars;
    let known = viewer.is_none_or(|v| state.fog.is_explored(v, star))
        || stars.get(star.0 as usize).is_some_and(|s| !normal(s));
    if known {
        crate::system_screen::star_name(state, star.0 as usize, &[])
    } else {
        word(names, "PLYUNSTR", "Unexplored")
    }
}

/// The line of a task force (`0x44b5f0`). The player's own gives the end
/// of its route, or the star it is at; another's the star it is at or
/// comes to next.
pub fn line(
    state: &GameState,
    viewer: Option<EmpireId>,
    names: &Names,
    t: &TaskForce,
    queued: &[Command],
) -> Line {
    let mine = viewer == Some(t.owner);
    let next = t.travel.as_ref().map_or(t.star, |l| l.to);
    let (star, turns) = if mine {
        let to = orders::heading(state, t.id, queued);
        to.map_or((next, 0), |(s, n)| (s, n.unwrap_or(0)))
    } else {
        let leg = t.travel.as_ref();
        let turns = leg.and_then(|_| moo3_sim::travel::eta(state, t.id, &[]));
        (next, turns.unwrap_or(0))
    };
    let colour = if !mine {
        None
    } else if fleet_marks(state, t.id, queued).0 {
        Some(DISBANDING)
    } else if t.blocked || ai_order(state, t.id, queued).is_some() {
        Some(ORDERED)
    } else {
        None
    };
    Line {
        name: t.name.clone(),
        colour: colour.map(colour_15),
        to: word(names, "TFRCDSTF", "Dest: %systemName%")
            .replace("%systemName%", &star_name(state, viewer, names, star)),
        turns: word(names, "TFRCETAF", "ETA: %numTurns%").replace("%numTurns%", &turns.to_string()),
    }
}

/// Words with how many there are, in the order of the alphabet (the
/// original counts them in a map by name), each on a line of its own:
/// "Lancer x 2", "Scout".
fn counted(words: impl Iterator<Item = String>) -> String {
    let mut all = std::collections::BTreeMap::<String, usize>::new();
    for w in words {
        *all.entry(w).or_default() += 1;
    }
    let line = |(w, n): (String, usize)| match n {
        1 => format!("/p{w}"),
        _ => format!("/p{w} x {n}"),
    };
    all.into_iter().map(line).collect()
}

/// The details of the only line picked (`GALTFDET`): its size, its order,
/// each ring's designs and the ground forces aboard.
pub fn details(state: &GameState, names: &Names, id: TaskForceId, queued: &[Command]) -> String {
    let Some(t) = force(state, id) else {
        return String::new();
    };
    let none = || word(names, "CMNNONE2", "None");
    let designs = state.empire(t.owner).map(|e| e.designs.as_slice());
    let design = |s: &ShipId| {
        let ship = state.fleets.ships.get(s.0 as usize)?;
        let design = designs?.get(usize::from(ship.design))?;
        Some(design.name.clone())
    };
    let ring = |ships: &[ShipId]| match counted(ships.iter().filter_map(design)) {
        empty if empty.is_empty() => none(),
        lines => lines,
    };
    let kinds = names.strings.list("FLORD");
    let order = if t.blocked {
        word(names, "GALTFRTR", "Status: In Retreat")
    } else {
        ai_order(state, id, queued)
            .and_then(|k| kinds?.get(usize::from(k)).cloned())
            .unwrap_or_else(none)
    };
    let ships = t.rings.core.len() + t.rings.escorts.len() + t.rings.pickets.len();
    let mut text = word(
        names,
        "GALTFDET",
        "Size: %numShips% ship(s) /pAI Orders: %orders% /p/pCore: %coreShips% /p/pEscort: %escortShips% /p/pPicket: %picketShips%",
    )
    .replace("%numShips%", &ships.to_string())
    .replace("%orders%", &order)
    .replace("%coreShips%", &ring(&t.rings.core))
    .replace("%escortShips%", &ring(&t.rings.escorts))
    .replace("%picketShips%", &ring(&t.rings.pickets));
    let rules = state.races.as_deref().map(|r| &r.ground);
    for group in &t.troops {
        let unit = |u: &moo3_sim::ground::Trooper| {
            let named = |table, row| {
                rules.map_or(String::new(), |r| {
                    crate::formation_window::row_name(r, &names.strings, table, row)
                })
            };
            let kind = named("UnitTypes", u.rows.kind);
            format!("{kind} ({})", named("SpeciesModifier", u.rows.species))
        };
        text.push_str("/p/p");
        text.push_str(&group.name);
        text.push_str(&counted(group.units.iter().map(unit)));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders::tests::{force as new_force, game};
    use moo3_sim::fleet::Duty;

    const ME: EmpireId = EmpireId(1);

    /// Two task forces of the player's at star 0, the first with an order
    /// to defend it.
    fn two() -> (GameState, [TaskForceId; 2]) {
        let mut s = game();
        s.fleets.task_forces.clear();
        for i in 0..2 {
            let mut t = new_force(ME, StarId(0));
            t.id = TaskForceId(i);
            t.name = format!("Force {i}");
            s.fleets.task_forces.push(t);
        }
        s.fleets.task_forces[0].duty = Some(Duty {
            kind: moo3_sim::fleet::duty::DEFEND,
            target: StarId(0),
            against: None,
        });
        let star = StarId(0);
        s.galaxy.names = vec!["Drakka".into()];
        s.galaxy.stars[0].kind = moo3_sim::galaxy::StarKind::Normal;
        s.fog.explored = vec![0; s.galaxy.stars.len()];
        let GameState { fog, galaxy, .. } = &mut s;
        fog.explore(galaxy, ME, star);
        (s, [TaskForceId(0), TaskForceId(1)])
    }

    #[test]
    fn a_line_says_where_it_is_and_shows_whose_orders_it_has() {
        let (mut s, [a, b]) = two();
        let names = Names::default();
        let line = |s: &GameState, id: TaskForceId, q: &[Command]| {
            line(s, Some(ME), &names, &s.fleets.task_forces[id.0 as usize], q)
        };
        let l = line(&s, a, &[]);
        assert_eq!(l.to, "Dest: Drakka");
        assert_eq!(l.turns, "ETA: 0");
        // Green under the computer's order, black without or once cleared.
        assert_eq!(l.colour, Some([0, 123, 0]));
        assert_eq!(line(&s, b, &[]).colour, None);
        assert_eq!(line(&s, a, &clear(&[a])).colour, None);
        // Red to be disbanded, whatever its order.
        assert_eq!(
            line(&s, a, &disband(&s, &[a], &[])).colour,
            Some([255, 0, 0])
        );
        s.fleets.task_forces[1].blocked = true;
        assert_eq!(line(&s, b, &[]).colour, Some([0, 123, 0]));
        // Another's are all black, and a star not explored has no name.
        let t = &s.fleets.task_forces[0];
        let far = super::line(&s, Some(EmpireId(2)), &names, t, &[]);
        assert_eq!(far.colour, None);
        assert_eq!(far.to, "Dest: Unexplored");
    }

    #[test]
    fn an_order_holds_a_task_force_until_it_is_cleared() {
        let (mut s, [a, b]) = two();
        assert!(held(&s, a, &[]) && !held(&s, b, &[]));
        assert!(!held(&s, a, &clear(&[a])));
        assert!(held(&s, b, &disband(&s, &[b], &[])));
        s.fleets.task_forces[1].blocked = true;
        assert!(held(&s, b, &[]));
    }

    #[test]
    fn a_click_picks_a_line_alone_and_ctrl_adds_it() {
        let [a, b, c] = [0, 1, 2].map(TaskForceId);
        let mut picked = vec![a, b, c];
        pick(&mut picked, b, false);
        assert_eq!(picked, [b], "one of several: alone");
        pick(&mut picked, b, false);
        assert!(picked.is_empty(), "the only one: off");
        pick(&mut picked, a, true);
        pick(&mut picked, c, true);
        assert_eq!(picked, [a, c]);
        pick(&mut picked, a, true);
        assert_eq!(picked, [c]);
    }

    #[test]
    fn the_buttons_need_every_picked_line_to_be_alike() {
        let (s, [a, b]) = two();
        let on = |picked: &[TaskForceId], q: &[Command]| {
            let b = buttons(&s, picked, q);
            (b.disband, b.marked, b.clear)
        };
        assert_eq!(on(&[], &[]), (false, false, false));
        assert_eq!(on(&[a], &[]), (true, false, true));
        assert_eq!(on(&[a, b], &[]), (true, false, false));
        // CLEAR AI ORDERS greys once used.
        assert_eq!(on(&[a], &clear(&[a])), (true, false, false));
        let marked = disband(&s, &[a], &[]);
        assert_eq!(on(&[a], &marked), (true, true, true));
        assert_eq!(on(&[a, b], &marked), (false, true, false));
        assert_eq!(
            disband(&s, &[a, b], &marked),
            [
                Command::KeepTaskForce { task_force: a },
                Command::DisbandTaskForce { task_force: b }
            ]
        );
    }

    #[test]
    fn the_details_list_each_ring_by_design() {
        let (mut s, [a, _]) = two();
        let names = Names::default();
        assert_eq!(
            details(&s, &names, a, &clear(&[a])),
            "Size: 0 ship(s) /pAI Orders: None /p/pCore: None /p/pEscort: None /p/pPicket: None"
        );
        let words = ["Scout", "Lancer", "Lancer"].map(String::from);
        assert_eq!(counted(words.into_iter()), "/pLancer x 2/pScout");
        s.fleets.task_forces[0].blocked = true;
        assert!(details(&s, &names, a, &[]).contains("AI Orders: Status: In Retreat"));
    }
}
