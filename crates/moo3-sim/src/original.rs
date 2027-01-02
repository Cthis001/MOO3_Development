//! A game from one of the original's saves (plan 7.5, stage 5 of
//! `docs/design/save-import.md`): what `moo3_data::gam` reads, turned
//! into the port's state.
//!
//! [`galaxy`] builds the map: the stars with their positions, kinds,
//! names and classes, the lanes, off-road links, wormholes and nebulae, and each
//! star's planets and moons with their regions. [`empires`] adds the
//! empires and what they hold, [`fleets`] their designs, ships and
//! task forces, and [`research`] each empire's research.

use moo3_core::{EmpireId, Fixed, ShipId, StarId, TaskForceId, Vec2};
use moo3_data::gam::galaxy as gam;
use moo3_data::gam::galaxy::Slot;
use moo3_data::gam::players::{Player, Position, Ship as Flotilla, Trade};
use moo3_data::gam::small;
use moo3_data::gam::Header;

use crate::antarans::Expedition;
use crate::combat::WeaponRow;
use crate::demolition::{Condemned, NOWHERE};
use crate::economy::{AreaFigures, AreaKind, Areas, Ledger};
use crate::empire::{Controller, Empire, BUDGET_ITEMS, COLOURS, FLAGS};
use crate::fleet::{Design, Fleets, Rings, Ship, TaskForce};
use crate::galaxy::{Galaxy, Nebula, Star, StarKind, Wormhole};
use crate::government::{KeptOrder, TaxRates};
use crate::ground::{Trooper, UnitRows};
use crate::homeworld::RaceRules;
use crate::lanes::Lane;
use crate::modifiers::Tag;
use crate::planet_buildings::{Leaves, Ruin, FALLEN};
use crate::system::{Body, Planet, Region, StarInfo, StarSystem};
use crate::targets::Target;

/// A tag as the save keeps it: 8 bytes, last letter first.
pub fn tag(v: u64) -> Tag {
    let mut b = v.to_be_bytes();
    b.reverse();
    Tag(b)
}

/// The kinds of ship part an empire learned since its AI last redesigned
/// its ships (military `+0x274`, class tags), as the groups the port keeps.
pub fn refits(p: &Player) -> Vec<u8> {
    let ai = p.empire.unit.ai.as_ref();
    let military = ai.and_then(|a| a.military.as_ref());
    let mut out: Vec<u8> = Vec::new();
    for t in military.into_iter().flat_map(|m| &m.tags) {
        let class = tag(*t);
        let class = std::str::from_utf8(&class.0).map(str::trim);
        let group = class.ok().and_then(crate::designer::refit_group);
        out.extend(group.filter(|g| !out.contains(g)));
    }
    out
}

/// An empire's waiting ground units (`+0x2b4`), each in the slot the save
/// gives it: type, level and experience (`+0x24` to `+0x28`), turns to
/// wait (`+0x2a`), wounds (`+0x2c`), species (`+0x34`) and its race's
/// ground combat row (`+0x40`).
fn troop_pool(units: &[(i32, moo3_data::gam::players::Roster)]) -> Vec<Option<Trooper>> {
    let mut pool = Vec::new();
    for (i, u) in units {
        let Ok(i) = usize::try_from(*i) else { continue };
        if pool.len() <= i {
            pool.resize(i + 1, None);
        }
        pool[i] = Some(trooper(u));
    }
    pool
}

/// One saved ground unit (`0x606020`).
fn trooper(u: &moo3_data::gam::players::Roster) -> Trooper {
    let [kind, level, experience] = u.field_a;
    Trooper {
        rows: UnitRows {
            level: usize::from(level),
            kind: usize::from(kind),
            race_trait: u.field_g as usize,
            species: u.field_e[0] as usize,
        },
        experience: i64::from(experience),
        wounds: i64::from(u.field_c),
        regroup: u.field_b,
    }
}

/// The ground forces (`tGroundForce`, `0x605c40`) in each sector's
/// second list (`+0x7c`/`+0x80`): the empire (`+0x1c`), the unit type it
/// was built around, its level (`+0x1e`) and experience row, a name,
/// where it is (`+0x3c`: 0 on the planet whose reference is `+0x40`, 1
/// aboard the task force whose index in the same sector is the low byte
/// of `+0x40`), and whether it fought (`+0x44`) or breaks up (`+0x45`).
///
/// An empire's own task forces are found by their place in [`fleets`]'
/// order, which walks the same sectors ([`in_sectors`]).
pub fn ground_forces(
    players: &[Player],
    of_slot: &dyn Fn(u8) -> Option<EmpireId>,
    systems: &mut [Option<StarSystem>],
    fleets: &mut Fleets,
) {
    for p in players {
        let Some(id) = of_slot(p.slot) else {
            continue;
        };
        let own = in_sectors(fleets, id);
        let mut first = 0usize;
        for (_, sector) in &p.empire.sectors {
            let flotillas: Vec<i32> = sector.ships.items.iter().map(|(i, _)| *i).collect();
            for (_, f) in &sector.task_forces.items {
                let [_, unit, kind, level] = f.field_a;
                let force = crate::ground::GroundForce {
                    empire: of_slot(f.field_a[0]).unwrap_or(id),
                    units: f.members.items.iter().map(|(_, u)| trooper(u)).collect(),
                    breaking: f.field_e[1] != 0,
                    kind,
                    formed: Some([unit, level]),
                    fought: f.field_e[0] != 0,
                    name: f.name.clone(),
                };
                if f.field_c == 0 {
                    let (star, orbit) = star_and_orbit(f.field_d);
                    let planet = systems
                        .get_mut(star.0 as usize)
                        .and_then(Option::as_mut)
                        .and_then(|s| s.planets.iter_mut().find(|x| x.orbit == orbit));
                    if let Some(planet) = planet {
                        planet.troops.push(force);
                    }
                } else {
                    let index = (f.field_d & 0xffff) as i32;
                    let at = flotillas.iter().position(|&i| i == index);
                    let tf = at.and_then(|at| own.get(first + at));
                    if let Some(t) = tf.and_then(|&tf| fleets.task_forces.get_mut(tf)) {
                        t.troops.push(force);
                    }
                }
            }
            first += flotillas.len();
        }
    }
}

/// The places in [`Fleets::task_forces`] of the task forces [`fleets`]
/// read from `id`'s sectors, in the save's order. The Antaran expeditions
/// it adds after each empire's are on no sector's list, so no saved index
/// counts them.
fn in_sectors(fleets: &Fleets, id: EmpireId) -> Vec<usize> {
    let of = |t: &&TaskForce| t.owner == id && !t.expedition;
    let own = fleets.task_forces.iter().filter(of);
    own.map(|t| t.id.0 as usize).collect()
}

fn fixed(raw: i64) -> Fixed {
    Fixed::from_raw(raw)
}

/// Forced labourers (`tOrganicFLU`: kind `+0x04`, race `+0x08`, species
/// `+0x09`). The shipped game makes no robotic ones, so they are left out.
fn labourers(list: &[Option<gam::Flu>]) -> Vec<crate::labour::Labourer> {
    list.iter()
        .flatten()
        .filter_map(|l| match *l {
            gam::Flu::Organic {
                field_04: kind,
                field_08: [race, species],
            } => {
                let kind = u8::try_from(kind).ok()?;
                (usize::from(kind) < crate::labour::KINDS).then_some(crate::labour::Labourer {
                    kind,
                    race,
                    species,
                })
            }
            gam::Flu::Robotic { .. } => None,
        })
        .collect()
}

/// What an area made on its last turn (area `+0x40` on). What government
/// areas give is worked out on loading ([`crate::GameState::from_original`]).
fn figures(a: &gam::Activity) -> AreaFigures {
    let at = |i: usize| a.figures.get(i).map_or(Fixed::ZERO, |&v| fixed(v));
    let mut out = AreaFigures::default();
    match a.kind {
        1 | 2 | 4 => out.made = at(0),
        3 => (out.minerals, out.food, out.made) = (at(2), at(4), at(5)),
        5..=7 => out.calm = at(0),
        8 => out.made = at(4),
        _ => {}
    }
    out
}

/// A region (`0x6104b0`): terrain at `+0x28`, the ecosystem at `+0x2c`,
/// unrest at `+0x1c` and `+0x20`, buildings (the units at `+0x5c`) and
/// the economic activities in their slots, each with its forced
/// labourers. Population waits for the
/// colonies.
fn region(r: &gam::Region) -> Region {
    let mut areas = Areas::default();
    let mut area_buildings: [Vec<Tag>; 3] = Default::default();
    let mut working: [Vec<crate::labour::Labourer>; 3] = Default::default();
    let mut marked = [None; 3];
    let mut kept = [AreaFigures::default(); 3];
    for (i, a) in r.activities.iter().enumerate() {
        if let Some(a) = a {
            areas.0[i] = AreaKind::from_code(i64::from(a.kind));
            // Marked to be pulled down (`+0xd`), with the kind to zone in
            // its place (`+0x30`).
            if a.field_0c[1] != 0 {
                marked[i] = Some(a.field_30);
            }
            area_buildings[i] = a.units.iter().map(|u| tag(u.tag)).collect();
            working[i] = labourers(&a.population);
            kept[i] = figures(a);
        }
    }
    let eco = |i: usize| (r.field_2c[i] as i32).clamp(-2, 2) as i8;
    Region {
        holder: None,
        terrain: r.field_28,
        // 4-byte numbers, -2 to 2: its own, then as its buildings
        // raise it.
        ecosystem: eco(1),
        population: Fixed::ZERO,
        people: None,
        areas,
        unrest: fixed(r.field_20),
        unrest_state: r.field_18[2],
        buildings: r.units.iter().map(|u| tag(u.tag)).collect(),
        area_buildings,
        labourers: working,
        // Region `+0x40`.
        eco_raised: eco(1) - eco(0),
        eco_new: 0,
        infrastructure: fixed(r.field_38[1]),
        // Not in the save.
        remembered: None,
        kept,
        specials: r.specials.iter().filter_map(special).collect(),
        marked,
    }
}

/// What each planet of a save lost in the turn before, by star and orbit
/// ([`Ruin`]): the planet's and its regions' buildings and the general areas
/// marked destroyed, with the seats of government among the marked buildings
/// of an area when `leaves` keeps those.
pub fn ruins(g: &gam::Galaxy, leaves: Leaves) -> Vec<(usize, u8, Vec<Ruin>)> {
    let lost = |units: &[gam::Unit]| -> Vec<Tag> {
        let gone = units.iter().filter(|u| u.field_1c[0] != 0);
        gone.map(|u| tag(u.tag)).collect()
    };
    let mut out = Vec::new();
    for (star, s) in g.stars.iter().enumerate() {
        for p in &s.planets {
            let Some(c) = &p.colony else { continue };
            let mut found: Vec<Ruin> = lost(&c.units).into_iter().map(Ruin::Planet).collect();
            for (i, r) in (0u8..).zip(&p.regions) {
                found.extend(lost(&r.units).into_iter().map(|b| Ruin::Region(i, b)));
                // An area that stands takes the first slot when the one there
                // is destroyed.
                let mut stands = 0;
                for a in r.activities[..2].iter().flatten() {
                    let gone = a.field_0c[0] != 0;
                    if gone {
                        found.push(Ruin::Area(i, a.kind as u8));
                    }
                    let slot = if gone { usize::from(FALLEN) } else { stands };
                    stands += usize::from(!gone);
                    let seats = lost(&a.units).into_iter();
                    found.extend(seats.filter_map(|b| leaves.seat(usize::from(i), slot, b)));
                    let held = labourers(&a.population).len();
                    if gone && held > 0 && leaves == Leaves::Seats {
                        let held = u8::try_from(held).unwrap_or(u8::MAX);
                        found.push(Ruin::Held(i, a.kind as u8, held));
                    }
                }
            }
            if !found.is_empty() {
                out.push((star, p.body.field_0c[1], found));
            }
        }
    }
    out
}

/// Puts what [`ruins`] found on the planets made from the save.
pub fn set_ruins(galaxy: &mut Galaxy, ruins: Vec<(usize, u8, Vec<Ruin>)>) {
    for (star, orbit, found) in ruins {
        let system = galaxy.systems.get_mut(star).and_then(Option::as_mut);
        let mut planets = system.into_iter().flat_map(|s| &mut s.planets);
        if let Some(p) = planets.find(|p| p.orbit == orbit) {
            p.ruins = found;
        }
    }
}

/// Takes the destroyed buildings (`+0x1c`) out of a save. One bombed in the
/// turn before is still on its list there, and marked to be pulled down
/// too, but nothing counts it, and the next turn clears it away.
pub fn clear_destroyed(g: &mut gam::Galaxy) {
    let clear = |units: &mut Vec<gam::Unit>| units.retain(|u| u.field_1c[0] == 0);
    for p in g.stars.iter_mut().flat_map(|s| &mut s.planets) {
        if let Some(c) = &mut p.colony {
            clear(&mut c.units);
        }
        for r in &mut p.regions {
            clear(&mut r.units);
            for a in r.activities.iter_mut().flatten() {
                clear(&mut a.units);
            }
        }
    }
}

/// Each empire's figure at each star (star `+0x6c`), and whether a task force
/// has been there and a colony founded (`+0x64` and `+0x65`, 255 for none).
pub fn presence(
    stars: &[gam::Star],
    of_slot: &dyn Fn(u8) -> Option<EmpireId>,
) -> crate::presence::Presence {
    let figures = |star: &gam::Star| crate::presence::Figures {
        visited: star.field_64[0] != 255,
        settled: star.field_64[1] != 255,
        of: (0u8..)
            .zip(&star.field_6c)
            .filter(|&(_, &v)| v != 0)
            .filter_map(|(slot, &v)| Some((of_slot(slot)?, fixed(v))))
            .collect(),
    };
    crate::presence::Presence(stars.iter().map(figures).collect())
}

