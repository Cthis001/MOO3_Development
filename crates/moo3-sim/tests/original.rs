//! The map built from the original's own saves (plan 7.5). Needs the
//! install (`MOO3_INSTALL_DIR`) and its saves, or those under
//! `MOO3_COMPARE_DIR` when that is set; checks structure only.

#![allow(clippy::unwrap_used)]

mod common;

use moo3_data::gam::Save;
use moo3_sim::galaxy::StarKind;

fn saves() -> Vec<std::path::PathBuf> {
    let Ok(dir) = std::env::var("MOO3_INSTALL_DIR") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut dirs = match std::env::var("MOO3_COMPARE_DIR") {
        Ok(other) => vec![other.into()],
        Err(_) => vec![std::path::Path::new(&dir).join("SaveGameFiles")],
    };
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("gam")) {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

#[test]
fn the_map_comes_from_the_save() {
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let races = moo3_sim::RaceRules::new(&rules, 2);
    let weapons = moo3_sim::combat::WeaponRow::from_table(&rules.combat.weapons);
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.to_string_lossy();
        let save = Save::parse(&file, &data).unwrap();
        let g = save.galaxy(&file).unwrap();
        let players = save.players(&file).unwrap();
        let orion = moo3_sim::original::new_orions_star(&players);
        assert!(orion.is_some(), "{file}");
        let m = moo3_sim::original::galaxy(&g, orion);
        assert_eq!(m.stars.len(), g.stars.len(), "{file}");
        // The map's settings, for the dust: the fourth is the percent
        // sprinkled (`0x409400`).
        assert_eq!(m.settings, g.settings, "{file}");
        assert_eq!(g.settings[0] as usize, g.stars.len(), "{file}");
        assert_eq!(g.settings[3], 100 - g.settings[1] - g.settings[2], "{file}");
        assert_eq!(m.systems.len(), m.stars.len());
        assert_eq!(m.names.len(), m.stars.len());
        let n = m.stars.len() as u32;
        // Every lane joins two stars of the map, and no two are the same.
        for l in m.lanes.iter().chain(&m.offroad) {
            assert!(l.from.0 < n && l.to.0 < n && l.from != l.to, "{file}");
        }
        let mut ends: Vec<_> = m
            .lanes
            .iter()
            .map(|l| (l.from.min(l.to), l.from.max(l.to)))
            .collect();
        let before = ends.len();
        ends.sort();
        ends.dedup();
        assert_eq!(ends.len(), before, "{file}");
        assert!(!m.lanes.is_empty());
        // Each nebula sits where its record says, and the star there
        // names it at `+0x20` (-1 for none). The home system swap
        // (`0x40ff40`) moves the star object, and with it that byte, but
        // not the record: so a swapped home star may name a nebula drawn
        // at the star it came from, whose own byte is then -1.
        assert_eq!(m.nebulae.len(), g.entries.len(), "{file}");
        for (k, e) in g.entries.iter().enumerate() {
            let at = usize::from(e.field_00[1]);
            let named = g.stars.iter().position(|s| usize::from(s.field_20) == k);
            assert!(named.is_some(), "{file}: nebula {k}");
            if named != Some(at) {
                assert_eq!(g.stars[at].field_20, 0xff, "{file}: nebula {k}");
            }
        }
        // Every special the save holds comes in, region by region and
        // planet by planet, with its name.
        let saved: usize = g
            .stars
            .iter()
            .flat_map(|s| &s.planets)
            .map(|p| p.specials.len() + p.regions.iter().map(|r| r.specials.len()).sum::<usize>())
            .sum();
        let planets = || m.systems.iter().flatten().flat_map(|s| &s.planets);
        let specials: Vec<_> = planets()
            .flat_map(|p| {
                p.specials
                    .iter()
                    .chain(p.body.regions.iter().flat_map(|r| &r.specials))
            })
            .collect();
        assert_eq!(specials.len(), saved, "{file}");
        assert!(!specials.is_empty(), "{file}");
        // Names such as `spVolc`; the guardians' are padded in front,
        // and a splinter colony the game makes later has none.
        let named = |s: &&moo3_sim::specials::Special| {
            let n = s.name.to_string();
            let n = n.trim_matches([' ', '\0']);
            n.is_empty() || n.starts_with("sp")
        };
        assert!(specials.iter().all(&named), "{file}",);
        assert!(planets().all(|p| p
            .body
            .regions
            .iter()
            .map(|r| r.specials.len())
            .sum::<usize>()
            <= 2));
        for (star, system) in m.stars.iter().zip(&m.systems) {
            assert_eq!(system.is_some(), star.kind == StarKind::Normal, "{file}");
            let Some(system) = system else { continue };
            assert!(!system.star.luminosity_class.is_empty());
            // Planets take orbits from the first usable one, in order.
            for (i, p) in system.planets.iter().enumerate() {
                assert_eq!(
                    usize::from(p.orbit),
                    usize::from(system.star.first_orbit) + i,
                    "{file}"
                );
                assert!((1..=12).contains(&p.body.size));
                assert_eq!(p.body.regions.len(), usize::from(p.body.size));
                assert!(p
                    .body
                    .regions
                    .iter()
                    .all(|r| r.terrain <= 3 && (-2..=2).contains(&r.ecosystem)));
                assert!(p.body.minerals <= 4 && p.body.gravity <= 4 && p.body.biodiversity <= 4);
                assert!((10..=120).contains(&p.body.atmosphere), "{file}");
            }
        }
        let header = save.header(&file).unwrap();
        let records = &save.small_sections(&file).unwrap().species;
        let mut map = m.clone();
        // Whom the New Orions mean to punish: nobody in any of the saves,
        // so mark the last player.
        let mut marked = players.clone();
        let last = header.players.last().unwrap().empire.clone();
        let slot = players.iter().find(|p| p.empire.name == last).unwrap().slot;
        let orions = marked.iter_mut().find(|p| p.slot == 0).unwrap();
        let ai = orions.empire.unit.ai.as_mut().unwrap();
        let military = ai.military.as_mut().unwrap();
        assert_eq!(military.smackdown, 0, "{file}");
        military.smackdown = slot;
        let e = moo3_sim::original::empires(&header, &marked, records, &g, &races, &mut m.clone());
        assert_eq!(e.empires[0].smackdown, e.of_slot(slot), "{file}");
        assert!(e.empires[0].smackdown.is_some(), "{file}");
        let mut e = moo3_sim::original::empires(&header, &players, records, &g, &races, &mut map);
        assert_eq!(e.empires[0].smackdown, None, "{file}");
        // The New Orions, then every player.
        assert_eq!(e.empires.len(), header.players.len() + 1, "{file}");
        assert_eq!(e.slots[0], 0);
        assert_eq!(e.empires[0].race, moo3_sim::empire::ELDER_RACE);
        let humans = e
            .empires
            .iter()
            .filter(|x| x.controller == moo3_sim::Controller::Human)
            .count();
        // One person, or two in the LAN game's saves.
        assert!((1..=2).contains(&humans), "{file}: {humans}");
        for x in &e.empires[1..] {
            // Every player's race is one of the playable races.
            assert!(races.race(x.race).is_some(), "{file}: {}", x.name);
            let home = x.home.unwrap();
            let held: Vec<_> = map.systems[home.0 as usize]
                .as_ref()
                .unwrap()
                .planets
                .iter()
                .filter(|p| p.owner == Some(x.id))
                .collect();
            // The capital is a planet it holds, with people on it.
            let capital = held.iter().find(|p| Some(p.orbit) == x.capital).unwrap();
            assert!(
                capital
                    .body
                    .regions
                    .iter()
                    .any(|r| r.population > moo3_core::Fixed::ZERO),
                "{file}: {}",
                x.name
            );
            assert!(x.budget_shares.iter().all(|&s| s <= 1000));
            assert!(usize::from(x.government) < moo3_sim::government::NAMES.len());
        }
        // Colonies' own figures: tax rates are shares, the queues name
        // their owner's designs.
        let mut colonies = 0;
        for p in map.systems.iter().flatten().flat_map(|y| &y.planets) {
            let Some(owner) = p.owner else { continue };
            assert!(p.tax_rate >= moo3_core::Fixed::ZERO && p.tax_rate <= moo3_core::Fixed::ONE);
            assert!(p.budget.shares.iter().all(|&v| v <= 1000));
            colonies += usize::from(!p.buildings.is_empty());
            let designs = players
                .iter()
                .find(|x| e.of_slot(x.slot) == Some(owner))
                .unwrap()
                .empire
                .designs
                .items
                .len();
            for q in p
                .ship_queue
                .iter()
                .chain(&p.planet_queue)
                .chain(&p.improvement_queue)
            {
                assert!(
                    usize::from(q.design) < designs && (1..=10).contains(&q.count),
                    "{file}"
                );
                assert!(q.progress >= 0 && q.cost >= 0, "{file}");
            }
        }
        assert!(colonies > 0, "{file}");
        // Designs, ships and task forces.
        let (fleets, _) =
            moo3_sim::original::fleets(&players, &g, &mut e, &weapons, &races).unwrap();
        let slots: usize = players
            .iter()
            .filter(|p| e.of_slot(p.slot).is_some())
            .map(|p| {
                let x = &p.empire;
                let held = x.places.items.len();
                let sectors: usize = x
                    .sectors
                    .iter()
                    .map(|(_, s)| {
                        s.systems
                            .iter()
                            .map(|(_, _, y)| y.places.items.len())
                            .sum::<usize>()
                            + s.ships
                                .items
                                .iter()
                                .map(|(_, f)| {
                                    f.group.places.iter().map(|r| r.items.len()).sum::<usize>()
                                })
                                .sum::<usize>()
                    })
                    .sum();
                // Those away on Antaran expeditions are on their own list.
                let away: usize = x
                    .groups
                    .items
                    .iter()
                    .flat_map(|(_, g)| &g.group.places)
                    .map(|r| r.items.len())
                    .sum();
                held + sectors + away
            })
            .sum();
        // And the orbitals, kept with their planets.
        let orbitals = g
            .stars
            .iter()
            .flat_map(|s| &s.planets)
            .flat_map(|p| &p.used_slots)
            .filter(|(_, slot)| e.of_slot(slot.field_04).is_some())
            .count();
        assert_eq!(fleets.ships.len(), slots + orbitals, "{file}");
        for x in &e.empires {
            assert!(!x.designs.is_empty(), "{file}: {}", x.name);
        }
        for s in &fleets.ships {
            let owner = &e.empires[s.owner.0 as usize];
            assert!(usize::from(s.design) < owner.designs.len());
            assert!((s.star.0 as usize) < map.stars.len());
        }
        for t in &fleets.task_forces {
            assert!(!t.rings.is_empty(), "{file}: {}", t.name);
            assert!(!t.name.is_empty());
            for id in t
                .rings
                .core
                .iter()
                .chain(&t.rings.escorts)
                .chain(&t.rings.pickets)
            {
                let s = &fleets.ships[id.0 as usize];
                assert_eq!(
                    (s.task_force, s.owner, s.star),
                    (Some(t.id), t.owner, t.star)
                );
            }
            if let Some(leg) = &t.travel {
                assert!(
                    leg.progress <= leg.total && leg.to != t.star,
                    "{file}: {}",
                    t.name
                );
                // The lane joins the star it left and the one it is heading for.
                let (a, b) = (t.star.min(leg.to), t.star.max(leg.to));
                assert!(
                    map.lanes
                        .iter()
                        .any(|l| (l.from.min(l.to), l.from.max(l.to)) == (a, b)),
                    "{file}: {}",
                    t.name
                );
            }
            if let Some((star, orbit)) = t.colonize {
                let system = map.systems[star.0 as usize].as_ref().unwrap();
                assert!(
                    system.planets.iter().any(|p| p.orbit == orbit),
                    "{file}: {}",
                    t.name
                );
            }
            assert!(t.route.iter().all(|s| (s.0 as usize) < map.stars.len()));
        }
        // Research: every school, field and technology is found by id.
        let tech = save.technology(&file).unwrap();
        let rr = &races.research;
        for a in &rr.applications {
            let n = tech
                .applications
                .iter()
                .filter(|t| moo3_sim::original::names(&t.tags[0], &a.id))
                .count();
            assert_eq!(n, 1, "{}", a.id);
        }
        for (x, &slot) in e.empires.iter().zip(&e.slots) {
            let own = &tech.research[usize::from(slot)];
            assert!(rr.schools.iter().all(|s| own
                .areas
                .iter()
                .any(|a| moo3_sim::original::names(&a.tag, &s.id))));
            // Every saved field is one of the rules', and none is the Antaran
            // one, which no empire ever has.
            assert!(own.fields.iter().all(|g| rr
                .fields
                .iter()
                .any(|f| f.held() && moo3_sim::original::names(&g.tag, &f.id))));
            let r = moo3_sim::original::research(&tech, slot, rr);
            let projects = r.apps.iter().filter(|a| a.project.is_some()).count();
            let saved = own.progress.iter().filter(|p| p.field_04 == slot).count();
            assert_eq!(projects, saved, "{file}: {}", x.name);
            assert!(r.fields.iter().all(|f| f.level >= 1 && f.points <= f.cost));
            // Every empire knows something; what it knows gives it something.
            let known = r
                .apps
                .iter()
                .filter(|a| a.project.is_some_and(|p| p.state == 3))
                .count();
            assert!(known > 0 && !r.effects.0.is_empty(), "{file}: {}", x.name);
        }
        // Each planet an empire's system names by orbit is on the map.
        for player in &players {
            for (_, sector) in &player.empire.sectors {
                for (_, star, system) in &sector.systems {
                    let planets = &m.systems[usize::from(*star)].as_ref().unwrap().planets;
                    for (orbit, _) in &system.planets {
                        assert!(planets.iter().any(|p| p.orbit == *orbit), "{file}");
                    }
                }
            }
        }
    }
}

