//! Colony and outpost ships landing (plan 3.9).
//!
//! A task force ordered to settle a planet (order 73) lands its colony and
//! outpost ships at the end of the turn it is there (`tSector` slot 44,
//! `0x49c6c0`, after the sector's planets have had their turn). See
//! `docs/reverse-engineering/ships-and-task-forces.md`.

use crate::diplomacy::{Diplomacy, DEFENSIVE_ALLIANCE, FULL_ALLIANCE};
use moo3_core::{EmpireId, Fixed, StarId};
use moo3_data::rules::fleet::Colonists as ColonistData;

use crate::fleet::{Design, Fleets};
use crate::homeworld::RaceRules;
use crate::population::climate_class;
use crate::system::{People, Planet, StarSystem};
use crate::targets::Landed;

/// `MilitaryAI.txt` `StartingPopulation` as the original reads it, by
/// climate class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Colonists {
    /// Population per colony pod.
    pub colony: [Fixed; 8],
    /// Population an outpost lands with.
    pub outpost: [Fixed; 8],
}

impl Colonists {
    pub fn from_data(d: &ColonistData) -> Self {
        let fixed = |v: f64| Fixed::parse_decimal(&format!("{v}")).unwrap_or(Fixed::ZERO);
        Self {
            colony: d.colony.map(fixed),
            outpost: d.outpost.map(fixed),
        }
    }
}

/// Smallest population a region keeps (`0x6be030`); less is cleared.
pub(crate) fn min_population() -> Fixed {
    Fixed::parse_decimal("0.0008").unwrap_or(Fixed::ZERO)
}

/// The region a pod settles (`0x6ad900`): of the regions that are free
/// for the empire ([`crate::settling::free`]), the one with the richest
/// ecosystem (region slot 9, `+0x30`, as its scan of the planet shows
/// it), or the first of several. An empire that has not scanned the
/// planet takes the first free region. The original also leaves out a
/// region that is full; no region of an unowned planet can be, as a limit
/// is never below 1 and an empire with that many people owns the planet.
fn pick_region(planet: &Planet, owner: (EmpireId, Option<People>)) -> Option<usize> {
    let seen = crate::fog::scan(planet, owner.0) >= crate::fog::Scan::Surface;
    let mut best: Option<(usize, i8)> = None;
    for (i, r) in planet.body.regions.iter().enumerate() {
        if !crate::settling::free(r, owner.0, owner.1) {
            continue;
        }
        let worth = if seen { r.ecosystem } else { 0 };
        if best.map_or(true, |(_, b)| b < worth) {
            best = Some((i, worth));
        }
    }
    best.map(|(i, _)| i)
}

/// Put `population` of `owner`'s people down in a region of a planet
/// nobody owns (region slots 14 and 13). The region is the empire's now,
/// the planet not yet: it goes to it at the turn's ownership check
/// ([`crate::migration::claimant`]) once a whole unit of its people lives
/// there, so a pod on a poor planet may need a second one, or years of
/// growth. Until then more pods may land.
fn put_down(
    planet: &mut Planet,
    region: usize,
    (owner, own): (EmpireId, Option<People>),
    population: Fixed,
) {
    if let Some(r) = planet.body.regions.get_mut(region) {
        r.people = own;
        r.holder = Some(owner);
        crate::migration::add(r, true, population);
    }
}

/// How one ship's landing went.
enum Landing {
    /// It settled and is gone; whether it was a colony ship.
    Landed { colony: bool },
    /// It has pods but could not land (`bVar3` / `bVar4`); whether for
    /// want of a region, and whether it was a colony ship.
    Failed { no_region: bool, colony: bool },
    /// An outpost ship found an outpost there already, and whose it is, if
    /// anyone's.
    OutpostThere(Option<EmpireId>),
    /// It has no pods.
    NoPods,
}