/// The general areas destroyed in the turn before (area `+0xc`) go as
/// [`clear_destroyed`]'s buildings do, the second taking the place of the
/// first (region slot 65, `0x6c12c0`, as the planet's next turn starts).
pub fn clear_destroyed_areas(galaxy: &mut Galaxy, g: &gam::Galaxy) {
    for (system, star) in galaxy.systems.iter_mut().zip(&g.stars) {
        for planet in system.iter_mut().flat_map(|s| &mut s.planets) {
            let same = |p: &&gam::Planet| p.body.field_0c[1] == planet.orbit;
            let Some(saved) = star.planets.iter().find(same) else {
                continue;
            };
            for (i, r) in saved.regions.iter().enumerate() {
                for slot in (0..2).rev() {
                    if r.activities[slot]
                        .as_ref()
                        .is_some_and(|a| a.field_0c[0] != 0)
                    {
                        crate::planet_buildings::remove_area(planet, i, slot);
                    }
                }
            }
        }
    }
}

/// The buildings marked to be pulled down (`+0x1e`), wherever they stand.
fn condemned(p: &gam::Planet, c: &gam::Colony) -> Vec<Condemned> {
    let mut out = Vec::new();
    let mut add = |region: u8, slot: u8, units: &[gam::Unit]| {
        for u in units.iter().filter(|u| u.field_1c[2] != 0) {
            let id = tag(u.tag);
            out.push(Condemned { region, slot, id });
        }
    };
    add(NOWHERE, NOWHERE, &c.units);
    for (i, r) in (0u8..).zip(&p.regions) {
        add(i, NOWHERE, &r.units);
        for (slot, a) in (0u8..).zip(&r.activities) {
            if let Some(a) = a {
                add(i, slot, &a.units);
            }
        }
    }
    out
}

/// A special (`0x6c8b70`): its class, `tSpecialImp`'s fields (the
/// name and description ids, `+0x18`, then `Guard`, `Durable` and
/// `Outreach` at `+0x1c` to `+0x24`, the effects at `+0x28` and the
/// discovery effects at `+0x34`) and what its class adds. `None` for a
/// class the port does not know.
fn special(s: &gam::Special) -> Option<crate::specials::Special> {
    use crate::specials::{Class, Effect, Extra};
    let class = Class::from_id(&s.class)?;
    let effects = |v: &[small::TagValue]| -> Vec<Effect> {
        v.iter()
            .map(|t| Effect {
                tag: tag(t.tag),
                op: t.op,
                value: fixed(t.value),
            })
            .collect()
    };
    let n = |i: usize| match &s.more {
        gam::SpecialMore::Numbers(v) => v.get(i).map_or(0, |&x| i64::from(x as i32)),
        _ => 0,
    };
    let extra = match (class, &s.more) {
        (Class::Terraform, _) => Extra::Terraform {
            elim_cost: n(0),
            military: n(1) != 0,
        },
        (Class::Deplete | Class::PortDeplete, _) => Extra::Deplete(n(0)),
        (Class::Ruins, _) => Extra::Ruins {
            field_40: n(0),
            deplete: n(1),
        },
        (Class::FluGenerator, _) => Extra::Flu {
            species: n(0),
            race: n(1),
            value: n(2),
        },
        (Class::Event, gam::SpecialMore::Event { field_48, .. }) => Extra::Event {
            effect: Some(i64::from(field_48[0] as i32)),
            duration: i64::from(field_48[1] as i32),
        },
        (Class::SplinterColony, gam::SpecialMore::Splinter { field_40, field_48 }) => {
            Extra::Splinter {
                max_pop: fixed(*field_40),
                field_48: i64::from(*field_48 as i32),
            }
        }
        (Class::AntaranX, gam::SpecialMore::AntaranX(k)) => Extra::AntaranX(*k),
        (Class::Guardian, gam::SpecialMore::Guardian { field_40, name }) => Extra::Guardian {
            field_40: *field_40,
            name: name.clone(),
        },
        _ => Extra::None,
    };
    Some(crate::specials::Special {
        class,
        name: tag(s.tags[0]),
        description: tag(s.tags[1]),
        guard: i64::from(s.field_1c[0] as i32),
        durable: i64::from(s.field_1c[1] as i32),
        outreach: s.field_1c[2].min(255) as u8,
        effect: effects(&s.field_2c),
        discover: effects(&s.field_38),
        flags: s.field_18,
        extra,
    })
}

/// Who found each ruin (`tSpecRuin` `+0x40`): the save has the finder's slot,
/// the port its empire. -1, nobody, where the slot has none, so that the ruin
/// feeds no one.
pub fn finders(galaxy: &mut Galaxy, of_slot: &dyn Fn(u8) -> Option<EmpireId>) {
    let planets = galaxy.systems.iter_mut().flatten();
    let planets = planets.flat_map(|s| &mut s.planets);
    let specials = planets.flat_map(|p| {
        let regions = p.body.regions.iter_mut().flat_map(|r| &mut r.specials);
        p.specials.iter_mut().chain(regions)
    });
    for s in specials {
        if let crate::specials::Extra::Ruins { field_40, .. } = &mut s.extra {
            let finder = u8::try_from(*field_40).ok().and_then(of_slot);
            *field_40 = finder.map_or(-1, |e| i64::from(e.0));
        }
    }
}

/// Whether a terraformed climate differs from the planet's own.
fn terraformed(b: &gam::Body) -> Option<[Fixed; 2]> {
    let own = [
        Fixed::from_int(i64::from(b.field_18[1])),
        Fixed::from_int(i64::from(b.field_18[2])),
    ];
    let now = [fixed(b.field_20[0]), fixed(b.field_20[1])];
    (now != own).then_some(now)
}

/// What planets and moons share (`0x609340`, the body at planet
/// `+0x60`): the temperature index (`+0x79`), atmosphere (`+0x7a`), the
/// terraformed climate (`+0x80`, `+0x88`), minerals (`+0x90`), gravity
/// (`+0x94`) and biodiversity (`+0x98`). The size is the number of
/// regions. The save has no temperature in kelvin, so it is the one the
/// index stands for.
fn body(b: &gam::Body, regions: Vec<Region>) -> Body {
    let index = i64::from(b.field_18[1]);
    Body {
        size: regions.len().clamp(1, 12) as u8,
        minerals: b.field_30[0].min(4),
        biodiversity: b.field_30[2].min(4),
        gravity: b.field_30[1].min(4),
        atmosphere: b.field_18[2],
        temperature: crate::system::kelvin_for_index(index),
        temperature_index: b.field_18[1],
        terraformed: terraformed(b),
        // `+0x78`, -1 once the planet is destroyed.
        destroyed: b.field_18[0] == 0xff,
        regions,
        look: Some(std::sync::Arc::new(crate::system::Look {
            pictures: b.pictures.clone(),
            turned: b.field_3c,
        })),
    }
}

/// A moon: its body, then each region's terrain and ecosystem
/// (`0x607760`).
fn moon(m: &gam::Moon) -> Body {
    let regions = m
        .field_a4
        .iter()
        .map(|&(terrain, eco)| Region {
            holder: None,
            terrain,
            ecosystem: (eco as i32).clamp(-2, 2) as i8,
            population: Fixed::ZERO,
            people: None,
            areas: Areas::default(),
            unrest: Fixed::ZERO,
            unrest_state: 0,
            buildings: Vec::new(),
            area_buildings: Default::default(),
            labourers: Default::default(),
            eco_raised: 0,
            eco_new: 0,
            infrastructure: Fixed::ONE,
            remembered: None,
            kept: Default::default(),
            specials: Vec::new(),
            marked: Default::default(),
        })
        .collect();
    body(&m.body, regions)
}

fn planet(p: &gam::Planet) -> Planet {
    Planet {
        // `+0x6d`: the planet's orbit (a moon has its planet's orbit at
        // `+0x6c` and its own slot here).
        orbit: p.body.field_0c[1],
        variant: p.body.field_3c,
        body: body(&p.body, p.regions.iter().map(region).collect()),
        year: fixed(p.body.field_10),
        moons: p.moons.iter().map(moon).collect(),
        moon_slots: p.moons.iter().map(|m| m.body.field_0c[1]).collect(),
        owner: None,
        economy: Ledger::default(),
        tax_rate: Fixed::ZERO,
        budget: crate::spending::Budget {
            // Kept with the newest first.
            yields: p.field_184.iter().rev().copied().map(fixed).collect(),
            ..Default::default()
        },
        outpost: (p.field_1a8 != 0xff).then_some(p.field_1a8),
        improvement_queue: Vec::new(),
        ship_queue: Vec::new(),
        planet_queue: Vec::new(),
        // By slot; by empire once they are known (`GameState::from_original`).
        scans: p
            .scans
            .iter()
            .map(|s| match s.level {
                3 => crate::fog::Scan::Surface,
                4 | 5 => crate::fog::Scan::Full,
                _ => crate::fog::Scan::None,
            })
            .collect(),
        troops: Vec::new(),
        event_effects: Vec::new(),
        labourers: Vec::new(),
        buildings: Vec::new(),
        specials: p.specials.iter().filter_map(special).collect(),
        // Set once the empires are known ([`empires`]).
        migration_targets: 0,
        condemned: Vec::new(),
        ruins: Vec::new(),
        leader: None,
        name: String::new(),
        moves: Default::default(),
        unrest_causes: Vec::new(),
        zones: Vec::new(),
        // `+0x78`: turns since it was struck (-1 when destroyed).
        standing: crate::classes::Standing {
            struck: u8::try_from(p.body.field_18[0] as i8).unwrap_or(0),
            worth: Some(p.field_168),
            ..Default::default()
        },
        // `+0x178`, set from the start (`0x693500`).
        viceroy_off: p.field_178 == 0,
        // The military queue's `+0x18`, with the colony.
        repeat: p
            .colony
            .as_ref()
            .is_some_and(|c| c.markets[0].field_18 != 0),
    }
}

/// A star's class and figures (`+0x80` temperature, `+0x88` luminosity,
/// `+0x90` mass, `+0x98` radius, `+0xa0` age, `+0x55` the first orbit).
/// The save keeps the spectral letter without its subclass.
fn system(s: &gam::Star) -> StarSystem {
    StarSystem {
        star: StarInfo {
            luminosity_class: s.class[0].clone(),
            spectral: s.class[1].clone(),
            temperature: i64::from(s.field_80),
            luminosity: fixed(s.field_88[0]),
            mass: fixed(s.field_88[1]),
            radius: fixed(s.field_88[2]),
            first_orbit: s.field_54[1],
            age: i64::from(s.field_a0),
        },
        planets: s.planets.iter().map(planet).collect(),
        blockaded: Vec::new(),
        old_claims: Vec::new(),
    }
}

/// The map from the galaxy section. Stars keep the save's order, which is
/// their id. Each lane is listed under one of its stars (taken once if
/// under both); `L` lanes become
/// lanes, `O` off-road links and `H` wormholes (their byte is the
/// length, 4 to 8 in the samples; whether one is two-way is not traced). The save's lane levels are not traced, so every lane is
/// level 0. `orion` is the New Orions' star, from the players section.
pub fn galaxy(g: &gam::Galaxy, orion: Option<StarId>) -> Galaxy {
    let mut out = Galaxy {
        orion,
        settings: g.settings,
        ..Galaxy::default()
    };
    let mut seen = std::collections::BTreeSet::new();
    for (i, s) in g.stars.iter().enumerate() {
        let id = StarId(i as u32);
        out.stars.push(Star {
            id,
            position: Vec2 {
                x: fixed(s.position[0]),
                y: fixed(s.position[1]),
            },
            height: fixed(s.position[2]),
            kind: match s.kind {
                'B' => StarKind::BlackHole,
                'N' => StarKind::NeutronStar,
                _ => StarKind::Normal,
            },
        });
        out.names.push(s.name.clone());
        out.systems.push((s.kind == 'S').then(|| system(s)));
        for l in s.lanes.iter().flatten() {
            // A lane listed under both its stars is taken once.
            let key = (l.kind, l.ends.0.min(l.ends.1), l.ends.0.max(l.ends.1));
            if !seen.insert(key) {
                continue;
            }
            let (from, to) = (StarId(u32::from(l.ends.0)), StarId(u32::from(l.ends.1)));
            match l.kind {
                'H' => out.wormholes.push(Wormhole {
                    a: from,
                    b: to,
                    // Where the save keeps it is not traced.
                    two_way: false,
                    length: l.field_28.unwrap_or(0),
                }),
                'O' => out.offroad.push(Lane { from, to, level: 0 }),
                _ => out.lanes.push(Lane { from, to, level: 0 }),
            }
        }
    }
    // The galaxy's last list is the nebulae (`0x6078b0`, written by
    // `0x6077d0`): their number and star, their effects and their roll.
    for n in &g.entries {
        let star = StarId(u32::from(n.field_00[1]));
        if (star.0 as usize) < out.stars.len() {
            out.nebulae.push(Nebula {
                star,
                shape: n.field_10,
            });
        }
    }
    out
}