/// A game loaded from each save plays on: two builds agree, and turns run.
#[test]
fn a_save_plays_on() {
    use std::sync::Arc;
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.display().to_string();
        let a = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
        let b = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
        assert_eq!(a.state_hash().full, b.state_hash().full, "{file}");
        let save = Save::parse(&file, &data).unwrap();
        let turn = save.small_sections(&file).unwrap().game.turn;
        assert_eq!(a.turn + 1, u32::from(turn), "{file}");
        assert!(a.senate.seats.contains(&moo3_sim::senate::seat::ORION));
        // Saved spies are the office's own, in a known status, and work
        // abroad when they have a target.
        for (i, o) in a.spies.offices.iter().enumerate().take(a.empires.len()) {
            for s in o.spies.iter().flatten() {
                assert_eq!(s.owner.0 as usize, i, "{file}");
                assert!(matches!(s.status, 0 | 2 | 3 | 4), "{file}");
                assert_ne!(s.target, Some(s.owner), "{file}");
            }
            assert!(o.queue.iter().flatten().all(|r| r.left <= r.time), "{file}");
        }
        // Every saved ground force is on a planet or aboard a task force,
        // with all its units.
        let players = save.players(&file).unwrap();
        let saved: usize = players
            .iter()
            .flat_map(|p| &p.empire.sectors)
            .flat_map(|(_, s)| &s.task_forces.items)
            .map(|(_, f)| f.members.items.len())
            .sum();
        let landed: usize = a
            .galaxy
            .systems
            .iter()
            .flatten()
            .flat_map(|s| &s.planets)
            .flat_map(|p| &p.troops)
            .chain(a.fleets.task_forces.iter().flat_map(|t| &t.troops))
            .map(|f| f.units.len())
            .sum();
        assert_eq!(landed, saved, "{file}");
        // The game's difficulty is the save's, whatever the rules asked.
        let difficulty = save.header(&file).unwrap().settings[4];
        assert_eq!(
            a.races.as_ref().map(|r| r.difficulty as i32),
            Some(difficulty),
            "{file}"
        );
        // Relations carry the save's figures: every side has seen the stance
        // its military last noted, which may not be today's, and each border
        // policy is one the AI sets.
        let small = save.small_sections(&file).unwrap();
        // The Colonization policy is the save's, for the person only.
        let policy = small.no_sync.colonization;
        assert!(matches!(policy, Some(0 | 1)), "{file}");
        for e in &a.empires {
            let person = e.controller == moo3_sim::Controller::Human;
            assert_eq!(e.auto_colonize, person && policy == Some(1), "{file}");
        }
        let kept = small
            .relations
            .iter()
            .filter(|r| r.between.0 != 32 && r.between.1 != 32)
            .count();
        assert!(a.diplomacy.relations.len() >= kept, "{file}");
        for r in &a.diplomacy.relations {
            let (one, two) = r.empires;
            for (side, own, other) in [(&r.sides[0], one, two), (&r.sides[1], two, one)] {
                // Two people in a network game may share a name; those are
                // left out.
                let player = |id| {
                    let name = &a.empire(id).unwrap().name;
                    let mut named = players.iter().filter(|p| p.empire.name.trim_end() == name);
                    named.next().filter(|_| named.next().is_none())
                };
                if let (Some(own), Some(other)) = (player(own), player(other)) {
                    let ai = own.empire.unit.ai.as_ref();
                    let military = ai.and_then(|ai| ai.military.as_ref());
                    let seen = military.map_or(i32::from(r.stance.code()), |m| {
                        m.field_b[usize::from(other.slot)] as i32
                    });
                    // A person's advisers look again as the turn opens.
                    let person = a.empires.iter().any(|e| {
                        e.controller == moo3_sim::Controller::Human
                            && e.name == own.empire.name.trim_end()
                    });
                    let seen = if person {
                        i32::from(r.stance.code())
                    } else {
                        seen
                    };
                    assert_eq!(i32::from(side.seen_stance), seen, "{file}");
                }
                assert!(side.border_policy <= 3, "{file}");
            }
        }
        // Every queue entry loads: ships, areas, buildings and troops (the
        // governors may add more as the first turn opens).
        let g = save.galaxy(&file).unwrap();
        let entries: usize = g
            .stars
            .iter()
            .flat_map(|s| &s.planets)
            .filter_map(|p| p.colony.as_ref())
            .flat_map(|c| &c.markets)
            .map(|m| m.entries.len())
            .sum();
        let queued: usize = a
            .galaxy
            .systems
            .iter()
            .flatten()
            .flat_map(|s| &s.planets)
            .map(|p| p.ship_queue.len() + p.planet_queue.len() + p.improvement_queue.len())
            .sum();
        assert!(queued >= entries, "{file}: {queued} of {entries}");
        let saved_tech = g
            .stars
            .iter()
            .flat_map(|s| &s.planets)
            .filter_map(|p| p.colony.as_ref())
            .flat_map(|c| &c.markets)
            .flat_map(|m| &m.entries)
            .filter(|e| e.tag >> 32 > 2)
            .count();
        let loaded_tech = a
            .galaxy
            .systems
            .iter()
            .flatten()
            .flat_map(|s| &s.planets)
            .flat_map(|p| {
                p.ship_queue
                    .iter()
                    .chain(&p.planet_queue)
                    .chain(&p.improvement_queue)
            })
            .filter(|i| i.troop || i.building.is_some())
            .count();
        assert!(
            loaded_tech >= saved_tech,
            "{file}: {loaded_tech} of {saved_tech}"
        );
        // Each colony keeps last turn's figures, so the first turn's
        // advisers plan from them: the planets' gross products add up to
        // their empire's.
        for p in save.players(&file).unwrap().iter().filter(|p| p.slot < 32) {
            let Some(e) = a.empires.iter().find(|e| e.name == p.empire.name) else {
                continue;
            };
            let gross: i64 = a
                .galaxy
                .systems
                .iter()
                .flatten()
                .flat_map(|s| &s.planets)
                .filter(|q| q.owner == Some(e.id))
                .map(|q| q.economy.gross_product)
                .sum();
            assert_eq!(
                gross,
                i64::from(p.empire.unit.field_30[1] as i32),
                "{file}: {}",
                e.name
            );
        }
        // The computers' intelligence budgets are the save's budget item
        // 8. A person's advisers set theirs again as the turn opens, to
        // their spies' upkeep (and a game the original auto-played saves
        // a computer's figure for the person).
        let players = save.players(&file).unwrap();
        for e in &a.empires {
            if e.controller == moo3_sim::Controller::Human {
                continue;
            }
            let named = |p: &&moo3_data::gam::players::Player| {
                p.slot < 32 && p.empire.name.trim() == e.name.trim()
            };
            let p = players.iter().find(named).unwrap();
            let loaded = a.spies.office(e.id).map_or(0, |o| o.budget);
            let saved = i64::from(p.empire.budget_items[8]);
            assert_eq!(loaded, saved, "{file}: {}", e.name);
        }
        // Leaders come from the save: every empire has its ruler and
        // deputy before any turn runs, and its entourage leaders are rows
        // of the rules' list that the history says it hired.
        let n = a.races.as_ref().map_or(0, |r| r.leaders.entourage.len());
        for e in &a.empires {
            assert!(
                e.ruler.is_some() && e.deputy.is_some(),
                "{file}: {}",
                e.name
            );
            for l in e.entourage.iter().flatten() {
                let i = usize::from(l.leader);
                assert!(i < n, "{file}");
                assert_ne!(a.hired.0[i] & (1 << e.id.0), 0, "{file}: {}", e.name);
            }
        }
        // Every other job holds a plain leader, the one the port would
        // make for the empire as it stands.
        let races = a.races.as_ref().unwrap();
        for e in a.empires.iter().filter(|e| e.alive) {
            let Some(info) = races.race_for(e.id, e.race) else {
                continue;
            };
            let mut made = moo3_sim::leaders::Jobs::default();
            made.fill(&races.leaders, |job| moo3_sim::leaders::Context {
                job,
                species: usize::try_from(info.race.species).unwrap_or(0),
                government: usize::from(e.government),
                oppression: usize::try_from(e.oppression.clamp(0, 10)).unwrap_or(0),
            });
            let all = |j: &moo3_sim::leaders::Jobs| {
                j.ministries
                    .iter()
                    .chain(&j.office)
                    .chain(&j.military)
                    .chain(std::iter::once(&j.territorial))
                    .copied()
                    .collect::<Vec<_>>()
            };
            for (saved, port) in all(&e.jobs).into_iter().zip(all(&made)) {
                assert!(saved.is_some(), "{file}: {}", e.name);
                assert_eq!(saved, port, "{file}: {}", e.name);
            }
        }
        let mut s = a;
        for _ in 0..2 {
            s.advance_turn();
        }
        assert_eq!(s.turn + 1, u32::from(turn) + 2);
        assert!(s.empires.iter().skip(1).any(|e| e.alive), "{file}");
    }
}

/// The turn-200 KLACKON save of the install, if it has one.
fn turn_200() -> Option<moo3_sim::GameState> {
    let saves = saves();
    let Some(path) = saves
        .iter()
        .find(|p| p.file_name().unwrap().to_string_lossy() == "KLACKON  Turn 0200.gam")
    else {
        eprintln!("skipped: no turn-200 KLACKON save in the install");
        return None;
    };
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(std::sync::Arc::new(moo3_sim::FleetRules::new(
            &rules, &designs,
        ))),
        ..Default::default()
    };
    let data = std::fs::read(path).unwrap();
    Some(moo3_sim::GameState::from_original(&data, "turn 200", &config).unwrap())
}

/// The turn-200 save opens with the original's research points expected
/// next turn, 7,931: its governors then set the spending shares the
/// original's do (Achird VI offers no area it has no place for, and
/// Bleoberis I, not its system's main planet, no System University).
#[test]
fn turn_200_expects_the_originals_research() {
    let Some(state) = turn_200() else {
        return;
    };
    let me = state.empires.iter().find(|e| e.name == "KLACKON").unwrap();
    let share = |star: &str, orbit: u8| {
        let at = state.galaxy.names.iter().position(|n| n == star).unwrap();
        let system = state.galaxy.systems[at].as_ref().unwrap();
        let p = system.planets.iter().find(|p| p.orbit == orbit).unwrap();
        p.budget.shares[moo3_sim::spending::RESEARCH]
    };
    assert_eq!((share("Achird", 6), share("Bleoberis", 1)), (4, 11));
    let next = moo3_sim::spending::research_estimate(&state, me.id);
    assert_eq!(next, 7931);
    // With money for additional research, a game of version 1.3 says what
    // the turn brings more nearly: no more than what the original says.
    let id = me.id;
    let mut state = state;
    let extra = moo3_sim::empire::ADDITIONAL_RESEARCH;
    let mut far = [0; 2];
    for money in [0, 2_000, 10_000, 40_000] {
        let e = state.empires.iter_mut().find(|e| e.id == id).unwrap();
        e.budget_items[extra] = money;
        let said = moo3_sim::Edition::ALL.map(|edition| {
            state.edition = edition;
            moo3_sim::spending::research_estimate(&state, id)
        });
        state.edition = moo3_sim::Edition::Original;
        let mut played = state.clone();
        played.advance(&[]);
        let brought = played.empire(id).unwrap().research;
        println!("{money} AU: said {said:?}, the turn brought {brought}");
        assert!(said[1] <= said[0], "{said:?}");
        for (sum, said) in far.iter_mut().zip(said) {
            *sum += (said - brought).abs();
        }
    }
    assert!(far[1] < far[0], "{far:?}");
}

/// Voross IV given to the Devin on the turn-200 save, against the
/// original's own saves of turns 201 and 202 after the same order (three
/// runs, the same figures): what the taker's side of the relation holds.
/// The planet keeps the turn it was settled and no mark, as in all ten
/// gifts in the kept saves. The later turns are only printed, for there the
/// dice decide.
#[test]
fn a_given_planet_changes_the_takers_view_as_the_originals() {
    use moo3_sim::command::{Command, CommandBuffer, Issuer};
    use moo3_sim::exchange::Goods;
    let Some(mut state) = turn_200() else {
        return;
    };
    let id = |name: &str| state.empires.iter().find(|e| e.name == name).unwrap().id;
    let me = id("KLACKON");
    let names: Vec<_> = state.empires.iter().map(|e| e.name.clone()).collect();
    let devin = state
        .empires
        .iter()
        .find(|e| e.name.to_lowercase().contains("devin"))
        .unwrap_or_else(|| panic!("{names:?}"))
        .id;
    let star = state
        .galaxy
        .names
        .iter()
        .position(|n| n == "Voross")
        .unwrap();
    let gift = Command::SendOffer {
        to: devin,
        kind: moo3_sim::diplomacy::GIFT,
        emphasis: 3,
        gives: vec![Goods::Planet {
            star: moo3_core::StarId(star as u32),
            orbit: 4,
        }],
        asks: Vec::new(),
    };
    for turn in 201..=204 {
        let mut orders = CommandBuffer::new(Issuer::Empire(me), state.turn);
        if turn == 201 {
            orders.push(gift.clone());
        }
        let gross = |s: &moo3_sim::GameState| -> i64 {
            let planets = s.galaxy.systems.iter().flatten().flat_map(|x| &x.planets);
            planets
                .filter(|p| p.owner == Some(devin))
                .map(|p| p.economy.gross_product)
                .sum()
        };
        let before = gross(&state);
        state.advance(&[orders]);
        let system = state.galaxy.systems[star].as_ref().unwrap();
        let given = system.planets.iter().find(|p| p.orbit == 4).unwrap();
        let marks = (given.standing.acquired, given.standing.conquered);
        // Sent on turn 200, it is still the giver's in the original's save
        // of turn 201 and the taker's in that of 202.
        let owner = if turn == 201 { me } else { devin };
        assert_eq!((given.owner, given.standing.since), (Some(owner), 39));
        assert_eq!(marks, (false, false));
        println!(
            "turn {turn}: taker's gross product {before} to {}",
            gross(&state)
        );
        let r = state.diplomacy.relation(me, devin).unwrap();
        let (mine, theirs) = (r.side(me).unwrap(), r.side(devin).unwrap());
        for m in &theirs.read {
            println!("turn {turn}: read {} worth {:?}", m.kind, m.items[0]);
        }
        println!(
            "turn {turn}: {:?} relation {}, casus belli {} {}, CRLarges {} {}, BaseCore {} {}, goodwill {} {}",
            r.stance,
            r.relation,
            mine.casus_belli,
            theirs.casus_belli,
            mine.reactions[5],
            theirs.reactions[5],
            mine.base_core,
            theirs.base_core,
            theirs.planet_goodwill,
            theirs.planet_goodwill_turns,
        );
        if turn > 202 {
            continue;
        }
        assert!(mine.casus_belli > 0);
        assert_eq!(theirs.casus_belli, -200);
        // -664, then 10 back a turn. It follows the planet's product and
        // the taker's, which are within 1% of the original's.
        let large = theirs.reactions[5] - 10 * (turn - 201);
        assert!((large + 664).abs() <= 6, "{large}");
        let now = (theirs.base_core, theirs.planet_goodwill);
        if turn == 201 {
            assert_eq!(r.relation, 200);
            assert_eq!(mine.reactions[5], 0);
            assert_eq!(now, (-6, 0));
        } else {
            // Now and then the dice have the Devin declare war this turn,
            // which lowers it.
            if r.stance != moo3_sim::diplomacy::Stance::War {
                assert_eq!(now.0, 3);
            }
            assert_eq!(now.1, 9);
            assert_eq!(theirs.planet_goodwill_turns, 1);
        }
    }
}