/// Who a ship of `empire` (and its race choice) puts down on `planet`,
/// and the planet's climate class for them: the people aboard
/// ([`crate::fleet::Ship::people`]), or the empire's own.
fn settlers(
    races: &RaceRules,
    planet: &Planet,
    empire: (EmpireId, u8),
    aboard: Option<People>,
) -> (Option<People>, usize) {
    let own = races.race_for(empire.0, empire.1);
    let race = match aboard {
        Some(p) => races.people(p).or(own),
        None => own,
    };
    let class = race.map_or(7, |r| {
        climate_class(&races.population, &planet.body, r.habitability)
    });
    let who = race.as_ref().map(crate::migration::people_of);
    (who, class.min(7) as usize)
}

/// `0x4627c0` and `0x462bc0` for one ship.
fn land(
    planet: &mut Planet,
    design: &Design,
    owner: (EmpireId, Option<People>),
    class: usize,
    colonists: &Colonists,
) -> Landing {
    let colony = design.colony_pods > 0;
    if colony {
        // A planet that already has an owner cannot take a colony.
        if planet.owner.is_some() {
            return Landing::Failed {
                no_region: false,
                colony,
            };
        }
        let Some(region) = pick_region(planet, owner) else {
            return Landing::Failed {
                no_region: true,
                colony,
            };
        };
        let pop = colonists.colony[class] * Fixed::from_int(design.colony_pods);
        put_down(planet, region, owner, pop);
        Landing::Landed { colony }
    } else if design.outpost_pods > 0 {
        if planet.owner.is_some() {
            return Landing::Failed {
                no_region: false,
                colony,
            };
        }
        if planet.outpost.is_some() {
            return Landing::OutpostThere(planet.outpost_of());
        }
        let Some(region) = pick_region(planet, owner) else {
            return Landing::Failed {
                no_region: true,
                colony,
            };
        };
        // An outpost lands the same amount whatever its pod count.
        planet.outpost = Some(region as u8);
        put_down(planet, region, owner, colonists.outpost[class]);
        Landing::Landed { colony }
    } else {
        Landing::NoPods
    }
}

/// What an outpost ship tells its owner when the planet has an outpost
/// already (`0x462bc0`): whose it is, or that it is nobody's.
fn outpost_there(owner: EmpireId, whose: Option<EmpireId>) -> crate::reports::Report {
    use crate::reports::{kind, Report, Value};
    match whose {
        Some(e) => Report::new(owner, kind::OWNED_OUTPOST_EXISTS).value2(Value::Empire(e)),
        None => Report::new(owner, kind::UNOWNED_OUTPOST_EXISTS),
    }
}

/// Everything the landing step reads about the empires.
pub struct EmpireView<'a> {
    pub race: u8,
    pub designs: &'a [Design],
    /// Its ministry sends its colony ships: a computer empire, or a person
    /// with the Colonization policy on.
    pub settles: bool,
}

/// The empires whose ships are at a star and can keep others from
/// settling there: those of task forces not on a lane, and system ships.
/// With each, whether it is a task force that got away from this turn's
/// battle ([`crate::fleet::TaskForce::blocked`]). One that lost its last ship
/// there is still on the list until the turn ends, but keeps nobody away,
/// unless `past` ([`crate::PastRules::lost_keep_away`]).
fn guards<'a>(
    fleets: &'a Fleets,
    empires: &'a [EmpireView<'_>],
    star: moo3_core::StarId,
    past: &'a crate::PastRules,
) -> impl Iterator<Item = (EmpireId, bool)> + 'a {
    let forces = fleets
        .task_forces
        .iter()
        .filter(move |t| t.active() && t.travel.is_none() && t.star == star)
        .filter(move |t| past.lost_keep_away || !t.rings.is_empty())
        .map(|t| (t.owner, t.blocked && !past.retreated_keep_away));
    forces.chain(system_guards(fleets, empires, star).map(|o| (o, false)))
}

/// The empires with system ships at a star.
fn system_guards<'a>(
    fleets: &'a Fleets,
    empires: &'a [EmpireView<'_>],
    star: moo3_core::StarId,
) -> impl Iterator<Item = EmpireId> + 'a {
    let here = system_ships(fleets, empires).filter(move |s| s.star == star);
    here.map(|s| s.owner)
}