/// Each lane's enclosed and clear marks (`+0x10`, `+0x14`), by empire
/// instead of by slot, in the order of [`galaxy`]'s lanes and then its
/// wormholes.
pub fn lane_marks(g: &gam::Galaxy, slots: &[u8]) -> (Vec<u32>, Vec<u32>) {
    let by_empire = |bits: u32| {
        let held = |slot: u8| bits.checked_shr(u32::from(slot)).unwrap_or(0) & 1;
        let each = slots.iter().take(32).enumerate();
        each.fold(0, |m, (id, &slot)| m | held(slot) << id)
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut out = [Vec::new(), Vec::new()];
    for l in g.stars.iter().flat_map(|s| s.lanes.iter().flatten()) {
        let key = (l.kind, l.ends.0.min(l.ends.1), l.ends.0.max(l.ends.1));
        if l.kind != 'O' && seen.insert(key) {
            let marks = (by_empire(l.field_08[2]), by_empire(l.field_08[3]));
            out[usize::from(l.kind == 'H')].push(marks);
        }
    }
    out.into_iter().flatten().unzip()
}

/// The species family and race number of a race tag (`RACE7002`).
fn race_tag(tag: &str) -> Option<(i64, i64)> {
    let digits = tag.strip_prefix("RACE")?;
    let species = digits.get(..1)?.parse().ok()?;
    let race = digits.get(1..)?.parse().ok()?;
    Some((species, race))
}

/// A reference's star and orbit (`0x692190`: the star in the second
/// byte, the orbit in the third).
fn star_and_orbit(reference: u32) -> (StarId, u8) {
    let b = reference.to_be_bytes();
    (StarId(u32::from(b[1])), b[2])
}

/// The orders for a planet's tax rate (4) and spending shares (6) a person
/// gave that the empire's AI still keeps (`tAICommerce` `+0x1c`, read by
/// `0x5cd8e0` and used as saved). The target is an id (`0x68fea0`): the owner
/// in the top six bits, what it is in the next three (6 for a planet), the
/// orbit in bits 12 to 15 and the star in the lowest byte. Those at the
/// empire's own id are its finance screen's, and hold no viceroy back.
fn kept_orders(saved: &[Trade]) -> Vec<KeptOrder> {
    let one = |t: &Trade| {
        let id = t.field_38[0];
        if (id >> 23) & 7 != 6 {
            return None;
        }
        let number = |k: usize| i64::try_from(t.tags[k]).ok();
        // The viceroy passes over a tax record without the mark at `+0x34`;
        // the spending split does not look.
        let (category, value) = match t.field_30 {
            4 if t.field_34 != 0 => (None, number(0)?),
            6 => (Some(u8::try_from(t.tags[0]).ok()?), number(1)?),
            _ => return None,
        };
        Some(KeptOrder {
            star: StarId(id & 0xff),
            orbit: (id >> 12) as u8 & 0xf,
            category,
            value,
            weight: fixed(t.field_40[0]),
            turns: t.field_50[1] as i8,
        })
    };
    saved.iter().filter_map(one).collect()
}

/// The orbit of the planet that collects the system's tax: the system's
/// political unit names it as its recipient (`+0x1c`, a reference). When
/// it names none of the empire's planets there, the first listed.
fn tax_collector<T>(reference: u32, star: u8, planets: &[(u8, T)]) -> Option<u8> {
    let (at, orbit) = star_and_orbit(reference);
    let named = at == StarId(u32::from(star)) && reference.to_be_bytes()[3] == 0;
    planets
        .iter()
        .find(|(o, _)| named && *o == orbit)
        .or(planets.first())
        .map(|(o, _)| *o)
}

/// The intelligence offices (`0x606390`): each player's spies by place
/// (`0x614ad0`), its training line (`0x614e50`) and the risk it sets on
/// each empire (`+0x6c`, by slot). The office's edge (`+0x110`) is worked
/// out again each turn.
///
/// A spy: owner and target slots (`+4`, `+8`), experience (`+0xc`, a
/// byte), circle, dagger, cloak, luck (which may be below 0) and loyalty
/// (`+0x10` to `+0x20`), the skill count and three skills (`+0x24`,
/// `+0x28`), the name text, the name row, how fingered it is, its cost
/// and status (`+0x4c` to `+0x58`), two bytes the port has no use for
/// (`+0x5c`), turns in the field (`+0x60`), exposed and twice (`+0x64`),
/// a failed insertion or extraction (`+0x68`) with its slot (`+0x70`),
/// and the standing order (`+0x78`) with its slot (`+0x80`). A recruit:
/// circle, turns to train, turns left, cost, loyalty. `edges` takes the
/// office's edge over each empire (`+0x110`) as well: it is worked out as a
/// turn starts, so the spies' dice of the first turn go by the saved one.
pub fn spies(
    players: &[moo3_data::gam::players::Player],
    of_slot: &dyn Fn(u8) -> Option<EmpireId>,
    edges: bool,
    out: &mut crate::spies::Spies,
) {
    use crate::spies::{Recruit, Spy};
    let slot_of = |v: u64| u8::try_from(v as u32 as i32).ok().and_then(of_slot);
    for p in players {
        let Some(id) = of_slot(p.slot) else { continue };
        let i = &p.empire.intelligence;
        let office = out.office_mut(id);
        for (k, &r) in i.field_a.iter().enumerate() {
            if let Some(e) = u8::try_from(k).ok().and_then(of_slot) {
                if let Some(place) = office.risk.get_mut(e.0 as usize) {
                    *place = i64::from(r as i32);
                }
            }
        }
        for (k, &v) in i.field_e.iter().enumerate().filter(|_| edges) {
            if let Some(e) = u8::try_from(k).ok().and_then(of_slot) {
                if let Some(place) = office.advantage.get_mut(e.0 as usize) {
                    *place = i64::from(v as i32);
                }
            }
        }
        office.spies = vec![None; i.agents.capacity as usize];
        for (k, a) in &i.agents.items {
            let Ok(k) = usize::try_from(*k) else { continue };
            if k >= office.spies.len() {
                office.spies.resize(k + 1, None);
            }
            let int = |v: u32| i64::from(v as i32);
            let mut s = Spy::new(slot_of(u64::from(a.field_a[0])).unwrap_or(id));
            s.target = slot_of(u64::from(a.field_a[1]));
            s.experience = i64::from(a.field_b);
            s.circle = u8::try_from(a.field_c[0]).unwrap_or(0);
            s.dagger = int(a.field_c[1]);
            s.cloak = int(a.field_c[2]);
            s.luck = int(a.field_c[3]);
            s.loyalty = int(a.field_c[4]);
            s.skills = a
                .field_e
                .iter()
                .take(usize::from(a.field_d).min(3))
                .filter_map(|&v| u8::try_from(v).ok())
                .collect();
            s.name = int(a.field_f[0]);
            s.fingered = int(a.field_f[1]);
            s.cost = int(a.field_f[2]);
            s.status = u8::try_from(a.field_f[3]).unwrap_or(0);
            s.field_turns = int(a.field_h);
            s.exposed = a.field_i[0] != 0;
            s.again = a.field_i[1] != 0;
            s.result = u8::try_from(a.field_j).unwrap_or(0);
            s.result_target = slot_of(a.field_k);
            s.order = u8::try_from(a.field_l).unwrap_or(0);
            s.order_target = slot_of(a.field_m);
            office.spies[k] = Some(s);
        }
        office.queue = i
            .operations
            .iter()
            .map(|o| {
                o.map(|o| Recruit {
                    circle: u8::try_from(o.field_a[0]).unwrap_or(0),
                    time: i64::from(o.field_a[1] as i32),
                    left: i64::from(o.field_a[2] as i32),
                    cost: i64::from(o.field_a[3] as i32),
                    loyalty: i64::from(o.field_a[4] as i32),
                    paid: None,
                })
            })
            .collect();
    }
}

/// The empires, and the save's slot of each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Empires {
    pub empires: Vec<Empire>,
    /// The original's slot of each empire, by id.
    pub slots: Vec<u8>,
    /// The race rules, which know these empires' peoples.
    pub races: std::sync::Arc<RaceRules>,
}

impl Empires {
    /// The empire in the original's slot `slot`.
    pub fn of_slot(&self, slot: u8) -> Option<EmpireId> {
        let i = self.slots.iter().position(|&s| s == slot)?;
        Some(EmpireId(i as u32))
    }
}

/// The senate's bills before it (`+0x18`) and laws in force (`+0x24`),
/// as the port keeps them. A bill's id (`+0x10`) is a law's `Orion
/// Senate Laws` row id (`SenLaw21`) or a proposal's (`OSPCOMND`); slots
/// (`+0x18`, `+0x19`, `+0xb0` and each vote) become the empires in them.
/// An item whose id the rules do not know is left out.
pub fn senate_bills(
    items: &[Option<small::SenateItem>],
    rules: &moo3_data::rules::senate::SenateRules,
    of_slot: &dyn Fn(u8) -> Option<EmpireId>,
) -> Vec<crate::senate::Bill> {
    use crate::senate::{kind, Bill, BillId, SLOTS};
    items
        .iter()
        .flatten()
        .filter_map(|item| {
            let tag = item.id();
            let id = match rules.laws.iter().position(|l| l.id == tag) {
                Some(row) => BillId::Law(u16::try_from(row).ok()?),
                None => {
                    let k = kind::IDS.iter().position(|&k| k == tag)?;
                    BillId::Proposal(u8::try_from(k).ok()?)
                }
            };
            let empire = |slot: u8| (slot != 0xff).then(|| of_slot(slot)).flatten();
            let mut b = Bill::new(id, empire(item.field_18[0]), empire(item.field_b0 as u8));
            b.seconder = empire(item.field_18[1]);
            if let Some(p) = item.field_b8 {
                b.param = p as i32 as i8;
            }
            b.stage = u8::try_from(item.field_1c).unwrap_or(u8::MAX);
            for (slot, &v) in item.votes.iter().enumerate() {
                if let Some(e) = of_slot(slot as u8).filter(|e| (e.0 as usize) < SLOTS) {
                    b.votes[e.0 as usize] = u8::try_from(v).unwrap_or(0);
                }
            }
            b.yes = i64::from(item.field_a0[0] as i16);
            b.no = i64::from(item.field_a0[1] as i16);
            b.turns = i64::from(item.field_a0[2] as i16);
            b.years = item.field_a8.map(|y| i64::from(y as i32));
            Some(b)
        })
        .collect()
}

/// The ballots cast in an election under way (`+0x48`, by slot: a
/// candidate's slot, -1 none). Between elections the same list holds each
/// candidate's share of the last one in percent, which is left out.
pub fn senate_ballots(saved: &small::Senate, slots: &[u8], senate: &mut crate::senate::Senate) {
    if saved.field_40 == 0 {
        return;
    }
    let empire = |slot: u32| {
        let i = slots.iter().position(|&s| u32::from(s) == slot)?;
        Some(EmpireId(i as u32))
    };
    for (&slot, ballot) in slots.iter().zip(&mut senate.ballots) {
        *ballot = saved
            .field_48
            .get(usize::from(slot))
            .and_then(|&c| empire(c));
    }
}

/// The laws each empire ignores (its map at `+0x6b8`, a law's id to
/// whether it does).
pub fn ignored_laws(
    players: &[Player],
    rules: &moo3_data::rules::senate::SenateRules,
    of_slot: &dyn Fn(u8) -> Option<EmpireId>,
    senate: &mut crate::senate::Senate,
) {
    for p in players {
        let Some(e) = of_slot(p.slot) else {
            continue;
        };
        for &(id, on) in &p.empire.field_6b8 {
            let id = small::tag_text(id);
            let row = rules.laws.iter().position(|l| l.id == id);
            if let Some(row) = row.and_then(|r| u16::try_from(r).ok()) {
                senate.ignore(e, row, on != 0);
            }
        }
    }
}

/// A saved diplomatic message (`0x5b5a10`) as the port keeps one: `+4`
/// emphasis, `+8` and `+9` the sender's and receiver's slots, `+0x10`
/// status, `+0x14` the reply's emphasis, the four rolled lists, and a
/// trade agreement's size and value or a declaration's cause (`+0x4c`), the
/// items of a gift, a demand or an exchange (the sender's `+0x4c`, the
/// receiver's `+0x58`) and those of a counter-offer (`+0x48`).
/// `None` when either empire is not one the port keeps. Without
/// `applications` the items are left out, as until network protocol 129.
fn message(
    m: &small::Message,
    applications: Option<&[crate::projects::AppRule]>,
    of_slot: &dyn Fn(u8) -> Option<EmpireId>,
) -> Option<crate::diplomacy::Message> {
    use crate::diplomacy::Rolled;
    use moo3_data::modifier::Op;
    let b = &m.base;
    let mut out = crate::diplomacy::Message::new(
        u8::try_from(m.kind).ok()?,
        of_slot(b.field_08)?,
        of_slot(b.field_09)?,
        u8::try_from(b.field_04).unwrap_or(3),
        false,
    );
    out.status = u8::try_from(b.field_0c[1]).unwrap_or(crate::diplomacy::status::NEW);
    out.reply_emphasis = u8::try_from(b.field_0c[2]).unwrap_or(7);
    if b.modifiers.iter().any(|l| !l.is_empty()) {
        out.mods = b
            .modifiers
            .iter()
            .map(|l| {
                l.iter()
                    .filter_map(|x| {
                        let op = match x.op {
                            b'+' => Op::Add,
                            b'-' => Op::Sub,
                            b'*' => Op::Mul,
                            b'/' => Op::Div,
                            b'=' => Op::Set,
                            _ => return None,
                        };
                        Some(Rolled {
                            tag: tag(x.tag),
                            op,
                            value: fixed(x.value),
                        })
                    })
                    .collect()
            })
            .collect();
    }
    let items = |l: &[Option<small::ExchangeItem>; 3]| -> Vec<crate::exchange::Item> {
        let rules = applications.unwrap_or_default();
        let one = |i| item(i, rules, of_slot);
        match applications {
            Some(_) => l.iter().flatten().filter_map(one).collect(),
            None => Vec::new(),
        }
    };
    if let Some(c) = &b.counter {
        out.counter = items(c);
    }
    match &m.body {
        small::MessageBody::Deal(d) => out.items = [items(&d.give), items(&d.take)],
        small::MessageBody::Agreement { field_4c, field_50 } => {
            out.size = *field_4c;
            out.value = fixed(*field_50);
        }
        small::MessageBody::Obligation(e) => out.against = of_slot(*e),
        // A tribute's amount (`+0x50`), and the one a surrender carries.
        small::MessageBody::Note {
            field_50: Some(v), ..
        } if m.kind == u32::from(crate::diplomacy::PAY_TRIBUTE) => {
            out.tribute = i64::from(*v as i32)
        }
        small::MessageBody::Surrender(Some(t)) => {
            if let small::MessageBody::Note {
                field_50: Some(v), ..
            } = &t.body
            {
                out.tribute = i64::from(*v as i32);
            }
        }
        small::MessageBody::Note { field_4c, .. } if m.kind == 14 => out.justified = *field_4c != 0,
        _ => {}
    }
    Some(out)
}