/// A system seat stands on its system's main planet, which the saves name
/// as the one the system's tax goes to: finishing the seat moves it there
/// (`0x6a26e0`).
#[test]
fn seats_stand_on_the_main_planet() {
    use moo3_sim::planet_buildings::{has, Rank, SYSTEM_SEAT};
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(std::sync::Arc::new(moo3_sim::FleetRules::new(
            &rules, &designs,
        ))),
        ..Default::default()
    };
    let (mut seats, mut on_main) = (0, 0);
    for path in saves {
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let data = std::fs::read(&path).unwrap();
        let state = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
        for (star, system) in state.galaxy.systems.iter().enumerate() {
            for p in system.iter().flat_map(|s| &s.planets) {
                let Some(owner) = p.owner.filter(|_| has(p, SYSTEM_SEAT)) else {
                    continue;
                };
                seats += 1;
                if Rank::of(&state, owner, star, p.orbit).main {
                    on_main += 1;
                } else {
                    println!("{file}: star {star} orbit {}", p.orbit);
                }
            }
        }
    }
    println!("{on_main} of {seats} system seats");
    assert!(seats > 0);
    assert_eq!(on_main, seats);
}

/// Designs keep their obsolete mark (`+0xba`). In every save past the
/// opening the starting Scout Ship is one its empire has replaced, as the
/// original's FLEETS tab shows it (cthis's turn 26, the turn-200 save).
#[test]
fn saved_designs_keep_their_obsolete_mark() {
    let Some(state) = turn_200() else {
        return;
    };
    let e = state.empires.iter().find(|e| e.name == "KLACKON").unwrap();
    let mark = |name: &str| e.designs.iter().find(|d| d.name == name).unwrap().obsolete;
    assert!(mark("Scout Ship"));
    let newest = e.designs.last().unwrap();
    assert!(!newest.obsolete, "{}", newest.name);
}

/// Achird I's build lists in the original on the turn-200 save: the
/// Automated Assembly Module among the military queue's units and ships,
/// and nothing but the Imperial Seat of Government for the planetary one.
#[test]
fn a_planets_queues_offer_what_the_originals_did() {
    use moo3_sim::planet_buildings::Queue;
    let Some(state) = turn_200() else {
        return;
    };
    let me = state
        .empires
        .iter()
        .find(|e| e.name == "KLACKON")
        .unwrap()
        .id;
    let star = state
        .galaxy
        .names
        .iter()
        .position(|n| n == "Achird")
        .unwrap();
    let system = state.galaxy.systems[star].as_ref().unwrap();
    let p = &system.planets[0];
    assert_eq!(p.owner, Some(me));
    let offers = |queue| {
        let tags = state.building_offers(me, star, p, queue);
        tags.iter().map(|t| t.to_string()).collect::<Vec<_>>()
    };
    assert_eq!(offers(Queue::Military), ["AutoAssm"]);
    assert_eq!(offers(Queue::Planetary), ["ImpeSeat"]);
}

