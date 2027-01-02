//! The military scraps the forces its maintenance budget cannot pay for
//! (`0x632850`, from the empire's update after the orders, slot 78). See
//! `docs/reverse-engineering/ai.md`, "Scrapping forces".

use moo3_core::{EmpireId, Fixed, GameRng};
use moo3_data::rules::fleet::upkeep;

use crate::fleet::{Design, FleetRules, Fleets, HullKind, Rings, Ship};
use crate::ground::{GroundForce, Trooper};

/// What a ship is priced at without a design (`0x4626b0`, `0x4625f0`).
const SHIP_PRICE: i64 = 10;

/// What one cut took.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cut {
    /// The scrap value paid into the treasury.
    pub refund: i64,
    /// Ships scrapped.
    pub ships: u32,
    /// Ground units scrapped.
    pub units: u32,
}

/// What a scrapped ship or unit counts for against the shortfall, and with it
/// what becomes of troops that can no longer be carried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counting {
    /// As in the original: what it would cost in reserve, wherever it serves. All
    /// the troops past what a cut task force can carry are scrapped.
    AsInReserve,
    /// In a game of version 1.3: what it costs its empire. Troops past the room are
    /// scrapped only while something is still owed, and else go to the pool.
    AsPaid {
        /// What the senate's laws multiply the cost of ships by (`FltMaint`).
        ships: Fixed,
    },
}

/// An empire's forces, as the cut reaches them.
pub struct Forces<'a> {
    pub designs: &'a [Design],
    pub fleets: &'a mut Fleets,
    /// Its troop pool.
    pub pool: &'a mut Vec<Option<Trooper>>,
    /// The forces on each planet, by star and planet.
    pub landed: Vec<&'a mut Vec<GroundForce>>,
}

/// An index drawn evenly from a list of `len` (`0x6f67b0(0, len)`).
fn pick(rng: &mut GameRng, len: usize) -> usize {
    let len = i64::try_from(len).unwrap_or(i64::MAX);
    usize::try_from(rng.range_i64(0, len)).unwrap_or(0)
}

/// A ship's price and whether its upkeep is halved (`Systship` and
/// `Orbital` hulls).
fn ship_price(designs: &[Design], ship: &Ship) -> (Fixed, bool) {
    match designs.get(usize::from(ship.design)) {
        Some(d) => (d.cost, d.kind != HullKind::Star),
        None => (Fixed::from_int(SHIP_PRICE), false),
    }
}

impl Counting {
    /// What a scrapped ship takes off the deficit (`0x4626b0` with its flag
    /// set): its upkeep at the reserve rate, in the original also for a ship
    /// in service; else as [`crate::fleet::maintenance`] charges it, with the law.
    fn ship(self, rules: &FleetRules, designs: &[Design], ship: &Ship) -> Fixed {
        let (price, halved) = ship_price(designs, ship);
        let row = match self {
            Self::AsPaid { .. } if ship.task_force.is_some() => upkeep::SHIPS_IN_SERVICE,
            _ => upkeep::SHIPS_IN_RESERVE,
        };
        let c = price * rules.maintenance[row];
        let c = if halved { c.div_int(2) } else { c };
        match self {
            Self::AsInReserve => c,
            Self::AsPaid { ships } => c * ships,
        }
    }

    /// The rate a unit scrapped from a formation of `kind` counts at: in the
    /// original the reserve's, else the one it pays ([`crate::ground::upkeep`]).
    fn unit_rate(self, rules: &FleetRules, kind: u8) -> Fixed {
        let row = match self {
            Self::AsInReserve => upkeep::ARMIES_IN_RESERVE,
            Self::AsPaid { .. } => crate::ground::upkeep_row(kind),
        };
        rules.maintenance[row]
    }
}

/// What a scrapped ship pays back (`0x4625f0`): its price times the scrap
/// value of `row`, truncated.
fn ship_refund(rules: &FleetRules, designs: &[Design], ship: &Ship, row: usize) -> i64 {
    (ship_price(designs, ship).0 * rules.scrap_values[row]).trunc()
}

fn ring(rings: &mut Rings, k: usize) -> &mut Vec<moo3_core::ShipId> {
    match k {
        0 => &mut rings.core,
        1 => &mut rings.escorts,
        _ => &mut rings.pickets,
    }
}