/// The power graph's turns (`POWERGSV`, `tPowerGraph`): each snapshot's
/// figures moved from the save's slots to the port's empire ids. Whom
/// each empire had met is kept only for the person who saved: the list of
/// empires gives the turns of contact with them (`+0x30` to `+0x34`), and
/// a snapshot is the turn after its place in the list (`0x45f4c0`).
pub fn power_history(
    graph: &small::PowerGraph,
    slots: &[u8],
    empires: &[Empire],
) -> Vec<crate::events::PowerTurn> {
    use crate::events::{PowerTurn, SLOTS};
    let ids: Vec<(usize, usize)> = slots
        .iter()
        .enumerate()
        .map(|(id, &slot)| (id, usize::from(slot)))
        .filter(|&(id, slot)| id < SLOTS && slot < SLOTS)
        .collect();
    let id_of = |slot: u32| slots.iter().position(|&s| u32::from(s) == slot);
    let people: Vec<usize> = empires
        .iter()
        .enumerate()
        .filter(|(i, e)| *i < SLOTS && e.controller == Controller::Human)
        .map(|(i, _)| i)
        .collect();
    graph
        .entries
        .iter()
        .enumerate()
        .map(|(k, x)| {
            let mut t = PowerTurn::default();
            for &(id, slot) in &ids {
                t.power[id] = Fixed::from_raw(x.field_08[slot]);
                t.ranks[id] = x.field_108[slot];
                t.tech[id] = x.field_128[slot];
                t.planets[id] = x.field_148[slot];
                t.regions[id] = x.field_1c8[slot];
                t.people[id] = Fixed::from_raw(x.field_1e8[slot]);
                t.met[id] = 1 << id;
            }
            let turn = k as u32 + 1;
            for e in &graph.empires {
                let [_, _, first, last] = e.field_28;
                let Some(them) = id_of(e.field_1c).filter(|&i| i < SLOTS) else {
                    continue;
                };
                if first > 0 && first <= turn && turn <= last {
                    for &me in &people {
                        t.met[me] |= 1 << them;
                    }
                }
            }
            t
        })
        .collect()
}

/// The random events under way (`tRandomEvent` `0x7b9bd0`: turns left
/// `+0x04`, row `+0x08`, the empire's slot `+0x0c`, its effects, and
/// whether it is new `+0x1c`). An effect not named after its row is a
/// planet special's, which has no row. A planet effect's target holds the
/// orbit and the star in its low half; the rest of it is left over from
/// memory. An event has one effect in the shipped game.
pub fn events(
    saved: &[small::Event],
    of_slot: &dyn Fn(u8) -> Option<EmpireId>,
    rows: &[moo3_data::rules::events::EventRow],
) -> Vec<crate::events::Event> {
    use crate::events::Effect;
    let entries = |v: &[small::Modifier]| -> Vec<crate::modifiers::Entry> {
        v.iter()
            .filter_map(|m| {
                crate::specials::entry(&crate::specials::Effect {
                    tag: tag(m.tag),
                    op: m.op,
                    value: fixed(m.value),
                })
            })
            .collect()
    };
    let number = |v: u32| i64::from(v as i32);
    saved
        .iter()
        .filter_map(|e| {
            let effect = e.effects.first()?;
            let row = usize::try_from(e.field_08).ok();
            let row = row.filter(|&r| rows.get(r).is_some_and(|r| r.name == effect.name));
            let made = match (effect.tag.as_str(), &effect.body) {
                ("EvEmpMod", small::EffectBody::Modifiers { modifiers, .. }) => {
                    Effect::Empire(entries(modifiers))
                }
                ("EvPltMod", small::EffectBody::Modifiers { target, modifiers }) => {
                    let [.., orbit, star] = target.to_be_bytes();
                    Effect::Planet {
                        at: Some((StarId(u32::from(star)), orbit >> 4)),
                        mods: entries(modifiers),
                    }
                }
                (_, small::EffectBody::Leader { modifiers, .. }) => {
                    Effect::Leader(entries(modifiers))
                }
                ("EvResApp", small::EffectBody::Unit { field_0c, .. }) => {
                    Effect::Research(number(*field_0c))
                }
                ("EvResSab", small::EffectBody::Unit { field_0c, .. }) => {
                    Effect::Sabotage(number(*field_0c))
                }
                (_, small::EffectBody::Collateral { field_0c, .. }) => Effect::Collateral {
                    strength: number(field_0c[0]),
                    class: number(field_0c[1]),
                },
                (_, small::EffectBody::Entourage(_)) => Effect::Hire,
                _ => Effect::Other,
            };
            Some(crate::events::Event {
                row: row.unwrap_or(crate::events::SPECIAL),
                turns: number(e.field_04),
                empire: of_slot(e.field_0c)?,
                first: e.field_1c != 0,
                effect: made,
                sitrep: row
                    .and_then(|r| rows.get(r))
                    .map_or(String::new(), |r| r.sitrep.clone()),
            })
        })
        .collect()
}

/// Something a saved message gives or asks for (`0x5b92a0`): its worth to the
/// message's sender and receiver (`+4`, `+8`), then a planet's reference, a
/// technology's tag or a promised pronouncement's kind, with the empire it is
/// about when that is a third one (its slot, `+0x14`). The third number of the
/// base is the weight it was drawn by, which nothing reads again. `None` for
/// money, which moves nothing (`0x5b9500`), and for what the rules or the
/// port's empires do not have.
fn item(
    i: &small::ExchangeItem,
    applications: &[crate::projects::AppRule],
    of_slot: &dyn Fn(u8) -> Option<EmpireId>,
) -> Option<crate::exchange::Item> {
    use crate::exchange::Goods;
    let goods = match i.kind {
        2 => {
            let (star, orbit) = star_and_orbit(u32::try_from(i.value).ok()?);
            Goods::Planet { star, orbit }
        }
        3 => {
            let saved = tag(i.value);
            let saved = String::from_utf8_lossy(&saved.0);
            let app = applications.iter().position(|a| names(&saved, &a.id))?;
            Goods::Tech(u16::try_from(app).ok()?)
        }
        4 | 5 => Goods::Promise {
            kind: u8::try_from(i.value).ok()?,
            against: match i.kind {
                5 => Some(of_slot(i.field_14)?),
                _ => None,
            },
        },
        _ => return None,
    };
    let worth = [i.base[0] as i32, i.base[1] as i32];
    Some(crate::exchange::Item { goods, worth })
}

/// Each relation's figures from the save (`0x5d1150`), over the records
/// `establish` made: stance, contact, relation, the war and peace
/// counts, the messages in force, and each side's view (`0x5d0ca0`).
/// Only the low four flags of `+0x28` are kept, as loading a game does in
/// the original (`0x5b54e0`): who declared war, and which answers and
/// threats it heard, are forgotten. The stance each side's military last saw
/// (its `+0x1f0` table, by slot) comes from `players`: a relation turn that
/// changed the stance, as a war's lapse does, was not seen yet when the game
/// was saved, and the border policy starts over from it the turn after.
/// `applications` are the technologies the messages' items name; without them
/// the items are left out.
pub fn relations(
    saved: &[small::Relation],
    players: &[Player],
    applications: Option<&[crate::projects::AppRule]>,
    of_slot: &dyn Fn(u8) -> Option<EmpireId>,
    diplomacy: &mut crate::diplomacy::Diplomacy,
) {
    use crate::diplomacy::Stance;
    let i16_of = |v: u16| i32::from(v as i16);
    for r in saved {
        let (Some(a), Some(b)) = (of_slot(r.between.0), of_slot(r.between.1)) else {
            continue;
        };
        let Some(rel) = diplomacy.relation_mut(a, b) else {
            continue;
        };
        rel.stance = match r.field_08[0] {
            0 => Stance::EnforcedPeace,
            1 => Stance::Treaty,
            3 => Stance::War,
            _ => Stance::Neutral,
        };
        rel.contact = u8::try_from(r.field_08[1]).unwrap_or(1);
        rel.relation = i16_of(r.field_10[0]);
        rel.base = i16_of(r.field_10[1]);
        rel.change = i16_of(r.field_10[2]);
        rel.war_turns = i16_of(r.field_10[3]);
        rel.peace_turns = i16_of(r.field_10[4]);
        let one =
            |m: &Option<small::Message>| m.as_ref().and_then(|m| message(m, applications, of_slot));
        let all = |l: &[small::Message]| {
            l.iter()
                .filter_map(|m| message(m, applications, of_slot))
                .collect()
        };
        rel.war_declaration = one(&r.field_1c);
        rel.pronouncements = all(&r.field_24);
        rel.peace = one(&r.field_2c);
        rel.treaty = one(&r.field_30);
        rel.trade = all(&r.field_38);
        let code = i8::try_from(rel.stance.code()).unwrap_or(-1);
        // The save's first side is the lower slot's; the port's is the
        // lower id's.
        let order = if a.0 < b.0 { [0, 1] } else { [1, 0] };
        let between = [r.between, (r.between.1, r.between.0)];
        for ((k, st), (own, other)) in order.into_iter().zip(&r.stances).zip(between) {
            let side = &mut rel.sides[k];
            let v = &st.field_00;
            side.casus_belli = i16_of(v[0]);
            side.casus_belli_change = i16_of(v[1]);
            side.base_core = i16_of(v[2]);
            side.government = i16_of(v[3]);
            side.planet_goodwill = i16_of(v[4]);
            side.planet_goodwill_turns = i16_of(v[5]);
            for (t, &x) in side.proposal_turns.iter_mut().zip(&v[6..10]) {
                *t = i16_of(x);
            }
            for (t, &x) in side.reactions.iter_mut().zip(&v[10..16]) {
                *t = i16_of(x);
            }
            side.gave_up = st.field_20 != 0;
            side.flags = st.field_24[1] & 0xf;
            side.means_war = i16_of(st.field_2c[0]);
            side.war_limit = i16_of(st.field_2c[1]);
            side.border_policy = (st.field_30 & 0xff) as u8;
            side.war_score = fixed(st.field_38[0]);
            side.last_war_score = fixed(st.field_38[1]);
            side.read = all(&st.field_50);
            side.inbox = all(&st.field_5c);
            side.last_sent = u8::try_from(st.field_64).unwrap_or(0);
            side.seen_stance = seen_stance(players, own, other).unwrap_or(code);
        }
    }
}

/// The stance the military of slot `own` last saw with slot `other`, -1 for
/// none yet; nothing for an empire without a military in the save.
fn seen_stance(players: &[Player], own: u8, other: u8) -> Option<i8> {
    let p = players.iter().find(|p| p.slot == own)?;
    let military = p.empire.unit.ai.as_ref()?.military.as_ref()?;
    let seen = *military.field_b.get(usize::from(other))?;
    i8::try_from(seen as i32).ok()
}

/// Each empire's leaders from the save: the ruler (the empire's own
/// leader, `+0x20`, a `tLeaderMain`), the plain leader in its second job
/// (`+0x238`) and the entourage (`+0x23c`), each entourage leader found by
/// its description id (`+0x38`, column 1 of `EntourageLeaderListb`). The
/// leader history (`LDRHSTSV`) gives who has ever hired each entourage
/// leader, a bit for each slot, made a bit for each empire.
pub fn leaders(
    players: &[Player],
    slots: &[u8],
    rules: &crate::leaders::LeaderRules,
    history: &[u32],
    empires: &mut [Empire],
) -> crate::leaders::Hired {
    use crate::leaders::{Entourage, PlainLeader, Ruler};
    use small::Leader;
    for (e, &slot) in empires.iter_mut().zip(slots) {
        let Some(p) = players.iter().find(|p| p.slot == slot) else {
            continue;
        };
        if let Some(Leader::Main {
            base,
            names,
            numbers,
            bytes,
            ..
        }) = &p.empire.unit.leader
        {
            e.ruler = Some(Ruler {
                name: crate::names::LeaderName {
                    first: names[0].clone(),
                    last: names[1].clone(),
                    nickname: names[2].clone(),
                    title: names[3].clone(),
                },
                kind: u8::try_from(numbers[0]).unwrap_or(0),
                nature: u8::try_from(numbers[1]).unwrap_or(0),
                priority: u8::try_from(numbers[2]).unwrap_or(0),
                style: u8::try_from(base.field_08).unwrap_or(0),
                ability: base.field_04,
                persuasion: i64::from(bytes[0]),
                ambition: i64::from(bytes[1]),
                loyalty: i64::from(bytes[2]),
                luck: i64::from(base.field_06 as i16),
            });
        }
        let plain = |l: &Option<Leader>| match l {
            Some(Leader::Fb(base) | Leader::Main { base, .. }) => Some(PlainLeader {
                ability: base.field_04,
                luck: i64::from(base.field_06 as i16),
            }),
            _ => None,
        };
        if let Some(d) = plain(&p.empire.leader_238) {
            e.deputy = Some(d);
        }
        // The other jobs, in the order the empire made them.
        let jobs = &mut e.jobs;
        for (place, l) in jobs.ministries.iter_mut().zip(&p.empire.leaders_254) {
            *place = plain(l);
        }
        for (place, l) in jobs.office.iter_mut().zip(&p.empire.intelligence.leaders) {
            *place = plain(l);
        }
        for (place, l) in jobs.military.iter_mut().zip(&p.empire.leaders_260) {
            *place = plain(l);
        }
        jobs.territorial = plain(&p.empire.leader_24c);
        for (place, l) in e.entourage.iter_mut().zip(&p.empire.leaders) {
            *place = match l {
                Some(Leader::Entourage {
                    base,
                    field_38,
                    name,
                    ..
                }) => {
                    let id = tag(*field_38).to_string();
                    rules
                        .entourage
                        .iter()
                        .position(|r| r.description == id.trim())
                        .and_then(|i| u16::try_from(i).ok())
                        .map(|leader| Entourage {
                            leader,
                            luck: i64::from(base.field_06 as i16),
                            name: name.clone(),
                        })
                }
                _ => None,
            };
        }
    }
    let mut hired = crate::leaders::Hired(vec![0; rules.entourage.len()]);
    for (bits, &saved) in hired.0.iter_mut().zip(history) {
        for (id, &slot) in slots.iter().enumerate() {
            if slot < 32 && saved & (1 << slot) != 0 && id < 32 {
                *bits |= 1 << id;
            }
        }
    }
    hired
}