/// A saved task force keeps its heading: one between stars is going to
/// the star its position names, from the star it last left (`+0x2a`),
/// and one at a star is not sent back to where it came from, unless it
/// got away from a battle there (`+0x2c`, set by `0x639770`): that one is
/// blocked, and its way back is the star it last left.
#[test]
fn saved_task_forces_keep_their_heading() {
    use moo3_core::StarId;
    use moo3_data::gam::players::Position;
    use std::sync::Arc;
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let mut moving = 0;
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.display().to_string();
        let state = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
        let save = Save::parse(&file, &data).unwrap();
        let star = |s: u16| StarId(u32::from(s));
        for p in &save.players(&file).unwrap() {
            for (_, sector) in &p.empire.sectors {
                for (_, f) in &sector.ships.items {
                    let last = (f.field_e[1] != u16::MAX).then(|| star(f.field_e[1]));
                    match &f.position {
                        Position::Lane { ends, field_08, .. } => {
                            moving += 1;
                            // The star it left is the lane's other end.
                            let other = if ends.0 == *field_08 { ends.1 } else { ends.0 };
                            assert_eq!(last, Some(star(other)), "{file}");
                            // With no more stops, it is going where its
                            // order sends it.
                            if f.field_b.is_empty() && f.field_d[0] != u8::MAX {
                                assert_eq!(u16::from(f.field_d[0]), *field_08, "{file}");
                            }
                            assert!(
                                state.fleets.task_forces.iter().any(|t| {
                                    t.star == star(other)
                                        && t.last_star == last
                                        && t.travel.is_some_and(|l| l.to == star(*field_08))
                                }),
                                "{file}: lane {ends:?} to {field_08}"
                            );
                        }
                        Position::System { star: at } => {
                            assert!(
                                state.fleets.task_forces.iter().any(|t| {
                                    t.star == star(*at)
                                        && t.travel.is_none()
                                        && t.last_star == last
                                        && t.name == f.group.name
                                        && t.blocked == (f.field_f != 0)
                                        && last.map_or(true, |l| {
                                            t.blocked || t.route.first() != Some(&l)
                                        })
                                }),
                                "{file}: at {at}"
                            );
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    if moving == 0 {
        eprintln!("skipped a check: no save has a task force between stars");
    }
}

/// Saved troops are aboard the task force the save names, also behind an
/// empire that has an Antaran expedition out: expeditions are in the
/// port's list but on no sector's.
#[test]
fn saved_troops_are_aboard_their_own_task_force() {
    use std::sync::Arc;
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let mut checked = 0;
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.display().to_string();
        let state = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
        let save = Save::parse(&file, &data).unwrap();
        // Name, ships and units of every task force with troops aboard.
        let mut want = Vec::new();
        for p in &save.players(&file).unwrap() {
            // The Guardian's slot is no empire in the port.
            if p.slot >= 32 {
                continue;
            }
            for (_, sector) in &p.empire.sectors {
                for (i, f) in &sector.ships.items {
                    let units: usize = sector
                        .task_forces
                        .items
                        .iter()
                        .filter(|(_, g)| g.field_c != 0 && (g.field_d & 0xffff) as i32 == *i)
                        .map(|(_, g)| g.members.items.len())
                        .sum();
                    let ships: usize = f.group.places.iter().map(|r| r.items.len()).sum();
                    if units > 0 {
                        want.push((f.group.name.clone(), ships, units));
                    }
                }
            }
        }
        let mut have: Vec<_> = state
            .fleets
            .task_forces
            .iter()
            .filter(|t| t.troops.iter().any(|g| !g.units.is_empty()))
            .map(|t| {
                let units: usize = t.troops.iter().map(|g| g.units.len()).sum();
                (t.name.clone(), t.rings.len(), units)
            })
            .collect();
        want.sort();
        have.sort();
        assert_eq!(have, want, "{file}");
        checked += want.len();
    }
    if checked == 0 {
        eprintln!("skipped the check: no save has troops aboard a task force");
    }
}

/// Natives come in with the map: a region whose people are one of the
/// native species keeps them, on a planet nobody owns too. Where the
/// install has two saves of one game a turn apart, a turn played on the
/// first gives the native regions exactly the people the second has. In
/// a long game a few differ, on planets whose limit has changed: the
/// original may still use the one it kept (region `+0xa0`, not saved).
#[test]
fn saved_natives_come_in_and_grow_as_saved() {
    use moo3_sim::system::People;
    use std::sync::Arc;
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let mut loose = 0;
    let mut states = Vec::new();
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.display().to_string();
        let state = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
        let save = Save::parse(&file, &data).unwrap();
        let g = save.galaxy(&file).unwrap();
        // Each empire's own people number in the save (empire `+0x80`).
        let players = save.players(&file).unwrap();
        let own = |e: moo3_core::EmpireId| {
            let name = &state.empires[e.0 as usize].name;
            players
                .iter()
                .find(|p| &p.empire.name == name)
                .map(|p| p.empire.field_80)
        };
        for (star, system) in g.stars.iter().zip(&state.galaxy.systems) {
            let Some(system) = system else { continue };
            for (saved, planet) in star.planets.iter().zip(&system.planets) {
                for (r, region) in saved.regions.iter().zip(&planet.body.regions) {
                    let kind = People {
                        species: r.field_18[0],
                        race: r.field_18[1],
                    };
                    if r.field_10 > 0 && moo3_sim::specials::native(kind) {
                        assert_eq!(region.others(), Some(kind), "{file}");
                        assert_eq!(region.population.raw(), r.field_10, "{file}");
                    } else if r.field_10 > 0 && planet.owner.is_none() {
                        // An empire's people on a planet that is not its
                        // own yet.
                        let who = region.others().unwrap();
                        assert_eq!(who.species, kind.species, "{file}");
                        assert!(region.holder.is_some(), "{file}");
                        assert_eq!(region.population.raw(), r.field_10, "{file}");
                        loose += 1;
                    } else if r.field_10 > 0
                        && planet
                            .owner
                            .and_then(own)
                            .is_some_and(|o| o[..] != r.field_18[..2])
                    {
                        // Another empire's people on a planet it does not
                        // hold: a mixed planet.
                        assert!(region.others().is_some(), "{file}");
                        assert_eq!(region.population.raw(), r.field_10, "{file}");
                    } else {
                        assert_eq!(region.others(), None, "{file}");
                    }
                }
            }
        }
        // The planets where the save says somebody came or left this turn.
        let mut moved = std::collections::BTreeSet::new();
        for (si, star) in g.stars.iter().enumerate() {
            for (pi, p) in star.planets.iter().enumerate() {
                let figures = p.colony.as_ref().map(|c| c.field_1d8);
                if figures.is_some_and(|f| f[1] != 0 || f[2] != 0) {
                    moved.insert((si, pi));
                }
            }
        }
        let dir = path.parent().map(std::path::Path::to_path_buf);
        states.push((dir, file, state, moved));
    }
    eprintln!("{loose} regions settled on planets nobody owns yet");
    // Natives only: an empire's people there also come and go by the
    // original's dice.
    let natives = |s: &moo3_sim::GameState| -> Vec<(usize, usize, usize, i64)> {
        let mut out = Vec::new();
        for (si, system) in s.galaxy.systems.iter().enumerate() {
            let Some(system) = system else { continue };
            for (pi, p) in system.planets.iter().enumerate() {
                if p.owner.is_some() || !p.event_effects.is_empty() {
                    continue;
                }
                for (ri, r) in p.body.regions.iter().enumerate() {
                    if r.others().is_some_and(moo3_sim::specials::native) {
                        out.push((si, pi, ri, r.population.raw()));
                    }
                }
            }
        }
        out
    };
    let (mut exact, mut compared) = (0, 0);
    for pair in states.windows(2) {
        let (dir, file, a, _) = &pair[0];
        let (next_dir, _, b, moved) = &pair[1];
        // One game, one turn on: the same map, and every empire one
        // more turn into its government.
        let later = a.empires.len() == b.empires.len()
            && a.empires
                .iter()
                .zip(&b.empires)
                .all(|(x, y)| y.government_turns == x.government_turns + 1);
        if dir != next_dir || a.galaxy.stars != b.galaxy.stars || !later {
            continue;
        }
        let mut played = a.clone();
        played.advance(&[]);
        let (ours, theirs) = (natives(&played), natives(b));
        for n in theirs.iter().filter(|n| !moved.contains(&(n.0, n.1))) {
            if let Some(o) = ours.iter().find(|o| (o.0, o.1, o.2) == (n.0, n.1, n.2)) {
                compared += 1;
                if o.3 == n.3 {
                    exact += 1;
                } else {
                    println!("{file}: {o:?} save {}", n.3);
                }
            }
        }
    }
    println!("{exact} of {compared} native regions");
    assert!(exact * 100 >= compared * 85, "{exact} of {compared}");
    if compared == 0 {
        eprintln!("skipped the growth check: no two saves a turn apart with natives");
    }
}

/// The install's `Population.txt` gives the migration tables: the shares
/// that may move are shares, and fuller regions come later.
/// In the original's own saves, a weapon modification is in an empire's tech
/// tree only with the weapon it changes (`0x55a720`).
#[test]
fn saved_trees_hold_no_modification_without_its_weapon() {
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let rules = moo3_sim::RaceRules::new(&rules, 1);
    let apps = &rules.research.applications;
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.to_string_lossy();
        let save = Save::parse(&file, &data).unwrap();
        let tech = save.technology(&file).unwrap();
        let trees = |id: &str| {
            let mut all = tech.applications.iter();
            all.find(|a| moo3_sim::original::names(&a.tags[0], id))
                .map_or(0, |a| a.field_1e8)
        };
        // The New Orions have everything.
        assert!(apps.iter().all(|a| trees(&a.id) & 1 != 0), "{file}");
        for m in apps.iter().filter(|a| a.class == "ShWepMod") {
            let Some(weapon) = m.weapon else {
                continue;
            };
            let weapons = apps
                .iter()
                .filter(|a| a.class == "ShWepSys" && a.weapon == Some(weapon));
            let with = weapons.fold(0, |bits, a| bits | trees(&a.id));
            assert_eq!(trees(&m.id) & !with & !1, 0, "{file}: {}", m.id);
        }
    }
}

/// Every row of the ground equipment tables comes from a technology, and
/// knowing more technologies never makes a unit weaker in strength.
#[test]
fn the_installs_technologies_arm_ground_units() {
    use moo3_data::rules::ground::stat;
    let Some(install) = moo3_data::install::Install::from_env() else {
        eprintln!("skipped: MOO3_INSTALL_DIR is not set");
        return;
    };
    let rules = install.unwrap().rules().unwrap().game_rules().unwrap();
    let rules = moo3_sim::homeworld::RaceRules::new(&rules, 1);
    type Row = fn(&moo3_sim::ground::Gear) -> usize;
    let tables: [(&str, Row); 4] = [
        ("Armor Level", |g| g.armor_level),
        ("Armor Material", |g| g.armor_material),
        ("Combat Shields", |g| g.shield),
        ("Weapons", |g| g.weapon),
    ];
    let units = moo3_sim::ground::UnitRows::default();
    for (name, row) in tables {
        let rows = rules.ground.table(name).unwrap().rows.len();
        let mut given: Vec<usize> = rules
            .research
            .applications
            .iter()
            .map(|a| row(&a.gear))
            .collect();
        given.sort_unstable();
        given.dedup();
        assert_eq!(given, (0..rows).collect::<Vec<_>>(), "{name}");
    }
    let best = rules
        .research
        .applications
        .iter()
        .fold(moo3_sim::ground::Gear::default(), |g, a| g.best(a.gear));
    for s in [stat::STRENGTH, stat::HITS, stat::ATTACK_STRENGTH] {
        let of = |g| moo3_sim::ground::base_stat(&rules.ground, &units, Some(g), s);
        assert!(of(&best) > of(&moo3_sim::ground::Gear::default()));
    }
}

#[test]
fn the_install_has_migration_tables() {
    let Some(install) = moo3_data::install::Install::from_env() else {
        eprintln!("skipped: MOO3_INSTALL_DIR is not set");
        return;
    };
    let rules = install.unwrap().rules().unwrap().game_rules().unwrap();
    let t = rules.migration.unwrap();
    let one = moo3_core::Fixed::ONE;
    let zero = moo3_core::Fixed::ZERO;
    assert!(t
        .moving
        .iter()
        .all(|&(full, share)| full > zero && share > zero && share <= one));
    assert!(t.moving.windows(2).all(|w| w[0].0 <= w[1].0));
    assert!(t.natural() > zero && t.natural() < t.overcrowded() && t.overcrowded() <= one);
    assert!(t.misc[4].iter().all(|&v| v > zero));
    assert!(t.stay.iter().all(|s| (0..=100).contains(s)));
    assert!(t.push.iter().any(|&p| p != 0));
    assert!(t.planet_pull.iter().any(|&p| p != 0));
    assert!(t.region_pull.iter().any(|&p| p != 0));
}

/// Settlers grow on the turn they land. Where the install has two saves
/// of one game a turn apart in which a planet was settled, and the port
/// lands its settlers in the same region, a turn played on the first
/// leaves the planet the people the second has, counting those the save
/// says migrated in and out: exactly in most, and within a hundredth in
/// two of the long games' landings, not explained yet.
#[test]
fn saved_colonies_grow_on_the_turn_they_land() {
    use moo3_core::Fixed;
    use std::sync::Arc;
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let mut states = Vec::new();
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.display().to_string();
        let state = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
        let g = Save::parse(&file, &data).unwrap().galaxy(&file).unwrap();
        states.push((
            path.parent().map(std::path::Path::to_path_buf),
            file,
            state,
            g,
        ));
    }
    let (mut exact, mut compared) = (0, 0);
    for pair in states.windows(2) {
        let (dir, file, a, _) = &pair[0];
        let (next_dir, _, b, saved) = &pair[1];
        let later = a.empires.len() == b.empires.len()
            && a.empires
                .iter()
                .zip(&b.empires)
                .all(|(x, y)| y.government_turns == x.government_turns + 1);
        if dir != next_dir || a.galaxy.stars != b.galaxy.stars || !later {
            continue;
        }
        // Nobody moves in the port's turn: the rolls would differ.
        let mut played = a.clone();
        Arc::make_mut(played.races.as_mut().unwrap()).migration = None;
        played.advance(&[]);
        for (si, star) in saved.stars.iter().enumerate() {
            let (Some(before), Some(ours)) = (&a.galaxy.systems[si], &played.galaxy.systems[si])
            else {
                continue;
            };
            for (pi, theirs) in star.planets.iter().enumerate() {
                let (was, now) = (&before.planets[pi], &ours.planets[pi]);
                if was.owner.is_some() || now.owner.is_none() || now.outpost.is_some() {
                    continue;
                }
                let settled = |pops: Vec<i64>| -> Vec<usize> {
                    (0..pops.len()).filter(|&i| pops[i] > 0).collect()
                };
                let here = settled(
                    now.body
                        .regions
                        .iter()
                        .map(|r| r.population.raw())
                        .collect(),
                );
                let there = settled(theirs.regions.iter().map(|r| r.field_10).collect());
                let Some(colony) = &theirs.colony else {
                    continue;
                };
                if here.len() != 1 || here != there {
                    continue;
                }
                let (came, left) = (colony.field_1d8[1], colony.field_1d8[2]);
                let people = now.body.regions[here[0]].population;
                let saved = Fixed::from_raw(theirs.regions[here[0]].field_10 + left - came);
                compared += 1;
                if people == saved {
                    exact += 1;
                } else {
                    println!("{file}: star {si} planet {pi}: {people:?} save {saved:?}");
                }
                let gap = (people.raw() - saved.raw()).abs();
                assert!(gap * 100 <= saved.raw(), "{file}: star {si} planet {pi}");
            }
        }
    }
    println!("{exact} of {compared} landings");
    assert!(exact * 2 >= compared, "{exact} of {compared}");
    if compared == 0 {
        eprintln!("skipped the check: no two saves a turn apart with a colony landing alike");
    }
}

/// Computer empires choose their migration targets as the original's do:
/// where the install has two saves of one game a turn apart, a turn
/// played on the first leaves the computer-owned planets with the target
/// marks the second has. In a late game a few planets are at the line
/// where migrants, who come by dice, decide.
#[test]
fn saved_migration_targets_follow_the_governors() {
    use std::sync::Arc;
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    let states: Vec<_> = saves
        .iter()
        .map(|path| {
            let data = std::fs::read(path).unwrap();
            let file = path.display().to_string();
            let state = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
            (path, file, state)
        })
        .collect();
    let (mut same, mut compared) = (0, 0);
    for pair in states.windows(2) {
        let (path, file, a) = &pair[0];
        let (next, _, b) = &pair[1];
        let later = a.empires.len() == b.empires.len()
            && a.empires
                .iter()
                .zip(&b.empires)
                .all(|(x, y)| y.government_turns == x.government_turns + 1);
        if path.parent() != next.parent() || a.galaxy.stars != b.galaxy.stars || !later {
            continue;
        }
        let mut played = a.clone();
        played.advance(&[]);
        for (si, (ours, theirs)) in played
            .galaxy
            .systems
            .iter()
            .zip(&b.galaxy.systems)
            .enumerate()
        {
            let (Some(ours), Some(theirs)) = (ours, theirs) else {
                continue;
            };
            for (o, t) in ours.planets.iter().zip(&theirs.planets) {
                let computer = o
                    .owner
                    .and_then(|id| b.empire(id))
                    .is_some_and(|e| e.controller == moo3_sim::Controller::Ai);
                if computer && o.owner == t.owner {
                    compared += 1;
                    if o.migration_targets == t.migration_targets {
                        same += 1;
                    } else {
                        println!("{file}: star {si} orbit {}", o.orbit);
                    }
                }
            }
        }
    }
    if compared == 0 {
        eprintln!("skipped the check: no two saves a turn apart");
    } else {
        println!("{same} of {compared} planets' marks");
        assert!(same * 100 >= compared * 99, "{same} of {compared}");
    }
}

/// The install's saves keep every spaceport's figures: its efficiency is
/// the table's base whatever the region is like, less only with too few
/// people for its jobs (`0x66f0a0`), local travel pays the table's rate on its worth, and the planet lists its ports together.
/// Where two saves are a turn apart, its worth is the first save's people
/// times the second's taxes.
#[test]
fn saved_spaceports_follow_the_rules() {
    use moo3_core::Fixed;
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(std::sync::Arc::new(moo3_sim::FleetRules::new(
            &rules, &designs,
        ))),
        ..Default::default()
    };
    let rates = moo3_sim::spaceports::Rates::new(&rules.dea);
    let mut ports = 0;
    let mut pairs = 0;
    let (mut alike, mut lists) = (0, 0);
    let mut before: Option<(&std::path::PathBuf, moo3_sim::GameState)> = None;
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.display().to_string();
        let save = moo3_data::gam::Save::parse(&file, &data).unwrap();
        let galaxy = save.galaxy(&file).unwrap();
        let turn = save.small_sections(&file).unwrap().game.turn;
        let state = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
        let last = before.take().filter(|(p, a)| {
            p.parent() == path.parent()
                && a.galaxy.stars == state.galaxy.stars
                && a.empires.len() == state.empires.len()
                && a.empires
                    .iter()
                    .zip(&state.empires)
                    .all(|(x, y)| y.government_turns == x.government_turns + 1)
        });
        let places = galaxy.stars.iter().enumerate().flat_map(|(i, s)| {
            let planets = s.planets.iter().enumerate();
            planets.map(move |(j, p)| (i, j, p))
        });
        for (star, index, planet) in places {
            let at = |s: &moo3_sim::GameState| {
                let system = s.galaxy.systems[star].as_ref();
                system.and_then(|s| s.planets.get(index).cloned())
            };
            let mut total = 0;
            for (r, region) in planet.regions.iter().enumerate() {
                for a in region.activities.iter().flatten().filter(|a| a.kind == 8) {
                    let worth = Fixed::from_raw(a.figures[0]);
                    let base = Fixed::from_int(rules.dea.base_capacity[7][1]);
                    let saved = Fixed::from_raw(a.figures[1]);
                    // Short of people, by those it had before they grew:
                    // only a pair of saves tells how many.
                    let most = rules.dea.population_req[7];
                    let short = base * most[0].checked_div(most[1]).unwrap();
                    assert!(saved == base || saved < short, "{file}: {saved:?}");
                    assert_eq!(a.figures[3], (worth * rates.commuter).raw(), "{file}");
                    total += a.figures[0];
                    ports += 1;
                    let Some((_, earlier)) = &last else { continue };
                    let (was, now) = (at(earlier).unwrap(), at(&state).unwrap());
                    let taxes = state.empire(now.owner.unwrap()).unwrap().taxes;
                    // The rate the turn was played with: a person's
                    // viceroys have moved theirs as the save opened.
                    let own = Fixed::from_raw(planet.colony.as_ref().unwrap().field_80);
                    let tax = own + taxes.system + taxes.empire;
                    let people = was.body.regions[r].population;
                    let efficiency = moo3_sim::spaceports::efficiency(&rules.dea, people);
                    assert_eq!(efficiency, saved, "{file}: star {star} region {r}");
                    let ours = moo3_sim::spaceports::worth(&rules.dea, people, tax);
                    assert_eq!(ours, worth, "{file}: star {star} region {r}");
                    pairs += 1;
                }
            }
            if total > 0 {
                let colony = planet.colony.as_ref().unwrap();
                let listed: i64 = colony.field_214[0].iter().map(|g| g.0).sum();
                // Making a game lists them twice. Late in a game many
                // planets with ports list none (the long game's turns 99
                // and 100), so only a list with entries is checked.
                let times = if turn == 1 { 2 } else { 1 };
                // A port without the staff for one unit of capacity is
                // not listed, so a planet may list fewer.
                if listed != 0 {
                    assert!(listed <= total * times, "{file}: star {star} {index}");
                    lists += 1;
                    alike += i32::from(listed == total * times);
                }
            }
        }
        before = Some((path, state));
    }
    println!("{alike} of {lists} planets list all their ports");
    assert!(alike * 10 >= lists * 9, "{alike} of {lists}");
    if ports == 0 || pairs == 0 {
        eprintln!("skipped a check: {ports} saved spaceports, {pairs} seen a turn apart");
    }
}