/// Scrap `empire`'s forces until what they cost a turn is `deficit` less
/// (`0x632850`). Each draw is from `rng`.
///
/// **Reserves first.** Its ships in reserve and the units in its troop
/// pool, each list from the last to the first. While the deficit is above
/// 0 and either list has something, a draw of 0 or 1 picks the list: 0,
/// or no units left, takes a ship, otherwise a unit. One is drawn evenly
/// from the list and scrapped:
///
/// * a ship pays back its price times the scrap value of ships in
///   reserve (empire slot 242, `0x676c40`) and takes its upkeep at the
///   reserve rate off the deficit;
/// * a unit pays back its price times the scrap value of armies in
///   reserve (`0x675770`) and takes its upkeep at that rate off.
///
/// **Then the forces in service**, if the deficit is still above 0: its
/// task forces that are on the map, and its formations on planets, each
/// list from the last to the first, with the same draw between them.
///
/// * A task force loses ships while the deficit is above 0: a ring drawn
///   evenly from those with ships, then a ship drawn evenly from it. The
///   ship pays back its price times the scrap value of ships in service
///   but takes only its upkeep at the reserve rate off the deficit. Then
///   the troops aboard past what the ships left can carry are scrapped,
///   drawn evenly from the last formation aboard, as units in reserve
///   are; a formation left empty goes. A task force with no ship left is
///   gone.
/// * A formation loses units drawn evenly while the deficit is above 0,
///   each scrapped as a unit in reserve is; left empty, it goes.
///
/// A task force or formation is taken off its list when it is drawn, so
/// each is cut once.
///
/// **In a game of version 1.3** ([`Counting::AsPaid`]) a ship or unit takes
/// off what it costs where it serves, and the troops past what the ships left
/// can carry are scrapped only while the deficit is above 0: the others go back
/// to the pool, to regroup. The draws are the same.
pub fn cut(
    rules: &FleetRules,
    empire: EmpireId,
    deficit: i64,
    counting: Counting,
    f: Forces<'_>,
    rng: &mut GameRng,
) -> Cut {
    let mut out = Cut::default();
    let mut deficit = Fixed::from_int(deficit);
    if deficit <= Fixed::ZERO {
        return out;
    }
    let Forces {
        designs,
        fleets,
        pool,
        mut landed,
    } = f;
    let reserve_rate = rules.maintenance[upkeep::ARMIES_IN_RESERVE];
    let unit_scrap = rules.scrap_values[upkeep::ARMIES_IN_RESERVE];
    // What scrapping a unit pays back and saves (`0x59f6d0`, `0x59f7c0`
    // with row 4).
    let unit = |u: &Trooper, rate: Fixed| {
        let saving = crate::ground::unit_upkeep(&rules.unit_prices, u, rate);
        let refund = crate::ground::unit_upkeep(&rules.unit_prices, u, unit_scrap).trunc();
        (saving, refund)
    };

    // The reserves. The reserve list holds star ships only (see
    // `fleet::maintenance`).
    let mut units: Vec<usize> = (0..pool.len())
        .rev()
        .filter(|&i| pool[i].is_some())
        .collect();
    let mut ships: Vec<usize> = (0..fleets.ships.len())
        .rev()
        .filter(|&i| {
            let s = &fleets.ships[i];
            s.owner == empire
                && !s.gone
                && s.task_force.is_none()
                && designs
                    .get(usize::from(s.design))
                    .is_some_and(|d| d.kind == HullKind::Star)
        })
        .collect();
    while deficit > Fixed::ZERO && !(units.is_empty() && ships.is_empty()) {
        let r = rng.range_i64(0, 2);
        if (r == 0 || units.is_empty()) && !ships.is_empty() {
            let i = ships.remove(pick(rng, ships.len()));
            let ship = &mut fleets.ships[i];
            deficit -= counting.ship(rules, designs, ship);
            out.refund += ship_refund(rules, designs, ship, upkeep::SHIPS_IN_RESERVE);
            ship.gone = true;
            out.ships += 1;
        } else {
            let i = units.remove(pick(rng, units.len()));
            if let Some(u) = pool[i].take() {
                let (saving, refund) = unit(&u, reserve_rate);
                deficit -= saving;
                out.refund += refund;
                out.units += 1;
            }
        }
    }
    if deficit <= Fixed::ZERO {
        return out;
    }

    // The forces in service.
    let mut forces: Vec<usize> = (0..fleets.task_forces.len())
        .rev()
        .filter(|&i| {
            let t = &fleets.task_forces[i];
            t.owner == empire && t.active()
        })
        .collect();
    let mut formations: Vec<(usize, usize)> = Vec::new();
    for (p, forces) in landed.iter().enumerate() {
        for (k, force) in forces.iter().enumerate() {
            if force.empire == empire {
                formations.push((p, k));
            }
        }
    }
    formations.reverse();
    let mut emptied: Vec<(usize, usize)> = Vec::new();
    while deficit > Fixed::ZERO && !(formations.is_empty() && forces.is_empty()) {
        let r = rng.range_i64(0, 2);
        if (r == 0 || formations.is_empty()) && !forces.is_empty() {
            let t = forces.remove(pick(rng, forces.len()));
            let mut rings: Vec<usize> = (0..3)
                .filter(|&k| !ring(&mut fleets.task_forces[t].rings, k).is_empty())
                .collect();
            while deficit > Fixed::ZERO && !rings.is_empty() {
                let j = pick(rng, rings.len());
                let list = ring(&mut fleets.task_forces[t].rings, rings[j]);
                let id = list.remove(pick(rng, list.len()));
                if list.is_empty() {
                    rings.remove(j);
                }
                if let Some(ship) = fleets.ships.get_mut(id.0 as usize) {
                    out.refund += ship_refund(rules, designs, ship, upkeep::SHIPS_IN_SERVICE);
                    deficit -= counting.ship(rules, designs, ship);
                    ship.gone = true;
                    ship.task_force = None;
                    out.ships += 1;
                }
            }
            // The troops the ships left cannot carry.
            let room = fleets.troop_capacity(t, designs);
            let tf = &mut fleets.task_forces[t];
            let mut aboard: i64 = tf.troops.iter().map(|f| f.units.len() as i64).sum();
            while room < aboard {
                let Some(force) = tf.troops.last_mut() else {
                    break;
                };
                let rate = counting.unit_rate(rules, force.kind);
                while room < aboard && !force.units.is_empty() {
                    let mut u = force.units.remove(pick(rng, force.units.len()));
                    aboard -= 1;
                    if counting != Counting::AsInReserve && deficit <= Fixed::ZERO {
                        u.regroup = crate::ground::REGROUP_TURNS;
                        crate::ground::return_to_pool(pool, u);
                        continue;
                    }
                    let (saving, refund) = unit(&u, rate);
                    out.refund += refund;
                    deficit -= saving;
                    out.units += 1;
                }
                if force.units.is_empty() {
                    tf.troops.pop();
                }
            }
            if rings.is_empty() {
                tf.troops.clear();
                tf.disbanded = true;
            }
        } else {
            let at = formations.remove(pick(rng, formations.len()));
            let Some(force) = landed.get_mut(at.0).and_then(|p| p.get_mut(at.1)) else {
                continue;
            };
            let rate = counting.unit_rate(rules, force.kind);
            while deficit > Fixed::ZERO && !force.units.is_empty() {
                let u = force.units.remove(pick(rng, force.units.len()));
                let (saving, refund) = unit(&u, rate);
                out.refund += refund;
                deficit -= saving;
                out.units += 1;
            }
            if force.units.is_empty() {
                emptied.push(at);
            }
        }
    }
    // Emptied formations go, the last on each planet first so the places
    // of the others hold.
    emptied.sort_unstable();
    for (p, k) in emptied.into_iter().rev() {
        if let Some(forces) = landed.get_mut(p) {
            forces.remove(k);
        }
    }
    out
}