/// The empires from the players section: the New Orions (slot 0) as
/// empire 0, then the header's players in slot order. The Guardian (slot
/// 32) is no empire in the port ([`guardian`] reads what it holds). A
/// player in a slot below 16 is a person.
///
/// From each empire record: the name, flag and colour, race (from the
/// header's race tag), capital, government and the turns since it
/// changed, treasury, tax rates, the four budget items the port has
/// and their shares, research points, war footing, spending policy and
/// oppression. Each planet its systems hold becomes its, with the
/// population of each region that is its (region `+0x08` the slot,
/// `+0x10` the number). Natives keep their own regions, on its planets
/// and on those nobody owns.
///
/// `records` are the save's race records: an empire whose record has other
/// picks than its race's own gets them ([`saved_picks`]).
pub fn empires(
    header: &Header,
    players: &[Player],
    records: &[small::Species],
    g: &gam::Galaxy,
    races: &std::sync::Arc<RaceRules>,
    galaxy: &mut Galaxy,
) -> Empires {
    let mut out = Empires {
        empires: Vec::new(),
        slots: Vec::new(),
        races: races.clone(),
    };
    let mut chosen: Vec<&Player> = players.iter().filter(|p| p.slot == 0).collect();
    chosen.extend(
        players
            .iter()
            .filter(|p| p.slot != 0 && header.players.iter().any(|h| h.empire == p.empire.name)),
    );
    for p in chosen {
        let e = &p.empire;
        let id = EmpireId(out.empires.len() as u32);
        let race = if p.slot == 0 {
            Some(crate::empire::ELDER_RACE)
        } else {
            header
                .players
                .iter()
                .find(|h| h.empire == e.name)
                .and_then(|h| race_tag(&h.race))
                .and_then(|(s, r)| races.choice_for(s, r))
        };
        // People play from slot 1 up; a new game puts its `n` computer
        // players in slots 32 - n to 31 (`0x4c651b`), and there are at
        // most 16, so every slot below 16 is a person's. (The host's data,
        // `MASTERSV`, flags slot 1 in a single-player save but nothing, or
        // slots 1, 6, 7 and 8, in the LAN game's, so it does not say.)
        let human = (1..16).contains(&p.slot);
        let controller = if human {
            Controller::Human
        } else {
            Controller::Ai
        };
        let (home, orbit) = star_and_orbit(e.capital);
        let home = (home.0 < galaxy.stars.len() as u32).then_some(home);
        let mut m = Empire::new(
            id,
            e.name.trim_end().to_owned(),
            controller,
            race.unwrap_or(0),
            home,
        );
        if (1..=FLAGS).contains(&p.flag) {
            m.flag = p.flag;
        }
        if p.colour < u16::from(COLOURS) {
            m.colour = p.colour as u8;
        }
        m.capital = home.map(|_| orbit);
        // Its systems and their planets, in the order it gained them.
        m.holdings = e
            .sectors
            .iter()
            .flat_map(|(_, s)| &s.systems)
            .map(|(_, star, sys)| {
                (
                    u32::from(*star),
                    sys.planets.iter().map(|(o, _)| *o).collect(),
                )
            })
            .collect();
        m.government = u8::try_from(e.government).unwrap_or(0);
        m.government_turns = e.government_turns;
        // What its research ministry settled on last turn.
        m.research_goal = crate::research_requests::Goal {
            tag: (e.field_350 != 0).then(|| Tag(e.field_350.to_le_bytes())),
            weight: e.field_358 as i32,
        };
        // The development plans (`+0x214`): each class's three slots, a
        // plan's tag or 0 for none.
        m.plans = crate::classes::Plans(
            e.field_1d8
                .iter()
                .filter_map(|(class, slots)| {
                    let class = u8::try_from(*class).ok()?;
                    let slots = slots.map(|(tag, _)| {
                        (tag != 0).then(|| crate::modifiers::Tag(tag.to_le_bytes()))
                    });
                    Some((class, slots))
                })
                .collect(),
        );
        m.other_series = e.other_series != 0;
        m.bankrupt = e.bankrupt != 0;
        // The punishment counter (`+0x294`): without it the New Orions
        // of a loaded game wait five turns before they can punish.
        m.smackdowns = i64::from(e.smackdowns);
        // Planets its AI has already sent a colony ship to. Those of a
        // task force on its way are dropped in [`fleets`].
        let ai = p.empire.unit.ai.as_ref();
        m.kept_orders = ai.map_or_else(Vec::new, |a| kept_orders(&a.commerce));
        let military = ai.and_then(|a| a.military.as_ref());
        if let Some(military) = military {
            m.colony_targets = targets(&military.marks[0]);
            m.outpost_targets = targets(&military.marks[1]);
        }
        let asked = military;
        let asked = asked.into_iter().flat_map(|m| &m.targets.items);
        m.settling = asked
            .filter(|(_, t)| t.field_18 == 2)
            .map(|(_, t)| (StarId(u32::from(t.field_04[0])), t.field_04[1]))
            .collect();
        m.treasury = i64::from(e.treasury);
        m.heavy_foot = fixed(e.unit.field_24);
        m.troop_pool = troop_pool(&e.rosters.items);
        // Its own forced labourers (`+0x27c`); the second list is robots.
        m.labourers = labourers(&e.populations[0]);
        m.taxes = TaxRates {
            empire: fixed(e.taxes[0]),
            system: fixed(e.taxes[1]),
            planet: fixed(e.taxes[2]),
        };
        for i in 0..BUDGET_ITEMS {
            m.budget_items[i] = i64::from(e.budget_items[i]);
            m.budget_shares[i] = u16::try_from(e.budget_shares[i]).unwrap_or(u16::MAX);
        }
        m.maintenance = i64::from(e.budget_items[9]);
        // Last turn's taxes (`+0x30`), which the budget's sliders share
        // out until this turn's come in.
        m.ledger.taxes = i64::from(e.unit.field_30[0]);
        // What they were on: the gross product and trade of the planets it
        // had then (`+0x34`, `+0x38`).
        m.ledger.gross_product = i64::from(e.unit.field_30[1] as i32);
        m.ledger.trade = i64::from(e.unit.field_30[2] as i32);
        // Its interest on debt (`+0x328`) and what trade made or lost
        // (`+0x334`), which the finance adviser counts too.
        m.ledger.debt_interest = i64::from(e.field_328[0] as i32);
        // The treasury its turn started with (`+0x148`) and the gifts its
        // planets will send next (`+0x330`): two more of the ledger's.
        m.ledger.start_treasury = i64::from(e.field_13c[3] as i32);
        m.ledger.planet_gifts = i64::from(e.field_328[2] as i32);
        m.trade_income = i64::from(e.field_328[3] as i32);
        // The Orion Senate's dues paid to it this turn (`+0x338`), already
        // in the treasury: the finance ledger's Orion Senate Trade.
        m.ledger.senate_trade = i64::from(e.field_328[4] as i32);
        // What its own forced labourers made (`+0x654`, the accounts'
        // `+0x7c`).
        m.labour_income = i64::from(e.accounts.field_00[31] as i32);
        m.owed = i64::from(e.budget_items[4]) + i64::from(e.budget_items[6]);
        // Tribute received and paid this turn (`+0x33c`, `+0x340`),
        // and budget item 7, which the next update pays.
        m.tribute_received = i64::from(e.field_328[5] as i32);
        m.tribute_paid = i64::from(e.field_328[6] as i32);
        m.tribute_item = i64::from(e.budget_items[7]);
        m.transfers_lost = i64::from(e.field_108[1] as i32);
        let sectors = p.empire.sectors.iter().map(|(_, s)| s);
        let held = sectors.flat_map(|s| &s.systems);
        m.systems = held
            .map(|&(_, star, _)| moo3_core::StarId(u32::from(star)))
            .collect();
        // The first five of the six star sets at `+0x35c`.
        let stars = |i: usize| {
            let set = e.field_35c.get(i).into_iter().flatten();
            let mut v: Vec<_> = set
                .map(|&(star, _)| moo3_core::StarId(u32::from(star)))
                .collect();
            v.sort_unstable();
            v
        };
        m.shared_stars = stars(0);
        m.threatened_stars = stars(1);
        m.border_stars = stars(2);
        m.met_stars = stars(3);
        m.near_stars = stars(4);
        m.research = i64::from(e.field_108[2]);
        // What diplomacy brought, spent with the next turn's points.
        m.research_brought = i64::from(e.field_13c[0] as i32);
        m.war_footing = u8::try_from(e.field_13c[4]).unwrap_or(0);
        m.spending_policy = u8::try_from(e.field_13c[5]).unwrap_or(crate::empire::BALANCED);
        m.oppression = i64::from(e.field_1fc[1]);
        m.zoning = u8::try_from(e.field_1fc[3])
            .ok()
            .filter(|&z| z <= crate::empire::ZONING_BALANCED)
            .unwrap_or(crate::empire::ZONING_NATURAL);
        m.press = u8::try_from(e.field_1fc[4]).unwrap_or(0);
        m.may_settle = e.field_2f8 != 0;
        m.slave_oppression = i64::from(e.field_1fc[2]);
        m.no_labourers = e.field_1fc[0] != 0;
        m.slot = p.slot;
        out.empires.push(m);
        out.slots.push(p.slot);
    }
    // Whose people each empire's are (`+0x80`, `+0x81`): of those that share
    // a number, as one that broke away does, the first stands for them all.
    let own: Vec<_> = out
        .slots
        .iter()
        .map(|s| players.iter().find(|p| p.slot == *s))
        .map(|p| p.map(|p| p.empire.field_80))
        .collect();
    for i in 0..out.empires.len() {
        if let Some(first) = own.iter().position(|p| p.is_some() && *p == own[i]) {
            out.empires[i].kin = EmpireId(first as u32);
        }
    }
    let mut rules = (**races).clone();
    let started = out.empires.iter().filter(|e| e.kin == e.id);
    rules.peoples.starters = started.map(|e| (e.id, e.race)).collect();
    rules.peoples.follow(&out.empires);
    // Races changed with CUSTOMIZE. Empires of one people share its record.
    for e in out.empires.iter().filter(|e| e.kin == e.id) {
        let number = own.get(e.id.0 as usize).copied().flatten();
        let record = records
            .iter()
            .find(|r| Some([r.bytes[0], r.bytes[1]]) == number);
        let Some(picks) = record.and_then(|r| saved_picks(&rules.picks, r)) else {
            continue;
        };
        if rules.default_picks(e.race).as_ref() == Some(&picks) {
            continue;
        }
        if let Ok(c) = rules.customised(e.race, &picks) {
            rules.custom.push(crate::homeworld::CustomRace {
                empire: e.id,
                race: c.race,
                series: c.series,
                homeworld: c.homeworld,
            });
        }
    }
    out.races = std::sync::Arc::new(rules);
    let races = &*out.races.clone();
    // Whom the New Orions mean to punish (their military's `+0x27c`).
    let marked = players
        .iter()
        .find(|p| p.slot == 0)
        .and_then(|p| p.empire.unit.ai.as_ref()?.military.as_ref())
        .filter(|m| m.smackdown != 0)
        .and_then(|m| out.of_slot(m.smackdown));
    if let Some(orions) = out.empires.first_mut() {
        orions.smackdown = marked;
    }
    // The planets each empire's systems hold.
    for (p, id) in players
        .iter()
        .filter_map(|p| Some((p, out.of_slot(p.slot)?)))
    {
        for (_, sector) in &p.empire.sectors {
            for (_, star, system) in &sector.systems {
                let Some(Some(s)) = galaxy.systems.get_mut(usize::from(*star)) else {
                    continue;
                };
                if system.field_8c != 0 {
                    s.blockaded.push(id);
                }
                let collecting = tax_collector(system.unit.reference, *star, &system.planets);
                for (orbit, unit) in &system.planets {
                    if let Some(planet) = s.planets.iter_mut().find(|x| x.orbit == *orbit) {
                        planet.owner = Some(id);
                        planet.budget.collects_for = (collecting == Some(*orbit)).then_some(id);
                        // The planet's gross product (`+0x34`), which the
                        // advisers read before the turn works it out again.
                        planet.economy.gross_product = i64::from(unit.field_30[1] as i32);
                        // What its ports earned by trade (`+0x38`).
                        planet.economy.trade = i64::from(unit.field_30[2] as i32);
                        // What it raised at its own rate (`+0x30`), part of
                        // what it can spend.
                        planet.budget.income = i64::from(unit.field_30[0] as i32);
                        // The grants it had last turn (`+0x3c`) and any on
                        // their way (`+0x40`, 0 between turns).
                        planet.budget.granted = i64::from(unit.field_30[3] as i32);
                        planet.budget.granting = i64::from(unit.field_30[4] as i32);
                        // The leader in its job.
                        if let Some(small::Leader::Fb(l)) = &unit.leader {
                            planet.leader = Some((id, l.field_04));
                        }
                    }
                }
            }
        }
    }
    // Each region's people (`+0x18` the species, `+0x19` the race,
    // `+0x10` the number): natives wherever they live, on a planet with
    // an owner or without, and on an owned planet the people of regions
    // that are its owner's. Each empire's people have a race number of
    // their own in a save ([`peoples`]), which says whose people live on
    // a planet that changed hands.
    let peoples = peoples(players, &out, races);
    let people_in = |species: u8, race: u8| {
        let found = peoples.iter().find(|(k, _)| *k == [species, race]);
        found.map(|&(_, p)| p)
    };
    for (star, s) in g.stars.iter().enumerate() {
        let Some(Some(system)) = galaxy.systems.get_mut(star) else {
            continue;
        };
        for (planet, gp) in system.planets.iter_mut().zip(&s.planets) {
            planet.name.clone_from(&gp.name);
            // The migration target marks (`+0x160`) are a bit for each of
            // the save's empire slots; the port's are by its own ids.
            planet.migration_targets = (0..32u8)
                .filter(|slot| gp.field_160 & (1 << slot) != 0)
                .filter_map(|slot| out.of_slot(slot))
                .filter(|id| id.0 < 32)
                .fold(0, |mask, id| mask | 1 << id.0);
            // The colony's classes (`+0x10`, `+0x14`), the turn its owner
            // took it (`+0x78`) and how (`+0x7a`, `+0x7b`).
            if let Some(c) = &gp.colony {
                planet.standing = crate::classes::Standing {
                    struck: planet.standing.struck,
                    worth: planet.standing.worth,
                    classes: c.field_10.map(|v| u8::try_from(v).unwrap_or(0)),
                    since: c.field_78,
                    acquired: c.field_7a[0] != 0,
                    conquered: c.field_7a[1] != 0,
                    // The planet's own unrest state (`+0x14c`), still
                    // Subjugated though its regions no longer are.
                    just_fallen: gp.field_148[1] == crate::government::SUBJUGATED,
                };
            }
            for (region, gr) in planet.body.regions.iter_mut().zip(&gp.regions) {
                let people = crate::system::People {
                    species: gr.field_18[0],
                    race: gr.field_18[1],
                };
                if gr.field_10 > 0 && crate::specials::native(people) {
                    region.population = fixed(gr.field_10);
                    region.people = Some(people);
                    // Natives who moved in from an empire's planet are in a
                    // region of that empire's.
                    region.holder = out
                        .of_slot(gr.field_08)
                        .filter(|&h| Some(h) != planet.owner);
                } else if planet.owner.is_some() && out.of_slot(gr.field_08) == planet.owner {
                    let own = planet
                        .owner
                        .and_then(|o| out.empires.get(o.0 as usize).map(|e| (o, e.race)))
                        .and_then(|(o, race)| races.race_for(o, race))
                        .map(|i| crate::migration::people_of(&i));
                    region.population = fixed(gr.field_10);
                    region.people =
                        people_in(people.species, people.race).filter(|&p| Some(p) != own);
                } else if gr.field_10 > 0 {
                    // Settled or left behind on a planet nobody owns, in
                    // a region that is an empire's; or taken by an invader.
                    region.people = people_in(people.species, people.race);
                    if region.people.is_some() {
                        region.population = fixed(gr.field_10);
                        region.holder = out.of_slot(gr.field_08);
                    }
                } else if planet.owner.is_some() {
                    // An empty one an invader took.
                    let holder = out.of_slot(gr.field_08);
                    region.holder = holder.filter(|&h| Some(h) != planet.owner);
                }
            }
            if planet.owner.is_none() {
                // A planet left behind keeps its last ledger, and its
                // people eat by it (plan 9.6).
                if let Some(c) = &gp.colony {
                    last_ledger(planet, c);
                }
                continue;
            }
            if let Some(c) = &gp.colony {
                colony(planet, gp, c);
                // Each region keeps the planet's idle share at `+0x48`.
                planet.economy.idle = gp
                    .regions
                    .first()
                    .map_or(Fixed::ZERO, |r| fixed(r.field_38[2]));
            }
        }
    }
    // The regions an empire's systems still list though it lost them
    // ([`crate::system::OldClaim`]): each entry is star, orbit, moon and
    // region, a byte each from the top. One entry for a region the empire
    // holds on a planet nobody owns is that region's own.
    for (p, id) in players
        .iter()
        .filter_map(|p| Some((p, out.of_slot(p.slot)?)))
    {
        for (_, sector) in &p.empire.sectors {
            for (_, _, system) in &sector.systems {
                let mut seen = Vec::new();
                for (_, entry) in &system.references.items {
                    let [star, orbit, moon, region] = entry.to_be_bytes();
                    let Some(Some(s)) = galaxy.systems.get_mut(usize::from(star)) else {
                        continue;
                    };
                    let planet = s.planets.iter().find(|p| p.orbit == orbit);
                    let Some(planet) = planet.filter(|_| moon == 0) else {
                        continue;
                    };
                    let Some(r) = planet.body.regions.get(usize::from(region)) else {
                        continue;
                    };
                    let held = planet.owner.is_none() && r.holder == Some(id);
                    if held && !seen.contains(entry) {
                        seen.push(*entry);
                        continue;
                    }
                    s.old_claims.push(crate::system::OldClaim {
                        empire: id,
                        orbit,
                        region,
                    });
                }
            }
        }
    }
    // A ship queue names its design by the save's index, which keeps the
    // places of deleted designs; the port's designs are packed in the
    // save's order ([`fleets`]). An item whose design is gone is dropped.
    for (p, id) in players
        .iter()
        .filter_map(|p| Some((p, out.of_slot(p.slot)?)))
    {
        let index: std::collections::BTreeMap<i32, u16> = p
            .empire
            .designs
            .items
            .iter()
            .enumerate()
            .filter_map(|(at, (i, _))| Some((*i, u16::try_from(at).ok()?)))
            .collect();
        for planet in galaxy
            .systems
            .iter_mut()
            .flatten()
            .flat_map(|s| s.planets.iter_mut())
            .filter(|x| x.owner == Some(id))
        {
            planet.ship_queue.retain_mut(|item| {
                if item.troop || item.building.is_some() {
                    return true;
                }
                match index.get(&i32::from(item.design)) {
                    Some(&at) => {
                        item.design = at;
                        true
                    }
                    None => false,
                }
            });
        }
    }
    out
}