/// What a save holds carries on as it did in the original: in the first
/// turn's saves every planet starts at its empire's planet share of the
/// taxes, forced labourers come in, and where two saves are a turn apart,
/// a turn played on the first leaves the second's events under way, its
/// computer empires' tax rates, and the factor its colonies without a
/// government area work at.
#[test]
fn saved_events_rates_and_labourers_carry_on() {
    use moo3_core::Fixed;
    use moo3_sim::economy::{colony_factor, AreaKind};
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(std::sync::Arc::new(moo3_sim::FleetRules::new(
            &rules, &designs,
        ))),
        ..Default::default()
    };
    let people = |p: &moo3_sim::system::Planet| {
        let regions = p.body.regions.iter();
        regions.fold(Fixed::ZERO, |a, r| a + r.population)
    };
    let (mut first, mut events, mut rates, mut factors, mut units) = (0, 0, 0, 0, 0);
    let mut recruits = 0;
    let (mut same_factors, mut mines, mut same_mines) = (0, 0, 0);
    let mut before: Option<(&std::path::PathBuf, moo3_sim::GameState)> = None;
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.display().to_string();
        let save = Save::parse(&file, &data).unwrap();
        let galaxy = save.galaxy(&file).unwrap();
        let small = save.small_sections(&file).unwrap();
        let state = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
        assert_eq!(
            rules.events.turns_per_event(state.events.setting),
            i64::from(small.events.field_global),
            "{file}"
        );
        assert_eq!(state.events.active.len(), small.events.events.len());
        // A waiting unit's row is the rating of its empire's race. Late in
        // a game units are raised from the other peoples an empire holds,
        // natives too, with their rows (the long game's turn 90 has
        // `(9, 4)`, no empire's race), so only the early saves are checked.
        if small.game.turn < 30 {
            for e in &state.empires {
                let races = state.races.as_ref().unwrap();
                let own = races.race_for(e.id, e.race).map(|i| {
                    let rows = moo3_sim::ground::people_rows(&i, 0, false);
                    (rows.species, rows.race_trait)
                });
                for u in e.troop_pool.iter().flatten() {
                    assert_eq!(Some((u.rows.species, u.rows.race_trait)), own, "{file}");
                }
            }
        }
        for (star, system) in galaxy.stars.iter().zip(&state.galaxy.systems) {
            let Some(system) = system else { continue };
            for (saved, p) in star.planets.iter().zip(&system.planets) {
                if let Some(c) = &saved.colony {
                    assert_eq!(p.labourers.len(), c.population.iter().flatten().count());
                }
                let Some(e) = p.owner.and_then(|o| state.empire(o)) else {
                    continue;
                };
                if small.game.turn == 1 {
                    let own = saved.colony.as_ref().unwrap().field_80;
                    assert_eq!(own, e.taxes.planet.raw(), "{file}");
                    first += 1;
                }
            }
        }
        let last = before.take().filter(|(p, a)| {
            p.parent() == path.parent()
                && a.galaxy.stars == state.galaxy.stars
                && a.empires.len() == state.empires.len()
                && a.empires
                    .iter()
                    .zip(&state.empires)
                    .all(|(x, y)| y.government_turns == x.government_turns + 1)
        });
        if let Some((_, earlier)) = last {
            let mut played = earlier.clone();
            played.advance(&[]);
            for e in state.events.active.iter().filter(|e| !e.first) {
                assert!(played.events.active.contains(e), "{file}: {e:?}");
                events += 1;
            }
            // A unit made this turn, in a place that was empty, trained once
            // in the save and in ours (one back from a force waits).
            for ((was, o), t) in earlier
                .empires
                .iter()
                .zip(&played.empires)
                .zip(&state.empires)
            {
                for (whose, pool) in [("port", &o.troop_pool), ("save", &t.troop_pool)] {
                    for (i, u) in pool.iter().enumerate() {
                        let Some(u) = u.filter(|u| u.regroup == 0) else {
                            continue;
                        };
                        if was.troop_pool.get(i).is_none_or(|w| w.is_none()) {
                            let got = (u.experience, u.rows.level);
                            assert_eq!(got, (5, 0), "{file}: {whose}, {}, {i}", t.name);
                            recruits += 1;
                        }
                    }
                }
            }
            // Units waiting in both saves learned what ours did. A place
            // left by one unit may go to another, which has learned less
            // or waits longer.
            for ((was, o), t) in earlier
                .empires
                .iter()
                .zip(&played.empires)
                .zip(&state.empires)
            {
                let places = was.troop_pool.iter().zip(&o.troop_pool).zip(&t.troop_pool);
                for ((was, o), t) in places {
                    let (Some(was), Some(o), Some(t)) = (was, o, t) else {
                        continue;
                    };
                    let stayed = |u: &moo3_sim::ground::Trooper| {
                        let who = |r: moo3_sim::ground::UnitRows| (r.kind, r.species, r.race_trait);
                        who(u.rows) == who(was.rows)
                            && u.experience >= was.experience
                            && u.regroup <= was.regroup
                    };
                    if stayed(o) && stayed(t) {
                        assert_eq!(o, t, "{file}");
                        units += 1;
                    }
                }
            }
            let systems = played.galaxy.systems.iter().zip(&state.galaxy.systems);
            for (si, (ours, theirs)) in systems.enumerate() {
                let (Some(ours), Some(theirs)) = (ours, theirs) else {
                    continue;
                };
                for (pi, (o, t)) in ours.planets.iter().zip(&theirs.planets).enumerate() {
                    let computer = t
                        .owner
                        .and_then(|id| state.empire(id))
                        .is_some_and(|e| e.controller == moo3_sim::Controller::Ai);
                    if !computer || o.owner != t.owner {
                        continue;
                    }
                    assert_eq!(o.tax_rate, t.tax_rate, "{file}: star {si} planet {pi}");
                    rates += 1;
                    let areas = |p: &moo3_sim::system::Planet| -> Vec<_> {
                        p.body.regions.iter().map(|r| r.areas).collect()
                    };
                    let seat = areas(o).iter().any(|a| {
                        let mut kinds = a.0.iter();
                        kinds.any(|k| *k == Some(AreaKind::Government))
                    });
                    let colony = galaxy.stars[si].planets[pi].colony.as_ref();
                    // -1 is a factor nothing asked for.
                    let factor = colony.map_or(-1, |c| c.field_1d8[4]);
                    if seat || areas(o) != areas(t) || factor < 0 {
                        continue;
                    }
                    let was = earlier.galaxy.systems[si].as_ref().unwrap();
                    let ours =
                        colony_factor(people(&was.planets[pi]), o.economy.employed, o.economy.idle);
                    // What was built this turn follows the orders, which
                    // may differ, and so may the labourers taken.
                    let buildings = |p: &moo3_sim::system::Planet| {
                        let regions = p.body.regions.iter();
                        let regions: Vec<_> = regions
                            .map(|r| (r.buildings.clone(), r.area_buildings.clone()))
                            .collect();
                        (p.buildings.clone(), regions)
                    };
                    if buildings(o) != buildings(t) {
                        continue;
                    }
                    factors += 1;
                    if ours.raw() == factor {
                        same_factors += 1;
                    } else {
                        println!("{file}: star {si} planet {pi}: {ours:?} save {factor}");
                        continue;
                    }
                    let inputs = |p: &moo3_sim::system::Planet| -> Vec<_> {
                        let regions = p.body.regions.iter();
                        regions
                            .map(|r| (r.infrastructure, r.labourers.clone()))
                            .collect()
                    };
                    // A planet that gained an area this turn mines less in
                    // the save on two planets, not explained yet.
                    if inputs(o) != inputs(t) || areas(o) != areas(&was.planets[pi]) {
                        continue;
                    }
                    mines += 1;
                    if o.economy.minerals == t.economy.minerals {
                        same_mines += 1;
                    } else {
                        println!("{file}: star {si} planet {pi}: minerals");
                    }
                }
            }
        }
        before = Some((path, state));
    }
    println!(
        "{first} first rates, {events} events, {rates} rates, {units} ground units, {recruits} new ones, \
         {same_factors} of {factors} factors, {same_mines} of {mines} minerals"
    );
    // The long games miss two of each, not explained yet.
    assert!(same_factors * 100 >= factors * 98);
    assert!(same_mines * 100 >= mines * 95);
}

/// A turn-1 save keeps a person's starting ships free: the original forms
/// their task forces (`StartingTaskForces`) on turn 1 after the save is
/// written (`tAIMilitary_v9`), so loading one shows them. The units' cost
/// the finance adviser reads stays the reserve's, as the original's
/// ledger shows it, and the ledger's Orion Senate trade comes from the
/// save (`+0x338`).
#[test]
fn a_turn_1_save_forms_the_starting_task_forces() {
    use moo3_sim::empire::Controller;
    use std::sync::Arc;
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let fleet = Arc::new(moo3_sim::FleetRules::new(&rules, &designs));
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(fleet.clone()),
        ..Default::default()
    };
    let wanted: Vec<(String, usize)> = fleet
        .start_task_forces
        .iter()
        .map(|r| (r.name.clone(), usize::try_from(r.count).unwrap_or(0)))
        .collect();
    let mut checked = 0;
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.display().to_string();
        let save = Save::parse(&file, &data).unwrap();
        let small = save.small_sections(&file).unwrap();
        let players = save.players(&file).unwrap();
        let state = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
        // The empires are the save's players in slot order, less the
        // guardian.
        for (e, p) in state.empires.iter().zip(&players) {
            assert_eq!(
                e.ledger.senate_trade,
                i64::from(p.empire.field_328[4] as i32),
                "{file}: {}",
                e.name
            );
            let saved: usize = p
                .empire
                .sectors
                .iter()
                .map(|(_, s)| s.ships.items.len())
                .sum();
            let own = state
                .fleets
                .task_forces
                .iter()
                .filter(|t| t.owner == e.id && !t.expedition)
                .count();
            if small.game.turn != 1 || e.controller != Controller::Human || saved != 0 {
                assert_eq!(own, saved, "{file}: {}", e.name);
                continue;
            }
            checked += 1;
            for (name, count) in &wanted {
                let formed = state
                    .fleets
                    .task_forces
                    .iter()
                    .filter(|t| t.owner == e.id && &t.name == name && t.star == e.home.unwrap())
                    .filter(|t| {
                        t.rings.core.len() + t.rings.escorts.len() + t.rings.pickets.len() > 0
                    })
                    .count();
                assert_eq!(formed, *count, "{file}: {} {name}", e.name);
            }
            // The free ships' cost at the reserve's rate, before they
            // formed: the ledger's military maintenance.
            assert!(e.maintenance < state.unit_upkeep(e.id), "{file}");
        }
    }
    eprintln!("{checked} turn-1 people checked");
}

/// A save's senate keeps its bills (`+0x18`, a law the senate put forward
/// among them) and its laws in force (`+0x24`): the LAN game's turn-2
/// autosave holds the "Ban on Biological Weapons" bill (`SenLaw21`)
/// waiting for a second, as the original's situation report tells it.
#[test]
fn saved_bills_and_laws_load() {
    use moo3_sim::senate::BillId;
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(std::sync::Arc::new(moo3_sim::FleetRules::new(
            &rules, &designs,
        ))),
        ..Default::default()
    };
    let senate_rules = &rules.senate;
    let (mut checked, mut elections) = (0, 0);
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.display().to_string();
        let save = Save::parse(&file, &data).unwrap();
        let small = save.small_sections(&file).unwrap();
        let state = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
        for (saved, loaded) in [
            (&small.senate.bills, &state.senate.bills),
            (&small.senate.laws, &state.senate.laws),
        ] {
            let saved: Vec<_> = saved.iter().flatten().collect();
            assert_eq!(saved.len(), loaded.len(), "{file}");
            for (item, bill) in saved.iter().zip(loaded.iter()) {
                let id = match bill.id {
                    BillId::Law(row) => senate_rules.laws[usize::from(row)].id.clone(),
                    BillId::Proposal(k) => moo3_sim::senate::kind::IDS[usize::from(k)].to_owned(),
                };
                assert_eq!(id, item.id(), "{file}");
                assert_eq!(u32::from(bill.stage), item.field_1c, "{file}");
                assert_eq!(bill.years.map(|y| y as u32), item.field_a8, "{file}");
                checked += 1;
            }
        }
        // An election under way has its two candidates, whom the save
        // leaves out, and the ballots cast; none is left from the last one.
        let senate = &state.senate;
        if senate.election {
            let [Some(a), Some(b)] = senate.leaders else {
                panic!("{file}: no candidates");
            };
            let votes = |e: moo3_core::EmpireId| senate.votes[e.0 as usize];
            assert!(senate.can_vote(a) && senate.can_vote(b) && a != b, "{file}");
            assert!(votes(a) >= votes(b), "{file}");
            let others = (0..32).map(moo3_core::EmpireId);
            assert!(
                others
                    .filter(|&e| e != a && senate.can_vote(e))
                    .all(|e| votes(e) <= votes(b)),
                "{file}"
            );
            elections += 1;
        } else {
            assert_eq!(senate.leaders, [None; 2], "{file}");
            assert!(senate.ballots.iter().all(Option::is_none), "{file}");
        }
    }
    eprintln!("{checked} senate items and {elections} elections checked");
}

/// A save's senate keeps each member's votes (the second number of
/// `+0x0c`), the punishments (`+0x34`) and the president (`+0x50`), by the
/// port's empires. The QA's turn-200 save has New Orions 4501, KLACKON 1205
/// and Kinokovi 1283, as the original's vote table shows them.
#[test]
fn saved_senate_votes_load() {
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(std::sync::Arc::new(moo3_sim::FleetRules::new(
            &rules, &designs,
        ))),
        ..Default::default()
    };
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.display().to_string();
        let save = Save::parse(&file, &data).unwrap();
        let small = save.small_sections(&file).unwrap().senate;
        let state = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
        // Every vote and punishment in the save is some empire's.
        let mut saved: Vec<i64> = small
            .members
            .iter()
            .map(|m| i64::from(m.1 as i32))
            .collect();
        let mut loaded = state.senate.votes.to_vec();
        saved.retain(|v| *v != 0);
        loaded.retain(|v| *v != 0);
        saved.sort_unstable();
        loaded.sort_unstable();
        assert_eq!(loaded, saved, "{file}");
        let bits = |v: u32| v.count_ones();
        assert_eq!(
            state
                .senate
                .punished
                .iter()
                .map(|&p| bits(p.into()))
                .sum::<u32>(),
            small.field_34.iter().map(|&p| bits(p)).sum::<u32>(),
            "{file}"
        );
        if !file.contains("KLACKON  Turn 0200") {
            continue;
        }
        for (name, votes) in [("New Orions", 4501), ("KLACKON", 1205), ("Kinokovi", 1283)] {
            let e = state
                .empires
                .iter()
                .find(|e| e.name.contains(name))
                .unwrap();
            assert_eq!(state.senate.votes[e.id.0 as usize], votes, "{name}");
        }
    }
}

/// The power and places in force are the newest the save's power graph
/// holds (`0x6b9cf0`), not worked out again.
#[test]
fn places_are_the_saves_own() {
    use std::sync::Arc;
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.display().to_string();
        let state = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
        let newest = state.events.history.last().unwrap();
        assert_eq!(state.events.ranks, newest.ranks, "{file}");
        assert_eq!(state.events.power, newest.power, "{file}");
    }
}