/// Every empire's system ships.
fn system_ships<'a>(
    fleets: &'a Fleets,
    empires: &'a [EmpireView<'_>],
) -> impl Iterator<Item = &'a crate::fleet::Ship> + 'a {
    let system = |s: &crate::fleet::Ship| {
        empires
            .get(s.owner.0 as usize)
            .and_then(|e| e.designs.get(usize::from(s.design)))
            .is_some_and(|d| d.kind == crate::fleet::HullKind::System)
    };
    let ships = fleets.ships.iter();
    ships.filter(move |s| !s.gone && system(s))
}

/// The kind of treaty in force between two empires (`0x5b2f00`).
pub(crate) fn treaty(diplomacy: &Diplomacy, a: EmpireId, b: EmpireId) -> Option<u8> {
    diplomacy
        .relation(a, b)
        .and_then(|r| r.treaty.as_ref())
        .map(|t| t.kind)
}

/// Whether another empire's ships keep `owner`'s colony task forces from
/// landing at a star (`0x49c6c0`). A full ally's ships never do. A
/// defensive ally's do only when it has a planet there and `owner` has
/// none. Anyone else's do, at war or not. A task force that got away from
/// this turn's battle keeps nobody away (`+0x2c`), unless `past`
/// ([`crate::PastRules::retreated_keep_away`]), nor does one lost in it.
fn kept_away(
    fleets: &Fleets,
    systems: &[Option<StarSystem>],
    empires: &[EmpireView<'_>],
    diplomacy: &Diplomacy,
    (star, owner): (moo3_core::StarId, EmpireId),
    past: &crate::PastRules,
) -> bool {
    let holds = |e: EmpireId| {
        systems
            .get(star.0 as usize)
            .and_then(|s| s.as_ref())
            .is_some_and(|s| s.planets.iter().any(|p| p.owner == Some(e)))
    };
    guards(fleets, empires, star, past).any(|(other, away)| {
        other != owner
            && !away
            && match treaty(diplomacy, owner, other) {
                Some(FULL_ALLIANCE) => false,
                Some(DEFENSIVE_ALLIANCE) => holds(other) && !holds(owner),
                _ => true,
            }
    })
}

/// Land every task force that has reached the planet it was sent to
/// settle (`0x49c6c0` and `0x49aef0`), in task-force id order, and
/// return the owners' reports:
///
/// * a planet another empire holds: `ColonyFailedColonyExists` when the
///   task force has a colony ship, else `OutpostFailedColonyExists` when
///   it has an outpost ship, each turn it tries (`0x49aa90`, `0x49ab10`),
///   with the planet and its owner. For the Guardian's planets the
///   original posts `ColonyFailedGuardianPlanet`, which has no
///   `ReportType` row, so it is never shown and the port raises nothing;
/// * each colony ship that lands, `ColonyShipLanded` (`0x4627c0`; an
///   outpost's `OutpostShipLanded`, `0x462bc0`, has no row either);
/// * the first ship of the task force that finds no region,
///   `ColonyFailedNoRegion` or `OutpostFailedNoRegion` (one flag for
///   both);
/// * each outpost ship that finds an outpost there, `OwnedOutpostExists`
///   or `UnownedOutpostExists`.
///
/// With them comes what each landing means for its owner's colony and
/// outpost targets.
pub fn land_colonies(
    fleets: &mut Fleets,
    systems: &mut [Option<StarSystem>],
    empires: &[EmpireView<'_>],
    races: &RaceRules,
    colonists: &Colonists,
    diplomacy: &Diplomacy,
    past: &crate::PastRules,
) -> (Vec<crate::reports::Report>, Vec<Landed>) {
    use crate::reports::{kind, Report, Value};
    let mut reports = Vec::new();
    let mut landed = Vec::new();
    for i in 0..fleets.task_forces.len() {
        let tf = &fleets.task_forces[i];
        let Some((star, orbit)) = tf.colonize else {
            continue;
        };
        if !tf.active() || tf.travel.is_some() || tf.star != star {
            continue;
        }
        let owner = tf.owner;
        if kept_away(fleets, systems, empires, diplomacy, (star, owner), past) {
            continue;
        }
        let Some(empire) = empires.get(owner.0 as usize) else {
            continue;
        };
        let Some(planet) = systems
            .get_mut(star.0 as usize)
            .and_then(|s| s.as_mut())
            .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == orbit))
        else {
            continue;
        };
        let here = Value::Planet { star, orbit };
        if empire.settles {
            let tf = &mut fleets.task_forces[i];
            tf.landings = tf.landings.saturating_add(1);
        }
        let mission = fleets.task_forces[i].mission;
        let note = |over, leaves| Landed {
            owner,
            planet: (star, orbit),
            mission,
            over,
            leaves,
        };
        // Someone has settled it: the task force keeps trying each turn.
        if let Some(holder) = planet.owner {
            landed.push(note(false, [true; 2]));
            if holder != crate::guardian::GUARDIAN {
                let has = |pods: fn(&Design) -> bool| {
                    let tf = &fleets.task_forces[i];
                    tf.rings
                        .core
                        .iter()
                        .chain(&tf.rings.escorts)
                        .chain(&tf.rings.pickets)
                        .filter_map(|id| fleets.ships.get(id.0 as usize))
                        .filter(|s| !s.gone)
                        .filter_map(|s| empire.designs.get(usize::from(s.design)))
                        .any(pods)
                };
                let kind = if has(|d| d.colony_pods > 0) {
                    Some(kind::COLONY_FAILED_COLONY_EXISTS)
                } else if has(|d| d.outpost_pods > 0) {
                    Some(kind::OUTPOST_FAILED_COLONY_EXISTS)
                } else {
                    None
                };
                if let Some(kind) = kind {
                    reports.push(
                        Report::new(owner, kind)
                            .value1(here.clone())
                            .value2(Value::Empire(holder)),
                    );
                }
            }
            continue;
        }

        let tf = &fleets.task_forces[i];
        let core = tf.rings.core.clone();
        let ships: Vec<_> = tf
            .rings
            .core
            .iter()
            .chain(&tf.rings.escorts)
            .chain(&tf.rings.pickets)
            .copied()
            .collect();
        let (mut failed, mut no_pods) = (false, false);
        let mut tell_no_region = true;
        // A colony ship that fails takes the planet off both of its owner's
        // lists, an outpost ship off the outposts'.
        let mut leaves = [false; 2];
        let mut kinds = [0u32; 8];
        for id in ships {
            let Some(ship) = fleets.ships.get_mut(id.0 as usize) else {
                continue;
            };
            if ship.gone {
                continue;
            }
            let Some(design) = empire.designs.get(usize::from(ship.design)) else {
                continue;
            };
            let (own, class) = settlers(races, planet, (owner, empire.race), ship.people);
            match land(planet, design, (owner, own), class, colonists) {
                Landing::Landed { colony } => {
                    ship.gone = true;
                    ship.task_force = None;
                    if colony {
                        reports.push(
                            Report::new(owner, kind::COLONY_SHIP_LANDED).value1(here.clone()),
                        );
                    }
                }
                Landing::Failed { no_region, colony } => {
                    failed = true;
                    leaves = [leaves[0] || colony, true];
                    if no_region && tell_no_region {
                        tell_no_region = false;
                        let kind = if colony {
                            kind::COLONY_FAILED_NO_REGION
                        } else {
                            kind::OUTPOST_FAILED_NO_REGION
                        };
                        reports.push(Report::new(owner, kind).value1(here.clone()));
                    }
                }
                Landing::OutpostThere(whose) => {
                    failed = true;
                    leaves[1] = true;
                    reports.push(outpost_there(owner, whose).value1(here.clone()));
                }
                Landing::NoPods => {
                    no_pods = true;
                    if core.contains(&id) && design.mission < 8 {
                        kinds[design.mission as usize] += 1;
                    }
                }
            }
        }
        landed.push(note(true, leaves));
        let tf = &mut fleets.task_forces[i];
        let gone: Vec<_> = fleets
            .ships
            .iter()
            .filter(|s| s.gone)
            .map(|s| s.id)
            .collect();
        for ring in [
            &mut tf.rings.core,
            &mut tf.rings.escorts,
            &mut tf.rings.pickets,
        ] {
            ring.retain(|s| !gone.contains(s));
        }
        tf.colonize = None;
        if no_pods && !failed {
            // Ships without pods stay on to guard the system when the
            // commonest ship mission in the core, transports aside, has a
            // garrison kind: the task force's new mission and name.
            let mut best = None;
            let mut most = 0;
            for (k, &n) in kinds.iter().enumerate() {
                if n > most && k != 5 {
                    most = n;
                    best = Some(k);
                }
            }
            let garrison = match best {
                Some(0 | 2) => Some((0, "LRSS_Garrison")),
                Some(1) => Some((1, "SRSS_Garrison")),
                Some(3) => Some((2, "IF_Garrison")),
                Some(4) => Some((3, "Carrier_Garrison")),
                Some(6) => Some((4, "Recon_Garrison")),
                _ => None,
            };
            if let Some((mission, name)) = garrison {
                tf.mission = mission;
                tf.name = name.to_owned();
                // Order 73 is not taken after a retreat (`0x49bf50`).
                if !tf.blocked {
                    tf.duty = Some(crate::fleet::Duty {
                        kind: crate::fleet::duty::GUARD,
                        target: star,
                        against: None,
                    });
                }
                continue;
            }
        }
        // The mission ends (`0x49a340`): the ships go back to the empire.
        tf.disbanded = true;
        for id in tf
            .rings
            .core
            .drain(..)
            .chain(tf.rings.escorts.drain(..))
            .chain(tf.rings.pickets.drain(..))
        {
            if let Some(s) = fleets.ships.get_mut(id.0 as usize) {
                s.task_force = None;
            }
        }
    }
    (reports, landed)
}