/// A colony's own figures (`0x60a0c0`): its tax rate (`+0x80`), money
/// (`+0x88`), spending shares (`+0x90`), research points bought
/// (`+0x1d0`), buildings (`+0xb8`) and its three queues (`+0x18`
/// military, `+0x34` planetary, `+0x50` improvements).
///
/// A queue entry (`0x5d01b0`, read 8 bytes into the entry) is an id, the
/// cost (`+0x10`), least turns (`+0x14`), turns so far (`+0x18`), and the
/// count (high half) and points put in (low half) at `+0x1c`. The id is
/// one of:
///
/// * type 1 in the high half: a ship design, its index in the low half;
/// * type 2: an economy area, its kind's code in the low half;
/// * otherwise a technology's tag: a ground unit type's (`Infantry`, see
///   [`crate::ground::UNIT_TECH`]) or a building's, whose placement code
///   (`crate::planet_buildings::place_code`) is the entry's sixth number.
fn colony(planet: &mut Planet, p: &gam::Planet, c: &gam::Colony) {
    planet.tax_rate = fixed(c.field_80);
    planet.budget.balance = i64::from(c.field_88[0] as i32);
    for (share, &v) in planet.budget.shares.iter_mut().zip(&c.field_90) {
        *share = v;
    }
    planet.budget.research_points = i64::from(c.field_1b0[8]);
    // What it pays to keep up what stands on it (`+0x9e` on).
    for (u, &v) in planet.budget.upkeep.iter_mut().zip(&c.field_90[7..]) {
        *u = i64::from(v as i16);
    }
    // The pollution it could not pay to clean up, by region and in all.
    planet.budget.pollution.mess = i64::from(c.field_c4[0] as i32);
    planet.budget.pollution.unpaid = i64::from(c.field_c4[1] as i32);
    planet.buildings = c.units.iter().map(|u| tag(u.tag)).collect();
    planet.condemned = condemned(p, c);
    planet.moves = crate::system::PeopleMoves {
        growth: fixed(c.field_1d8[0]),
        arrived: fixed(c.field_1d8[1]),
        left: fixed(c.field_1d8[2]),
    };
    planet.labourers = labourers(&c.population);
    last_ledger(planet, c);
    // What the last turn's staffing (planet slot 31) left; the idle share
    // is kept in each region (`+0x48`) and read by [`empires`].
    planet.economy.employed = fixed(p.field_170);
    planet.economy.factor = fixed(c.field_1d8[4]);
    let mut areas = p.regions.iter().flat_map(|r| r.activities.iter().flatten());
    planet.economy.staffing = areas.next().map_or(Fixed::ZERO, |a| fixed(a.field_28));
    let queue = |m: &gam::Market| -> Vec<crate::shipyard::BuildItem> {
        m.entries
            .iter()
            .filter_map(|e| {
                let n = e.numbers;
                let mut item = crate::shipyard::BuildItem {
                    design: (e.tag & 0xffff) as u16,
                    count: ((n[3] >> 16) as u8).clamp(1, 10),
                    cost: i64::from(n[0]),
                    min_turns: i64::from(n[1]),
                    turns: i64::from(n[2]),
                    progress: i64::from(n[3] & 0xffff),
                    building: None,
                    troop: false,
                    governor: n[4] != 0,
                    region: None,
                    scrap: false,
                };
                match e.tag >> 32 {
                    // A ship batch's count is the high half of its
                    // placement (`+0x24`), where the repeat reads it.
                    1 => item.count = ((n[5] >> 16) as u8).clamp(1, 10),
                    2 => {
                        AreaKind::from_code(i64::from(item.design))?;
                        // Its placement code (`+0x24`): `0x020000RR`
                        // names the region it was queued for.
                        if n[5] >> 24 == 2 {
                            item.region = Some(n[5] as u8);
                        }
                    }
                    _ => {
                        let t = tag(e.tag);
                        if let Some(kind) = crate::ground::UNIT_TECH
                            .iter()
                            .position(|u| u.is_some_and(|u| Tag::new(u) == t))
                        {
                            item.design = u16::try_from(kind).ok()?;
                            item.troop = true;
                        } else {
                            item.design = 0;
                            item.building = Some((t, n[5]));
                        }
                    }
                }
                Some(item)
            })
            .collect()
    };
    planet.ship_queue = queue(&c.markets[0]);
    planet.planet_queue = queue(&c.markets[1]);
    planet.improvement_queue = queue(&c.markets[2]);
    // Its area places (`+0x70`, `0x60a020`): kind, asked-for flag, state,
    // region and a byte not placed.
    planet.zones = c
        .field_70
        .iter()
        .map(|&(kind, asked, state, region, _)| crate::zoning::Zone {
            kind,
            asked: asked != 0,
            state: state as u8,
            region,
        })
        .collect();
    // Its gift to the empire: whether it sends it (`+0xac`) and how much
    // (`+0xb0`).
    planet.budget.gift_on = c.field_ac != 0;
    planet.budget.gift = i64::from(c.field_b0 as i32);
}

/// Last turn's ledger (colony `+0x08` on, the planet's `+0x00` on):
/// seven figures, eight words the port keeps elsewhere, industry
/// (`+0x60`), the AU value (`+0x68`) and fourteen more figures.
fn last_ledger(planet: &mut Planet, c: &gam::Colony) {
    let f = &c.figures;
    let values: Vec<Fixed> = f
        .field_08
        .iter()
        .chain(std::iter::once(&f.field_60))
        .chain(&f.field_70)
        .map(|&v| fixed(v))
        .collect();
    planet.economy.set_fixed(&values);
    planet.economy.au = i64::from(f.field_68 as i32);
}

/// Every empire's designs, ships and task forces.
///
/// Each design is read as a `.shp` file is ([`moo3_data::ShipDesign`])
/// and joins its empire's designs in the save's order. A ship in the
/// save is a slot: its owner's slot, its design's index and four bytes
/// not yet placed. They are held in four places:
///
/// * a system's ships (system ships), at the system's star;
/// * a planet's orbitals, in the galaxy section;
/// * the empire's free star ships (empire `+0x2a0`), waiting for a task
///   force: the save does not say where, so they are put at the capital;
/// * task forces (`tFlotilla`, `0x5fd730`, in each sector), whose job
///   (`0x5fd5d0`) holds the three rings, the name, the mission
///   (`+0x60`) and size (`+0x64`);
/// * the Antaran expeditions it has out, with the same job each. They
///   are returned beside the fleets.
///
/// A task force's place is its position: at a star, or on a lane with
/// the star it left (`+0x08` of the position), how far it has gone and
/// the lane's cost. `+0x2a` is the star it is heading for (65535 for
/// none) and `+0x14` the rest of its route. `+0x20` is the order kind:
/// 1 settles the planet at `+0x24` (star, orbit, moon flag); kinds 2 to
/// 5 are the AI's duties with the star at `+0x24` and the empire it
/// attacks at `+0x27` (no sample has one). Deep-space positions (none
/// in the samples) are taken as at the star of their `+0x18`.
///
/// `+0x1c` has a bit for each empire that sees it ([`Fleets::seen`]).
///
/// The Guardian's ships are read by [`guardian`]. A design that does not read is an error.
pub fn fleets(
    players: &[Player],
    galaxy: &gam::Galaxy,
    empires: &mut Empires,
    weapons: &[WeaponRow],
    races: &crate::RaceRules,
) -> moo3_data::Result<(Fleets, Vec<Expedition>)> {
    let peoples = peoples(players, empires, races);
    let mut fleets = Fleets::default();
    let mut expeditions = Vec::new();
    for p in players {
        let Some(id) = empires.of_slot(p.slot) else {
            continue;
        };
        let Some(empire) = empires.empires.get_mut(id.0 as usize) else {
            continue;
        };
        // Designs, by the save's index.
        let mut index = std::collections::BTreeMap::new();
        for (i, d) in &p.empire.designs.items {
            let shp = d.ship_design()?;
            if let Ok(at) = u16::try_from(empire.designs.len()) {
                index.insert(*i, at);
                let mut design = Design::from_data(&shp, weapons);
                // Marked obsolete (design `+0xba`, the last of the flags
                // after its totals, order 81).
                design.obsolete = shp.tail_flags[2] != 0;
                empire.designs.push(design);
            }
        }
        let home = empire.home.unwrap_or(StarId(0));
        let own = p.empire.field_80;
        // The people aboard, by the race (`+0xa`) and species (`+0xb`).
        let crew = |slot: &Slot| {
            let [_, _, race, species] = slot.field_08;
            let people = crate::system::People { species, race };
            if own == [species, race] {
                None
            } else if crate::specials::native(people) {
                Some(people)
            } else {
                let found = peoples.iter().find(|(k, _)| *k == [species, race]);
                found.map(|&(_, p)| p)
            }
        };
        let add = |fleets: &mut Fleets, slot: &Slot, star: StarId, tf: Option<TaskForceId>| {
            let design = index.get(&i32::from(slot.field_06))?;
            let ship = ShipId(fleets.ships.len() as u32);
            fleets.ships.push(Ship {
                id: ship,
                owner: id,
                design: *design,
                star,
                task_force: tf,
                gone: false,
                // The turns it still waits in the reserve (`+8`).
                regroup: slot.field_08[0],
                settle: None,
                people: crew(slot),
                orbit: None,
            });
            Some(ship)
        };
        for (_, sector) in &p.empire.sectors {
            for (_, star, system) in &sector.systems {
                for (_, slot) in &system.places.items {
                    add(&mut fleets, slot, StarId(u32::from(*star)), None);
                }
            }
        }
        for (star, s) in galaxy.stars.iter().enumerate() {
            for planet in &s.planets {
                for (_, slot) in &planet.used_slots {
                    if slot.field_04 != p.slot {
                        continue;
                    }
                    if let Some(id) = add(&mut fleets, slot, StarId(star as u32), None) {
                        fleets.ships[id.0 as usize].orbit = Some(planet.body.field_0c[1]);
                    }
                }
            }
        }
        for (_, slot) in &p.empire.places.items {
            add(&mut fleets, slot, home, None);
        }
        // The military's list of the empire's own task forces made since
        // its last orders (military `+0x50`, the empire's own slot): each
        // a reference with the slot's tag (`slot * 4 + 2`) in its top
        // byte and the task force's index in its sector in the low two.
        let own_tag = u32::from(p.slot) * 4 + 2;
        let fresh: Vec<u32> = p
            .empire
            .unit
            .ai
            .as_ref()
            .and_then(|a| a.military.as_ref())
            .and_then(|m| m.by_empire.get(usize::from(p.slot)))
            .into_iter()
            .flatten()
            .filter(|&&r| r >> 24 == own_tag)
            .map(|&r| r & 0xffff)
            .collect();
        for (_, sector) in &p.empire.sectors {
            for (key, f) in &sector.ships.items {
                let tf = TaskForceId(fleets.task_forces.len() as u32);
                let mut t = task_force(f, tf, id, empires_slots(&empires.slots));
                t.fresh = u32::try_from(*key).is_ok_and(|k| fresh.contains(&k));
                let mut rings: [Vec<ShipId>; 3] = Default::default();
                for (ring, places) in rings.iter_mut().zip(&f.group.places) {
                    for (_, slot) in &places.items {
                        ring.extend(add(&mut fleets, slot, t.star, Some(tf)));
                    }
                }
                let [core, escorts, pickets] = rings;
                t.rings = Rings {
                    core,
                    escorts,
                    pickets,
                };
                empire.settling.retain(|&p| Some(p) != t.colonize);
                fleets.task_forces.push(t);
                // Who sees it (`+0x1c`), a bit for each slot.
                let slots = (0..32u8).filter(|s| f.field_c[0] & (1 << s) != 0);
                let seen = slots.filter_map(empires_slots(&empires.slots));
                fleets.seen.push(seen.map(crate::sight::bit).sum());
            }
        }
        // How long its list is, the empty places too. The original names
        // new ones by the first sector's.
        if let Some((_, sector)) = p.empire.sectors.first() {
            fleets.places.insert(id, sector.ships.capacity);
        }
        fleets.make_places(id);
        // The Antaran expeditions it has out (`+0x274`).
        for (_, g) in &p.empire.groups.items {
            let tf = TaskForceId(fleets.task_forces.len() as u32);
            let star = StarId(g.star);
            let mut rings: [Vec<ShipId>; 3] = Default::default();
            for (ring, places) in rings.iter_mut().zip(&g.group.places) {
                for (_, slot) in &places.items {
                    ring.extend(add(&mut fleets, slot, star, Some(tf)));
                }
            }
            let [core, escorts, pickets] = rings;
            fleets.task_forces.push(TaskForce {
                id: tf,
                owner: id,
                name: g.group.name.clone(),
                mission: u8::try_from(g.group.field_a[0]).unwrap_or(0),
                size: u8::try_from(g.group.field_a[1]).unwrap_or(0),
                stealth: g.group.field_b,
                star,
                rings: Rings {
                    core,
                    escorts,
                    pickets,
                },
                travel: None,
                route: Vec::new(),
                colonize: None,
                disbanded: false,
                disbanding: false,
                scrapping: false,
                troops: Vec::new(),
                expedition: true,
                duty: None,
                last_star: None,
                blocked: false,
                fresh: false,
                strike_orbit: None,
                landings: 0,
                formed_with: None,
            });
            fleets.seen.push(crate::sight::bit(id));
            expeditions.push(Expedition {
                task_force: tf,
                empire: id,
                phase: u8::try_from(g.phase).unwrap_or(0),
                finds: u8::try_from(g.finds).unwrap_or(0),
                brought: g.brought != 0,
                countdown: i64::from(g.countdown as i32),
            });
        }
    }
    Ok((fleets, expeditions))
}