/// Scrap a task force the player marked (order 77, `tFlotilla` `+0x0a`)
/// at its sector's turn (`0x6c34a0`, `0x49c5c0`, `0x49a400`). Each ring,
/// core, escorts then pickets, from its last ship to its first
/// (`0x499c40`): a ship not already gone pays back its price times the
/// scrap value of ships in service (`0x4625f0` with 0), truncated, and
/// goes. Then the forces aboard, the last first, each from its last unit:
/// a unit pays back its price times the scrap value of armies in reserve
/// (`0x59f6d0`), truncated. The task force is gone. The refund is for
/// the owner's treasury.
pub fn scrap_task_force(
    rules: &FleetRules,
    designs: &[Design],
    fleets: &mut Fleets,
    task_force: usize,
) -> Cut {
    let mut out = Cut::default();
    let Some(tf) = fleets.task_forces.get_mut(task_force) else {
        return out;
    };
    tf.scrapping = false;
    tf.disbanded = true;
    let rings = [
        std::mem::take(&mut tf.rings.core),
        std::mem::take(&mut tf.rings.escorts),
        std::mem::take(&mut tf.rings.pickets),
    ];
    let troops = std::mem::take(&mut tf.troops);
    for ring in rings {
        for id in ring.into_iter().rev() {
            let Some(ship) = fleets.ships.get_mut(id.0 as usize) else {
                continue;
            };
            if !ship.gone {
                out.refund += ship_refund(rules, designs, ship, upkeep::SHIPS_IN_SERVICE);
                out.ships += 1;
            }
            ship.gone = true;
            ship.task_force = None;
        }
    }
    let unit_scrap = rules.scrap_values[upkeep::ARMIES_IN_RESERVE];
    for force in troops.into_iter().rev() {
        for u in force.units.iter().rev() {
            out.refund += crate::ground::unit_upkeep(&rules.unit_prices, u, unit_scrap).trunc();
            out.units += 1;
        }
    }
    out
}