/// What each empire has explored comes in with the save, and an empire that
/// broke away during the game is the computer's, though its slot is low.
#[test]
fn explored_stars_and_breakaways_come_in() {
    use std::sync::Arc;
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(Arc::new(moo3_sim::FleetRules::new(&rules, &designs))),
        ..Default::default()
    };
    // One save in ten is enough of a long game.
    for path in saves.iter().rev().step_by(10) {
        let data = std::fs::read(path).unwrap();
        let file = path.display().to_string();
        let save = Save::parse(&file, &data).unwrap();
        let g = save.galaxy(&file).unwrap();
        let first = save.small_sections(&file).unwrap().power.entries;
        let state = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
        for p in save.players(&file).unwrap() {
            // Two people may both be called HUMAN; those are passed over.
            let mut same = state
                .empires
                .iter()
                .filter(|e| e.name == p.empire.name.trim_end() || e.name == p.empire.name);
            let (Some(e), None) = (same.next(), same.next()) else {
                continue;
            };
            for (i, star) in g.stars.iter().enumerate() {
                if star.field_5c.get(usize::from(p.slot)) == Some(&2) {
                    let star = moo3_core::StarId(i as u32);
                    assert!(state.fog.is_explored(e.id, star), "{file}: {} {i}", e.name);
                }
            }
            let there = first
                .first()
                .map_or(true, |t| t.field_148[usize::from(p.slot)] > 0);
            let person = (1..16).contains(&p.slot) && there;
            assert_eq!(
                e.controller == moo3_sim::Controller::Human,
                person,
                "{file}: {}",
                e.name
            );
        }
    }
}

/// The Antaran artifacts and the expeditions under way come in with a save.
#[test]
fn artifacts_and_expeditions_are_read() {
    use moo3_core::EmpireId;
    use moo3_data::gam::small::{Antarans, Artifact};
    use moo3_sim::antarans::Expedition;
    let artifact = |taken, holders: &[u8]| Artifact {
        taken,
        technology: 0,
        holders: holders.to_vec(),
    };
    let saved = Antarans {
        artifacts: vec![
            artifact(0, &[255]),
            artifact(1, &[25, 40]),
            artifact(0, &[]),
            artifact(0, &[]),
            artifact(1, &[]),
        ],
        field_last: Default::default(),
    };
    let sent = Expedition {
        task_force: moo3_core::TaskForceId(3),
        empire: EmpireId(4),
        phase: 0,
        finds: 0,
        brought: false,
        countdown: 81,
    };
    let of_slot = |slot| (slot == 25).then_some(EmpireId(4));
    let a = moo3_sim::original::antarans(&saved, vec![sent], &of_slot);
    assert_eq!(a.claimed, [false, true, false, false, true]);
    // 255 is a Guardian's; a slot with no empire is left out.
    assert_eq!(a.holders[0], [moo3_sim::guardian::NOBODY]);
    assert_eq!(a.holders[1], [EmpireId(4)]);
    assert_eq!(a.expeditions, [sent]);
}