/// The Antaran artifacts (`ANTARXSV`): which are taken, and who has each.
pub fn antarans(
    saved: &small::Antarans,
    expeditions: Vec<Expedition>,
    of_slot: &dyn Fn(u8) -> Option<EmpireId>,
) -> crate::antarans::Antarans {
    let mut out = crate::antarans::Antarans {
        expeditions,
        ..Default::default()
    };
    let places = out.claimed.iter_mut().zip(&mut out.holders);
    for ((claimed, holders), a) in places.zip(&saved.artifacts) {
        *claimed = a.taken != 0;
        *holders = a
            .holders
            .iter()
            .filter_map(|&slot| match slot {
                0xff => Some(crate::guardian::NOBODY),
                _ => of_slot(slot),
            })
            .collect();
    }
    out
}

/// The Guardian's planets and ships (the player in slot 32, which is no
/// empire in the port): each planet its systems hold is
/// [`GUARDIAN`](crate::guardian::GUARDIAN)'s, and each of its ships there
/// is one of its one design, the first.
pub fn guardian(players: &[Player], g: &gam::Galaxy, galaxy: &mut Galaxy, fleets: &mut Fleets) {
    use crate::guardian::GUARDIAN;
    let Some(p) = players.iter().find(|p| u32::from(p.slot) == GUARDIAN.0) else {
        return;
    };
    let mut add = |star: StarId| {
        let id = ShipId(fleets.ships.len() as u32);
        fleets.ships.push(Ship {
            id,
            owner: GUARDIAN,
            design: 0,
            star,
            task_force: None,
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        });
    };
    for (_, star, system) in p.empire.sectors.iter().flat_map(|(_, s)| &s.systems) {
        for _ in &system.places.items {
            add(StarId(u32::from(*star)));
        }
        let Some(Some(s)) = galaxy.systems.get_mut(usize::from(*star)) else {
            continue;
        };
        for (orbit, _) in &system.planets {
            if let Some(planet) = s.planets.iter_mut().find(|x| x.orbit == *orbit) {
                planet.owner = Some(GUARDIAN);
            }
        }
    }
    for (star, s) in g.stars.iter().enumerate() {
        for (_, slot) in s.planets.iter().flat_map(|p| &p.used_slots) {
            if slot.field_04 == p.slot {
                add(StarId(star as u32));
            }
        }
    }
}

/// A list of the planets the empire wants settled, each once: the first
/// entry is the one every order finds.
fn targets(marks: &[moo3_data::gam::players::Mark]) -> Vec<Target> {
    let mut out: Vec<Target> = Vec::new();
    for m in marks {
        let at = (StarId(u32::from(m.planet[0])), m.planet[1]);
        if out.iter().all(|t| t.at() != at) {
            out.push(Target {
                star: at.0,
                orbit: at.1,
                sent: m.sent,
            });
        }
    }
    out
}

/// Whether `v` holds the first eight letters of `name`. Names of picks are
/// filled up with zeros after them, not with spaces before them as a [`Tag`].
fn is_word(v: u64, name: &str) -> bool {
    let b = v.to_le_bytes();
    let used = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    let name = name.as_bytes();
    !name.is_empty() && b[..used] == name[..name.len().min(b.len())]
}

/// The picks a race record was made with, as
/// [`RaceRules::customised`] takes them. `0x6cb5c0` notes each one in two
/// lists as it adds its modifiers: the pick (`+0x68`), by its label for a race
/// a person chose and by its table for a computer's, and the option taken
/// (`+0x74`). `None` when one of them is not in these rules, or a pick with one
/// option has none.
fn saved_picks(
    picks: &moo3_data::rules::race::RacePicks,
    record: &small::Species,
) -> Option<Vec<u32>> {
    if record.field_6c.is_empty() || record.field_6c.len() != record.field_78.len() {
        return None;
    }
    let mut out: Vec<Option<u32>> = picks
        .tables
        .iter()
        .map(|t| t.checkbox.then_some(0))
        .collect();
    for (&pick, &option) in record.field_6c.iter().zip(&record.field_78) {
        // Two tables can share the first eight letters of their name
        // (`RacePlanetMineral` and `RacePlanetBiodiversity`).
        let (table, taken) = picks.tables.iter().enumerate().find_map(|(i, t)| {
            let named = is_word(pick, &t.label) || is_word(pick, &t.table);
            let taken = t.options.iter().position(|o| is_word(option, &o.name))?;
            named.then_some((i, taken as u32))
        })?;
        out[table] = Some(match out[table] {
            Some(bits) if picks.tables[table].checkbox => bits | 1 << taken,
            _ => taken,
        });
    }
    out.into_iter().collect()
}

/// Each empire's own people as a save numbers them (empire `+0x80`,
/// species and race) and as the port does.
fn peoples(
    players: &[Player],
    empires: &Empires,
    races: &crate::RaceRules,
) -> Vec<([u8; 2], crate::system::People)> {
    let own = |p: &Player| {
        let id = empires.of_slot(p.slot)?;
        let race = empires.empires.get(id.0 as usize)?.race;
        let info = races.race_for(id, race)?;
        Some((p.empire.field_80, crate::migration::people_of(&info)))
    };
    players.iter().filter_map(own).collect()
}

fn empires_slots(slots: &[u8]) -> impl Fn(u8) -> Option<EmpireId> + '_ {
    move |slot| {
        let i = slots.iter().position(|&s| s == slot)?;
        Some(EmpireId(i as u32))
    }
}

/// A task force from a `tFlotilla`, with no ships yet.
fn task_force(
    f: &Flotilla,
    id: TaskForceId,
    owner: EmpireId,
    of_slot: impl Fn(u8) -> Option<EmpireId>,
) -> TaskForce {
    let star16 = |s: u16| StarId(u32::from(s));
    // `+0x2a` is the star it last left. Between stars its position holds
    // the star it is heading for, so the star it left is this one (or,
    // should it be missing, the lane's other end).
    let last = (f.field_e[1] != u16::MAX).then(|| star16(f.field_e[1]));
    let route: Vec<StarId> = f.field_b.iter().map(|&s| StarId(u32::from(s))).collect();
    let (star, travel) = match &f.position {
        Position::System { star } => (star16(*star), None),
        Position::Lane {
            ends,
            field_08,
            field_0c,
            ..
        } => {
            let other = if ends.0 == *field_08 { ends.1 } else { ends.0 };
            (
                last.unwrap_or_else(|| star16(other)),
                Some((star16(*field_08), field_0c)),
            )
        }
        // No sample holds one of these: read the same way as a lane.
        Position::Deep { at, field_18, .. } | Position::Undiscovered { at, field_18, .. } => {
            let to = star16(*field_18);
            (last.unwrap_or(to), Some((to, at)))
        }
    };
    let leg = travel.map(|(to, at)| crate::travel::Leg {
        to,
        progress: fixed(at[0]),
        total: fixed(at[1]),
    });
    let g = &f.group;
    let [target, orbit, _moon, against] = f.field_d;
    let kind = f.field_c[1];
    let target = StarId(u32::from(target));
    TaskForce {
        id,
        owner,
        name: g.name.clone(),
        mission: u8::try_from(g.field_a[0]).unwrap_or(0),
        size: u8::try_from(g.field_a[1]).unwrap_or(0),
        stealth: g.field_b,
        star,
        rings: Rings::default(),
        travel: leg,
        route,
        colonize: (kind == 1).then_some((target, orbit)),
        disbanded: g.field_d[1] != 0,
        disbanding: f.field_a[0] != 0,
        scrapping: f.field_a[1] != 0,
        troops: Vec::new(),
        expedition: false,
        duty: (kind == 0 || (2..=5).contains(&kind)).then(|| crate::fleet::Duty {
            kind: kind as u8,
            target,
            against: of_slot(against),
        }),
        last_star: last,
        blocked: f.field_f != 0,
        fresh: false,
        // A New Orions strike force keeps the planet it was sent at.
        strike_orbit: (kind == 5 && owner == crate::empire::NEW_ORIONS).then_some(orbit),
        landings: 0,
        formed_with: None,
    }
}

/// Whether a tag in a save names the rule with id `id`: tags keep the
/// first eight characters (`PolyBldMt` is saved as `PolyBldM`),
/// right-aligned.
pub fn names(saved: &str, id: &str) -> bool {
    let short: String = id.chars().take(8).collect();
    saved.trim_start() == short
}

/// The research of the empire in `slot` (`TECHNOSV`), by the port's
/// rules:
///
/// * each school's lock, slider and points a turn (`+0x08`, `+0x09`,
///   `+0x0c`) and each field's level, highest level, points needed and
///   so far, slider and points a turn (`+0x10` to `+0x20`), with its
///   lock at `+0x08`, matched by id (a field the save lacks, as it does the
///   Antaran one, which no empire has, keeps its start);
/// * each technology's place in the tree (the slot's bit of application
///   `+0x1e8`) and first field level (the slot's own requirement list),
///   matched by its tag ([`names`]);
/// * each project (`tApplicationResearchProgress`, `0x617f90`): its
///   state (`+0x58`), cost, share, full rate, funding, rate, points,
///   overrun points, overruns and overrun roll (`+0x08` to `+0x28`),
///   turns (`+0x3c`) and discovery flag (`+0x40`).
///
/// What the known technologies give is worked out again in the save's
/// project order. The list of ship part kinds learned since the AI last
/// redesigned is the military AI's ([`refits`]).
pub fn research(
    tech: &moo3_data::gam::technology::Technology,
    slot: u8,
    rules: &crate::research::ResearchRules,
) -> crate::research::Research {
    use crate::projects::{App, Project};
    let mut r = crate::research::Research::new(rules);
    let Some(own) = tech.research.get(usize::from(slot)) else {
        return r;
    };
    for (school, rule) in r.schools.iter_mut().zip(&rules.schools) {
        if let Some(a) = own.areas.iter().find(|a| names(&a.tag, &rule.id)) {
            school.locked = a.field_08 != 0;
            school.slider = a.field_09;
            school.allocation = i64::from(a.field_0c);
        }
    }
    for (field, rule) in r.fields.iter_mut().zip(&rules.fields) {
        if let Some(f) = own.fields.iter().find(|f| names(&f.tag, &rule.id)) {
            field.locked = f.field_08 != 0;
            field.level = f.level;
            field.highest = f.field_11;
            field.cost = i64::from(f.points);
            field.points = i64::from(f.field_18);
            field.slider = f.field_1c;
            field.allocation = i64::from(f.field_20);
        }
    }
    let bit = 1u32.checked_shl(u32::from(slot)).unwrap_or(0);
    r.apps = rules
        .applications
        .iter()
        .map(|rule| {
            let saved = tech
                .applications
                .iter()
                .find(|a| names(&a.tags[0], &rule.id));
            App {
                in_tree: saved.map_or(rule.keep, |a| a.field_1e8 & bit != 0),
                first_level: saved
                    .and_then(|a| a.by_empire.get(usize::from(slot)))
                    .and_then(|l| l.first())
                    .map_or(rule.requires.first().map_or(0, |q| q.level), |q| q.1),
                project: None,
            }
        })
        .collect();
    for p in own.progress.iter().filter(|p| p.field_04 == slot) {
        let Some(i) = rules
            .applications
            .iter()
            .position(|a| names(&p.application, &a.id))
        else {
            continue;
        };
        let n = p.numbers.map(i64::from);
        let project = Project {
            state: u8::try_from(p.field_58).unwrap_or(0),
            cost: n[0],
            percent: n[1],
            full_rate: n[2],
            funding: u8::try_from(n[3]).unwrap_or(0),
            rate: n[4],
            points: n[5],
            overrun_total: n[6],
            overruns: p.numbers[7],
            overrun_roll: n[8],
            turns: p.field_3c,
            discovered: p.field_40 != 0,
            late: false,
            slack: p.field_48 >> 16,
        };
        if let Some(app) = r.apps.get_mut(i) {
            app.project = Some(project);
        }
        if project.state == crate::projects::state::COMPLETE {
            crate::projects::learn(rules, &mut r, i);
        }
    }
    r.refits.clear();
    r
}

