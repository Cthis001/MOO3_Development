//! The Guardian (`0x404780`, `0x6c8710`, `tSpecGuardian`): at the start
//! of a game, if a design named `Guardian` exists, an empire is made in
//! slot 32 and in each Antaran X system one big planet becomes a
//! minor race's homeworld, held by that empire and guarded by a Guardian
//! ship. One of them keeps an Antaran artifact. When a found Guardian
//! planet has no Guardian ship left at its star and no troops on it, the
//! planet is freed and its artifact goes to every empire with a task
//! force there. See `docs/reverse-engineering/planet-specials.md`.
//!
//! The port has no empire in slot 32: [`GUARDIAN`] owns the planets and
//! the ships, its one design is [`crate::fleet::FleetRules::guardian`],
//! and having no diplomatic record with anyone it fights everyone
//! ([`crate::diplomacy::Diplomacy::hostile`]).

use crate::antarans::Antarans;
use crate::fleet::{Fleets, Ship};
use crate::specials::{name_tag, outreach, Class, Extra, Special};
use crate::system::StarSystem;
use moo3_core::{EmpireId, Fixed, GameRng, ShipId, StarId};
use moo3_data::rules::specials::planet::GuardianRow;

/// The Guardian's empire slot.
pub const GUARDIAN: EmpireId = EmpireId(32);

/// Who holds what the original gives to holder `0xff` (`0x464ac0`): no
/// empire.
pub const NOBODY: EmpireId = EmpireId(0xff);

/// A planet needs more regions than this to be guarded.
pub const MIN_REGIONS: usize = 5;

