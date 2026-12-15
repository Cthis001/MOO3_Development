//! Colony and outpost ships landing (plan 3.9).
//!
//! A task force ordered to settle a planet (order 73) lands its colony and
//! outpost ships at the end of the turn it is there (`tSector` slot 44,
//! `0x49c6c0`, after the sector's planets have had their turn). See
//! `docs/reverse-engineering/ships-and-task-forces.md`.

use moo3_core::{EmpireId, Fixed, StarId};
use moo3_data::rules::fleet::Colonists as ColonistData;

use crate::fleet::{Design, Fleets};
use crate::homeworld::RaceRules;
use crate::population::climate_class;
use crate::system::{People, Planet, StarSystem};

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

/// The region a pod settles (`0x6ad900`): the first region that holds
/// no other people (natives, say) and whose population is below the
/// race's limit there. The original prefers the region the empire's scan
/// of the planet rates highest; scans are not ported, and with none the
/// first such region wins. A region's limit is never below 1, so on an
/// unsettled planet that is the first region without natives.
fn pick_region(planet: &Planet, own: Option<People>) -> Option<usize> {
    planet
        .body
        .regions
        .iter()
        .position(|r| r.others().filter(|_| r.people != own).is_none())
}

/// Land `population` of `owner`'s people in a region and give it the
/// planet. The original gives the planet at the turn's ownership check
/// (`0x69c8b0`), and with it every region (planet slot `0x228`,
/// `0x693c90`): natives living in the others stay who they are and
/// answer to the new owner.
fn settle(
    planet: &mut Planet,
    region: usize,
    (owner, own): (EmpireId, Option<People>),
    population: Fixed,
) {
    planet.owner = Some(owner);
    crate::migration::rename(&mut planet.body.regions, None, own);
    planet.keep_target_of(owner);
    if let Some(r) = planet.body.regions.get_mut(region) {
        r.people = None;
        r.population += population;
        if r.population < min_population() {
            r.population = Fixed::ZERO;
        }
    }
}

/// How one ship's landing went.
enum Landing {
    /// It settled and is gone; whether it was a colony ship.
    Landed { colony: bool },
    /// It has pods but could not land (`bVar3` / `bVar4`); whether for
    /// want of a region, and whether it was a colony ship.
    Failed { no_region: bool, colony: bool },
    /// It has no pods.
    NoPods,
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
        let Some(region) = pick_region(planet, owner.1) else {
            return Landing::Failed {
                no_region: true,
                colony,
            };
        };
        let pop = colonists.colony[class] * Fixed::from_int(design.colony_pods);
        settle(planet, region, owner, pop);
        Landing::Landed { colony }
    } else if design.outpost_pods > 0 {
        if planet.owner.is_some() || planet.outpost.is_some() {
            return Landing::Failed {
                no_region: false,
                colony,
            };
        }
        let Some(region) = pick_region(planet, owner.1) else {
            return Landing::Failed {
                no_region: true,
                colony,
            };
        };
        // An outpost lands the same amount whatever its pod count.
        planet.outpost = Some(region as u8);
        settle(planet, region, owner, colonists.outpost[class]);
        Landing::Landed { colony }
    } else {
        Landing::NoPods
    }
}

/// Everything the landing step reads about the empires.
pub struct EmpireView<'a> {
    pub race: u8,
    pub designs: &'a [Design],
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
///   both).
pub fn land_colonies(
    fleets: &mut Fleets,
    systems: &mut [Option<StarSystem>],
    empires: &[EmpireView<'_>],
    races: &RaceRules,
    colonists: &Colonists,
) -> Vec<crate::reports::Report> {
    use crate::reports::{kind, Report, Value};
    let mut reports = Vec::new();
    for i in 0..fleets.task_forces.len() {
        let tf = &fleets.task_forces[i];
        let Some((star, orbit)) = tf.colonize else {
            continue;
        };
        if !tf.active() || tf.travel.is_some() || tf.star != star {
            continue;
        }
        let owner = tf.owner;
        // Another empire's task force in the system stops the landing (the
        // original asks diplomacy first, `0x5be280`; not ported, so every
        // other empire counts). Planet defences would too; none exist yet.
        if fleets
            .task_forces
            .iter()
            .any(|o| o.owner != owner && o.active() && o.travel.is_none() && o.star == star)
        {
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
        // Someone has settled it: the task force keeps trying each turn.
        if let Some(holder) = planet.owner {
            if holder != crate::guardian::GUARDIAN && planet.outpost.is_none() {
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
        let race = races.race_for(owner, empire.race);
        let own = race.as_ref().map(crate::migration::people_of);
        let class = race
            .map_or(7, |r| {
                climate_class(&races.population, &planet.body, r.habitability)
            })
            .min(7) as usize;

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
                Landing::NoPods => {
                    no_pods = true;
                    if core.contains(&id) && design.mission < 8 {
                        kinds[design.mission as usize] += 1;
                    }
                }
            }
        }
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
            // Ships without pods stay on to guard the system (mission 2;
            // not ported further) when the commonest ship mission in the
            // core, transports aside, has a garrison kind.
            let mut best = None;
            let mut most = 0;
            for (k, &n) in kinds.iter().enumerate() {
                if n > most && k != 5 {
                    most = n;
                    best = Some(k);
                }
            }
            if matches!(best, Some(0..=4 | 6)) {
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
    reports
}

/// Is `star` a star with a planet at `orbit`?
pub fn planet_exists(systems: &[Option<StarSystem>], star: StarId, orbit: u8) -> bool {
    systems
        .get(star.0 as usize)
        .and_then(|s| s.as_ref())
        .is_some_and(|s| s.planets.iter().any(|p| p.orbit == orbit))
}