/// Scrap one of an empire's ships in no task force, as its player marked
/// it (orders 76 and 75): it is gone, and pays back its price times the
/// scrap value of ships in reserve (`tEmpire` slot 242, `0x676c40`), or of
/// ships in service for a system ship or orbital (`tSystemImp` slot 91,
/// `0x6db850`), truncated. Nothing for one already gone or in a task force.
pub fn scrap_ship(rules: &FleetRules, designs: &[Design], ship: &mut Ship) -> i64 {
    if ship.gone || ship.task_force.is_some() {
        return 0;
    }
    ship.gone = true;
    ship.settle = None;
    let row = if in_reserve(designs, ship) {
        upkeep::SHIPS_IN_RESERVE
    } else {
        upkeep::SHIPS_IN_SERVICE
    };
    ship_refund(rules, designs, ship, row)
}

/// Whether a ship in no task force is on its empire's reserve list, which
/// holds star ships; the rest belong to their system.
pub fn in_reserve(designs: &[Design], ship: &Ship) -> bool {
    !ship_price(designs, ship).1
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::fleet::TaskForce;
    use crate::ground::UnitRows;
    use moo3_core::{ShipId, StarId, TaskForceId};

    const US: EmpireId = EmpireId(0);
    const THEM: EmpireId = EmpireId(1);

    /// Rates that make every scrapped ship or unit worth 10 a turn: a
    /// ship in reserve costs a 64th of its price (640) and a unit in
    /// reserve an 8th of its (80). A ship in service costs five times
    /// as much, and a unit in a division 20, in a corps 5 and in an army
    /// 40. Scrap pays back half a reserve ship, a quarter of one in
    /// service and an 8th of a unit.
    fn rules() -> FleetRules {
        let part = |n, d| Fixed::from_ratio(n, d).unwrap();
        let mut r = FleetRules::default();
        r.maintenance[upkeep::SHIPS_IN_RESERVE] = part(1, 64);
        r.maintenance[upkeep::SHIPS_IN_SERVICE] = part(5, 64);
        r.maintenance[upkeep::ARMIES_IN_RESERVE] = part(1, 8);
        r.maintenance[upkeep::DIVISIONS_IN_SERVICE] = part(1, 4);
        r.maintenance[upkeep::CORPS_IN_SERVICE] = part(1, 16);
        r.maintenance[upkeep::ARMIES_IN_SERVICE] = part(1, 2);
        r.scrap_values[upkeep::SHIPS_IN_RESERVE] = part(1, 2);
        r.scrap_values[upkeep::SHIPS_IN_SERVICE] = part(1, 4);
        r.scrap_values[upkeep::ARMIES_IN_RESERVE] = part(1, 8);
        r.unit_prices = [Fixed::from_int(80); crate::ground::unit::COUNT];
        r
    }

    /// A fighter, a system ship and a carrier with room for two units.
    fn designs() -> Vec<Design> {
        let d = |kind, troop_capacity| Design {
            data: None,
            name: String::new(),
            kind,
            mission: 0,
            warp_speed: Fixed::ZERO,
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity,
            hull_size: 0,
            bombard: Fixed::ZERO,
            cost: Fixed::from_int(640),
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        };
        vec![
            d(HullKind::Star, 0),
            d(HullKind::System, 0),
            d(HullKind::Star, 2),
        ]
    }

    fn ship(id: u32, owner: EmpireId, design: u16) -> Ship {
        Ship {
            id: ShipId(id),
            owner,
            design,
            star: StarId(0),
            task_force: None,
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        }
    }

    fn force(empire: EmpireId, units: usize) -> GroundForce {
        GroundForce {
            empire,
            units: vec![unit(); units],
            breaking: false,
            kind: 0,
            formed: None,
            fought: false,
            name: String::new(),
        }
    }

    fn unit() -> Trooper {
        Trooper {
            rows: UnitRows::default(),
            experience: 0,
            wounds: 0,
            regroup: 0,
        }
    }

    #[test]
    fn a_marked_ship_pays_by_where_it_serves() {
        let (r, d) = (rules(), designs());
        // In reserve at a half, a system's own at a quarter.
        let mut s = ship(0, US, 0);
        assert_eq!(scrap_ship(&r, &d, &mut s), 320);
        assert!(s.gone);
        assert_eq!(scrap_ship(&r, &d, &mut s), 0);
        assert_eq!(scrap_ship(&r, &d, &mut ship(1, US, 1)), 160);
        // One since put in a task force stays.
        let mut s = ship(2, US, 0);
        s.task_force = Some(TaskForceId(0));
        assert_eq!(scrap_ship(&r, &d, &mut s), 0);
        assert!(!s.gone);
    }

    /// A task force of `core` and `escorts`, which become its ships.
    fn task_force(fleets: &mut Fleets, core: &[u32], escorts: &[u32]) {
        let id = TaskForceId(fleets.task_forces.len() as u32);
        for &s in core.iter().chain(escorts) {
            fleets.ships[s as usize].task_force = Some(id);
        }
        fleets.task_forces.push(TaskForce {
            id,
            owner: US,
            name: String::new(),
            mission: 0,
            size: 0,
            stealth: 0,
            star: StarId(0),
            rings: Rings {
                core: core.iter().map(|&s| ShipId(s)).collect(),
                escorts: escorts.iter().map(|&s| ShipId(s)).collect(),
                pickets: Vec::new(),
            },
            travel: None,
            route: Vec::new(),
            colonize: None,
            disbanded: false,
            disbanding: false,
            scrapping: false,
            expedition: false,
            duty: None,
            last_star: None,
            blocked: false,
            fresh: true,
            strike_orbit: None,
            landings: 0,
            formed_with: None,
            troops: Vec::new(),
        });
    }

    /// What it really costs, with no law on it.
    const PAID: Counting = Counting::AsPaid { ships: Fixed::ONE };

    fn run(
        deficit: i64,
        fleets: &mut Fleets,
        pool: &mut Vec<Option<Trooper>>,
        landed: &mut [Vec<GroundForce>],
        seed: u64,
    ) -> Cut {
        run_by(Counting::AsInReserve, deficit, (fleets, pool, landed), seed)
    }

    fn run_by(
        counting: Counting,
        deficit: i64,
        (fleets, pool, landed): (
            &mut Fleets,
            &mut Vec<Option<Trooper>>,
            &mut [Vec<GroundForce>],
        ),
        seed: u64,
    ) -> Cut {
        cut(
            &rules(),
            US,
            deficit,
            counting,
            Forces {
                designs: &designs(),
                fleets,
                pool,
                landed: landed.iter_mut().collect(),
            },
            &mut GameRng::new(seed),
        )
    }

    #[test]
    fn a_scrapped_task_force_pays_for_its_ships_and_troops() {
        let mut fleets = Fleets {
            ships: (0..4)
                .map(|i| ship(i, US, if i == 2 { 2 } else { 0 }))
                .collect(),
            ..Default::default()
        };
        task_force(&mut fleets, &[0, 1], &[2]);
        // One ship of it is already gone: it pays nothing.
        fleets.ships[1].gone = true;
        fleets.task_forces[0].troops = vec![force(US, 2)];
        fleets.task_forces[0].scrapping = true;
        let cut = scrap_task_force(&rules(), &designs(), &mut fleets, 0);
        // Two ships at a quarter of 640, two units at an 8th of 80.
        assert_eq!(cut.refund, 2 * 160 + 2 * 10);
        assert_eq!((cut.ships, cut.units), (2, 2));
        let tf = &fleets.task_forces[0];
        assert!(tf.disbanded && !tf.scrapping && tf.troops.is_empty());
        assert!(tf.rings.core.is_empty() && tf.rings.escorts.is_empty());
        for s in &fleets.ships[..3] {
            assert!(s.gone && s.task_force.is_none());
        }
        // A ship of no task force is left alone.
        assert!(!fleets.ships[3].gone);
    }

    #[test]
    fn nothing_owed_scraps_nothing() {
        let mut fleets = Fleets {
            ships: vec![ship(0, US, 0)].into(),
            ..Fleets::default()
        };
        let mut pool = vec![Some(unit())];
        let mut rng = GameRng::new(4);
        let out = cut(
            &rules(),
            US,
            0,
            Counting::AsInReserve,
            Forces {
                designs: &designs(),
                fleets: &mut fleets,
                pool: &mut pool,
                landed: Vec::new(),
            },
            &mut rng,
        );
        assert_eq!(out, Cut::default());
        assert!(!fleets.ships[0].gone && pool[0].is_some());
        // And draws nothing.
        assert_eq!(
            rng.range_i64(0, 1 << 30),
            GameRng::new(4).range_i64(0, 1 << 30)
        );
    }

    #[test]
    fn reserves_go_first() {
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..40 {
            // Three fighters in reserve, a system ship (not on the
            // reserve list), their fighter, and two of ours in service.
            let mut fleets = Fleets {
                ships: vec![
                    ship(0, US, 0),
                    ship(1, US, 0),
                    ship(2, US, 0),
                    ship(3, US, 1),
                    ship(4, THEM, 0),
                    ship(5, US, 0),
                    ship(6, US, 0),
                ]
                .into(),
                ..Fleets::default()
            };
            task_force(&mut fleets, &[5, 6], &[]);
            let mut pool = vec![Some(unit()), None, Some(unit())];
            let mut landed = [vec![force(US, 2)]];
            // 25 a turn too many: three of the five in reserve, at 10
            // each.
            let out = run(25, &mut fleets, &mut pool, &mut landed, seed);
            assert_eq!(out.ships + out.units, 3, "seed {seed}");
            assert_eq!(
                out.refund,
                320 * i64::from(out.ships) + 10 * i64::from(out.units)
            );
            let gone = fleets.ships[..3].iter().filter(|s| s.gone).count();
            assert_eq!(gone as u32, out.ships);
            let left = pool.iter().flatten().count();
            assert_eq!(left as u32, 2 - out.units);
            // Nothing else is touched.
            assert!(fleets.ships[3..].iter().all(|s| !s.gone));
            assert_eq!(fleets.task_forces[0].rings.core.len(), 2);
            assert_eq!(landed[0][0].units.len(), 2);
            seen.insert(out.ships);
        }
        // The draw between ships and units goes both ways.
        assert!(seen.len() > 1, "{seen:?}");
    }

    #[test]
    fn task_forces_lose_ships_and_the_troops_they_carried() {
        for seed in 0..40 {
            // Two carriers and a fighter, with three units aboard.
            let mut fleets = Fleets {
                ships: vec![ship(0, US, 2), ship(1, US, 2), ship(2, US, 0)].into(),
                ..Fleets::default()
            };
            task_force(&mut fleets, &[0, 1], &[2]);
            fleets.task_forces[0].troops.push(force(US, 3));
            // 15 too many: two ships, each counted at the reserve rate.
            let out = run(15, &mut fleets, &mut Vec::new(), &mut [], seed);
            assert_eq!(out.ships, 2, "seed {seed}");
            let tf = &fleets.task_forces[0];
            let left: Vec<ShipId> = tf
                .rings
                .core
                .iter()
                .chain(&tf.rings.escorts)
                .copied()
                .collect();
            assert_eq!(left.len(), 1);
            assert!(!tf.disbanded);
            for s in &fleets.ships {
                assert_eq!(s.gone, !left.contains(&s.id));
                assert_eq!(s.task_force.is_some(), !s.gone);
            }
            // The units past the room left go too: all three with the
            // fighter left, one with a carrier left.
            let room = fleets.troop_capacity(0, &designs());
            let aboard: usize = tf.troops.iter().map(|f| f.units.len()).sum();
            assert_eq!(aboard as i64, room.min(3));
            assert_eq!(out.units as usize, 3 - aboard);
            assert!(tf.troops.iter().all(|f| !f.units.is_empty()));
            assert_eq!(out.refund, 160 * 2 + 10 * i64::from(out.units));
        }
    }

    #[test]
    fn a_task_force_with_no_ship_left_is_gone() {
        let mut fleets = Fleets {
            ships: vec![ship(0, US, 2)].into(),
            ..Fleets::default()
        };
        task_force(&mut fleets, &[0], &[]);
        fleets.task_forces[0].troops.push(force(US, 2));
        let out = run(100, &mut fleets, &mut Vec::new(), &mut [], 7);
        assert_eq!((out.ships, out.units), (1, 2));
        assert_eq!(out.refund, 160 + 20);
        let tf = &fleets.task_forces[0];
        assert!(tf.disbanded && tf.troops.is_empty() && tf.rings.core.is_empty());
        assert!(fleets.ships[0].gone);
    }

    #[test]
    fn ships_in_service_count_at_the_reserve_rate() {
        // Six ships in service cost 50 each a turn, but each scrapped
        // takes only 10 off: 50 too many scraps five of them.
        let mut fleets = Fleets {
            ships: (0..6).map(|i| ship(i, US, 0)).collect(),
            ..Fleets::default()
        };
        task_force(&mut fleets, &[0, 1, 2], &[3, 4, 5]);
        let out = run(50, &mut fleets, &mut Vec::new(), &mut [], 11);
        assert_eq!(out.ships, 5);
        assert_eq!(out.refund, 160 * 5);
    }

    #[test]
    fn formations_on_planets_lose_units() {
        for seed in 0..40 {
            let planets = || {
                [
                    vec![force(THEM, 2), force(US, 3)],
                    Vec::new(),
                    vec![force(US, 1)],
                ]
            };
            // 15 too many: two of our four units.
            let mut landed = planets();
            let out = run_landed(15, &mut landed, seed);
            assert_eq!((out.ships, out.units, out.refund), (0, 2, 20));
            let ours: usize = landed
                .iter()
                .flatten()
                .filter(|f| f.empire == US)
                .map(|f| f.units.len())
                .sum();
            assert_eq!(ours, 2, "seed {seed}");
            // A formation left empty goes; theirs stays as it was.
            assert!(landed.iter().flatten().all(|f| !f.units.is_empty()));
            assert_eq!(landed[0][0], force(THEM, 2));
            // 35 too many: all four, and both formations.
            let mut landed = planets();
            let out = run_landed(35, &mut landed, seed);
            assert_eq!((out.units, out.refund), (4, 40));
            assert_eq!(landed[0], vec![force(THEM, 2)]);
            assert!(landed[2].is_empty());
        }
    }

    fn run_landed(deficit: i64, landed: &mut [Vec<GroundForce>], seed: u64) -> Cut {
        run(
            deficit,
            &mut Fleets::default(),
            &mut Vec::new(),
            landed,
            seed,
        )
    }

    /// A fleet of ours of the designs given, all in one task force.
    fn in_service(designs: &[u16]) -> Fleets {
        let ship = |(i, &d)| ship(i as u32, US, d);
        let mut fleets = Fleets {
            ships: designs.iter().enumerate().map(ship).collect(),
            ..Fleets::default()
        };
        let all: Vec<u32> = (0..designs.len() as u32).collect();
        let (core, escorts) = all.split_at(all.len() / 2);
        task_force(&mut fleets, core, escorts);
        fleets
    }

    /// The units of a task force, by formation.
    fn aboard(fleets: &Fleets) -> Vec<usize> {
        let troops = fleets.task_forces[0].troops.iter();
        troops.map(|f| f.units.len()).collect()
    }

    #[test]
    fn as_paid_a_ship_in_service_counts_for_what_it_costs() {
        // 50 each, and a system ship half of that.
        for (design, deficit, want) in [(0, 50, 1), (0, 51, 2), (1, 50, 2), (1, 51, 3)] {
            let mut fleets = in_service(&[design; 6]);
            let none = &mut Vec::new();
            let out = run_by(PAID, deficit, (&mut fleets, none, &mut []), 11);
            assert_eq!(out.ships, want, "{deficit} by design {design}");
            assert_eq!(out.refund, 160 * i64::from(want));
            assert_eq!(fleets.ships.iter().filter(|s| s.gone).count() as u32, want);
        }
    }

    #[test]
    fn as_paid_the_reserves_count_as_before() {
        for seed in 0..40 {
            let by = |counting| {
                let mut fleets = Fleets {
                    ships: (0..3).map(|i| ship(i, US, 0)).collect(),
                    ..Fleets::default()
                };
                let mut pool = vec![Some(unit()), None, Some(unit())];
                let out = run_by(counting, 25, (&mut fleets, &mut pool, &mut []), seed);
                let gone: Vec<bool> = fleets.ships.iter().map(|s| s.gone).collect();
                (out, gone, pool)
            };
            assert_eq!(by(PAID), by(Counting::AsInReserve), "seed {seed}");
        }
    }

    /// A law that changes what ships cost changes what scrapping one saves, in
    /// reserve too, and not what a unit does.
    #[test]
    fn as_paid_a_law_on_fleets_counts() {
        let half = Counting::AsPaid {
            ships: Fixed::from_ratio(1, 2).unwrap(),
        };
        let none = || Vec::new();
        let mut fleets = in_service(&[0; 6]);
        let out = run_by(half, 50, (&mut fleets, &mut none(), &mut []), 3);
        assert_eq!(out.ships, 2);
        for (counting, want) in [(half, 4), (PAID, 2)] {
            let mut fleets = Fleets {
                ships: (0..6).map(|i| ship(i, US, 0)).collect(),
                ..Fleets::default()
            };
            let out = run_by(counting, 20, (&mut fleets, &mut none(), &mut []), 3);
            assert_eq!(out.ships, want);
        }
        let mut pool = vec![Some(unit()); 4];
        let out = run_by(half, 20, (&mut Fleets::default(), &mut pool, &mut []), 3);
        assert_eq!(out.units, 2);
    }

    #[test]
    fn as_paid_a_unit_counts_by_its_formation() {
        // A division's 20, a corps' 5, an army's 40, any other's 10.
        for (kind, want) in [(0, 2), (1, 8), (2, 1), (3, 4)] {
            let mut landed = [vec![force(THEM, 2), force(US, 9)]];
            landed[0][1].kind = kind;
            let (fleets, pool) = (&mut Fleets::default(), &mut Vec::new());
            let out = run_by(PAID, 40, (fleets, pool, &mut landed), 5);
            assert_eq!((out.units, out.refund), (want, 10 * i64::from(want)));
            assert_eq!(landed[0][1].units.len() as u32, 9 - want);
            assert_eq!(landed[0][0], force(THEM, 2));
            // What goes from a planet is scrapped, never sent back.
            assert!(pool.is_empty());
        }
    }

    #[test]
    fn as_paid_troops_are_kept_once_nothing_is_owed() {
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..40 {
            // Two carriers and a fighter, with four units aboard in two
            // formations. One ship pays for it all.
            let mut fleets = in_service(&[2, 2, 0]);
            fleets.task_forces[0].troops = vec![force(US, 3), force(US, 1)];
            let mut pool = vec![Some(unit()), None];
            // The pool's own unit goes first.
            let out = run_by(PAID, 60, (&mut fleets, &mut pool, &mut []), seed);
            assert_eq!((out.ships, out.units), (1, 1), "seed {seed}");
            assert_eq!(out.refund, 160 + 10);
            let room = fleets.troop_capacity(0, &designs());
            let left = aboard(&fleets);
            assert_eq!(left.iter().sum::<usize>() as i64, room);
            assert!(!left.contains(&0), "{left:?}");
            assert!(!fleets.task_forces[0].disbanded);
            // The rest are in the pool, and have to regroup.
            let back: Vec<_> = pool.iter().flatten().collect();
            assert_eq!(back.len() as i64, 4 - room);
            let waits = crate::ground::REGROUP_TURNS;
            assert!(back.iter().all(|u| u.regroup == waits));
            // In the places that were free.
            assert_eq!(pool.len(), 2);
            seen.insert(room);
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), [2, 4]);
    }

    #[test]
    fn as_paid_troops_aboard_pay_while_something_is_owed() {
        // A carrier with four units of an army: 50, and then 40 each.
        for (deficit, units) in [(50, 0), (51, 1), (90, 1), (91, 2), (900, 4)] {
            let mut fleets = in_service(&[2]);
            fleets.task_forces[0].troops = vec![force(US, 1), force(US, 3)];
            for f in &mut fleets.task_forces[0].troops {
                f.kind = 2;
            }
            let mut pool = Vec::new();
            let out = run_by(PAID, deficit, (&mut fleets, &mut pool, &mut []), 7);
            assert_eq!((out.ships, out.units), (1, units), "{deficit}");
            assert_eq!(out.refund, 160 + 10 * i64::from(units));
            assert_eq!(pool.iter().flatten().count() as u32, 4 - units);
            let tf = &fleets.task_forces[0];
            assert!(tf.disbanded && tf.troops.is_empty() && tf.rings.is_empty());
        }
    }

    #[test]
    fn as_paid_all_goes_when_all_is_too_little() {
        let mut fleets = in_service(&[2, 0, 1]);
        fleets.ships.push(ship(3, US, 0));
        fleets.task_forces[0].troops = vec![force(US, 2)];
        let mut pool = vec![Some(unit())];
        let mut landed = [vec![force(US, 2)]];
        let out = run_by(PAID, 9_999, (&mut fleets, &mut pool, &mut landed), 7);
        assert_eq!((out.ships, out.units), (4, 5));
        assert!(fleets.ships.iter().all(|s| s.gone));
        assert!(pool.iter().all(Option::is_none) && landed[0].is_empty());
        assert!(fleets.task_forces[0].disbanded);
    }

    /// Both ways of counting draw the same dice as long as they scrap the same.
    #[test]
    fn as_paid_the_draws_are_as_before() {
        for seed in 0..40 {
            let by = |counting, deficit| {
                let mut fleets = in_service(&[0, 0, 0, 0, 0, 0]);
                let none = &mut Vec::new();
                run_by(counting, deficit, (&mut fleets, none, &mut []), seed);
                let gone = fleets.ships.iter().filter(|s| s.gone);
                gone.map(|s| s.id).collect::<Vec<_>>()
            };
            // Two ships: 100 as paid, 20 as in reserve.
            assert_eq!(by(PAID, 100), by(Counting::AsInReserve, 20));
        }
    }
}