/// Make the Guardian's planets (`0x6c8710`) in the Antaran X systems
/// (`stars`, the first five), with the rows of `GuardianSpecials` in the
/// same order:
///
/// 1. In each system the planets with more than five regions are listed.
/// 2. If any system has one, `rng[0, n)` over the `n` systems that do
///    picks the one whose Guardian keeps an artifact, and an artifact is
///    picked ([`Antarans::pick`]) and taken by no one (`0x464d10(0xff,
///    k)`: claimed, no holder).
/// 3. In each system with a list, `rng[0, len)` picks the planet. The
///    Guardian takes it (empire slot 90); its climate, as it is and as
///    terraformed, becomes the ideal of the species in a table nothing
///    fills (so species 0's: `ideal`); the system takes the row's
///    `StarName`. The new `tSpecGuardian` (`0x6c5f80`) picks an artifact
///    of its own and adds holder `0xff` to it (`0x464ac0`, which does not
///    claim it), then keeps the step-2 artifact if it is the chosen one,
///    otherwise `0xff`. Its name is the row's `Unicode`; its description
///    is meant to be `UnicodeD` but the loader writes `Species` over it
///    (`0x6c7060`), so it is the species number. Guard 1, Durable 100,
///    Outreach 1, and the row's `Sitrep` as its name. The planet's first
///    Antaran X special in a region (region slot `0x130`) is taken out
///    and deleted, freeing its artifact if nobody holds it (`0x464da0`);
///    every special of the planet itself goes, the Guardian's alone
///    staying. A Guardian ship (design 0, no task force) is put at the
///    star.
#[allow(clippy::too_many_arguments)]
pub fn place(
    rows: &[GuardianRow],
    stars: &[StarId],
    systems: &mut [Option<StarSystem>],
    names: &mut [String],
    artifacts: &mut Antarans,
    fleets: &mut Fleets,
    ideal: [u8; 2],
    rng: &mut GameRng,
) {
    let stars: Vec<StarId> = stars.iter().copied().take(5).collect();
    let lists: Vec<Vec<usize>> = stars
        .iter()
        .map(|s| {
            systems
                .get(s.0 as usize)
                .and_then(Option::as_ref)
                .map(|sys| {
                    (0..sys.planets.len())
                        .filter(|&i| sys.planets[i].body.regions.len() > MIN_REGIONS)
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect();
    let count = lists.iter().filter(|l| !l.is_empty()).count();
    if count == 0 {
        return;
    }
    let mut chosen = rng.range_i64(0, count as i64);
    let kept = artifacts.pick(rng);
    if let Some(k) = kept {
        artifacts.claimed[k] = true;
    }
    for (i, (star, list)) in stars.iter().zip(&lists).enumerate() {
        if list.is_empty() {
            chosen += 1;
            continue;
        }
        let at = rng.range_i64(0, list.len() as i64) as usize;
        let own = artifacts.pick(rng);
        if let Some(k) = own {
            artifacts.hold(NOBODY, k);
        }
        let field_40 = match kept {
            Some(k) if i as i64 == chosen => k as u8,
            _ => 0xff,
        };
        let row = rows.get(i).cloned().unwrap_or_default();
        let Some(planet) = systems
            .get_mut(star.0 as usize)
            .and_then(Option::as_mut)
            .and_then(|s| s.planets.get_mut(list[at]))
        else {
            continue;
        };
        planet.owner = Some(GUARDIAN);
        planet.body.temperature_index = ideal[0];
        planet.body.atmosphere = ideal[1];
        planet.body.terraformed = Some([
            Fixed::from_int(i64::from(ideal[0])),
            Fixed::from_int(i64::from(ideal[1])),
        ]);
        if let Some(name) = names.get_mut(star.0 as usize) {
            name.clone_from(&row.star_name);
        }
        let mut antaran_x = None;
        for r in &mut planet.body.regions {
            if let Some(j) = r.specials.iter().position(|s| s.class == Class::AntaranX) {
                antaran_x = Some(r.specials.remove(j));
                break;
            }
        }
        if let Some(Special {
            extra: Extra::AntaranX(k),
            ..
        }) = antaran_x
        {
            artifacts.release(usize::from(k));
        }
        planet.specials.clear();
        planet.specials.push(Special {
            class: Class::Guardian,
            name: name_tag(&row.name),
            description: crate::modifiers::Tag(row.species.to_le_bytes()),
            guard: 1,
            durable: 100,
            outreach: outreach::PLANET,
            effect: Vec::new(),
            discover: Vec::new(),
            flags: [0; 2],
            extra: Extra::Guardian {
                field_40,
                name: row.sitrep.clone(),
            },
        });
        let id = ShipId(fleets.ships.len() as u32);
        fleets.ships.push(Ship {
            id,
            owner: GUARDIAN,
            design: 0,
            star: *star,
            task_force: None,
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        });
    }
}

/// A Guardian planet that can be freed (`tSpecGuardian` slot 16,
/// `0x6c6150`): the planet and its artifact (`+0x40`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Freed {
    pub star: StarId,
    pub orbit: u8,
    pub artifact: u8,
}

/// The Guardian planets to free now: each found Guardian special
/// (`+0x18`) on a planet the Guardian owns (slot 32 or 33) with no
/// troops (planet slot `0x274`) and no Guardian ship at its star (star
/// slots `0x15c` and `0x14c`). Its special's artifact is cleared to
/// `0xff` here when below 6.
pub fn freed(systems: &mut [Option<StarSystem>], fleets: &Fleets) -> Vec<Freed> {
    let mut out = Vec::new();
    let theirs = |p: &crate::system::Planet| matches!(p.owner, Some(o) if o.0 == 32 || o.0 == 33);
    for (s, system) in systems.iter_mut().enumerate() {
        let Some(system) = system else { continue };
        if !system.planets.iter().any(theirs) {
            continue;
        }
        let star = StarId(s as u32);
        let guarded = fleets
            .ships
            .iter()
            .any(|x| !x.gone && x.owner == GUARDIAN && x.star == star);
        if guarded {
            continue;
        }
        for p in &mut system.planets {
            if !theirs(p) {
                continue;
            }
            if p.troops.iter().any(|f| !f.units.is_empty()) {
                continue;
            }
            let orbit = p.orbit;
            for sp in &mut p.specials {
                if sp.flags[0] == 0 {
                    continue;
                }
                if let Extra::Guardian { field_40, .. } = &mut sp.extra {
                    out.push(Freed {
                        star,
                        orbit,
                        artifact: *field_40,
                    });
                    if *field_40 < 6 {
                        *field_40 = 0xff;
                    }
                }
            }
        }
    }
    out
}

/// The empires below slot 32 with a task force at `star` and not on a
/// lane (the star's list, `0xe4`), in slot order.
pub fn present(fleets: &Fleets, star: StarId) -> Vec<EmpireId> {
    let mut out: Vec<EmpireId> = fleets
        .task_forces
        .iter()
        .filter(|t| !t.disbanded && t.star == star && t.travel.is_none() && t.owner.0 < 32)
        .map(|t| t.owner)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(crate) mod tests {
    use super::*;
    use crate::fleet::{Rings, TaskForce};
    use crate::specials::tests::{planet, system};
    use moo3_core::TaskForceId;

    fn rows() -> Vec<GuardianRow> {
        (0..5)
            .map(|i| GuardianRow {
                name: format!("spGd{i}"),
                description: format!("spGd{i}D"),
                star_name: format!("Star{i}"),
                sitrep: format!("Gd{i}"),
                species: 8 + i,
            })
            .collect()
    }

    fn antaran_x(k: u8) -> Special {
        Special {
            class: Class::AntaranX,
            name: name_tag("spAntX"),
            description: name_tag("spAntXD"),
            guard: 0,
            durable: 50,
            outreach: outreach::REGION,
            effect: Vec::new(),
            discover: Vec::new(),
            flags: [0; 2],
            extra: Extra::AntaranX(k),
        }
    }

    /// Five systems: the second's planet is too small to guard, the
    /// first's holds an Antaran X special with artifact 2.
    fn galaxy() -> (Vec<Option<StarSystem>>, Antarans) {
        let mut systems: Vec<_> = (0..5)
            .map(|i| system(planet(if i == 1 { MIN_REGIONS } else { 6 })))
            .collect();
        let p = &mut systems[0].as_mut().unwrap().planets[0];
        p.body.regions[3].specials.push(antaran_x(2));
        p.specials.push(antaran_x(0xff));
        let mut artifacts = Antarans::default();
        artifacts.claimed[2] = true;
        (systems, artifacts)
    }

    fn guarded() -> (Vec<Option<StarSystem>>, Antarans, Fleets, Vec<String>) {
        let (mut systems, mut artifacts) = galaxy();
        let mut names: Vec<String> = (0..5).map(|i| format!("Old{i}")).collect();
        let mut fleets = Fleets::default();
        let stars: Vec<StarId> = (0..5).map(StarId).collect();
        let mut rng = GameRng::new(3);
        place(
            &rows(),
            &stars,
            &mut systems,
            &mut names,
            &mut artifacts,
            &mut fleets,
            [40, 60],
            &mut rng,
        );
        (systems, artifacts, fleets, names)
    }

    fn guardian(s: &Option<StarSystem>) -> (u8, &Special) {
        let sp = &s.as_ref().unwrap().planets[0].specials[0];
        match &sp.extra {
            Extra::Guardian { field_40, .. } => (*field_40, sp),
            _ => panic!("not a guardian: {sp:?}"),
        }
    }

    #[test]
    fn big_planets_in_antaran_x_systems_are_guarded() {
        let (systems, artifacts, fleets, names) = guarded();
        // Every system but the one with no big planet.
        let at: Vec<u32> = fleets.ships.iter().map(|s| s.star.0).collect();
        assert_eq!(at, vec![0, 2, 3, 4]);
        assert!(fleets
            .ships
            .iter()
            .all(|s| s.owner == GUARDIAN && s.design == 0));
        assert_eq!(names, ["Star0", "Old1", "Star2", "Star3", "Star4"]);
        let small = &systems[1].as_ref().unwrap().planets[0];
        assert!(small.owner.is_none() && small.specials.is_empty());
        let mut kept = Vec::new();
        for i in [0, 2, 3, 4] {
            let p = &systems[i].as_ref().unwrap().planets[0];
            assert_eq!(p.owner, Some(GUARDIAN));
            assert_eq!((p.body.temperature_index, p.body.atmosphere), (40, 60));
            assert_eq!(
                p.body.terraformed,
                Some([Fixed::from_int(40), Fixed::from_int(60)])
            );
            // The planet's own specials make way for the Guardian's.
            assert_eq!(p.specials.len(), 1);
            let (field_40, sp) = guardian(&systems[i]);
            assert_eq!(sp.name, name_tag(&format!("spGd{i}")));
            // The species number where the description should be.
            assert_eq!(sp.description.0, (8 + i as i64).to_le_bytes());
            assert_eq!((sp.guard, sp.durable, sp.outreach), (1, 100, 1));
            if field_40 != 0xff {
                kept.push(usize::from(field_40));
            }
        }
        // One Guardian keeps an artifact, taken by no one.
        assert_eq!(kept.len(), 1);
        let k = kept[0];
        assert!(artifacts.claimed[k] && artifacts.holders[k].is_empty());
        // The Antaran X special in a region went, and its artifact, held
        // by nobody, is free again (the Guardians' own picks hold one
        // each for no one without taking it).
        let p0 = &systems[0].as_ref().unwrap().planets[0];
        assert!(p0.body.regions.iter().all(|r| r.specials.is_empty()));
        assert!(!artifacts.claimed[2]);
        let held = artifacts
            .holders
            .iter()
            .filter(|h| h.as_slice() == [NOBODY])
            .count();
        assert!((1..=4).contains(&held));
        assert_eq!(artifacts.claimed.iter().filter(|&&c| c).count(), 1);
    }

    #[test]
    fn no_big_planet_no_guardian_and_no_roll() {
        let mut systems: Vec<_> = (0..5).map(|_| system(planet(MIN_REGIONS))).collect();
        let mut artifacts = Antarans::default();
        let mut fleets = Fleets::default();
        let mut rng = GameRng::new(3);
        let before = rng.clone();
        let stars: Vec<StarId> = (0..5).map(StarId).collect();
        place(
            &rows(),
            &stars,
            &mut systems,
            &mut [],
            &mut artifacts,
            &mut fleets,
            [40, 60],
            &mut rng,
        );
        assert!(fleets.ships.is_empty());
        assert_eq!(artifacts, Antarans::default());
        assert_eq!(rng, before);
    }

    pub(crate) fn task_force(owner: u32, star: u32) -> TaskForce {
        TaskForce {
            id: TaskForceId(0),
            owner: EmpireId(owner),
            name: String::new(),
            mission: 0,
            size: 0,
            stealth: 0,
            star: StarId(star),
            rings: Rings::default(),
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
        }
    }

    #[test]
    fn a_found_guardian_with_no_ship_or_troops_is_freed() {
        let (mut systems, _, mut fleets, _) = guarded();
        // Not found yet: nothing, ships or not.
        fleets.ships[0].gone = true;
        assert!(freed(&mut systems, &fleets).is_empty());
        for s in systems.iter_mut().flatten() {
            for sp in &mut s.planets[0].specials {
                sp.flags[0] = 1;
            }
        }
        // Only the system whose ship is gone.
        let k = guardian(&systems[0]).0;
        let out = freed(&mut systems, &fleets);
        assert_eq!(
            out,
            vec![Freed {
                star: StarId(0),
                orbit: 1,
                artifact: k
            }]
        );
        assert_eq!(guardian(&systems[0]).0, 0xff);
        // Troops on the planet hold it.
        fleets.ships[1].gone = true;
        systems[2].as_mut().unwrap().planets[0]
            .troops
            .push(crate::ground::GroundForce {
                empire: GUARDIAN,
                units: vec![Default::default()],
                breaking: false,
                kind: 0,
                formed: None,
                fought: false,
                name: String::new(),
            });
        let out = freed(&mut systems, &fleets);
        assert!(out.iter().all(|f| f.star != StarId(2)));
    }

    #[test]
    fn those_present_are_the_empires_with_task_forces_there() {
        let mut fleets = Fleets {
            task_forces: vec![
                task_force(3, 4),
                task_force(1, 4),
                task_force(3, 4),
                task_force(2, 5),
                task_force(32, 4),
            ]
            .into(),
            ..Fleets::default()
        };
        let mut on_lane = task_force(5, 4);
        on_lane.disbanded = true;
        fleets.task_forces.push(on_lane);
        assert_eq!(present(&fleets, StarId(4)), vec![EmpireId(1), EmpireId(3)]);
    }
}