/// Each system's political unit names the planet its tax goes to
/// (`+0x1c`, a reference), and the empire keeps last turn's ledger: the
/// treasury at the start of its turn (`+0x148`) and its planets' gifts
/// (`+0x330`).
#[test]
fn saved_tax_collectors_and_ledgers_load() {
    let paths = saves();
    if paths.is_empty() {
        eprintln!("skipped: set MOO3_INSTALL_DIR to an install with saves in SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let fleet = std::sync::Arc::new(moo3_sim::FleetRules::new(&rules, &designs));
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(fleet),
        ..Default::default()
    };
    let mut systems = 0;
    for path in paths {
        let data = std::fs::read(&path).unwrap();
        let file = path.display().to_string();
        let state = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
        let players = Save::parse(&file, &data).unwrap().players(&file).unwrap();
        for p in players.iter().filter(|p| p.slot < 32) {
            let Some(e) = state.empires.iter().find(|e| e.name == p.empire.name) else {
                continue;
            };
            assert_eq!(
                e.ledger.start_treasury,
                i64::from(p.empire.field_13c[3] as i32)
            );
            assert_eq!(
                e.ledger.planet_gifts,
                i64::from(p.empire.field_328[2] as i32)
            );
            for (_, star, s) in p.empire.sectors.iter().flat_map(|(_, s)| &s.systems) {
                let [_, at, orbit, moon] = s.unit.reference.to_be_bytes();
                if moon != 0 || at != *star {
                    continue;
                }
                let planets = &state.galaxy.systems[usize::from(*star)]
                    .as_ref()
                    .unwrap()
                    .planets;
                let ours: Vec<u8> = planets
                    .iter()
                    .filter(|x| x.budget.collects_for == Some(e.id))
                    .map(|x| x.orbit)
                    .collect();
                assert_eq!(ours, [orbit], "{file}: {} at star {star}", e.name);
                systems += 1;
            }
        }
    }
    println!("{systems} systems");
}

/// Each save a turn before another of the same game, played one turn with
/// no orders, and that other save.
fn played_pairs() -> Vec<(moo3_sim::GameState, moo3_sim::GameState)> {
    let turns = played_turns().into_iter();
    turns.map(|(_, played, b)| (played, b)).collect()
}

/// [`played_pairs`] with the save as it was before the turn first.
fn played_turns() -> Vec<(
    moo3_sim::GameState,
    moo3_sim::GameState,
    moo3_sim::GameState,
)> {
    let paths = saves();
    if paths.is_empty() {
        eprintln!("skipped: set MOO3_INSTALL_DIR to an install with saves in SaveGameFiles");
        return Vec::new();
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let fleet = std::sync::Arc::new(moo3_sim::FleetRules::new(&rules, &designs));
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(fleet),
        ..Default::default()
    };
    let states: Vec<_> = paths
        .iter()
        .map(|path| {
            let data = std::fs::read(path).unwrap();
            moo3_sim::GameState::from_original(&data, &path.display().to_string(), &config).unwrap()
        })
        .collect();
    let next = |a: &moo3_sim::GameState| {
        let mut later = states.iter().filter(|b| b.turn == a.turn + 1);
        later
            .find(|b| b.galaxy.stars == a.galaxy.stars && b.galaxy.names == a.galaxy.names)
            .cloned()
    };
    states
        .iter()
        .filter_map(|a| {
            let b = next(a)?;
            let mut played = a.clone();
            played.advance(&[]);
            Some((a.clone(), played, b))
        })
        .collect()
}

/// `s` with other dice; 0 leaves the save's own.
fn with_dice(s: &moo3_sim::GameState, die: u64) -> moo3_sim::GameState {
    let mut s = s.clone();
    let step = die.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    s.seed = s.seed.wrapping_add(step);
    s
}

/// People of a region an empire holds on a planet nobody owns grow and move
/// by a limit that counts the empire's `MaxPop` technologies on the moons
/// alone (`0x6bc420`, `0x6b1e30`). Migrants come by dice, so not every
/// region can agree; by the rule until network protocol 35 far fewer do.
/// Counted over several dice: with one, chance alone failed it now and then
/// by either way of placing areas (2026-12-26: 6 and 5 of 32 dice on turns
/// 196 to 198).
#[test]
fn saved_held_regions_leave_the_holders_technologies_out() {
    const DICE: u64 = 8;
    let people = |s: &moo3_sim::GameState, (star, planet, region): (usize, usize, usize)| {
        let system = s.galaxy.systems[star].as_ref().unwrap();
        system.planets[planet].body.regions[region].population
    };
    // That rule alone, with today's others.
    let rules = moo3_sim::PastRules {
        holders_limits_whole: true,
        ..Default::default()
    };
    let turns = played_turns();
    let count = |die: u64| {
        let (mut differ, mut now, mut before) = (0, 0, 0);
        for (a, _, b) in &turns {
            let (mut played, mut past) = (with_dice(a, die), with_dice(a, die));
            played.advance(&[]);
            past.advance_by(&[], rules);
            for (si, system) in a.galaxy.systems.iter().enumerate() {
                for (pi, p) in system.iter().flat_map(|s| s.planets.iter().enumerate()) {
                    for (ri, r) in p.body.regions.iter().enumerate() {
                        let held = p.owner.is_none() && r.holder.is_some();
                        if !held || r.population <= moo3_core::Fixed::ZERO {
                            continue;
                        }
                        let at = (si, pi, ri);
                        let [n, o, saved] = [&played, &past, b].map(|s| people(s, at));
                        differ += i32::from(n != o);
                        now += i32::from(n != o && n == saved);
                        before += i32::from(n != o && o == saved);
                    }
                }
            }
        }
        (now, before, differ)
    };
    let counts: Vec<_> = std::thread::scope(|s| {
        let hands: Vec<_> = (0..DICE).map(|die| s.spawn(move || count(die))).collect();
        hands.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let sum = |t: (i32, i32, i32), c: &(i32, i32, i32)| (t.0 + c.0, t.1 + c.1, t.2 + c.2);
    let (now, before, differ) = counts.iter().fold((0, 0, 0), sum);
    println!("{now} of {differ} held regions, {before} by the rule before, {DICE} dice");
    assert!(
        now * 2 >= differ && before * 4 <= now,
        "{now} {before} of {differ}: {counts:?}"
    );
}

/// The Heavy Foot of Government counts the systems in an empire's list,
/// which keeps those it has lost (`0x6745a0`; slot 53 of a system,
/// `0x6dc530`, adds the system), and takes nothing from the senate's laws.
#[test]
fn saved_heavy_feet_count_the_systems() {
    let (mut near, mut all) = (0, 0);
    for (played, b) in played_pairs() {
        for e in &b.empires {
            let Some(ours) = played.empire(e.id).filter(|x| x.name == e.name) else {
                continue;
            };
            let (x, y) = (ours.heavy_foot.to_f64(), e.heavy_foot.to_f64());
            all += 1;
            if (x - y).abs() < 0.001 {
                near += 1;
            } else {
                println!("turn {} {}: {x:.4} save {y:.4}", b.turn + 1, e.name);
            }
        }
    }
    println!("{near} of {all}");
    assert!(near * 10 >= all * 9, "{near} of {all}");
}

/// The government areas' pushes go by the labourers who were there before
/// the turn's forced labour: empire slot 47 runs for every empire before
/// any empire's turn (`0x4ac190`). The labourers count by the empire's slave
/// oppression. A late game's saves agree in 97 of 100 regions, turns 2 to 10
/// in 90: there whole home planets come out 0.01 short, not explained yet.
#[test]
fn saved_infrastructure_goes_by_last_turns_labourers() {
    let (mut near, mut all) = (0, 0);
    for (played, b) in played_pairs() {
        for (x, y) in played.galaxy.systems.iter().zip(&b.galaxy.systems) {
            let (Some(x), Some(y)) = (x, y) else { continue };
            for q in y.planets.iter().filter(|q| q.owner.is_some()) {
                let same = |p: &&moo3_sim::system::Planet| p.orbit == q.orbit && p.owner == q.owner;
                let Some(p) = x.planets.iter().find(same) else {
                    continue;
                };
                for (r, s) in p.body.regions.iter().zip(&q.body.regions) {
                    all += 1;
                    let gap = (r.infrastructure.to_f64() - s.infrastructure.to_f64()).abs();
                    near += u32::from(gap < 0.01);
                }
            }
        }
    }
    println!("{near} of {all} regions");
    assert!(near * 100 >= all * 90, "{near} of {all}");
}

/// The empires' military grants (`0x633990`) reach the military queues:
/// without them these fell 5% behind the save's in a turn.
#[test]
fn saved_military_queues_get_their_grants() {
    let (mut port, mut save) = (0, 0);
    for (played, b) in played_pairs() {
        for (x, y) in played.galaxy.systems.iter().zip(&b.galaxy.systems) {
            let (Some(x), Some(y)) = (x, y) else { continue };
            for q in y.planets.iter().filter(|q| q.owner.is_some()) {
                let same = |p: &&moo3_sim::system::Planet| p.orbit == q.orbit && p.owner == q.owner;
                let Some(p) = x.planets.iter().find(same) else {
                    continue;
                };
                let (Some(u), Some(v)) = (p.ship_queue.first(), q.ship_queue.first()) else {
                    continue;
                };
                if (u.cost, u.design, u.building) == (v.cost, v.design, v.building) {
                    port += u.progress;
                    save += v.progress;
                }
            }
        }
    }
    println!("{port} points, {save} in the saves");
    assert!((port - save).abs() * 50 <= save, "{port} {save}");
}

/// The finance adviser counts the building orders the governors gave
/// earlier in the turn (`0x69a260` reads the queues as they then stand).
/// Only the computers' budgets: a person's follows their orders. Early on
/// nearly all are exact, late in a game a third to a half.
#[test]
fn saved_budgets_count_this_turns_building_orders() {
    let (mut exact, mut all) = (0, 0);
    for (played, b) in played_pairs() {
        let computers = b.empires.iter();
        for v in computers.filter(|e| e.controller == moo3_sim::Controller::Ai) {
            let Some(u) = played.empires.iter().find(|u| u.name == v.name) else {
                continue;
            };
            exact += u32::from(u.budget_items[..3] == v.budget_items[..3]);
            all += 1;
        }
    }
    println!("{exact} of {all} budgets");
    assert!(exact * 100 >= all * 33, "{exact} of {all}");
}

/// An empire that broke away knows its parent's technologies, but its
/// saved list has none of their effects (original bug 130).
#[test]
fn saved_technology_effects_are_the_saves() {
    let Some(install) = moo3_data::install::Install::from_env() else {
        return;
    };
    let install = install.unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let fleet = std::sync::Arc::new(moo3_sim::FleetRules::new(&rules, &designs));
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(fleet),
        ..Default::default()
    };
    for path in saves() {
        let data = std::fs::read(&path).unwrap();
        let name = path.display().to_string();
        let state = moo3_sim::GameState::from_original(&data, &name, &config).unwrap();
        let save = moo3_data::gam::Save::parse(&name, &data).unwrap();
        for p in save.players(&name).unwrap() {
            let Some(e) = state.empires.iter().find(|e| e.name == p.empire.name) else {
                continue;
            };
            let (port, saved) = (e.tech.effects.0.len(), p.empire.modifiers.len());
            assert!(port <= saved, "{name} {}: {port} of {saved}", e.name);
        }
    }
}

/// The spending figures clean pollution up at the planet's own modifiers
/// (its buildings, events and specials too), as the turn does
/// (`0x6a0570`, `0x6a02c0`). An empire whose modifiers of that price
/// changed later in the turn (a technology learned) is left out.
#[test]
fn saved_planets_clean_up_at_their_own_price() {
    let (mut same, mut all) = (0, 0);
    for (before, played, _) in played_turns() {
        let planets = played.galaxy.systems.iter().flatten();
        let tag = moo3_sim::modifiers::Tag::new("PolluCln");
        let effects = |s: &moo3_sim::GameState, id| {
            let mut all = s.empire(id).unwrap().effects();
            all.retain(|e| e.tag == tag);
            all
        };
        let mut changed = Vec::new();
        for e in &played.empires {
            if effects(&before, e.id) != effects(&played, e.id) {
                changed.push(e.id);
            }
        }
        for p in planets.flat_map(|s| &s.planets) {
            if p.owner.map_or(true, |o| changed.contains(&o)) || p.economy.industry.trunc() == 0 {
                continue;
            }
            let (spent, _) = moo3_sim::spending::planet_spending(&played, p);
            all += 1;
            same += u32::from(spent.pollution == p.budget.pollution.cost(spent.building));
        }
    }
    println!("{same} of {all} planets");
    assert!(same * 100 >= all * 95, "{same} of {all}");
}

/// The KLACKON game's turn 200, whose Achird I was set beside the
/// original's own planet screen; `None` without an install that has it.
fn klackon() -> Option<moo3_sim::GameState> {
    save_named("KLACKON  Turn 0200.gam")
}

/// The save called `name` as it loads; `None` where there is none.
fn save_named(name: &str) -> Option<moo3_sim::GameState> {
    let of_name = |p: &&std::path::PathBuf| p.file_name().is_some_and(|n| n == name);
    let all = saves();
    let Some(path) = all.iter().find(of_name) else {
        eprintln!("skipped: no {name}");
        return None;
    };
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(std::sync::Arc::new(moo3_sim::FleetRules::new(
            &rules, &designs,
        ))),
        ..Default::default()
    };
    let data = std::fs::read(path).unwrap();
    Some(moo3_sim::GameState::from_original(&data, name, &config).unwrap())
}

/// The unrest factors of the long game's turn 100 as it loads, beside the
/// original's own planet screens (QA item 344): leaders are among them, and
/// piracy is not until a turn has weighed it. The save is with the long
/// game's others (`MOO3_COMPARE_DIR`).
#[test]
fn a_loaded_planet_has_the_unrest_factors_the_original_shows() {
    let Some(state) = save_named("AutoSave_00100.gam") else {
        return;
    };
    let causes = |star: &str, orbit: usize| -> Vec<String> {
        let at = state.galaxy.names.iter().position(|n| n == star).unwrap();
        let p = &state.galaxy.systems[at].as_ref().unwrap().planets[orbit];
        p.unrest_causes.iter().map(|c| c.0.clone()).collect()
    };
    assert_eq!(causes("Deanton", 3), ["HighTax", "HUMAN", "LEADER"]);
    assert_eq!(causes("Psi Leonis", 4), ["HUMAN", "LEADER"]);
    assert_eq!(causes("Psi Leonis", 6), ["HUMAN", "LEADER"]);
}

/// A loaded game's first orders go by what its empires' governments and
/// entourages do to them (`0x4ac6c0`), which until network protocol 59 only the
/// first turn worked out.
#[test]
fn a_loaded_game_has_its_empires_effects_at_once() {
    let Some(state) = klackon() else { return };
    let with = |f: fn(&moo3_sim::Empire) -> bool| state.empires.iter().filter(|e| f(e)).count();
    let governed = with(|e| !e.government_effects.is_empty());
    let led = with(|e| !e.leader_effects.is_empty());
    println!("{governed} governed, {led} led of {}", state.empires.len());
    assert!(governed > 1 && led > 0);
}

/// An empire keeps the picks its player took with CUSTOMIZE, from its race
/// record (`SPECIESV`), and computers have their race's own. `qaB_cust_t1.gam`
/// is a Klackon game with other picks, `qaB_cust_t2.gam` its next turn; they
/// are in `MOO3_RE/custom_picks/qa` (`MOO3_COMPARE_DIR`).
#[test]
fn a_saved_empire_keeps_its_custom_picks() {
    let custom = |s: &moo3_sim::GameState| s.races.as_ref().unwrap().custom.clone();
    if let Some(plain) = save_named("qaB_std_t1.gam") {
        assert!(custom(&plain).is_empty());
    }
    let Some(state) = save_named("qaB_cust_t1.gam") else {
        return;
    };
    let me = state.empires.iter().find(|e| e.name == "KLACKON").unwrap();
    let (id, race) = (me.id, me.race);
    let races = state.races.clone().unwrap();
    let [mine] = &races.custom[..] else {
        panic!("{} custom races", races.custom.len());
    };
    assert_eq!(mine.empire, id);
    // Bioharvesting Poor, Research Good, Environmental Superior, Reflexes Poor.
    let mut picks = races.default_picks(race).unwrap();
    for (label, option) in [
        ("Bioharve", "Poor"),
        ("Research", "Good"),
        ("Environm", "Superior"),
        ("Reflexes", "Poor"),
    ] {
        let of = |t: &moo3_data::rules::race::PickTable| t.label == label;
        let table = races.picks.tables.iter().position(of).unwrap();
        let options = &races.picks.tables[table].options;
        picks[table] = options.iter().position(|o| o.name == option).unwrap() as u32;
    }
    assert_eq!(mine.race, races.customised(race, &picks).unwrap().race);
    // Its people are found under the number they have in the port.
    let people = moo3_sim::migration::people_of(&races.race_for(id, race).unwrap());
    assert_eq!(races.people(people).unwrap().race, &mine.race);
    // As it loads its advisers share out what the original's ledger shows:
    // grants to planets, military grants and additional research.
    let items = |s: &moo3_sim::GameState| s.empires[id.0 as usize].budget_items;
    assert_eq!(items(&state)[..3], [71, 40, 13]);
    // A turn on, it stands where the original's next save does.
    let figures = |s: &moo3_sim::GameState| {
        let e = &s.empires[id.0 as usize];
        let systems = s.galaxy.systems.iter().flatten();
        let planets = systems.flat_map(|s| &s.planets);
        let food: Vec<_> = planets
            .filter(|p| p.owner == Some(id))
            .map(|p| p.economy.bio)
            .collect();
        (food, e.research, e.treasury, e.budget_items)
    };
    let later = [save_named("qaB_cust_t4.gam"), Some(state)];
    let after = ["qaB_cust_t5.gam", "qaB_cust_t2.gam"];
    for (before, next) in later.into_iter().zip(after) {
        let (Some(mut before), Some(next)) = (before, save_named(next)) else {
            continue;
        };
        before.advance(&[]);
        assert_eq!(figures(&before), figures(&next));
    }
}

/// The research expected next turn as a save opens, beside the original's
/// Technology screen (QA, 2026-12-28): 5 of it is a found ruin's. The ruin a
/// computer empire found is that empire's too, by its place in the port. The
/// saves are in `MOO3_COMPARE_DIR`.
#[test]
fn a_saved_empire_has_what_its_ruins_give() {
    let shown = [
        ("qaB_cust_t1.gam", 36),
        ("qaB_cust_t2.gam", 50),
        ("qaB_cust_t4.gam", 48),
        ("qaB_cust_t5.gam", 48),
    ];
    for (name, expected) in shown {
        let Some(state) = save_named(name) else {
            continue;
        };
        let id = |n: &str| state.empires.iter().find(|e| e.name == n).unwrap().id;
        let (me, other) = (id("KLACKON"), id("Enotrik"));
        let estimate = moo3_sim::spending::research_estimate(&state, me);
        assert_eq!(estimate, expected, "{name}");
        let ruins = moo3_sim::specials::ruin_effects(&state.galaxy.systems);
        let finders: Vec<_> = ruins.iter().map(|r| r.0).collect();
        assert_eq!(finders, [other, me], "{name}");
        for (finder, entry) in ruins {
            let e = state.empire(finder).unwrap();
            assert_eq!(e.own_effects, [entry], "{name}");
        }
    }
}

/// Achird I: its star, and itself.
fn achird(state: &moo3_sim::GameState) -> (usize, &moo3_sim::system::Planet) {
    let at = state.galaxy.names.iter().position(|n| n == "Achird");
    let at = at.unwrap();
    let system = state.galaxy.systems[at].as_ref().unwrap();
    (at, &system.planets[0])
}

/// What the original's planet screen shows of a loaded planet's spending:
/// EXPENSES 6870 AU and Production Points 1583. Its fixed costs count the
/// clean-up the save has no price for, from the start; EXPENSES counts the
/// research money and the clean-up it starts with (`0x69a410`, `0x69a0f0`).
#[test]
fn a_loaded_planet_spends_as_the_original_shows() {
    let Some(state) = klackon() else { return };
    let (_, p) = achird(&state);
    let (spent, points) = moo3_sim::spending::planet_spending(&state, p);
    println!("{spent:?} shares {:?}", p.budget.shares);
    assert_eq!(points, 1583);
    assert_eq!(spent.total(), 6870);
}

/// Tax Income is the tax as things stand (`0x69d930`): 11672 AU, where the
/// planet collected 11838 last turn. ENDING BANK follows from it.
#[test]
fn a_loaded_planet_taxes_as_the_original_shows() {
    let Some(state) = klackon() else { return };
    let (star, p) = achird(&state);
    let from = std::time::Instant::now();
    let tax = moo3_sim::homeworld::tax_income(&state, star, p);
    println!("took {:?}", from.elapsed());
    assert_eq!(p.budget.income, 11838);
    // The unrest factors are known before a turn is played (`0x6997f0`).
    let causes: Vec<_> = p.unrest_causes.iter().map(|c| c.0.as_str()).collect();
    assert_eq!(causes, ["HighTax"]);
    assert_eq!(tax, 11672);
    let (spent, _) = moo3_sim::spending::planet_spending(&state, p);
    assert_eq!(p.budget.balance + tax - spent.total(), 108_400);
}

/// After END TURN it is what the turn collected, though a labourer lost in
/// the turn would now make it less: QA's original showed 11927 AU, which its
/// turn 201 save has as collected.
#[test]
fn a_turn_later_a_planet_taxes_as_it_collected() {
    let Some(first) = klackon() else { return };
    for dice in 0..4u64 {
        let mut state = first.clone();
        state.seed = state.seed.wrapping_add(dice);
        state.advance_turn();
        let (star, p) = achird(&state);
        let tax = moo3_sim::homeworld::tax_income(&state, star, p);
        assert_eq!(tax, p.budget.income, "dice {dice}");
        assert!((11_800..12_100).contains(&tax), "{tax}");
    }
}

/// The original's own turns 201 to 205 of the KLACKON game (QA,
/// 2026-12-24): each autosave holds the rate the turn was played with, and
/// the screens the viceroy's next one. Turn 202 left Achird II to IV restless,
/// and its screen shows 17% where the save holds 18.9%.
#[test]
fn a_loaded_turn_shows_the_viceroys_new_rates() {
    let saves = saves();
    let install = moo3_data::install::Install::from_env();
    let (Some(Ok(install)), false) = (install, saves.is_empty()) else {
        eprintln!("skipped: no saves in the install");
        return;
    };
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(std::sync::Arc::new(moo3_sim::FleetRules::new(
            &rules, &designs,
        ))),
        ..Default::default()
    };
    let shown = |state: &moo3_sim::GameState| {
        let (at, _) = achird(state);
        let planets = &state.galaxy.systems[at].as_ref().unwrap().planets;
        [0, 1, 2, 3].map(|i| (planets[i].tax_rate.to_f64() * 1000.0).round() as i64 / 10)
    };
    let mut checked = 0;
    for (turn, rates) in [(201, [18; 4]), (202, [18, 17, 17, 17]), (203, [18; 4])] {
        let name = format!("AutoSave_{turn:05}.gam");
        for path in saves
            .iter()
            .filter(|p| p.file_name().is_some_and(|n| *n == *name))
        {
            let data = std::fs::read(path).unwrap();
            let file = path.display().to_string();
            let mut state = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
            if !state.galaxy.names.iter().any(|n| n == "Achird") {
                continue;
            }
            println!("{file}: {:?}", shown(&state));
            assert_eq!(shown(&state), rates, "{file}");
            // Played from turn 201 the port opens turn 202 the same way.
            if turn == 201 {
                state.advance_turn();
                assert_eq!(shown(&state), [18, 17, 17, 17], "after {file}");
            }
            checked += 1;
        }
    }
    println!("{checked} saves of the KLACKON game checked");
}

/// The areas count twice only until a turn is played.
#[test]
fn a_loaded_planets_areas_count_once_after_a_turn() {
    let Some(mut state) = klackon() else { return };
    assert_eq!(state.areas_counted(), 2);
    state.advance_turn();
    assert_eq!(state.areas_counted(), 1);
}

/// Its military panel (`0x57c750`): 'Stopping Power: 100% / Strength: 0'
/// for the shield, and '29 Mobile Corps' formed as trained mobile troops
/// (`+0x1d`, `+0x1f`) with its units' mean figures (`0x59e1a0`).
#[test]
fn a_loaded_planets_defences_read_as_the_original_shows() {
    use moo3_core::Fixed;
    use moo3_data::rules::ground::stat;
    let Some(state) = klackon() else { return };
    let (_, p) = achird(&state);
    let shield = moo3_sim::battle::shield_shown(&state, p);
    assert_eq!(shield, Some([Fixed::ONE, Fixed::ZERO]));
    let force = &p.troops[0];
    assert_eq!(force.name, "29 Mobile Corps");
    assert_eq!((force.kind, force.formed), (1, Some([2, 1])));
    let races = state.races.as_deref().unwrap();
    let all = moo3_sim::ground::equipment(&state);
    let gear = moo3_sim::ground::gear_of(&all, force.empire);
    let leader = moo3_sim::ground::sector_leader(&state, force.empire);
    let figures = [
        stat::INITIATIVE,
        stat::ATTACKS,
        stat::EVADE,
        stat::ATTACK_STRENGTH,
        stat::ARMOR,
        stat::HITS,
    ]
    .map(|of| moo3_sim::ground::force_stat(&races.ground, force, gear.as_ref(), leader, of));
    assert_eq!(figures, [67, 10, 235, 80, 90, 15]);
}