/// Is `star` a star with a planet at `orbit`?
pub fn planet_exists(systems: &[Option<StarSystem>], star: StarId, orbit: u8) -> bool {
    systems
        .get(star.0 as usize)
        .and_then(|s| s.as_ref())
        .is_some_and(|s| s.planets.iter().any(|p| p.orbit == orbit))
}

/// Whether another empire keeps `empire` from settling planets at `star`
/// with its system ships (`0x6dc090`): it has a task force there, or
/// system ships of its own, and is not a full ally. Here a defensive ally
/// always does. A task force that got away from this turn's battle counts
/// only when it is a defensive ally's, unless `past`
/// ([`crate::PastRules::retreated_keep_away`]).
pub(crate) fn contested(
    fleets: &Fleets,
    empires: &[EmpireView<'_>],
    diplomacy: &Diplomacy,
    empire: EmpireId,
    star: moo3_core::StarId,
    past: &crate::PastRules,
) -> bool {
    guards(fleets, empires, star, past).any(|(o, away)| {
        o != empire
            && match treaty(diplomacy, empire, o) {
                Some(FULL_ALLIANCE) => false,
                Some(DEFENSIVE_ALLIANCE) => true,
                _ => !away,
            }
    })
}

/// The empires with system ships at each star, by star, each once: what
/// [`closed`] asks for one star after another.
pub(crate) fn guards_by_star(fleets: &Fleets, empires: &[EmpireView<'_>]) -> Vec<Vec<EmpireId>> {
    let mut out: Vec<Vec<EmpireId>> = Vec::new();
    for s in system_ships(fleets, empires) {
        let star = s.star.0 as usize;
        if out.len() <= star {
            out.resize_with(star + 1, Vec::new);
        }
        if !out[star].contains(&s.owner) {
            out[star].push(s.owner);
        }
    }
    out
}

/// The other empires that keep `empire`'s computer from choosing a planet
/// of a system to settle (`0x6248f0`): those with a planet there (system
/// slot 75) and system ships of their own there, unless they are full
/// allies. Task forces do not count. `guards` is [`guards_by_star`]'s.
pub(crate) fn closed(
    guards: &[Vec<EmpireId>],
    system: &StarSystem,
    diplomacy: &Diplomacy,
    (star, empire): (moo3_core::StarId, EmpireId),
) -> bool {
    let foreign = |o: EmpireId| {
        o != empire
            && system.planets.iter().any(|p| p.owner == Some(o))
            && treaty(diplomacy, empire, o) != Some(FULL_ALLIANCE)
    };
    system.planets.iter().any(|p| p.owner.is_some_and(foreign))
        && guards
            .get(star.0 as usize)
            .is_some_and(|g| g.iter().any(|&o| foreign(o)))
}

/// Land every system ship sent to settle a planet of its own system
/// (`0x6dc090`, in each system's economy step), by star and then id. While
/// the system is [`contested`] they wait. Otherwise each tries once: one
/// that cannot land stays, and has to be sent again. The reports are
/// [`land_colonies`]', for each ship.
pub fn land_system_ships(
    fleets: &mut Fleets,
    systems: &mut [Option<StarSystem>],
    empires: &[EmpireView<'_>],
    races: &RaceRules,
    colonists: &Colonists,
    diplomacy: &Diplomacy,
    past: &crate::PastRules,
) -> Vec<crate::reports::Report> {
    use crate::reports::{kind, Report, Value};
    let mut reports = Vec::new();
    let mut sent: Vec<(u32, usize, u8)> = fleets
        .ships
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.gone)
        .filter_map(|(i, s)| s.settle.map(|orbit| (s.star.0, i, orbit)))
        .collect();
    sent.sort_unstable();
    for (_, i, orbit) in sent {
        let (owner, star, design, crew) = {
            let s = &fleets.ships[i];
            (s.owner, s.star, s.design, s.people)
        };
        if contested(fleets, empires, diplomacy, owner, star, past) {
            continue;
        }
        fleets.ships[i].settle = None;
        let Some(empire) = empires.get(owner.0 as usize) else {
            continue;
        };
        let Some(design) = empire.designs.get(usize::from(design)) else {
            continue;
        };
        let Some(planet) = systems
            .get_mut(star.0 as usize)
            .and_then(Option::as_mut)
            .and_then(|s| s.planets.iter_mut().find(|p| p.orbit == orbit))
        else {
            continue;
        };
        let here = Value::Planet { star, orbit };
        let holder = planet.owner;
        let (own, class) = settlers(races, planet, (owner, empire.race), crew);
        match land(planet, design, (owner, own), class, colonists) {
            Landing::Landed { colony } => {
                fleets.ships[i].gone = true;
                if colony {
                    reports.push(Report::new(owner, kind::COLONY_SHIP_LANDED).value1(here));
                }
            }
            Landing::Failed { no_region, colony } => {
                let report = match (no_region, holder, colony) {
                    (true, _, true) => Report::new(owner, kind::COLONY_FAILED_NO_REGION),
                    (true, _, false) => Report::new(owner, kind::OUTPOST_FAILED_NO_REGION),
                    (false, Some(h), _) if h == crate::guardian::GUARDIAN => continue,
                    (false, Some(h), true) => Report::new(owner, kind::COLONY_FAILED_COLONY_EXISTS)
                        .value2(Value::Empire(h)),
                    (false, Some(h), false) => {
                        Report::new(owner, kind::OUTPOST_FAILED_COLONY_EXISTS)
                            .value2(Value::Empire(h))
                    }
                    (false, None, _) => continue,
                };
                reports.push(report.value1(here));
            }
            Landing::OutpostThere(whose) => {
                reports.push(outpost_there(owner, whose).value1(here));
            }
            Landing::NoPods => {}
        }
    }
    reports
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planet_buildings::tests::{planet, region};

    #[test]
    fn pods_land_in_the_richest_free_region() {
        let me = EmpireId(1);
        let mine = Some(People {
            species: 2,
            race: 4,
        });
        let natives = Some(People {
            species: 9,
            race: 0,
        });
        let at = |ecosystem| crate::system::Region {
            ecosystem,
            ..region([None; 3], 0)
        };
        let mut p = planet(vec![at(-1), at(1), at(1), at(2)]);
        p.owner = None;
        // Natives hold the best; the first of the next two is taken.
        p.body.regions[3].people = natives;
        p.body.regions[3].population = Fixed::ONE;
        // Unseen, the first free region does.
        p.scans = Vec::new();
        assert_eq!(pick_region(&p, (me, mine)), Some(0));
        p.scans = vec![crate::fog::Scan::None, crate::fog::Scan::Surface];
        assert_eq!(pick_region(&p, (me, mine)), Some(1));
        // Another empire's region is not free, whoever lives there.
        p.body.regions[1].holder = Some(EmpireId(2));
        assert_eq!(pick_region(&p, (me, mine)), Some(2));
        for r in &mut p.body.regions {
            r.holder = Some(EmpireId(2));
        }
        assert_eq!(pick_region(&p, (me, mine)), None);
    }

    /// A colony ship puts its people down and no more: the planet is the
    /// empire's once a whole unit of them lives there.
    #[test]
    fn a_planet_is_claimed_with_a_whole_unit_of_people() {
        let me = EmpireId(1);
        let own = Some(People {
            species: 2,
            race: 4,
        });
        let pods = |colony_pods| Design {
            data: None,
            name: String::new(),
            kind: crate::fleet::HullKind::Star,
            mission: 8,
            warp_speed: Fixed::ONE,
            colony_pods,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: Fixed::ZERO,
            cost: Fixed::ZERO,
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        };
        let each = Fixed::parse_decimal("0.35").unwrap();
        let table = Colonists {
            colony: [each; 8],
            ..Default::default()
        };
        let mut p = planet(vec![region([None; 3], 0)]);
        p.owner = None;
        for landed in 1..=3 {
            let went = land(&mut p, &pods(1), (me, own), 0, &table);
            assert!(matches!(went, Landing::Landed { colony: true }));
            assert_eq!(p.owner, None);
            let r = &p.body.regions[0];
            assert_eq!((r.people, r.holder), (own, Some(me)));
            assert_eq!(r.population, each * Fixed::from_int(landed));
            let claimed = crate::migration::claimant(&p.body.regions);
            assert_eq!(claimed, (landed == 3).then_some(me));
        }
    }

    /// Who may land beside another empire's ships, by the treaty between
    /// the two: full allies always, defensive allies unless only the other
    /// has a planet there.
    #[test]
    fn only_allies_let_colonists_land() {
        use crate::diplomacy::{Message, Relation, Stance, NON_AGGRESSION_PACT};
        use crate::fleet::{Design, HullKind, Ship};
        let (me, other, star) = (EmpireId(1), EmpireId(2), moo3_core::StarId(0));
        let guard = Design {
            data: None,
            name: String::new(),
            kind: HullKind::System,
            mission: 0,
            warp_speed: Fixed::ZERO,
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: Fixed::ZERO,
            cost: Fixed::ZERO,
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        };
        let none: [Design; 0] = [];
        let view = |designs| EmpireView {
            race: 0,
            designs,
            settles: false,
        };
        let empires = [
            view(&none[..]),
            view(&none),
            view(std::slice::from_ref(&guard)),
        ];
        let ship = |owner| Ship {
            id: moo3_core::ShipId(0),
            owner,
            design: 0,
            star,
            task_force: None,
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        };
        let mut fleets = Fleets {
            ships: vec![ship(other)].into(),
            ..Default::default()
        };
        let mut s = crate::GameState::new(1, &Default::default());
        let systems = |mine: bool, theirs: bool| {
            let held = |holds: bool, e| crate::system::Planet {
                owner: holds.then_some(e),
                ..planet(Vec::new())
            };
            vec![Some(StarSystem {
                blockaded: Vec::new(),
                old_claims: Vec::new(),
                star: crate::system::StarInfo {
                    luminosity_class: "V".into(),
                    spectral: "G2".into(),
                    temperature: 5800,
                    luminosity: Fixed::ONE,
                    mass: Fixed::ONE,
                    radius: Fixed::ONE,
                    first_orbit: 1,
                    age: 1000,
                },
                planets: vec![held(mine, me), held(theirs, other)],
            })]
        };
        let (free, theirs, both) = (
            systems(false, false),
            systems(false, true),
            systems(true, true),
        );
        s.diplomacy.relations = vec![Relation {
            empires: (me, other),
            stance: Stance::Treaty,
            contact: 1,
            relation: 0,
            base: 0,
            change: 0,
            war_turns: 0,
            peace_turns: 0,
            sides: Default::default(),
            war_declaration: None,
            peace: None,
            treaty: None,
            pronouncements: Vec::new(),
            trade: Vec::new(),
            trade_mult: Fixed::ONE,
        }];
        let today = crate::PastRules::default();
        // For each treaty: kept from a free system, from theirs, from a
        // shared one, and their system ships' own settling. A computer
        // chooses no planet of a system of theirs without a full alliance.
        for (kind, want) in [
            (None, [true; 4]),
            (Some(NON_AGGRESSION_PACT), [true; 4]),
            (Some(DEFENSIVE_ALLIANCE), [false, true, false, true]),
            (Some(FULL_ALLIANCE), [false; 4]),
        ] {
            s.diplomacy.relations[0].treaty = kind.map(|k| Message::new(k, me, other, 3, false));
            let kept = |systems: &[Option<StarSystem>]| {
                kept_away(&fleets, systems, &empires, &s.diplomacy, (star, me), &today)
            };
            let got = [
                kept(&free),
                kept(&theirs),
                kept(&both),
                contested(&fleets, &empires, &s.diplomacy, me, star, &today),
            ];
            assert_eq!(got, want, "{kind:?}");
            let shut = |systems: &[Option<StarSystem>]| {
                let system = systems[star.0 as usize].as_ref().unwrap();
                closed(
                    &guards_by_star(&fleets, &empires),
                    system,
                    &s.diplomacy,
                    (star, me),
                )
            };
            let theirs_shut = kind != Some(FULL_ALLIANCE);
            assert_eq!(
                [shut(&free), shut(&theirs), shut(&both)],
                [false, theirs_shut, theirs_shut],
                "{kind:?}"
            );
        }
        // My own ships never keep me away.
        fleets.ships = vec![ship(me)].into();
        assert!(!contested(
            &fleets,
            &empires,
            &s.diplomacy,
            me,
            star,
            &today
        ));

        // Another's task force does, until it gets away from a battle there or
        // loses its last ship. A defensive ally's that got away still keeps my
        // system ships from settling.
        fleets.ships = Vec::new().into();
        let retreats = crate::PastRules {
            retreated_keep_away: true,
            ..today
        };
        let losses = crate::PastRules {
            lost_keep_away: true,
            ..today
        };
        for (ships, away, kind, past, want) in [
            (1, false, None, &today, [true, true]),
            (1, true, None, &today, [false, false]),
            (1, true, None, &retreats, [true, true]),
            (1, true, Some(DEFENSIVE_ALLIANCE), &today, [false, true]),
            (0, false, None, &today, [false, false]),
            (0, false, None, &losses, [true, true]),
        ] {
            fleets.task_forces = vec![crate::fleet::TaskForce {
                id: moo3_core::TaskForceId(0),
                owner: other,
                name: String::new(),
                mission: 0,
                size: 0,
                stealth: 0,
                star,
                rings: crate::fleet::Rings {
                    core: (0..ships).map(moo3_core::ShipId).collect(),
                    ..Default::default()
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
                blocked: away,
                fresh: false,
                strike_orbit: None,
                landings: 0,
                formed_with: None,
                troops: Vec::new(),
            }]
            .into();
            s.diplomacy.relations[0].treaty = kind.map(|k| Message::new(k, me, other, 3, false));
            let got = [
                kept_away(&fleets, &free, &empires, &s.diplomacy, (star, me), past),
                contested(&fleets, &empires, &s.diplomacy, me, star, past),
            ];
            assert_eq!(got, want, "{ships} {away} {kind:?}");
        }
    }
}