/// Keep only the technologies' effects that are on the empire's saved list
/// (`+0x50`), which has none of what an empire that broke away brought.
pub fn keep_saved(effects: &mut crate::modifiers::Modifiers, saved: &[small::Modifier]) {
    let mut left: Vec<_> = saved
        .iter()
        .filter_map(|m| {
            crate::specials::entry(&crate::specials::Effect {
                tag: tag(m.tag),
                op: m.op,
                value: fixed(m.value),
            })
        })
        .collect();
    effects.0.retain(|e| {
        let at = left.iter().position(|x| x == e);
        at.map(|i| left.swap_remove(i)).is_some()
    });
}

/// The saved record of an empire's best ground equipment.
pub fn equipment(rows: [u32; 4]) -> crate::ground::Gear {
    let [armor_level, armor_material, shield, weapon] = rows.map(|r| r as usize);
    crate::ground::Gear {
        armor_level,
        armor_material,
        shield,
        weapon,
    }
}

/// The New Orions' star: the first system of the empire in slot 0.
pub fn new_orions_star(players: &[moo3_data::gam::players::Player]) -> Option<StarId> {
    let p = players.iter().find(|p| p.slot == 0)?;
    p.empire
        .sectors
        .iter()
        .flat_map(|(_, s)| &s.systems)
        .map(|&(_, star, _)| StarId(u32::from(star)))
        .next()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a saved message gives, asks for and counters with is read, by the
    /// numbers in the original's saves; money and an unknown technology are
    /// left out, and all of it by the rules until network protocol 129.
    #[test]
    fn a_saved_messages_items_are_read() {
        use crate::exchange::{Goods, Item};
        let app = |id: &str| crate::projects::AppRule {
            id: id.into(),
            ..Default::default()
        };
        let apps = [app("Beam10"), app("CloneCplx")];
        let of_slot = |s: u8| match s {
            0 | 1 => Some(EmpireId(u32::from(s))),
            24 => Some(EmpireId(2)),
            _ => None,
        };
        let saved = |kind, base, value, field_14| {
            Some(small::ExchangeItem {
                kind,
                base,
                value,
                field_14,
            })
        };
        // A tag as the save has it: eight letters, spaces first, last letter
        // in the highest byte.
        let letters = |t: &[u8; 8]| u64::from_le_bytes(*t);
        let deal = small::Deal {
            give: [
                saved(2, [8501, 4507, 0], 2_818_816, 0),
                saved(3, [36, 20, 45], letters(b"CloneCpl"), 0),
                saved(0, [0; 3], 0, 0),
            ],
            take: [
                saved(3, [79, 21, 20], letters(b"  Beam10"), 0),
                saved(3, [1; 3], letters(b"  Beam11"), 0),
                saved(5, [362, 188, 3], 14, 24),
            ],
            field_64: None,
        };
        let of_kind = |kind, body, counter| small::Message {
            kind,
            base: small::MessageBase {
                field_04: 3,
                field_08: 1,
                field_09: 24,
                field_0c: [0, 8, 7],
                modifiers: Default::default(),
                counter,
            },
            body,
        };
        let deal = small::MessageBody::Deal(Box::new(deal));
        let item = |goods, worth| Item { goods, worth };
        let planet = Goods::Planet {
            star: StarId(43),
            orbit: 3,
        };
        let promise = |kind, against| Goods::Promise { kind, against };
        for kind in [31, 32, 33] {
            let m = of_kind(kind, deal.clone(), None);
            let read = message(&m, Some(&apps), &of_slot).unwrap();
            let given = vec![item(planet, [8501, 4507]), item(Goods::Tech(1), [36, 20])];
            let asked = vec![
                item(Goods::Tech(0), [79, 21]),
                item(promise(14, Some(EmpireId(2))), [362, 188]),
            ];
            assert_eq!(read.items, [given, asked], "kind {kind}");
            assert!(read.counter.is_empty());
            let before = message(&m, None, &of_slot).unwrap();
            assert_eq!(before.items, [vec![], vec![]]);
        }
        let wanted = [
            saved(4, [10, u32::MAX, 5], 15, 0),
            saved(5, [857, 0, 8], 6, 0),
            None,
        ];
        let m = of_kind(21, small::MessageBody::Plain, Some(wanted));
        let read = message(&m, Some(&apps), &of_slot).unwrap();
        let counter = vec![
            item(promise(15, None), [10, -1]),
            item(promise(6, Some(EmpireId(0))), [857, 0]),
        ];
        assert_eq!(read.counter, counter);
        assert!(message(&m, None, &of_slot).unwrap().counter.is_empty());
    }

    #[test]
    fn kept_taxes_and_shares_are_read_from_a_save() {
        // The person's records in the original's turn 5 save after the tax
        // was raised and the military slider moved on turn 1; then one at the
        // empire's own id and one of another type.
        let record = |kind, target, tags: [u64; 3], turns| Trade {
            tags: [tags[0], tags[1], tags[2], 0, 0],
            field_28: 0,
            data: Vec::new(),
            field_30: kind,
            field_34: 1,
            field_38: [target, 0],
            field_40: [8 << 16, 2 << 16],
            field_50: [45, turns],
        };
        let saved = [
            record(4, 0x0700_5007, [250, 0, 0], 6),
            record(6, 0x0700_5007, [1, 149, 27], 8),
            record(4, 0x0400_002c, [105, 0, 0], 7),
            record(61, 0x0700_3019, [1, 0, 0], 4),
        ];
        let kept = |category, value, turns| KeptOrder {
            star: StarId(7),
            orbit: 5,
            category,
            value,
            weight: Fixed::from_int(8),
            turns,
        };
        assert_eq!(
            kept_orders(&saved),
            [kept(None, 250, 6), kept(Some(1), 149, 8)]
        );
    }

    #[test]
    fn saved_targets_keep_their_order_and_share() {
        let mark = |star, orbit, sent| moo3_data::gam::players::Mark {
            planet: [star, orbit, 0xff],
            sent,
        };
        let target = |star, orbit, sent| Target {
            star: StarId(star),
            orbit,
            sent,
        };
        // The original may keep a planet twice.
        let saved = [mark(200, 3, 55), mark(7, 0, 0), mark(200, 3, 100)];
        assert_eq!(targets(&saved), [target(200, 3, 55), target(7, 0, 0)]);
        assert_eq!(targets(&[]), []);
    }

    #[test]
    fn saved_indexes_do_not_count_expeditions() {
        let force = |id: u32, owner: u32, expedition| TaskForce {
            id: TaskForceId(id),
            owner: EmpireId(owner),
            name: String::new(),
            mission: 0,
            size: 0,
            stealth: 0,
            star: StarId(0),
            rings: Rings::default(),
            travel: None,
            route: Vec::new(),
            colonize: None,
            disbanded: false,
            disbanding: false,
            scrapping: false,
            troops: Vec::new(),
            expedition,
            duty: None,
            last_star: None,
            blocked: false,
            fresh: false,
            strike_orbit: None,
            landings: 0,
            formed_with: None,
        };
        // Each empire's own, then the expeditions it has out.
        let fleets = Fleets {
            task_forces: vec![
                force(0, 1, false),
                force(1, 1, true),
                force(2, 2, false),
                force(3, 2, false),
                force(4, 2, true),
                force(5, 3, false),
            ]
            .into(),
            ..Default::default()
        };
        assert_eq!(in_sectors(&fleets, EmpireId(1)), [0]);
        assert_eq!(in_sectors(&fleets, EmpireId(2)), [2, 3]);
        assert_eq!(in_sectors(&fleets, EmpireId(3)), [5]);
    }

    #[test]
    fn a_tag_reads_first_letter_first() {
        assert_eq!(tag(u64::from_be_bytes(*b"taeSepmI")), Tag::new("ImpeSeat"));
    }

    #[test]
    fn the_saves_reference_names_the_tax_collector() {
        let planets = [(1, ()), (4, ()), (5, ())];
        assert_eq!(tax_collector(0x0007_0400, 7, &planets), Some(4));
        // Another star's, a moon's or a lost planet's: the first.
        assert_eq!(tax_collector(0x0008_0400, 7, &planets), Some(1));
        assert_eq!(tax_collector(0x0007_0401, 7, &planets), Some(1));
        assert_eq!(tax_collector(0x0007_0200, 7, &planets), Some(1));
        assert_eq!(tax_collector::<()>(0x0007_0400, 7, &[]), None);
    }

    #[test]
    fn saved_events_carry_on() {
        use crate::events::{Effect, SPECIAL};
        use crate::modifiers::{Combine, Entry};
        let row = |name: &str| moo3_data::rules::events::EventRow {
            name: name.into(),
            sitrep: "Told".into(),
            good: true,
            deck: 0,
            dice: 1,
            sides: 1,
            balls: 1,
            class: String::new(),
            modifiers: String::new(),
        };
        let rows = [row("First"), row("Storm")];
        let modifiers = vec![small::Modifier {
            tag: u64::from_be_bytes(*b"taeSepmI"),
            value: 1 << 15,
            op: b'*',
            field_20: 0,
        }];
        let entry = Entry {
            tag: Tag::new("ImpeSeat"),
            op: Combine::Mul,
            value: Fixed::from_raw(1 << 15),
        };
        let event = |slot, name: &str, tag: &str, body| small::Event {
            field_04: 3,
            field_08: 1,
            field_0c: slot,
            effects: vec![small::Effect {
                tag: tag.into(),
                name: name.into(),
                body,
            }],
            field_1c: 1,
        };
        // The target's high half is left over from memory.
        let on_planet = small::EffectBody::Modifiers {
            target: 0xdead_5007,
            modifiers: modifiers.clone(),
        };
        let on_empire = small::EffectBody::Modifiers {
            target: 0x2c,
            modifiers,
        };
        let saved = [
            event(30, "Storm", "EvPltMod", on_planet),
            event(31, "Storm", "EvEmpMod", on_empire.clone()),
            event(31, "Leader", "EvLdrEnt", small::EffectBody::Entourage(2)),
            event(9, "Storm", "EvEmpMod", on_empire),
        ];
        let of_slot = |s: u8| (s >= 30).then(|| EmpireId(u32::from(s) - 29));
        let got = events(&saved, &of_slot, &rows);
        // The last one's empire is not in the game.
        assert_eq!(got.len(), 3);
        assert_eq!((got[0].row, got[0].turns, got[0].first), (1, 3, true));
        assert_eq!(got[0].empire, EmpireId(1));
        assert_eq!(got[0].sitrep, "Told");
        assert_eq!(
            got[0].effect,
            Effect::Planet {
                at: Some((StarId(7), 5)),
                mods: vec![entry],
            }
        );
        assert_eq!(got[1].effect, Effect::Empire(vec![entry]));
        // An effect not named after its row is a planet special's.
        assert_eq!(got[2].row, SPECIAL);
        assert_eq!(got[2].effect, Effect::Hire);
    }

    /// A race record that notes `picks`, pairs of a pick and its option.
    fn record(picks: &[(&str, &str)]) -> small::Species {
        // As a save holds a name: eight letters, filled up with zeros.
        let word = |t: &str| {
            let mut b = [0; 8];
            let n = t.len().min(8);
            b[..n].copy_from_slice(&t.as_bytes()[..n]);
            u64::from_le_bytes(b)
        };
        small::Species {
            id: 0,
            bytes: [0, 5, 0, 0xff, 0xff, 0, 0xff, 0xff, 0, 0, 0],
            fixed: [0; 3],
            field_28: 0,
            field_30: 0,
            modifiers: Vec::new(),
            field_48: 0,
            name: String::new(),
            field_6c: picks.iter().map(|p| word(p.0)).collect(),
            field_78: picks.iter().map(|p| word(p.1)).collect(),
        }
    }

    #[test]
    fn a_race_records_picks_are_read() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../moo3-data/tests/fixtures/spreadsheets");
        let set = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
        let rules = RaceRules::new(&set.game_rules().unwrap(), 2);
        let read = |picks: &[(&str, &str)]| saved_picks(&rules.picks, &record(picks));
        // By the picks' labels in any order, as for a person's race.
        let own = [("Creativi", "Bold"), ("Governe", "Represen")];
        assert_eq!(read(&own), Some(vec![1, 0, 0]));
        assert_eq!(read(&own), rules.default_picks(0));
        // By the tables' names, as for a computer's; the special attributes
        // are noted one by one.
        let changed = [
            ("RaceGovernmentSeries", "Absoluti"),
            ("RaceCreativity", "Plain"),
            ("RaceSpecialAttributes", "RPLucky"),
            ("RaceSpecialAttributes", "RPKeen"),
        ];
        assert_eq!(read(&changed), Some(vec![0, 1, 0b11]));
        // Nothing noted (the New Orions), a pick left out, one unknown.
        assert_eq!(read(&[]), None);
        assert_eq!(read(&own[..1]), None);
        assert_eq!(read(&[own[0], ("Governe", "Bold")]), None);
    }
}