/// A turn ends with the planets' ownership check, after people have
/// migrated (`0x403a50`, star slot 63, over `0x69c8b0`): no save has a
/// planet nobody owns that settlers could claim, nor a migration target
/// over three quarters full.
#[test]
fn saved_planets_have_passed_the_ownership_check() {
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let fleet = std::sync::Arc::new(moo3_sim::FleetRules::new(&rules, &designs));
    let config = moo3_sim::GalaxyConfig {
        races: Some(moo3_sim::RaceRules::new(&rules, 2)),
        fleet: Some(fleet),
        ..Default::default()
    };
    let (mut loose, mut marked) = (0, 0);
    for path in &saves {
        let data = std::fs::read(path).unwrap();
        let file = path.display().to_string();
        let state = moo3_sim::GameState::from_original(&data, &file, &config).unwrap();
        for (i, system) in state.galaxy.systems.iter().enumerate() {
            let star = moo3_core::StarId(i as u32);
            for p in system.iter().flat_map(|s| &s.planets) {
                let Some(owner) = p.owner else {
                    let regions = &p.body.regions;
                    assert_eq!(
                        moo3_sim::migration::claimant(regions),
                        None,
                        "{file}: star {i} orbit {}",
                        p.orbit
                    );
                    loose += usize::from(regions.iter().any(|r| r.holder.is_some()));
                    continue;
                };
                if p.migration_targets != 0 {
                    assert!(
                        state.may_target(star, p.orbit, owner),
                        "{file}: star {i} orbit {}",
                        p.orbit
                    );
                    marked += 1;
                }
            }
        }
    }
    println!("{loose} planets with settlers nobody owns, {marked} targets");
}

/// The way to Tegmine from Drakka goes by Keoan, a system of an empire the
/// player is at war with: people of the player's lived on Keoan VIII when
/// it was settled over them, and the original never takes such a region
/// off the empire's list for the star (`System.references`), so its fleets
/// may still pass there (`0x6d33f0`). Seen on screen: Keoan, Tania, Achird,
/// Tegmine; and to Jobe by Tarsin and Que.
#[test]
fn turn_200_routes_pass_where_people_were_settled_over() {
    let Some(state) = turn_200() else {
        return;
    };
    let me = state.empires.iter().find(|e| e.name == "KLACKON").unwrap();
    let at = |name: &str| {
        let i = state.galaxy.names.iter().position(|n| n == name).unwrap();
        moo3_core::StarId(i as u32)
    };
    let way = |to: &str| {
        moo3_sim::travel::path(&state, me.id, at("Drakka"), at(to))
            .iter()
            .map(|s| state.galaxy.names[s.0 as usize].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(way("Tegmine"), ["Keoan", "Tania", "Achird", "Tegmine"]);
    assert_eq!(way("Jobe"), ["Tarsin", "Que", "Jobe"]);
}

/// Measures, with many dice, whether judging a region for a farm or a mine by
/// who lives there comes nearer the saves than judging it by the owner's race
/// (until network protocol 50), and how far chance moves the count of
/// [`saved_held_regions_leave_the_holders_technologies_out`].
/// `RULE_DICE` says how many (32).
#[test]
#[ignore = "measures the original's saves"]
fn areas_go_where_the_saves_have_them_by_either_rule() {
    use moo3_core::Fixed;
    use moo3_sim::shipyard::BuildItem;
    use moo3_sim::{GameState, PastRules};
    let dice: u64 = std::env::var("RULE_DICE").map_or(32, |v| v.parse().unwrap());
    let turns = played_turns();
    // An area queued this turn, when it is the only one of its kind.
    let fresh = |a: &[BuildItem], b: &[BuildItem], kind: u16| -> Option<u8> {
        let area = |i: &&BuildItem| i.building.is_none() && i.design == kind;
        if a.iter().any(|i| area(&i)) {
            return None;
        }
        let mut new = b.iter().filter(area);
        let first = new.next()?.region;
        new.next().map_or(first, |_| None)
    };
    // [areas in the save's region, areas looked at], by kind, then the held
    // regions' [now, before, differ].
    let play = |owners: bool, die: u64| {
        let (mut areas, mut held) = ([[0u32; 2]; 9], [0u32; 3]);
        for (a, _, b) in &turns {
            let run = |holders_limits_whole: bool| -> GameState {
                let mut s = with_dice(a, die);
                let rules = PastRules {
                    owners_judge_sites: owners,
                    holders_limits_whole,
                    ..Default::default()
                };
                s.advance_by(&[], rules);
                s
            };
            let (now, before) = (run(false), run(true));
            for (si, system) in a.galaxy.systems.iter().enumerate() {
                for (pi, p) in system.iter().flat_map(|s| s.planets.iter().enumerate()) {
                    let [n, o, saved] = [&now, &before, b]
                        .map(|s| &s.galaxy.systems[si].as_ref().unwrap().planets[pi]);
                    if p.owner.is_some() && p.owner == n.owner && p.owner == saved.owner {
                        for kind in 1..=8u16 {
                            let at = |q: &moo3_sim::system::Planet| {
                                fresh(&p.improvement_queue, &q.improvement_queue, kind)
                            };
                            if let (Some(x), Some(y)) = (at(n), at(saved)) {
                                areas[usize::from(kind)][0] += u32::from(x == y);
                                areas[usize::from(kind)][1] += 1;
                            }
                        }
                    }
                    for (ri, r) in p.body.regions.iter().enumerate() {
                        if p.owner.is_some() || r.holder.is_none() || r.population <= Fixed::ZERO {
                            continue;
                        }
                        let [n, o, s] = [n, o, saved].map(|q| q.body.regions[ri].population);
                        held[0] += u32::from(n != o && n == s);
                        held[1] += u32::from(n != o && o == s);
                        held[2] += u32::from(n != o);
                    }
                }
            }
        }
        (areas, held)
    };
    for owners in [true, false] {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get() as u64);
        let mut runs = Vec::new();
        for from in (0..dice).step_by(threads as usize) {
            runs.extend(std::thread::scope(|s| {
                let hands: Vec<_> = (from..dice.min(from + threads))
                    .map(|die| s.spawn(move || play(owners, die)))
                    .collect();
                let got = hands.into_iter().map(|h| h.join().unwrap());
                got.collect::<Vec<_>>()
            }));
        }
        let mut areas = [[0u32; 2]; 9];
        for (one, _) in &runs {
            for (all, k) in areas.iter_mut().zip(one) {
                all[0] += k[0];
                all[1] += k[1];
            }
        }
        let all = areas.iter().fold([0, 0], |t, k| [t[0] + k[0], t[1] + k[1]]);
        let held: Vec<_> = runs.iter().map(|r| r.1).collect();
        let sum = held
            .iter()
            .fold([0; 3], |t, h| [t[0] + h[0], t[1] + h[1], t[2] + h[2]]);
        let pass = held
            .iter()
            .filter(|h| h[0] * 2 >= h[2] && h[1] * 4 <= h[0])
            .count();
        let who = if owners {
            "owner's race"
        } else {
            "who lives there"
        };
        println!("judged by {who}, {dice} dice, {} turns:", turns.len());
        println!(
            "  areas where the save has them: {all:?}, by kind {:?}",
            &areas[1..]
        );
        println!("  held regions [now, before, differ]: {sum:?}, passes {pass} of {dice}");
        println!("  each: {held:?}");
    }
}

/// Every project's turns left are what the original worked out for it and
/// kept in the save (`+0x38`), on all empires' lists.
#[test]
fn saved_projects_need_the_turns_the_original_says() {
    let files = saves();
    if files.is_empty() {
        return;
    }
    let install = moo3_data::install::Install::from_env().unwrap().unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let rules = moo3_sim::RaceRules::new(&rules, 2);
    let rules = &rules.research;
    let check = |files: &[std::path::PathBuf]| {
        let (mut checked, mut padded, mut newer) = (0, 0, 0);
        for path in files {
            let name = path.display().to_string();
            let data = std::fs::read(path).unwrap();
            let save = moo3_data::gam::Save::parse(&name, &data).unwrap();
            let tech = save.technology(&name).unwrap();
            for (slot, own) in tech.research.iter().enumerate() {
                if own.progress.is_empty() {
                    continue;
                }
                let slot = u8::try_from(slot).unwrap();
                let read = moo3_sim::original::research(&tech, slot, rules);
                for (rule, app) in rules.applications.iter().zip(&read.apps) {
                    let Some(p) = app.project.filter(|p| p.state == 2 && p.funding >= 2) else {
                        continue;
                    };
                    // Sabotage raises the cost and leaves the rate and the
                    // figure as they were until the next turn.
                    let percent = [0, 0, 25, 50, 75, 100, 125][usize::from(p.funding)];
                    if p.cost * p.percent * percent / 10_000 != p.rate {
                        continue;
                    }
                    let id = rule.id.trim();
                    let saved = own.progress.iter().find(|s| s.application.trim() == id);
                    let Some(saved) = saved.filter(|s| s.field_04 == slot) else {
                        continue;
                    };
                    let said = p.turns_left(moo3_sim::Edition::Original);
                    assert_eq!(said, i64::from(saved.field_38), "{name} {slot} {id}");
                    checked += 1;
                    let left = (p.cost - p.points + p.rate - 1) / p.rate;
                    padded += usize::from(said != left);
                    // Version 1.3 goes by the share before it is cut to
                    // whole points a turn, so it says up to two fewer for
                    // the cheapest.
                    let now = p.turns_left(moo3_sim::Edition::V1_3);
                    let left = left.max(1);
                    assert!(
                        (left - 2..=left).contains(&now),
                        "{name} {slot} {id}: {now}, needs {left}"
                    );
                    newer += usize::from(now != left);
                }
            }
        }
        (checked, padded, newer)
    };
    // A long game's saves are large: a few at a time.
    let (checked, padded, newer) = std::thread::scope(|s| {
        let parts = files.chunks(files.len().div_ceil(6));
        let parts: Vec<_> = parts.map(|p| s.spawn(move || check(p))).collect();
        parts
            .into_iter()
            .map(|p| p.join().unwrap())
            .fold((0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2))
    });
    println!("{checked} projects, {padded} not the turns they really need, {newer} in 1.3");
    assert!(checked > 0);
}

/// Buildings and areas destroyed in the turn before the save are still in
/// it, marked. They are gone from the loaded game; a spaceport or seat (slot
/// 2) is not cleared.
#[test]
fn what_was_destroyed_is_gone_from_a_loaded_save() {
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let config = common::config();
    let mut gone = 0;
    for path in saves {
        let file = path.to_string_lossy();
        let g = Save::parse(&file, &std::fs::read(&path).unwrap())
            .unwrap()
            .galaxy(&file)
            .unwrap();
        let state = common::load(&path, &config);
        for (star, system) in g.stars.iter().zip(&state.galaxy.systems) {
            for saved in &star.planets {
                let same = |p: &&moo3_sim::system::Planet| p.orbit == saved.body.field_0c[1];
                let Some(p) = system.iter().flat_map(|s| &s.planets).find(same) else {
                    continue;
                };
                for (r, region) in saved.regions.iter().zip(&p.body.regions) {
                    let areas = r.activities[..2].iter().flatten();
                    let (struck, stand): (Vec<_>, Vec<_>) = areas.partition(|a| a.field_0c[0] != 0);
                    let left = region.areas.0[..2].iter().flatten().count();
                    assert_eq!(left, stand.len(), "{file} {} {}", star.name, p.orbit);
                    gone += struck.len();
                }
            }
        }
    }
    eprintln!("{gone} destroyed areas");
}

/// An empire's ground equipment is the record in the save: what its
/// technologies give, but for an empire that broke away, which starts with the
/// lowest and has only what it learned itself (`0x4adbf0`). As until network
/// protocol 156 it has all of it.
#[test]
fn ground_equipment_is_what_the_save_has() {
    let saves = saves();
    if saves.is_empty() {
        eprintln!("skipped: no .gam files in the install's SaveGameFiles");
        return;
    }
    let config = common::config();
    let races = config.races.clone().unwrap();
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.breakaways_fully_equipped).unwrap();
    let (mut same, mut less) = (0, 0);
    for path in saves {
        let file = path.to_string_lossy();
        let data = std::fs::read(&path).unwrap();
        let players = Save::parse(&file, &data).unwrap().players(&file).unwrap();
        let load =
            |past| moo3_sim::GameState::from_original_by(&data, &file, &config, past).unwrap();
        let (state, old) = (load(moo3_sim::PastRules::default()), load(before));
        for (e, was) in state.empires.iter().zip(&old.empires) {
            // The New Orions are named by the port.
            let same_empire = |p: &&moo3_data::gam::players::Player| match e.id.0 {
                0 => p.slot == 0,
                _ => p.empire.name == e.name,
            };
            let p = players.iter().find(same_empire).unwrap();
            let rows = |g: moo3_sim::ground::Gear| {
                [g.armor_level, g.armor_material, g.shield, g.weapon].map(|r| r as u32)
            };
            let (now, all) = (e.tech.gear(&races.research), was.tech.gear(&races.research));
            assert_eq!(rows(now), p.empire.equipment, "{file} {}", e.name);
            assert_eq!(was.tech.own_gear, None, "{file} {}", e.name);
            assert_eq!(all.best(now), all, "{file} {}", e.name);
            assert_eq!(e.tech.own_gear.is_some(), now != all, "{file} {}", e.name);
            same += usize::from(now == all);
            less += usize::from(now != all);
        }
    }
    println!("{same} empires have what they know gives, {less} have less");
    assert!(same > 0);
}
