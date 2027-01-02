//! Star-system generation on the synthetic star sheet in moo3-data's test
//! fixtures (made-up numbers, not the game's).

#![allow(clippy::unwrap_used)]

use moo3_core::{stable_hash, Fixed, GameRng};
use moo3_data::RuleSet;
use moo3_sim::{StarMass, StarSystem};

/// Every border policy at total war, so that sides that meet fight
/// (pass 209, "Battle missions").
fn total_war(s: &mut moo3_sim::GameState) {
    for r in &mut s.diplomacy.relations {
        for side in &mut r.sides {
            side.border_policy = moo3_sim::diplomacy::TOTAL_WAR_FRONT;
        }
    }
}

fn sheet() -> moo3_data::rules::StarSheet {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let rules = RuleSet::from_dir(&dir).unwrap();
    moo3_data::rules::starsheet::load(&rules).unwrap()
}

fn generate(seed: u64, n: u64, mass: StarMass) -> Vec<StarSystem> {
    let s = sheet();
    (0..n)
        .map(|i| StarSystem::generate(&s, &mut GameRng::stream(seed, &[1, i]), mass).unwrap())
        .collect()
}

#[test]
fn same_seed_same_systems() {
    let a = generate(7, 200, StarMass::LowerBound);
    let b = generate(7, 200, StarMass::LowerBound);
    assert_eq!(a, b);
    assert_ne!(
        stable_hash(&a[..]),
        stable_hash(&generate(8, 200, StarMass::LowerBound)[..])
    );
}

/// A moon keeps the slot it was rolled for, with gaps where none came to be.
#[test]
fn moons_have_their_own_slots() {
    let systems = generate(3, 500, StarMass::LowerBound);
    let planets = || systems.iter().flat_map(|s| &s.planets);
    for p in planets() {
        assert_eq!(p.moon_slots.len(), p.moons.len());
        assert!(p.moon_slots.windows(2).all(|w| w[0] < w[1]));
        assert!(p.moon_slots.iter().all(|s| (1..=5).contains(s)));
    }
    assert!(planets().any(|p| !p.moon_slots.is_empty()));
}

#[test]
fn systems_respect_the_tables() {
    let systems = generate(3, 500, StarMass::LowerBound);
    let mut planets = 0;
    let mut moons = 0;
    for sys in &systems {
        let s = &sys.star;
        assert!(["I", "V"].contains(&s.luminosity_class.as_str()), "{s:?}");
        assert!(["A0", "A5", "K0", "K5"].contains(&s.spectral.as_str()));
        // The lower bound in the fixture is 2 for A and 0.5 for K.
        let lo = if s.spectral.starts_with('A') {
            Fixed::from_int(2)
        } else {
            Fixed::from_raw(1 << 15)
        };
        assert_eq!(s.mass, lo);
        assert!(s.age >= 0 && s.luminosity > Fixed::ZERO && s.radius > Fixed::ZERO);
        for p in &sys.planets {
            planets += 1;
            assert!(p.orbit >= s.first_orbit && p.orbit <= 8);
            let b = &p.body;
            assert!((1..=12).contains(&b.size));
            assert!(b.minerals <= 4 && b.biodiversity <= 4 && b.gravity <= 4);
            assert!(b.temperature >= Fixed::from_int(55) && b.temperature <= Fixed::from_int(2300));
            assert!(b.temperature_index >= 6);
            assert!(p.moons.len() <= 5);
            moons += p.moons.len();
            assert_eq!(b.regions.len(), usize::from(b.size));
            for r in &b.regions {
                assert!(r.terrain < 3 && (-2..=2).contains(&r.ecosystem));
                // Fixture weights: biodiversity 0 never gives very dense,
                // 4 never very sparse.
                assert!(!(b.biodiversity == 0 && r.ecosystem == 2));
                assert!(!(b.biodiversity == 4 && r.ecosystem == -2));
            }
            for m in &p.moons {
                assert!(m.size >= 1 && m.size <= b.size);
                assert_eq!(m.regions.len(), usize::from(m.size));
            }
        }
        // Orbits are consecutive from the first.
        for (i, p) in sys.planets.iter().enumerate() {
            assert_eq!(usize::from(p.orbit), usize::from(s.first_orbit) + i);
        }
    }
    assert!(planets > 500, "{planets} planets");
    assert!(moons > 0, "{moons} moons");
}

#[test]
fn interpolated_mass_stays_in_range() {
    for sys in generate(5, 300, StarMass::Interpolated) {
        let (lo, hi) = if sys.star.spectral.starts_with('A') {
            (Fixed::from_int(2), Fixed::from_int(3))
        } else {
            (Fixed::from_raw(1 << 15), Fixed::from_raw(52428))
        };
        assert!(sys.star.mass >= lo && sys.star.mass <= hi, "{:?}", sys.star);
    }
}

#[test]
fn homeworlds_follow_template_and_species() {
    use moo3_data::rules::homeworld::HomeworldKind;
    use moo3_sim::system::{HomeworldSpecies, Planet};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let hab = &g.habitability[0];
    let species = HomeworldSpecies {
        habitability: hab,
        gravity: 2,
    };
    let template = &g.homeworlds.for_difficulty(HomeworldKind::Standard, 2)[0];
    let mut sys = generate(9, 1, StarMass::LowerBound).remove(0);
    for i in 0..200 {
        let mut rng = GameRng::stream(9, &[2, i]);
        let p = Planet::homeworld(template, species, g.homeworlds.moon(0), 3, &mut rng);
        let b = &p.body;
        let dt = i64::from(b.temperature_index) - hab.temperature_factor;
        let da = i64::from(b.atmosphere) - hab.atmosphere_factor;
        assert!(dt.abs() <= 5 && da.abs() <= 5 && (dt, da) != (0, 0));
        assert_eq!(b.gravity, 2, "template says species gravity");
        assert_eq!(b.regions.len(), 5);
        assert_eq!(b.regions[0].population, Fixed::from_int(4));
        assert_eq!(p.moons.len(), 1);
        if i == 0 {
            sys.place_homeworld(&sheet(), p);
        }
    }
    let hw = sys.planets.iter().find(|p| p.orbit == 3).unwrap();
    assert!(hw.year > Fixed::ZERO && hw.body.regions[0].population == Fixed::from_int(4));
    assert!(sys.planets.windows(2).all(|w| w[0].orbit < w[1].orbit));
}

#[test]
fn golden_systems() {
    let h = stable_hash(&generate(42, 100, StarMass::LowerBound)[..]);
    assert_eq!(h, GOLDEN, "generation changed: {h:#x}");
}

// The hash takes in each region's and planet's specials (5.6) and the
// employed and staffing a planet's last turn left, and each planet's
// grants, upkeep, pollution, trade and the empire it collects system tax
// for (5.9).
const GOLDEN: u64 = 0x05ca_2f54_d2c6_3769;

/// On the shipped tables, when `MOO3_INSTALL_DIR` points at an install:
/// every roll lands on a table entry and the spread looks like the game's.
#[test]
fn real_tables_generate() {
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let rules = install.unwrap().rules().unwrap();
    let s = moo3_data::rules::starsheet::load(&rules).unwrap();
    let mut planets = 0usize;
    let mut moons = 0usize;
    let mut empty = 0usize;
    let mut classes = std::collections::BTreeMap::<String, usize>::new();
    for i in 0..2000 {
        let sys = StarSystem::generate(&s, &mut GameRng::stream(1, &[1, i]), StarMass::LowerBound)
            .unwrap_or_else(|| panic!("system {i} failed"));
        *classes
            .entry(sys.star.luminosity_class.clone())
            .or_default() += 1;
        if sys.planets.is_empty() {
            empty += 1;
        }
        planets += sys.planets.len();
        moons += sys.planets.iter().map(|p| p.moons.len()).sum::<usize>();
    }
    eprintln!("2000 systems: {planets} planets, {moons} moons, {empty} without planets, classes {classes:?}");
    assert!(planets > 2000);
}

#[test]
fn every_normal_star_gets_a_system() {
    use moo3_sim::{GalaxyConfig, GameState, StarKind};
    let config = GalaxyConfig {
        systems: Some(std::sync::Arc::new(sheet())),
        ..GalaxyConfig::default()
    };
    let g = GameState::new(3, &config).galaxy;
    assert_eq!(g.systems.len(), g.stars.len());
    for s in &g.stars {
        assert_eq!(g.system(s.id).is_some(), s.kind == StarKind::Normal);
    }
}

/// Each empire's best system moves to its starting star (`0x40ff40`): the
/// system, its star's name and class go with it; positions and lanes stay.
#[test]
fn best_systems_swap_to_starting_stars() {
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let mut config = GalaxyConfig {
        star_count: 80,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..3)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let s = GameState::with_empires(5, &config, &setups);
    config.races = None;
    let plain = GameState::with_empires(5, &config, &setups).galaxy;
    let g = &s.galaxy;
    assert_eq!(g.lanes, plain.lanes);
    for (a, b) in g.stars.iter().zip(&plain.stars) {
        assert_eq!((a.id, a.position, a.height), (b.id, b.position, b.height));
    }
    let mut names = g.names.clone();
    let mut before = plain.names.clone();
    names.sort();
    before.sort();
    assert_eq!(names, before, "names move with their systems");
    let mut moved = 0;
    for e in &s.empires[1..] {
        let home = e.home.expect("a starting star").0 as usize;
        let system = g.systems[home].as_ref().unwrap();
        let hw = system.planets.iter().find(|p| p.owner == Some(e.id));
        let hw = hw.expect("the homeworld is at the starting star");
        assert_eq!(e.capital, Some(hw.orbit));
        // The system came from the star that had its name before.
        let from = (0..plain.names.len())
            .find(|&j| {
                plain.names[j] == g.names[home]
                    && plain.systems[j].as_ref().map(|y| &y.star) == Some(&system.star)
            })
            .expect("the same star before the swap");
        let was = plain.systems[from].as_ref().unwrap();
        let others = |sys: &moo3_sim::system::StarSystem| -> Vec<u8> {
            sys.planets
                .iter()
                .map(|p| p.orbit)
                .filter(|&o| o != hw.orbit)
                .collect()
        };
        assert_eq!(others(system), others(was));
        moved += usize::from(from != home);
    }
    assert!(moved > 0, "some system moved");
}

/// Empires get a homeworld at their starting star, and its population grows
/// towards the limit and stays there.
#[test]
fn homeworlds_placed_growing_producing_and_taxed() {
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 80,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..3)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let total = |s: &GameState, e: u32| -> Fixed {
        s.galaxy
            .systems
            .iter()
            .flatten()
            .flat_map(|sys| &sys.planets)
            .filter(|p| p.owner.map(|o| o.0) == Some(e))
            .flat_map(|p| &p.body.regions)
            .fold(Fixed::ZERO, |a, r| a + r.population)
    };
    // The players: the New Orions' race is not in the test rules, so they
    // have no homeworld.
    let mut start = vec![Fixed::ZERO];
    assert!(s
        .galaxy
        .systems
        .iter()
        .flatten()
        .flat_map(|y| &y.planets)
        .all(|p| p.owner != Some(s.empires[0].id)));
    for e in &s.empires[1..] {
        // TESTRACE starts Representative; its species likes Corporate,
        // Democracy and Republicanism.
        assert!([5, 6, 8].contains(&e.government), "{}", e.government);
        assert!(e.taxes.empire > Fixed::ZERO && e.taxes.planet > Fixed::ZERO);
        let home = e.home.unwrap();
        let sys = s.galaxy.systems[home.0 as usize].as_ref().unwrap();
        let hw: Vec<_> = sys
            .planets
            .iter()
            .filter(|p| p.owner == Some(e.id))
            .collect();
        assert_eq!(hw.len(), 1, "one homeworld at the home star");
        assert_eq!(hw[0].body.regions.len(), 5);
        start.push(total(&s, e.id.0));
        assert!(start[e.id.0 as usize] > Fixed::ZERO);
    }
    // An empty senate, so research is the planets' alone (the senate's
    // dues are tested with the senate).
    s.senate = moo3_sim::senate::Senate::default();
    // Few enough turns that the made-up technologies have not yet sent the
    // economy out of all bounds (shares of such budgets round to nothing).
    for _ in 0..19 {
        s.advance_turn();
    }
    // The research ministry splits last turn's points.
    let last: Vec<i64> = s.empires.iter().map(|e| e.research).collect();
    let treasuries: Vec<i64> = s.empires.iter().map(|e| e.treasury).collect();
    s.advance_turn();
    // The ledger keeps the treasury each empire's turn started with and
    // the taxes it took.
    for (e, before) in s.empires.iter().zip(&treasuries).skip(1) {
        assert!(e.ledger.taxes > 0);
        // The update after the orders only pays out of it (no trade
        // without contact).
        assert!(e.ledger.start_treasury <= *before + e.trade_income.max(0));
        assert_eq!(e.ledger.debt_interest == 0, e.ledger.start_treasury >= 0);
    }
    let races = s.races.clone().unwrap();
    let race = races.race(0).unwrap();
    for e in &s.empires[1..] {
        let after = total(&s, e.id.0);
        assert!(after > start[e.id.0 as usize], "population grew");
        let sys = s.galaxy.systems[e.home.unwrap().0 as usize]
            .as_ref()
            .unwrap();
        let hw = sys.planets.iter().find(|p| p.owner == Some(e.id)).unwrap();
        // The people stay within the planet's room: the limit and the
        // tenth over it that growth works with.
        let limit = race.limit(&races.population, hw);
        let cap = (limit + limit.div_int(10)) * Fixed::from_int(hw.body.regions.len() as i64);
        assert!(after <= cap + Fixed::ONE, "{after} over {cap}");
        // On an owned planet a region with a poorer ecosystem holds
        // fewer; on one nobody owns every region holds the same.
        let none = moo3_sim::modifiers::Modifiers::default();
        let limits = race.region_limits(&races, hw, &none, &none);
        assert!(limits.iter().all(|l| *l <= limit));
        let poorest = hw.body.regions.iter().map(|r| r.ecosystem).min().unwrap();
        for (r, l) in hw.body.regions.iter().zip(&limits) {
            assert_eq!(*l == limit, r.ecosystem >= 2, "ecosystem {}", r.ecosystem);
            assert!(r.ecosystem > poorest || limits.iter().all(|o| l <= o));
        }
        let mut free = hw.clone();
        free.owner = None;
        let limits = race.region_limits(&races, &free, &none, &none);
        assert!(limits.iter().all(|l| *l == limit));
        // `MaxPop` adds to every region's base, `MnMaxPop` raises the floor.
        let mut more = moo3_sim::modifiers::Modifiers::default();
        more.push(
            moo3_sim::modifiers::Tag::new("MaxPop"),
            moo3_sim::modifiers::Combine::Add,
            Fixed::from_int(2),
        );
        assert!(race.limit_with(&races.population, hw, &more) > limit);
        // A building with `MaxPop` (the Residential Metroplex) raises its
        // own region's limit only.
        let mut races = (*races).clone();
        let metroplex = moo3_sim::modifiers::Tag::new(&races.research.applications[0].id);
        races.research.applications[0]
            .values
            .push(moo3_sim::modifiers::Entry {
                tag: moo3_sim::modifiers::Tag::new("MaxPop"),
                op: moo3_sim::modifiers::Combine::Add,
                value: Fixed::ONE,
            });
        let race = races.race(0).unwrap();
        let mut built = hw.clone();
        built.body.regions[0].buildings.push(metroplex);
        let before = race.region_limits(&races, hw, &none, &none);
        let after = race.region_limits(&races, &built, &none, &none);
        assert!(after[0] > before[0]);
        assert_eq!(after[1..], before[1..]);
        // The template's economy areas are in place and the planet produces.
        assert!(hw.body.regions.iter().any(|r| r.areas.iter().count() > 0));
        assert!(hw.economy.minerals > Fixed::ZERO);
        assert!(hw.economy.research > Fixed::ZERO);
        // The viceroy has raised the planet's tax rate. The planet keeps
        // what it raises and buys research with it; the empire rate pays
        // the treasury.
        assert!(hw.tax_rate > Fixed::ZERO);
        assert!(hw.tax_rate <= Fixed::from_int(45).div_int(100));
        assert!(hw.budget.income > 0);
        assert!(hw.budget.research_points > 0);
        // The budget's additional research buys more on top.
        assert!(e.research >= hw.budget.research_points);
        assert!(e.treasury > 0);
        // The fixture has one school with one field: the AI puts all of
        // this turn's points there, and the field has climbed levels.
        assert_eq!(e.tech.schools.len(), 1);
        let field = e.tech.fields[0];
        assert_eq!(field.allocation, last[e.id.0 as usize]);
        assert!(field.points > 0);
        assert!(field.level > 1, "level {}", field.level);
        // TstPlate needs Fixtr level 0 and is kept in every tree: known
        // from the start. TstLab01 needs Fixtr 2 to 4 (its first level
        // moves by one either way), well below the level reached by now,
        // so when it is in the tree it is known too.
        // Map order puts TstLab01 ("ab01") before TstPlate ("late").
        let plate = &e.tech.apps[1];
        assert!(plate.in_tree);
        assert_eq!(
            plate.project.unwrap().state,
            moo3_sim::projects::state::COMPLETE
        );
        let lab = &e.tech.apps[0];
        assert!((2..=4).contains(&lab.first_level));
        if lab.in_tree {
            let p = lab.project.unwrap();
            assert_eq!(p.state, moo3_sim::projects::state::COMPLETE);
            assert!(p.points >= p.cost && p.turns > 0);
        } else {
            assert!(lab.project.is_none());
        }
    }
}

/// CUSTOMIZE: a race's picks cost points, and the race a player builds
/// takes the options' modifiers and its picked government series.
#[test]
fn diplomacy_research_points_reach_the_next_turns_research() {
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 80,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    // No senate and no contact: nothing else adds to research.
    s.senate = moo3_sim::senate::Senate::default();
    for _ in 0..3 {
        s.advance_turn();
    }
    assert!(s.empires.iter().all(|e| e.research_brought == 0));
    // What last turn's diplomacy added (the senate's trade, research
    // agreements) is part of last turn's points, which the step after the
    // orders spends. The turn's own points start afresh.
    let mut with = s.clone();
    with.empires[1].research += 1000;
    with.empires[1].research_brought = 1000;
    s.advance_turn();
    with.advance_turn();
    assert_eq!(with.empires[1].research, s.empires[1].research);
    assert_eq!(with.empires[1].research_brought, 0);
    let spent =
        |s: &GameState| -> i64 { s.empires[1].tech.fields.iter().map(|f| f.allocation).sum() };
    assert!(spent(&with) > spent(&s));
}

#[test]
fn custom_race_picks() {
    use moo3_core::EmpireId;
    use moo3_sim::homeworld::PickError;
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let races = RaceRules::new(&g, 2);
    // TESTRACE: Representative and Bold cost it nothing; Keen costs 5 and
    // Lucky is not for it.
    let own = races.default_picks(0).unwrap();
    assert_eq!(own, [1, 0, 0]);
    let same = races.customised(0, &own).unwrap();
    assert_eq!(same.race.picks, races.races[0].picks);
    assert_eq!(same.race.creativity, races.races[0].creativity);
    assert_eq!(same.series, Some(2));
    // Absolutist (10) paid for by Plain (-10).
    let picks = [0, 1, 0];
    assert_eq!(races.spent(0, &picks), Ok(0));
    let c = races.customised(0, &picks).unwrap();
    assert_eq!(c.series, Some(1));
    assert_eq!(c.race.creativity.len(), 1);
    assert_eq!(c.race.creativity[0].tag, "TechKnow");
    // Keen fits the race's 5 points; Collectivist does not.
    assert_eq!(races.spent(0, &[1, 0, 1]), Ok(5));
    assert!(races.customised(0, &[1, 0, 1]).is_ok());
    assert_eq!(
        races.customised(0, &[2, 0, 0]),
        Err(PickError::Points {
            spent: 20,
            points: 5
        })
    );
    assert_eq!(
        races.customised(0, &[1, 0, 0b10]),
        Err(PickError::Option { table: 2 })
    );
    assert_eq!(
        races.customised(0, &[1, 0, 0b100]),
        Err(PickError::Option { table: 2 })
    );
    assert_eq!(
        races.customised(0, &[1, 9, 0]),
        Err(PickError::Option { table: 1 })
    );
    assert_eq!(races.customised(0, &[1]), Err(PickError::Count));

    // Its people take the picks along wherever they live, and are not
    // those of the race's other empires.
    let mut mixed = (*races).clone();
    let c = races.customised(0, &[1, 0, 1]).unwrap();
    mixed.custom.push(moo3_sim::homeworld::CustomRace {
        empire: EmpireId(3),
        race: c.race.clone(),
        series: c.series,
        homeworld: c.homeworld,
    });
    let people = |id| moo3_sim::migration::people_of(&mixed.race_for(EmpireId(id), 0).unwrap());
    let (changed, plain) = (people(3), people(1));
    assert_eq!((changed.species, plain.species), (0, 0));
    assert_eq!((changed.race, plain.race), (7, 0));
    assert_eq!(plain, people(2));
    assert_eq!(mixed.people(changed).unwrap().race, &c.race);
    assert_eq!(mixed.people(plain).unwrap().race, &races.races[0]);

    // In a game the custom race is the player's own; the others keep
    // theirs.
    let config = GalaxyConfig {
        star_count: 80,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(races.clone()),
        ..GalaxyConfig::default()
    };
    let setup = |picks: Option<Vec<u32>>| EmpireSetup {
        name: "Testers".into(),
        controller: Controller::Ai,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks,
    };
    let s = GameState::with_empires(5, &config, &[setup(Some(picks.to_vec())), setup(None)]);
    let rules = s.races.as_ref().unwrap();
    let series = |id| rules.race_for(EmpireId(id), 0).and_then(|r| r.series);
    assert_eq!(series(1), Some(1));
    assert_eq!(series(2), Some(2));
    assert_eq!(rules.custom.len(), 1);
    // Picks the race may not have are left out.
    let s = GameState::with_empires(5, &config, &[setup(Some(vec![2, 0, 0]))]);
    assert!(s.races.as_ref().unwrap().custom.is_empty());
}

/// Every one of the 16 playable races is a race choice: the first eight
/// are each species group's first race, and the rest the groups' later
/// races, in the order the rules list them.
#[test]
fn real_race_choices_reach_every_race() {
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let races = moo3_sim::RaceRules::new(&g, 2);
    let name = |c: u8| races.race(c).map(|i| i.race.name.clone());
    let mut names: Vec<String> = (0..=u8::MAX)
        .filter(|&c| c != moo3_sim::empire::ELDER_RACE)
        .filter_map(name)
        .collect();
    assert_eq!(names.len(), 16, "{names:?}");
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 16);
    let choice = moo3_sim::empire::race_choice;
    assert_eq!(name(choice(0, 0)).as_deref(), Some("HUMAN"));
    assert_eq!(name(choice(0, 1)).as_deref(), Some("EVON"));
    assert_eq!(name(choice(0, 2)).as_deref(), Some("PSILON"));
    assert_eq!(name(choice(1, 1)).as_deref(), Some("CYNOID"));
    assert_eq!(name(choice(7, 0)).as_deref(), Some("ITHKUL"));
    assert_eq!(name(choice(7, 1)), None);
    // Every race's own Senate pick is random but the Ithkul's, who never sit
    // (`0x6c9410`).
    for c in (0..=u8::MAX).filter(|&c| name(c).is_some() && c != moo3_sim::empire::ELDER_RACE) {
        let want = match c == choice(7, 0) {
            true => moo3_sim::StartPreference::Outer,
            false => moo3_sim::StartPreference::Either,
        };
        assert_eq!(races.start(c), want, "{:?}", name(c));
    }
    // CUSTOMIZE opens on each race's own picks: they cost nothing, and
    // make the race over as it was.
    for c in (0..=u8::MAX).filter(|&c| c != moo3_sim::empire::ELDER_RACE) {
        let Some(own) = races.race(c) else {
            continue;
        };
        let picks = races.default_picks(c).unwrap();
        assert_eq!(races.spent(c, &picks), Ok(0), "{}", own.race.name);
        let made = races.customised(c, &picks).unwrap();
        assert_eq!(made.series, own.series, "{}", own.race.name);
        assert_eq!(made.race.picks, own.race.picks, "{}", own.race.name);
        assert_eq!(
            made.race.creativity, own.race.creativity,
            "{}",
            own.race.name
        );
    }
    let config = moo3_sim::GalaxyConfig {
        star_count: 60,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(races.clone()),
        ..moo3_sim::GalaxyConfig::default()
    };
    // The homeworld picks set its minerals and biodiversity (`_PMine` and
    // `_BioD`): the third options are poor and similar, 1 and 1.
    for (seed, option, value) in [(4, 2, 1), (5, 2, 1), (4, 1, 2), (5, 1, 2)] {
        let mut picks = races.default_picks(0).unwrap();
        for (t, pick) in races.picks.tables.iter().zip(&mut picks) {
            if ["RacePlanetMineral", "RacePlanetBiodiversity"].contains(&t.table.as_str()) {
                *pick = option;
            }
        }
        let me = moo3_sim::EmpireSetup {
            name: "Poor".into(),
            controller: moo3_sim::Controller::Ai,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: Some(picks),
        };
        let s = moo3_sim::GameState::with_empires(seed, &config, &[me]);
        let home = s.empires[1].home.unwrap();
        let system = s.galaxy.systems[home.0 as usize].as_ref().unwrap();
        let p = system
            .planets
            .iter()
            .find(|p| p.owner == Some(moo3_core::EmpireId(1)));
        let body = &p.unwrap().body;
        assert_eq!((body.minerals, body.biodiversity), (value, value));
    }
    // Empires of the later races get homeworlds and play turns.
    let setups: Vec<_> = [choice(0, 2), choice(3, 1), choice(6, 1), choice(4, 1)]
        .iter()
        .map(|&race| moo3_sim::EmpireSetup {
            name: format!("R{race}"),
            controller: moo3_sim::Controller::Ai,
            start: Default::default(),
            race,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = moo3_sim::GameState::with_empires(4, &config, &setups);
    for e in &s.empires[1..] {
        assert!(e.home.is_some(), "{} has a home", e.name);
    }
    for _ in 0..5 {
        s.advance(&[]);
    }
    assert_eq!(s.empires.iter().filter(|e| e.alive).count(), 5);
}

/// The shipped schools and fields, in the original's map order, and the
/// first level's cost.
#[test]
fn real_research_rules() {
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let rules = install.unwrap().rules().unwrap();
    let g = rules.game_rules().unwrap();
    let r = moo3_sim::research::ResearchRules::new(&g.tech, &g.research, &g.modifier_scale);
    // 87 `Achieve` technologies, a few without values; ten others with
    // global tags (`DlayTech`).
    let with_effects = r
        .applications
        .iter()
        .filter(|a| !a.effects.is_empty())
        .count();
    assert!((80..=100).contains(&with_effects), "{with_effects}");
    assert!(r
        .lower_better
        .contains(&moo3_sim::modifiers::Tag::new("Cost")));
    let ids = |v: Vec<&str>| v.into_iter().map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(
        r.schools.iter().map(|s| s.id.clone()).collect::<Vec<_>>(),
        ids(vec!["EB", "MC", "EN", "BS", "PS", "SS"])
    );
    assert_eq!(
        r.fields.iter().map(|f| f.id.clone()).collect::<Vec<_>>(),
        ids(vec![
            "SocSc", "BioSc", "Energ", "MthCm", "Antar", "Const", "Ecnmy"
        ])
    );
    assert!(r.fields.iter().all(|f| f.school.is_some()));
    // 81.30081301 x 1.318^2, each product floored: 141.23.
    let economy = r.fields.iter().find(|f| f.id == "Ecnmy").unwrap();
    assert_eq!(moo3_sim::research::level_cost(economy, 2), 141);
    assert_eq!(r.applications.len(), g.tech.applications.len());
    assert!(r.applications.iter().filter(|a| a.keep).count() > 50);
    // Humans pick Normal creativity: TechKnow += 8 on top of Techs 66.
    let human = &g.races[0];
    assert_eq!(human.techs, Some(66));
    assert_eq!(human.creativity.len(), 1);
    assert_eq!(human.creativity[0].tag, "TechKnow");
    // Every premade race gets its default picks from all the pick tables,
    // creativity among them; some races manufacture better (`CemprPop`).
    let premade = || g.races.iter().filter(|r| r.ui_species.is_some());
    assert!(premade().all(|r| r.creativity.iter().all(|m| r.picks.contains(m))));
    assert!(premade().all(|r| r.picks.len() > r.creativity.len()));
    assert!(premade().any(|r| r.picks.iter().any(|m| m.tag == "CemprPop")));
    let res = moo3_sim::research::Research::new(&r);
    assert_eq!(
        res.schools.iter().map(|s| s.slider).collect::<Vec<_>>(),
        vec![17, 17, 17, 17, 16, 16]
    );
}

#[test]
fn research_orders_move_sliders_and_funding() {
    use moo3_sim::{
        Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer,
        RaceRules, Rejection,
    };
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 80,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: if i == 0 {
                Controller::Human
            } else {
                Controller::Ai
            },
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    s.advance_turn();
    let rules = s.races.clone().unwrap();
    let school = rules.research.schools[0].id.clone();
    let field = rules
        .research
        .fields
        .iter()
        .find(|f| f.school == Some(0))
        .unwrap()
        .id
        .clone();
    let me = s.empires[1].id;
    let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
    b.push(Command::SetSchoolSlider {
        school: school.clone(),
        slider: 60,
        raw: true,
    })
    .push(Command::SetFieldSlider {
        field: field.clone(),
        slider: 100,
        raw: true,
    })
    .push(Command::SetSchoolSlider {
        school: "Nope".into(),
        slider: 10,
        raw: false,
    })
    .push(Command::SetFieldSlider {
        field,
        slider: 101,
        raw: false,
    })
    .push(Command::SetResearchFunding {
        technology: "TstPlate".into(),
        level: 6,
    });
    let report = s.advance(&[b]);
    let mine: Vec<_> = report
        .rejected
        .iter()
        .filter(|r| r.issuer == Issuer::Empire(me))
        .collect();
    // An unknown school, a slider over 100, and a known technology.
    assert_eq!(mine.len(), 3, "{mine:?}");
    assert_eq!(
        mine.iter().map(|r| r.command).collect::<Vec<_>>(),
        vec![Some(2), Some(3), Some(4)]
    );
    assert!(mine
        .iter()
        .all(|r| matches!(r.reason, Rejection::Invalid(_))));
    let e = &s.empires[1];
    assert_eq!(e.tech.schools[0].slider, 60);
    let f = rules
        .research
        .fields
        .iter()
        .position(|f| f.school == Some(0))
        .unwrap();
    assert_eq!(e.tech.fields[f].slider, 100);
}

/// A detachment of `owner`'s free starships at `star`, for tests that need
/// a computer empire's: only persons start with task forces.
#[allow(clippy::expect_used)]
fn give_task_force(
    s: &mut moo3_sim::GameState,
    owner: moo3_core::EmpireId,
    star: moo3_core::StarId,
) -> moo3_core::TaskForceId {
    let rules = s.fleet_rules.clone().unwrap();
    let designs = s.empire(owner).unwrap().designs.clone();
    (0..7)
        .find_map(|mission| {
            moo3_sim::fleet::form_task_force(
                &rules.task_forces,
                moo3_sim::fleet::ShipOrder::FastestFirst,
                &mut s.fleets,
                owner,
                &designs,
                star,
                mission,
                0,
                0,
                None,
            )
        })
        .expect("free starships")
}

/// A galaxy config with the fixture's starting ships, every design at
/// warp speed 40.
fn fleet_config() -> moo3_sim::GalaxyConfig {
    use moo3_sim::fleet::{Design, FleetRules, HullKind, StartRow};
    use moo3_sim::{GalaxyConfig, RaceRules};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let design = |name: &str, kind, mission| {
        Some(Design {
            data: None,
            name: name.into(),
            kind,
            mission,
            warp_speed: moo3_core::Fixed::from_int(40),
            colony_pods: i64::from(name == "Colony"),
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: moo3_core::Fixed::ZERO,
            cost: moo3_core::Fixed::from_int(50),
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        })
    };
    // Designs for the fixture's four rows, by ship mission: 1 lookout,
    // 2 settler, 3 guard.
    let made = [
        design("Colony", HullKind::Star, 2),
        design("Scout", HullKind::Star, 1),
        design("Guard", HullKind::System, 3),
        design("Special", HullKind::Star, 0),
    ];
    let fleet = FleetRules {
        start: g
            .starting_ships
            .designs
            .iter()
            .zip(made)
            .map(|(r, design)| StartRow {
                design,
                count: r.count,
                species: r.species,
                race: r.race,
            })
            .collect(),
        start_task_forces: g.starting_ships.task_forces.clone(),
        task_forces: g.task_forces.clone(),
        travel: moo3_sim::travel::TravelCosts::from_data(&g.star_lanes.speed),
        colonists: moo3_sim::colonize::Colonists::from_data(&g.colonists),
        weapons: Vec::new(),
        design: None,
        maintenance: g.maintenance,
        unit_prices: moo3_sim::ground::unit_prices(&g.tech),
        scrap_values: g.scrap_values,
        guardian: None,
    };
    GalaxyConfig {
        star_count: 80,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(fleet)),
        ..GalaxyConfig::default()
    }
}

/// Each empire gets the starting rows meant for every empire (the special
/// row is for another species), its ships at home, and task forces from
/// its free star ships until they run out.
#[test]
fn starting_ships_and_task_forces() {
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let config = fleet_config();
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: if i == 1 {
                Controller::Human
            } else {
                Controller::Ai
            },
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let s = GameState::with_empires(5, &config, &setups);
    let e = &s.empires[2];
    let names: Vec<_> = e.designs.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["Colony", "Scout", "Guard"]);
    let ships: Vec<_> = s.fleets.ships.iter().filter(|x| x.owner == e.id).collect();
    assert_eq!(ships.len(), 7);
    assert!(ships.iter().all(|x| Some(x.star) == e.home));
    let forces: Vec<_> = s
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.owner == e.id)
        .collect();
    // One settler detachment; one lookout group from the scout (a
    // picket) and the other colony ship (core, to fill it up); the other
    // two lookout groups find no ships.
    assert_eq!(forces.len(), 2);
    assert_eq!(forces[0].name, "Fix Settlers");
    assert_eq!(forces[0].rings.core.len(), 1);
    assert_eq!(forces[1].name, "Fix Lookouts");
    assert_eq!(forces[1].stealth, 1);
    assert_eq!(
        (forces[1].rings.core.len(), forces[1].rings.pickets.len()),
        (1, 1)
    );
    // A computer empire keeps its ships in the reserve (`0x6383b0` runs for
    // persons only).
    let computer = s.empires[1].id;
    assert!(s.fleets.ships.iter().any(|x| x.owner == computer));
    assert!(s.fleets.task_forces.iter().all(|t| t.owner != computer));
    let in_forces = ships.iter().filter(|x| x.task_force.is_some()).count();
    assert_eq!(in_forces, 3, "the guards stay in the system");
}

/// A new game's first ledger has the starting ships at what they cost in the
/// reserve, though they are in task forces when the turn opens: the
/// military forms those once the turn's costs are kept (`0x6383b0`). Earlier
/// builds formed them first, and their games start so again.
#[test]
fn the_first_turn_pays_for_ships_in_the_reserve() {
    use moo3_data::rules::fleet::upkeep;
    use moo3_sim::{Controller, EmpireSetup, GameState, PastRules};
    let mut config = fleet_config();
    let fleet = std::sync::Arc::make_mut(config.fleet.as_mut().unwrap());
    // What a ship costs in the reserve and in service.
    fleet.maintenance = [moo3_core::Fixed::ZERO; 10];
    fleet.maintenance[upkeep::SHIPS_IN_RESERVE] = moo3_core::Fixed::parse_decimal("0.1").unwrap();
    fleet.maintenance[upkeep::SHIPS_IN_SERVICE] = moo3_core::Fixed::parse_decimal("0.5").unwrap();
    let setup = EmpireSetup {
        name: "P".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    };
    let begun = |past| GameState::with_empires_by(5, &config, std::slice::from_ref(&setup), past);
    let now = begun(PastRules::default());
    let me = &now.empires[1];
    let forces = |s: &GameState| {
        s.fleets
            .task_forces
            .iter()
            .filter(|t| t.owner == me.id)
            .count()
    };
    assert_eq!(forces(&now), 2);
    assert!(me.maintenance > 0);
    assert_eq!(me.maintenance, now.kept_unit_upkeep(me.id));
    assert!(me.maintenance < now.unit_upkeep(me.id));
    let past = PastRules::ALL.into_iter().find(|p| p.starts_in_task_forces);
    let before = begun(past.unwrap());
    assert_eq!(forces(&before), 2);
    assert_eq!(before.empires[1].maintenance, before.unit_upkeep(me.id));
}

/// Forming a task force takes the empire's free starships at the star;
/// with none there (the guards are system ships) it is refused.
#[test]
fn forming_a_task_force_needs_free_starships() {
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let config = fleet_config();
    let setups = [EmpireSetup {
        name: "P".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(5, &config, &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    let before = s.fleets.task_forces.len();
    let order = CommandBuffer {
        issuer: Issuer::Empire(me),
        turn: s.turn,
        commands: vec![Command::FormTaskForce {
            star: home,
            mission: 1,
            size: 0,
        }],
    };
    let r = s.advance(&[order]);
    assert_eq!(r.rejected.len(), 1);
    assert_eq!(s.fleets.task_forces.len(), before);
}

/// A computer empire sends its colony ship to settle a planet it has
/// scanned in a nearby system: its settlers get a route and a target, and
/// within a few turns it owns one more planet.
#[test]
fn computer_empires_send_colony_ships() {
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let mut config = fleet_config();
    // The fixture's missions stop at 2; a colony task force is mission 6.
    let missions = &mut std::sync::Arc::make_mut(config.fleet.as_mut().unwrap())
        .task_forces
        .missions;
    let settle = missions[2].clone();
    missions.resize(7, settle);
    let setups = [EmpireSetup {
        name: "AI".into(),
        controller: Controller::Ai,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(5, &config, &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    // Its scouts are not ported yet: explore the systems near home for it.
    let mut near = vec![home];
    for _ in 0..2 {
        let more: Vec<_> = s
            .galaxy
            .lanes
            .iter()
            .filter_map(|l| {
                if near.contains(&l.from) {
                    Some(l.to)
                } else if near.contains(&l.to) {
                    Some(l.from)
                } else {
                    None
                }
            })
            .collect();
        for x in more {
            if !near.contains(&x) {
                near.push(x);
            }
        }
    }
    for &x in &near {
        s.fog.explore(&mut s.galaxy, me, x);
    }
    // As a turn that ended with this map would have found.
    s.empires[1].may_settle = true;
    let owned = |s: &GameState| {
        s.galaxy
            .systems
            .iter()
            .flatten()
            .flat_map(|x| &x.planets)
            .filter(|p| p.owner == Some(me))
            .count()
    };
    let before = owned(&s);
    let r = s.advance(&[]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    let settlers = s
        .fleets
        .task_forces
        .iter()
        .find(|t| t.owner == me && t.mission == 6)
        .unwrap();
    let target = settlers.colonize.or_else(|| {
        // It may have landed already, at home.
        settlers.disbanded.then_some((home, 0))
    });
    let (star, _) = target.expect("the settlers got no target");
    assert!(near.contains(&star), "the target is not in explored space");
    for _ in 0..20 {
        let r = s.advance(&[]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    }
    assert!(owned(&s) > before, "no planet was settled");
}

/// What a planet is worth to a computer's colony ship goes by the people
/// aboard: where natives fill every region only a ship of theirs goes
/// (`0x4622c0`, network protocol 126).
#[test]
fn colony_ships_go_where_the_people_aboard_may_live() {
    use moo3_core::{Fixed, StarId};
    use moo3_sim::{Command, Controller, EmpireSetup, GameState};
    let mut config = fleet_config();
    let missions = &mut std::sync::Arc::make_mut(config.fleet.as_mut().unwrap())
        .task_forces
        .missions;
    let settle = missions[2].clone();
    missions.resize(7, settle);
    let setups = [EmpireSetup {
        name: "AI".into(),
        controller: Controller::Ai,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(5, &config, &setups);
    let me = s.empires[1].id;
    for star in 0..s.galaxy.stars.len() {
        s.fog.explore(&mut s.galaxy, me, StarId(star as u32));
    }
    s.empires[1].may_settle = true;
    let planets = s.galaxy.systems.iter_mut().flatten();
    for p in planets.flat_map(|x| &mut x.planets) {
        for r in p.body.regions.iter_mut().filter(|_| p.owner.is_none()) {
            r.population = Fixed::ONE;
            r.people = Some(NATIVES);
            r.holder = None;
        }
    }
    let goes = |s: &GameState| {
        moo3_sim::ai::orders(s, me).iter().any(|c| {
            matches!(
                c,
                Command::Colonize { .. }
                    | Command::FormColonyTaskForce { .. }
                    | Command::SettleInSystem { .. }
            )
        })
    };
    assert!(!goes(&s), "its own people have nowhere to live");
    for ship in s.fleets.ships.iter_mut().filter(|x| x.owner == me) {
        ship.people = Some(NATIVES);
    }
    assert!(goes(&s), "the natives' kin do");
}

/// A computer empire's scouts head out to unexplored stars, and with what
/// they find its settlers get somewhere to go: no help needed.
#[test]
fn real_computer_empires_scout_then_settle() {
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 60,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "AI".into(),
        controller: Controller::Ai,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(5, &config, &setups);
    let me = s.empires[1].id;
    let explored = |s: &GameState| {
        (0..s.galaxy.stars.len())
            .filter(|&x| s.fog.is_explored(me, moo3_core::StarId(x as u32)))
            .count()
    };
    let owned = |s: &GameState| {
        s.galaxy
            .systems
            .iter()
            .flatten()
            .flat_map(|x| &x.planets)
            .filter(|p| p.owner == Some(me))
            .count()
    };
    let (seen, had) = (explored(&s), owned(&s));
    let r = s.advance(&[]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    let scouts: Vec<_> = s
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.owner == me && t.mission == 4)
        .collect();
    assert!(!scouts.is_empty());
    assert!(
        scouts.iter().any(|t| t.travel.is_some()
            || !t.route.is_empty()
            || t.star != s.empires[1].home.unwrap()),
        "no scout set off"
    );
    for _ in 0..30 {
        let r = s.advance(&[]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    }
    assert!(
        explored(&s) > seen + 2,
        "the scouts explored {} stars",
        explored(&s) - seen
    );
    assert!(owned(&s) > had, "no planet was settled");
}

#[test]
fn real_new_orions_strike_an_empire_they_marked() {
    use moo3_sim::{
        Command, Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 60,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "AI".into(),
        controller: Controller::Ai,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(7, &config, &setups);
    let target = s.empires[1].id;
    for _ in 0..3 {
        s.advance(&[]);
    }
    // Only an empire that went to war with them is ever marked, and only at
    // war do they fight their way to its planet.
    for r in &mut s.diplomacy.relations {
        r.stance = moo3_sim::diplomacy::Stance::War;
    }
    // Nobody is marked: no strike.
    assert!(s.empires[0].smackdowns > 5);
    s.empires[0].smackdown = Some(target);
    let mut punished = false;
    for _ in 0..5 {
        let r = s.advance(&[]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        punished |= r
            .applied
            .iter()
            .any(|(_, c)| *c == Command::PunishEmpire { target });
        if punished {
            break;
        }
    }
    assert!(punished);
    assert_eq!(s.empires[0].smackdown, None);
    assert!(s.empires[0].smackdowns <= 1);
    assert_eq!(s.empires[1].smackdowns, 1);
    // The strike force is on its way, with the attack duty against it.
    assert!(s.fleets.task_forces.iter().any(|tf| {
        tf.owner == s.empires[0].id
            && tf.active()
            && tf
                .duty
                .as_ref()
                .is_some_and(|d| d.kind == 5 && d.against == Some(target))
    }));
    // It reaches the planet, bombards it and breaks up; the punishment
    // is cleared.
    let mut arrived = false;
    for _ in 0..20 {
        let r = s.advance(&[]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        if s.empires[1].smackdowns == 0 {
            let orions = s.empires[0].id;
            let struck = |a: &&moo3_sim::bombardment::Attack| a.by == orions && a.owner == target;
            let attack = r.attacks.iter().find(struck).unwrap();
            assert!(attack.now().population < attack.before.population);
            let sent = |tf: &&moo3_sim::fleet::TaskForce| {
                tf.owner == orions && tf.active() && tf.strike_orbit.is_some()
            };
            assert_eq!(s.fleets.task_forces.iter().find(sent), None);
            arrived = true;
            break;
        }
    }
    assert!(arrived);
    assert_eq!(s.empires[1].smackdowns, 0);
}

/// A star across a wormhole from one a computer empire has explored is one
/// its scouts go to, though no lane leads there. The New Orions explore
/// nothing.
#[test]
fn real_computer_empires_scout_through_wormholes() {
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 60,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "AI".into(),
        controller: Controller::Ai,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(5, &config, &setups);
    let (me, home) = (s.empires[1].id, s.empires[1].home.unwrap());
    let nobodys = |x: &usize| {
        let system = s.galaxy.systems[*x].as_ref();
        system.is_some_and(|y| y.planets.iter().all(|p| p.owner.is_none()))
            && !s.fog.is_explored(me, moo3_core::StarId(*x as u32))
    };
    let far = (0..s.galaxy.stars.len()).rev().find(nobodys).unwrap();
    let far = moo3_core::StarId(far as u32);
    // The one way out of its home is the wormhole.
    s.galaxy.lanes.retain(|l| l.from != home && l.to != home);
    s.galaxy.wormholes = vec![moo3_sim::galaxy::Wormhole {
        a: far,
        b: home,
        two_way: false,
        length: 5,
    }];
    s.fog.lanes = vec![[0; 2]; s.galaxy.lanes.len()];
    let sent = |s: &GameState, by| {
        let scouts = s.fleets.task_forces.iter().filter(|t| {
            let kind = t.duty.map(|d| d.kind);
            t.owner == by && kind == Some(moo3_sim::fleet::duty::EXPLORE)
        });
        scouts.count()
    };
    let mut before = s.clone();
    let past = moo3_sim::PastRules {
        wormholes_unscouted: true,
        orions_explore: true,
        ..Default::default()
    };
    let r = s.advance(&[]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    let r = before.advance_by(&[], past);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    assert_eq!(sent(&s, me), 1);
    assert!(s.fog.is_explored(me, far), "it came through the same turn");
    assert_eq!(sent(&before, me), 0);
    assert_eq!(sent(&s, s.empires[0].id), 0);
    assert!(sent(&before, s.empires[0].id) > 0);
}

/// With artifacts still out, a computer empire with enough ready
/// warships forms a task force and sends it on an Antaran expedition. The
/// New Orions, with far more of them, never do.
#[test]
fn real_computer_empires_send_expeditions() {
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 60,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "AI".into(),
        controller: Controller::Ai,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(7, &config, &setups);
    assert!(s.antarans.expeditions.is_empty());
    for _ in 0..3 {
        let r = s.advance(&[]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    }
    assert!(s.antarans.expeditions.is_empty(), "neither has sent one");
    // A hundred more of a warship it has.
    let me = s.empires[1].id;
    let one = {
        let designs = &s.empires[1].designs;
        let star = |d: &moo3_sim::fleet::Design| d.kind == moo3_sim::fleet::HullKind::Star;
        let warship = |x: &&moo3_sim::fleet::Ship| {
            let d = &designs[usize::from(x.design)];
            x.owner == me && !x.gone && star(d) && d.mission < 7
        };
        s.fleets.ships.iter().find(warship).unwrap().clone()
    };
    for _ in 0..100 {
        let id = moo3_core::ShipId(s.fleets.ships.len() as u32);
        s.fleets.ships.push(moo3_sim::fleet::Ship {
            id,
            task_force: None,
            regroup: 0,
            ..one.clone()
        });
    }
    let expedition = |by| moo3_sim::military_ai::expedition(&s, by, &[]);
    assert_eq!(expedition(s.empires[0].id), None);
    assert!(expedition(me).is_some());
    let r = s.advance(&[]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    let x = s.antarans.expeditions.first().expect("one was sent");
    let tf = &s.fleets.task_forces[x.task_force.0 as usize];
    assert!(tf.expedition && tf.owner == me && x.empire == me);
    assert!(tf.mission <= 4, "a warship task force: {}", tf.mission);
}

/// A computer empire orders ships and troops at its colonies; the colony
/// ships it builds form task forces and go on to settle planets.
#[test]
fn real_computer_empires_order_ships() {
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    assert!(g.military_build.urgency[0] > 0);
    assert_eq!(g.military_build.border_policy, [1, 0, 1, 2]);
    assert_eq!(g.military_build.border_shift, [8, 7, 3]);
    assert_eq!(g.military_build.task_force_ratios, [4, 4, 4, 4, 0, 0]);
    let b = &g.military_build;
    assert!(b.local_defense.iter().all(|&v| v > 0));
    assert!(b
        .planetary_defense
        .iter()
        .all(|r| r.cap > 0 && r.multiplier > moo3_core::Fixed::ZERO));
    assert!(b.deployment_center.cap > 0 && b.system_colony_ship > 0);
    assert!(g.military_build.reserve_size[0] > moo3_core::Fixed::ZERO);
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 30,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "AI".into(),
        controller: Controller::Ai,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(7, &config, &setups);
    let me = s.empires[1].id;
    let colony_tfs = |s: &GameState| {
        s.fleets
            .task_forces
            .iter()
            .filter(|t| t.owner == me && t.mission == 6)
            .count()
    };
    let owned = |s: &GameState| {
        s.galaxy
            .systems
            .iter()
            .flatten()
            .flat_map(|x| &x.planets)
            .filter(|p| p.owner == Some(me))
            .count()
    };
    let (tfs, planets) = (colony_tfs(&s), owned(&s));
    let r = s.advance(&[]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    let queued: usize = s
        .galaxy
        .systems
        .iter()
        .flatten()
        .flat_map(|x| &x.planets)
        .filter(|p| p.owner == Some(me))
        .map(|p| p.ship_queue.len())
        .sum();
    assert!(queued > 0, "nothing ordered");
    for _ in 0..45 {
        let r = s.advance(&[]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    }
    assert!(colony_tfs(&s) > tfs + 1, "no colony task force was formed");
    assert!(
        owned(&s) > planets + 1,
        "the new colony ships settled nothing"
    );
}

/// On the first turn a computer empire's capital fills its ship queue to
/// two items with colony ships, and only on the first turn.
#[test]
fn real_capitals_order_colony_ships_on_the_first_turn() {
    use moo3_sim::{
        Command, Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 30,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "AI".into(),
        controller: Controller::Ai,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(7, &config, &setups);
    let me = s.empires[1].id;
    let e = s.empire(me).unwrap();
    let (home, orbit) = (e.home.unwrap(), e.capital.unwrap());
    let queued = s.galaxy.systems[home.0 as usize]
        .as_ref()
        .unwrap()
        .planets
        .iter()
        .find(|p| p.orbit == orbit)
        .unwrap()
        .ship_queue
        .len();
    let colony = |s: &GameState| {
        // The ships ordered are of the turn's own new designs.
        let mut after = s.clone();
        after.advance_turn();
        let e = after.empire(me).unwrap();
        moo3_sim::ai::orders(s, me)
            .into_iter()
            .filter(|c| match c {
                Command::BuildShips {
                    star,
                    orbit: o,
                    design,
                    ..
                } => {
                    *star == home
                        && *o == orbit
                        && e.designs[usize::from(*design)].mission
                            == moo3_sim::building::mission::COLONY
                }
                _ => false,
            })
            .count()
    };
    eprintln!("queued {queued}, colony ships ordered {}", colony(&s));
    assert!(colony(&s) >= 2usize.saturating_sub(queued));
    // No New Orions' orders of the kind.
    let orions = s.empires[0].id;
    assert!(moo3_sim::ai::first_colony_ships(&s, orions, 99).is_empty());
    s.advance_turn();
    assert!(moo3_sim::ai::first_colony_ships(&s, me, 99).is_empty());
}

/// A computer empire's research ministry sends its goal every turn (pass
/// 156): with no request the only ticket stands for nothing and weighs
/// 30; with one, the request, the ticket for nothing or the last ticket
/// wins, and the goal's weight is the winner's.
#[test]
fn real_research_ministries_send_a_goal() {
    use moo3_sim::research_requests::{Goal, ResearchRequest, STAT_TAGS};
    use moo3_sim::{
        Command, Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 30,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "AI".into(),
        controller: Controller::Ai,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let goal = |s: &GameState, me| {
        let goals: Vec<Goal> = moo3_sim::ai::orders(s, me)
            .into_iter()
            .filter_map(|c| match c {
                Command::SetResearchGoal { tag, weight } => Some(Goal { tag, weight }),
                _ => None,
            })
            .collect();
        assert_eq!(goals.len(), 1, "one goal order a turn");
        goals[0]
    };
    let (mut tagged, mut untagged, mut asked) = (0, 0, 0);
    for seed in 1..=8 {
        let mut s = GameState::with_empires(seed, &config, &setups);
        let me = s.empires[1].id;
        // The governors ask from the first turn.
        let first = goal(&s, me);
        s.advance_turn();
        assert_eq!(s.empire(me).unwrap().research_goal, first);
        for (k, t) in STAT_TAGS.iter().enumerate() {
            let tag = moo3_sim::modifiers::Tag::new(t);
            s.empires[1].research_requests = vec![ResearchRequest { tag, weight: 1000 }];
            let got = goal(&s, me);
            // A battle's request weighs 1003 (its weight and the
            // requester's leader) and draws with the governors'.
            if got.tag == Some(tag) {
                assert_eq!(got.weight, 1003);
                asked += 1;
            }
            if got.tag.is_some() {
                tagged += 1;
            } else {
                untagged += 1;
            }
            if k == 0 {
                // The turn applies the order and the next battles' step
                // clears what the ministry has read.
                let fought = s
                    .advance_turn()
                    .battles
                    .iter()
                    .any(|b| b.empires.contains(&me));
                let e = s.empire(me).unwrap();
                assert_eq!(e.research_goal, got);
                // A battle that turn files new ones.
                assert!(fought || e.research_requests.is_empty());
            }
        }
    }
    eprintln!("goals with a tag {tagged} (a battle's {asked}), without {untagged}");
    assert!(tagged > 0 && untagged > 0);
}

/// Ground units cost upkeep (pass 157): every unit type has a price, the
/// pool and each kind of formation pay their own rate, and the
/// maintenance budget covers them with the ships.
#[test]
fn real_ground_units_cost_upkeep() {
    use moo3_sim::ground::{unit, GroundForce, Trooper};
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let fleet = FleetRules::new(&g, &designs);
    // Every type has a technology of its own, and the five line units
    // cost more as they get heavier.
    let prices = fleet.unit_prices;
    assert!(prices.iter().all(|p| *p > moo3_core::Fixed::ZERO));
    let found = prices
        .iter()
        .filter(|p| **p != moo3_core::Fixed::from_int(moo3_sim::ground::UNIT_PRICE))
        .count();
    assert!(found >= unit::COUNT - 1, "{found} types with a price");
    assert!(prices[..=unit::BATTLEOID].windows(2).all(|w| w[0] < w[1]));
    let config = GalaxyConfig {
        star_count: 30,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(fleet)),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "AI".into(),
        controller: Controller::Ai,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(3, &config, &setups);
    let me = s.empires[1].id;
    let ships = s.unit_upkeep(me) - s.ground_upkeep(me);
    let before = s.ground_upkeep(me);
    // A thousand recruits in the pool.
    let recruit = Trooper::default();
    assert_eq!(recruit.rows.kind, unit::INFANTRY);
    s.empires[1].troop_pool.extend(vec![Some(recruit); 1000]);
    let reserve = s.ground_upkeep(me) - before;
    assert!(reserve > 0);
    assert_eq!(s.unit_upkeep(me), ships + before + reserve);
    // The same thousand as a formation of each kind on the capital.
    let (star, orbit) = (s.empires[1].home.unwrap(), s.empires[1].capital.unwrap());
    let mut as_kind = |kind: u8| {
        let planet = s.galaxy.systems[star.0 as usize]
            .as_mut()
            .unwrap()
            .planets
            .iter_mut()
            .find(|p| p.orbit == orbit)
            .unwrap();
        planet.troops.push(GroundForce {
            empire: me,
            units: vec![recruit; 1000],
            breaking: false,
            kind,
            formed: None,
            fought: false,
            name: String::new(),
        });
        let cost = s.ground_upkeep(me) - before - reserve;
        let planet = s.galaxy.systems[star.0 as usize]
            .as_mut()
            .unwrap()
            .planets
            .iter_mut()
            .find(|p| p.orbit == orbit)
            .unwrap();
        planet.troops.pop();
        cost
    };
    let (division, corps, army, other) = (as_kind(0), as_kind(1), as_kind(2), as_kind(7));
    eprintln!("reserve {reserve}, division {division}, corps {corps}, army {army}");
    assert!(division > 0 && corps > 0 && army > 0);
    // The sums are truncated, so the two can differ by one.
    assert!(
        (other - reserve).abs() <= 1,
        "an unknown kind pays the reserve rate"
    );
    assert!(
        army > reserve,
        "an army in service costs more than in reserve"
    );
    // Someone else's force costs this empire nothing.
    let planet = s.galaxy.systems[star.0 as usize]
        .as_mut()
        .unwrap()
        .planets
        .iter_mut()
        .find(|p| p.orbit == orbit)
        .unwrap();
    planet.troops.push(GroundForce {
        empire: moo3_core::EmpireId(200),
        units: vec![recruit; 1000],
        breaking: false,
        kind: 2,
        formed: None,
        fought: false,
        name: String::new(),
    });
    assert_eq!(s.ground_upkeep(me), before + reserve);
    let planet = s.galaxy.systems[star.0 as usize]
        .as_mut()
        .unwrap()
        .planets
        .iter_mut()
        .find(|p| p.orbit == orbit)
        .unwrap();
    planet.troops.pop();
    // The finance adviser's next maintenance budget covers them.
    s.advance_turn();
    let e = s.empire(me).unwrap();
    assert!(
        e.maintenance >= reserve,
        "maintenance {} for ground units costing {reserve}",
        e.maintenance
    );
}

/// Computer empires build colony ships that stay in their system and
/// settle its planets with them (pass 181).
#[test]
fn real_computers_settle_their_own_systems() {
    use moo3_sim::fleet::HullKind;
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 4)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..4)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    // The ships are ordered by rare rolls: play games until one settles.
    let settled = (1..=6).any(|seed| {
        let mut s = GameState::with_empires(seed, &config, &setups);
        (0..60).any(|_| {
            let r = s.advance(&[]);
            assert!(r.rejected.is_empty(), "{:?}", r.rejected);
            s.fleets.ships.iter().any(|x| {
                let design = s
                    .empire(x.owner)
                    .and_then(|e| e.designs.get(usize::from(x.design)));
                x.gone && design.is_some_and(|d| d.kind == HullKind::System && d.colony_pods > 0)
            })
        })
    });
    assert!(settled, "no system colony ship settled a planet");
}

/// A computer empire's colonies order orbital and system ships for their
/// own defence (pass 152), and the empire's own stars are sorted into
/// border and threatened ones.
#[test]
fn real_colonies_order_their_own_defence() {
    use moo3_sim::fleet::HullKind;
    use moo3_sim::{
        Command, Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 30,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "AI".into(),
        controller: Controller::Ai,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    // Colonies order them by rare rolls, in about half of all games, so
    // play games until one does.
    let mut kinds = Vec::new();
    let mut buildings = 0;
    for seed in 1..=12 {
        if !kinds.is_empty() {
            break;
        }
        let mut s = GameState::with_empires(seed, &config, &setups);
        let me = s.empires[1].id;
        let mut rng = moo3_core::GameRng::new(5);
        for _ in 0..40 {
            let e = s.empire(me).unwrap();
            let rules = s.races.as_deref().unwrap();
            let max_hull = e.tech.max_hull(&rules.research);
            for c in moo3_sim::local_defence::local_defence(
                &s,
                me,
                max_hull,
                &mut Default::default(),
                &mut rng,
            ) {
                match c {
                    Command::BuildShips { design, .. } => {
                        kinds.push(e.designs[usize::from(design)].kind);
                    }
                    Command::BuildBuilding { tech, .. } => {
                        let app = moo3_sim::planet_buildings::rule(&rules.research, tech).unwrap();
                        assert_eq!(
                            moo3_sim::planet_buildings::queue_of(app),
                            Some(moo3_sim::planet_buildings::Queue::Military)
                        );
                        buildings += 1;
                    }
                    _ => panic!("local defence ordered {c:?}"),
                }
            }
            let inside = |s: &moo3_core::StarId| e.threatened_stars.contains(s);
            assert!(e.border_stars.iter().all(inside));
            let r = s.advance(&[]);
            assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        }
    }
    assert!(!kinds.is_empty(), "no colony ordered its own defence");
    eprintln!("{} ships, {buildings} buildings", kinds.len());
    assert!(kinds.iter().all(|k| *k != HullKind::Star));
}

/// A person sends a task force along a lane with waypoint orders; it moves
/// at its speed after orders each turn and the ships go with it.
#[test]
fn waypoint_orders_move_a_task_force() {
    use moo3_core::{Fixed, StarId, TaskForceId};
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer, Rejection};
    let config = fleet_config();
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: if i == 0 {
                Controller::Human
            } else {
                Controller::Ai
            },
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let home = s.empires[1].home.unwrap();
    let tf = s
        .fleets
        .task_forces
        .iter()
        .find(|t| t.owner == s.empires[1].id)
        .unwrap()
        .id;
    let (other, there) = (s.empires[2].id, s.empires[2].home.unwrap());
    let theirs = give_task_force(&mut s, other, there);
    let next = s
        .galaxy
        .lanes
        .iter()
        .find_map(|l| {
            (l.from == home)
                .then_some(l.to)
                .or((l.to == home).then_some(l.from))
        })
        .unwrap();
    let rules = s.fleet_rules.clone().unwrap();
    let cost = moo3_sim::travel::leg_cost(&rules.travel, &s.galaxy, home, next).unwrap();
    let mut b = CommandBuffer::new(Issuer::Empire(s.empires[1].id), 0);
    b.push(Command::AddWaypoint {
        task_force: tf,
        star: Some(next),
    })
    .push(Command::AddWaypoint {
        task_force: theirs,
        star: Some(next),
    })
    .push(Command::AddWaypoint {
        task_force: TaskForceId(999),
        star: None,
    })
    .push(Command::AddWaypoint {
        task_force: tf,
        star: Some(StarId(10_000)),
    });
    let who = b.issuer;
    let report = s.advance(&[b]);
    assert_eq!(by(&report, who), 1);
    let bad: Vec<_> = report.rejected.iter().map(|r| r.command).collect();
    assert_eq!(bad, [Some(1), Some(2), Some(3)]);
    assert!(report
        .rejected
        .iter()
        .all(|r| matches!(r.reason, Rejection::Invalid(_))));
    let speed = Fixed::from_int(40);
    let t = &s.fleets.task_forces[tf.0 as usize];
    let turns = (cost.raw() + speed.raw() - 1) / speed.raw();
    if turns > 1 {
        assert_eq!(t.travel.unwrap().progress, speed);
        assert_eq!(t.star, home);
    }
    for _ in 1..turns {
        s.advance_turn();
    }
    let t = &s.fleets.task_forces[tf.0 as usize];
    assert_eq!(
        (t.star, t.travel),
        (next, None),
        "{turns} turns for {cost:?}"
    );
    let ship = t.rings.core.iter().chain(&t.rings.pickets).next().unwrap();
    assert_eq!(s.fleets.ships[ship.0 as usize].star, next);
}

/// The map's move order: the lane path the empire knows from its home to a
/// star two links away, sent as waypoints, gets the task force there in
/// the turns `travel::eta` says.
#[test]
fn a_planned_path_arrives_when_the_eta_says() {
    use moo3_core::StarId;
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let config = fleet_config();
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: if i == 0 {
                Controller::Human
            } else {
                Controller::Ai
            },
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    let tf = s
        .fleets
        .task_forces
        .iter()
        .find(|t| t.owner == me && t.active())
        .unwrap()
        .id;
    assert!(moo3_sim::travel::path(&s, me, home, home).is_empty());
    // A star two lane links from home, through a star the empire knows.
    let next = |from: StarId| -> Vec<StarId> {
        s.galaxy
            .lanes
            .iter()
            .filter_map(|l| {
                (l.from == from)
                    .then_some(l.to)
                    .or((l.to == from).then_some(l.from))
            })
            .collect()
    };
    let first = next(home);
    let far = first
        .iter()
        .flat_map(|&m| next(m))
        .find(|t| *t != home && !first.contains(t))
        .expect("a star two links away");
    let path = moo3_sim::travel::path(&s, me, home, far);
    assert_eq!(path.last(), Some(&far));
    assert!(path.len() >= 2, "{path:?}");
    let eta = moo3_sim::travel::eta(&s, tf, &path).expect("an eta");
    assert!(eta >= 1);
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::AddWaypoint {
        task_force: tf,
        star: None,
    });
    for &star in &path {
        b.push(Command::AddWaypoint {
            task_force: tf,
            star: Some(star),
        });
    }
    let report = s.advance(&[b]);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    for _ in 1..eta {
        let t = &s.fleets.task_forces[tf.0 as usize];
        assert_ne!((t.star, t.travel), (far, None), "early");
        s.advance_turn();
    }
    let t = &s.fleets.task_forces[tf.0 as usize];
    assert_eq!(
        (t.star, t.travel),
        (far, None),
        "{eta} turns along {path:?}"
    );
}

/// A settler task force sent to a free planet in its home system lands its
/// colony ship there at the end of the turn, and its mission ends.
#[test]
fn a_colony_ship_settles_a_free_planet() {
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let mut config = fleet_config();
    // Enough settlers on any climate that the colony is not lost for want
    // of people at the end of the turn (a third of a unit).
    std::sync::Arc::make_mut(config.fleet.as_mut().unwrap())
        .colonists
        .colony = [moo3_core::Fixed::from_int(2); 8];
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: if i == 0 {
                Controller::Human
            } else {
                Controller::Ai
            },
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    let orbit = s.galaxy.systems[home.0 as usize]
        .as_ref()
        .unwrap()
        .planets
        .iter()
        .find(|p| p.owner.is_none() && !p.body.regions.is_empty())
        .expect("a free planet at home")
        .orbit;
    let tf = s
        .fleets
        .task_forces
        .iter()
        .find(|t| t.owner == me && t.name == "Fix Settlers")
        .unwrap()
        .id;
    let settlers: Vec<_> = s.fleets.task_forces[tf.0 as usize]
        .rings
        .core
        .iter()
        .chain(&s.fleets.task_forces[tf.0 as usize].rings.escorts)
        .chain(&s.fleets.task_forces[tf.0 as usize].rings.pickets)
        .copied()
        .collect();
    assert_eq!(settlers.len(), 1, "one colony ship");
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::Colonize {
        task_force: tf,
        star: home,
        orbit: 9,
    })
    .push(Command::Colonize {
        task_force: tf,
        star: home,
        orbit,
    });
    let report = s.advance(&[b]);
    assert_eq!(by(&report, Issuer::Empire(me)), 1, "orbit 9 has no planet");
    let planet = s.galaxy.systems[home.0 as usize]
        .as_ref()
        .unwrap()
        .planets
        .iter()
        .find(|p| p.orbit == orbit)
        .unwrap();
    assert_eq!(planet.owner, Some(me));
    // The settlers land in one region.
    let settled = planet.body.regions.iter();
    let settled = settled.filter(|r| r.population > moo3_core::Fixed::ZERO);
    assert_eq!(settled.count(), 1);
    let t = &s.fleets.task_forces[tf.0 as usize];
    assert!(t.disbanded && t.colonize.is_none());
    assert!(t.rings.core.is_empty() && t.rings.escorts.is_empty() && t.rings.pickets.is_empty());
    let ship = &s.fleets.ships[settlers[0].0 as usize];
    assert!(ship.gone && ship.task_force.is_none());
    // A second order for the same planet is refused: the task force is
    // gone.
    let mut b = CommandBuffer::new(Issuer::Empire(me), 1);
    b.push(Command::Colonize {
        task_force: tf,
        star: home,
        orbit,
    });
    assert_eq!(s.advance(&[b]).rejected.len(), 1);
}

/// A computer sends one system colony ship to a planet and no other until
/// the planet has had an owner, even when the colony never takes hold. A
/// task force's planet is free again once it has landed.
#[test]
fn a_planet_once_settled_from_its_system_is_not_tried_again() {
    use moo3_core::{Fixed, ShipId};
    use moo3_sim::fleet::{HullKind, Ship};
    let (mut s, me, home, orbit, tf) = settlers_at_home();
    let at = s.empires.iter().position(|e| e.id == me).unwrap();
    // Too few people come to claim a planet, and it may settle by now.
    let half = Fixed::from_int(1).div_int(2);
    std::sync::Arc::make_mut(s.fleet_rules.as_mut().unwrap())
        .colonists
        .colony = [half; 8];
    s.turn = 20;
    s.empires[at].controller = moo3_sim::Controller::Ai;

    let mut force = s.clone();
    force.fleets.task_forces[tf.0 as usize].colonize = Some((home, orbit));
    force.advance(&[]);
    assert!(force.empires[at].settling.is_empty());

    let designs = &mut s.empires[at].designs;
    let mut local = designs.iter().find(|d| d.colony_pods > 0).unwrap().clone();
    local.kind = HullKind::System;
    let design = designs.len() as u16;
    designs.push(local);
    let id = ShipId(s.fleets.ships.len() as u32);
    s.fleets.ships.push(Ship {
        id,
        owner: me,
        design,
        star: home,
        task_force: None,
        gone: false,
        regroup: 0,
        settle: None,
        people: None,
        orbit: None,
    });
    // A planet is worth settling with a colony of its own a lane away.
    let near = s.galaxy.lanes.iter().find_map(|l| {
        let ends = [(l.from, l.to), (l.to, l.from)];
        let next = ends.iter().find(|e| e.0 == home)?.1;
        let system = s.galaxy.systems[next.0 as usize].as_ref()?;
        let free = |p: &&moo3_sim::system::Planet| p.owner.is_none() && !p.body.regions.is_empty();
        Some((next, system.planets.iter().find(free)?.orbit))
    });
    let (next, there) = near.unwrap();
    s.fog.explore(&mut s.galaxy, me, next);
    planet_at(&mut s, next, there).owner = Some(me);
    planet_at(&mut s, next, there).body.regions[0].population = Fixed::from_int(2);
    s.advance(&[]);
    // It landed, and nobody owns the planet: it stays on the list.
    let sent = s.empires[at].settling.clone();
    assert_eq!(sent.len(), 1);
    s.advance(&[]);
    assert_eq!(s.empires[at].settling, sent);
    // Once anyone owns it, it leaves the list.
    let (star, orbit) = sent[0];
    planet_at(&mut s, star, orbit).owner = Some(me);
    planet_at(&mut s, star, orbit).body.regions[0].population = Fixed::from_int(2);
    s.advance(&[]);
    assert!(s.empires[at].settling.is_empty());
}

/// A system colony ship settles a free planet of its own system at the
/// end of the turn. It waits while another empire's ships are there.
#[test]
fn a_system_colony_ship_settles_its_own_system() {
    use moo3_core::ShipId;
    use moo3_sim::fleet::{HullKind, Ship};
    use moo3_sim::{reports::kind, Command, CommandBuffer, Issuer};
    let (mut s, me, home, orbit, _) = settlers_at_home();
    let at = s.empires.iter().position(|e| e.id == me).unwrap();
    let designs = &mut s.empires[at].designs;
    let mut local = designs.iter().find(|d| d.colony_pods > 0).unwrap().clone();
    local.kind = HullKind::System;
    let design = designs.len() as u16;
    designs.push(local);
    let ship = ShipId(s.fleets.ships.len() as u32);
    s.fleets.ships.push(Ship {
        id: ship,
        owner: me,
        design,
        star: home,
        task_force: None,
        gone: false,
        regroup: 0,
        settle: None,
        people: None,
        orbit: None,
    });
    let order = |s: &mut moo3_sim::GameState, ship, orbit| {
        let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
        b.push(Command::SettleInSystem { ship, orbit });
        s.advance(&[b])
    };
    // Not another kind of ship, nor a planet that is not there.
    let mut guard = s.fleets.ships.iter();
    let guard = guard.rfind(|g| g.owner == me && g.id != ship).unwrap();
    let guard = guard.id;
    for (ship, orbit) in [(guard, orbit), (ship, 250)] {
        let r = order(&mut s.clone(), ship, Some(orbit));
        assert_eq!(by(&r, Issuer::Empire(me)), 0);
    }

    let mut open = s.clone();
    let r = order(&mut open, ship, Some(orbit));
    assert_eq!(by(&r, Issuer::Empire(me)), 1);
    assert_eq!(planet_at(&mut open, home, orbit).owner, Some(me));
    assert!(open.fleets.ships[ship.0 as usize].gone);
    let told = |k: &str| r.reports.iter().any(|r| r.kind == k && r.empire == me);
    assert!(told(kind::COLONY_SHIP_LANDED) && told(kind::NEW_COLONY));

    // The other empire's system ship is in the way: the order stands
    // until it has gone, or is taken back.
    let mut held = s.clone();
    let other = held.empires.iter().find(|e| e.id != me).unwrap();
    let theirs = other
        .designs
        .iter()
        .position(|d| d.kind == HullKind::System);
    let theirs = theirs.unwrap() as u16;
    let other = other.id;
    held.fleets.ships.push(Ship {
        id: ShipId(ship.0 + 1),
        owner: other,
        design: theirs,
        star: home,
        task_force: None,
        gone: false,
        regroup: 0,
        settle: None,
        people: None,
        orbit: None,
    });
    order(&mut held, ship, Some(orbit));
    assert_eq!(planet_at(&mut held, home, orbit).owner, None);
    assert_eq!(held.fleets.ships[ship.0 as usize].settle, Some(orbit));
    let mut back = held.clone();
    order(&mut back, ship, None);
    assert_eq!(back.fleets.ships[ship.0 as usize].settle, None);
    held.fleets.ships[ship.0 as usize + 1].gone = true;
    held.advance(&[]);
    assert_eq!(planet_at(&mut held, home, orbit).owner, Some(me));
}

/// A two-empire game with the second empire's settlers at home: the
/// state, that empire, its home star, a free planet's orbit there and
/// the settlers' task force.
fn settlers_at_home() -> (
    moo3_sim::GameState,
    moo3_core::EmpireId,
    moo3_core::StarId,
    u8,
    moo3_core::TaskForceId,
) {
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let mut config = fleet_config();
    let colonists = &mut std::sync::Arc::make_mut(config.fleet.as_mut().unwrap()).colonists;
    colonists.colony = [moo3_core::Fixed::from_int(2); 8];
    colonists.outpost = [moo3_core::Fixed::from_ratio(1, 4).unwrap(); 8];
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: if i == 0 {
                Controller::Human
            } else {
                Controller::Ai
            },
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let s = GameState::with_empires(5, &config, &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    let orbit = s.galaxy.systems[home.0 as usize]
        .as_ref()
        .unwrap()
        .planets
        .iter()
        // A free planet with at least two regions at home.
        .find(|p| p.owner.is_none() && p.body.regions.len() > 1)
        .unwrap()
        .orbit;
    let tf = s
        .fleets
        .task_forces
        .iter()
        .find(|t| t.owner == me && t.name == "Fix Settlers")
        .unwrap()
        .id;
    (s, me, home, orbit, tf)
}

/// Two people's empires far apart, nobody's ships about but one colony ship
/// of the empire at `mover`, which stands at the other's home star, and the
/// free planet there it is to settle.
fn settler_abroad(
    mover: usize,
) -> (
    moo3_sim::GameState,
    [moo3_core::EmpireId; 2],
    moo3_core::TaskForceId,
    (moo3_core::StarId, u8),
) {
    let (mut s, ..) = settlers_at_home();
    let ids = [s.empires[1].id, s.empires[2].id];
    for e in &mut s.empires {
        e.controller = moo3_sim::Controller::Human;
    }
    let me = s.empires[mover].id;
    let mut tf = s.fleets.task_forces.iter();
    let tf = tf.find(|t| t.name == "Fix Settlers").unwrap().id;
    let there = s.empires[3 - mover].home.unwrap();
    let crew = s.fleets.task_forces[tf.0 as usize].rings.core.clone();
    for t in &mut s.fleets.task_forces {
        t.disbanded = t.id != tf;
    }
    for x in &mut s.fleets.ships {
        x.gone |= !crew.contains(&x.id);
        x.owner = me;
    }
    // Only the first of them starts with ships.
    s.empires[2].designs = s.empires[1].designs.clone();
    s.fleets.task_forces[tf.0 as usize].owner = me;
    s.fleets.task_forces[tf.0 as usize].star = there;
    let system = s.galaxy.systems[there.0 as usize].as_ref().unwrap();
    let mut free = system.planets.iter();
    let free = free.find(|p| p.owner.is_none() && p.body.regions.len() > 1);
    let to = (there, free.unwrap().orbit);
    (s, ids, tf, to)
}

/// A colony ship puts its people down, and the planet is theirs at the
/// ownership check (`0x69c8b0`), after every empire has made its contacts
/// (`0x67b3b0`): contact comes the next turn, whichever empire landed.
#[test]
fn a_landing_makes_contact_the_turn_after() {
    use moo3_sim::reports::kind;
    let firsts = |r: &[moo3_sim::reports::Report]| {
        r.iter().filter(|r| r.kind == kind::FIRST_CONTACT).count()
    };
    for mover in [1, 2] {
        let (mut s, [a, b], tf, to) = settler_abroad(mover);
        s.fleets.task_forces[tf.0 as usize].colonize = Some(to);
        let met = |s: &moo3_sim::GameState| s.diplomacy.relation(a, b).is_some();
        let mut old = s.clone();
        let told = s.advance(&[]).reports;
        let owner = Some(s.empires[mover].id);
        assert_eq!(planet_at(&mut s, to.0, to.1).owner, owner);
        assert!(!met(&s), "empire {mover} landed");
        assert_eq!(firsts(&told), 0);
        let told = s.advance(&[]).reports;
        assert!(met(&s));
        assert_eq!(firsts(&told), 2);
        // Saves from before play as they did.
        old.advance_by(&[], by_lanes());
        assert!(met(&old));
    }
}

/// Each empire's whole turn comes before the next one's (`0x6736f0`): when the
/// lower one makes contact, the higher one's spy office has not started its
/// turn yet and weighs the risk at once. The lower one's does a turn later.
#[test]
fn a_new_contact_has_its_risk_the_same_turn_for_the_higher_empire() {
    let (mut s, [a, b], tf, to) = settler_abroad(1);
    s.fleets.task_forces[tf.0 as usize].colonize = Some(to);
    s.advance(&[]);
    assert!(s.diplomacy.relation(a, b).is_none());
    // Level places, far apart in power: the risk is the highest both ways.
    let (ia, ib) = (a.0 as usize, b.0 as usize);
    s.events.power[ib] = moo3_core::Fixed::from_int(90);
    s.events.ranks = [1; 32];
    let risks = |s: &moo3_sim::GameState| {
        let of = |i: usize, j: usize| s.spies.offices.get(i).map_or(0, |o| o.risk[j]);
        (of(ia, ib), of(ib, ia))
    };
    let mut old = s.clone();
    s.advance(&[]);
    assert!(s.diplomacy.relation(a, b).is_some());
    assert_eq!(risks(&s), (0, 3));
    // As until network protocol 45.
    let past = moo3_sim::PastRules {
        before_seen_stances: true,
        ..Default::default()
    };
    old.advance_by(&[], past);
    assert!(old.diplomacy.relation(a, b).is_some());
    assert_eq!(risks(&old), (0, 0));
}

/// On a poor planet a pod puts down less than a whole unit of people: its
/// ship tells of the landing, but the planet stays nobody's until enough
/// people live there (`0x69c8b0`). So a second ship tells of a landing on the
/// same planet turns later, and only then the colony is founded. Two ships
/// that land together found it at once.
#[test]
fn a_poor_planet_takes_two_colony_ships() {
    use moo3_core::Fixed;
    use moo3_sim::reports::{kind, Value};
    let (mut s, me, home, orbit, tf) = settlers_at_home();
    s.empires[1].controller = moo3_sim::Controller::Human;
    let fleet = s.fleet_rules.as_mut().unwrap();
    std::sync::Arc::make_mut(fleet).colonists.colony = [Fixed::from_ratio(1, 2).unwrap(); 8];
    let first = s.fleets.task_forces[tf.0 as usize].rings.core[0];
    let second = moo3_core::ShipId(s.fleets.ships.len() as u32);
    let mut twin = s.fleets.ships[first.0 as usize].clone();
    twin.id = second;
    s.fleets.ships.push(twin);
    // Lands these ships and gives what their owner is told of the planet.
    let send = |s: &mut moo3_sim::GameState, ships: &[moo3_core::ShipId]| {
        let t = &mut s.fleets.task_forces[tf.0 as usize];
        (t.disbanded, t.rings.core) = (false, ships.to_vec());
        t.colonize = Some((home, orbit));
        for ship in ships {
            s.fleets.ships[ship.0 as usize].task_force = Some(tf);
        }
        let turn = s.advance(&[]);
        let here = Some(Value::Planet { star: home, orbit });
        let mine = turn.reports.into_iter();
        let mine = mine.filter(|r| r.empire == me && r.value1 == here);
        mine.map(|r| r.kind.to_string()).collect::<Vec<_>>()
    };
    let mut both = s.clone();
    let landed = kind::COLONY_SHIP_LANDED;

    assert_eq!(send(&mut s, &[first]), [landed]);
    let p = planet_at(&mut s, home, orbit);
    assert_eq!((p.owner, p.settlers()), (None, vec![me]));
    assert_eq!(send(&mut s, &[second]), [landed, kind::NEW_COLONY]);
    assert_eq!(planet_at(&mut s, home, orbit).owner, Some(me));

    let told = send(&mut both, &[first, second]);
    assert_eq!(told, [landed, landed, kind::NEW_COLONY]);
    assert_eq!(planet_at(&mut both, home, orbit).owner, Some(me));
}

/// Empires that never met can fight, and a battle does not make them meet
/// (nothing in battle, bombardment or invasion calls `0x5bd720`).
#[test]
fn a_battle_makes_no_contact() {
    let (mut s, [a, b], tf, _) = settler_abroad(1);
    // Off to war rather than to settle, so nobody calls the battle off.
    s.fleets.task_forces[tf.0 as usize].mission = 1;
    let mut fights = 0;
    for _ in 0..3 {
        let turn = s.advance(&[]);
        fights += turn.battles.iter().filter(|x| x.empires == [a, b]).count();
        assert!(s.diplomacy.relation(a, b).is_none());
    }
    assert!(fights > 0, "they fought");
}

/// The newest earlier rules by which wormholes make no contact.
fn by_lanes() -> moo3_sim::PastRules {
    let mut builds = moo3_sim::PastRules::ALL.into_iter();
    builds.find(|p| p.contact_by_lanes).unwrap()
}

/// Whom an empire sees is worked out afresh each turn (slot 9, `0x672960`,
/// clears `+0x6b4`), so empires no longer near each other lose contact.
#[test]
fn empires_that_draw_apart_lose_contact() {
    let (mut s, [a, b], tf, to) = settler_abroad(1);
    s.fleets.task_forces[tf.0 as usize].colonize = Some(to);
    s.advance(&[]);
    s.advance(&[]);
    let contact = |s: &moo3_sim::GameState| s.diplomacy.relation(a, b).unwrap().contact;
    assert_eq!(contact(&s), 1);
    let p = planet_at(&mut s, to.0, to.1);
    p.owner = None;
    for r in &mut p.body.regions {
        (r.population, r.people, r.holder) = (moo3_core::Fixed::ZERO, None, None);
    }
    let mut old = s.clone();
    let turn = s.advance(&[]);
    assert_eq!(contact(&s), 0);
    let lost = moo3_sim::reports::kind::LOSE_CONTACT;
    assert_eq!(turn.reports.iter().filter(|r| r.kind == lost).count(), 2);
    old.advance_by(&[], by_lanes());
    assert_eq!(contact(&old), 1);
}

/// An outpost leaves its planet unowned, as the original's does: its
/// empire only holds the region. No second one lands, and a full unit of
/// people makes it a colony.
#[test]
fn an_outpost_leaves_its_planet_unowned() {
    use moo3_core::Fixed;
    use moo3_sim::reports::{kind, Value};
    use moo3_sim::{Command, CommandBuffer, Controller, Issuer};
    let (mut s, me, home, orbit, tf) = settlers_at_home();
    s.empires[1].controller = Controller::Human;
    let ship = s.fleets.task_forces[tf.0 as usize].rings.core[0];
    let design = usize::from(s.fleets.ships[ship.0 as usize].design);
    let d = &mut s.empires[1].designs[design];
    (d.colony_pods, d.outpost_pods) = (0, 1);
    let told = |turn: &moo3_sim::TurnReport| {
        let here = Some(Value::Planet { star: home, orbit });
        let mine = turn
            .reports
            .iter()
            .filter(|r| r.empire == me && r.value1 == here);
        let mine = mine.map(|r| (r.kind.to_string(), r.value2.clone()));
        mine.collect::<Vec<_>>()
    };
    // Sends the ship, back from the dead after the first time, and gives
    // what its owner is told of the planet.
    let send = |s: &mut moo3_sim::GameState| {
        let gone = &mut s.fleets.ships[ship.0 as usize];
        (gone.gone, gone.task_force) = (false, Some(tf));
        let t = &mut s.fleets.task_forces[tf.0 as usize];
        (t.disbanded, t.rings.core) = (false, vec![ship]);
        let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
        b.push(Command::Colonize {
            task_force: tf,
            star: home,
            orbit,
        });
        let turn = s.advance(&[b]);
        assert!(turn.rejected.is_empty());
        told(&turn)
    };
    assert_eq!(send(&mut s), []);
    let p = planet_at(&mut s, home, orbit).clone();
    assert_eq!((p.owner, p.outpost_of()), (None, Some(me)));
    assert_eq!(p.settlers(), [me]);
    assert!(s.fleets.ships[ship.0 as usize].gone);

    // The planet takes one outpost, ever.
    let exists = |k: &str, e| vec![(k.to_owned(), e)];
    let whose = Some(Value::Empire(me));
    assert_eq!(send(&mut s), exists(kind::OWNED_OUTPOST_EXISTS, whose));
    assert!(!s.fleets.ships[ship.0 as usize].gone);
    let region = usize::from(p.outpost.unwrap());
    let r = &mut planet_at(&mut s, home, orbit).body.regions[region];
    (r.population, r.people, r.holder) = (Fixed::ZERO, None, None);
    assert_eq!(send(&mut s), exists(kind::UNOWNED_OUTPOST_EXISTS, None));

    let r = &mut planet_at(&mut s, home, orbit).body.regions[region];
    *r = p.body.regions[region].clone();
    r.population = Fixed::from_int(2);
    let turn = s.advance(&[]);
    assert_eq!(told(&turn), exists(kind::NEW_COLONY, None));
    assert_eq!(planet_at(&mut s, home, orbit).owner, Some(me));
}

/// On its way a task force stops where another empire has ships, but not
/// for its planets, nor for the ships of an empire it has a treaty with.
#[test]
fn only_ships_without_a_treaty_stop_a_task_force() {
    use moo3_core::{Fixed, ShipId};
    use moo3_sim::diplomacy::{Diplomacy, Message, Stance, DEFENSIVE_ALLIANCE};
    use moo3_sim::fleet::{HullKind, Ship};
    use moo3_sim::travel::{move_fleets, TravelCosts};
    let (mut s, me, home, _, tf) = settlers_at_home();
    let other = s.empires.iter().find(|e| e.id != me).unwrap().id;
    let next = |at: moo3_core::StarId, not: moo3_core::StarId| {
        s.galaxy.lanes.iter().find_map(|l| match (l.from, l.to) {
            (a, b) if a == at && b != not => Some(b),
            (a, b) if b == at && a != not => Some(a),
            _ => None,
        })
    };
    let lanes = |at| {
        let mid = next(home, at)?;
        Some((mid, next(mid, home)?))
    };
    let (mid, far) = (0..s.galaxy.systems.len() as u32)
        .find_map(|k| lanes(moo3_core::StarId(k)))
        .unwrap();
    // Nobody else is about, and the task force gets there in a turn.
    for t in &mut s.fleets.task_forces {
        t.disbanded = t.id != tf;
    }
    for x in &mut s.fleets.ships {
        x.gone |= x.owner != me;
    }
    for e in &mut s.empires {
        for d in &mut e.designs {
            d.warp_speed = Fixed::from_int(30_000);
        }
    }
    s.fleets.task_forces[tf.0 as usize].route = vec![mid, far];
    let after = |s: &moo3_sim::GameState, diplomacy: &Diplomacy| {
        let mut fleets = s.fleets.clone();
        let designs: Vec<_> = s.empires.iter().map(|e| e.designs.as_slice()).collect();
        let costs = TravelCosts::default();
        move_fleets(&mut fleets, &designs, &costs, &s.galaxy, diplomacy);
        fleets.task_forces[tf.0 as usize].star
    };
    if let Some(system) = s.galaxy.systems[mid.0 as usize].as_mut() {
        for p in &mut system.planets {
            p.owner = Some(other);
        }
    }
    assert_eq!(after(&s, &s.diplomacy), far, "planets do not stop it");

    let theirs = s.empires.iter().find(|e| e.id == other).unwrap();
    let local = theirs
        .designs
        .iter()
        .position(|d| d.kind == HullKind::System);
    let id = ShipId(s.fleets.ships.len() as u32);
    s.fleets.ships.push(Ship {
        id,
        owner: other,
        design: local.unwrap() as u16,
        star: mid,
        task_force: None,
        gone: false,
        regroup: 0,
        settle: None,
        people: None,
        orbit: None,
    });
    assert_eq!(after(&s, &s.diplomacy), mid, "system ships do");
    let mut friends = s.diplomacy.clone();
    let r = friends.relation_mut(me, other).unwrap();
    r.stance = Stance::Treaty;
    r.treaty = Some(Message::new(DEFENSIVE_ALLIANCE, me, other, 3, false));
    assert_eq!(after(&s, &friends), far, "but not under a treaty");
}

/// Ships without pods stay on as a garrison where nothing of their task
/// force could settle: the commonest core mission gives its kind and name.
#[test]
fn a_settling_task_force_without_pods_guards_the_system() {
    use moo3_sim::fleet::duty;
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (mut s, me, home, orbit, tf) = settlers_at_home();
    let at = tf.0 as usize;
    // The colony ship's design loses its pods and becomes a scout.
    let rings = s.fleets.task_forces[at].rings.clone();
    let ship = *rings
        .core
        .iter()
        .chain(&rings.escorts)
        .chain(&rings.pickets)
        .next()
        .unwrap();
    let design = s.fleets.ships[ship.0 as usize].design;
    s.fleets.task_forces[at].rings = Default::default();
    s.fleets.task_forces[at].rings.core = vec![ship];
    s.fleets.task_forces[at].colonize = Some((home, orbit));
    let d = &mut s.empires[1].designs[usize::from(design)];
    (d.colony_pods, d.outpost_pods, d.mission) = (0, 0, 6);
    s.advance(&[]);
    let t = &s.fleets.task_forces[at];
    assert!(!t.disbanded && t.colonize.is_none(), "it stays");
    assert_eq!((t.mission, t.name.as_str()), (4, "Recon_Garrison"));
    let d = t.duty.unwrap();
    assert_eq!((d.kind, d.target, d.against), (duty::GUARD, home, None));
    // It takes new orders as any other.
    let mut b = CommandBuffer::new(Issuer::Empire(me), 1);
    b.push(Command::DisbandTaskForce { task_force: tf });
    assert_eq!(s.advance(&[b]).rejected.len(), 0);
    assert!(s.fleets.task_forces[at].disbanded);
}

/// The fixture's species-only row: a people no empire plays.
const NATIVES: moo3_sim::system::People = moo3_sim::system::People {
    species: 1,
    race: 0,
};

fn planet_at(
    s: &mut moo3_sim::GameState,
    star: moo3_core::StarId,
    orbit: u8,
) -> &mut moo3_sim::system::Planet {
    s.galaxy.systems[star.0 as usize]
        .as_mut()
        .unwrap()
        .planets
        .iter_mut()
        .find(|p| p.orbit == orbit)
        .unwrap()
}

/// Natives on a planet nobody owns grow each turn and the planet stays
/// nobody's. A colony ship lands in a region they do not hold, and they
/// stay who they are under the new owner.
#[test]
fn natives_grow_and_settlers_land_beside_them() {
    use moo3_core::Fixed;
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (mut s, me, home, orbit, tf) = settlers_at_home();
    let half = Fixed::from_ratio(1, 2).unwrap();
    let p = planet_at(&mut s, home, orbit);
    p.body.regions[0].population = half;
    p.body.regions[0].people = Some(NATIVES);
    s.advance(&[]);
    let p = planet_at(&mut s, home, orbit);
    assert_eq!(p.owner, None);
    let grown = p.body.regions[0].population;
    assert!(grown > half, "{grown}");
    assert_eq!(p.body.regions[0].others(), Some(NATIVES));
    assert!(p.body.regions[1..]
        .iter()
        .all(|r| r.population == Fixed::ZERO));
    let mut b = CommandBuffer::new(Issuer::Empire(me), 1);
    b.push(Command::Colonize {
        task_force: tf,
        star: home,
        orbit,
    });
    s.advance(&[b]);
    let p = planet_at(&mut s, home, orbit);
    assert_eq!(p.owner, Some(me));
    // The settlers took a region without natives.
    assert!(p.body.regions[1..]
        .iter()
        .any(|r| r.population > Fixed::ZERO && r.others().is_none()));
    assert_eq!(p.body.regions[0].others(), Some(NATIVES));
    assert!(p.body.regions[0].population >= grown);
}

/// Where natives hold every region a colony ship finds none to land in:
/// the planet stays theirs and the ship stays whole.
#[test]
fn settlers_find_no_region_among_natives() {
    use moo3_core::Fixed;
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (mut s, me, home, orbit, tf) = settlers_at_home();
    let ship = {
        let t = &s.fleets.task_forces[tf.0 as usize];
        let rings = &t.rings;
        *rings
            .core
            .iter()
            .chain(&rings.escorts)
            .chain(&rings.pickets)
            .next()
            .unwrap()
    };
    for r in &mut planet_at(&mut s, home, orbit).body.regions {
        r.population = Fixed::ONE;
        r.people = Some(NATIVES);
    }
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::Colonize {
        task_force: tf,
        star: home,
        orbit,
    });
    s.advance(&[b]);
    let p = planet_at(&mut s, home, orbit);
    assert_eq!(p.owner, None);
    assert!(p.body.regions.iter().all(|r| r.others() == Some(NATIVES)));
    assert!(!s.fleets.ships[ship.0 as usize].gone);
}

/// On a planet nobody owns a special counts twice: natives under one
/// that halves growth grow by a quarter of what their neighbours do.
#[test]
fn a_special_counts_twice_for_natives() {
    use moo3_core::Fixed;
    use moo3_sim::modifiers::Tag;
    use moo3_sim::specials::{outreach, Class, Effect, Extra, Special};
    let (mut s, _, home, orbit, _) = settlers_at_home();
    let half = Fixed::from_ratio(1, 2).unwrap();
    let p = planet_at(&mut s, home, orbit);
    for r in &mut p.body.regions[..2] {
        r.population = half;
        r.people = Some(NATIVES);
        r.ecosystem = 0;
        r.specials.clear();
    }
    p.specials.clear();
    p.body.regions[0].specials.push(Special {
        class: Class::Generic,
        name: Tag::new("spSlow"),
        description: Tag::new("spSlowD"),
        guard: 0,
        durable: 50,
        outreach: outreach::REGION,
        effect: vec![Effect {
            tag: Tag::new("mPopGrow"),
            op: b'*',
            value: half,
        }],
        discover: Vec::new(),
        flags: [0; 2],
        extra: Extra::None,
    });
    s.advance(&[]);
    let p = planet_at(&mut s, home, orbit);
    let slow = p.body.regions[0].population - half;
    let plain = p.body.regions[1].population - half;
    assert!(plain > Fixed::ZERO);
    // A quarter, give or take the fixed-point rounding.
    let quarter = plain.div_int(4);
    assert!(
        (slow - quarter).abs() <= Fixed::from_raw(4),
        "{slow} {plain}"
    );
}

/// A colony ship puts down the people aboard, not its owner's own
/// (`0x4627c0` reads the ship's `+0xa` and `+0xb`).
#[test]
fn a_ship_settles_the_people_aboard() {
    use moo3_core::Fixed;
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (mut s, me, home, orbit, tf) = settlers_at_home();
    let ship = s.fleets.task_forces[tf.0 as usize].rings.core[0];
    s.fleets.ships[ship.0 as usize].people = Some(NATIVES);
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::Colonize {
        task_force: tf,
        star: home,
        orbit,
    });
    s.advance(&[b]);
    let p = planet_at(&mut s, home, orbit);
    assert_eq!(p.owner, Some(me));
    let mut settled = p.body.regions.iter();
    let settled = settled.find(|r| r.population > Fixed::ZERO).unwrap();
    assert_eq!(settled.others(), Some(NATIVES));
}

/// Where nobody lived, a planet-wide special does not count on the turn a
/// colony lands: the planet has no colony record yet (`0x6a1f20`).
#[test]
fn a_planets_own_specials_miss_the_landing() {
    use moo3_core::Fixed;
    use moo3_sim::modifiers::Tag;
    use moo3_sim::specials::{outreach, Class, Effect, Extra, Special};
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (mut plain, me, home, orbit, tf) = settlers_at_home();
    let p = planet_at(&mut plain, home, orbit);
    p.specials.clear();
    p.body.regions.iter_mut().for_each(|r| r.specials.clear());
    let mut slow = plain.clone();
    planet_at(&mut slow, home, orbit).specials.push(Special {
        class: Class::Generic,
        name: Tag::new("spSlow"),
        description: Tag::new("spSlowD"),
        guard: 0,
        durable: 50,
        outreach: outreach::PLANET,
        effect: vec![Effect {
            tag: Tag::new("mPopGrow"),
            op: b'*',
            value: Fixed::from_ratio(1, 2).unwrap(),
        }],
        discover: Vec::new(),
        flags: [0; 2],
        extra: Extra::None,
    });
    let people = |s: &mut moo3_sim::GameState| {
        let regions = planet_at(s, home, orbit).body.regions.iter();
        regions.fold(Fixed::ZERO, |a, r| a + r.population)
    };
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::Colonize {
        task_force: tf,
        star: home,
        orbit,
    });
    plain.advance(&[b.clone()]);
    slow.advance(&[b]);
    let landed = people(&mut plain);
    assert!(landed > Fixed::from_int(2), "{landed}");
    assert_eq!(people(&mut slow), landed);
    // The next turn it does.
    plain.advance(&[]);
    slow.advance(&[]);
    assert!(people(&mut slow) < people(&mut plain));
}

/// On a planet nobody owns the `MaxPop` technologies of the empire that
/// holds a region count for its limit on the planet's moons (`0x6b1e30`),
/// not on the planet itself (`0x6bc420`), and its growth technologies not
/// at all. Until network protocol 35 they counted on the planet too.
#[test]
fn a_holders_technologies_raise_the_moons_shares_only() {
    use moo3_core::Fixed;
    use moo3_sim::modifiers::{Combine, Entry, Tag};
    let (mut s, me, home, orbit, _) = settlers_at_home();
    let own = moo3_sim::migration::people_of(&s.races.as_ref().unwrap().race(0).unwrap());
    let half = Fixed::from_ratio(1, 2).unwrap();
    let p = planet_at(&mut s, home, orbit);
    p.moons.clear();
    let r = &mut p.body.regions[0];
    (r.population, r.people, r.holder) = (half, Some(own), Some(me));
    let mut moon = s.clone();
    let p = planet_at(&mut moon, home, orbit);
    p.moons = vec![p.body.clone()];
    let today = moo3_sim::PastRules::default();
    let grown = |s: &moo3_sim::GameState, entry: Option<Entry>, rules| {
        let mut s = s.clone();
        s.empires[me.0 as usize].tech.effects.0.extend(entry);
        s.advance_by(&[], rules);
        let p = planet_at(&mut s, home, orbit);
        assert_eq!(p.owner, None);
        p.body.regions[0].population
    };
    let entry = |tag, op, value| {
        Some(Entry {
            tag: Tag::new(tag),
            op,
            value: Fixed::from_int(value),
        })
    };
    let plain = grown(&s, None, today);
    assert!(plain > half);
    assert_eq!(grown(&s, entry("mPopGrow", Combine::Mul, 2), today), plain);
    let more = entry("MaxPop", Combine::Add, 5);
    assert_eq!(grown(&s, more, today), plain);
    assert!(grown(&moon, more, today) > grown(&moon, None, today));
    // Saves from before play as they did.
    let mut builds = moo3_sim::PastRules::ALL.into_iter();
    let past = builds.find(|p| p.holders_limits_whole).unwrap();
    assert!(!past.before_kept_orders);
    assert!(grown(&s, more, past) > plain);
}

/// A game with two empires and one of the first empire's task forces
/// moved to the second's home star carrying `units`; returns the state,
/// the task force, a second (empty) one of the first empire there, the
/// star and the homeworld's orbit.
fn invasion_setup(
    units: Vec<moo3_sim::ground::Trooper>,
) -> (
    moo3_sim::GameState,
    moo3_core::TaskForceId,
    moo3_core::TaskForceId,
    moo3_core::StarId,
    u8,
) {
    invasion_among(2, units)
}

/// [`invasion_setup`] in a game of `empires`, all but the first the computer's.
fn invasion_among(
    empires: usize,
    units: Vec<moo3_sim::ground::Trooper>,
) -> (
    moo3_sim::GameState,
    moo3_core::TaskForceId,
    moo3_core::TaskForceId,
    moo3_core::StarId,
    u8,
) {
    use moo3_sim::ground::GroundForce;
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let setups: Vec<_> = (0..empires)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: if i == 0 {
                Controller::Human
            } else {
                Controller::Ai
            },
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &fleet_config(), &setups);
    let (me, them) = (s.empires[1].id, s.empires[2].id);
    let target = s.empires[2].home.unwrap();
    let orbit = s.galaxy.systems[target.0 as usize]
        .as_ref()
        .unwrap()
        .planets
        .iter()
        .find(|p| p.owner == Some(them))
        .unwrap()
        .orbit;
    let mine: Vec<_> = s
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.owner == me)
        .map(|t| t.id)
        .collect();
    for &id in &mine[..2] {
        let t = &mut s.fleets.task_forces[id.0 as usize];
        t.star = target;
        t.travel = None;
    }
    // Room for them all.
    for d in &mut s.empires[1].designs {
        d.troop_capacity = units.len() as i64;
    }
    s.fleets.task_forces[mine[0].0 as usize].troops = vec![GroundForce {
        empire: me,
        units,
        breaking: false,
        kind: 0,
        formed: None,
        fought: false,
        name: String::new(),
    }];
    (s, mine[0], mine[1], target, orbit)
}

/// Each side may order its battle plan for a planet's ground battle;
/// plans outside the side's range are refused or ignored, and the plans
/// are used up by the turn's battles.
#[test]
fn sides_order_battle_plans() {
    use moo3_sim::ground::{unit, Trooper, UnitRows};
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let fight = |plans: &[u8], weapons: Option<([bool; 3], u8)>| {
        let unit = Trooper {
            rows: UnitRows {
                kind: unit::ARMOR,
                level: 2,
                ..Default::default()
            },
            ..Default::default()
        };
        let (mut s, tf, _, target, orbit) = invasion_setup(vec![unit; 12]);
        std::sync::Arc::make_mut(s.races.as_mut().unwrap()).ground = g.ground.clone();
        let me = s.empires[1].id;
        let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
        b.push(Command::LandTroops {
            task_force: tf,
            star: target,
            orbit,
        });
        for &plan in plans {
            b.push(Command::GroundPlan {
                star: target,
                orbit,
                plan,
            });
        }
        if let Some((special, collateral)) = weapons {
            b.push(Command::GroundWeapons {
                star: target,
                orbit,
                special,
                collateral,
            });
        }
        let report = s.advance(&[b]);
        let bad: Vec<_> = report.rejected.iter().filter_map(|r| r.command).collect();
        assert!(s.ground.plans.is_empty());
        let ordered = plans.len() > bad.len() || weapons.is_some();
        // The record tells the sides' forces as they came and as they went,
        // and which side gave orders.
        let [r] = &report.ground[..] else {
            panic!("one battle on the ground");
        };
        assert_eq!(r.ordered, [ordered, false]);
        assert_eq!(r.before[0].units, 12);
        assert!(r.before[0].strength > 0 && r.turns == 0);
        for side in 0..2 {
            assert!(r.after[side].units <= r.before[side].units);
            assert!(r.after[side].strength <= r.before[side].strength);
            let of = |f: &&moo3_sim::ground::GroundForce| f.empire == r.empires[side];
            let came: usize = r.forces.iter().filter(of).map(|f| f.units.len()).sum();
            assert_eq!(came, r.before[side].units);
        }
        (bad, s.state_hash())
    };
    let run = |plans: &[u8]| fight(plans, None);
    let (bad, plain) = run(&[]);
    assert!(bad.is_empty());
    let (bad, _) = run(&[0, 1, 23, 24, 46]);
    assert_eq!(bad, [1, 2, 3, 4, 5], "fail, surrender and unknown plans");
    // A defender plan from the attacker is ignored.
    let (bad, ignored) = run(&[30]);
    assert!(bad.is_empty());
    assert_eq!(ignored, plain);
    let (_, a) = run(&[2]);
    let (_, b) = run(&[22]);
    assert!(a != b, "the plan changes the battle");
    let (_, none) = fight(&[2], Some(([false; 3], 0)));
    let (_, armed) = fight(&[2], Some(([true; 3], 0)));
    let (_, harsh) = fight(&[2], Some(([false; 3], 2)));
    assert!(none != armed, "the weapons change the battle");
    assert!(none != harsh, "so does the collateral damage");
}

/// A side may authorize nuclear, biological and chemical weapons and more
/// collateral damage: the region fought over loses more people.
#[test]
fn ground_battles_take_weapon_orders() {
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let run = |orders: &[(u8, [bool; 3], u8)]| {
        let (mut s, tf, _, target, orbit) = invasion_setup(vec![Default::default(); 12]);
        let me = s.empires[1].id;
        let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
        b.push(Command::LandTroops {
            task_force: tf,
            star: target,
            orbit,
        });
        for &(at, special, collateral) in orders {
            b.push(Command::GroundWeapons {
                star: target,
                orbit: at,
                special,
                collateral,
            });
        }
        let report = s.advance(&[b]);
        let bad: Vec<_> = report.rejected.iter().filter_map(|r| r.command).collect();
        assert!(s.ground.weapons.is_empty(), "used up in the turn");
        (bad, s.state_hash())
    };
    let orbit = invasion_setup(Vec::new()).4;
    let (bad, low) = run(&[(orbit, [false; 3], 0)]);
    assert!(bad.is_empty());
    let (bad, refused) = run(&[
        (orbit, [false; 3], 0),
        (orbit, [true; 3], 3),
        (99, [true; 3], 1),
    ]);
    assert_eq!(bad, [2, 3], "no such setting, no such planet");
    assert_eq!(refused, low);
    // The last order counts.
    let (_, last) = run(&[(orbit, [true; 3], 2), (orbit, [false; 3], 0)]);
    assert_eq!(last, low);
}

/// A task force bombards another empire's colony in the bombardment
/// step: the planet's people die off; bad levels and the issuer's own
/// planets are refused.
#[test]
fn task_forces_bombard_planets() {
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (mut s, tf, _, target, orbit) = invasion_setup(Vec::new());
    let me = s.empires[1].id;
    for d in &mut s.empires[1].designs {
        d.bombard = moo3_core::Fixed::from_int(400);
    }
    let home = s.empires[1].home.unwrap();
    let home_orbit = s.galaxy.systems[home.0 as usize]
        .as_ref()
        .unwrap()
        .planets
        .iter()
        .find(|p| p.owner == Some(me))
        .unwrap()
        .orbit;
    let people = |s: &moo3_sim::GameState| {
        s.galaxy.systems[target.0 as usize]
            .as_ref()
            .unwrap()
            .planets
            .iter()
            .find(|p| p.orbit == orbit)
            .unwrap()
            .body
            .regions
            .iter()
            .fold(moo3_core::Fixed::ZERO, |a, r| a + r.population)
    };
    let before = people(&s);
    assert!(before > moo3_core::Fixed::ZERO);
    // The two have met, so the losses count against the bomber.
    let them = s.empires[2].id;
    let party = |id| moo3_sim::diplomacy::Party {
        id,
        species: 0,
        government: 0,
        no_slaves: false,
        mods: Default::default(),
        gross_product: 0,
        research: 0,
        taxes: 0,
        series: 0,
        member: false,
        stars: Default::default(),
    };
    if s.diplomacy.relation(me, them).is_none() {
        let (rules, d) = (Default::default(), &mut s.diplomacy);
        moo3_sim::diplomacy::establish(d, &rules, &party(me), &party(them), 1);
    }
    let bombard = |star, orbit, level| Command::Bombard {
        task_force: tf,
        star,
        orbit,
        level,
    };
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(bombard(target, orbit, 4))
        .push(bombard(target, orbit, 0))
        .push(bombard(target, orbit, 5))
        .push(bombard(home, home_orbit, 4));
    let report = s.advance(&[b]);
    let bad: Vec<_> = report.rejected.iter().map(|r| r.command).collect();
    assert_eq!(bad, [Some(1), Some(2), Some(3)]);
    let after = people(&s);
    eprintln!("people {} -> {}", before.to_f64(), after.to_f64());
    assert!(after < before);
    assert!(s.ground.bombardments.is_empty());
    let r = s.diplomacy.relation(me, them).unwrap();
    assert!(r.side(them).unwrap().losses.population > moo3_core::Fixed::ZERO);
    assert_eq!(
        r.side(me).unwrap().losses.population,
        moo3_core::Fixed::ZERO
    );
    // Both empires hear of it, each with the other and the planet.
    let owner = s.galaxy.systems[target.0 as usize]
        .as_ref()
        .unwrap()
        .planets
        .iter()
        .find(|p| p.orbit == orbit)
        .unwrap()
        .owner
        .unwrap();
    let told = |e, k: &str| {
        report
            .reports
            .iter()
            .filter(|r| r.empire == e && r.kind == k)
            .count()
    };
    assert_eq!(told(me, moo3_sim::reports::kind::WE_BOMBARDED), 1);
    assert_eq!(told(owner, moo3_sim::reports::kind::THEY_BOMBARDED), 1);
}

/// The first of the builds before a strike bombarded once with all it has.
fn strikes_apart() -> moo3_sim::PastRules {
    let mut builds = moo3_sim::PastRules::ALL.into_iter();
    builds.find(|p| p.strikes_apart).unwrap()
}

/// The New Orions' strike bombards its planet once, with what all its task
/// forces have together (`0x637080`), and is told once. Until network protocol
/// 93 each task force did so by itself, as any other empire's orders still do.
#[test]
fn a_strike_bombards_once_with_all_it_has() {
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (start, first, second, star, orbit) = invasion_setup(Vec::new());
    let me = start.empires[1].id;
    let orions = start.empires[0].id;
    // Regions share a strength of 3 x regions - 1: too little for one round
    // of 5 a region from either task force, enough from both.
    let run = |by, rules: moo3_sim::PastRules| {
        let mut s = start.clone();
        s.skip.space_battles = true;
        // Orders are taken from people only.
        s.empires[0].controller = moo3_sim::Controller::Human;
        let regions = planet_at(&mut s, star, orbit).body.regions.len() as i64;
        let mut designs = s.empires[1].designs.clone();
        for d in &mut designs {
            d.bombard = Fixed::ZERO;
        }
        for tf in [first, second] {
            let force = &mut s.fleets.task_forces[tf.0 as usize];
            force.owner = by;
            force.rings.core.truncate(1);
            force.rings.escorts.clear();
            force.rings.pickets.clear();
            let ship = force.rings.core[0].0 as usize;
            let of = &mut designs[usize::from(s.fleets.ships[ship].design)];
            of.bombard = Fixed::from_int(3 * regions);
            let force = &s.fleets.task_forces[tf.0 as usize];
            let rings = [
                &force.rings.core,
                &force.rings.escorts,
                &force.rings.pickets,
            ];
            let ids: Vec<_> = rings.into_iter().flatten().copied().collect();
            for id in ids {
                s.fleets.ships[id.0 as usize].owner = by;
            }
        }
        let slot = s.empires.iter().position(|e| e.id == by).unwrap();
        s.empires[slot].designs = designs;
        let mut b = CommandBuffer::new(Issuer::Empire(by), 0);
        for task_force in [first, second] {
            b.push(Command::Bombard {
                task_force,
                star,
                orbit,
                level: 4,
            });
        }
        let r = s.advance_by(&[b], rules);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        let kind = moo3_sim::reports::kind::WE_BOMBARDED;
        let told = r
            .reports
            .iter()
            .filter(|x| x.empire == by && x.kind == kind);
        let people = planet_at(&mut s, star, orbit).body.regions.iter();
        let people = people.fold(Fixed::ZERO, |a, r| a + r.population);
        (told.count(), people)
    };
    let (once, struck) = run(orions, Default::default());
    let (apart, spared) = run(orions, strikes_apart());
    assert_eq!((once, apart), (1, 2));
    assert!(struck < spared, "{struck} {spared}");
    assert_eq!(run(me, Default::default()).0, 2);
}

/// What is on a planet itself, such as its caves' `MaxPop`, makes room in the
/// planet's own figure and not in its moons' shares: a moon reads the asking
/// empire's lists only (`0x6b1e30`). Until network protocol 93 it counted
/// there too.
#[test]
fn a_planets_caves_make_no_room_on_its_moons() {
    let (mut s, _, _, star, orbit) = invasion_setup(Vec::new());
    let them = s.empires[2].id;
    let room = |s: &moo3_sim::GameState| {
        let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
        let p = system.planets.iter().find(|p| p.orbit == orbit).unwrap();
        s.planet_room(p, them, None)
    };
    let caves = moo3_sim::modifiers::Entry {
        tag: moo3_sim::modifiers::Tag::new("MaxPop"),
        op: moo3_sim::modifiers::Combine::Add,
        value: Fixed::from_int(2),
    };
    // What the caves add with a moon and without one.
    let mut added = |moon: bool, past: bool| {
        let p = planet_at(&mut s, star, orbit);
        let body = p.body.clone();
        p.moons = if moon { vec![body] } else { Vec::new() };
        p.event_effects.clear();
        let races = std::sync::Arc::make_mut(s.races.as_mut().unwrap());
        races.moons_share_specials = past;
        let before = room(&s);
        planet_at(&mut s, star, orbit).event_effects.push(caves);
        room(&s) - before
    };
    let alone = added(false, false);
    assert!(alone > Fixed::ZERO);
    assert_eq!(added(true, false), alone);
    assert_eq!(added(false, true), alone);
    assert!(added(true, true) > alone);
}

/// Troops aboard a task force land on a colony where it is, and the task
/// force disbands. On another empire's colony that starts a ground
/// battle the same turn; with the fixture's tables the invaders are
/// beaten and the planet leaves the battle list.
#[test]
fn troops_land_on_a_colony() {
    use moo3_sim::ground::Trooper;
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (mut s, tf, empty, target, orbit) = invasion_setup(vec![Trooper::default(); 3]);
    let (me, them) = (s.empires[1].id, s.empires[2].id);
    let land = |task_force, orbit| Command::LandTroops {
        task_force,
        star: target,
        orbit,
    };
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(land(empty, orbit))
        .push(land(tf, 9))
        .push(land(tf, orbit))
        .push(land(tf, orbit));
    let report = s.advance(&[b]);
    let bad: Vec<_> = report.rejected.iter().map(|r| r.command).collect();
    assert_eq!(
        bad,
        [Some(0), Some(1), Some(3)],
        "no troops, no planet, gone"
    );
    let t = &s.fleets.task_forces[tf.0 as usize];
    assert!(t.disbanded && t.troops.is_empty() && t.rings.core.is_empty());
    let planet = s.galaxy.systems[target.0 as usize]
        .as_ref()
        .unwrap()
        .planets
        .iter()
        .find(|p| p.orbit == orbit)
        .unwrap();
    assert_eq!(planet.owner, Some(them));
    assert!(planet.troops.iter().all(|f| f.empire != me));
    assert!(s.ground.sieges.is_empty());
}

/// With ground battles left out (a test's switch), landed troops wait on the
/// planet and fight once the battles are back.
#[test]
fn landed_troops_wait_without_ground_battles() {
    use moo3_sim::ground::Trooper;
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (mut s, tf, _, target, orbit) = invasion_setup(vec![Trooper::default(); 3]);
    let me = s.empires[1].id;
    s.skip.ground_battles = true;
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::LandTroops {
        task_force: tf,
        star: target,
        orbit,
    });
    let report = s.advance(&[b]);
    assert!(report.rejected.is_empty() && report.ground.is_empty());
    assert_eq!(s.ground.sieges.len(), 1);
    s.skip = Default::default();
    assert_eq!(s.advance_turn().ground.len(), 1);
}

/// Units in an empire's pool board a task force or garrison a colony as
/// new forces; a unit cannot be used twice or while it regroups.
#[test]
fn troops_board_and_garrison() {
    use moo3_sim::ground::Trooper;
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (mut s, tf, _, target, orbit) = invasion_setup(Vec::new());
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    let home_orbit = s.galaxy.systems[home.0 as usize]
        .as_ref()
        .unwrap()
        .planets
        .iter()
        .find(|p| p.owner == Some(me))
        .unwrap()
        .orbit;
    s.fleets.task_forces[tf.0 as usize].troops.clear();
    for d in &mut s.empires[1].designs {
        d.troop_capacity = 2;
    }
    let room = s
        .fleets
        .troop_capacity(tf.0 as usize, &s.empires[1].designs);
    assert!(room >= 2);
    let waiting = Trooper {
        regroup: 3,
        ..Default::default()
    };
    s.empires[1].troop_pool = vec![Some(Trooper::default()); 4];
    s.empires[1].troop_pool.push(Some(waiting));
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::LoadTroops {
        task_force: tf,
        units: vec![0, 1],
        level: 0,
    })
    .push(Command::LoadTroops {
        task_force: tf,
        units: vec![1],
        level: 0,
    })
    .push(Command::LoadTroops {
        task_force: tf,
        units: vec![4],
        level: 0,
    })
    .push(Command::GarrisonTroops {
        star: target,
        orbit,
        units: vec![2],
        level: 0,
        name: "1 Infantry Division".into(),
    })
    .push(Command::GarrisonTroops {
        star: home,
        orbit: home_orbit,
        units: vec![2, 3],
        level: 1,
        name: "1 Infantry Division".into(),
    });
    let report = s.advance(&[b]);
    let bad: Vec<_> = report.rejected.iter().map(|r| r.command).collect();
    assert_eq!(
        bad,
        [Some(1), Some(2), Some(3)],
        "taken, regrouping, not ours"
    );
    assert_eq!(s.fleets.task_forces[tf.0 as usize].troops[0].units.len(), 2);
    let planet = s.galaxy.systems[home.0 as usize]
        .as_ref()
        .unwrap()
        .planets
        .iter()
        .find(|p| p.orbit == home_orbit)
        .unwrap();
    assert_eq!(planet.troops.len(), 1);
    assert_eq!(planet.troops[0].units.len(), 2);
    assert_eq!(planet.troops[0].kind, 1, "formed as a corps");
    assert!(s.ground.sieges.is_empty(), "our own colony");
    let pool = &s.empires[1].troop_pool;
    assert!(pool[..4].iter().all(Option::is_none));
    assert_eq!(pool[4].unwrap().regroup, 1, "a turn takes two off");
    // The task force has room for `room` units in all.
    let free = (room - 2) as u32;
    let base = s.empires[1].troop_pool.len() as u32;
    s.empires[1]
        .troop_pool
        .extend(vec![Some(Trooper::default()); free as usize + 1]);
    let mut b = CommandBuffer::new(Issuer::Empire(me), 1);
    b.push(Command::LoadTroops {
        task_force: tf,
        units: (base..=base + free).collect(),
        level: 0,
    })
    .push(Command::LoadTroops {
        task_force: tf,
        units: (base..base + free).collect(),
        level: 0,
    });
    let report = s.advance(&[b]);
    let bad: Vec<_> = report.rejected.iter().map(|r| r.command).collect();
    assert_eq!(bad, [Some(0)], "no room");
}

/// On the shipped tables a big landing of elite battleoids takes a
/// homeworld held only by militia: the planet changes hands, its regions
/// are subjugated, the invaders stay on it, and the run is repeatable.
#[test]
fn real_invasion_in_the_turn() {
    use moo3_sim::ground::{unit, Trooper, UnitRows};
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let run = || {
        let elite = Trooper {
            rows: UnitRows {
                kind: unit::BATTLEOID,
                level: 5,
                ..Default::default()
            },
            ..Default::default()
        };
        let (mut s, tf, _, target, orbit) = invasion_setup(vec![elite; 40]);
        std::sync::Arc::make_mut(s.races.as_mut().unwrap()).ground = g.ground.clone();
        let me = s.empires[1].id;
        let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
        b.push(Command::LandTroops {
            task_force: tf,
            star: target,
            orbit,
        });
        assert!(s.advance(&[b]).rejected.is_empty());
        for _ in 0..5 {
            if s.ground.sieges.is_empty() {
                break;
            }
            // While they fight, what the invader took is its own.
            let planets = &s.galaxy.systems[target.0 as usize]
                .as_ref()
                .unwrap()
                .planets;
            let planet = planets.iter().find(|p| p.orbit == orbit).unwrap();
            for r in planet.body.regions.iter().filter(|r| r.holder.is_some()) {
                assert_eq!((r.holder, r.unrest_state), (Some(me), 5));
            }
            s.advance_turn();
        }
        let planet = s.galaxy.systems[target.0 as usize]
            .as_ref()
            .unwrap()
            .planets
            .iter()
            .find(|p| p.orbit == orbit)
            .unwrap()
            .clone();
        (s.state_hash().full, s.ground.sieges.clone(), planet, me)
    };
    let (hash, sieges, planet, me) = run();
    eprintln!(
        "owner {:?} troops {:?} unrest {:?} sieges {sieges:?}",
        planet.owner,
        planet
            .troops
            .iter()
            .map(|f| (f.empire, f.units.len()))
            .collect::<Vec<_>>(),
        planet
            .body
            .regions
            .iter()
            .map(|r| r.unrest_state)
            .collect::<Vec<_>>()
    );
    assert_eq!(planet.owner, Some(me));
    assert!(sieges.is_empty());
    assert!(planet.troops.iter().all(|f| f.empire == me));
    assert!(planet
        .body
        .regions
        .iter()
        .filter(|r| r.population > moo3_core::Fixed::ZERO)
        .all(|r| r.unrest_state < 5 && r.holder.is_none()));
    assert_eq!(run().0, hash);
}

/// Besiegers whose last region is won back have lost, however many of them
/// are left (`0x595400`, `0x5952b0`): the force breaks up that same turn, its
/// survivors go to the reserve to regroup, and the SitRep tells both.
#[test]
fn real_besiegers_who_lose_their_last_region_go_to_the_reserve() {
    use moo3_sim::ground::{self, unit, GroundForce, Siege, Trooper, UnitRows};
    use moo3_sim::reports::kind;
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let (mut s, _, _, star, orbit) = invasion_setup(Vec::new());
    std::sync::Arc::make_mut(s.races.as_mut().unwrap()).ground = g.ground.clone();
    let me = s.empires[1].id;
    let marine = Trooper {
        rows: UnitRows {
            kind: unit::MARINE,
            ..Default::default()
        },
        ..Default::default()
    };
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let planet = system.planets.iter_mut().find(|p| p.orbit == orbit);
    let planet = planet.unwrap();
    planet.troops = vec![GroundForce {
        empire: me,
        units: vec![marine; 5],
        breaking: false,
        kind: 0,
        formed: None,
        fought: true,
        name: "1 Marine Corps".into(),
    }];
    planet.body.regions[0].holder = Some(me);
    planet.body.regions[0].unrest_state = 5;
    s.ground.sieges = vec![Siege {
        star,
        orbit,
        turns: 1,
    }];
    s.empires[1].troop_pool.clear();
    s.reports.clear();
    // The first turn whose dice beat them with some left.
    let (after, record) = (0..500)
        .find_map(|turn| {
            let mut s = s.clone();
            s.turn = turn;
            let record = ground::fight_ground_battles(&mut s).remove(0);
            (record.result == ground::REPULSED && record.after[0].units > 0).then_some((s, record))
        })
        .expect("no battle was lost with units left");
    let left = record.after[0].units;
    assert_eq!(troops_on(&after, (star, orbit)), []);
    assert!(after.ground.sieges.is_empty());
    let planets = &after.galaxy.systems[star.0 as usize]
        .as_ref()
        .unwrap()
        .planets;
    let planet = planets.iter().find(|p| p.orbit == orbit).unwrap();
    assert!(planet.body.regions.iter().all(|r| r.holder.is_none()));
    let pool: Vec<_> = after.empires[1].troop_pool.iter().flatten().collect();
    assert_eq!(pool.len(), left);
    assert!(pool.iter().all(|u| u.regroup == ground::REGROUP_TURNS));
    let name = "1 Marine Corps".to_owned();
    assert_eq!(disbands(&after.reports), [(name, me, left as i64)]);
    let told = moo3_sim::reports::ground(&record);
    assert_eq!(
        (told[0].empire, told[0].kind.as_ref()),
        (me, kind::GROUND_ATTACK_LOST)
    );
}

/// The shipped designs: the colony ships carry one pod, the outpost ship
/// one outpost, and the starting ships fly at warp 85.
#[test]
fn real_design_pods_and_speed() {
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let designs = install.unwrap().ship_designs().unwrap();
    let get =
        |name: &str| moo3_sim::fleet::Design::from_data(designs.by_file_name(name).unwrap().1, &[]);
    let colony = get("Colony Ship.shp");
    assert_eq!((colony.colony_pods, colony.outpost_pods), (1, 0));
    assert_eq!(colony.warp_speed, moo3_core::Fixed::from_int(85));
    let outpost = get("Outpost Ship.shp");
    assert_eq!((outpost.colony_pods, outpost.outpost_pods), (0, 1));
    assert_eq!(get("SystemColony.shp").colony_pods, 1);
    eprintln!(
        "costs: colony {}, outpost {}",
        colony.cost.to_f64(),
        outpost.cost.to_f64()
    );
    assert!(colony.cost > moo3_core::Fixed::ZERO && outpost.cost > moo3_core::Fixed::ZERO);
    let scout = get("Scout Ship.shp");
    assert_eq!((scout.colony_pods, scout.outpost_pods), (0, 0));
    assert_eq!(scout.troop_capacity, 0);
    // Some shipped design carries troops (troop pods, `TrpCap += 4`).
    let carriers: Vec<_> = designs
        .iter()
        .map(|(_, d)| moo3_sim::fleet::Design::from_data(d, &[]))
        .filter(|d| d.troop_capacity > 0)
        .map(|d| (d.name, d.troop_capacity))
        .collect();
    eprintln!("troop carriers: {carriers:?}");
    assert!(!carriers.is_empty());
    // Armed designs can bombard (the scout's gun too).
    assert!(scout.bombard > moo3_core::Fixed::ZERO);
    assert_eq!(colony.bombard, moo3_core::Fixed::ZERO);
    let armed = designs
        .iter()
        .map(|(_, d)| moo3_sim::fleet::Design::from_data(d, &[]))
        .filter(|d| d.bombard > moo3_core::Fixed::ZERO)
        .count();
    eprintln!("{armed} designs can bombard");
    assert!(armed > 10);
}

/// A person orders ships at the homeworld; the ship queue takes build
/// points from the planet's spending each turn and the ships appear at
/// the home star when the item is paid for.
#[test]
fn a_planet_builds_ordered_ships() {
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let config = fleet_config();
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: if i == 0 {
                Controller::Human
            } else {
                Controller::Ai
            },
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    let orbit = s.galaxy.systems[home.0 as usize]
        .as_ref()
        .unwrap()
        .planets
        .iter()
        .find(|p| p.owner == Some(me))
        .expect("a homeworld")
        .orbit;
    let before = s.fleets.ships.len();
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::BuildShips {
        star: home,
        orbit,
        design: 0,
        count: 2,
    })
    .push(Command::BuildShips {
        star: home,
        orbit,
        design: 99,
        count: 1,
    })
    .push(Command::BuildShips {
        star: home,
        orbit,
        design: 0,
        count: 11,
    });
    let report = s.advance(&[b]);
    assert_eq!(by(&report, Issuer::Empire(me)), 1);
    assert_eq!(report.rejected.len(), 2);
    let queue = |s: &GameState| {
        s.galaxy.systems[home.0 as usize]
            .as_ref()
            .unwrap()
            .planets
            .iter()
            .find(|p| p.orbit == orbit)
            .unwrap()
            .ship_queue
            .clone()
    };
    // Two ships of cost 50 less 2%.
    let q = queue(&s);
    assert!(q.is_empty() || q[0].cost == 98, "{q:?}");
    for _ in 0..30 {
        if queue(&s).is_empty() {
            break;
        }
        s.advance_turn();
    }
    assert!(queue(&s).is_empty(), "the queue never finished");
    let new: Vec<_> = s.fleets.ships[before..].iter().collect();
    assert_eq!(new.len(), 2);
    assert!(new
        .iter()
        .all(|x| x.owner == me && x.star == home && x.design == 0 && x.task_force.is_none()));
}

/// A unit trains once on the turn it is made, with the pool (`0x6736f0`):
/// the original's saves show new units with 5 points, still recruits, who
/// are regulars a turn later.
#[test]
fn a_new_unit_trains_once_the_turn_it_is_made() {
    use moo3_sim::ground::unit;
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let setups = [EmpireSetup {
        name: "E0".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(5, &fleet_config(), &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap().0 as usize;
    s.empires[1].troop_pool.clear();
    let planets = &mut s.galaxy.systems[home].as_mut().unwrap().planets;
    let planet = planets.iter_mut().find(|p| p.owner == Some(me)).unwrap();
    // Two infantry, all but paid for.
    planet.ship_queue = vec![moo3_sim::shipyard::BuildItem {
        design: unit::INFANTRY as u16,
        count: 2,
        cost: 1,
        min_turns: 1,
        turns: 0,
        progress: 0,
        building: None,
        troop: true,
        governor: false,
        region: None,
        scrap: false,
    }];
    let infantry = |s: &GameState| -> Vec<(i64, usize)> {
        let pool = s.empires[1].troop_pool.iter().flatten();
        pool.filter(|u| u.rows.kind == unit::INFANTRY)
            .map(|u| (u.experience, u.rows.level))
            .collect()
    };
    for _ in 0..10 {
        let mut before = s.clone();
        s.advance_turn();
        if !infantry(&s).is_empty() {
            // Until #557 they trained twice: a saved turn of that day.
            let past = moo3_sim::PastRules {
                recruits_train_twice: true,
                ..Default::default()
            };
            before.advance_by(&[], past);
            assert_eq!(infantry(&before), [(10, 1); 2], "by the earlier rule");
            break;
        }
    }
    assert_eq!(infantry(&s), [(5, 0); 2], "points and level as made");
    s.advance_turn();
    assert_eq!(infantry(&s), [(10, 1); 2], "a turn later");
}

/// Real tables: a homeworld recruits infantry through its ground unit
/// queue; the units join the empire's pool, ready to form forces. (The
/// person's governor queues ships and troops of its own as well.)
#[test]
fn real_recruits_join_the_pool() {
    use moo3_sim::ground::unit;
    use moo3_sim::{
        Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "E0".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(7, &config, &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    let orbit = s.galaxy.systems[home.0 as usize]
        .as_ref()
        .unwrap()
        .planets
        .iter()
        .find(|p| p.owner == Some(me))
        .unwrap()
        .orbit;
    let order = |kind, count| Command::RecruitTroops {
        star: home,
        orbit,
        kind,
        count,
    };
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(order(unit::INFANTRY as u8, 3))
        .push(order(unit::BATTLEOID as u8, 1))
        .push(order(unit::MILITIA as u8, 1))
        .push(order(unit::INFANTRY as u8, 11));
    let report = s.advance(&[b]);
    let bad: Vec<_> = report.rejected.iter().map(|r| r.command).collect();
    assert_eq!(bad, [Some(1), Some(2), Some(3)], "{:?}", report.rejected);
    let infantry = |s: &GameState| {
        s.empires[1]
            .troop_pool
            .iter()
            .flatten()
            .filter(|u| u.rows.kind == unit::INFANTRY)
            .count()
    };
    let start = infantry(&s);
    for _ in 0..30 {
        if infantry(&s) >= start + 3 {
            break;
        }
        s.advance_turn();
    }
    assert!(infantry(&s) >= start + 3, "the order never finished");
    // They fight as the homeworld's people, and waiting makes them
    // regulars.
    let rules = s.races.clone().unwrap();
    let me = &s.empires[1];
    let rows = moo3_sim::ground::people_rows(
        &rules.race_for(me.id, me.race).unwrap(),
        unit::INFANTRY,
        false,
    );
    assert!(rows.race_trait > 0, "a race has a ground combat rating");
    let fits = |u: &moo3_sim::ground::Trooper| {
        (u.rows.species, u.rows.race_trait) == (rows.species, rows.race_trait)
    };
    assert!(me.troop_pool.iter().flatten().all(fits));
    let slots = me.troop_pool.len();
    s.advance_turn();
    s.advance_turn();
    let waited = s.empires[1].troop_pool[..slots].iter().flatten();
    assert!(waited.filter(|u| u.rows.level > 0).count() > 0);
}

/// Real tables: a homeworld builds economy areas through its
/// improvement queue; each lands in a region with room, and areas of a
/// kind that cannot go anywhere (spaceports, before the technology) are
/// lost. (The person's planet governor adds its own areas to the queue
/// too.)
#[test]
fn real_areas_are_built_into_regions() {
    use moo3_sim::economy::AreaKind;
    use moo3_sim::{
        Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "E0".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(7, &config, &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    let planet = |s: &GameState| {
        s.galaxy.systems[home.0 as usize]
            .as_ref()
            .unwrap()
            .planets
            .iter()
            .find(|p| p.owner == Some(me))
            .unwrap()
            .clone()
    };
    let orbit = planet(&s).orbit;
    let count = |s: &GameState, k: AreaKind| {
        planet(s)
            .body
            .regions
            .iter()
            .flat_map(|r| r.areas.iter())
            .filter(|&a| a == k)
            .count()
    };
    let research = count(&s, AreaKind::Research);
    let free: usize = planet(&s)
        .body
        .regions
        .iter()
        .map(|r| r.areas.0[..2].iter().filter(|a| a.is_none()).count())
        .sum();
    assert!(free > 0, "the homeworld has no free slot");
    let order = |kind| Command::BuildArea {
        star: home,
        orbit,
        kind,
        at: u8::MAX,
    };
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(order(AreaKind::Research.code()))
        .push(order(AreaKind::Spaceport.code()))
        .push(order(0))
        .push(order(9));
    let report = s.advance(&[b]);
    let bad: Vec<_> = report.rejected.iter().map(|r| r.command).collect();
    // The spaceport has no region to go to without the technology, so it
    // is not queued (its region is chosen when it is queued, 5.10).
    assert_eq!(bad, [Some(1), Some(2), Some(3)], "{:?}", report.rejected);
    let queue = planet(&s).improvement_queue;
    let code = |k: AreaKind| u16::from(k.code());
    let mine = queue
        .iter()
        .position(|i| i.building.is_none() && i.design == code(AreaKind::Research))
        .expect("the research area is queued");
    assert_eq!(queue[mine].cost, g.dea.base_cost[3]);
    assert_eq!(queue[mine].min_turns, 2);
    // A place is planned for it in the region it will go to.
    let region = queue[mine].region.expect("queued with a region");
    let zones = planet(&s).zones;
    assert!(zones.iter().any(|z| z.kind == AreaKind::Research.code()
        && z.region == region
        && z.state == moo3_sim::zoning::QUEUED));
    for _ in 0..40 {
        s.advance_turn();
    }
    assert!(count(&s, AreaKind::Research) > research);
    assert_eq!(count(&s, AreaKind::Spaceport), 0);
    assert!(planet(&s)
        .zones
        .iter()
        .any(|z| z.kind == AreaKind::Research.code()
            && z.region == region
            && z.state == moo3_sim::zoning::BUILT));
}

/// A government area finished this turn has no staffing yet (area slot 33
/// stores it before the build queue runs), so it calms nothing until the
/// next turn, while one already there does (row 9.8, pass 168's
/// differences on two capitals in the autosaves).
#[test]
fn real_new_government_areas_calm_from_the_next_turn() {
    use moo3_sim::economy::AreaKind;
    use moo3_sim::{
        Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "E0".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(7, &config, &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    let index = |s: &GameState| {
        s.galaxy.systems[home.0 as usize]
            .as_ref()
            .unwrap()
            .planets
            .iter()
            .position(|p| p.owner == Some(me))
            .unwrap()
    };
    let i = index(&s);
    let planet =
        |s: &GameState| s.galaxy.systems[home.0 as usize].as_ref().unwrap().planets[i].clone();
    let orbit = planet(&s).orbit;
    let places = |s: &GameState| -> Vec<(usize, usize)> {
        let p = planet(s);
        let mut out = Vec::new();
        for (r, region) in p.body.regions.iter().enumerate() {
            for (slot, a) in region.areas.0.iter().enumerate() {
                if *a == Some(AreaKind::Government) {
                    out.push((r, slot));
                }
            }
        }
        out
    };
    let order = Command::BuildArea {
        star: home,
        orbit,
        kind: AreaKind::Government.code(),
        at: u8::MAX,
    };
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(order);
    let mut before = s.clone();
    let report = s.advance(&[b]);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    let had = places(&s);
    let mut new = None;
    for _ in 0..60 {
        before = s.clone();
        s.advance_turn();
        let now = places(&s);
        if now.len() > had.len() {
            new = now.into_iter().find(|p| !had.contains(p));
            break;
        }
    }
    let (region, slot) = new.expect("the government area is built");
    // The same area, there from the start of the turn instead.
    let mut there = before.clone();
    {
        let p = &mut there.galaxy.systems[home.0 as usize]
            .as_mut()
            .unwrap()
            .planets[i];
        let code = u16::from(AreaKind::Government.code());
        p.improvement_queue
            .retain(|q| !(q.building.is_none() && q.design == code));
        p.body.regions[region].areas.0[slot] = Some(AreaKind::Government);
    }
    there.advance_turn();
    assert_eq!(places(&there), places(&s));
    let unrest =
        |s: &GameState| -> Vec<Fixed> { planet(s).body.regions.iter().map(|r| r.unrest).collect() };
    let (fresh, old) = (unrest(&s), unrest(&there));
    assert!(
        fresh.iter().zip(&old).all(|(a, b)| a > b),
        "fresh {fresh:?} old {old:?}"
    );
}

/// A rich planet works out a gift for its empire at the end of the turn
/// and the ledger shows it; order 101 stops it. Order 103 marks an area:
/// the next turn pulls it down, pays some of its price back and zones the
/// kind asked for in its region (5.10).
#[test]
fn real_planets_send_gifts_and_pull_areas_down() {
    use moo3_sim::{
        Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "E0".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(7, &config, &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    fn at(
        s: &mut GameState,
        home: moo3_core::StarId,
        me: moo3_core::EmpireId,
    ) -> &mut moo3_sim::system::Planet {
        s.galaxy.systems[home.0 as usize]
            .as_mut()
            .unwrap()
            .planets
            .iter_mut()
            .find(|p| p.owner == Some(me))
            .unwrap()
    }
    let planet = |s: &mut GameState| at(s, home, me).clone();
    let orbit = planet(&mut s).orbit;
    at(&mut s, home, me).budget.balance = 60_000;
    // No grants to planets: a planet given one keeps its money.
    let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
    b.push(Command::SetBudgetShare { item: 0, share: 0 });
    s.advance(&[b]);
    let p = planet(&mut s);
    assert!(p.budget.gift > 0, "no gift from {}", p.budget.balance);
    assert!(p.budget.gift_on);
    let ledger = s.empires[1].ledger.planet_gifts;
    assert!(ledger > 0 && ledger <= p.budget.gift);
    // The next turn sends it: off the balance and, less what is lost on
    // the way, into the treasury.
    let (balance, treasury) = (p.budget.balance, s.empires[1].treasury);
    s.advance_turn();
    let p = planet(&mut s);
    assert!(p.budget.balance < balance - ledger);
    assert!(s.empires[1].treasury > treasury + ledger / 2);
    // The area to replace: the first one in a general slot.
    let (region, slot) = p
        .body
        .regions
        .iter()
        .enumerate()
        .find_map(|(r, reg)| reg.areas.0[0].map(|_| (r as u8, 0u8)))
        .expect("the homeworld has an area");
    let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
    b.push(Command::SetGift {
        star: home,
        orbit,
        on: false,
    })
    .push(Command::ReplaceArea {
        star: home,
        orbit,
        region,
        slot,
        kind: 7,
    })
    .push(Command::MarkArea {
        star: home,
        orbit,
        region: 0,
        slot: 2,
        on: true,
    });
    let before = planet(&mut s).body.regions[usize::from(region)].areas;
    let report = s.advance(&[b]);
    let bad: Vec<_> = report.rejected.iter().map(|r| r.command).collect();
    // Region 0 has no spaceport to mark.
    assert_eq!(bad, [Some(2)], "{:?}", report.rejected);
    let p = planet(&mut s);
    assert!(!p.budget.gift_on);
    assert_eq!(s.empires[1].ledger.planet_gifts, 0);
    // The area went, the one beside it moved into its slot, and a
    // recreation area is zoned for the region at the owner's asking.
    let after = p.body.regions[usize::from(region)].areas;
    assert_eq!(after.0[0], before.0[1]);
    assert_eq!(p.body.regions[usize::from(region)].marked, [None; 3]);
    assert!(p
        .zones
        .iter()
        .any(|z| z.kind == 7 && usize::from(z.region) == usize::from(region) && z.asked));
}

/// Order 72 switches a planet's viceroy off: the rate a person sets with
/// order 4 then stays, and their military orders nothing for the planet;
/// switched back on, the viceroy moves the rate again (5.10).
#[test]
fn real_kept_shares_hold_the_viceroy() {
    use moo3_sim::{
        Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "E0".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(7, &config, &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    let planet = |s: &GameState| {
        s.galaxy.systems[home.0 as usize]
            .as_ref()
            .unwrap()
            .planets
            .iter()
            .find(|p| p.owner == Some(me))
            .unwrap()
            .clone()
    };
    let orbit = planet(&s).orbit;
    s.advance_turn();
    // The viceroy's own shares are not kept.
    assert!(s.empires[1].kept_orders.is_empty());
    let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
    let category = moo3_sim::spending::PLANETARY as u8;
    let share = 321;
    b.push(Command::SetSpendingShare {
        star: home,
        orbit,
        category,
        share,
    });
    let report = s.advance(&[b]);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    let kept = &s.empires[1].kept_orders;
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept[0].category, Some(category));
    // The turn that carried it out aged it once already (`0x6737c4`).
    assert_eq!(kept[0].turns, moo3_sim::government::KEPT_SHARE_TURNS - 1);
    let mut still = 0;
    let mut free = false;
    for _ in 0..15 {
        let kept = &s.empires[1].kept_orders;
        let requests = moo3_sim::government::kept_shares(kept, home, orbit);
        let now = i64::from(planet(&s).budget.shares[usize::from(category)]);
        match requests.first() {
            // Held to the AU (the share is the least that pays it), unless
            // the budget could not pay.
            Some(r) => {
                let room = (10 - r.weight).max(0) * 10;
                assert!((now - 321).abs() <= room + 2, "{now} {r:?}");
                still += 1;
            }
            None => free |= (now - 321).abs() > 2,
        }
        s.advance_turn();
    }
    assert_eq!(still, 12);
    // A share another slider pushed counts, but is not kept, and leaves the
    // person's own order for it be.
    let give = |s: &mut moo3_sim::GameState, c: Command| {
        let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
        b.push(c);
        let mut next = s.clone();
        let report = next.advance(&[b]);
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        next
    };
    let push = Command::PushSpendingShare {
        star: home,
        orbit,
        category,
        share: 123,
    };
    let set = Command::SetSpendingShare {
        star: home,
        orbit,
        category,
        share,
    };
    assert!(give(&mut s, push.clone()).empires[1].kept_orders.is_empty());
    let mut s = give(&mut s, set);
    let kept = give(&mut s, push).empires[1].kept_orders.clone();
    assert_eq!((kept.len(), kept[0].value), (1, i64::from(share)));
    assert!(free, "the viceroy never took over");
}

/// The viceroy builds the area a person asked for before any other
/// (`PlayDEAI` and `PlayDEAD`), in the region they asked for it in.
#[test]
fn real_viceroy_builds_the_area_asked_for() {
    use moo3_sim::zoning::{self, OPEN};
    use moo3_sim::{
        Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    // Every kind a person may ask for but the first: the places start open.
    for kind in 1..=7u8 {
        let config = GalaxyConfig {
            star_count: 40,
            systems: Some(std::sync::Arc::new(g.stars.clone())),
            races: Some(RaceRules::new(&g, 2)),
            ..GalaxyConfig::default()
        };
        let setups = [EmpireSetup {
            name: "E0".into(),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        }];
        let mut s = GameState::with_empires(7, &config, &setups);
        let me = s.empires[1].id;
        let home = s.empires[1].home.unwrap();
        let planet = |s: &GameState| {
            let system = s.galaxy.systems[home.0 as usize].as_ref().unwrap();
            let own = system.planets.iter().find(|p| p.owner == Some(me));
            own.unwrap().clone()
        };
        let p = planet(&s);
        let place = (0..zoning::places(&p))
            .find(|&i| zoning::get(&p, i).state == OPEN && zoning::get(&p, i).kind == 0)
            .unwrap();
        let region = (0..p.body.regions.len() as u8)
            .find(|&r| {
                p.zones
                    .iter()
                    .filter(|z| z.region == r && z.kind != 0)
                    .count()
                    < 2
            })
            .unwrap();
        let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
        b.push(Command::SetZone {
            star: home,
            orbit: p.orbit,
            place: place as u8,
            action: 0,
            value: kind,
            region,
        });
        let before = p.zones.clone();
        let report = s.advance(&[b]);
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        let mut first = None;
        for _ in 0..12 {
            // The first place that is queued since.
            let p = planet(&s);
            first = (0..zoning::places(&p))
                .filter(|&i| before.get(i).is_none_or(|b| b.state == OPEN))
                .find(|&i| zoning::get(&p, i).state != OPEN);
            if let Some(i) = first {
                let z = zoning::get(&p, i);
                assert_eq!((i, z.kind, z.region), (place, kind, region));
                break;
            }
            s.advance_turn();
        }
        assert!(first.is_some(), "kind {kind} was never queued");
    }
}

#[test]
fn real_viceroy_switch() {
    use moo3_sim::{
        Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "E0".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(7, &config, &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    let planet = |s: &GameState| {
        s.galaxy.systems[home.0 as usize]
            .as_ref()
            .unwrap()
            .planets
            .iter()
            .find(|p| p.owner == Some(me))
            .unwrap()
            .clone()
    };
    let orbit = planet(&s).orbit;
    // The turn-1 colony ships come first, whatever the switch.
    s.advance_turn();
    let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
    b.push(Command::SetViceroy {
        star: home,
        orbit,
        on: false,
    })
    .push(Command::SetPlanetTax {
        star: home,
        orbit,
        rate: 50,
    });
    // Its ship queue emptied, so the military would fill it.
    let star = home.0 as usize;
    for p in s.galaxy.systems[star].as_mut().unwrap().planets.iter_mut() {
        if p.owner == Some(me) {
            p.ship_queue.clear();
        }
    }
    let report = s.advance(&[b]);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    let rate = moo3_core::Fixed::from_int(50).div_int(1000);
    // The empire keeps the person's order for ten turns (9.8).
    let kept = &s.empires[1].kept_orders;
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept[0].category, None);
    assert_eq!(
        (kept[0].star, kept[0].orbit, kept[0].value),
        (home, orbit, 50)
    );
    assert_eq!(kept[0].turns, moo3_sim::government::KEPT_TAX_TURNS - 1);
    for _ in 0..3 {
        s.advance_turn();
        let p = planet(&s);
        assert!(p.viceroy_off);
        assert_eq!(p.tax_rate, rate);
        assert!(p.ship_queue.is_empty(), "{:?}", p.ship_queue);
    }
    // Its first leader stays in his job whatever the government becomes,
    // and goes only when the planet has another owner.
    let first = planet(&s).leader.unwrap();
    assert_eq!(first.0, me);
    let mut harsh = s.clone();
    harsh.empires[1].oppression = if first.1 == 4 { 0 } else { 10 };
    harsh.advance_turn();
    assert_eq!(planet(&harsh).leader, Some(first));
    let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
    b.push(Command::SetViceroy {
        star: home,
        orbit,
        on: true,
    });
    s.advance(&[b]);
    // The kept order holds the viceroy within a step of the person's rate
    // while it lasts (a weight of 10 or more holds it still; the weight
    // starts at twice the ruler's ability and 5), and is gone eleven
    // turns after the order.
    for _ in 0..7 {
        s.advance_turn();
        // The viceroy read the record as the turn left it.
        let step = moo3_sim::government::kept_step(&s.empires[1].kept_orders, home, orbit);
        let p = planet(&s);
        let now = (p.tax_rate * moo3_core::Fixed::from_int(1000)).trunc();
        // (A step of 10 is the viceroy's own: no pull toward the order.)
        if let Some((kept, step)) = step.filter(|&(_, step)| step < 10) {
            assert!((now - kept).abs() <= step.max(1), "{now} {kept} {step}");
        }
    }
    assert!(s.empires[1].kept_orders.is_empty());
    s.advance_turn();
    let p = planet(&s);
    assert!(!p.viceroy_off);
    assert!(p.tax_rate > rate);
    assert!(!p.ship_queue.is_empty());
}

/// Order 102 makes a planet's military queue repeat: a ship it finishes
/// is ordered again at its end, and a person's military leaves the queue
/// alone (5.10).
#[test]
fn real_military_queue_repeats() {
    use moo3_sim::{
        Command, CommandBuffer, Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState,
        Issuer, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "E0".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(7, &config, &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    let planet = |s: &GameState| {
        s.galaxy.systems[home.0 as usize]
            .as_ref()
            .unwrap()
            .planets
            .iter()
            .find(|p| p.owner == Some(me))
            .unwrap()
            .clone()
    };
    let orbit = planet(&s).orbit;
    // The cheapest design.
    let design = s.empires[1]
        .designs
        .iter()
        .enumerate()
        .filter(|(_, d)| !d.deleted)
        .min_by_key(|(_, d)| d.cost)
        .map(|(i, _)| i as u16)
        .unwrap();
    for p in s.galaxy.systems[home.0 as usize]
        .as_mut()
        .unwrap()
        .planets
        .iter_mut()
    {
        p.ship_queue.clear();
    }
    let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
    b.push(Command::SetRepeat {
        star: home,
        orbit,
        on: true,
    })
    .push(Command::BuildShips {
        star: home,
        orbit,
        design,
        count: 1,
    });
    let report = s.advance(&[b]);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    let ships = |s: &GameState| {
        s.fleets
            .ships
            .iter()
            .filter(|x| x.owner == me && !x.gone && x.design == design)
            .count()
    };
    let before = ships(&s);
    let mut turns = 0;
    while ships(&s) == before {
        turns += 1;
        assert!(turns < 40, "the ship was never built");
        let q = &planet(&s).ship_queue;
        assert_eq!(q.len(), 1, "{q:?}");
        s.advance_turn();
    }
    let p = planet(&s);
    assert!(p.repeat);
    assert_eq!(p.ship_queue.len(), 1, "{:?}", p.ship_queue);
    assert_eq!(p.ship_queue[0].design, design);
    assert_eq!(p.ship_queue[0].progress, 0);
}

/// A nebula does nothing (5.10, rechecked in 5.12): the original gathers
/// its effects each turn and throws them away, and no other rule (combat
/// and shields included) reads one. A game with a nebula on a homeworld's star
/// plays the same as one without.
#[test]
fn nebulae_change_nothing() {
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "AI".into(),
        controller: Controller::Ai,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut with = GameState::with_empires(7, &config, &setups);
    let home = with.empires[1].home.unwrap();
    with.galaxy.nebulae.truncate(1);
    with.galaxy.nebulae[0].star = home;
    let mut without = with.clone();
    without.galaxy.nebulae.clear();
    for _ in 0..5 {
        with.advance_turn();
        without.advance_turn();
    }
    assert_eq!(with.galaxy.systems, without.galaxy.systems);
    assert_eq!(with.empires, without.empires);
}

/// A computer empire's planet governor orders economy areas on its own:
/// the homeworld's queue fills (never past three items from one order a
/// turn) and finished areas land in its regions.
#[test]
fn real_computer_empires_build_areas() {
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "AI".into(),
        controller: Controller::Ai,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(7, &config, &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    let planet = |s: &GameState| {
        s.galaxy.systems[home.0 as usize]
            .as_ref()
            .unwrap()
            .planets
            .iter()
            .find(|p| p.owner == Some(me))
            .unwrap()
            .clone()
    };
    let areas = |s: &GameState| {
        planet(s)
            .body
            .regions
            .iter()
            .flat_map(|r| r.areas.iter())
            .count()
    };
    let before = areas(&s);
    let mut most = 0;
    for _ in 0..30 {
        let r = s.advance(&[]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        most = most.max(planet(&s).improvement_queue.len());
    }
    assert!(most > 0, "the governor queued nothing");
    assert!(most <= 3, "the queue grew to {most}");
    assert!(areas(&s) > before, "no area was built");
}

/// A new colony with no farms is fed from the homeworld's spare food:
/// after the turn its shortage is filled and the homeworld counts the
/// food as eaten.
#[test]
fn real_colonies_are_fed_from_spare_food() {
    use moo3_core::Fixed;
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "E".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(7, &config, &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap().0 as usize;
    // Settle a planet of another system no one holds: a few people, no
    // areas.
    let star = (0..s.galaxy.systems.len())
        .find(|&i| {
            i != home
                && s.galaxy.systems[i].as_ref().is_some_and(|sys| {
                    sys.planets.iter().all(|p| p.owner.is_none())
                        && sys.planets.iter().any(|p| !p.body.regions.is_empty())
                })
        })
        .unwrap();
    let colony = {
        let sys = s.galaxy.systems[star].as_mut().unwrap();
        let p = sys
            .planets
            .iter_mut()
            .find(|p| !p.body.regions.is_empty())
            .unwrap();
        p.owner = Some(me);
        p.body.regions[0].population = Fixed::ONE;
        p.orbit
    };
    s.advance_turn();
    s.advance_turn();
    let get = |s: &GameState, star: usize, f: &dyn Fn(&moo3_sim::system::Planet) -> bool| {
        s.galaxy.systems[star]
            .as_ref()
            .unwrap()
            .planets
            .iter()
            .find(|p| f(p))
            .unwrap()
            .economy
    };
    let c = get(&s, star, &|p| p.orbit == colony);
    let h = get(&s, home, &|p| p.owner == Some(me));
    assert!(c.bio_food_needed > Fixed::ZERO, "the colony needs no food");
    assert_eq!(c.bio, Fixed::ZERO, "the colony grows food");
    // The homeworld's whole spare food goes to it; that may fall a little
    // short of what it needs.
    assert!(
        -c.bio_shortage < c.bio_food_needed.div_int(10),
        "the colony was not fed: {c:?}"
    );
    assert!(
        h.bio_eaten > h.bio_food_needed,
        "the homeworld gave nothing"
    );
}

/// Design orders: a bad design is refused; deleting a design keeps the
/// other designs' indexes and stops it being built.
#[test]
fn design_orders() {
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let config = fleet_config();
    let setups = [EmpireSetup {
        name: "E0".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(5, &config, &setups);
    let me = s.empires[1].id;
    let n = s.empires[1].designs.len();
    let home = s.empires[1].home.unwrap();
    let orbit = s.galaxy.systems[home.0 as usize]
        .as_ref()
        .unwrap()
        .planets
        .iter()
        .find(|p| p.owner == Some(me))
        .unwrap()
        .orbit;
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::AddDesign {
        data: vec![0xc1, 1, 2],
    })
    .push(Command::DeleteDesign { design: 0 })
    .push(Command::DeleteDesign { design: 0 })
    .push(Command::BuildShips {
        star: home,
        orbit,
        design: 0,
        count: 1,
    })
    .push(Command::BuildShips {
        star: home,
        orbit,
        design: 1,
        count: 1,
    });
    let report = s.advance(&[b]);
    let bad: Vec<_> = report.rejected.iter().map(|r| r.command).collect();
    assert_eq!(bad, [Some(0), Some(2), Some(3)]);
    assert_eq!(s.empires[1].designs.len(), n);
    assert!(s.empires[1].designs[0].deleted);
    assert!(!s.empires[1].designs[1].deleted);
}

/// A shipped design sent as an order joins the empire's designs with the
/// same figures as the file.
#[test]
fn real_design_order() {
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let mut mob = moo3_data::MobArchive::open(install.ships_mob()).unwrap();
    let data = mob.read("Ships/General/Colony Ship.shp").unwrap();
    let setups = [EmpireSetup {
        name: "E0".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(5, &fleet_config(), &setups);
    let me = s.empires[1].id;
    let n = s.empires[1].designs.len();
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::AddDesign { data });
    assert!(s.advance(&[b]).rejected.is_empty());
    let d = &s.empires[1].designs[n];
    assert_eq!(d.name, "Colony Ship");
    assert_eq!((d.mission, d.colony_pods), (8, 1));
    assert_eq!(d.cost, moo3_core::Fixed::from_int(925));
}

/// Fog of war: an empire starts with its home system explored and its
/// homeworld in full view, and a task force that reaches another star
/// explores it at the end of that turn.
#[test]
fn task_forces_explore_what_they_reach() {
    use moo3_sim::fog::Scan;
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let config = fleet_config();
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let me = s.empires[1].id;
    let them = s.empires[2].id;
    let home = s.empires[1].home.unwrap();
    assert!(s.fog.is_explored(me, home));
    assert!(!s.fog.is_explored(them, home));
    let system = s.galaxy.systems[home.0 as usize].as_ref().unwrap();
    for p in &system.planets {
        let want = if p.owner == Some(me) {
            Scan::Full
        } else {
            Scan::Surface
        };
        assert_eq!(moo3_sim::fog::scan(p, me), want);
        assert_eq!(moo3_sim::fog::scan(p, them), Scan::None);
    }
    let (lane, next) = s
        .galaxy
        .lanes
        .iter()
        .enumerate()
        .find_map(|(i, l)| {
            (l.from == home)
                .then_some((i, l.to))
                .or((l.to == home).then_some((i, l.from)))
        })
        .unwrap();
    // What each empire may read of its homeworld.
    let hw = system.planets.iter().find(|p| p.owner == Some(me)).unwrap();
    let mine = moo3_sim::fog::view(hw, me);
    assert_eq!(mine.surface.as_ref().unwrap().owner, Some(me));
    assert!(mine.full.is_some());
    let theirs = moo3_sim::fog::view(hw, them);
    assert_eq!(theirs.orbit, hw.orbit);
    assert!(theirs.surface.is_none() && theirs.full.is_none());
    if let Some(other) = system.planets.iter().find(|p| p.owner.is_none()) {
        let v = moo3_sim::fog::view(other, me);
        assert_eq!(v.surface.unwrap().regions.len(), other.body.regions.len());
        assert!(v.full.is_none());
    }
    // Scans only go up, and the vector grows to the empire's slot.
    let mut p = system.planets[0].clone();
    moo3_sim::fog::raise(
        &mut p,
        moo3_core::EmpireId(5),
        Scan::Full,
        moo3_core::StarId(0),
    );
    assert_eq!(p.scans.len(), 6);
    moo3_sim::fog::raise(
        &mut p,
        moo3_core::EmpireId(5),
        Scan::Surface,
        moo3_core::StarId(0),
    );
    assert_eq!(moo3_sim::fog::scan(&p, moo3_core::EmpireId(5)), Scan::Full);
    assert!(s.fog.knows_lane(me, lane));
    assert!(!s.fog.is_explored(me, next));
    let tf = s
        .fleets
        .task_forces
        .iter()
        .find(|t| t.owner == me)
        .unwrap()
        .id;
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::AddWaypoint {
        task_force: tf,
        star: Some(next),
    });
    s.advance(&[b]);
    for _ in 0..20 {
        if s.fleets.task_forces[tf.0 as usize].travel.is_none() {
            break;
        }
        s.advance_turn();
    }
    assert_eq!(s.fleets.task_forces[tf.0 as usize].star, next);
    assert!(s.fog.is_explored(me, next));
    assert!(!s.fog.is_explored(them, next));
    // Both ends of the lane are now explored.
    assert_ne!(s.fog.lanes[lane][1] & 2, 0);
    if let Some(system) = &s.galaxy.systems[next.0 as usize] {
        for p in &system.planets {
            assert!(moo3_sim::fog::scan(p, me) >= Scan::Surface);
        }
    }
}

/// Entourage leaders: with the fixture's chances an empire hires leaders
/// over a few turns, never the same one twice, and their modifiers join
/// the empire's.
#[test]
fn empires_hire_entourage_leaders() {
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let config = fleet_config();
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let rules = s.races.clone().unwrap();
    assert_eq!(rules.leaders.entourage.len(), 3);
    assert_eq!(rules.leaders.hire_per_mille, [500, 250, 125, 63]);
    let mut seen = 0;
    // Some join as the game is made, which its first SitRep tells.
    let mut first = std::mem::take(&mut s.reports);
    first.extend(s.advance_turn().reports);
    // Every empire gets a ruler and a plain leader in its first turn, and
    // keeps them.
    let rulers: Vec<_> = s.empires[1..]
        .iter()
        .map(|e| e.ruler.clone().unwrap())
        .collect();
    for (e, r) in s.empires[1..].iter().zip(&rulers) {
        assert!((5..=100).contains(&r.luck));
        assert!(usize::from(r.kind) < 9 && usize::from(r.style) < 7);
        assert_eq!(e.deputy.unwrap().luck, 50);
    }
    // Each who joins is told of once, by name, to the empire they join
    // (`0x673340`), and each whose luck runs out too (`0x68e800`).
    let named = |r: &[moo3_sim::reports::Report], e: moo3_core::EmpireId, kind: &str| {
        let of = r.iter().filter(|x| x.empire == e && x.kind == kind);
        of.map(|x| match &x.value1 {
            Some(moo3_sim::reports::Value::Leader(name)) => name.clone(),
            v => panic!("{kind}: {v:?}"),
        })
        .collect::<Vec<_>>()
    };
    let mut there: Vec<Vec<String>> = Vec::new();
    for e in &s.empires {
        there.push(named(&first, e.id, "EntourageLeader"));
    }
    // What leaders do goes by who was there as the turn began: one who dies
    // in it still counts (`0x678210` fills the list before `0x6736f0` ages
    // them), one who joins at its end does not yet.
    let effects = |e: &moo3_sim::Empire| {
        let there = e.entourage.iter().flatten();
        let rows = there.map(|l| &rules.leaders.entourage[usize::from(l.leader)]);
        rows.flat_map(|r| r.modifiers.clone()).collect::<Vec<_>>()
    };
    for _ in 0..40 {
        let began: Vec<_> = s.empires.iter().map(effects).collect();
        let report = s.advance_turn().reports;
        for ((e, had), began) in s.empires.iter().zip(&mut there).zip(&began) {
            let left = named(&report, e.id, "LeaderDied");
            had.retain(|n| !left.contains(n));
            had.extend(named(&report, e.id, "EntourageLeader"));
            let mut now: Vec<String> = e
                .entourage
                .iter()
                .flatten()
                .map(|x| x.name.trim().to_owned())
                .collect();
            now.sort();
            had.sort();
            assert_eq!(*had, now, "told of everyone who came and went");
            let ids: Vec<_> = e.entourage.iter().flatten().map(|x| x.leader).collect();
            let mut d = ids.clone();
            d.sort_unstable();
            d.dedup();
            assert_eq!(d.len(), ids.len(), "a leader twice");
            assert_eq!(e.leader_effects, *began);
            seen += ids.len();
        }
    }
    assert!(seen > 0, "nobody hired a leader in 40 turns");
    let now: Vec<_> = s.empires[1..]
        .iter()
        .map(|e| e.ruler.clone().unwrap())
        .collect();
    assert_eq!(now, rulers);
    // Each leader is hired at most once per empire.
    for bits in &s.hired.0 {
        assert_eq!(bits & !0b111, 0);
    }
    // One told to go is gone, for good, and what it did with it.
    let held = |s: &GameState| {
        s.empires.iter().find_map(|e| {
            let at = e.entourage.iter().position(Option::is_some)?;
            Some((e.id, at, e.entourage[at].clone()?.leader))
        })
    };
    while held(&s).is_none() {
        s.advance_turn();
    }
    let (id, at, leader) = held(&s).unwrap();
    // Only a person gives orders this way.
    s.empires[id.0 as usize].controller = moo3_sim::Controller::Human;
    let dismiss = |s: &GameState, place: u8| {
        let mut b = moo3_sim::CommandBuffer::new(moo3_sim::Issuer::Empire(id), s.turn);
        b.push(moo3_sim::Command::DismissLeader { place });
        b
    };
    let mut rest = s.empires[id.0 as usize].clone();
    rest.entourage[at] = None;
    let r = s.advance(&[dismiss(&s, at as u8)]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    let e = s.empire(id).unwrap();
    assert!(e.entourage.iter().flatten().all(|l| l.leader != leader));
    assert_eq!(e.leader_effects, effects(&rest));
    // There is no fifth place.
    assert_eq!(s.advance(&[dismiss(&s, 4)]).rejected.len(), 1);
    // One who dies helps to the end of the turn. Until network protocol 132
    // the planets already worked without it.
    while held(&s).is_none() {
        s.advance_turn();
    }
    let (id, at, _) = held(&s).unwrap();
    let id = id.0 as usize;
    s.empires[id].entourage[at].as_mut().unwrap().luck = 0;
    let with = effects(&s.empires[id]);
    let mut before = s.clone();
    s.advance_turn();
    let past = moo3_sim::PastRules {
        leaders_go_at_once: true,
        ..Default::default()
    };
    before.advance_by(&[], past);
    assert_eq!(s.empires[id].leader_effects, with);
    assert_eq!(
        before.empires[id].leader_effects,
        effects(&before.empires[id])
    );
    assert_ne!(before.empires[id].leader_effects, with);
}

/// People of its own that a task force finds on a planet make it the
/// empire's colony that same turn: every star's turn, exploring included,
/// comes before the ownership check.
#[test]
fn people_a_task_force_finds_are_a_colony_the_same_turn() {
    use moo3_core::{Fixed, StarId};
    use moo3_sim::modifiers::Tag;
    use moo3_sim::reports::{kind, Value};
    use moo3_sim::specials::{Class, Extra, Special};
    // Only a person starts with task forces.
    let setup = |i: u8| moo3_sim::EmpireSetup {
        name: format!("E{i}"),
        controller: moo3_sim::Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    };
    let setups = [setup(0), setup(1)];
    let mut s = moo3_sim::GameState::with_empires(5, &fleet_config(), &setups);
    let id = s.empires[1].id;
    let (home, orbit) = home_planet(&s, 1);
    let planets = |s: &moo3_sim::GameState, star: StarId| {
        let system = s.galaxy.systems[star.0 as usize].as_ref();
        system.map_or_else(Vec::new, |s| s.planets.clone())
    };
    let mut body = planets(&s, home)
        .into_iter()
        .find(|p| p.orbit == orbit)
        .unwrap()
        .body;
    for r in &mut body.regions {
        r.population = Fixed::ZERO;
        r.holder = None;
        r.buildings.clear();
    }
    // A planet as good as its own, at a star it has not seen.
    let stars = (0..s.galaxy.systems.len() as u32).map(StarId);
    let star = stars
        .filter(|&t| !s.fog.is_explored(id, t))
        .find(|&t| planets(&s, t).iter().any(|p| p.owner.is_none()))
        .unwrap();
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let mut there = system.planets.iter_mut();
    let p = there.find(|p| p.owner.is_none()).unwrap();
    p.body = body;
    p.specials = vec![Special {
        class: Class::SplinterColony,
        name: Tag::new("spSplnt"),
        description: Tag::new("spSplntD"),
        guard: 0,
        durable: 50,
        outreach: 0,
        effect: Vec::new(),
        discover: Vec::new(),
        flags: [0; 2],
        extra: Extra::Splinter {
            max_pop: Fixed::from_int(3),
            field_48: 0,
        },
    }];
    let found = p.orbit;
    let mut forces = s.fleets.task_forces.iter_mut();
    let tf = forces.find(|t| t.owner == id && t.active()).unwrap();
    tf.star = star;
    let ships = tf.rings.core.iter().chain(&tf.rings.escorts);
    for ship in ships.chain(&tf.rings.pickets) {
        s.fleets.ships[ship.0 as usize].star = star;
    }
    let owner = |s: &moo3_sim::GameState| {
        let all = planets(s, star);
        all.iter().find(|p| p.orbit == found).unwrap().owner
    };
    let new = Some(Value::Planet { star, orbit: found });
    let told = |r: &moo3_sim::TurnReport| {
        let mut all = r.reports.iter();
        all.any(|r| r.kind == kind::NEW_COLONY && r.value1 == new)
    };
    let mut before = s.clone();
    let report = s.advance_turn();
    assert_eq!(owner(&s), Some(id));
    assert!(told(&report));
    // Until network protocol 134 the colony came a turn later.
    let past = moo3_sim::PastRules {
        explores_after_settling: true,
        ..Default::default()
    };
    let report = before.advance_by(&[], past);
    assert_eq!(owner(&before), None);
    assert!(!told(&report));
    before.advance_by(&[], past);
    assert_eq!(owner(&before), Some(id));
}

/// A planet whose people have all but gone is lost at the turn's end, and
/// its owner is told.
#[test]
fn a_dying_planets_owner_is_told_it_is_lost() {
    use moo3_sim::reports::{kind, Value};
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    let id = s.empires[1].id;
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let mut planets = system.planets.iter_mut();
    let p = planets.find(|p| p.orbit == orbit).unwrap();
    for r in &mut p.body.regions {
        r.population = moo3_core::Fixed::ZERO;
    }
    let report = s.advance_turn();
    let lost = Some(Value::Planet { star, orbit });
    let mut told = report.reports.iter();
    let told = told.find(|r| r.kind == kind::LOST_PLANET_POP_DOWN && r.value1 == lost);
    assert_eq!(told.map(|r| r.empire), Some(id));
}

/// Shipped warships fight a battle to a result, the same each time.
#[test]
fn real_designs_fight() {
    use moo3_sim::battle::{resolve, BattleConfig, CombatShip};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let table = moo3_sim::combat::WeaponRow::from_table(
        &install
            .rules()
            .unwrap()
            .game_rules()
            .unwrap()
            .combat
            .weapons,
    );
    let designs = install.ship_designs().unwrap();
    let find = |name: &str| {
        designs
            .iter()
            .map(|(_, d)| d)
            .find(|d| d.name == name)
            .unwrap_or_else(|| panic!("no design {name}"))
    };
    let fleet = || {
        let mut v = Vec::new();
        for _ in 0..3 {
            v.push(CombatShip::from_design(0, find("Orion CR"), &table));
        }
        for _ in 0..3 {
            v.push(CombatShip::from_design(1, find("Eagle Attack"), &table));
        }
        v
    };
    assert!(fleet().iter().all(|s| !s.mounts.is_empty()));
    // Every shipped rack gives its missiles a warhead that can hurt.
    for (_, d) in designs.iter() {
        let ship = CombatShip::from_design(0, d, &table);
        for r in &ship.racks {
            assert!(r.ammo > 0 && r.rack.warhead.near_damage > moo3_core::Fixed::ZERO);
            assert!(r.rack.warhead.shots > 0, "{}", d.name);
        }
    }
    assert!(!CombatShip::from_design(0, find("Orion IF"), &table)
        .racks
        .is_empty());
    let cfg = BattleConfig {
        distance: moo3_core::Fixed::from_int(3000),
        time_limit: 60_000,
    };
    let a = resolve(fleet(), cfg, &mut moo3_core::GameRng::new(3));
    let b = resolve(fleet(), cfg, &mut moo3_core::GameRng::new(3));
    assert_eq!(a, b);
    eprintln!(
        "winner {:?} after {} volleys, clock {}",
        a.winner, a.volleys, a.ended_at
    );
    assert!(a.volleys > 0);
}

/// Two empires' warships at one star fight during the turn, and the
/// losers' ships are gone.
#[test]
fn ships_that_meet_fight() {
    use moo3_core::{Fixed, ShipId, StarId};
    use moo3_sim::combat::{Armor, Defenses, Weapon};
    use moo3_sim::fleet::{CombatProfile, Design, HullKind, Ship};
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let setups: Vec<EmpireSetup> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &moo3_sim::GalaxyConfig::default(), &setups);
    // Made-up warships: guns always hit for 10, one shot a second.
    let gun = Weapon {
        max_accuracy: Fixed::ONE,
        accuracy_start: Fixed::from_int(10_000),
        accuracy_end: Fixed::from_int(20_000),
        near_damage: Fixed::from_int(10),
        far_damage: Fixed::from_int(10),
        damage_start: Fixed::from_int(10_000),
        damage_end: Fixed::from_int(20_000),
        damage_delta: None,
        shots: 1,
        fire_delay: Fixed::ONE,
        shield_penetration: Fixed::ONE,
        armor_piercing: Fixed::ONE,
        visual: 0,
    };
    let design = |guns: usize, hull: i64| Design {
        data: None,
        name: "W".into(),
        // Ships in no task force fight only as system ships.
        kind: HullKind::System,
        mission: 0,
        warp_speed: Fixed::ZERO,
        colony_pods: 0,
        outpost_pods: 0,
        troop_capacity: 0,
        hull_size: 0,
        bombard: moo3_core::Fixed::ZERO,
        cost: Fixed::ZERO,
        deleted: false,
        obsolete: false,
        combat: CombatProfile {
            speed: Fixed::from_int(1500),
            mounts: vec![gun; guns],
            racks: Vec::new(),
            bays: Vec::new(),
            defenses: Defenses {
                shield: None,
                armor: Armor {
                    points: Fixed::ZERO,
                    max: Fixed::ZERO,
                    threshold: Fixed::ZERO,
                },
                hull: Fixed::from_int(hull),
                destroyed: false,
            },
            weapons: Vec::new(),
        }
        .into(),
    };
    let ids: Vec<_> = s.empires.iter().map(|e| e.id).collect();
    s.empires[1].designs.push(design(1, 30));
    s.empires[2].designs.push(design(4, 100));
    let star = StarId(s.galaxy.stars.len() as u32 - 1);
    for &owner in &[ids[1], ids[1], ids[2]] {
        let e = s.empire(owner).unwrap();
        let d = (e.designs.len() - 1) as u16;
        let id = ShipId(s.fleets.ships.len() as u32);
        s.fleets.ships.push(Ship {
            id,
            owner,
            design: d,
            star,
            task_force: None,
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        });
    }
    // The two have met, so the losses count against the winner.
    let party = |id| moo3_sim::diplomacy::Party {
        id,
        species: 0,
        government: 0,
        no_slaves: false,
        mods: Default::default(),
        gross_product: 0,
        research: 0,
        taxes: 0,
        series: 0,
        member: false,
        stars: Default::default(),
    };
    moo3_sim::diplomacy::establish(
        &mut s.diplomacy,
        &Default::default(),
        &party(ids[1]),
        &party(ids[2]),
        1,
    );
    // On a defensive front a side meeting ships away from its planets
    // holds; at total war the stronger intercepts.
    total_war(&mut s);
    let before = s.fleets.ships.iter().filter(|x| !x.gone).count();
    // Left out by a test's switch, no battle is fought and nothing is lost.
    let mut quiet = s.clone();
    quiet.skip.space_battles = true;
    assert!(quiet.advance_turn().battles.is_empty());
    let left = quiet.fleets.ships.iter().filter(|x| !x.gone).count();
    assert_eq!(left, before);
    let report = s.advance_turn();
    // The report says what the battle came to.
    let b = &report.battles[..];
    assert_eq!(b.len(), 1);
    assert_eq!((b[0].star, b[0].empires), (star, [ids[1], ids[2]]));
    assert_eq!(
        (b[0].ships, b[0].hull, b[0].lost),
        ([2, 1], [60, 100], [2, 0])
    );
    assert_eq!(b[0].winner, Some(ids[2]));
    let left: Vec<_> = s.fleets.ships[before - 3..]
        .iter()
        .map(|x| (x.owner, x.gone))
        .collect();
    // Four guns and 100 hull against two ships with one gun and 30 hull
    // each: empire 0 loses both.
    assert_eq!(left, vec![(ids[1], true), (ids[1], true), (ids[2], false)]);
    // 60 hull points lost: 0.6, rounded, at least 1.
    let r = s.diplomacy.relation(ids[1], ids[2]).unwrap();
    assert_eq!(r.side(ids[1]).unwrap().losses.troops, 1);
    assert_eq!(r.side(ids[2]).unwrap().losses.troops, 0);
}

/// On real rules a space battle asks each side's research to catch up:
/// two empires that know the same technologies get one request of the
/// lowest weight for each stat they have, and the next battle-free turn
/// clears them.
#[test]
fn real_battles_file_research_requests() {
    use moo3_core::{Fixed, ShipId, StarId};
    use moo3_sim::combat::{Armor, Defenses, Weapon};
    use moo3_sim::fleet::{CombatProfile, Design, HullKind, Ship};
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let setups: Vec<EmpireSetup> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let premade = install.ship_designs().unwrap();
    let config = moo3_sim::GalaxyConfig {
        star_count: 30,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(moo3_sim::RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(moo3_sim::FleetRules::new(&g, &premade))),
        ..moo3_sim::GalaxyConfig::default()
    };
    let mut s = GameState::with_empires(5, &config, &setups);
    // Made-up warships: guns always hit for 10, one shot a second.
    let gun = Weapon {
        max_accuracy: Fixed::ONE,
        accuracy_start: Fixed::from_int(10_000),
        accuracy_end: Fixed::from_int(20_000),
        near_damage: Fixed::from_int(10),
        far_damage: Fixed::from_int(10),
        damage_start: Fixed::from_int(10_000),
        damage_end: Fixed::from_int(20_000),
        damage_delta: None,
        shots: 1,
        fire_delay: Fixed::ONE,
        shield_penetration: Fixed::ONE,
        armor_piercing: Fixed::ONE,
        visual: 0,
    };
    let design = |guns: usize, hull: i64| Design {
        data: None,
        name: "W".into(),
        // Ships in no task force fight only as system ships.
        kind: HullKind::System,
        mission: 0,
        warp_speed: Fixed::ZERO,
        colony_pods: 0,
        outpost_pods: 0,
        troop_capacity: 0,
        hull_size: 0,
        bombard: moo3_core::Fixed::ZERO,
        cost: Fixed::ZERO,
        deleted: false,
        obsolete: false,
        combat: CombatProfile {
            speed: Fixed::from_int(1500),
            mounts: vec![gun; guns],
            racks: Vec::new(),
            bays: Vec::new(),
            defenses: Defenses {
                shield: None,
                armor: Armor {
                    points: Fixed::ZERO,
                    max: Fixed::ZERO,
                    threshold: Fixed::ZERO,
                },
                hull: Fixed::from_int(hull),
                destroyed: false,
            },
            weapons: Vec::new(),
        }
        .into(),
    };
    let ids: Vec<_> = s.empires.iter().map(|e| e.id).collect();
    s.empires[1].designs.push(design(1, 30));
    s.empires[2].designs.push(design(4, 100));
    let star = StarId(s.galaxy.stars.len() as u32 - 1);
    for &owner in &[ids[1], ids[1], ids[2]] {
        let e = s.empire(owner).unwrap();
        let d = (e.designs.len() - 1) as u16;
        let id = ShipId(s.fleets.ships.len() as u32);
        s.fleets.ships.push(Ship {
            id,
            owner,
            design: d,
            star,
            task_force: None,
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        });
    }
    // The two have met, so the losses count against the winner.
    let party = |id| moo3_sim::diplomacy::Party {
        id,
        species: 0,
        government: 0,
        no_slaves: false,
        mods: Default::default(),
        gross_product: 0,
        research: 0,
        taxes: 0,
        series: 0,
        member: false,
        stars: Default::default(),
    };
    moo3_sim::diplomacy::establish(
        &mut s.diplomacy,
        &Default::default(),
        &party(ids[1]),
        &party(ids[2]),
        1,
    );
    // On a defensive front a side meeting ships away from its planets
    // holds; at total war the stronger intercepts.
    total_war(&mut s);
    // The same race: the same starting technologies.
    let report = s.advance_turn();
    assert_eq!(report.battles.len(), 1);
    let rules = s.races.as_deref().unwrap();
    let design = s.fleet_rules.as_ref().unwrap().design.as_ref().unwrap();
    for &id in &ids[1..] {
        let e = s.empire(id).unwrap();
        let catalog = moo3_sim::designer::Catalog::of_empire(
            &design.tech,
            &design.combat,
            &rules.research,
            &e.tech,
        );
        let stats = moo3_sim::research_requests::combat_stats(&catalog);
        let want: Vec<_> = (0..4)
            .filter(|&k| stats[k] > Fixed::ZERO)
            .map(|k| moo3_sim::research_requests::ResearchRequest {
                tag: moo3_sim::modifiers::Tag::new(moo3_sim::research_requests::STAT_TAGS[k]),
                weight: 50,
            })
            .collect();
        eprintln!("{id:?}: stats {stats:?}");
        assert!(!want.is_empty());
        assert_eq!(e.research_requests, want);
    }
    // The losers' ships are gone, so no battle and no requests next turn.
    s.advance_turn();
    assert!(s.empires.iter().all(|e| e.research_requests.is_empty()));
}

/// Every unit type's technology is in the shipped tech tree, and the AI's
/// troop mix favours the best line unit.
#[test]
fn real_ground_unit_techs() {
    use moo3_sim::ground::{troop_mix, unit, UNIT_TECH};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    for id in UNIT_TECH.iter().flatten() {
        assert!(g.tech.applications.iter().any(|a| a.type_id == *id), "{id}");
    }
    let mix = troop_mix(&g.ground.troop_ratios, |u| {
        u == unit::INFANTRY || u == unit::ARMOR || u == unit::PSYOPS
    });
    assert_eq!(mix[unit::INFANTRY], moo3_core::Fixed::ZERO);
    assert!(mix[unit::ARMOR] > mix[unit::PSYOPS]);
    // Every unit takes hits and battleoids outlast infantry at any level.
    use moo3_sim::ground::{base_stat, UnitRows};
    let hits = |level, kind| {
        base_stat(
            &g.ground,
            &UnitRows {
                level,
                kind,
                ..Default::default()
            },
            None,
            7,
        )
    };
    for level in 0..6 {
        assert!(hits(level, unit::INFANTRY) > 0);
        assert!(hits(level, unit::BATTLEOID) > hits(level, unit::INFANTRY));
    }
}

/// Real tables: armor and battleoids against militia take ground far
/// more often than not, and a battle is the same for the same seed.
#[test]
fn real_ground_battle() {
    use moo3_sim::ground::{fight_invasion, unit, Force, Trooper, UnitRows, CONQUERED, REPULSED};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let rules = &g.ground;
    let race = rules.race_modifiers[0].first().copied();
    let of = |kind, level| Trooper {
        rows: UnitRows {
            kind,
            level,
            ..Default::default()
        },
        ..Default::default()
    };
    let invader = Force {
        empire: 1,
        units: [unit::ARMOR, unit::BATTLEOID, unit::ARMOR, unit::BATTLEOID]
            .iter()
            .map(|&k| of(k, 3))
            .collect(),
        race,
        planet_rating: 2,
        ..Default::default()
    };
    let defender = Force {
        empire: 2,
        units: vec![of(unit::MILITIA, 0); 2],
        race,
        planet_rating: 2,
        ..Default::default()
    };
    let terrain = [0, 1, 2, 0, 1, 2];
    let mut gained = 0;
    for seed in 0..40 {
        let mut owners = [2; 6];
        let mut rng = moo3_core::GameRng::new(seed);
        let o = fight_invasion(
            rules,
            [&invader, &defender],
            &mut owners,
            &terrain,
            2,
            &mut rng,
        );
        assert!(
            o.result == CONQUERED || o.result == REPULSED || o.result.abs() <= 2,
            "{}",
            o.result
        );
        gained += usize::from(o.result > 0);
    }
    assert!(gained > 20, "{gained}");
    let run = || {
        let mut owners = [2; 6];
        fight_invasion(
            rules,
            [&invader, &defender],
            &mut owners,
            &terrain,
            2,
            &mut moo3_core::GameRng::new(9),
        )
    };
    assert_eq!(run(), run());
}

/// Empires whose colonies are within two star lanes meet: the relation
/// starts at the real `SpeciesBaseRel` value and they still fight, as
/// they have no treaty. Empires far apart have no relation.
#[test]
fn real_empires_meet() {
    use moo3_sim::diplomacy::Stance;
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let d = &g.diplomacy;
    // Column Cybernetik, row Humanoid; an en dash is no minus (column
    // Despot, row Corporate to Unification); column Unique, row Despot.
    assert_eq!(d.species[3][0], -60);
    assert_eq!(d.government[1], [-8, 4, 2, 0, 0, 2, 5, 4, 3, 0, 3]);
    assert_eq!(d.government[0][1], -8);
    assert_eq!((d.pre_lapse, d.post_lapse), (4, 5));
    assert_eq!(d.gravitation[9], 6);
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &fleet_config(), &setups);
    std::sync::Arc::make_mut(s.races.as_mut().unwrap()).diplomacy = d.clone();
    let (me, them) = (s.empires[1].id, s.empires[2].id);
    s.advance_turn();
    assert!(s.diplomacy.relation(me, them).is_none(), "too far apart");
    // Give the second empire a planet next to the first's home.
    let home = s.empires[1].home.unwrap();
    let next = s
        .galaxy
        .lanes
        .iter()
        .filter_map(|l| {
            if l.from == home {
                Some(l.to)
            } else if l.to == home {
                Some(l.from)
            } else {
                None
            }
        })
        .find(|st| {
            s.galaxy.systems[st.0 as usize].as_ref().is_some_and(|sys| {
                sys.planets
                    .iter()
                    .any(|p| p.owner.is_none() && !p.body.regions.is_empty())
            })
        })
        .unwrap();
    let sys = s.galaxy.systems[next.0 as usize].as_mut().unwrap();
    let planet = sys
        .planets
        .iter_mut()
        .find(|p| p.owner.is_none() && !p.body.regions.is_empty())
        .unwrap();
    planet.owner = Some(them);
    // With people, or it is lost at the end of the turn.
    planet.body.regions[0].population = moo3_core::Fixed::from_int(5);
    s.advance_turn();
    let r = s.diplomacy.relation(me, them).unwrap();
    assert_eq!(r.contact, 1);
    assert_eq!(r.stance, Stance::Neutral);
    let species = s.races.as_ref().unwrap().race(0).unwrap().race.species as usize;
    assert_eq!(r.base, d.species[species][species] as i32);
    assert!(s.diplomacy.hostile(me, them));
    assert!(s.diplomacy.has_seen(me, them) && s.diplomacy.has_seen(them, me));
    for _ in 0..10 {
        s.advance_turn();
    }
    let r = s.diplomacy.relation(me, them).unwrap();
    assert!((-200..=200).contains(&r.relation));

    // The message tables.
    let war = &d.messages[moo3_sim::diplomacy::DECLARE_WAR as usize];
    assert_eq!(war.name, "Declare War");
    assert_eq!((war.lottery, war.cb_max_ask), (100_000, -136));
    assert_eq!(war.offer.len(), 2);
    assert_eq!(war.receive.len(), 6);
    assert_eq!(d.messages[16].accept.len(), 2, "Cease Fire");
    assert_eq!(d.oath_breaker[0].len(), 3);
    assert_eq!(d.war_checks[1].asking_check, 50);
    assert_eq!(d.third_party.len(), 9, "Impose Sanctions to Declare War");
    let (war, rest) = d.third_party.split_last().unwrap();
    assert!(!war.between.is_empty() && war.third.is_empty());
    assert!(rest.iter().all(|p| p.between.is_empty()));
    assert!(d.promise_relation.iter().any(|&v| v != 0));
    assert_eq!(d.senate_sanctions[0], [67, 50, 33, 60, 50]);
    assert_eq!(d.senate_sanctions[1], [15, 24, 35, 15, 15]);
    // Neither table has a column to the original's reader.
    assert_eq!(d.emphasis, [0; 7]);
    assert_eq!(d.war_loss, [2.0, 1.0, 4.0, 0.01, 4.0, 1.5, 1.0]);
    assert_eq!(d.war_loss_means_war, [0.0, 0.0, 0.0, 0.0, 1.0]);
    assert_eq!(d.missed_by, [0.0; 7]);

    // A trade agreement, proposed and accepted.
    let t = &d.trade[0];
    assert_eq!((t.min_max_value, t.base, t.starting), (20, 0.01, -0.1));
    assert_eq!(d.trade[1].same_species, 0.025);
    let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
    b.push(Command::SendMessage {
        to: them,
        kind: moo3_sim::diplomacy::ECONOMIC_TRADE,
        emphasis: 3,
        justified: false,
    });
    assert!(s.advance(&[b]).rejected.is_empty());
    let read = &s
        .diplomacy
        .relation(me, them)
        .unwrap()
        .side(them)
        .unwrap()
        .read;
    assert_eq!(read.len(), 1);
    let size = read[0].size;
    assert!(size > 0 && size % 20 == 0, "{size}");
    let mut b = CommandBuffer::new(Issuer::Empire(them), s.turn);
    b.push(Command::ReplyMessage {
        to: me,
        index: 0,
        status: moo3_sim::diplomacy::status::ACCEPTED,
        emphasis: 3,
    });
    assert!(s.advance(&[b]).rejected.is_empty());
    s.advance_turn();
    let r = s.diplomacy.relation(me, them).unwrap();
    assert_eq!(r.trade.len(), 1);
    assert_eq!(r.trade[0].size, size);
    let start = r.trade[0].value;
    let mut paid = Vec::new();
    for _ in 0..3 {
        s.advance_turn();
        paid.push(s.empires[1].trade_income);
    }
    let r = s.diplomacy.relation(me, them).unwrap();
    assert_eq!(r.stance, Stance::Treaty, "trade alone");
    assert!(
        s.diplomacy.hostile(me, them),
        "trade alone does not stop fighting"
    );
    assert!(r.trade[0].value != start);
    // It starts below 0, so it costs until it has grown.
    assert!(paid.iter().all(|&p| p <= 0), "{paid:?}");

    // Declaring war.
    let before = s.diplomacy.relation(me, them).unwrap().relation;
    let mut b = CommandBuffer::new(Issuer::Empire(them), s.turn);
    b.push(Command::SendMessage {
        to: me,
        kind: moo3_sim::diplomacy::DECLARE_WAR,
        emphasis: 3,
        justified: false,
    })
    .push(Command::SendMessage {
        to: me,
        kind: 33,
        emphasis: 3,
        justified: false,
    });
    let report = s.advance(&[b]);
    assert_eq!(report.rejected.len(), 1, "{:?}", report.rejected);
    let r = s.diplomacy.relation(me, them).unwrap();
    assert_eq!(r.stance, Stance::War);
    assert_eq!(
        r.side(them).unwrap().flags,
        moo3_sim::diplomacy::DECLARED_WAR
    );
    assert!(r.relation < before, "{} {}", r.relation, before);
    assert!(s.diplomacy.hostile(me, them));

    // The other empire, now a computer player, answers peace offers.
    s.empires[2].controller = Controller::Ai;
    let mut answers = Vec::new();
    for _ in 0..12 {
        let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
        b.push(Command::SendMessage {
            to: them,
            kind: moo3_sim::diplomacy::CEASE_FIRE,
            emphasis: 0,
            justified: false,
        });
        let report = s.advance(&[b]);
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        answers.extend(report.applied.iter().filter_map(|(i, c)| match c {
            Command::ReplyMessage { status, .. } if *i == Issuer::Empire(them) => Some(*status),
            _ => None,
        }));
    }
    // The declarer pays the oath breaker's toll every turn, so the
    // relation sinks and every offer is refused, some after a stall.
    assert!(answers.len() >= 11, "{answers:?}");
    assert!(answers.iter().all(|&a| a == 0 || a == 2), "{answers:?}");
    assert!(s.diplomacy.relation(me, them).unwrap().relation < 0);
}

/// The real `OrionSenate.txt`, and two members of the senate at game
/// start: in contact at once, earning the senate's trade.
#[test]
fn real_senate() {
    use moo3_sim::senate::{kind, seat, BillId};
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let r = &g.senate;
    assert_eq!(r.proposals.len(), 13);
    for (k, id) in kind::IDS[..13].iter().enumerate() {
        assert_eq!(&r.proposals[k].id, id, "row {k}");
    }
    assert_eq!(r.proposals[0].propose.len(), 2);
    assert_eq!(r.laws.len(), 25);
    assert_eq!(r.laws[0].id, "SenLaw01");
    assert_eq!(
        (r.laws[1].duration, r.laws[1].dice, r.laws[1].die_size),
        (-1, 25, 50)
    );
    assert_eq!(r.laws[6].modifiers.len(), 3);
    assert_eq!(r.lottery, [1, 1, 0, 0, 1, 1, 1]);
    assert_eq!((r.new_orions.base, r.new_orions.per_star), (100, 25));
    assert_eq!((r.members.per_planet, r.members.per_pop), (5, 1));

    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Human,
            start: moo3_sim::StartPreference::Inner,
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &fleet_config(), &setups);
    {
        let races = std::sync::Arc::make_mut(s.races.as_mut().unwrap());
        races.diplomacy = g.diplomacy.clone();
        races.senate = g.senate.clone();
    }
    let (a, b) = (s.empires[1].id, s.empires[2].id);
    assert_eq!(s.senate.seat(a), seat::MEMBER);
    assert!(s.diplomacy.relation(a, b).is_some(), "members meet at once");
    let before = s.empires[1].treasury;
    s.advance_turn();
    assert!(s.senate.votes[0] > 0);
    // Two seats: 2 squared AU each, less what the turn spent otherwise.
    assert!(s.empires[1].treasury >= before);
    // A condemnation, seconded and carried.
    let order = |turn, who, c| CommandBuffer {
        issuer: Issuer::Empire(who),
        turn,
        commands: vec![c],
    };
    let t = s.turn;
    s.advance(&[order(
        t,
        a,
        Command::SenatePropose {
            kind: kind::CONDEMNATION,
            target: b,
        },
    )]);
    let id = BillId::Proposal(kind::CONDEMNATION);
    assert_eq!(s.senate.bills.iter().filter(|x| x.id == id).count(), 1);
    let t = s.turn;
    let second = Command::SenateSecond {
        law: false,
        id: u16::from(kind::CONDEMNATION),
        target: Some(b),
    };
    s.advance(&[order(t, a, second)]);
    for _ in 0..3 {
        let t = s.turn;
        let vote = Command::SenateVote {
            law: false,
            id: u16::from(kind::CONDEMNATION),
            target: Some(b),
            vote: moo3_sim::senate::vote::FOR,
        };
        let r = s.advance(&[order(t, a, vote)]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    }
    assert!(s.senate.bills.iter().all(|x| x.id != id), "carried");
}

#[test]
fn real_spies() {
    use moo3_data::rules::spies::row;
    use moo3_sim::spies::{order, status};
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let r = &g.spies;
    assert_eq!((r.time, r.cost, r.max_training), (3, 100, 4));
    assert_eq!((r.loyalty, r.reserve_per_oppression), (95, 5));
    assert_eq!(r.training(6), (6, 150));
    assert_eq!(r.upkeep[0], moo3_core::Fixed::from_ratio(1, 25).unwrap());
    assert_eq!(r.skill_balls[1], 12);
    assert_eq!(r.circle_balls[3][1], 3, "Data Analyst, Military");
    assert_eq!(r.die(row::INSERTION), 120);
    assert_eq!(
        r.dice[row::INSERTION].outcomes,
        vec![9, 25, 50, 60, 75, 115, 999]
    );
    assert_eq!(r.dice[row::SECRET_POLICE].outcomes[0], -1);
    assert_eq!((r.saving_die, r.saving), (100, [5, 3, 2]));
    assert_eq!(r.skill_mod(4, row::INSERTION), 15, "Deep Cover");
    assert_eq!((r.misc(0, 0), r.misc(1, 0)), (2, -10));
    assert_eq!(r.misc(9, row::EVASION), 5, "0.5 reads as 5");
    assert_eq!(r.misc(8, row::ESCAPE), -15, "-1.5 reads as -15");
    assert_eq!(r.misc(10, row::ESCAPE), 2);
    assert_eq!(r.panic[1], moo3_core::Fixed::from_ratio(3, 2).unwrap());
    assert!(r.names > 100);

    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Human,
            start: moo3_sim::StartPreference::Inner,
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &fleet_config(), &setups);
    {
        let races = std::sync::Arc::make_mut(s.races.as_mut().unwrap());
        races.spies = g.spies.clone();
    }
    // Enough money that the intelligence budget cannot bankrupt it.
    s.empires[1].treasury = 100_000;
    let (a, b) = (s.empires[1].id, s.empires[2].id);
    let order_of = |turn, who, c| CommandBuffer {
        issuer: Issuer::Empire(who),
        turn,
        commands: vec![c],
    };
    let t = s.turn;
    s.advance(&[order_of(t, a, Command::IntelligenceBudget { amount: 300 })]);
    assert!(!s.spies.offices[1].queue.is_empty(), "recruits in training");
    for _ in 0..8 {
        s.advance_turn();
    }
    let slot = s.spies.offices[1]
        .spies
        .iter()
        .position(Option::is_some)
        .expect("a spy has trained") as u16;
    let t = s.turn;
    s.advance(&[order_of(
        t,
        a,
        Command::InsertSpy {
            spy: slot,
            target: b,
        },
    )]);
    if let Some(spy) = &s.spies.offices[1].spies[usize::from(slot)] {
        assert_eq!(spy.order, order::NONE);
        assert!(spy.status != status::BENCH || spy.target == Some(b));
    }
}

#[test]
fn real_events() {
    use moo3_sim::events::Effect;
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let ev = &g.events;
    assert_eq!(ev.frequency, vec![20, 10, 6]);
    assert_eq!(ev.turns_per_event(1), 10);
    assert_eq!(ev.pgraph_mult, 5);
    assert_eq!(ev.rows.len(), 48);
    assert_eq!(ev.rows[0].name, "DriftingDebris");
    let quake = ev.rows.iter().find(|r| r.name == "Earthquake").unwrap();
    assert_eq!(
        (quake.class.as_str(), quake.modifiers.as_str()),
        ("EvCollat", "10,1")
    );
    assert_eq!(g.power.mods[3], moo3_core::Fixed::from_int(100));
    assert_eq!(
        g.power.units[5],
        moo3_core::Fixed::from_ratio(7, 2).unwrap(),
        "Battleoid"
    );

    let setups: Vec<_> = (0..4)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut config = fleet_config();
    config.event_frequency = 2;
    let mut s = GameState::with_empires(9, &config, &setups);
    assert_eq!(s.events.setting, 2);
    {
        let races = std::sync::Arc::make_mut(s.races.as_mut().unwrap());
        races.events = g.events.clone();
        races.power = g.power.clone();
    }
    s.advance_turn();
    let mut ranks = s.events.ranks[..4].to_vec();
    ranks.sort_unstable();
    assert_eq!(ranks[0], 1, "someone leads");
    assert!(s.events.power[0] > moo3_core::Fixed::ZERO);
    let mut seen = 0;
    for _ in 0..30 {
        s.advance_turn();
        seen += s.events.active.iter().filter(|e| e.first).count();
        for e in &s.events.active {
            assert!(e.row > 0, "the first row never comes");
            if let Effect::Empire(m) = &e.effect {
                let fx = &s.empires[e.empire.0 as usize].event_effects;
                assert!(m.iter().all(|x| fx.contains(x)) || !e.first);
            }
        }
    }
    assert!(seen > 3, "{seen} events in 30 turns");
}

#[test]
fn expeditions() {
    use moo3_sim::antarans::{phase, Expedition};
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Human,
            start: moo3_sim::StartPreference::Inner,
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(4, &fleet_config(), &setups);
    {
        // Every draw a success. A score of 1 would give coming home no
        // balls (half of 1), so the multiplier is 4.
        let races = std::sync::Arc::make_mut(s.races.as_mut().unwrap());
        races.antarans = moo3_data::rules::AntaranRules {
            phases: [[0, 0, 4]; 3],
        };
    }
    let me = s.empires[1].id;
    let tf = s
        .fleets
        .task_forces
        .iter()
        .find(|t| t.owner == me && !t.rings.is_empty())
        .unwrap()
        .id;
    let ships: Vec<_> = {
        let t = &s.fleets.task_forces[tf.0 as usize];
        t.rings
            .core
            .iter()
            .chain(&t.rings.escorts)
            .chain(&t.rings.pickets)
            .copied()
            .collect()
    };
    let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
    b.push(Command::SendExpedition { task_force: tf })
        .push(Command::SendExpedition { task_force: tf });
    let report = s.advance(&[b]);
    assert_eq!(
        by(&report, Issuer::Empire(me)),
        1,
        "it is away already: {:?}",
        report.rejected
    );
    assert!(s.fleets.task_forces[tf.0 as usize].expedition);
    let Expedition { phase: p, .. } = s.antarans.expeditions[0];
    assert!(p <= phase::DESTINATION);
    // Away task forces take no orders.
    let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
    b.push(Command::AddWaypoint {
        task_force: tf,
        star: Some(s.fleets.task_forces[tf.0 as usize].star),
    });
    assert_eq!(by(&s.advance(&[b]), Issuer::Empire(me)), 0);
    for _ in 0..200 {
        if s.antarans.expeditions.is_empty() {
            break;
        }
        s.advance_turn();
    }
    assert!(
        s.antarans.expeditions.is_empty(),
        "it came home: {:?}",
        s.antarans
    );
    let t = &s.fleets.task_forces[tf.0 as usize];
    assert!(t.disbanded && !t.expedition);
    assert!(ships
        .iter()
        .all(|id| s.fleets.ships[id.0 as usize].task_force.is_none()));
    let held: Vec<_> = (0..5).filter(|&k| s.antarans.claimed[k]).collect();
    assert_eq!(held.len(), 1, "one artifact");
    assert_eq!(s.antarans.holders[held[0]], vec![me]);
}

#[test]
fn real_antarans() {
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    assert_eq!(
        g.antarans.phases,
        [[800, 100, 1], [400, 100, 1], [250, 35, 1]]
    );
    let r = moo3_sim::research::ResearchRules::new(&g.tech, &g.research, &g.modifier_scale);
    for k in 0..5 {
        let id = moo3_sim::antarans::tech_id(k);
        let app = r.applications.iter().find(|a| a.id == id).unwrap();
        assert!(app.antaran_x, "{id}");
    }
}

#[test]
fn an_empire_without_planets_dies_and_the_last_one_wins() {
    use moo3_sim::victory::{kind, reason};
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(6, &fleet_config(), &setups);
    s.advance_turn();
    assert!(s.empires.iter().all(|e| e.alive), "both have planets");
    assert!(!s.victory.over());
    // The New Orions count until they go too.
    s.empires[0].alive = false;
    let loser = s.empires[2].id;
    s.antarans.claimed[2] = true;
    s.antarans.holders[2] = vec![loser];
    for p in s
        .galaxy
        .systems
        .iter_mut()
        .flatten()
        .flat_map(|sys| sys.planets.iter_mut())
        .filter(|p| p.owner == Some(loser))
    {
        p.owner = None;
    }
    let turn = s.turn;
    s.advance_turn();
    assert!(!s.empires[2].alive);
    assert_eq!(s.victory.deaths.len(), 2);
    assert_eq!(s.victory.deaths[0].reason, reason::RESIGNED);
    assert_eq!(s.victory.deaths[1].reason, reason::CONQUERED);
    assert!(!s.antarans.claimed[2] && s.antarans.holders[2].is_empty());
    let won = s.victory.outcome.unwrap();
    assert_eq!(
        (won.winner, won.kind, won.turn),
        (Some(s.empires[1].id), kind::CONQUEST, turn)
    );
    // Later turns record nothing new.
    s.advance_turn();
    assert_eq!(s.victory.deaths.len(), 2);
}

/// The New Orions are empire 0 in a real game: at Orion on an Elder
/// homeworld, in seat 2 with the presidency, knowing the Antaran
/// technologies, with their fields well along; the players follow from 1.
/// At Easy the New Orions keep 200 ready warships (`MaxOrionReserves`) and
/// scrap the rest, sparing the designs they began with; at Hard they keep all.
#[test]
fn real_new_orions_scrap_spare_warships() {
    use moo3_sim::fleet::HullKind;
    use moo3_sim::{Command, Controller, EmpireSetup, GalaxyConfig, GameState, PastRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let setups: Vec<_> = (0..3)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let game = |difficulty| {
        let config = GalaxyConfig {
            star_count: 60,
            systems: Some(std::sync::Arc::new(g.stars.clone())),
            races: Some(moo3_sim::RaceRules::new(&g, difficulty)),
            fleet: Some(std::sync::Arc::new(moo3_sim::FleetRules::new(&g, &designs))),
            ..GalaxyConfig::default()
        };
        let mut s = GameState::with_empires(8, &config, &setups);
        let me = moo3_sim::empire::NEW_ORIONS;
        // 150 ships of a design of their own on top of what they start with.
        let own = &s.empires[0].designs;
        let star = own.iter().position(|d| d.kind == HullKind::Star).unwrap();
        let mut design = own[star].clone();
        design.name = "Later".into();
        let made = own.len() as u16;
        s.empires[0].designs.push(design);
        let like = s.fleets.ships.iter().find(|x| x.owner == me);
        let like = like.unwrap().clone();
        for _ in 0..150 {
            let mut ship = like.clone();
            ship.id = moo3_core::ShipId(s.fleets.ships.len() as u32);
            ship.design = made;
            ship.orbit = None;
            s.fleets.ships.push(ship);
        }
        (s, me, made)
    };
    let scrapped = |s: &GameState, me| -> Vec<moo3_core::ShipId> {
        let orders = moo3_sim::ai::orders(s, me);
        let ships = orders.into_iter().filter_map(|c| match c {
            Command::ScrapShips { ships, on: true } => Some(ships),
            _ => None,
        });
        ships.flatten().collect()
    };
    let (s, me, made) = game(0);
    let ready = s.fleets.ships.iter().filter(|x| {
        let d = &s.empires[0].designs[usize::from(x.design)];
        x.owner == me && x.task_force.is_none() && d.kind == HullKind::Star
    });
    let over = ready.count() - 200;
    assert!(over > 0);
    let ships = scrapped(&s, me);
    assert_eq!(ships.len(), over);
    for id in &ships {
        assert_eq!(s.fleets.ships[id.0 as usize].design, made);
    }
    let left = |past| {
        let mut s = s.clone();
        s.advance_by(&[], past);
        let ships = s.fleets.ships.iter();
        ships
            .filter(|x| x.owner == me && x.design == made && !x.gone)
            .count()
    };
    assert!(left(PastRules::default()) < 150);
    let old = PastRules::ALL.into_iter().find(|p| p.orions_keep_all);
    assert_eq!(left(old.unwrap()), 150, "as until protocol 74");
    let (s, me, _) = game(2);
    assert!(scrapped(&s, me).is_empty());
}

#[test]
fn real_new_orions() {
    use moo3_sim::senate::seat;
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 60,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..3)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(8, &config, &setups);
    assert_eq!(s.empires.len(), 4);
    let orions = &s.empires[0];
    assert_eq!(orions.id, moo3_sim::empire::NEW_ORIONS);
    assert_eq!(orions.name, "New Orions");
    assert_eq!(orions.home, s.galaxy.orion);
    assert_eq!(s.empires[1].name, "E0");
    let home = s.galaxy.systems[orions.home.unwrap().0 as usize]
        .as_ref()
        .unwrap();
    assert_eq!(
        home.planets
            .iter()
            .filter(|p| p.owner == Some(orions.id))
            .count(),
        1,
        "an Elder homeworld at Orion"
    );
    assert_eq!(s.senate.seat(orions.id), seat::ORION);
    assert_eq!(s.senate.president, Some(orions.id));
    let rules = s.races.clone().unwrap();
    let r = &rules.research;
    for k in 0..moo3_sim::antarans::ARTIFACTS {
        let id = moo3_sim::antarans::tech_id(k);
        let i = r.applications.iter().position(|a| a.id == id).unwrap();
        let p = orions.tech.apps[i].project.unwrap();
        assert_eq!(p.state, moo3_sim::projects::state::COMPLETE, "{id}");
        let theirs = s.empires[1].tech.apps[i].project;
        assert!(theirs.map_or(true, |p| p.state != moo3_sim::projects::state::COMPLETE));
    }
    // Their fields start at levels from 5 to 15, with those levels' costs;
    // a player's start at 1.
    for (f, rule) in orions.tech.fields.iter().zip(&r.fields) {
        assert!((5..=15).contains(&f.level), "{f:?}");
        assert_eq!(f.points, moo3_sim::research::level_cost(rule, f.level));
        assert_eq!(f.cost, moo3_sim::research::level_cost(rule, f.level + 1));
    }
    assert!(s.empires[1].tech.fields.iter().all(|f| f.level == 1));
    // The New Orions' seat votes from the first turn; the presidency is
    // no win for them.
    s.advance_turn();
    assert!(s.senate.votes[0] > 0);
    assert!(s.empires[0].alive);
    assert!(!s.victory.over());
}

/// Computer empires in the senate second the laws it puts forward, vote
/// on them and pass some, and back a president when one is elected.
#[test]
fn real_computer_empires_in_the_senate() {
    use moo3_sim::{Command, Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 60,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..4)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(0, &config, &setups);
    let (mut seconds, mut votes, mut ballots, mut laws) = (0, 0, 0, 0);
    let mut proposals = std::collections::BTreeMap::new();
    for _ in 0..120 {
        let r = s.advance(&[]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        for (_, c) in &r.applied {
            match c {
                Command::SenatePropose { kind, .. } => *proposals.entry(*kind).or_insert(0) += 1,
                Command::SenateSecond { .. } => seconds += 1,
                Command::SenateVote { .. } => votes += 1,
                Command::SenateBallot { .. } => ballots += 1,
                _ => {}
            }
        }
        laws = laws.max(s.senate.laws.len());
    }
    assert!(seconds > 0, "no bill was seconded");
    assert!(votes > 0, "nobody voted");
    assert!(laws > 0, "no law passed");
    assert!(ballots > 0, "no ballot in the election");
    eprintln!("proposals by kind: {proposals:?}");
    assert!(!proposals.is_empty(), "nobody proposed anything");
}

/// On real data computer empires that have met send each other
/// messages: pronouncements and proposals, each answered or read, and
/// never one the port refuses.
#[test]
fn real_computer_empires_send_messages() {
    use moo3_sim::{Command, Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 60,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..4)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(11, &config, &setups);
    let mut kinds = std::collections::BTreeMap::new();
    let (mut notes, mut policies) = (0, std::collections::BTreeMap::new());
    for _ in 0..45 {
        let r = s.advance(&[]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        for (_, c) in &r.applied {
            match c {
                Command::SendMessage { kind, emphasis, .. } => {
                    assert!(*emphasis <= 6);
                    *kinds.entry(*kind).or_insert(0) += 1;
                }
                Command::NoteStance { .. } => notes += 1,
                Command::SetBorderPolicy { policy, .. } => {
                    *policies.entry(*policy).or_insert(0) += 1
                }
                _ => {}
            }
        }
    }
    eprintln!("messages by kind: {kinds:?}");
    eprintln!("stances noted {notes}, border policies set: {policies:?}");
    assert!(notes > 0 && !policies.is_empty());
    assert!(kinds.keys().any(|&k| k < 16), "no pronouncement: {kinds:?}");
    assert!(kinds.keys().any(|&k| k >= 16), "no proposal: {kinds:?}");
}

/// How many of the turn's applied orders came from `who` (the AI's own
/// orders are applied too).
fn by(report: &moo3_sim::state::TurnReport, who: moo3_sim::command::Issuer) -> usize {
    report.applied.iter().filter(|(i, _)| *i == who).count()
}

/// On real data the AI's research ministry moves its sliders each turn
/// and keeps every school's fields, and the schools, at 100; its points
/// are split with them.
#[test]
fn real_ai_research_sliders() {
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 60,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let rules = s.races.clone().unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..10 {
        let report = s.advance_turn();
        assert!(report
            .applied
            .iter()
            .any(|(_, c)| matches!(c, moo3_sim::command::Command::SplitResearch { .. })));
        for e in &s.empires[1..] {
            let t = &e.tech;
            let schools: u32 = t.schools.iter().map(|k| u32::from(k.slider)).sum();
            assert!(schools <= 100, "{schools}");
            for k in 0..t.schools.len() {
                let fields: Vec<u8> = rules
                    .research
                    .fields
                    .iter()
                    .zip(&t.fields)
                    .filter(|(r, _)| r.school == Some(k))
                    .map(|(_, f)| f.slider)
                    .collect();
                let sum: u32 = fields.iter().map(|&v| u32::from(v)).sum();
                assert!(sum == 100 || sum == 0, "school {k}: {fields:?}");
            }
            seen.insert(t.schools.iter().map(|k| k.slider).collect::<Vec<_>>());
        }
    }
    assert!(seen.len() > 2, "the sliders never moved: {seen:?}");
}

/// Puts all ships of an empire at its home, so that they threaten nobody:
/// outpost ships of two empires may be after planets of one star.
fn send_home(s: &mut moo3_sim::GameState, empire: moo3_core::EmpireId) {
    let home = s.empire(empire).unwrap().home.unwrap();
    for tf in s.fleets.task_forces.iter_mut() {
        if tf.owner == empire {
            tf.star = home;
            tf.travel = None;
            tf.route.clear();
        }
    }
    for ship in s.fleets.ships.iter_mut().filter(|x| x.owner == empire) {
        ship.star = home;
    }
}

/// A computer empire sends its warships to a system an enemy task force
/// sits at, and forms new task forces for it (`0x62d5d0`).
#[test]
fn real_computer_empires_defend_their_systems() {
    use moo3_sim::{
        Command, Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    // Let it build some warships first.
    for _ in 0..20 {
        let r = s.advance(&[]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    }
    let me = s.empires[1].id;
    let them = s.empires[2].id;
    let home = s.empires[1].home.unwrap();
    send_home(&mut s, them);
    let mut rng = moo3_core::GameRng::new(3);
    let defends = |c: &Command| {
        matches!(
            c,
            Command::SetDuty { kind: 3, .. } | Command::FormTaskForceFor { kind: 3, .. }
        )
    };
    assert!(
        !moo3_sim::military_ai::deploy(&s, me, &[], &mut rng)
            .iter()
            .any(defends),
        "nothing threatens it yet"
    );
    // Every task force of the other empire moves to its home.
    for tf in s.fleets.task_forces.iter_mut().filter(|t| t.owner == them) {
        tf.star = home;
        tf.travel = None;
        tf.route.clear();
    }
    let ids: Vec<_> = s
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.owner == them)
        .flat_map(|t| {
            t.rings
                .core
                .iter()
                .chain(&t.rings.escorts)
                .chain(&t.rings.pickets)
        })
        .copied()
        .collect();
    for id in &ids {
        s.fleets.ships[id.0 as usize].star = home;
    }
    // Enough of them to outweigh what the system defends itself with
    // (its bases and system ships): one task force's core grows.
    let lead = s.fleets.ships[ids[0].0 as usize].clone();
    let flagship = lead.task_force.unwrap();
    for _ in 0..30 {
        let id = moo3_core::ShipId(s.fleets.ships.len() as u32);
        s.fleets
            .ships
            .push(moo3_sim::fleet::Ship { id, ..lead.clone() });
        s.fleets
            .task_forces
            .iter_mut()
            .find(|t| t.id == flagship)
            .unwrap()
            .rings
            .core
            .push(id);
    }
    // And it has six free warships at home.
    let design = s.empires[1]
        .designs
        .iter()
        .position(|d| !d.deleted && d.kind == moo3_sim::fleet::HullKind::Star && d.mission < 2)
        .expect("a starship warship design") as u16;
    for _ in 0..6 {
        let id = moo3_core::ShipId(s.fleets.ships.len() as u32);
        s.fleets.ships.push(moo3_sim::fleet::Ship {
            id,
            owner: me,
            design,
            star: home,
            task_force: None,
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        });
    }
    // Some of them already form a task force there, with no duty.
    let fleet = s.fleet_rules.clone().unwrap();
    let designs = s.empires[1].designs.clone();
    let free = moo3_sim::fleet::form_task_force(
        &fleet.task_forces,
        moo3_sim::fleet::ShipOrder::FastestFirst,
        &mut s.fleets,
        me,
        &designs,
        home,
        designs[usize::from(design)].mission as u8,
        1,
        0,
        None,
    )
    .expect("a squadron forms");
    // On its way there, it counts only once the home system sees it, 140
    // along the lane (`0x4a38f0`, `0x6af060`).
    let from = s
        .galaxy
        .lanes
        .iter()
        .find_map(|l| match (l.from == home, l.to == home) {
            (true, _) => Some(l.to),
            (_, true) => Some(l.from),
            _ => None,
        })
        .expect("a lane to its home");
    // It was moved by hand since the last scan, so by what one reaches now.
    s.fleets.seen.clear();
    let coming = |left: i64| {
        let mut s = s.clone();
        for tf in s.fleets.task_forces.iter_mut().filter(|t| t.owner == them) {
            tf.star = from;
            tf.travel = Some(moo3_sim::travel::Leg {
                to: home,
                progress: moo3_core::Fixed::from_int(1000 - left),
                total: moo3_core::Fixed::from_int(1000),
            });
        }
        moo3_sim::military_ai::deploy(&s, me, &[], &mut moo3_core::GameRng::new(3))
            .iter()
            .any(defends)
    };
    assert!(coming(100), "in sight of its home");
    assert!(!coming(500), "too far to see");
    let orders = moo3_sim::military_ai::deploy(&s, me, &[], &mut rng);
    // Free task forces are sent before any is formed.
    assert!(
        matches!(orders.first(), Some(Command::SetDuty { task_force, kind: 3, target, against: None }) if *task_force == free && *target == home),
        "{orders:?}"
    );
    // One under way is called back too, if it can be there soon enough: it
    // counts from the star it is heading for (`0x62ef00`).
    let called_back = |left: i64| {
        let mut s = s.clone();
        let mut own = s.fleets.task_forces.iter_mut();
        own.find(|t| t.id == free).unwrap().travel = Some(moo3_sim::travel::Leg {
            to: home,
            progress: moo3_core::Fixed::ZERO,
            total: moo3_core::Fixed::from_int(left),
        });
        moo3_sim::military_ai::deploy(&s, me, &[], &mut moo3_core::GameRng::new(3))
            .iter()
            .any(|c| {
                matches!(c, Command::SetDuty { task_force, kind: 3, .. } if *task_force == free)
            })
    };
    assert!(called_back(5), "nearly there");
    assert!(!called_back(100_000), "too far off");
    let sent = orders
        .iter()
        .filter(|c| matches!(c, Command::SetDuty { kind: 3, target, .. } if *target == home))
        .count();
    let formed = orders
        .iter()
        .filter(
            |c| matches!(c, Command::FormTaskForceFor { kind: 3, target, .. } if *target == home),
        )
        .count();
    assert!(sent + formed > 0, "nothing defends its home");
    let r = s.advance(&[]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    // Those that took the duty may be lost in the turn's battle there, and
    // lost task forces leave the list, so the orders carried out tell.
    let defended = r.applied.iter().any(|(by, c)| {
        *by == moo3_sim::Issuer::Empire(me)
            && matches!(c, Command::SetDuty { kind: 3, target, .. }
                | Command::FormTaskForceFor { kind: 3, target, .. } if *target == home)
    });
    assert!(defended, "no task force took the duty");
}

/// Whether an empire that would garrison planets sends nobody once its
/// lists are full of a planet that is not its own: the first one drawn
/// ends each list's draw (bug 101).
fn a_lost_planet_stops_the_garrisons(s: &moo3_sim::GameState) -> bool {
    use moo3_sim::military_ai::{garrison, Post};
    use moo3_sim::{Command, GameState};
    let sent = |s: &GameState, me| {
        let orders = garrison(s, me, &[], &mut moo3_core::GameRng::new(3));
        let troops = |c: &&Command| matches!(c, Command::GarrisonTroops { .. });
        orders.iter().filter(troops).count()
    };
    let ids: Vec<_> = s.empires.iter().map(|e| e.id).collect();
    ids.into_iter().any(|me| {
        if sent(s, me) == 0 {
            return false;
        }
        let mut lost = s.clone();
        let elsewhere = lost.galaxy.systems.iter().enumerate().find_map(|(i, x)| {
            let mut planets = x.as_ref()?.planets.iter();
            let planet = planets.find(|p| p.owner != Some(me))?;
            Some((moo3_core::StarId(i as u32), planet.orbit))
        });
        let Some((star, orbit)) = elsewhere else {
            return false;
        };
        let post = Post {
            star,
            orbit,
            level: 0,
            want: moo3_core::Fixed::from_int(1_000),
            troops: 0,
            shield: 0,
        };
        let e = lost.empires.iter_mut().find(|e| e.id == me).unwrap();
        for list in &mut e.posts {
            list.extend(vec![post.clone(); 5_000]);
        }
        sent(&lost, me) == 0
    })
}

/// Computer empires send their warships against each other's systems
/// (`0x630b10`, `0x630560`), and troop transports after them
/// (`0x6319c0`).
#[test]
fn real_computer_empires_attack() {
    use moo3_sim::{
        Command, Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..4)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(17, &config, &setups);
    let (mut formed, mut sent, mut transports) = (0, 0, 0);
    let (mut landed, mut bombarded) = (0, 0);
    let (mut garrisons, mut breakups) = (0, 0);
    let (mut raised, mut blocked) = (0, 0);
    let mut footings = Vec::new();
    for turn in 0..80 {
        // They are all at war from turn 20 (pass 69 sends no
        // declarations of war yet).
        if turn >= 20 {
            for a in 1..5 {
                for b in a + 1..5 {
                    let (a, b) = (moo3_core::EmpireId(a), moo3_core::EmpireId(b));
                    if let Some(r) = s.diplomacy.relation_mut(a, b) {
                        r.stance = moo3_sim::diplomacy::Stance::War;
                    }
                }
            }
        }
        blocked += usize::from(a_lost_planet_stops_the_garrisons(&s));
        let kept: Vec<_> = s.empires.iter().map(|e| (e.id, e.posts.clone())).collect();
        let r = s.advance(&[]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        // The garrison lists only ever grow, and an entry changes only by
        // the troops sent on it (bug 101).
        for (id, old) in kept {
            let Some(e) = s.empire(id) else { continue };
            for (old, now) in old.iter().zip(&e.posts) {
                assert!(now.len() >= old.len(), "turn {turn}: {id:?}");
                for (was, is) in old.iter().zip(now) {
                    raised += usize::from(is.troops > was.troops);
                    let troops = was.troops;
                    assert!(is.troops >= troops);
                    assert_eq!(
                        &moo3_sim::military_ai::Post {
                            troops,
                            ..is.clone()
                        },
                        was
                    );
                }
            }
        }
        for (_, c) in &r.applied {
            match c {
                Command::FormTaskForceFor {
                    kind: 5, against, ..
                } => {
                    assert!(against.is_some());
                    formed += 1;
                }
                Command::SetDuty {
                    kind: 5, against, ..
                } => {
                    assert!(against.is_some());
                    sent += 1;
                }
                Command::FormTransport { units, .. } => {
                    assert!(!units.is_empty());
                    transports += 1;
                }
                Command::GarrisonTroops { .. } => garrisons += 1,
                Command::BreakUpForce { .. } => breakups += 1,
                Command::SetWarFooting { level } => footings.push(*level),
                // They attack planets only after a won assault.
                Command::Bombard { .. } | Command::LandTroops { .. } => {
                    panic!("ordered with the turn: {c:?}")
                }
                _ => {}
            }
        }
        for a in &r.attacks {
            let (was, now) = (a.before, a.now());
            landed += usize::from(now.troops < was.troops);
            bombarded += usize::from(now.population < was.population);
        }
    }
    eprintln!(
        "attack task forces formed {formed}, sent {sent}; transports {transports}; \
         landings {landed}, bombardments {bombarded}; garrisons {garrisons}, \
         break-ups {breakups}"
    );
    // Since computer empires redesign their ships (pass 83) their warships
    // cost more and they build fewer: attacks may go out with task forces
    // they already have rather than new ones.
    assert!(formed + sent > 0, "no attack");
    assert!(transports > 0, "no troops sent");
    // The military looks at a task force only in the turn after it is
    // made (`TaskForce::fresh`), so a transport gets one chance to go
    // along with an attack and landings are rare.
    assert!(bombarded > 0, "no planets bombarded");
    assert!(garrisons > 0, "no planets garrisoned");
    eprintln!("old garrison entries sent troops {raised}, draws stopped {blocked}");
    assert!(raised > 0, "no old entry was sent troops");
    assert!(blocked > 0, "no lost planet stopped a draw");
    // Every computer empire starts at peace through strength (1); at war
    // with total war fronts, some go further.
    eprintln!("war footings set: {footings:?}");
    assert!(footings.contains(&1));
    assert!(
        footings.iter().any(|&l| l > 1),
        "no empire went on a war footing"
    );
}

#[test]
fn real_design_totals_add_up() {
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let install = install.expect("install");
    let designs = install.ship_designs().expect("designs");
    assert_eq!(designs.len(), 19);
    for (path, d) in designs.iter() {
        let mut again = d.clone();
        moo3_sim::designer::recompute(&mut again);
        assert_eq!(again.totals, d.totals, "{path}: totals");
        assert_eq!(again.tail_flags, d.tail_flags, "{path}: flags");
        assert_eq!(again.items, d.items, "{path}: parts");
    }
}

/// The catalog makes each premade design's parts from the technology
/// alone, but for what a design chooses: counts, and the share of the hull
/// that scaled parts and the engine take.
#[test]
fn real_design_parts_come_from_their_technologies() {
    use moo3_data::ships::Item;
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let install = install.expect("install");
    let designs = install.ship_designs().expect("designs");
    let rules = install.rules().expect("rules");
    let tree = moo3_data::rules::tech::load(&rules).expect("tech");
    let mut checked = 0;
    for (path, d) in designs.iter() {
        for c in d.frame.iter().chain(&d.items) {
            let base = match &c.item {
                Item::HullSize { base, .. }
                | Item::HullStyle { base, .. }
                | Item::ArmorClass { base, .. }
                | Item::ArmorThickness { base, .. } => base,
                Item::Standard(s) | Item::Empty(s) => &s.base,
                Item::Engine { standard, .. }
                | Item::Warp { standard, .. }
                | Item::Shield { standard, .. }
                | Item::ShieldSize { standard, .. } => &standard.base,
                _ => continue,
            };
            if base.category.as_str().is_empty() {
                continue;
            }
            let index = base.number as usize;
            let Some(mut made) = moo3_sim::designer::part(&tree, index) else {
                panic!("{path}: no part for {:?}", base.code.as_str());
            };
            // What the design chose.
            match (&mut made.item, &c.item) {
                (Item::Standard(m), Item::Standard(s)) | (Item::Empty(m), Item::Empty(s)) => {
                    m.count = s.count;
                    if m.modifiers.iter().any(|x| x.op == b'*') {
                        m.amount = s.amount;
                    }
                }
                (
                    Item::Engine { .. },
                    Item::Engine {
                        standard: s,
                        values,
                    },
                ) => {
                    let speed = moo3_core::Fixed::from_raw(values[0].raw());
                    made = moo3_sim::designer::engine_at(&made, speed).expect("speed");
                    if let Item::Engine { standard: m, .. } = &mut made.item {
                        m.count = s.count;
                        m.amount = s.amount;
                    }
                }
                (
                    Item::Shield { .. },
                    Item::Shield {
                        standard: s, tag, ..
                    },
                ) => {
                    let size = tree
                        .applications
                        .iter()
                        .position(|a| a.string_key.eq_ignore_ascii_case(tag.as_str().trim()))
                        .and_then(|i| moo3_sim::designer::part(&tree, i))
                        .expect("generator size");
                    let capacity = moo3_core::Fixed::from_raw(d.totals[2].raw());
                    made = moo3_sim::designer::shield_of(&made, &size, capacity).expect("shield");
                    if let Item::Shield { standard: m, .. } = &mut made.item {
                        m.count = s.count;
                    }
                }
                (Item::Warp { standard: m, .. }, Item::Warp { standard: s, .. }) => {
                    m.count = s.count;
                    m.amount = s.amount;
                }
                _ => {}
            }
            assert_eq!(&made, c, "{path}");
            checked += 1;
        }
    }
    assert!(checked > 100, "{checked}");
}

/// A starting empire's catalog makes a colony ship the designer accepts,
/// and the design goes through order 54 like any other.
#[test]
fn real_new_designs_from_the_catalog() {
    use moo3_sim::designer::{self, Catalog, Draft};
    use moo3_sim::{
        Command, CommandBuffer, Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState,
        Issuer, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let ships = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 20,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &ships))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Human,
            start: moo3_sim::StartPreference::Inner,
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let races = s.races.clone().unwrap();
    let me = s.empires[1].id;
    let e = &s.empires[1];
    let catalog = Catalog::of_empire(&g.tech, &g.combat, &races.research, &e.tech);
    assert!(!catalog.hulls.is_empty() && !catalog.engines.is_empty());
    assert!(!catalog.required.is_empty());
    let mut d = Draft::new(&catalog, me.0 as u8, e.designs.len());
    assert!(d.design.name.starts_with("Untitled "));
    let star = catalog
        .styles
        .iter()
        .position(|c| {
            c.class.as_str() == "ShHulOpt" && {
                matches!(&c.item, moo3_data::ships::Item::HullStyle { base, .. }
                if base.code.as_str().trim() == "Starship")
            }
        })
        .expect("starship style");
    assert!(d.set_style(&catalog, star));
    assert!(d.set_hull(&catalog, catalog.hulls.len() - 1));
    d.set_mission(8);
    let engine = catalog.engines.last().unwrap();
    let moo3_data::ships::Item::Engine { values, .. } = &engine.item else {
        panic!()
    };
    let best = moo3_core::Fixed::from_raw(values[0].raw());
    let fast = designer::engine_at(engine, best).unwrap();
    assert!(d.add(&catalog, fast));
    assert!(d.add(&catalog, catalog.warps.last().unwrap().clone()));
    let pod = catalog
        .specials
        .iter()
        .find(|c| designer::base_of(&c.item).is_some_and(|b| b.code.as_str().trim() == "ShColony"))
        .expect("colony bay")
        .clone();
    assert!(d.add(&catalog, pod.clone()));
    // At full speed the engine leaves no room for the colony bay.
    assert!(!designer::check(&d.design, &catalog));
    // A second engine replaces the first: engines pick one.
    let slow = designer::engine_at(engine, best.div_int(3)).unwrap();
    assert!(d.add(&catalog, slow));
    let engines = d
        .design
        .items
        .iter()
        .filter(|c| matches!(c.item, moo3_data::ships::Item::Engine { .. }))
        .count();
    assert_eq!(engines, 1);
    d.name(e.designs.len());
    assert!(d.design.name.starts_with("Str"), "{}", d.design.name);
    assert!(d.design.name.ends_with("Col009"), "{}", d.design.name);
    assert!(
        designer::check(&d.design, &catalog),
        "{:?}",
        d.design.totals
    );
    // What a design adds up to does not depend on how it was put together.
    let mut again = d.design.clone();
    designer::recompute(&mut again);
    assert_eq!(again, d.design);
    // Without the warp drive a star ship is refused.
    let mut no_warp = d.clone();
    no_warp
        .design
        .items
        .retain(|c| !matches!(c.item, moo3_data::ships::Item::Warp { .. }));
    designer::recompute(&mut no_warp.design);
    assert!(!designer::check(&no_warp.design, &catalog));

    let bytes = d.design.to_bytes();
    assert_eq!(
        moo3_data::ShipDesign::parse("new", &bytes).unwrap(),
        d.design
    );
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::AddDesign { data: bytes });
    let report = s.advance(&[b]);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    let added = s.empires[1]
        .designs
        .iter()
        .find(|x| x.name == d.design.name)
        .expect("added");
    assert_eq!(added.mission, 8);
    assert!(added.colony_pods > 0);
    assert!(added.warp_speed > moo3_core::Fixed::ZERO);
}

/// Without any ECM part, AUTO-BUILD with the Stealth box ticked gives every
/// mission its own part or weapons, on every size and class, as with the box
/// unticked (cthis's choice). The original's stops before them
/// (`original-bugs.md`, 196).
#[test]
fn real_ships_keep_their_parts_without_ecm() {
    use moo3_data::ships::Item;
    use moo3_sim::designer::{self, Catalog};
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let mut catalog = Catalog::new(&g.tech, &g.combat, |_| true);
    let has = |c: &moo3_data::ships::Component, want: &str| match &c.item {
        Item::Empty(s) | Item::Standard(s) => {
            s.modifiers.iter().any(|m| m.target == designer::tag(want))
        }
        _ => false,
    };
    catalog.specials.retain(|c| !has(c, "DefTgtRg"));
    for (m, row) in g.task_forces.ships.iter().enumerate() {
        for style in 0..catalog.styles.len() {
            for hull in 0..catalog.hulls.len() {
                let made = |stealth| {
                    designer::person_design(&catalog, row, m as u32, hull, style, 1, 0, stealth)
                        .design
                };
                let d = made(true);
                let at = format!("{} {style} {hull}", row.name);
                assert!(designer::check(&d, &catalog), "{at}");
                let part = d.items.iter().any(|c| match row.mandatory.as_str() {
                    "InfoWeap" => matches!(c.item, Item::Weapon(_)),
                    "InfoMisl" => matches!(c.item, Item::MissileRack { .. }),
                    "InfoFWpn" => matches!(c.item, Item::FighterChassis(_)),
                    want => has(c, want),
                });
                // The planet-destroying weapon is too large for small hulls,
                // ticked or not.
                let large = row.maximize == "PntDstWp" && hull + 1 < catalog.hulls.len();
                assert!(part || large, "{at}");
                assert_eq!(d, made(false), "{at}");
            }
        }
    }
}

/// A starting empire designs colony and outpost ships on the smallest hull
/// that holds the pod, and beam ships, transports and scouts the way the AI
/// does; each passes the designer's checks.
#[test]
fn real_auto_designs_for_every_mission() {
    use moo3_sim::designer::{self, Catalog};
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let ships = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 20,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &ships))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let s = GameState::with_empires(5, &config, &setups);
    let races = s.races.clone().unwrap();
    let e = &s.empires[1];
    let catalog = Catalog::of_empire(&g.tech, &g.combat, &races.research, &e.tech);
    let rules = &g.task_forces.ships;
    let n = e.designs.len();
    for (mission, style) in [(8, 2), (8, 1), (9, 2), (9, 1)] {
        let d = designer::smallest_design(&catalog, &rules[mission], mission as u32, style, 1, n)
            .unwrap_or_else(|| panic!("mission {mission} style {style}"));
        assert!(designer::check(&d.design, &catalog));
        eprintln!("{} hull {:?} {:?}", d.design.name, d.hull, d.design.totals);
    }
    for mission in [0usize, 1, 2, 3, 4, 5, 6, 7] {
        for hull in 0..catalog.hulls.len() {
            let d = designer::auto_design(
                &catalog,
                &rules[mission],
                mission as u32,
                Some(hull),
                Some(2),
                1,
                n,
            );
            match d {
                Some(d) => {
                    assert!(designer::check(&d.design, &catalog), "{}", d.design.name);
                    let armed = d.design.items.iter().any(|c| {
                        matches!(
                            c.item,
                            moo3_data::ships::Item::Weapon(_)
                                | moo3_data::ships::Item::MissileRack { .. }
                                | moo3_data::ships::Item::FighterChassis(_)
                        )
                    });
                    assert_eq!(armed, mission <= 5, "{}", d.design.name);
                }
                // Long and short range warships fit on every hull; a
                // starting empire knows no planet-destroying weapon.
                None => assert!(
                    mission == 2 || mission == 7,
                    "mission {mission} hull {hull}"
                ),
            }
        }
    }
}

/// Every weapon in the premade designs is its technology's weapon on its
/// mount with its modifications, exactly (but for an older point defense
/// mount).
#[test]
fn real_design_weapons_come_from_their_parts() {
    use moo3_data::ships::Item;
    use moo3_sim::designer;
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let install = install.expect("install");
    let designs = install.ship_designs().expect("designs");
    let g = install.rules().unwrap().game_rules().unwrap();
    let tree = &g.tech;
    let by_code = |code: &moo3_data::ships::Tag| {
        let i = tree
            .applications
            .iter()
            .position(|a| a.string_key.eq_ignore_ascii_case(code.as_str().trim()))
            .unwrap_or_else(|| panic!("no technology {:?}", code.as_str()));
        designer::part(tree, i).expect("part")
    };
    let mut checked = 0;
    for (path, d) in designs.iter() {
        for c in &d.items {
            let Item::Weapon(w) = &c.item else { continue };
            let weapon =
                designer::weapon_part(tree, &g.combat.weapons, w.standard.base.number as usize)
                    .unwrap_or_else(|| panic!("{path}: no weapon"));
            let mount = by_code(&w.mount);
            let mods: Vec<_> = w.modifications.iter().map(by_code).collect();
            let mods: Vec<_> = mods.iter().collect();
            let made = designer::arm(&weapon, &mount, &mods, w.standard.count).expect("arm");
            // The New Orions' designs were saved with an older point
            // defense mount (near damage x 0.33, damage falloff end x 0.75,
            // no accuracy bonus); the shipped tech tables give the rest.
            if w.mount.as_str() == "TAPNTDEF" {
                continue;
            }
            assert_eq!(made, *c, "{path}");
            checked += 1;
        }
    }
    assert!(checked > 10, "{checked}");
}

/// The premade missile racks are their warheads in their chassis with
/// their options, against the newest armor and shield.
#[test]
fn real_design_missiles_come_from_their_parts() {
    use moo3_data::ships::Item;
    use moo3_sim::designer;
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let install = install.expect("install");
    let designs = install.ship_designs().expect("designs");
    let g = install.rules().unwrap().game_rules().unwrap();
    let tree = &g.tech;
    let catalog = designer::Catalog::new(tree, &g.combat, |_| true);
    let by_code = |code: &moo3_data::ships::Tag| {
        let i = tree
            .applications
            .iter()
            .position(|a| a.string_key.eq_ignore_ascii_case(code.as_str().trim()))
            .unwrap_or_else(|| panic!("no technology {:?}", code.as_str()));
        designer::part(tree, i).expect("part")
    };
    let mut checked = 0;
    for (path, d) in designs.iter() {
        for c in &d.items {
            let Item::MissileRack {
                number,
                chassis,
                standard,
                ..
            } = &c.item
            else {
                continue;
            };
            let warhead = designer::warhead_part(
                tree,
                &g.combat.warheads,
                chassis.warhead.base.number as usize,
            )
            .expect("warhead");
            let frame = designer::part(tree, chassis.base.number as usize).expect("chassis");
            let mods: Vec<_> = chassis.warhead.tags.iter().map(by_code).collect();
            let options: Vec<_> = chassis.tags.iter().map(by_code).collect();
            let m = designer::missile(
                &warhead,
                &frame,
                &mods.iter().collect::<Vec<_>>(),
                &options.iter().collect::<Vec<_>>(),
                catalog.armors.last(),
                catalog.shields.last(),
            )
            .expect("missile");
            let mut made = designer::rack(&m, *number, standard.count);
            // The files were saved when a chassis cost its own cost times
            // the warhead and options together; the game now adds the
            // options' cost after (0x507d40). Everything else agrees.
            if let Item::MissileRack {
                standard: s,
                chassis: k,
                ..
            } = &mut made.item
            {
                let options: i64 = options
                    .iter()
                    .map(|o| designer::base_of(&o.item).map_or(0, |b| b.value.0))
                    .sum();
                let own =
                    (k.base.value.0 - options) as i128 * 65536 / k.warhead.base.value.0 as i128;
                let old = ((own * (k.warhead.base.value.0 + options) as i128) >> 16) as i64;
                assert_eq!(old, chassis.base.value.0, "{path}");
                k.base.value = chassis.base.value;
                s.base.value = standard.base.value;
            }
            assert_eq!(made, *c, "{path}");
            checked += 1;
        }
    }
    assert!(checked >= 5, "{checked}");
}

/// The premade fighters are their weapons in their chassis with their
/// modifications and options, against the newest armor and shield.
#[test]
fn real_design_fighters_come_from_their_parts() {
    use moo3_data::ships::Item;
    use moo3_sim::designer;
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let install = install.expect("install");
    let designs = install.ship_designs().expect("designs");
    let g = install.rules().unwrap().game_rules().unwrap();
    let tree = &g.tech;
    let catalog = designer::Catalog::new(tree, &g.combat, |_| true);
    let by_code = |code: &moo3_data::ships::Tag| {
        let i = tree
            .applications
            .iter()
            .position(|a| a.string_key.eq_ignore_ascii_case(code.as_str().trim()))
            .unwrap_or_else(|| panic!("no technology {:?}", code.as_str()));
        designer::part(tree, i).expect("part")
    };
    let mut checked = 0;
    for (path, d) in designs.iter() {
        for c in &d.items {
            let Item::FighterChassis(f) = &c.item else {
                continue;
            };
            let weapon = designer::fighter_weapon_part(
                tree,
                &g.combat.fighter_weapons,
                f.weapon.base.number as usize,
            )
            .expect("weapon");
            let frame = designer::part(tree, f.standard.base.number as usize).expect("chassis");
            let mods: Vec<_> = f.weapon.tags.iter().map(by_code).collect();
            let options: Vec<_> = f.tags.iter().map(by_code).collect();
            let made = designer::fighter(
                &weapon,
                &frame,
                &mods.iter().collect::<Vec<_>>(),
                &options.iter().collect::<Vec<_>>(),
                catalog.armors.last(),
                catalog.shields.last(),
                f.standard.count,
            )
            .expect("fighter");
            assert_eq!(made, *c, "{path}");
            checked += 1;
        }
    }
    assert!(checked >= 3, "{checked}");
}

/// Every bay of the premade carriers has the look of its fighters' weapon.
#[test]
fn real_fighters_shots_have_a_look() {
    use moo3_sim::fleet::Design;
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let install = install.expect("install");
    let designs = install.ship_designs().expect("designs");
    let g = install.rules().unwrap().game_rules().unwrap();
    let rules = moo3_sim::FleetRules::new(&g, &designs);
    let design = rules.design.as_ref().expect("design rules");
    let mut checked = 0;
    for (path, d) in designs.iter() {
        let d = Design::from_data(d, &rules.weapons);
        let looks = d.bay_looks(design);
        assert_eq!(looks.len(), d.combat.bays.len(), "{path}");
        assert!(looks.iter().all(|&l| l != 0), "{path}: {looks:?}");
        checked += looks.len();
    }
    assert!(checked >= 3, "{checked}");
}

/// Computer empires design their ships from what they know as a game is
/// set up, before they get their first ones, and again on turn 16.
#[test]
fn real_computer_empires_redesign_their_ships() {
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let ships = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 20,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &ships))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let e = &s.empires[1];
    // Every kind of part it starts with still waits for the redesign, in
    // the order the original's save of turn 1 has.
    assert_eq!(e.tech.refits, [4, 3, 1, 2, 0]);
    assert!(e.designs.iter().all(|d| !d.obsolete && !d.deleted));
    // Its own come first, by mission, then those of its first ships.
    let missions: Vec<u32> = e.designs.iter().map(|d| d.mission).collect();
    let own = missions.windows(2).position(|w| w[0] > w[1]).unwrap() + 1;
    for m in [0, 1, 3, 4, 5, 6, 8, 9] {
        assert!(missions[..own].contains(&m), "no design for mission {m}");
    }
    assert!(s
        .fleets
        .ships
        .iter()
        .all(|x| x.owner != e.id || usize::from(x.design) >= own));
    let before = missions.len();
    for _ in 0..15 {
        s.advance(&[]);
        assert_eq!(s.empires[1].designs.len(), before);
    }
    // On turn 16 it redesigns for every mission, first those of the parts
    // it learned first.
    s.advance(&[]);
    assert_eq!(s.empires[1].designs[before].mission, 4);
    let e = &s.empires[1];
    // Only what it learned at the end of this turn may wait.
    assert!(e.tech.refits.len() <= 1, "{:?}", e.tech.refits);
    assert!(e.designs.len() > before);
    // The AI no longer picks the old designs of the redesigned missions.
    assert!(e.designs[..before]
        .iter()
        .filter(|d| d.mission != 2 && d.mission != 7)
        .all(|d| d.obsolete));
    // Those nothing uses are gone, those of ships still there stay.
    let used = |i: usize| {
        let mut ships = s.fleets.ships.iter();
        ships.any(|x| x.owner == e.id && !x.gone && usize::from(x.design) == i)
    };
    let old = || e.designs[..before].iter().enumerate();
    assert!(old().any(|(_, d)| d.obsolete && d.deleted));
    assert!(old().any(|(_, d)| d.obsolete && !d.deleted));
    assert!(old().all(|(i, d)| !(d.deleted && used(i))));
}

/// Outdated ships nothing was put into leave the first three places of
/// their planet's queue.
#[test]
fn outdated_ships_leave_the_queues() {
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (mut s, me, home, _, _) = settlers_at_home();
    let at = s.empires.iter().position(|e| e.id == me).unwrap();
    s.empires[at].controller = moo3_sim::Controller::Human;
    let cap = s.empires[at].capital.unwrap();
    let item = s.ship_item(me, 0, 1).unwrap();
    let other = s.ship_item(me, 1, 1).unwrap();
    s.empires[at].designs[0].obsolete = true;
    // Begun, not begun, another design, and not begun in place four.
    let mut begun = item.clone();
    begun.progress = 1;
    planet_at(&mut s, home, cap).ship_queue = vec![begun, item.clone(), other, item];
    let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
    b.push(Command::DropOldBuilds);
    let r = s.advance(&[b]);
    assert!(r.rejected.is_empty());
    let queue = &planet_at(&mut s, home, cap).ship_queue;
    let left: Vec<_> = queue.iter().map(|q| q.design).collect();
    assert!(left.ends_with(&[1, 0]), "{left:?}");
    assert!(left.len() < 4);
}

/// CLEAR QUEUED takes the unbegun ships of one design out of the first
/// three places of the queues; Shift with MARK OBSOLETE the begun too.
#[test]
fn a_designs_ships_leave_the_queues() {
    use moo3_sim::{Command, CommandBuffer, Issuer};
    for started in [false, true] {
        let (mut s, me, home, _, _) = settlers_at_home();
        let at = s.empires.iter().position(|e| e.id == me).unwrap();
        s.empires[at].controller = moo3_sim::Controller::Human;
        let cap = s.empires[at].capital.unwrap();
        // Dear enough that none is finished this turn.
        let mut item = s.ship_item(me, 0, 1).unwrap();
        item.cost = 1_000_000;
        let mut other = s.ship_item(me, 1, 1).unwrap();
        other.cost = 1_000_000;
        let mut begun = item.clone();
        begun.progress = 1;
        planet_at(&mut s, home, cap).ship_queue = vec![begun, item.clone(), other, item];
        let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
        b.push(Command::ClearDesignBuilds { design: 0, started });
        let r = s.advance(&[b]);
        assert!(r.rejected.is_empty());
        let queue = &planet_at(&mut s, home, cap).ship_queue;
        let left: Vec<_> = queue.iter().map(|q| q.design).collect();
        let want: &[u16] = if started { &[1, 0] } else { &[0, 1, 0] };
        assert_eq!(left, want);
    }
}

/// Every homeworld has a value: its people, its land and its defences.
#[test]
fn real_homeworlds_have_a_value() {
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..4)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let s = GameState::with_empires(13, &config, &setups);
    let mut seen = 0;
    for (star, system) in s.galaxy.systems.iter().enumerate() {
        let Some(system) = system else { continue };
        for p in system.planets.iter().filter(|p| p.owner.is_some()) {
            let people: i64 = p.body.regions.iter().map(|r| r.population.trunc()).sum();
            if people == 0 {
                continue;
            }
            let v = moo3_sim::planet_value::planet_value(&s, star, p);
            eprintln!("star {star} orbit {}: {v:?} = {}", p.orbit, v.total());
            assert!(v.people > 0 && v.land > 0 && v.defence > 0, "{v:?}");
            assert!(v.total() <= 1000);
            seen += 1;
        }
    }
    assert!(seen >= 4, "only {seen} homeworlds");
}

/// A person sets the spy office's rows, focus, operation points and
/// risks (orders 9, 10, `0xc`, `0xd`) and buys its items (`0xb`), paying
/// for them now. The risks are worked out again in the turn. Press
/// freedom is order 22 with setting 2.
#[test]
fn a_person_sets_the_spy_office() {
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let mut config = fleet_config();
    // A ship in service pays back half its price of 50.
    let mut rules = (**config.fleet.as_ref().unwrap()).clone();
    rules.scrap_values[moo3_data::rules::fleet::upkeep::SHIPS_IN_SERVICE] =
        moo3_core::Fixed::from_ratio(1, 2).unwrap();
    config.fleet = Some(std::sync::Arc::new(rules));
    let setups = [EmpireSetup {
        name: "P".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let start = GameState::with_empires(5, &config, &setups);
    let me = start.empires[1].id;
    let other = start.empires.iter().find(|e| e.id != me).unwrap().id;
    let run = |commands: Vec<Command>| {
        let mut s = start.clone();
        let r = s.advance(&[CommandBuffer {
            issuer: Issuer::Empire(me),
            turn: s.turn,
            commands,
        }]);
        (s, r.rejected.len())
    };
    let (plain, _) = run(Vec::new());
    let (s, rejected) = run(vec![
        Command::SpySpending {
            row: 1,
            low: 2,
            high: 5,
        },
        Command::SpyFocus { focus: 3 },
        Command::SpyOperations { points: 4 },
        Command::SpyRisk {
            target: other,
            risk: 3,
        },
        Command::SpyItem { item: 0 },
        Command::SpySpending {
            row: 3,
            low: 0,
            high: 0,
        },
        Command::SpyItem { item: 7 },
        Command::SetPressFreedom { level: 3 },
        Command::SetPressFreedom { level: 6 },
    ]);
    assert_eq!(rejected, 3, "row 3, item 7 and press 6 do not exist");
    // Every empire starts with press freedom 1; the order changed it.
    assert!(plain.empires.iter().all(|e| e.press == 1));
    assert_eq!(s.empire(me).unwrap().press, 3);
    let o = s.spies.office(me).unwrap();
    assert_eq!(o.rows[1], [2, 5]);
    assert_eq!(o.scandal_setting(), 5);
    assert_eq!((o.focus, o.operations), (3, 4));
    let p = plain.spies.office(me).unwrap();
    assert_eq!(o.risk, p.risk);
    let treasury = |s: &GameState| s.empire(me).unwrap().treasury;
    assert_eq!(treasury(&s), treasury(&plain) - 15);
}

/// Orders 76 and 75 scrap single ships: one in reserve pays back its price
/// at the reserve's scrap value, one of a system's own at that of ships in
/// service. Marks can be taken off, a ship in a task force stays, and
/// another empire's cannot be marked.
#[test]
fn marked_ships_are_scrapped_with_the_turn() {
    use moo3_data::rules::fleet::upkeep;
    use moo3_sim::fleet::HullKind;
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let mut config = fleet_config();
    let mut rules = (**config.fleet.as_ref().unwrap()).clone();
    rules.scrap_values[upkeep::SHIPS_IN_RESERVE] = moo3_core::Fixed::from_ratio(1, 2).unwrap();
    rules.scrap_values[upkeep::SHIPS_IN_SERVICE] = moo3_core::Fixed::from_ratio(1, 4).unwrap();
    // No upkeep, so the ships gone change nothing else.
    rules.maintenance = [moo3_core::Fixed::ZERO; 10];
    config.fleet = Some(std::sync::Arc::new(rules));
    let setups = [EmpireSetup {
        name: "P".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut start = GameState::with_empires(5, &config, &setups);
    let me = start.empires[1].id;
    let designs = start.empires[1].designs.clone();
    let star = designs.iter().position(|d| d.kind == HullKind::Star);
    let star = star.unwrap() as u16;
    let mut own = designs[star as usize].clone();
    own.kind = HullKind::System;
    own.cost = moo3_core::Fixed::from_int(400);
    start.empires[1].designs.push(own);
    let own = designs.len() as u16;
    let mut serving = start.fleets.ships.iter();
    let serving = serving.find(|s| s.owner == me && s.task_force.is_some());
    let serving = serving.unwrap().id;
    let theirs = start.fleets.ships.iter().find(|s| s.owner != me);
    let theirs = theirs.map(|s| s.id);
    let template = start.fleets.ships[serving.0 as usize].clone();
    let mut add = |design| {
        let id = moo3_core::ShipId(start.fleets.ships.len() as u32);
        let mut s = template.clone();
        (s.id, s.design, s.task_force) = (id, design, None);
        start.fleets.ships.push(s);
        id
    };
    let (reserve, kept, system) = (add(star), add(star), add(own));
    let play = |commands: Vec<Command>| {
        let mut s = start.clone();
        let r = s.advance(&[CommandBuffer {
            issuer: Issuer::Empire(me),
            turn: s.turn,
            commands,
        }]);
        (s, r)
    };
    let mark = |ships: &[moo3_core::ShipId], on| Command::ScrapShips {
        ships: ships.to_vec(),
        on,
    };
    let (plain, _) = play(Vec::new());
    let mut commands = vec![
        mark(&[reserve, kept, system, serving], true),
        mark(&[kept], false),
    ];
    commands.extend(theirs.map(|t| mark(&[t], true)));
    let (s, r) = play(commands);
    assert_eq!(r.rejected.len(), usize::from(theirs.is_some()));
    let gone = |id: moo3_core::ShipId| s.fleets.ships[id.0 as usize].gone;
    assert!(gone(reserve) && gone(system));
    assert!(!gone(kept) && !gone(serving));
    let money = |g: &GameState| g.empires[1].treasury;
    let price = designs[star as usize].cost.trunc();
    assert_eq!(money(&s) - money(&plain), price / 2 + 100);
    // The marks went with the turn: the one still marked, which its task
    // force kept, is not scrapped once it is in reserve.
    let mut next = s.clone();
    next.fleets.ships[serving.0 as usize].task_force = None;
    next.advance(&[]);
    assert!(!next.fleets.ships[serving.0 as usize].gone);
}

/// Order 77 scraps a task force at the end of the turn (the FLEETS tab's
/// SCRAP TASK FORCE): its ships are gone and its owner is paid for them.
/// Order 79 with 0 (Cancel Disband Order) and order 77 with 0 (Cancel
/// Scrap Order) take the marks off again, and another empire's task
/// force cannot be marked.
#[test]
fn scrapping_a_task_force_pays_for_its_ships() {
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let mut config = fleet_config();
    // A ship in service pays back half its price of 50.
    let mut rules = (**config.fleet.as_ref().unwrap()).clone();
    rules.scrap_values[moo3_data::rules::fleet::upkeep::SHIPS_IN_SERVICE] =
        moo3_core::Fixed::from_ratio(1, 2).unwrap();
    config.fleet = Some(std::sync::Arc::new(rules));
    let setups = [EmpireSetup {
        name: "P".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let start = GameState::with_empires(5, &config, &setups);
    let me = start.empires[1].id;
    let mine: Vec<_> = start
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.owner == me && t.active())
        .map(|t| t.id)
        .collect();
    assert!(mine.len() >= 2, "the test needs two task forces");
    let (tf, kept) = (mine[0], mine[1]);
    let other = start
        .fleets
        .task_forces
        .iter()
        .find(|t| t.owner != me)
        .map(|t| t.id);
    let play = |commands: Vec<Command>| {
        let mut s = start.clone();
        let r = s.advance(&[CommandBuffer {
            issuer: Issuer::Empire(me),
            turn: s.turn,
            commands,
        }]);
        (s, r)
    };
    let (plain, _) = play(Vec::new());
    let mut commands = vec![
        Command::ScrapTaskForce {
            task_force: tf,
            on: true,
        },
        // Marked, then the marks taken off: it stays.
        Command::DisbandTaskForce { task_force: kept },
        Command::KeepTaskForce { task_force: kept },
        Command::ScrapTaskForce {
            task_force: kept,
            on: true,
        },
        Command::ScrapTaskForce {
            task_force: kept,
            on: false,
        },
    ];
    commands.extend(other.map(|t| Command::ScrapTaskForce {
        task_force: t,
        on: true,
    }));
    let (s, r) = play(commands);
    assert_eq!(r.rejected.len(), usize::from(other.is_some()));
    let t = &s.fleets.task_forces[tf.0 as usize];
    assert!(t.disbanded && !t.scrapping);
    let ships = &start.fleets.task_forces[tf.0 as usize].rings;
    let count = ships.core.len() + ships.escorts.len() + ships.pickets.len();
    assert!(count > 0);
    for id in ships
        .core
        .iter()
        .chain(&ships.escorts)
        .chain(&ships.pickets)
    {
        let ship = &s.fleets.ships[id.0 as usize];
        assert!(ship.gone && ship.task_force.is_none());
    }
    let k = &s.fleets.task_forces[kept.0 as usize];
    assert!(k.active() && !k.disbanding && !k.scrapping);
    // The owner is paid for what was scrapped.
    let treasury = |g: &GameState| g.empires.iter().find(|e| e.id == me).unwrap().treasury;
    assert!(treasury(&s) - treasury(&plain) >= 25 * count as i64);
}

/// Order 79 disbands a task force at the end of the turn: its ships go
/// back to the empire, where they wait 2 to 10 turns, a turn less each
/// turn. Another empire's task force cannot be disbanded.
#[test]
fn disbanding_a_task_force_frees_its_ships() {
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let config = fleet_config();
    let setups = [EmpireSetup {
        name: "P".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(5, &config, &setups);
    let me = s.empires[1].id;
    let tf = s
        .fleets
        .task_forces
        .iter()
        .find(|t| t.owner == me && t.active())
        .unwrap()
        .id;
    let other = s
        .fleets
        .task_forces
        .iter()
        .find(|t| t.owner != me)
        .map(|t| t.id);
    let mut commands = vec![Command::DisbandTaskForce { task_force: tf }];
    commands.extend(other.map(|t| Command::DisbandTaskForce { task_force: t }));
    let order = CommandBuffer {
        issuer: Issuer::Empire(me),
        turn: s.turn,
        commands,
    };
    let r = s.advance(&[order]);
    assert_eq!(r.rejected.len(), usize::from(other.is_some()));
    let t = &s.fleets.task_forces[tf.0 as usize];
    assert!(t.disbanded && !t.disbanding);
    assert!(s.fleets.ships.iter().all(|x| x.task_force != Some(tf)));
    let freed: Vec<usize> = t
        .rings
        .core
        .iter()
        .chain(&t.rings.escorts)
        .chain(&t.rings.pickets)
        .map(|id| id.0 as usize)
        .collect();
    let waits: Vec<u8> = s
        .fleets
        .ships
        .iter()
        .filter(|x| x.owner == me && x.task_force.is_none() && x.regroup > 0)
        .map(|x| x.regroup)
        .collect();
    assert!(freed.is_empty(), "the rings are emptied");
    assert!(!waits.is_empty(), "the freed ships wait");
    // Set at 2 to 10, then counted down once in the same turn.
    assert!(waits.iter().all(|&w| (1..=9).contains(&w)), "{waits:?}");
    let longest = *waits.iter().max().unwrap();
    for _ in 0..longest {
        s.advance(&[]);
    }
    assert!(s.fleets.ships.iter().all(|x| x.regroup == 0));
}

/// The reserve is at no star in the original: a task force disbanded far
/// from home puts its ships back at the empire's home star, where new task
/// forces form, as the New Orions' do after a punishment strike
/// (`AutoSave_00047` of the long game).
#[test]
fn a_task_force_disbanded_away_sends_its_ships_home() {
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let config = fleet_config();
    let setups = [EmpireSetup {
        name: "P".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(5, &config, &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    let tf = s
        .fleets
        .task_forces
        .iter()
        .find(|t| t.owner == me && t.active())
        .unwrap()
        .id;
    let away = (0..s.galaxy.stars.len() as u32)
        .map(moo3_core::StarId)
        .find(|&x| x != home)
        .unwrap();
    // Put the task force and its ships at another star.
    s.fleets.task_forces[tf.0 as usize].star = away;
    let ships: Vec<usize> = s
        .fleets
        .ships
        .iter()
        .filter(|x| x.task_force == Some(tf))
        .map(|x| x.id.0 as usize)
        .collect();
    assert!(!ships.is_empty());
    for &i in &ships {
        s.fleets.ships[i].star = away;
    }
    let order = CommandBuffer {
        issuer: Issuer::Empire(me),
        turn: s.turn,
        commands: vec![Command::DisbandTaskForce { task_force: tf }],
    };
    let told = s.advance(&[order]).reports;
    // Its owner is told, with how many ships went back.
    let told: Vec<_> = told
        .iter()
        .filter(|r| r.kind == moo3_sim::reports::kind::TASK_FORCE_DISBAND && r.empire == me)
        .collect();
    assert_eq!(told.len(), 1);
    let count = moo3_sim::reports::Value::Number(ships.len() as i64);
    assert_eq!(told[0].value3, Some(count));
    for &i in &ships {
        let x = &s.fleets.ships[i];
        assert_eq!(x.task_force, None);
        assert_eq!(x.star, home, "ship {i} waits in the reserve at home");
    }
}

/// Each turn an empire gets its government's modifiers for its species,
/// its footing's and its oppression's; a computer empire also gets the
/// difficulty's, a person's empire does not.
#[test]
fn real_empires_get_government_and_difficulty_modifiers() {
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let t = &g.government;
    assert_eq!(t.species_government.len(), 21);
    assert_eq!(t.economy_settings.len(), 5);
    assert_eq!(t.agent_oppression.len(), 11);
    assert_eq!(t.difficulty.len(), 4);
    assert!(t.agent_oppression[4].is_empty() && !t.agent_oppression[0].is_empty());
    let config = GalaxyConfig {
        star_count: 30,
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = [Controller::Human, Controller::Ai]
        .into_iter()
        .enumerate()
        .map(|(i, controller)| EmpireSetup {
            name: format!("E{i}"),
            controller,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(3, &config, &setups);
    s.advance(&[]);
    let (person, computer) = (&s.empires[1], &s.empires[2]);
    assert!(!person.government_effects.is_empty());
    let hard = t.difficulty[2].len();
    assert!(hard > 0);
    if person.government == computer.government && person.oppression == computer.oppression {
        assert_eq!(
            computer.government_effects.len(),
            person.government_effects.len() + hard
        );
    } else {
        assert!(computer.government_effects.len() >= hard);
    }
}

/// Who gets the difficulty's modifiers (`0x685450`): a computer empire and
/// one whose player left a network game, but not a person's, nor under
/// auto-run while the computer has it.
#[test]
fn an_auto_run_empire_gets_nothing_for_the_difficulty() {
    use moo3_data::modifier::{Modifier, Op, Value};
    use moo3_data::rules::RuleSet;
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, Issuer};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let mut races = moo3_sim::RaceRules::new(&g, 2);
    let hard = Modifier {
        tag: "MdUnrest".into(),
        op: Op::Sub,
        value: Value::Number(77.0),
    };
    std::sync::Arc::make_mut(&mut races).government.difficulty =
        vec![Vec::new(), Vec::new(), vec![hard.clone()]];
    let hard = moo3_sim::modifiers::Entry::from_data(&hard).unwrap();
    let config = GalaxyConfig {
        star_count: 30,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(races),
        ..GalaxyConfig::default()
    };
    let setups =
        [Controller::Human, Controller::Ai, Controller::Ai].map(|controller| EmpireSetup {
            name: "E".into(),
            controller,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        });
    let mut s = moo3_sim::GameState::with_empires(3, &config, &setups);
    let plain = s.clone();
    s.empires[3].auto_run = true;
    assert_ne!(s.state_hash(), plain.state_hash());
    let me = s.empires[3].id;
    let share = |controller| Command::ShareTurn {
        empire: me,
        controller,
    };
    let seat = |controller| Command::SetController {
        empire: me,
        controller,
    };
    // Each turn's order, and whether the empire gets them in it.
    let turns = [
        (Some(share(Controller::Ai)), false),
        (None, false),
        (Some(share(Controller::Human)), false),
        // The same game played on over a network, where its player leaves
        // and comes back.
        (None, false),
        (Some(seat(Controller::Ai)), true),
        (None, true),
        (Some(seat(Controller::Human)), false),
    ];
    for (turn, (order, gets)) in turns.into_iter().enumerate() {
        let mut b = CommandBuffer::new(Issuer::System, s.turn);
        b.commands.extend(order);
        let report = s.advance(&[b]);
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        let has = |i: usize| s.empires[i].government_effects.contains(&hard);
        assert_eq!([has(1), has(2), has(3)], [false, true, gets], "turn {turn}");
    }
}

#[test]
fn real_homeworlds_start_with_buildings() {
    use moo3_sim::modifiers::Tag;
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 30,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let s = GameState::with_empires(7, &config, &setups);
    let homes: Vec<_> = s
        .galaxy
        .systems
        .iter()
        .flatten()
        .flat_map(|sys| &sys.planets)
        .filter(|p| p.owner.is_some())
        .collect();
    assert_eq!(homes.len(), 3, "the New Orions' and two players'");
    let seats = [Tag::new("ImpeSeat"), Tag::new("SystSeat")];
    for p in homes {
        let gov = p
            .body
            .regions
            .iter()
            .flat_map(|r| r.areas.0.iter().zip(&r.area_buildings))
            .filter(|(k, _)| **k == Some(moo3_sim::economy::AreaKind::Government))
            .collect::<Vec<_>>();
        assert!(!gov.is_empty());
        assert!(gov.iter().any(|(_, b)| b.starts_with(&seats)), "{gov:?}");
        if p.owner == Some(moo3_core::EmpireId(0)) {
            // The Elder homeworld: its table's buildings the New Orions'
            // field levels allow.
            assert!(p.buildings.len() >= 2, "{:?}", p.buildings);
        } else {
            // In the original's map order, as in its save of turn 1.
            assert_eq!(
                p.buildings,
                vec![Tag::new("BscSysMd"), Tag::new("SWLEMMod")]
            );
            assert!(p.body.regions.iter().all(|r| r.buildings.is_empty()));
        }
    }
}

#[test]
fn real_buildings_are_ordered_and_built() {
    use moo3_sim::modifiers::Tag;
    use moo3_sim::planet_buildings::Place;
    use moo3_sim::{
        Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 30,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups = vec![EmpireSetup {
        name: "E0".into(),
        controller: Controller::Human,
        start: moo3_sim::StartPreference::Inner,
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(3, &config, &setups);
    let rules = s.races.clone().unwrap();
    let me = moo3_core::EmpireId(1);
    let (star, orbit) = s
        .galaxy
        .systems
        .iter()
        .enumerate()
        .find_map(|(i, sys)| {
            let p = sys.as_ref()?.planets.iter().find(|p| p.owner == Some(me))?;
            Some((moo3_core::StarId(i as u32), p.orbit))
        })
        .unwrap();
    // A planet building the empire knows from the start.
    let empire = s.empire(me).unwrap();
    let known = rules
        .research
        .applications
        .iter()
        .find(|a| {
            a.building.place == Some(Place::Planet)
                && a.cost.is_some()
                && empire.tech.knows(&rules.research, &a.id)
        })
        .map(|a| Tag::new(&a.id));
    let Some(tech) = known else {
        panic!("no planet building known at the start");
    };
    let unknown = rules
        .research
        .applications
        .iter()
        .find(|a| a.building.place.is_some() && !empire.tech.knows(&rules.research, &a.id))
        .map(|a| Tag::new(&a.id))
        .unwrap();
    let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
    b.push(Command::BuildBuilding {
        star,
        orbit,
        tech,
        at: 0,
    })
    .push(Command::BuildBuilding {
        star,
        orbit,
        tech: unknown,
        at: 0,
    });
    let r = s.advance(&[b]);
    let mine: Vec<_> = r
        .rejected
        .iter()
        .filter(|x| x.issuer == Issuer::Empire(me))
        .collect();
    assert_eq!(mine.len(), 1, "{mine:?}");
    assert_eq!(mine[0].command, Some(1), "the unknown technology");
    let planet = |s: &GameState| {
        s.galaxy.systems[star.0 as usize]
            .as_ref()
            .unwrap()
            .planets
            .iter()
            .find(|p| p.orbit == orbit)
            .unwrap()
            .clone()
    };
    // It waits in the queue its class names (here the planetary or the
    // military queue).
    let waiting = |p: &moo3_sim::system::Planet| {
        p.improvement_queue
            .iter()
            .chain(&p.planet_queue)
            .chain(&p.ship_queue)
            .any(|i| i.building.is_some())
    };
    let before = planet(&s).buildings.iter().filter(|&&t| t == tech).count();
    assert!(waiting(&planet(&s)));
    assert!(planet(&s)
        .improvement_queue
        .iter()
        .all(|i| i.building.is_none()));
    for _ in 0..60 {
        if !waiting(&planet(&s)) {
            break;
        }
        s.advance(&[]);
    }
    let p = planet(&s);
    assert!(!waiting(&p));
    assert_eq!(
        p.buildings.iter().filter(|&&t| t == tech).count(),
        before + 1
    );
}

/// Pass 93: the planet governors of computer empires choose buildings as
/// well as areas, and the orders go through.
#[test]
fn real_computer_empires_order_buildings() {
    use moo3_sim::{
        Command, Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let races = RaceRules::new(&g, 2);
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(races.clone()),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..4)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(17, &config, &setups);
    let start: usize = s
        .galaxy
        .systems
        .iter()
        .flatten()
        .flat_map(|sys| &sys.planets)
        .map(|p| {
            p.body
                .regions
                .iter()
                .map(|r| r.buildings.len() + r.area_buildings.iter().map(Vec::len).sum::<usize>())
                .sum::<usize>()
                + p.buildings.len()
        })
        .sum();
    let (mut areas, mut buildings, mut planetary) = (0, 0, 0);
    for _ in 0..40 {
        let r = s.advance(&[]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        for (_, c) in &r.applied {
            match c {
                Command::BuildArea { .. } => areas += 1,
                Command::BuildBuilding { tech, .. } => {
                    buildings += 1;
                    let a = moo3_sim::planet_buildings::rule(&races.research, *tech).unwrap();
                    if moo3_sim::planet_buildings::queue_of(a)
                        == Some(moo3_sim::planet_buildings::Queue::Planetary)
                    {
                        planetary += 1;
                    }
                }
                _ => {}
            }
        }
    }
    // Planet-wide (`PlanPlan`) buildings need more research than 40
    // turns bring; an empire that knows everything orders them.
    eprintln!("areas {areas}, buildings {buildings}, planetary {planetary}");
    let mut rng = moo3_core::GameRng::new(3);
    for e in &mut s.empires {
        for (i, a) in races.research.applications.iter().enumerate() {
            if a.class.trim() == "PlanPlan" {
                moo3_sim::projects::know(&races.research, &mut e.tech, i, 0, &mut rng);
            }
        }
    }
    for _ in 0..5 {
        let r = s.advance(&[]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        for (_, c) in &r.applied {
            if let Command::BuildBuilding { tech, .. } = c {
                let a = moo3_sim::planet_buildings::rule(&races.research, *tech).unwrap();
                if moo3_sim::planet_buildings::queue_of(a)
                    == Some(moo3_sim::planet_buildings::Queue::Planetary)
                {
                    planetary += 1;
                }
            }
        }
    }
    assert!(planetary > 0, "the planetary queue is filled too");
    assert!(s
        .galaxy
        .systems
        .iter()
        .flatten()
        .flat_map(|sys| &sys.planets)
        .flat_map(|p| &p.planet_queue)
        .all(|i| i.building.is_some_and(|(t, _)| {
            moo3_sim::planet_buildings::rule(&races.research, t)
                .is_some_and(|a| a.class.trim() == "PlanPlan")
        })));
    let end: usize = s
        .galaxy
        .systems
        .iter()
        .flatten()
        .flat_map(|sys| &sys.planets)
        .map(|p| {
            p.body
                .regions
                .iter()
                .map(|r| r.buildings.len() + r.area_buildings.iter().map(Vec::len).sum::<usize>())
                .sum::<usize>()
                + p.buildings.len()
        })
        .sum();
    assert!(areas > 0);
    assert!(buildings > 0);
    assert!(end > start);
}

/// Pass 94: a planet fights with its buildings and the best parts its
/// owner knows (here every part).
#[test]
fn real_planets_fight_with_their_buildings() {
    use moo3_sim::battle::{resolve, BattleConfig, CombatShip};
    use moo3_sim::modifiers::Tag;
    use moo3_sim::planet_combat::{combatant, Arsenal};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let table = moo3_sim::combat::WeaponRow::from_table(&g.combat.weapons);
    let catalog = moo3_sim::designer::Catalog::new(&g.tech, &g.combat, |_| true);
    let one = moo3_core::Fixed::ONE;
    let arsenal = Arsenal::new(&catalog, [one; 5], [one; 5], &table);
    assert!(arsenal.shield.is_some() && arsenal.weapon.is_some());
    assert!(arsenal.warhead.is_some() && arsenal.chassis.is_some());
    assert!(arsenal.fighter_weapon.is_some() && arsenal.fighter_chassis.is_some());
    let races = moo3_sim::RaceRules::new(&g, 2);
    let ids = ["PlnShd01", "MisBase1", "BeamBase", "SpaceBas"].map(Tag::new);
    let planet = combatant(0, &arsenal, &races.research, &ids);
    let shield = planet.defenses.shield.expect("shield");
    let best = arsenal.shield.unwrap();
    // `  ShdStr` x20 and `Recharge` x5 on PlnShd01.
    assert_eq!(shield.strength, best[1] * moo3_core::Fixed::from_int(20));
    assert_eq!(shield.recharge, best[2] * moo3_core::Fixed::from_int(5));
    assert_eq!(planet.mounts.len(), 1);
    // `MultFire` x10 on BeamBase.
    assert_eq!(planet.mounts[0].weapon.shots, 10);
    assert_eq!(planet.racks.len(), 1);
    assert_eq!(planet.racks[0].ammo, 100);
    assert!(planet.racks[0].rack.warhead.near_damage > moo3_core::Fixed::ZERO);
    assert_eq!(planet.bays.len(), 1);
    assert_eq!(
        planet.defenses.hull,
        arsenal.armor.unwrap() * moo3_core::Fixed::from_int(15)
    );
    // An armed planet holds off a few frigates.
    let designs = install.ship_designs().unwrap();
    let eagle = designs
        .iter()
        .map(|(_, d)| d)
        .find(|d| d.name == "Eagle Attack")
        .unwrap();
    let mut ships = vec![planet];
    for _ in 0..3 {
        ships.push(CombatShip::from_design(1, eagle, &table));
    }
    let cfg = BattleConfig {
        distance: moo3_core::Fixed::from_int(4500),
        time_limit: 15_000,
    };
    let r = resolve(ships, cfg, &mut moo3_core::GameRng::new(5));
    assert!(r.ships[0].alive());
    assert!(r.ships[1..4].iter().any(|s| !s.alive()));
}

/// With the real install, a planet beaten in battle loses its bases and
/// nothing else, its owner holds each one against the victor, and a planet
/// that holds out keeps them.
#[test]
fn real_beaten_planets_lose_their_bases() {
    use moo3_core::{Fixed, ShipId};
    use moo3_sim::battle::{fight_battles, find_battles};
    use moo3_sim::diplomacy::{Relation, Stance};
    use moo3_sim::modifiers::Tag;
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let (me, them) = (s.empires[1].id, s.empires[2].id);
    s.diplomacy.relations = vec![Relation {
        empires: (me, them),
        stance: Stance::War,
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
    total_war(&mut s);
    let home = s.empires[2].home.unwrap();
    let h = home.0 as usize;
    let capital = s.galaxy.systems[h]
        .as_ref()
        .unwrap()
        .planets
        .iter()
        .position(|p| p.owner == Some(them))
        .unwrap();
    // Nothing of the defender's but its planets, one of them with a
    // missile base and a shield, against a made-up system ship.
    s.fleets.ships.retain(|x| x.star != home);
    let planet = &mut s.galaxy.systems[h].as_mut().unwrap().planets[capital];
    let bases = ["MisBase1", "PlnShd01", "BeamBase", "SpaceBas"].map(Tag::new);
    planet.buildings.retain(|b| !bases.contains(b));
    let others = planet.buildings.clone();
    planet.buildings.extend([bases[0], bases[1]]);
    let armed = planet.buildings.clone();
    let mut design = s.empires[1].designs[0].clone();
    design.kind = moo3_sim::fleet::HullKind::System;
    // A warship, which the missions count as strength.
    design.mission = 0;
    design.combat = Default::default();
    design.combat.defenses.hull = Fixed::from_int(30_000);
    design.combat.speed = Fixed::from_int(1500);
    s.empires[1].designs.push(design);
    let d = s.empires[1].designs.len() - 1;
    s.fleets.ships.push(moo3_sim::fleet::Ship {
        id: ShipId(1_000_000),
        owner: me,
        design: d as u16,
        star: home,
        task_force: None,
        gone: false,
        regroup: 0,
        settle: None,
        people: None,
        orbit: None,
    });
    let buildings = |s: &GameState| {
        s.galaxy.systems[h].as_ref().unwrap().planets[capital]
            .buildings
            .clone()
    };
    let held = |s: &GameState| {
        let r = s.diplomacy.relation(them, me).unwrap();
        r.side(them).unwrap().losses.hulls
    };
    let found = find_battles(&s);
    assert!(found.iter().any(|c| c.star == home));
    // Unarmed, the ship cannot beat the planet.
    let mut quiet = s.clone();
    fight_battles(&mut quiet, &found);
    assert_eq!((buildings(&quiet), held(&quiet)), (armed.clone(), 0));
    // With guns that beat any shield it does.
    let gun = moo3_sim::combat::Weapon {
        max_accuracy: Fixed::ONE,
        accuracy_start: Fixed::from_int(10_000),
        accuracy_end: Fixed::from_int(20_000),
        near_damage: Fixed::from_int(20_000),
        far_damage: Fixed::from_int(20_000),
        damage_start: Fixed::from_int(10_000),
        damage_end: Fixed::from_int(20_000),
        damage_delta: None,
        shots: 10,
        fire_delay: Fixed::ONE,
        shield_penetration: Fixed::ONE,
        armor_piercing: Fixed::ONE,
        visual: 0,
    };
    s.empires[1].designs[d].combat.mounts = vec![gun; 10];
    // A planet without a base is out of the battle from the start: with
    // nothing else of the defender's there, the ship wins at its first
    // look, and the shield stands.
    let mut bare = s.clone();
    let shielded = &mut bare.galaxy.systems[h].as_mut().unwrap().planets[capital].buildings;
    shielded.retain(|b| *b != bases[0]);
    let kept = shielded.clone();
    fight_battles(&mut bare, &found);
    assert_eq!((buildings(&bare), held(&bare)), (kept, 0));
    // One with a base keeps the battle on until it is beaten (`0x520e80`).
    fight_battles(&mut s, &found);
    assert_eq!((buildings(&s), held(&s)), (others, 2));
}

#[test]
fn real_bombardment_knocks_down_buildings() {
    use moo3_sim::modifiers::Tag;
    use moo3_sim::planet_buildings::{collateral, Leaves};
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let races = RaceRules::new(&g, 2);
    // The seats are military targets that a hit always destroys.
    let size = |t: &str, v: &str| {
        moo3_sim::planet_buildings::values(&races.research, Tag::new(t))
            .iter()
            .rev()
            .find(|e| e.tag == Tag::new(v))
            .map(|e| e.value.trunc())
    };
    assert!(size("ImpeSeat", "CollatSz").is_some(), "seats are targets");
    let config = GalaxyConfig {
        star_count: 30,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(races.clone()),
        ..GalaxyConfig::default()
    };
    let setups = vec![EmpireSetup {
        name: "E1".into(),
        controller: Controller::Ai,
        start: moo3_sim::StartPreference::Inner,
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let mut s = GameState::with_empires(7, &config, &setups);
    let home = s
        .galaxy
        .systems
        .iter_mut()
        .flatten()
        .flat_map(|sys| &mut sys.planets)
        .find(|p| p.owner == Some(moo3_core::EmpireId(1)))
        .expect("homeworld");
    let count = |p: &moo3_sim::system::Planet| {
        p.buildings.len()
            + p.body
                .regions
                .iter()
                .map(|r| {
                    r.buildings.len()
                        + r.area_buildings.iter().map(Vec::len).sum::<usize>()
                        + r.areas.0.iter().flatten().count()
                })
                .sum::<usize>()
    };
    let before = count(home);
    let mut rng = moo3_core::GameRng::new(5);
    let mut destroyed = 0;
    for _ in 0..20 {
        for i in 0..home.body.regions.len() {
            let research = &races.research;
            let leaves = Leaves::Seats;
            destroyed += collateral(research, home, i, 0, 500, leaves, &mut rng);
        }
    }
    assert!(destroyed > 0);
    assert_eq!(count(home) + destroyed as usize, before);
    eprintln!("bombardment destroyed {destroyed} of {before}");
}

/// With the terraforming technologies known, a homeworld whose climate is
/// set further from its race's ideal is moved back toward it by its
/// spending, a little each turn.
#[test]
fn real_terraforming_moves_a_planets_climate() {
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let races = RaceRules::new(&g, 2);
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(races.clone()),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let mut rng = moo3_core::GameRng::new(3);
    let rings = moo3_sim::terraform::tags::RINGS;
    for e in &mut s.empires {
        for (i, a) in races.research.applications.iter().enumerate() {
            if a.effects.iter().any(|m| m.tag == rings) {
                moo3_sim::projects::know(&races.research, &mut e.tech, i, 0, &mut rng);
            }
        }
    }
    // Move the first empire's homeworld 30 points hotter.
    let home = s.empires[0].home.unwrap();
    let owner = Some(moo3_core::EmpireId(0));
    fn planet(
        s: &mut GameState,
        home: moo3_core::StarId,
        owner: Option<moo3_core::EmpireId>,
    ) -> &mut moo3_sim::system::Planet {
        s.galaxy.systems[home.0 as usize]
            .as_mut()
            .unwrap()
            .planets
            .iter_mut()
            .find(|p| p.owner == owner)
            .unwrap()
    }
    let before = {
        let p = planet(&mut s, home, owner);
        p.body.temperature_index = p.body.temperature_index.saturating_add(30);
        p.body.temperature_index
    };
    let mut temps = Vec::new();
    for _ in 0..10 {
        let r = s.advance(&[]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        let p = planet(&mut s, home, owner);
        temps.push(moo3_sim::population::climate(&p.body)[0]);
    }
    eprintln!(
        "terraformed: {:?}",
        temps.iter().map(|t| t.to_f64()).collect::<Vec<_>>()
    );
    let last = *temps.last().unwrap();
    assert!(
        last < moo3_core::Fixed::from_int(i64::from(before)),
        "the climate moved"
    );
    assert!(
        temps.windows(2).all(|w| w[1] <= w[0]),
        "and keeps moving toward the ideal"
    );
}

/// Computer planets set their own spending shares (`0x64c910`): the
/// military gets its war footing's floor (at least 5% of what the planet
/// aims to spend), category 0 nothing, and the shares fit in the budget.
#[test]
fn real_computer_planets_split_their_spending() {
    use moo3_sim::spending::{CATEGORIES, DEFAULT_SHARES, MILITARY};
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let races = RaceRules::new(&g, 2);
    // The shipped bands: 0 to 10% of the budget in peace and prosperity.
    let mb = &races.military_build;
    assert_eq!(mb.mil_spending_floor[0], Fixed::ZERO);
    assert_eq!(mb.mil_spending_cap[0], Fixed::from_int(10));
    assert_eq!(mb.mil_spending_cap[4], Fixed::from_int(67));
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(races.clone()),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    for _ in 0..5 {
        s.advance_turn();
    }
    let mut seen = 0;
    for e in &s.empires {
        let home = e.home.unwrap();
        let sys = s.galaxy.systems[home.0 as usize].as_ref().unwrap();
        let hw = sys.planets.iter().find(|p| p.owner == Some(e.id)).unwrap();
        let shares = hw.budget.shares;
        assert_ne!(shares, DEFAULT_SHARES, "{}", e.name);
        assert_eq!(shares[0], 0);
        assert!(shares[MILITARY] > 0, "{shares:?}");
        let set: u32 = shares[..CATEGORIES - 1].iter().map(|&v| u32::from(v)).sum();
        assert!(set <= 1000, "{shares:?}");
        seen += 1;
    }
    // Both empires and the New Orions.
    assert_eq!(seen, 3);
}

/// The governor keeps to the original's limits on buildings: no second
/// copy of a planet building, and `System` and `Imperial` buildings only
/// on a system's main planet and the capital (`0x666020`).
#[test]
fn real_governor_keeps_one_of_each_planet_building() {
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let races = RaceRules::new(&g, 2);
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(races.clone()),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(7, &config, &setups);
    for _ in 0..60 {
        s.advance_turn();
    }
    for system in s.galaxy.systems.iter().flatten() {
        for p in system.planets.iter().filter(|p| p.owner.is_some()) {
            let mut seen = std::collections::BTreeSet::new();
            for &b in &p.buildings {
                assert!(seen.insert(b), "a second {b:?}");
            }
            for item in &p.planet_queue {
                if let Some((id, _)) = item.building {
                    assert!(!p.buildings.contains(&id), "{id:?} queued again");
                }
            }
        }
    }
}

/// On the shipped tables: empires take forced labourers from their
/// planets, and no area holds more than its people could fill.
#[test]
fn real_empires_put_forced_labourers_to_work() {
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    assert!(g.labour.expire_chance > Fixed::ZERO);
    assert_eq!(g.labour.emancipated_population, 0);
    let designs = install.ship_designs().unwrap();
    let races = RaceRules::new(&g, 2);
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(races.clone()),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(7, &config, &setups);
    for _ in 0..30 {
        s.advance_turn();
    }
    let mut working = 0;
    for p in s.galaxy.systems.iter().flatten().flat_map(|s| &s.planets) {
        for r in &p.body.regions {
            for (slot, list) in r.labourers.iter().enumerate() {
                if !list.is_empty() {
                    assert!(slot < 2 && r.areas.0[slot].is_some());
                }
                working += list.len();
            }
        }
    }
    let pooled: usize = s.empires.iter().map(|e| e.labourers.len()).sum();
    eprintln!("labourers in areas {working}, with the empires {pooled}");
    assert!(working + pooled > 0);
    // The empires' own labourers made money this turn, and the next
    // turn pays it into the treasury.
    for e in &s.empires {
        assert_eq!(
            e.labour_income,
            moo3_sim::labour::economy_income(&e.labourers)
        );
    }
    let i = 1;
    let before = s.empires[i].treasury;
    s.empires[i].labourers = vec![
        moo3_sim::labour::Labourer {
            kind: 5,
            race: 0,
            species: 0
        };
        3
    ];
    let mut with = s.clone();
    let mut without = s.clone();
    without.empires[i].labourers.clear();
    with.advance_turn();
    without.advance_turn();
    assert!(with.empires[i].labour_income >= 20, "{before}");
    assert_eq!(without.empires[i].labour_income, 0);
}

/// Changing government (order 1) puts `GovChange` unrest on the empire
/// for five turns, more when the new government is in another series;
/// the oppression orders set their values, within 0 to 10.
#[test]
fn real_government_change_unrest_lasts_five_turns() {
    use moo3_sim::modifiers::Tag;
    use moo3_sim::{
        Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let t = &g.government;
    assert_eq!(t.government_change.len(), 2);
    assert!(t.government_change.iter().all(|r| r.len() == 5));
    let config = GalaxyConfig {
        star_count: 30,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = [Controller::Human, Controller::Ai]
        .into_iter()
        .enumerate()
        .map(|(i, controller)| EmpireSetup {
            name: format!("E{i}"),
            controller,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(3, &config, &setups);
    let me = s.empires[1].id;
    let unrest = |s: &GameState| -> Fixed {
        s.empires[1]
            .government_effects
            .iter()
            .filter(|e| e.tag == Tag::new("MdUnrest"))
            .fold(Fixed::ZERO, |a, e| a + e.value)
    };
    s.advance(&[]);
    let old = s.empires[1].government;
    // A government in another series.
    let new = if old >= 5 { 1 } else { 6 };
    let o = CommandBuffer {
        issuer: Issuer::Empire(me),
        turn: s.turn,
        commands: vec![
            Command::SetGovernment { government: new },
            Command::SetOppression { level: 3 },
            Command::SetSlaveOppression { level: 11 },
            Command::SetEmpireTax { rate: 125 },
            Command::SetSystemTax { rate: 1001 },
            Command::SetSpendingPolicy { policy: 2 },
            Command::SetSpendingPolicy { policy: 3 },
        ],
    };
    let r = s.advance(&[o]);
    let mine: Vec<_> = r
        .rejected
        .iter()
        .filter(|x| x.issuer == Issuer::Empire(me))
        .collect();
    assert_eq!(mine.len(), 3, "{mine:?}");
    assert_eq!(s.empires[1].government, new, "{mine:?}");
    assert_eq!(s.empires[1].oppression, 3);
    // The finance screen's orders: the empire's tax and spending policy.
    assert_eq!(s.empires[1].taxes.empire, Fixed::from_int(1).div_int(8));
    assert_eq!(s.empires[1].spending_policy, 2);
    assert!(s.empires[1].other_series);
    let mut seen = Vec::new();
    seen.push(unrest(&s));
    for _ in 0..5 {
        s.advance(&[]);
        seen.push(unrest(&s));
    }
    let calm_new = seen[5];
    let extra: Vec<Fixed> = seen.iter().map(|&u| u - calm_new).collect();
    let f = Fixed::from_int;
    assert_eq!(extra, vec![f(30), f(25), f(20), f(15), f(8), f(0)]);
}

/// The budget tab's sliders (order 60): the finance adviser sets them
/// when the person's turn opens; a share the person sets fixes the item's
/// cost from what the empire can spend, the cost comes off the treasury,
/// and additional research buys research points.
#[test]
fn real_budget_items() {
    use moo3_sim::{
        Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    // `MoneyTransferInefficiency`: four items, each a share below 1.
    assert_eq!(g.government.transfer_loss.len(), 4);
    assert!(g
        .government
        .transfer_loss
        .iter()
        .all(|&l| l > Fixed::ZERO && l < Fixed::ONE));
    let config = GalaxyConfig {
        star_count: 30,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = [Controller::Human, Controller::Ai]
        .into_iter()
        .enumerate()
        .map(|(i, controller)| EmpireSetup {
            name: format!("E{i}"),
            controller,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(3, &config, &setups);
    for _ in 0..3 {
        s.advance(&[]);
    }
    let human = s
        .empires
        .iter()
        .position(|e| e.controller == Controller::Human)
        .unwrap();
    let me = s.empires[human].id;
    let e = &s.empires[human];
    // The adviser has spent on grants and research.
    assert_ne!(e.budget_shares, moo3_sim::empire::START_SHARES);
    assert!(e.budget_items.iter().all(|&x| x >= 0));
    assert!(
        e.budget_items[0] > 0 && e.budget_items[2] > 0,
        "{:?}",
        e.budget_items
    );
    let advised = e.budget_items;
    let gross: i64 = s
        .galaxy
        .systems
        .iter()
        .flatten()
        .flat_map(|x| &x.planets)
        .filter(|p| p.owner == Some(me))
        .map(|p| p.economy.gross_product)
        .sum();
    let intelligence = s.spies.office(me).map_or(0, |o| o.budget);
    let available =
        moo3_sim::empire::budget_available(e.ledger.taxes, gross, e.treasury, intelligence);
    assert!(available > 0, "{available}");
    let order = |commands| CommandBuffer {
        issuer: Issuer::Empire(me),
        turn: s.turn,
        commands,
    };
    let o = order(vec![
        Command::SetBudgetShare {
            item: 2,
            share: 400,
        },
        Command::SetBudgetShare { item: 4, share: 1 },
        Command::SetBudgetShare {
            item: 1,
            share: 1001,
        },
    ]);
    let mut without = s.clone();
    without.advance(&[]);
    let r = s.advance(&[o]);
    let mine = r
        .rejected
        .iter()
        .filter(|x| x.issuer == Issuer::Empire(me))
        .count();
    assert_eq!(mine, 2, "{:?}", r.rejected);
    let e = &s.empires[human];
    let cost = moo3_sim::empire::budget_amount(400, available);
    assert!(cost > advised[2], "{cost} {advised:?}");
    // The cost is paid in place of the adviser's; everything else that
    // turn is the same.
    assert_eq!(
        e.treasury,
        without.empires[human].treasury - (cost - advised[2])
    );
    assert!(e.research > without.empires[human].research);
}

/// When an empire loses its capital, the capital check at the end of the
/// turn makes another of its planets the capital.
#[test]
fn real_capital_moves_when_lost() {
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 30,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = [Controller::Human, Controller::Human]
        .into_iter()
        .enumerate()
        .map(|(i, controller)| EmpireSetup {
            name: format!("E{i}"),
            controller,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(3, &config, &setups);
    let (me, other) = (s.empires[1].id, s.empires[2].id);
    let home = s.empires[1].home.unwrap();
    let orbit = s.empires[1].capital.unwrap();
    // Give the empire a planet with people elsewhere.
    let (star, target) = s
        .galaxy
        .systems
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != home.0 as usize)
        .find_map(|(i, sys)| {
            let sys = sys.as_ref()?;
            let p = sys
                .planets
                .iter()
                .find(|p| p.owner.is_none() && p.body.regions.len() >= 3)?;
            sys.planets
                .iter()
                .all(|q| q.owner.is_none())
                .then_some((i, p.orbit))
        })
        .unwrap();
    {
        let sys = s.galaxy.systems[star].as_mut().unwrap();
        let p = sys.planets.iter_mut().find(|p| p.orbit == target).unwrap();
        p.owner = Some(me);
        for r in &mut p.body.regions {
            r.population = Fixed::from_int(4);
        }
    }
    s.advance(&[]);
    assert_eq!(s.empires[1].home, Some(home));
    // The homeworld is taken.
    {
        let sys = s.galaxy.systems[home.0 as usize].as_mut().unwrap();
        let p = sys.planets.iter_mut().find(|p| p.orbit == orbit).unwrap();
        p.owner = Some(other);
    }
    s.advance(&[]);
    assert!(s.empires[1].alive);
    assert_eq!(s.empires[1].home, Some(moo3_core::StarId(star as u32)));
    assert_eq!(s.empires[1].capital, Some(target));
}

/// A computer empire keeps its oppression at what its species expects
/// under its government (`0x61e300`).
#[test]
fn real_computer_empires_set_expected_oppression() {
    use moo3_sim::{Command, Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 30,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = [Controller::Ai, Controller::Ai]
        .into_iter()
        .enumerate()
        .map(|(i, controller)| EmpireSetup {
            name: format!("E{i}"),
            controller,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let me = s.empires[1].id;
    let expected = s.empires[1].oppression;
    assert!(moo3_sim::military_ai::oppression(&s, me).is_none());
    s.empires[1].oppression = expected + 3;
    assert_eq!(
        moo3_sim::military_ai::oppression(&s, me),
        Some(Command::SetOppression {
            level: u8::try_from(expected.clamp(0, 10)).unwrap()
        })
    );
    assert!(moo3_sim::ai::orders(&s, me)
        .iter()
        .any(|c| matches!(c, Command::SetOppression { .. })));
}

/// A conquered planet is recorded as a war loss for its old owner: one
/// planet and its value (`0x6a2c40` → `0x5bed00`).
#[test]
fn real_conquest_records_the_planets_value() {
    use moo3_sim::ground::{unit, Trooper, UnitRows};
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let elite = Trooper {
        rows: UnitRows {
            kind: unit::BATTLEOID,
            level: 5,
            ..Default::default()
        },
        ..Default::default()
    };
    let (mut s, tf, _, target, orbit) = invasion_setup(vec![elite; 40]);
    std::sync::Arc::make_mut(s.races.as_mut().unwrap()).ground = g.ground.clone();
    let (me, them) = (s.empires[1].id, s.empires[2].id);
    // A third empire's force, listed first, looks on.
    let third = s.empires[0].id;
    lay_troops(&mut s, (target, orbit), &[("Onlookers", third, 2)]);
    // It has a seat in every region.
    let seat = moo3_sim::planet_buildings::SYSTEM_SEAT;
    let system = s.galaxy.systems[target.0 as usize].as_mut().unwrap();
    let planet = system.planets.iter_mut().find(|p| p.orbit == orbit);
    for r in &mut planet.unwrap().body.regions {
        r.areas.0[0] = Some(moo3_sim::economy::AreaKind::Government);
        r.area_buildings[0].push(seat);
    }
    let mut broken = Vec::new();
    let party = |id| moo3_sim::diplomacy::Party {
        id,
        species: 0,
        government: 0,
        no_slaves: false,
        mods: Default::default(),
        gross_product: 0,
        research: 0,
        taxes: 0,
        series: 0,
        member: false,
        stars: Default::default(),
    };
    if s.diplomacy.relation(me, them).is_none() {
        moo3_sim::diplomacy::establish(
            &mut s.diplomacy,
            &Default::default(),
            &party(me),
            &party(them),
            1,
        );
    }
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::LandTroops {
        task_force: tf,
        star: target,
        orbit,
    });
    let r = s.advance(&[b]);
    assert!(r.rejected.is_empty());
    broken.extend(disbands(&r.reports));
    for _ in 0..5 {
        let owner = s.galaxy.systems[target.0 as usize]
            .as_ref()
            .unwrap()
            .planets
            .iter()
            .find(|p| p.orbit == orbit)
            .unwrap()
            .owner;
        if owner == Some(me) {
            break;
        }
        broken.extend(disbands(&s.advance_turn().reports));
    }
    // It breaks up as the planet falls (`0x6a2c40` with the conqueror for
    // heir); the conqueror's own stay.
    let onlookers = ("Onlookers".to_string(), third, 2);
    assert_eq!(broken.iter().filter(|f| **f == onlookers).count(), 1);
    let left = troops_on(&s, (target, orbit));
    assert!(!left.is_empty() && left.iter().all(|f| f.empire == me));
    let losses = s
        .diplomacy
        .relation(me, them)
        .unwrap()
        .side(them)
        .unwrap()
        .losses;
    assert_eq!(losses.planets, 1);
    assert!(losses.planet_value > 0, "{losses:?}");
    // So are the militia that fell.
    assert!(losses.hulls > 0, "{losses:?}");
    // Its people are still the old owner's, unless both are one people.
    let races = s.races.clone().unwrap();
    let people = |i: usize| {
        let info = races.race_for(s.empires[i].id, s.empires[i].race).unwrap();
        moo3_sim::system::People {
            species: info.race.species as u8,
            race: info.people_race.unwrap(),
        }
    };
    let (mine, theirs) = (people(1), people(2));
    let system = s.galaxy.systems[target.0 as usize].as_ref().unwrap();
    let planet = system.planets.iter().find(|p| p.orbit == orbit).unwrap();
    // The conqueror gets no seat of government (`0x6a2eb0`).
    assert!(!moo3_sim::planet_buildings::has(planet, seat));
    let mut settled = planet
        .body
        .regions
        .iter()
        .filter(|r| r.population > Fixed::ZERO);
    let expect = (mine != theirs).then_some(theirs);
    assert!(settled.any(|r| r.people == expect), "{mine:?} {theirs:?}");
}

/// The real name lists give every playable race a first name, and every
/// race but the Meklar and Cynoids a last name.
#[test]
fn real_leader_names_for_every_race() {
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let rules = install.rules().unwrap().game_rules().unwrap();
    let names = moo3_sim::names::NameRules::learn(&install.leader_names().unwrap());
    let mut rng = moo3_core::GameRng::new(11);
    for race in rules.races.iter().filter(|r| r.ui_species.is_some()) {
        let n = names.leader(race.species, race.race, &mut rng);
        assert!(!n.first.trim().is_empty(), "{}: {n:?}", race.name);
        assert_eq!(
            n.last.trim().is_empty(),
            race.species == 3,
            "{}: {n:?}",
            race.name
        );
        assert!(!n.title.is_empty() && n.nickname.starts_with('"'));
    }
}

#[test]
fn turns_until_a_treasury_runs_dry() {
    use moo3_sim::empire::{turns_until_broke, Dry};
    assert_eq!(turns_until_broke(10, 10, 100, 0), Dry::Never);
    // 2 x 100 + 50 to draw on, 30 short a turn: 250 / 30 rounded up.
    assert_eq!(turns_until_broke(40, 10, 100, 50), Dry::In(9));
    assert_eq!(turns_until_broke(40, 10, 0, 0), Dry::In(0));
    // A debt the gross product cannot cover: 0 at once.
    assert_eq!(turns_until_broke(40, 10, 100, -101), Dry::Already);
    assert_eq!(turns_until_broke(40, 10, 100, -100), Dry::In(4));
}

/// Three of the original's own games that ended in bankruptcy (Human, Hard,
/// eight computers, no orders): expenses, income, gross product and
/// treasury from its saves of the last three turns. Each fell as the turn of
/// its last line ended, the first where the debt passes the gross product
/// (`docs/plans/bankruptcies.md`).
#[test]
fn the_originals_bankrupt_empires_run_dry_on_the_same_turn() {
    use moo3_sim::empire::{turns_until_broke, Dry};
    let games = [
        [(9, 3, 33, -10), (10, 3, 25, -16), (10, 2, 20, -24)],
        [(10, 4, 38, -9), (11, 3, 31, -16), (11, 2, 24, -25)],
        [(12, 3, 37, -12), (13, 2, 23, -22), (14, 1, 17, -34)],
    ];
    for game in games {
        let dry = game.map(|(e, i, g, t)| turns_until_broke(e, i, g, t));
        assert!(
            matches!(dry, [Dry::In(_), Dry::In(_), Dry::Already]),
            "{dry:?}"
        );
    }
}

fn two_races() -> moo3_sim::GameState {
    some_races(2)
}

fn some_races(n: u8) -> moo3_sim::GameState {
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let setups: Vec<_> = (0..n)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: i % 2,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    GameState::with_empires(6, &fleet_config(), &setups)
}

fn home_planet(s: &moo3_sim::GameState, i: usize) -> (moo3_core::StarId, u8) {
    let e = &s.empires[i];
    (e.home.unwrap(), e.capital.unwrap())
}

#[test]
fn a_planet_that_breaks_away_founds_an_empire_with_what_its_old_one_knew() {
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    let parent = s.empires[1].id;
    let count = s.empires.len();
    let to = s
        .break_away(star, orbit, moo3_sim::breakaway::reason::REVOLT)
        .expect("a slot is free");
    assert_eq!(to.0 as usize, count, "the next slot");
    let e = s.empires.last().unwrap();
    let p = &s.empires[1];
    assert_eq!(e.controller, moo3_sim::Controller::Ai);
    assert_eq!(e.race, p.race);
    let mut known = p.tech.clone();
    known.effects = Default::default();
    assert_eq!(e.tech, known, "what it knew, without what it gives");
    assert_eq!(e.designs, p.designs);
    assert_eq!((e.home, e.capital), (Some(star), Some(orbit)));
    assert_eq!(p.capital, None, "the old capital is gone");
    for st in 0..s.galaxy.stars.len() {
        let st = moo3_core::StarId(st as u32);
        if s.fog.is_explored(parent, st) {
            assert!(s.fog.is_explored(to, st));
        }
    }
    let planet = s.galaxy.systems[star.0 as usize]
        .as_ref()
        .unwrap()
        .planets
        .iter()
        .find(|pl| pl.orbit == orbit)
        .unwrap();
    assert_eq!(planet.owner, Some(to));
    // A second planet of the old empire nearby joins the new one, which
    // is of its race, rather than founding another.
    let other = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
    let other = other.planets.iter().find(|pl| pl.orbit != orbit).unwrap();
    let other = other.orbit;
    let mut near = s.clone();
    settle(&mut near, (star, other), parent);
    assert_eq!(
        moo3_sim::breakaway::heir(&near, star, other, parent),
        Some(to)
    );
    // The game goes on with the new empire in it.
    s.advance_turn();
    assert!(s.empires[to.0 as usize].alive);
}

/// Gives a planet with regions to an empire, whose own people live there.
fn settle(
    s: &mut moo3_sim::GameState,
    (star, orbit): (moo3_core::StarId, u8),
    to: moo3_core::EmpireId,
) {
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let home = system.planets.iter().find(|p| !p.body.regions.is_empty());
    let region = home.unwrap().body.regions[0].clone();
    let p = system
        .planets
        .iter_mut()
        .find(|p| p.orbit == orbit)
        .unwrap();
    p.owner = Some(to);
    p.body.regions = vec![region];
    let r = &mut p.body.regions[0];
    (r.population, r.people, r.holder) = (Fixed::from_int(3), None, None);
}

/// Two empires that start with one race are two peoples (`0x6cb3a0`): a
/// planet that breaks away does not join the other, though it is right
/// beside it. It joins the empire of whoever lives there (`0x69d5b0`).
#[test]
fn a_rebel_planet_joins_its_own_people_and_not_its_race() {
    use moo3_sim::breakaway::{heir, reason};
    use moo3_sim::PastRules;
    let mut s = some_races(4);
    // Empires 1 and 3 are of one race.
    let (mine, twin) = (s.empires[1].id, s.empires[3].id);
    assert_eq!(s.empires[1].race, s.empires[3].race);
    let own = |s: &moo3_sim::GameState, e: moo3_core::EmpireId| {
        let race = s.empires[e.0 as usize].race;
        let races = s.races.as_ref().unwrap();
        moo3_sim::migration::people_of(&races.race_for(e, race).unwrap())
    };
    let (a, b) = (own(&s, mine), own(&s, twin));
    assert_eq!((a.species, a.race, b.race), (b.species, 5, 7));
    let races = s.races.clone().unwrap();
    assert_eq!(races.people(a).unwrap().race, races.people(b).unwrap().race);

    let (star, orbit) = home_planet(&s, 1);
    let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
    let beside = system.planets.iter().find(|p| p.orbit != orbit).unwrap();
    let beside = beside.orbit;
    settle(&mut s, (star, beside), twin);
    assert_eq!(heir(&s, star, orbit, mine), None);
    let mut alone = s.clone();
    let to = alone.break_away(star, orbit, reason::REVOLT).unwrap();
    assert_ne!(to, twin);
    // The new empire is of the old one's people still.
    assert_eq!(alone.empires[to.0 as usize].kin, mine);
    assert_eq!(own(&alone, to), a);

    // The twin's planet taken by this empire goes back to the twin, for its
    // people do, and with none of them near founds an empire of theirs.
    let planet = |s: &mut moo3_sim::GameState, o: u8, f: &dyn Fn(&mut moo3_sim::system::Planet)| {
        let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
        f(system.planets.iter_mut().find(|p| p.orbit == o).unwrap());
    };
    let mut taken = s.clone();
    planet(&mut taken, orbit, &|p| {
        p.body.regions.iter_mut().for_each(|r| r.people = Some(b));
    });
    assert_eq!(heir(&taken, star, orbit, mine), Some(twin));
    planet(&mut taken, beside, &|p| p.owner = None);
    let to = taken.break_away(star, orbit, reason::REVOLT).unwrap();
    assert_eq!(
        (taken.empires[to.0 as usize].kin, own(&taken, to)),
        (twin, b)
    );

    // The game goes on, and comes back whole from a stored state.
    alone.advance_turn();
    let bytes = alone.to_snapshot().unwrap();
    assert_eq!(
        moo3_sim::GameState::from_snapshot(&bytes, &s).unwrap(),
        alone
    );

    // A turn by the rule until protocol 44 names both peoples alike, and the
    // next one by today's tells them apart again.
    let past = PastRules {
        peoples_by_race: true,
        ..PastRules::default()
    };
    s.advance_by(&[], past);
    assert_eq!(own(&s, mine), own(&s, twin));
    assert_eq!(own(&s, mine).race, races.people(a).unwrap().race.race as u8);
    let bytes = s.to_snapshot().unwrap();
    let again = moo3_sim::GameState::from_snapshot(&bytes, &alone).unwrap();
    assert_eq!(own(&again, mine), own(&again, twin));
    s.advance_turn();
    assert_eq!((own(&s, mine), own(&s, twin)), (a, b));
}

/// A planet's moons help its mines by what most of its people make of them
/// (planet slot 170), not its owner's race, and the upkeep a planet keeps for
/// clearing its specials goes by the grants it got alone, as its taxes are
/// not there yet. Until network protocol 47 neither was so.
#[test]
fn most_of_a_planets_people_work_its_moons_and_clearing_waits_for_taxes() {
    use moo3_sim::modifiers::Tag;
    use moo3_sim::specials::{outreach, Class, Extra, Special};
    use moo3_sim::PastRules;
    let mut all = PastRules::ALL.into_iter();
    let past = all.find(|p| p.before_prompt_footing).unwrap();
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    let mut rules = (**s.races.as_ref().unwrap()).clone();
    let guest = moo3_sim::system::People {
        species: 1,
        race: 0,
    };
    let mut like = rules.habitability[0].clone();
    like.species = 1;
    rules.habitability.push(like);
    rules.population.preferred_gravity[1] = 4;
    s.races = Some(std::sync::Arc::new(rules));
    let p = planet_at(&mut s, star, orbit);
    let mut moon = p.body.clone();
    p.body.regions[0].areas.0[0] = Some(moo3_sim::economy::AreaKind::Mine);
    p.body.minerals = 0;
    (moon.minerals, moon.gravity) = (5, p.body.gravity);
    moon.regions.iter_mut().for_each(|r| r.terrain = 2);
    p.moons = vec![moon];
    let mines = |s: &moo3_sim::GameState, rules| {
        let mut s = s.clone();
        s.advance_by(&[], rules);
        planet_at(&mut s, star, orbit).economy.minerals
    };
    let today = PastRules::default();
    assert_eq!(mines(&s, today), mines(&s, past));
    let mut held = s.clone();
    let p = planet_at(&mut held, star, orbit);
    p.body
        .regions
        .iter_mut()
        .for_each(|r| r.people = Some(guest));
    assert_ne!(mines(&held, today), mines(&held, past));

    let p = planet_at(&mut s, star, orbit);
    (p.budget.income, p.budget.granted) = (400, 60);
    p.specials = vec![Special {
        class: Class::Terraform,
        name: Tag::new("spGas"),
        description: Tag::new("spGasD"),
        guard: 0,
        durable: 100,
        outreach: outreach::PLANET,
        effect: Vec::new(),
        discover: Vec::new(),
        flags: [1, 0],
        extra: Extra::Terraform {
            elim_cost: 5000,
            military: false,
        },
    }];
    let kept = |rules| {
        let mut s = s.clone();
        s.advance_by(&[], rules);
        planet_at(&mut s, star, orbit).budget.upkeep[4]
    };
    assert_eq!((kept(today), kept(past)), (3, 23));
}

/// A computer empire's war footing counts the border policies it has just
/// ordered (`0x61e300` runs once they are carried out), and only the planet
/// it came to have last has its research counted as bought (empire slot 51).
/// Until network protocol 47 the footing followed a turn late, and the last
/// planet was the one farthest out in the newest system.
#[test]
fn the_war_footing_and_research_room_go_by_what_stands_now() {
    use moo3_sim::diplomacy::Stance;
    use moo3_sim::{Command, PastRules};
    let mut s = two_races();
    let (me, foe) = (s.empires[1].id, s.empires[2].id);
    let mut rules = (**s.races.as_ref().unwrap()).clone();
    rules.military_build.border_policy = [1, 1, 1, 2];
    rules.military_build.border_shift = [1000, -5000, -5000];
    rules.dea.overdrive_research = vec![vec![Fixed::ONE]; 8];
    s.races = Some(std::sync::Arc::new(rules));
    s.empires[1].war_footing = 1;
    for other in [moo3_core::EmpireId(0), foe] {
        let Some(r) = s.diplomacy.relation_mut(me, other) else {
            continue;
        };
        let war = other == foe;
        r.stance = if war { Stance::War } else { r.stance };
        let stance = r.stance.code() as i8;
        let side = r.side_mut(me).unwrap();
        side.seen_stance = if war { 1 } else { stance };
        side.border_policy = 1;
    }
    let orders = |s: &moo3_sim::GameState| moo3_sim::ai::orders(s, me);
    let policy = Command::SetBorderPolicy {
        empire: foe,
        policy: 2,
    };
    let footing = Command::SetWarFooting { level: 2 };
    assert!(orders(&s).contains(&policy) && orders(&s).contains(&footing));
    let after = |rules| {
        let mut s = s.clone();
        s.advance_by(&[], rules);
        let side = s.diplomacy.relation(me, foe).and_then(|r| r.side(me));
        (side.unwrap().border_policy, s.empires[1].war_footing)
    };
    let mut all = PastRules::ALL.into_iter();
    let past = all.find(|p| p.before_prompt_footing).unwrap();
    let today = PastRules::default();
    assert_eq!((after(today), after(past)), ((2, 2), (2, 1)));

    let (star, orbit) = home_planet(&s, 1);
    let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
    let second = system.planets.iter().find(|p| p.orbit != orbit).unwrap();
    let second = second.orbit;
    settle(&mut s, (star, second), me);
    let mut room = |last: u8| {
        let first = if last == orbit { second } else { orbit };
        for o in [orbit, second] {
            let p = planet_at(&mut s, star, o);
            p.economy.research = moo3_core::Fixed::from_int(10);
            p.economy.gross_product = 1000;
            p.budget.shares = [0; moo3_sim::spending::CATEGORIES];
        }
        // Only the home planet spends on research.
        let p = planet_at(&mut s, star, orbit);
        p.budget.shares[moo3_sim::spending::RESEARCH] = 1000;
        p.budget.balance = 1000;
        s.empires[1].systems = vec![star];
        s.empires[1].holdings = vec![(star.0, vec![first, last])];
        let input = moo3_sim::finance_ai::input(&s, me, true, &[]);
        input.unwrap().research_room
    };
    assert_eq!((room(second), room(orbit)), (20, 10));
}

/// Puts forces of recruits on a planet, in place of those there: each a
/// name, an empire and a number of units.
fn lay_troops(
    s: &mut moo3_sim::GameState,
    (star, orbit): (moo3_core::StarId, u8),
    forces: &[(&str, moo3_core::EmpireId, usize)],
) {
    use moo3_sim::ground::{GroundForce, Trooper};
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let planet = system.planets.iter_mut().find(|p| p.orbit == orbit);
    planet.unwrap().troops = forces
        .iter()
        .map(|&(name, empire, units)| GroundForce {
            empire,
            units: vec![Trooper::default(); units],
            breaking: false,
            kind: 0,
            formed: None,
            fought: false,
            name: name.into(),
        })
        .collect();
}

fn troops_on(
    s: &moo3_sim::GameState,
    (star, orbit): (moo3_core::StarId, u8),
) -> Vec<moo3_sim::ground::GroundForce> {
    let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
    let planet = system.planets.iter().find(|p| p.orbit == orbit);
    planet.unwrap().troops.clone()
}

/// The ground forces told to be broken up: name, empire and units.
fn disbands(reports: &[moo3_sim::reports::Report]) -> Vec<(String, moo3_core::EmpireId, i64)> {
    use moo3_sim::reports::{kind, Value};
    let told = reports
        .iter()
        .filter(|r| r.kind == kind::GROUND_FORCE_DISBAND);
    told.map(|r| match (&r.value2, &r.value3) {
        (Some(Value::Text(name)), Some(Value::Number(n))) => (name.clone(), r.empire, *n),
        other => panic!("{other:?}"),
    })
    .collect()
}

/// A planet that leaves its owner, whatever the reason, breaks up every
/// force on it but its heir's, in the order they stand there (`0x6a2c40`).
/// A gift names no heir, so the taker's own go too.
#[test]
fn forces_on_a_planet_that_leaves_its_owner_break_up() {
    use moo3_sim::breakaway::reason;
    let mut s = two_races();
    let at = home_planet(&s, 1);
    let (star, orbit) = at;
    let (other, owner) = (s.empires[0].id, s.empires[1].id);
    lay_troops(
        &mut s,
        at,
        &[("A", owner, 2), ("B", other, 3), ("C", owner, 1)],
    );
    s.reports.clear();
    let count =
        |s: &moo3_sim::GameState, i: usize| s.empires[i].troop_pool.iter().flatten().count();
    let pools = [count(&s, 0), count(&s, 1)];
    let all = [
        ("A".to_string(), owner, 2),
        ("B".to_string(), other, 3),
        ("C".to_string(), owner, 1),
    ];
    let gone = |s: &moo3_sim::GameState, how: &str| {
        assert!(troops_on(s, at).is_empty(), "{how}");
        assert_eq!(disbands(&s.reports), all, "{how}");
        assert_eq!(
            [count(s, 0), count(s, 1)],
            [pools[0] + 3, pools[1] + 3],
            "{how}"
        );
        for i in [0, 1] {
            let pool = s.empires[i].troop_pool.iter().flatten();
            assert_eq!(pool.filter(|u| u.regroup == 5).count(), 3, "{how}");
        }
    };
    let mut given = s.clone();
    assert!(given.hand_over(star, orbit, owner, other));
    gone(&given, "given away");
    for why in [reason::CONQUERED, reason::REVOLT, reason::DEPOPULATED] {
        let mut empty = s.clone();
        empty.abandon(star, orbit, why);
        gone(&empty, "lost to no one");
    }
    let mut free = s.clone();
    assert!(free.break_away(star, orbit, reason::REVOLT).is_some());
    gone(&free, "founds an empire");

    // It joins the other empire, now of its race and with a planet beside
    // it: that one's force stays.
    s.empires[0].race = s.empires[1].race;
    s.empires[0].kin = s.empires[1].id;
    s.name_peoples();
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let beside = system.planets.iter_mut().find(|p| p.orbit != orbit);
    beside.unwrap().owner = Some(other);
    assert_eq!(s.break_away(star, orbit, reason::REVOLT), Some(other));
    let left = troops_on(&s, at);
    assert_eq!(left.len(), 1);
    assert_eq!((left[0].name.as_str(), left[0].units.len()), ("B", 3));
    assert_eq!(disbands(&s.reports), [all[0].clone(), all[2].clone()]);
    assert_eq!([count(&s, 0), count(&s, 1)], [pools[0], pools[1] + 3]);
}

/// A seat of government never changes hands: those on the regions a planet's
/// owner holds are destroyed as it leaves, whatever the reason
/// (`0x6a2eb0`). A region another empire took keeps what it has, and so do
/// the other buildings and what stands in the third slot.
#[test]
fn a_planet_that_leaves_its_owner_loses_its_seats() {
    use moo3_sim::breakaway::reason;
    use moo3_sim::economy::AreaKind;
    use moo3_sim::modifiers::Tag;
    use moo3_sim::planet_buildings::{IMPERIAL_SEAT, SYSTEM_SEAT};
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    let (other, owner) = (s.empires[0].id, s.empires[1].id);
    let shop = Tag::new("Shop");
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let planet = system.planets.iter_mut().find(|p| p.orbit == orbit);
    let regions = &mut planet.unwrap().body.regions;
    assert!(regions.len() > 1);
    let all = vec![SYSTEM_SEAT, shop, IMPERIAL_SEAT];
    for r in regions.iter_mut() {
        r.areas.0[..2].fill(Some(AreaKind::Government));
        r.area_buildings = [all.clone(), all.clone(), all.clone()];
    }
    regions[1].holder = Some(other);
    let left = |s: &moo3_sim::GameState, how: &str| {
        let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
        let planet = system.planets.iter().find(|p| p.orbit == orbit);
        for (i, r) in planet.unwrap().body.regions.iter().enumerate() {
            let general = if i == 1 { all.clone() } else { vec![shop] };
            let expect = [general.clone(), general, all.clone()];
            assert_eq!(r.area_buildings, expect, "{how}, region {i}");
        }
    };
    for why in [reason::CONQUERED, reason::REVOLT, reason::DEPOPULATED] {
        let mut empty = s.clone();
        empty.abandon(star, orbit, why);
        left(&empty, "lost to no one");
    }
    let mut free = s.clone();
    assert!(free.break_away(star, orbit, reason::REVOLT).is_some());
    left(&free, "founds an empire");
    assert!(s.hand_over(star, orbit, owner, other));
    left(&s, "given away");
}

/// A planet that leaves its owner has its queues emptied item by item
/// (`0x6a2c40`), so the place of an area queued there is open again, with its
/// kind and region. A place marked queued with no item stays as it is.
#[test]
fn a_planet_that_leaves_its_owner_opens_its_queued_places() {
    use moo3_sim::breakaway::reason;
    use moo3_sim::zoning::{Zone, BUILT, OPEN, QUEUED};
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    let (other, owner) = (s.empires[0].id, s.empires[1].id);
    let place = |kind, region, state| Zone {
        kind,
        asked: false,
        state,
        region,
    };
    let area = |design, region| moo3_sim::shipyard::BuildItem {
        design,
        count: 1,
        cost: 100,
        min_turns: 2,
        turns: 0,
        progress: 0,
        building: None,
        troop: false,
        governor: true,
        region: Some(region),
        scrap: false,
    };
    let p = planet_at(&mut s, star, orbit);
    assert!(p.body.regions.len() > 1);
    p.zones = vec![place(3, 0, BUILT), place(2, 1, QUEUED), place(5, 1, QUEUED)];
    p.improvement_queue = vec![area(2, 1)];
    let check = |s: &mut moo3_sim::GameState| {
        let p = planet_at(s, star, orbit);
        assert!(p.improvement_queue.is_empty());
        assert_eq!(
            p.zones[..3],
            [place(3, 0, BUILT), place(2, 1, OPEN), place(5, 1, QUEUED)]
        );
    };
    let mut free = s.clone();
    assert!(free.break_away(star, orbit, reason::REVOLT).is_some());
    check(&mut free);
    assert!(s.hand_over(star, orbit, owner, other));
    check(&mut s);
}

/// Two of `owner`'s orbitals at a planet, one at the next orbit, a system ship
/// at its star and an orbital of `other`'s at the same orbit. What is still
/// there of them, in that order.
fn put_in_orbit(
    s: &mut moo3_sim::GameState,
    (star, orbit): (moo3_core::StarId, u8),
    [owner, other]: [moo3_core::EmpireId; 2],
) -> impl Fn(&moo3_sim::GameState) -> Vec<bool> {
    let first = s.fleets.ships.len();
    for (owner, orbit) in [
        (owner, Some(orbit)),
        (owner, Some(orbit)),
        (owner, Some(orbit + 1)),
        (owner, None),
        (other, Some(orbit)),
    ] {
        let id = moo3_core::ShipId(s.fleets.ships.len() as u32);
        s.fleets.ships.push(moo3_sim::fleet::Ship {
            id,
            owner,
            design: 0,
            star,
            task_force: None,
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit,
        });
    }
    move |s| s.fleets.ships[first..].iter().map(|x| !x.gone).collect()
}

/// The orbitals of a planet that leaves its owner are gone, whatever the
/// reason (`0x6a2c40` deletes the planet's own list of ships); its system's
/// ships and other planets' orbitals stay.
#[test]
fn a_planet_that_leaves_its_owner_loses_its_orbitals() {
    use moo3_sim::breakaway::reason;
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    let (other, owner) = (s.empires[0].id, s.empires[1].id);
    let there = put_in_orbit(&mut s, (star, orbit), [owner, other]);
    let left = [false, false, true, true, true];
    for why in [reason::CONQUERED, reason::REVOLT, reason::DEPOPULATED] {
        let mut empty = s.clone();
        empty.abandon(star, orbit, why);
        assert_eq!(there(&empty), left);
    }
    let mut free = s.clone();
    assert!(free.break_away(star, orbit, reason::REVOLT).is_some());
    assert_eq!(there(&free), left);
    assert!(s.hand_over(star, orbit, owner, other));
    assert_eq!(there(&s), left);
}

/// What stands on a planet stays when its people die out (`0x69c8b0` and
/// `0x6a2c40` touch no area and no building but the seats): it is the
/// bombardment before that strips it.
#[test]
fn a_planet_whose_people_die_out_keeps_its_areas_and_buildings() {
    use moo3_sim::economy::AreaKind;
    use moo3_sim::modifiers::Tag;
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    let shop = Tag::new("Shop");
    let p = planet_at(&mut s, star, orbit);
    p.buildings = vec![shop];
    for r in &mut p.body.regions {
        r.areas.0[0] = Some(AreaKind::Industry);
        r.area_buildings[0] = vec![shop];
        r.population = moo3_core::Fixed::ZERO;
    }
    let before = p.clone();
    s.abandon(star, orbit, moo3_sim::breakaway::reason::DEPOPULATED);
    let p = planet_at(&mut s, star, orbit);
    assert_eq!(p.owner, None);
    assert_eq!(p.buildings, before.buildings);
    for (now, was) in p.body.regions.iter().zip(&before.body.regions) {
        assert_eq!(now.areas, was.areas);
        assert_eq!(now.area_buildings, was.area_buildings);
    }
}

/// A planet's militia fight with the attacker's equipment (`0x596c51`,
/// original bug 198), not their own empire's; until network protocol 53 with
/// their own. Its regulars and the attacker's units have their own.
#[test]
fn militia_fight_with_the_attackers_equipment() {
    use moo3_data::rules::ground::{stat, GroundRow, GroundTable};
    use moo3_sim::ground::{unit, GroundForce, Siege, Trooper};
    let (mut s, _, _, star, orbit) = invasion_setup(Vec::new());
    let (me, them) = (s.empires[1].id, s.empires[2].id);
    let races = std::sync::Arc::make_mut(s.races.as_mut().unwrap());
    let rows = [0.0, 2.0, 5.0].map(|worth| {
        let mut row = GroundRow::default();
        row.stats[stat::STRENGTH] = worth;
        row
    });
    races.ground.tables.retain(|t| t.name != "Weapons");
    races.ground.tables.push(GroundTable {
        name: "Weapons".into(),
        rows: rows.to_vec(),
    });
    // The attacker knows the better weapon; the other everyone learns.
    let apps = &mut races.research.applications;
    apps[0].gear.weapon = 2;
    apps[1].gear.weapon = 1;
    for (e, known) in [(me, 0), (them, 1)] {
        let e = s.empires.iter_mut().find(|x| x.id == e).unwrap();
        e.tech.apps[1 - known].project = None;
        e.tech.apps[known].project = Some(moo3_sim::projects::Project {
            state: moo3_sim::projects::state::COMPLETE,
            ..Default::default()
        });
    }
    let force = |empire, n| GroundForce {
        empire,
        units: vec![Trooper::default(); n],
        breaking: false,
        kind: 0,
        formed: None,
        fought: false,
        name: String::new(),
    };
    let p = planet_at(&mut s, star, orbit);
    p.troops = vec![force(them, 2), force(me, 3)];
    for r in &mut p.body.regions {
        r.population = moo3_core::Fixed::ONE;
        r.unrest_state = 0;
    }
    s.ground.sieges = vec![Siege {
        star,
        orbit,
        turns: 0,
    }];
    let past = moo3_sim::PastRules {
        militia_bear_own_arms: true,
        ..Default::default()
    };
    // In version 1.3 with their own again.
    let unfair = moo3_sim::PastRules {
        landings_unfair: true,
        ..Default::default()
    };
    let (old, new) = (moo3_sim::Edition::Original, moo3_sim::Edition::V1_3);
    for (edition, rules, worth) in [
        (old, Default::default(), 6),
        (old, past, 3),
        (new, Default::default(), 3),
        (new, unfair, 6),
    ] {
        s.edition = edition;
        let r = s.clone().advance_by(&[], rules);
        let [ours, theirs] = &r.ground[0].before;
        assert_eq!(ours.kinds[unit::INFANTRY], (3, 18));
        // MILITARY INFO in 1.3 weighs them the same, without the militia.
        let p = planet_at(&mut s, star, orbit).clone();
        assert_eq!(moo3_sim::ground::army_on(&s, &p, me), *ours);
        let army = moo3_sim::ground::army_on(&s, &p, them);
        assert_eq!((army.units, army.strength), (2, 6));
        assert_eq!(theirs.kinds[unit::INFANTRY], (2, 6));
        let (n, strength) = theirs.kinds[unit::MILITIA];
        assert!(n > 0);
        assert_eq!(strength, n as i64 * worth);
    }
}

/// A planet taken on the ground changes hands at the turn's ownership check
/// (`0x69c8b0`): until then its regions are Subjugated, so nobody hears of
/// unrest there (`0x6aeb60`), and the check leaves all of them at Unrest2
/// (`0x6bca90`). It looks at the planet's people from the next turn on.
#[test]
fn a_planet_just_taken_is_at_unrest_two_and_tells_nobody() {
    use moo3_sim::ground::{GroundForce, Siege, Trooper, CONQUERED};
    use moo3_sim::reports::{kind, Value};
    let (mut s, _, _, star, orbit) = invasion_setup(Vec::new());
    let me = s.empires[1].id;
    let p = planet_at(&mut s, star, orbit);
    for (i, r) in (0..).zip(&mut p.body.regions) {
        r.population = moo3_core::Fixed::from_int(i64::from(i < 2));
    }
    p.troops = vec![GroundForce {
        empire: me,
        units: vec![Trooper::default(); 40],
        breaking: false,
        kind: 0,
        formed: None,
        fought: false,
        name: String::new(),
    }];
    s.ground.sieges = vec![Siege {
        star,
        orbit,
        turns: 0,
    }];
    let here = Some(Value::Planet { star, orbit });
    let told = |r: &moo3_sim::TurnReport| -> Vec<_> {
        let about = r.reports.iter().filter(|r| r.value1 == here);
        about.map(|r| (r.empire, r.kind.to_string())).collect()
    };
    let unrest = |s: &mut moo3_sim::GameState| -> Vec<u8> {
        let regions = &planet_at(s, star, orbit).body.regions;
        regions.iter().map(|r| r.unrest_state).collect()
    };
    let mut now = s.clone();
    let r = now.advance(&[]);
    assert_eq!(r.ground[0].result, CONQUERED);
    assert_eq!(planet_at(&mut now, star, orbit).owner, Some(me));
    assert!(unrest(&mut now).iter().all(|&u| u == 2));
    assert!(told(&r)
        .iter()
        .all(|(_, k)| !kind::UNREST.contains(&k.as_str())));
    // The planet's own state was worked out before that (`+0x14c`), and
    // reads Subjugated until the next turn works it out again. Its system's
    // product is from before it was the winner's too, so the screen counts
    // no system tax from it yet.
    let fallen = planet_at(&mut now, star, orbit).clone();
    assert_eq!(fallen.worst_unrest(), 5);
    assert_eq!(now.unrest_shown(&fallen), 5);
    let mut newer = now.clone();
    newer.edition = moo3_sim::Edition::V1_3;
    assert_eq!(newer.unrest_shown(&fallen), 2);
    // And it is marked conquered, from this turn.
    let standing = planet_at(&mut now, star, orbit).standing;
    let since = u16::try_from(now.turn + 1).unwrap();
    assert_eq!((standing.since, standing.conquered), (since, true));
    now.empires[1].taxes.system = moo3_core::Fixed::ONE;
    planet_at(&mut now, star, orbit).economy.gross_product = 1000;
    let tax = |s: &mut moo3_sim::GameState| {
        let p = planet_at(s, star, orbit).clone();
        moo3_sim::homeworld::tax_income(s, star.0 as usize, &p)
    };
    let own = tax(&mut now);
    // In 1.3 its system's product has it at once.
    let mut newer = now.clone();
    newer.edition = moo3_sim::Edition::V1_3;
    assert!(tax(&mut newer) >= own + 1000);
    now.advance(&[]);
    assert!(planet_at(&mut now, star, orbit).worst_unrest() < 5);
    planet_at(&mut now, star, orbit).economy.gross_product = 1000;
    assert!(own < 1000 && tax(&mut now) >= 1000);
    // By the rules of the build before, its empty regions were calm at once.
    let mut builds = moo3_sim::PastRules::ALL.into_iter();
    let rules = builds.find(|p| p.fallen_settle_at_once).unwrap();
    assert!(!rules.gifts_take_no_answer);
    let mut past = s.clone();
    past.advance_by(&[], rules);
    assert!(unrest(&mut past).contains(&0));

    // With nobody left there it is still the winner's for a turn, who then
    // hears that it is lost.
    for r in &mut planet_at(&mut s, star, orbit).body.regions {
        r.population = moo3_core::Fixed::ZERO;
    }
    let mut past = s.clone();
    past.advance_by(&[], rules);
    assert_eq!(planet_at(&mut past, star, orbit).owner, None);
    let r = s.advance(&[]);
    assert_eq!(r.ground[0].result, CONQUERED);
    assert_eq!(planet_at(&mut s, star, orbit).owner, Some(me));
    let lost = (me, kind::LOST_PLANET_POP_DOWN.to_string());
    assert!(!told(&r).contains(&lost));
    let r = s.advance(&[]);
    assert_eq!(planet_at(&mut s, star, orbit).owner, None);
    assert!(told(&r).contains(&lost));
}

/// The first of the builds that gave a planet to its conqueror in the ground
/// battle.
fn conquests_in_battle() -> moo3_sim::PastRules {
    let mut builds = moo3_sim::PastRules::ALL.into_iter();
    let rules = builds.find(|p| p.conquests_in_battle).unwrap();
    assert!(!rules.sees_unexplored_lanes, "nothing else differs");
    rules
}

/// The home planet of empire 2, which has another far off, with 40 units of
/// empire 1's on it and few people left to fight for it.
fn about_to_fall() -> (moo3_sim::GameState, moo3_core::StarId, u8) {
    use moo3_sim::ground::{GroundForce, Siege, Trooper};
    let (mut s, _, _, star, orbit) = invasion_setup(Vec::new());
    let (me, them) = (s.empires[1].id, s.empires[2].id);
    let p = planet_at(&mut s, star, orbit);
    let home = p.clone();
    for (i, r) in (0..).zip(&mut p.body.regions) {
        r.population = moo3_core::Fixed::from_int(i64::from(i < 2));
    }
    p.troops = vec![GroundForce {
        empire: me,
        units: vec![Trooper::default(); 40],
        breaking: false,
        kind: 0,
        formed: None,
        fought: false,
        name: String::new(),
    }];
    s.ground.sieges = vec![Siege {
        star,
        orbit,
        turns: 0,
    }];
    let homes = [s.empires[1].home, s.empires[2].home];
    let systems = s.galaxy.systems.iter_mut().enumerate();
    let mut free = systems
        .filter(|(i, _)| !homes.contains(&Some(moo3_core::StarId(*i as u32))))
        .flat_map(|(_, s)| s.iter_mut().flat_map(|s| &mut s.planets))
        .filter(|p| p.owner.is_none() && !p.body.regions.is_empty());
    let other = free.next().unwrap();
    let orbit_there = other.orbit;
    *other = home;
    (other.orbit, other.owner) = (orbit_there, Some(them));
    drop(free);
    (s, star, orbit)
}

/// The turn a planet falls it works for its old owner to the end, who pays and
/// is paid for it and still has its capital there; the ownership check then
/// hands it over (`0x69c8b0`), and another capital is chosen as the next turn
/// opens. Until network protocol 88 it was the winner's from the battle on.
#[test]
fn a_conquered_planet_works_for_its_old_owner_to_the_turns_end() {
    use moo3_sim::ground::CONQUERED;
    let (start, star, orbit) = about_to_fall();
    let play = |rules: Option<moo3_sim::PastRules>| {
        let mut s = start.clone();
        let r = match rules {
            Some(past) => s.advance_by(&[], past),
            None => s.advance(&[]),
        };
        assert_eq!(r.ground[0].result, CONQUERED);
        let me = Some(s.empires[1].id);
        assert_eq!(planet_at(&mut s, star, orbit).owner, me);
        s
    };
    let mut quiet = start.clone();
    quiet.skip.ground_battles = true;
    quiet.advance(&[]);
    let (mut now, past) = (play(None), play(Some(conquests_in_battle())));
    let taxes = |s: &moo3_sim::GameState| [1, 2].map(|i| s.empires[i].ledger.taxes);
    let (now_taxes, past_taxes) = (taxes(&now), taxes(&past));
    assert_eq!(now_taxes[0], taxes(&quiet)[0], "nothing yet for the winner");
    assert!(past_taxes[0] > now_taxes[0], "{past_taxes:?} {now_taxes:?}");
    assert!(past_taxes[1] < now_taxes[1], "{past_taxes:?} {now_taxes:?}");
    // The loser lives on, with its capital on the planet it has left.
    let e = &now.empires[2];
    assert!(e.alive && e.capital.is_some());
    assert_ne!((e.home, e.capital), (Some(star), Some(orbit)));
    // The battle's place on the list goes with the next turn's battles.
    assert_eq!(now.ground.sieges.len(), 1);
    assert!(now.ground.fallen.is_empty());
    let p = planet_at(&mut now, star, orbit);
    assert!(p.body.regions.iter().all(|r| r.holder.is_none()));
    assert!(now.advance(&[]).ground.is_empty());
    assert!(now.ground.sieges.is_empty());
}

/// The ownership check looks at a planet's first region to see whether it is
/// its owner's (`0x69c8b0`). While an invader holds that one, it asks no more
/// than whether all are taken: the planet is not lost for want of people.
#[test]
fn an_invader_on_the_first_region_puts_the_ownership_check_off() {
    let (mut start, star, orbit) = about_to_fall();
    start.skip.ground_battles = true;
    let (me, them) = (start.empires[1].id, start.empires[2].id);
    let owner = |held: usize, past: bool| {
        let mut s = start.clone();
        let p = planet_at(&mut s, star, orbit);
        assert!(p.body.regions.len() > 2);
        for r in &mut p.body.regions {
            r.population = Fixed::ZERO;
        }
        let r = &mut p.body.regions[held];
        (r.holder, r.unrest_state) = (Some(me), 5);
        match past {
            true => s.advance_by(&[], conquests_in_battle()),
            false => s.advance(&[]),
        };
        planet_at(&mut s, star, orbit).owner
    };
    assert_eq!(owner(0, false), Some(them));
    assert_eq!(owner(1, false), None);
    assert_eq!([owner(0, true), owner(1, true)], [None; 2]);
}

/// A planet taken in a ground battle leaves its owner the same way: its queues
/// are emptied, the place of a queued area opens, and its orbitals are gone.
#[test]
fn a_planet_taken_on_the_ground_loses_its_queues_and_orbitals() {
    use moo3_sim::ground::{fight_ground_battles, GroundForce, Siege, Trooper, CONQUERED};
    use moo3_sim::zoning::{Zone, OPEN, QUEUED};
    let (mut s, _, _, star, orbit) = invasion_setup(Vec::new());
    let (me, them) = (s.empires[1].id, s.empires[2].id);
    let there = put_in_orbit(&mut s, (star, orbit), [them, me]);
    let item = |design, region| moo3_sim::shipyard::BuildItem {
        design,
        count: 1,
        cost: 100,
        min_turns: 2,
        turns: 0,
        progress: 0,
        building: None,
        troop: false,
        governor: true,
        region,
        scrap: false,
    };
    let zone = |state| Zone {
        kind: 2,
        asked: false,
        state,
        region: 0,
    };
    let p = planet_at(&mut s, star, orbit);
    p.zones = vec![zone(QUEUED)];
    p.improvement_queue = vec![item(2, Some(0))];
    p.ship_queue = vec![item(0, None)];
    p.planet_queue = vec![item(0, None)];
    // Few are left to fight for it.
    for (i, r) in (0..).zip(&mut p.body.regions) {
        r.population = moo3_core::Fixed::from_int(i64::from(i == 0));
    }
    p.troops = vec![GroundForce {
        empire: me,
        units: vec![Trooper::default(); 40],
        breaking: false,
        kind: 0,
        formed: None,
        fought: false,
        name: String::new(),
    }];
    s.ground.sieges = vec![Siege {
        star,
        orbit,
        turns: 0,
    }];
    // Played by the rules of the build before, all of it stays.
    let mut past = s.clone();
    let mut builds = moo3_sim::PastRules::ALL.into_iter();
    let rules = builds.find(|p| p.before_lost_orbitals).unwrap();
    assert!(!rules.lost_queue_keeps_places);
    assert_eq!(past.advance_by(&[], rules).ground[0].result, CONQUERED);
    assert_eq!(planet_at(&mut past, star, orbit).owner, Some(me));
    assert_eq!(there(&past)[..2], [true; 2]);
    assert!(!planet_at(&mut past, star, orbit)
        .improvement_queue
        .is_empty());
    let mut now = s.clone();
    assert_eq!(now.advance(&[]).ground[0].result, CONQUERED);
    assert_eq!(there(&now)[..2], [false; 2]);
    // Not in the battle but at the ownership check.
    let mut held = s.clone();
    assert_eq!(fight_ground_battles(&mut held)[0].result, CONQUERED);
    assert_eq!(planet_at(&mut held, star, orbit).owner, Some(them));
    assert_eq!(there(&held), [true; 5]);
    s.advance_by(&[], conquests_in_battle());
    assert_eq!(planet_at(&mut s, star, orbit).owner, Some(me));
    assert_eq!(there(&s)[..2], [false; 2]);
    let p = planet_at(&mut now, star, orbit);
    // What stands there now the winner's viceroy asked for.
    let old = |q: &[moo3_sim::shipyard::BuildItem]| q.iter().any(|i| i.cost == 100);
    assert!(!old(&p.improvement_queue));
    assert!(p.ship_queue.is_empty() && p.planet_queue.is_empty());
    assert_eq!(p.zones[0], zone(OPEN));
}

/// A dead empire's forces on another's planet go with it, and the regions it
/// held there are the owner's again, at Unrest2 (`0x676df0`, `0x6a56f0`).
/// Those on a planet where none of its forces stands stay in its name.
#[test]
fn a_dead_empires_regions_go_back_to_the_planets_owner() {
    let start = calm_world(|_| {});
    let (star, orbit) = home_planet(&start, 1);
    let (dead, other) = (start.empires[2].id, start.empires[0].id);
    let run = |forces: &[(&str, moo3_core::EmpireId, usize)]| {
        let mut s = start.clone();
        lay_troops(&mut s, (star, orbit), forces);
        for system in s.galaxy.systems.iter_mut().flatten() {
            for p in system.planets.iter_mut().filter(|p| p.owner == Some(dead)) {
                p.owner = None;
            }
        }
        let r = &mut planet_at(&mut s, star, orbit).body.regions[0];
        (r.holder, r.unrest_state) = (Some(dead), 5);
        // No ground battle first.
        s.skip.ground_battles = true;
        s.advance(&[]);
        assert!(s.victory.deaths.iter().any(|d| d.empire == dead));
        let r = &planet_at(&mut s, star, orbit).body.regions[0];
        let held = (r.holder, r.unrest_state);
        let left = troops_on(&s, (star, orbit));
        (held, left.iter().map(|f| f.empire).collect::<Vec<_>>())
    };
    let (held, left) = run(&[("Gone", dead, 2), ("Stays", other, 1)]);
    assert_eq!(held, (None, 2));
    assert_eq!(left, [other]);
    let (held, _) = run(&[]);
    assert_eq!(held.0, Some(dead));
}

/// A system seat finished on another planet makes that one the main one, and
/// the old one gives up its seat for half its cost and its `System` buildings
/// for all of it (`0x6d9d30`, `0x6a53e0`).
#[test]
fn the_old_main_planet_gives_up_its_seat() {
    use moo3_sim::economy::AreaKind;
    use moo3_sim::modifiers::Tag;
    use moo3_sim::planet_buildings::{has, BuildingRule, Place, SYSTEM_SEAT};
    let (known, unknown) = (Tag::new("SysKnown"), Tag::new("SysOther"));
    let mut s = calm_world(|rules| {
        rules.scrap_value = Fixed::from_ratio(1, 2).unwrap();
        let research = &mut rules.research;
        let apps = &mut research.applications;
        for (id, cost, place) in [
            ("SystSeat", 101, Place::Area(AreaKind::Government)),
            ("SysKnown", 30, Place::Planet),
            ("SysOther", 40, Place::Planet),
        ] {
            let mut a = apps[0].clone();
            a.id = id.into();
            a.effects = Vec::new();
            a.values = vec![moo3_sim::modifiers::Entry {
                tag: Tag::new("Cost"),
                op: moo3_sim::modifiers::Combine::Set,
                value: Fixed::from_int(cost),
            }];
            a.cost = Some(Fixed::from_int(cost));
            a.building = BuildingRule {
                place: Some(place),
                system: id != "SystSeat",
                ..Default::default()
            };
            apps.push(a);
        }
        apps.sort_by_key(|a| moo3_sim::research::map_key(&a.id));
    });
    let rules = s.races.clone().unwrap();
    let place = |id: &str| {
        let mut apps = rules.research.applications.iter();
        apps.position(|a| a.id == id).unwrap()
    };
    // The system's tax would follow the main planet.
    s.empires[1].taxes.system = Fixed::ZERO;
    let tech = &mut s.empires[1].tech;
    let mut dice = moo3_core::GameRng::new(1);
    moo3_sim::projects::know(&rules.research, tech, place("SysKnown"), 0, &mut dice);
    let (other, project) = (place("SysOther"), &mut tech.apps);
    project[other].project = None;
    let (star, orbit) = home_planet(&s, 1);
    let old = planet_at(&mut s, star, orbit);
    let r = &mut old.body.regions[0];
    r.areas.0[0] = Some(AreaKind::Government);
    r.area_buildings[0] = vec![SYSTEM_SEAT];
    old.buildings = vec![known, unknown];
    let mut new = old.clone();
    new.orbit = 200;
    new.budget = Default::default();
    new.budget.balance = 100_000;
    new.buildings.clear();
    new.body.regions[0].area_buildings[0].clear();
    s.galaxy.systems[star.0 as usize]
        .as_mut()
        .unwrap()
        .planets
        .push(new);
    let mut plain = s.clone();
    let item = moo3_sim::shipyard::BuildItem {
        design: 0,
        count: 1,
        cost: 1,
        min_turns: 0,
        turns: 1,
        progress: 0,
        building: Some((SYSTEM_SEAT, 0x0105_0000)),
        troop: false,
        governor: false,
        region: None,
        scrap: false,
    };
    let site = planet_at(&mut s, star, 200);
    site.improvement_queue = vec![item];
    let me = s.empires[1].id;
    let main = |s: &moo3_sim::GameState| {
        moo3_sim::planet_buildings::Rank::of(s, me, star.0 as usize, 200).main
    };
    assert!(!main(&s));
    s.advance(&[]);
    plain.advance(&[]);
    assert!(main(&s) && has(planet_at(&mut s, star, 200), SYSTEM_SEAT));
    let (paid, before) = (
        planet_at(&mut s, star, orbit).clone(),
        planet_at(&mut plain, star, orbit).clone(),
    );
    assert!(has(&before, SYSTEM_SEAT) && !has(&paid, SYSTEM_SEAT));
    // One whose technology it does not know stays.
    assert_eq!(paid.buildings, [unknown]);
    // 50.5 and 30, cut once.
    let got = paid.budget.balance - before.budget.balance;
    assert_eq!(got, 80);
}

#[test]
fn a_computer_asks_for_planets_where_it_has_settled() {
    use moo3_sim::exchange::{planets, Goods};
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    let (me, holder) = (s.empires[0].id, s.empires[1].id);
    s.empires[1].capital = None;
    let goods = Goods::Planet { star, orbit };
    let weight = |s: &moo3_sim::GameState| {
        let mut list = planets(s, holder, me, me).into_iter();
        list.find(|e| e.0.goods == goods).unwrap().1
    };
    // Its owner has people there, 50 at most; the one who asks has nothing.
    assert_eq!(s.presence.counts(&s.galaxy, star, holder), 50);
    assert_eq!(weight(&s), 0);
    let n = planet_at(&mut s, star, orbit).body.regions.len() as i64;
    // The first colony there was the owner's, so one of its own counts 1.
    s.presence.gain(star, holder, true);
    for _ in 0..25 {
        s.presence.gain(star, me, true);
    }
    // 13 less a region each, twice for a planet of the owner's own people, at
    // half the owner's figure.
    assert_eq!(weight(&s), 2 * (13 - n) * 25 / 50);
    // A technology weighs by how many there are to ask for, not by all the
    // other knows, so the planet is asked for now and then.
    let asked = moo3_sim::exchange::technologies(&s, holder, me, me, None);
    let least = asked.iter().map(|e| e.1).min();
    assert!(least.is_none_or(|w| w == 10 * asked.len() as i64));
    let asks = |s: &moo3_sim::GameState| {
        (0..200u64).any(|seed| {
            let mut rng = GameRng::new(seed);
            let made = moo3_sim::exchange::demand(s, me, holder, 1_000_000, &mut rng);
            made.iter().any(|i| i.goods == goods)
        })
    };
    assert!(asks(&s));
}

#[test]
fn a_planet_is_given_away() {
    use moo3_sim::diplomacy::GIFT;
    use moo3_sim::exchange::{planets, Goods};
    use moo3_sim::{Command, CommandBuffer, Controller, Issuer};
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    let (to, from) = (s.empires[0].id, s.empires[1].id);
    for e in &mut s.empires {
        e.controller = Controller::Human;
    }
    // Senators always have contact.
    s.senate.seats[0] = moo3_sim::senate::seat::MEMBER;
    s.senate.seats[1] = moo3_sim::senate::seat::MEMBER;
    s.advance(&[]);
    let goods = Goods::Planet { star, orbit };
    let offers = |s: &moo3_sim::GameState, sender| {
        let list = planets(s, from, to, sender);
        list.into_iter().map(|e| e.0).find(|i| i.goods == goods)
    };
    let gift = |s: &moo3_sim::GameState| CommandBuffer {
        issuer: Issuer::Empire(from),
        turn: s.turn,
        commands: vec![Command::SendOffer {
            to,
            kind: GIFT,
            emphasis: 3,
            gives: vec![goods],
            asks: Vec::new(),
        }],
    };
    // Never its capital.
    assert_eq!(offers(&s, from), None);
    let order = gift(&s);
    assert_eq!(s.clone().advance(&[order]).rejected.len(), 1);
    s.empires[1].capital = None;
    let given = offers(&s, from).unwrap();
    let asked = offers(&s, to).unwrap();
    assert!(given.worth[0] > 0 && given.worth[1] > 0);
    // Worth as much to each whoever asks, but for what a dear planet adds.
    assert!(asked.worth[1] <= given.worth[0]);
    assert!(asked.worth[0] >= given.worth[1]);

    let order = gift(&s);
    let r = s.advance(&[order]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    let owner = |s: &moo3_sim::GameState| {
        let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
        let planet = system.planets.iter().find(|p| p.orbit == orbit);
        planet.unwrap().owner
    };
    assert_eq!(owner(&s), Some(from), "read, not settled yet");
    // The forces there go back to their pools, and their empires hear of
    // it; a wait of 5 is 3 once the turn is over.
    lay_troops(&mut s, (star, orbit), &[("23 Mobile", from, 3)]);
    let pool = s.empires[1].troop_pool.iter().flatten().count();
    // It earns the giver lasting goodwill with the taker, by the people
    // and regions it has as it changes hands.
    let views = |s: &moo3_sim::GameState| {
        let r = s.diplomacy.relation(to, from).unwrap();
        assert_eq!(r.empires, (to, from));
        [0, 1].map(|i| (r.sides[i].base_core, r.sides[i].planet_goodwill))
    };
    let was = views(&s);
    let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
    let planet = system.planets.iter().find(|p| p.orbit == orbit).unwrap();
    let regions = &planet.body.regions;
    let n = regions.len() as i64;
    let people = regions
        .iter()
        .fold(moo3_core::Fixed::ZERO, |a, r| a + r.population);
    let worth = (people.div_int(n) + moo3_core::Fixed::from_int(n)).trunc() as i32;
    assert!(worth > 0);
    // Conquered some turns ago: it keeps that turn and mark whoever gets it
    // so. Until network protocol 52 the gift itself counted as a conquest.
    let p = planet_at(&mut s, star, orbit);
    p.standing.taken(1, true);
    let kept = p.standing;
    let past = moo3_sim::PastRules {
        gifts_count_as_conquests: true,
        ..Default::default()
    };
    for conquered in [false, true] {
        let mut old = s.clone();
        planet_at(&mut old, star, orbit).standing.conquered = conquered;
        let mut new = old.clone();
        let now = old.turn as u16 + 2;
        old.advance_by(&[], past);
        new.advance(&[]);
        let marks = |s: &mut moo3_sim::GameState| {
            let p = planet_at(s, star, orbit);
            assert_eq!(p.owner, Some(to));
            let rate = s.empires[0].taxes.planet;
            let p = planet_at(s, star, orbit);
            assert_eq!(p.tax_rate, rate, "it still starts at its owner's rate");
            (p.standing.since, p.standing.conquered)
        };
        assert_eq!(marks(&mut old), (now, true));
        assert_eq!(marks(&mut new), (kept.since, conquered));
    }
    let r = s.advance(&[]);
    assert_eq!(owner(&s), Some(to));
    assert_eq!(views(&s), [(was[0].0 + worth, worth), was[1]]);
    let side = &s.diplomacy.relation(to, from).unwrap().sides[0];
    assert_eq!(side.planet_goodwill_turns, 1, "counted the same turn");
    assert_eq!(disbands(&r.reports), [("23 Mobile".into(), from, 3)]);
    assert!(troops_on(&s, (star, orbit)).iter().all(|f| f.empire == to));
    let back: Vec<_> = s.empires[1].troop_pool.iter().flatten().collect();
    assert!(back.len() >= pool + 3);
    assert_eq!(back.iter().filter(|u| u.regroup == 3).count(), 3);
    assert!(s.fog.is_explored(to, star));
    // It is no longer the giver's to give.
    assert!(!s.hand_over(star, orbit, from, to));
}

/// A planet whose regions are all in revolt has its turn and marks written
/// just before it goes (`0x69d565`): this turn and neither mark, whether or
/// not it was conquered before. Until network protocol 52 it was marked
/// conquered.
#[test]
fn a_planet_that_breaks_away_counts_as_settled_that_turn() {
    use moo3_sim::government::REVOLT;
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    let owner = s.empires[1].id;
    for r in &mut planet_at(&mut s, star, orbit).body.regions {
        r.unrest_state = REVOLT;
    }
    planet_at(&mut s, star, orbit).standing.taken(1, true);
    let past = moo3_sim::PastRules {
        gifts_count_as_conquests: true,
        ..Default::default()
    };
    let now = u16::try_from(s.turn + 2).unwrap();
    for (rules, conquered) in [(Default::default(), false), (past, true)] {
        let mut s = s.clone();
        s.advance_by(&[], rules);
        let p = planet_at(&mut s, star, orbit);
        assert!(p.owner.is_some_and(|o| o != owner), "{:?}", p.owner);
        let marks = (p.standing.since, p.standing.acquired, p.standing.conquered);
        assert_eq!(marks, (now, false, conquered));
    }
}

/// A planet that comes to another empire without a fight has all its regions
/// at Unrest2, in revolt or content before (planet slot 138, `0x693c90`, and
/// `0x6bca90`). Until network protocol 63 they kept their unrest, so a planet
/// that broke away was in revolt still and broke away again.
#[test]
fn a_planet_with_a_new_owner_settles_at_unrest_two() {
    use moo3_sim::government::REVOLT;
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    let (to, owner) = (s.empires[0].id, s.empires[1].id);
    let mut given = s.clone();
    for r in &mut planet_at(&mut s, star, orbit).body.regions {
        r.unrest_state = REVOLT;
    }
    let past = moo3_sim::PastRules {
        unrest_before_work: true,
        ..Default::default()
    };
    let states = |s: &mut moo3_sim::GameState| -> Vec<u8> {
        let p = planet_at(s, star, orbit);
        assert_ne!(p.owner, Some(owner));
        p.body.regions.iter().map(|r| r.unrest_state).collect()
    };
    for (rules, state) in [(Default::default(), 2), (past, REVOLT)] {
        let mut s = s.clone();
        s.advance_by(&[], rules);
        assert!(states(&mut s).iter().all(|&u| u == state));
    }
    for r in &mut planet_at(&mut given, star, orbit).body.regions {
        r.unrest_state = 0;
    }
    assert!(given.hand_over(star, orbit, owner, to));
    assert!(states(&mut given).iter().all(|&u| u == 2));
}

/// The items of an exchange come in the original's order: planets as the
/// empire came to have them (`0x6763b0`), one gained since at the end of its
/// system, and technologies by id, the last letter counting most
/// (`0x55bfe0`).
#[test]
fn goods_are_listed_as_the_empire_keeps_them() {
    use moo3_core::StarId;
    use moo3_sim::exchange::{planets, technologies, Goods};
    let mut s = two_races();
    let (home, seat) = home_planet(&s, 1);
    let (to, from) = (s.empires[0].id, s.empires[1].id);
    // Two systems nobody lives in, with at least two planets each.
    let free: Vec<usize> = (0..s.galaxy.systems.len())
        .filter(|&i| {
            let system = s.galaxy.systems[i].as_ref();
            system.is_some_and(|y| {
                y.planets.len() >= 2 && y.planets.iter().all(|p| p.owner.is_none())
            })
        })
        .take(2)
        .collect();
    let [near, far] = free[..] else {
        panic!("the made-up galaxy has two such systems");
    };
    let mut orbits = |star: usize| {
        let system = s.galaxy.systems[star].as_mut().unwrap();
        for p in system.planets.iter_mut().take(2) {
            p.owner = Some(from);
        }
        [system.planets[0].orbit, system.planets[1].orbit]
    };
    let (n, f) = (orbits(near), orbits(far));
    // The later star was settled first, and its second planet first; the
    // near system's first planet is not on the list yet.
    let e = &mut s.empires[1];
    e.systems = vec![home, StarId(far as u32), StarId(near as u32)];
    e.holdings = vec![
        (home.0, vec![seat]),
        (far as u32, vec![f[1], f[0]]),
        (near as u32, vec![n[1]]),
    ];
    let list = |s: &moo3_sim::GameState| -> Vec<(u32, u8)> {
        let all = planets(s, from, to, from);
        all.iter()
            .map(|(i, _)| match i.goods {
                Goods::Planet { star, orbit } => (star.0, orbit),
                g => panic!("{g:?}"),
            })
            .collect()
    };
    let (near, far) = (near as u32, far as u32);
    assert_eq!(
        list(&s),
        [(far, f[1]), (far, f[0]), (near, n[1]), (near, n[0])]
    );
    // A system lost and won back keeps its place.
    s.empires[1].holdings.retain(|h| h.0 != far);
    assert_eq!(
        list(&s),
        [(far, f[0]), (far, f[1]), (near, n[1]), (near, n[0])]
    );

    // The rules' first technology gets the later id.
    let mut rules = s.races.clone().unwrap();
    let apps = &mut std::sync::Arc::make_mut(&mut rules).research.applications;
    apps[0].id = "AaTst0M1".into();
    apps[1].id = "ZzTst010".into();
    s.races = Some(rules);
    for a in &mut s.empires[1].tech.apps {
        a.project = Some(moo3_sim::projects::Project {
            state: moo3_sim::projects::state::COMPLETE,
            ..Default::default()
        });
    }
    for a in &mut s.empires[0].tech.apps {
        a.project = None;
    }
    let all = technologies(&s, from, to, from, None);
    let goods: Vec<Goods> = all.iter().map(|(i, _)| i.goods).collect();
    assert_eq!(goods, [Goods::Tech(1), Goods::Tech(0)]);
}

/// A given technology earns 2 of goodwill for each level the taker's first
/// field is short, 1 when it is not, and again when the taker knows it.
#[test]
fn a_given_technology_earns_goodwill() {
    use moo3_sim::diplomacy::GIFT;
    use moo3_sim::exchange::Goods;
    use moo3_sim::{Command, CommandBuffer, Controller, Issuer};
    let mut s = two_races();
    let (to, from) = (s.empires[0].id, s.empires[1].id);
    for (i, e) in s.empires.iter_mut().enumerate() {
        e.controller = Controller::Human;
        s.senate.seats[i] = moo3_sim::senate::seat::MEMBER;
    }
    s.advance(&[]);
    let rules = s.races.clone().unwrap();
    let first = rules.research.applications[0].requires[0];
    let field = first.field.unwrap();
    let core = |s: &moo3_sim::GameState| {
        let r = s.diplomacy.relation(to, from).unwrap();
        [r.sides[0].base_core, r.sides[1].base_core]
    };
    for (short, earned) in [(3u8, 6), (0, 1)] {
        let mut s = s.clone();
        for a in &mut s.empires[1].tech.apps {
            a.project = Some(moo3_sim::projects::Project {
                state: moo3_sim::projects::state::COMPLETE,
                ..Default::default()
            });
        }
        s.empires[0].tech.apps[0].project = None;
        let order = CommandBuffer {
            issuer: Issuer::Empire(from),
            turn: s.turn,
            commands: vec![Command::SendOffer {
                to,
                kind: GIFT,
                emphasis: 3,
                gives: vec![Goods::Tech(0)],
                asks: Vec::new(),
            }],
        };
        let r = s.advance(&[order]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        let was = core(&s);
        let level = s.empires[0].tech.fields[field].level;
        s.empires[0].tech.apps[0].first_level = level + short;
        s.advance(&[]);
        assert_eq!(core(&s), [was[0] + earned, was[1]], "{short} short");
    }
}

/// A computer answers no gift, and refuses a counter-offer to its own; what
/// that asked for stays, and the gift is had all the same.
#[test]
fn a_computer_refuses_a_counter_offer_to_its_gift() {
    use moo3_sim::diplomacy::{status, GIFT};
    use moo3_sim::exchange::Goods;
    use moo3_sim::{Command, CommandBuffer, Controller, Issuer};
    let mut s = two_races();
    let (to, from) = (s.empires[0].id, s.empires[1].id);
    for (i, e) in s.empires.iter_mut().enumerate() {
        e.controller = Controller::Human;
        s.senate.seats[i] = moo3_sim::senate::seat::MEMBER;
    }
    s.advance(&[]);
    for a in &mut s.empires[1].tech.apps {
        a.project = Some(moo3_sim::projects::Project {
            state: moo3_sim::projects::state::COMPLETE,
            ..Default::default()
        });
    }
    s.empires[0].tech.apps[0].project = None;
    let order = |s: &moo3_sim::GameState, issuer, command| CommandBuffer {
        issuer: Issuer::Empire(issuer),
        turn: s.turn,
        commands: vec![command],
    };
    let answers = |r: &moo3_sim::TurnReport, by| -> Vec<u8> {
        let all = r.applied.iter().filter(|(i, _)| *i == Issuer::Empire(by));
        all.filter_map(|(_, c)| match c {
            Command::ReplyMessage { status, .. } => Some(*status),
            _ => None,
        })
        .collect()
    };
    let gift = Command::SendOffer {
        to,
        kind: GIFT,
        emphasis: 3,
        gives: vec![Goods::Tech(0)],
        asks: Vec::new(),
    };
    let r = s.advance(&[order(&s, from, gift)]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);

    let mut computer = s.clone();
    computer.empires[0].controller = Controller::Ai;
    let r = computer.advance(&[]);
    assert!(answers(&r, to).is_empty());
    assert!(computer.empires[0].tech.apps[0].project.is_some());

    // One the taker's own work does not come to.
    let far = &mut s.empires[0].tech.apps[1];
    (far.project, far.first_level) = (None, 200);
    let more = Command::CounterMessage {
        to: from,
        index: 0,
        emphasis: 3,
        asks: vec![Goods::Tech(1)],
    };
    let r = s.advance(&[order(&s, to, more)]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    assert!(s.empires[0].tech.apps[0].project.is_some());
    s.empires[1].controller = Controller::Ai;
    let r = s.advance(&[]);
    assert_eq!(answers(&r, from), [status::REFUSED]);
    assert!(s.empires[0].tech.apps[1].project.is_none());
}

#[test]
fn a_treaty_is_had_for_a_planet() {
    use moo3_sim::diplomacy::{status, NON_AGGRESSION_PACT};
    use moo3_sim::exchange::Goods;
    use moo3_sim::{Command, CommandBuffer, Controller, Issuer};
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    let (other, me) = (s.empires[0].id, s.empires[1].id);
    for (i, e) in s.empires.iter_mut().enumerate() {
        e.controller = Controller::Human;
        s.senate.seats[i] = moo3_sim::senate::seat::MEMBER;
    }
    s.advance(&[]);
    let mut play = |issuer, command| {
        // Its only planet is made its capital again every turn.
        s.empires[1].capital = None;
        let order = CommandBuffer {
            issuer: Issuer::Empire(issuer),
            turn: s.turn,
            commands: vec![command],
        };
        let r = s.advance(&[order]);
        let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
        let planet = system.planets.iter().find(|p| p.orbit == orbit).unwrap();
        let treaty = s.diplomacy.relation(me, other).unwrap().treaty.is_some();
        let refused: Vec<_> = r.rejected.into_iter().map(|r| r.reason).collect();
        (refused, planet.owner, treaty)
    };
    let pact = Command::SendMessage {
        to: other,
        kind: NON_AGGRESSION_PACT,
        emphasis: 3,
        justified: false,
    };
    assert_eq!(play(me, pact), (vec![], Some(me), false));
    let wants = |orbit| Command::CounterMessage {
        to: me,
        index: 0,
        emphasis: 3,
        asks: vec![Goods::Planet { star, orbit }],
    };
    assert_eq!(play(other, wants(orbit)), (vec![], Some(me), false));
    let answer = Command::ReplyMessage {
        to: other,
        index: 0,
        status: status::ACCEPTED,
        emphasis: 3,
    };
    // The planet goes at once, and the treaty holds from the next turn.
    assert_eq!(play(me, answer), (vec![], Some(other), false));
    let (_, _, treaty) = play(other, wants(orbit + 40));
    assert!(treaty);
}

#[test]
fn a_war_on_a_third_empire_is_promised() {
    use moo3_data::rules::diplomacy::ThirdPartyPromise;
    use moo3_sim::diplomacy::{Message, Stance, DECLARE_WAR, GIFT, IMPOSE_EMBARGO};
    use moo3_sim::exchange::{promises, Goods};
    use moo3_sim::{Command, CommandBuffer, Controller, Issuer};
    let mut s = some_races(3);
    let ids: Vec<_> = s.empires.iter().map(|e| e.id).collect();
    let (me, friend, enemy) = (ids[0], ids[1], ids[2]);
    for (i, e) in s.empires.iter_mut().enumerate() {
        e.controller = Controller::Human;
        s.senate.seats[i] = moo3_sim::senate::seat::MEMBER;
    }
    let rules = s.races.as_mut().unwrap();
    let rows = &mut std::sync::Arc::make_mut(rules).diplomacy.third_party;
    *rows = vec![
        ThirdPartyPromise {
            relation: [[-200, 200]; 3],
            ..Default::default()
        };
        9
    ];
    s.advance(&[]);
    for r in &mut s.diplomacy.relations {
        r.stance = Stance::Neutral;
    }
    let kinds = |s: &moo3_sim::GameState| -> Vec<_> {
        let list = promises(s, me, friend, me).into_iter();
        let kinds = list.filter_map(|(i, _)| match i.goods {
            Goods::Promise { kind, against } => Some((kind, against)),
            _ => None,
        });
        kinds.collect()
    };
    let war = (DECLARE_WAR, Some(enemy));
    assert!(kinds(&s).contains(&war));
    assert!(kinds(&s).contains(&(IMPOSE_EMBARGO, Some(enemy))));
    // With an embargo on it already, there is none to promise.
    let mut held = s.clone();
    let pair = held.diplomacy.relation_mut(me, enemy).unwrap();
    pair.pronouncements
        .push(Message::new(IMPOSE_EMBARGO, me, enemy, 3, false));
    assert!(!kinds(&held).contains(&(IMPOSE_EMBARGO, Some(enemy))));

    // A computer empire wants such a promise in a counter-offer when it is
    // worth the right share of the other's gross product.
    let mut asked = s.clone();
    asked.diplomacy.relation_mut(me, friend).unwrap().relation = 100;
    asked
        .diplomacy
        .relation_mut(friend, enemy)
        .unwrap()
        .relation = -50;
    let treaty = Message::new(21, friend, me, 3, true);
    let wanted = |product| {
        let pick = |seed| {
            let mut rng = moo3_core::rng::GameRng::new(seed);
            moo3_sim::exchange::counter(&asked, me, &treaty, product, &mut rng)
        };
        (0..40).filter_map(pick).collect::<Vec<_>>()
    };
    let items = wanted(2000);
    assert!(!items.is_empty());
    for i in &items {
        // 2% to 8% of 2000, and a tenth.
        assert!(36 < i.worth[0] && i.worth[0] < 176, "{i:?}");
    }
    let goods = Goods::Promise {
        kind: war.0,
        against: war.1,
    };
    assert!(items.iter().any(|i| i.goods == goods));
    assert!(wanted(0).is_empty());

    let order = |s: &moo3_sim::GameState| CommandBuffer {
        issuer: Issuer::Empire(me),
        turn: s.turn,
        commands: vec![Command::SendOffer {
            to: friend,
            kind: GIFT,
            emphasis: 3,
            gives: vec![Goods::Promise {
                kind: war.0,
                against: war.1,
            }],
            asks: Vec::new(),
        }],
    };
    let buffer = order(&s);
    let r = s.advance(&[buffer]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    let stance = |s: &moo3_sim::GameState| s.diplomacy.relation(me, enemy).unwrap().stance;
    assert_eq!(stance(&s), Stance::Neutral);
    s.advance(&[]);
    assert_eq!(stance(&s), Stance::War, "the promise is kept");
    // There is no second war to promise.
    let buffer = order(&s);
    assert_eq!(s.advance(&[buffer]).rejected.len(), 1);
}

/// Whoever holds a planet, its people stay who they were.
#[test]
fn people_left_behind_keep_their_name() {
    use moo3_sim::breakaway::reason;
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    let races = s.races.clone().unwrap();
    let info = races.race_for(s.empires[1].id, s.empires[1].race).unwrap();
    let them = moo3_sim::migration::people_of(&info);
    let names = |s: &moo3_sim::GameState| -> Vec<_> {
        let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
        let planet = system.planets.iter().find(|p| p.orbit == orbit).unwrap();
        let regions = planet.body.regions.iter();
        let settled = regions.filter(|r| r.population > moo3_core::Fixed::ZERO);
        settled.map(|r| r.people).collect()
    };
    assert!(!names(&s).is_empty());
    assert!(names(&s).iter().all(|p| p.is_none()), "its owner's own");
    let mut rebels = s.clone();
    rebels.break_away(star, orbit, reason::REVOLT).unwrap();
    // The new empire is of their people, so they are its own.
    assert!(names(&rebels).iter().all(|p| p.is_none()));
    s.abandon(star, orbit, reason::DEPOPULATED);
    assert!(names(&s).iter().all(|p| *p == Some(them)));
}

#[test]
fn a_planet_whose_people_die_out_is_lost_to_no_one() {
    use moo3_core::Fixed;
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    let id = s.empires[1].id;
    let planet = |s: &mut moo3_sim::GameState| {
        s.galaxy.systems[star.0 as usize]
            .as_mut()
            .unwrap()
            .planets
            .iter_mut()
            .find(|pl| pl.orbit == orbit)
            .unwrap()
            .clone()
    };
    let mut p = planet(&mut s);
    for r in &mut p.body.regions {
        r.population = Fixed::ZERO;
    }
    // A third of a unit is enough to keep it; a little less is not.
    p.body.regions[0].population = Fixed::from_raw(Fixed::ONE.raw() / 3 + 1);
    assert!(!moo3_sim::breakaway::few_people(&p));
    p.body.regions[0].population = Fixed::from_raw(Fixed::ONE.raw() / 3);
    assert!(moo3_sim::breakaway::few_people(&p));
    // Struck in the last turns, it is kept while anyone is left.
    p.standing.struck = 2;
    assert!(!moo3_sim::breakaway::few_people(&p));
    p.standing.struck = 1;
    assert!(moo3_sim::breakaway::few_people(&p));
    p.standing.struck = 0;
    s.abandon(star, orbit, moo3_sim::breakaway::reason::DEPOPULATED);
    let after = planet(&mut s);
    assert_eq!(after.owner, None);
    assert_eq!(s.empires[1].capital, None);
    assert!(after
        .body
        .regions
        .iter()
        .any(|r| r.population > Fixed::ZERO));
    assert!(s
        .empires
        .iter()
        .all(|e| e.id == id || e.race != s.empires[1].race || e.id.0 < 2));
}

#[test]
fn a_bankrupt_empire_loses_its_planets_and_dies() {
    use moo3_sim::victory::reason;
    let mut s = two_races();
    s.advance_turn();
    let id = s.empires[1].id;
    let owned = |s: &moo3_sim::GameState| {
        s.galaxy
            .systems
            .iter()
            .flatten()
            .flat_map(|sys| &sys.planets)
            .filter(|p| p.owner == Some(id))
            .count()
    };
    assert!(owned(&s) > 0);
    // Far deeper in debt than its planets can make up, and paying more
    // than it takes.
    s.empires[1].treasury = -1_000_000_000;
    s.empires[1].budget_items[2] = 1_000_000;
    s.empires[1].bankrupt = true;
    let before = s.empires.len();
    s.advance_turn();
    assert!(!s.empires[1].alive);
    let d = s.victory.deaths.iter().find(|d| d.empire == id).unwrap();
    assert_eq!(d.reason, reason::BANKRUPT);
    assert_eq!(owned(&s), 0);
    assert!(s.empires.len() > before, "its planets founded an empire");
    assert!(s.empires[before..]
        .iter()
        .all(|e| e.alive && e.race == s.empires[1].race));
}

#[test]
fn the_flag_alone_does_not_bankrupt_an_empire_that_can_pay() {
    let mut s = two_races();
    s.advance_turn();
    s.empires[1].treasury = 1_000_000;
    s.empires[1].bankrupt = true;
    s.advance_turn();
    assert!(s.empires[1].alive);
    assert!(!s.empires[1].bankrupt, "working the count out clears it");
}

/// What a person was told as the turn opened went with that turn's SitRep
/// (`0x4d0760` empties it as the turn ends): a game just opened warned of
/// bankruptcy twice, once a turn late (QA, turn 2 of a HUMAN save).
#[test]
fn a_warning_from_the_turn_a_game_opened_on_is_not_told_again() {
    use moo3_sim::reports::{kind, Report, Value};
    let mut s = two_races();
    let me = s.empires[1].id;
    s.reports
        .push(Report::new(me, kind::EMPIRE_BANKRUPT).value1(Value::Number(8)));
    let told = s.advance(&[]).reports;
    let old = |r: &&Report| r.empire == me && r.value1 == Some(Value::Number(8));
    assert_eq!(told.iter().find(old), None);
}

#[test]
fn players_get_their_picked_banner_and_the_rest_are_drawn_apart() {
    use moo3_sim::empire::{draw_colour, draw_flag, Banner, COLOURS, FLAGS};
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let setups: Vec<_> = (0..6u8)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: 0,
            banner: if i == 0 {
                Banner {
                    flag: Some(12),
                    colour: Some(5),
                }
            } else {
                Banner::default()
            },
            picks: None,
        })
        .collect();
    let s = GameState::with_empires(3, &fleet_config(), &setups);
    assert_eq!((s.empires[1].flag, s.empires[1].colour), (12, 5));
    let mut colours: Vec<u8> = s.empires.iter().map(|e| e.colour).collect();
    let mut flags: Vec<u8> = s.empires.iter().map(|e| e.flag).collect();
    assert!(colours.iter().all(|&c| c < COLOURS));
    assert!(flags.iter().all(|&f| (1..=FLAGS).contains(&f)));
    colours.sort_unstable();
    colours.dedup();
    flags.sort_unstable();
    flags.dedup();
    assert_eq!((colours.len(), flags.len()), (7, 7), "no two alike");
    // Every colour taken but the last: the draw lands on it; all taken:
    // the last.
    let mut rng = moo3_core::GameRng::new(1);
    let most: Vec<u8> = (0..COLOURS - 1).collect();
    assert_eq!(draw_colour(&most, &mut rng), COLOURS - 1);
    let all: Vec<u8> = (0..COLOURS).collect();
    assert_eq!(draw_colour(&all, &mut rng), COLOURS - 1);
    let flags_all: Vec<u8> = (1..=FLAGS).collect();
    assert!((1..=FLAGS).contains(&draw_flag(&flags_all, &mut rng)));
}

#[test]
fn a_person_pays_the_grants_to_planets() {
    let mut s = two_races();
    s.empires[1].controller = moo3_sim::Controller::Human;
    s.advance_turn();
    let mut paying = s.clone();
    s.empires[1].budget_items[moo3_sim::empire::GRANTS] = 0;
    paying.empires[1].budget_items[moo3_sim::empire::GRANTS] = 500;
    s.advance_turn();
    paying.advance_turn();
    // Pass 121: the autosaves show item 0 paid in full by a person too.
    assert_eq!(s.empires[1].treasury - paying.empires[1].treasury, 500);
}

#[test]
fn government_areas_raise_their_planets_infrastructure() {
    use moo3_sim::economy::AreaKind;
    let mut s = two_races();
    // Put a government area with the imperial seat on the first owned
    // planet.
    let (star, index) = s
        .galaxy
        .systems
        .iter()
        .enumerate()
        .find_map(|(i, y)| {
            let y = y.as_ref()?;
            let j = y.planets.iter().position(|p| p.owner.is_some())?;
            Some((i, j))
        })
        .unwrap();
    let planet =
        |s: &moo3_sim::GameState| s.galaxy.systems[star].as_ref().unwrap().planets[index].clone();
    {
        let p = &mut s.galaxy.systems[star].as_mut().unwrap().planets[index];
        let r = &mut p.body.regions[0];
        r.areas.0[1] = Some(AreaKind::Government);
        r.area_buildings[1].push(moo3_sim::planet_buildings::IMPERIAL_SEAT);
    }
    assert!(planet(&s)
        .body
        .regions
        .iter()
        .all(|r| r.infrastructure == Fixed::ONE));
    s.advance_turn();
    // Pass 122: the government area's slot 5 pushes `Infrastr` onto its
    // planet and its system, which every region of the planet reads.
    let after: Vec<Fixed> = planet(&s)
        .body
        .regions
        .iter()
        .map(|r| r.infrastructure)
        .collect();
    assert!(after.iter().all(|x| *x > Fixed::ONE), "{after:?}");
    assert!(after.windows(2).all(|w| w[0] == w[1]));
}

/// Two people's empires whose areas do exactly what `edit` gives them:
/// the tables behind infrastructure and calming are cleared first.
fn calm_world(edit: impl FnOnce(&mut moo3_sim::RaceRules)) -> moo3_sim::GameState {
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let mut config = fleet_config();
    let rules = std::sync::Arc::make_mut(config.races.as_mut().unwrap());
    let dea = &mut rules.dea;
    dea.gov_infrastructure = [[Fixed::ZERO; 5]; 4];
    dea.gov_unrest_reduce = [[Fixed::ZERO; 5]; 4];
    dea.gov_dim_ret = [Fixed::ONE; 11];
    dea.mil_dim_ret = [[Fixed::ONE; 4]; 11];
    dea.rec_dim_ret = [[Fixed::ONE; 4]; 11];
    dea.mil_dea = [[Fixed::ZERO; 5]; 3];
    dea.rec_dea = [[Fixed::ZERO; 4]; 2];
    // Each area works at 1; its level is its capacity.
    for row in &mut dea.base_capacity[4..] {
        *row = [5, 1];
    }
    rules.government.governmod = vec![[Fixed::ONE; 11]; 3];
    rules.government.unrest_tax_mod.clear();
    edit(rules);
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    GameState::with_empires(5, &config, &setups)
}

/// The empire screen's regional zoning: natural at the start, one of three
/// policies by order, and part of the state's hash.
#[test]
fn the_regional_zoning_is_ordered() {
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let start = calm_world(|_| {});
    let me = start.empires[1].id;
    assert!(start.empires.iter().all(|e| e.zoning == 1));
    let run = |policy: u8| {
        let mut s = start.clone();
        let r = s.advance(&[CommandBuffer {
            issuer: Issuer::Empire(me),
            turn: s.turn,
            commands: vec![Command::SetZoning { policy }],
        }]);
        (
            s.empire(me).unwrap().zoning,
            r.rejected.len(),
            s.state_hash(),
        )
    };
    let (natural, special, balanced) = (run(1), run(0), run(2));
    assert_eq!((natural.0, natural.1), (1, 0));
    assert_eq!((special.0, special.1), (0, 0));
    assert_eq!((balanced.0, balanced.1), (2, 0));
    assert_ne!(natural.2, special.2);
    assert_ne!(balanced.2, special.2);
    assert_eq!((run(3).0, run(3).1), (1, 1), "there is no fourth policy");
}

/// Forbidding forced labour frees the empire's labourers at once, on its
/// planets and off, and only its own; allowing it again brings none back.
#[test]
fn forbidding_forced_labour_frees_the_labourers() {
    use moo3_sim::labour::Labourer;
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let one = |kind| Labourer {
        kind,
        race: 0,
        species: 1,
    };
    let start = {
        let mut s = calm_world(|_| {});
        for e in &mut s.empires {
            e.labourers = vec![one(5); 3];
        }
        for p in s
            .galaxy
            .systems
            .iter_mut()
            .flatten()
            .flat_map(|y| &mut y.planets)
        {
            if p.owner.is_some() {
                p.labourers = vec![one(7)];
                p.body.regions[0].labourers[0] = vec![one(1)];
            }
        }
        s
    };
    let (me, other) = (start.empires[1].id, start.empires[2].id);
    let held = |s: &moo3_sim::GameState, id| {
        let planets = s.galaxy.systems.iter().flatten().flat_map(|y| &y.planets);
        let on: usize = planets
            .filter(|p| p.owner == Some(id))
            .map(|p| p.labourers.len() + p.body.regions[0].labourers[0].len())
            .sum();
        s.empire(id).unwrap().labourers.len() + on
    };
    assert!(held(&start, me) >= 5 && held(&start, other) >= 5);
    let run = |s: &mut moo3_sim::GameState, allowed: bool| {
        let r = s.advance(&[CommandBuffer {
            issuer: Issuer::Empire(me),
            turn: s.turn,
            commands: vec![Command::SetForcedLabour { allowed }],
        }]);
        assert!(r.rejected.is_empty());
    };
    let (mut yes, mut no) = (start.clone(), start.clone());
    run(&mut yes, true);
    run(&mut no, false);
    assert!(no.empire(me).unwrap().no_labourers && held(&no, me) == 0);
    assert!(held(&no, other) > 0 && held(&yes, me) > 0);
    assert_ne!(yes.state_hash(), no.state_hash());
}

/// A planet nobody owns has room for the viewer's people; an owned one
/// for its owner's, whoever looks.
#[test]
fn an_unowned_planet_shows_its_room_for_the_viewer() {
    let s = calm_world(|_| {});
    let (me, other) = (s.empires[1].id, s.empires[2].id);
    let planets = || s.galaxy.systems.iter().flatten().flat_map(|y| &y.planets);
    let free: Vec<_> = planets().filter(|p| p.owner.is_none()).collect();
    assert!(free
        .iter()
        .any(|p| s.planet_room(p, me, None) > Fixed::ZERO));
    assert!(free.iter().all(|p| s.planet_limit(p) == Fixed::ZERO));
    let home = planets().find(|p| p.owner == Some(me)).unwrap();
    assert!(s.planet_limit(home) > Fixed::ZERO);
    assert_eq!(s.planet_room(home, other, None), s.planet_limit(home));
}

/// The first player's home, a planet of its own in a system one lane away
/// and one in a system further off, each with people in two regions.
fn calm_places(s: &mut moo3_sim::GameState) -> [(moo3_core::StarId, u8); 3] {
    let home = home_planet(s, 1);
    let me = s.empires[1].id;
    let lanes = s.galaxy.lanes.clone();
    let next = |star| {
        lanes
            .iter()
            .any(|l| (l.from, l.to) == (home.0, star) || (l.to, l.from) == (home.0, star))
    };
    let find = |s: &moo3_sim::GameState, near: bool| {
        s.galaxy
            .systems
            .iter()
            .enumerate()
            .filter_map(|(i, y)| Some((moo3_core::StarId(i as u32), y.as_ref()?)))
            .filter(|(star, _)| *star != home.0 && next(*star) == near)
            .find_map(|(star, y)| {
                let free =
                    |p: &&moo3_sim::system::Planet| p.owner.is_none() && p.body.regions.len() > 1;
                Some((star, y.planets.iter().find(free)?.orbit))
            })
            .unwrap()
    };
    let places = [home, find(s, true), find(s, false)];
    for (star, orbit) in places {
        let p = planet_at(s, star, orbit);
        p.owner = Some(me);
        for r in &mut p.body.regions {
            r.areas = Default::default();
            r.area_buildings = Default::default();
            r.people = None;
            r.population = Fixed::ONE;
        }
    }
    places
}

/// How much calmer (or less restless) `with` is than `without` after a
/// turn, at each place, in its first two regions.
fn calmer(
    without: &moo3_sim::GameState,
    with: &moo3_sim::GameState,
    places: [(moo3_core::StarId, u8); 3],
) -> Vec<[Fixed; 2]> {
    let (mut a, mut b) = (without.clone(), with.clone());
    a.advance(&[]);
    b.advance(&[]);
    places
        .into_iter()
        .map(|(star, orbit)| {
            let x = planet_at(&mut a, star, orbit).body.regions.clone();
            let y = &planet_at(&mut b, star, orbit).body.regions;
            [0, 1].map(|r| x[r].unrest - y[r].unrest)
        })
        .collect()
}

#[test]
fn military_areas_calm_region_planet_system_and_the_next() {
    use moo3_sim::economy::AreaKind;
    let mut s = calm_world(|r| r.dea.mil_dea[2] = [1, 2, 4, 8, 16].map(Fixed::from_int));
    let places = calm_places(&mut s);
    let mut with = s.clone();
    let home = planet_at(&mut with, places[0].0, places[0].1);
    home.body.regions[0].areas.0[0] = Some(AreaKind::Military);
    let f = Fixed::from_int;
    // Its own region 1, the planet 2 and 4, the system 8 and 16, and one
    // lane away 16 again.
    assert_eq!(
        calmer(&s, &with, places),
        [[f(31), f(30)], [f(16), f(16)], [f(0), f(0)]]
    );
}

#[test]
fn recreation_areas_calm_by_their_tourism_column() {
    use moo3_sim::economy::AreaKind;
    let mut s = calm_world(|r| {
        r.dea.rec_dea = [[100; 4], [1, 2, 4, 8]].map(|c| c.map(Fixed::from_int));
        // Two areas reaching one system do a quarter each.
        r.dea.rec_dim_ret[2][3] = Fixed::from_ratio(1, 4).unwrap();
    });
    let places = calm_places(&mut s);
    let area = |s: &mut moo3_sim::GameState, at: (moo3_core::StarId, u8)| {
        let p = planet_at(s, at.0, at.1);
        p.body.regions[0].areas.0[0] = Some(AreaKind::Recreation);
    };
    let f = Fixed::from_int;
    let mut with = s.clone();
    area(&mut with, places[0]);
    assert_eq!(
        calmer(&s, &with, places),
        [[f(15); 2], [f(8); 2], [f(0); 2]]
    );
    // One in the next system too: each system now has two that reach it,
    // its own and its neighbour's, which give 8 / 4 each.
    area(&mut with, places[1]);
    assert_eq!(
        calmer(&s, &with, places)[..2],
        [[f(1 + 2 + 4 + 2 + 2); 2], [f(1 + 2 + 4 + 2 + 2); 2]]
    );
}

#[test]
fn an_imperial_seat_reaches_one_lane_away() {
    use moo3_sim::economy::AreaKind;
    let mut s = calm_world(|r| r.dea.gov_infrastructure[3] = [Fixed::ONE; 5]);
    let places = calm_places(&mut s);
    // Somebody else's planet in the next system gets nothing.
    let home = planet_at(&mut s, places[0].0, places[0].1);
    home.body.regions[0].areas.0[0] = Some(AreaKind::Government);
    home.body.regions[0].area_buildings[0] = vec![moo3_sim::planet_buildings::IMPERIAL_SEAT];
    let mut theirs = s.clone();
    planet_at(&mut theirs, places[1].0, places[1].1).owner = Some(s.empires[2].id);
    s.advance(&[]);
    theirs.advance(&[]);
    let infrastructure = |s: &mut moo3_sim::GameState| {
        places.map(|(star, orbit)| planet_at(s, star, orbit).body.regions[0].infrastructure)
    };
    let [seat, next, far] = infrastructure(&mut s);
    assert!(seat > Fixed::ONE && next > Fixed::ONE, "{seat:?} {next:?}");
    assert_eq!(far, Fixed::ONE);
    assert_eq!(infrastructure(&mut theirs)[1], Fixed::ONE);
}

#[test]
fn the_unrest_budget_calms_the_restless_this_turn() {
    let mut s = calm_world(|r| r.government.transfer_loss = vec![Fixed::ZERO; 4]);
    let places = calm_places(&mut s);
    let p = planet_at(&mut s, places[1].0, places[1].1);
    p.economy.gross_product = 200;
    p.body.regions[0].unrest = Fixed::from_int(30);
    let mut with = s.clone();
    with.empires[1].budget_items[moo3_sim::empire::UNREST] = 20;
    // 20 AU on a gross product of 200 is 10 points, for every region of
    // the only planet that was restless.
    let f = Fixed::from_int;
    assert_eq!(
        calmer(&s, &with, places),
        [[f(0); 2], [f(10); 2], [f(0); 2]]
    );
}

#[test]
fn tax_unrest_counts_twice() {
    let taxed = |per: i64| {
        calm_world(|r| {
            r.government.unrest_tax_mod = vec![(-100, -per), (0, per)];
            r.government.total_tax = [0; 11];
        })
    };
    let (mut free, mut taxed) = (taxed(0), taxed(1));
    let places = calm_places(&mut free);
    calm_places(&mut taxed);
    let more = calmer(&taxed, &free, places)[0][0];
    let mut after = taxed.clone();
    after.advance(&[]);
    let rate = planet_at(&mut after, places[0].0, places[0].1).tax_rate
        + after.empires[1].taxes.system
        + after.empires[1].taxes.empire;
    let points = (rate * Fixed::from_int(100)).round();
    assert!(points > 0);
    assert_eq!(more, Fixed::from_int(points * 2));
}

/// The original runs a person's own AI player as their turn opens
/// (`0x4ac4b0`), so what unrest a turn leaves behind has moved the planet's tax
/// rate by the time they see it, and ending the turn does not move it for
/// that unrest again (9.8).
#[test]
fn a_persons_viceroy_answers_as_the_turn_opens() {
    use moo3_sim::{Command, CommandBuffer, Controller, Issuer};
    // The planet is restless before the turn and calm after it. Calm asks
    // for a lower rate here and unrest for a higher one, which tells when
    // the viceroy looked.
    let mut s = calm_world(|r| r.government.unrest_tax_adjustment = vec![(0, -40), (99, 90)]);
    let (star, orbit) = calm_places(&mut s)[0];
    let me = s.empires[1].id;
    let rate = |s: &moo3_sim::GameState| {
        let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
        let p = system.planets.iter().find(|p| p.orbit == orbit).unwrap();
        let unrest = moo3_sim::government::planet_unrest(&p.body.regions).trunc();
        ((p.tax_rate * Fixed::from_int(1000)).round(), unrest)
    };
    planet_at(&mut s, star, orbit).tax_rate = Fixed::from_ratio(300, 1000).unwrap();
    for r in &mut planet_at(&mut s, star, orbit).body.regions {
        r.unrest = Fixed::from_int(60);
    }
    assert_eq!(rate(&s), (300, 60));
    // One turn: one step, for the unrest it left, seen as the next opens.
    let step = |s: &moo3_sim::GameState, orders: &[CommandBuffer]| {
        let mut s = s.clone();
        s.advance(orders);
        rate(&s)
    };
    let (now, unrest) = step(&s, &[]);
    assert_eq!(unrest, 0);
    assert!((289..=291).contains(&now), "{now}");
    // Their turn had opened, so a computer that takes over does not step
    // for them a second time; its own planets' viceroys run with the turn.
    let left = CommandBuffer {
        issuer: Issuer::System,
        turn: s.turn,
        commands: vec![Command::SetController {
            empire: me,
            controller: Controller::Ai,
        }],
    };
    let mut taken = s.clone();
    taken.advance(&[left]);
    assert_eq!(rate(&taken).0, 300);
    taken.advance(&[]);
    assert!((289..=291).contains(&rate(&taken).0), "{:?}", rate(&taken));
    // The person's order for the planet comes after its viceroy's.
    let mine = CommandBuffer {
        issuer: Issuer::Empire(me),
        turn: s.turn,
        commands: vec![Command::SetPlanetTax {
            star,
            orbit,
            rate: 200,
        }],
    };
    assert_eq!(step(&s, &[mine]).0, 200);
}

#[test]
fn restless_regions_make_less() {
    use moo3_sim::economy::AreaKind;
    let mut s = calm_world(|_| {});
    let places = calm_places(&mut s);
    let (star, orbit) = places[0];
    planet_at(&mut s, star, orbit).body.regions[0].areas.0[0] = Some(AreaKind::Mine);
    let mut restless = s.clone();
    planet_at(&mut restless, star, orbit).body.regions[0].unrest_state = 3;
    s.advance(&[]);
    restless.advance(&[]);
    let mined = |s: &mut moo3_sim::GameState| planet_at(s, star, orbit).economy.minerals;
    assert!(mined(&mut restless) < mined(&mut s));
}

/// A region works the turn in the unrest it had, and comes to its new unrest
/// after that (planet slot 359 of the star turn, `0x699630`, after the
/// treasury turn `0x673a20`). Until network protocol 63 it was the other way
/// round, so a tax rise cost food and money a turn too early.
#[test]
fn unrest_comes_after_the_turns_work() {
    use moo3_sim::economy::AreaKind;
    // Whatever the dice, every region goes `step` states up.
    let check = |step| {
        let mut row = vec![step; 30];
        row[0] = 1000;
        vec![row]
    };
    let mut s = calm_world(|r| r.government.unrest_check = check(0));
    let (star, orbit) = calm_places(&mut s)[0];
    let region = &mut planet_at(&mut s, star, orbit).body.regions[0];
    region.areas.0[0] = Some(AreaKind::Mine);
    let mut angry = s.clone();
    let mut rules = s.races.clone().unwrap();
    std::sync::Arc::make_mut(&mut rules).government.unrest_check = check(1);
    angry.races = Some(rules);
    let past = moo3_sim::PastRules {
        unrest_before_work: true,
        ..Default::default()
    };
    let play = |s: &moo3_sim::GameState, rules| {
        let mut s = s.clone();
        s.advance_by(&[], rules);
        let p = planet_at(&mut s, star, orbit);
        (p.body.regions[0].unrest_state, p.economy.minerals)
    };
    let (calm, mined) = play(&s, Default::default());
    assert_eq!(calm, 0);
    let (state, after) = play(&angry, Default::default());
    assert_eq!(state, 1);
    assert_eq!(after, mined, "it worked as a calm region");
    let (state, before) = play(&angry, past);
    assert_eq!(state, 1);
    assert!(before < mined);
}

#[test]
fn harvesters_need_someone_to_eat() {
    // The first race as a Harvester one.
    let world = |hunger: i64| {
        calm_world(|r| {
            let bad = &mut r.government.unrest_bad;
            bad.clear();
            bad.resize(13, Fixed::ZERO);
            bad[12] = Fixed::from_int(hunger);
            let was = r.races[0].species;
            let mut h = r
                .habitability
                .iter()
                .find(|h| h.species == was)
                .unwrap()
                .clone();
            h.species = 5;
            r.habitability.retain(|h| h.species != 5);
            r.habitability.push(h);
            r.races[0].species = 5;
            r.races[0].food_value = Some(1.0);
        })
    };
    let (mut fed, mut hungry) = (world(0), world(20));
    let places = calm_places(&mut fed);
    calm_places(&mut hungry);
    // Nothing for the first turn's adviser to spend its unrest item on.
    for s in [&mut fed, &mut hungry] {
        let home = planet_at(s, places[0].0, places[0].1);
        for r in &mut home.body.regions {
            r.unrest = Fixed::ZERO;
        }
    }
    let f = Fixed::from_int;
    assert_eq!(calmer(&hungry, &fed, places), [[f(20); 2]; 3]);
    // Others in the second region: some are eaten, and nobody is angry.
    for s in [&mut fed, &mut hungry] {
        let p = planet_at(s, places[0].0, places[0].1);
        p.body.regions[1].people = Some(moo3_sim::system::People {
            species: 5,
            race: 99,
        });
    }
    assert_eq!(calmer(&hungry, &fed, places)[0], [f(0); 2]);
}

#[test]
fn real_homeworld_moons_help_their_mines() {
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let races = RaceRules::new(&g, 2);
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(races.clone()),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..4)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let s = GameState::with_empires(13, &config, &setups);
    let mine = moo3_sim::modifiers::Tag::new("MineEff");
    let mut helped = 0;
    for e in &s.empires {
        let info = races.race(e.race).unwrap();
        let home = s
            .galaxy
            .systems
            .iter()
            .flatten()
            .flat_map(|y| &y.planets)
            .find(|p| p.owner == Some(e.id))
            .unwrap();
        let fx = moo3_sim::homeworld::moon_effects(&races, &info, 0, home, &[]);
        // Only ever additions, and only when a moon is better.
        assert!(
            fx.iter()
                .all(|x| x.op == moo3_sim::modifiers::Combine::Add
                    && x.value > moo3_core::Fixed::ZERO)
        );
        assert!(!home.moons.is_empty() || fx.is_empty());
        helped += usize::from(fx.iter().any(|x| x.tag == mine));
    }
    // The homeworld templates give each a moon richer in minerals.
    assert!(helped > 0, "no homeworld moon helped its mines");
}

/// Order 94: in a timed game, the segment of the turn's time a person
/// ended it in moves their debt rate by the `InterestRateAdjust` table;
/// the computer issues none, and segments past 10 are refused.
#[test]
fn real_turn_time_moves_the_debt_rate() {
    use moo3_sim::{
        Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    // The table's shape: a debt row that climbs from paying less early
    // to paying more late.
    assert!(g.interest.debt[0] < Fixed::ZERO);
    assert!(g.interest.debt[9] > Fixed::ZERO);
    assert!(g.interest.debt.windows(2).all(|w| w[0] <= w[1]));
    let config = GalaxyConfig {
        star_count: 30,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = [Controller::Human, Controller::Ai]
        .into_iter()
        .enumerate()
        .map(|(i, controller)| EmpireSetup {
            name: format!("E{i}"),
            controller,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(3, &config, &setups);
    let me = s.empires[1].id;
    let base = moo3_sim::spending::debt_rate();
    s.advance(&[]);
    let order = |segment, turn| CommandBuffer {
        issuer: Issuer::Empire(me),
        turn,
        commands: vec![Command::TurnTimeUsed { segment }],
    };
    let r = s.advance(&[order(1, s.turn)]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    assert!(moo3_sim::spending::empire_debt_rate(&s.empires[1]) < base);
    let r = s.advance(&[order(10, s.turn)]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    assert!(moo3_sim::spending::empire_debt_rate(&s.empires[1]) > base);
    // It stays until the next order; 0 puts it back.
    s.advance(&[]);
    assert!(moo3_sim::spending::empire_debt_rate(&s.empires[1]) > base);
    let r = s.advance(&[order(11, s.turn)]);
    assert_eq!(r.rejected.len(), 1);
    s.advance(&[order(0, s.turn)]);
    assert_eq!(moo3_sim::spending::empire_debt_rate(&s.empires[1]), base);
}

/// A new galaxy's planets get regional and planetary specials from
/// `Specials.txt`, at most two each, of the kinds the tables make.
#[test]
fn real_planets_get_specials() {
    use moo3_sim::specials::{Class, SpecialRules, MOST};
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let make = |setting: u8| {
        let config = GalaxyConfig {
            star_count: 120,
            systems: Some(std::sync::Arc::new(g.stars.clone())),
            races: Some(RaceRules::new(&g, 2)),
            planet_specials: Some(SpecialRules::new(&g, setting)),
            ..GalaxyConfig::default()
        };
        let setups: Vec<_> = (0..3)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: Controller::Ai,
                start: Default::default(),
                race: i,
                banner: Default::default(),
                picks: None,
            })
            .collect();
        GameState::with_empires(21, &config, &setups)
    };
    let count = |s: &GameState| {
        let (mut planets, mut regional, mut planetary) = (0, 0, 0);
        for sys in s.galaxy.systems.iter().flatten() {
            for p in &sys.planets {
                planets += 1;
                let r: usize = p.body.regions.iter().map(|r| r.specials.len()).sum();
                assert!(r + p.specials.len() <= MOST);
                for sp in p.body.regions.iter().flat_map(|r| &r.specials) {
                    assert!(!matches!(sp.class, Class::AntaranX | Class::Guardian));
                    // A found event special loses its name.
                    let named = sp.name.0[0] == b's';
                    assert!(
                        named || (sp.class == Class::Event && sp.flags[0] == 1),
                        "{sp:?}"
                    );
                }
                for sp in &p.specials {
                    assert!(matches!(
                        sp.class,
                        Class::Generic | Class::Terraform | Class::SplinterColony
                    ));
                }
                regional += r;
                planetary += p.specials.len();
            }
        }
        (planets, regional, planetary)
    };
    let average = make(moo3_data::rules::specials::AVERAGE);
    let (planets, regional, planetary) = count(&average);
    assert!(planets > 100);
    // Some of each, but far fewer than one a planet.
    assert!(
        regional > 0 && regional < planets / 2,
        "{regional} of {planets}"
    );
    assert!(
        planetary > 0 && planetary < planets / 2,
        "{planetary} of {planets}"
    );
    let more = make(moo3_data::rules::specials::MORE);
    let (_, r_more, p_more) = count(&more);
    assert!(r_more + p_more > regional + planetary);
    // The same seed makes the same specials.
    assert_eq!(
        average.state_hash(),
        make(moo3_data::rules::specials::AVERAGE).state_hash()
    );
}

/// A homeworld is a new planet put in the place of the one that was there,
/// after the galaxy's specials (`0x404780`: `0x6c8240` for every planet,
/// then `0x405260`), so it never has any; what else lies in the home
/// system is found at once. Nobody is told of those finds: the SitRep is
/// shut while a game is made (`0x587990` to `0x587980`, `0x4c62d0`).
#[test]
fn real_homeworlds_have_no_specials_and_home_finds_go_unreported() {
    use moo3_sim::reports::kind::{SPECIAL_DISCOVERED, SPLINTER_COLONY};
    use moo3_sim::specials::{Class, Extra, SpecialRules};
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let config = GalaxyConfig {
        star_count: 120,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        planet_specials: Some(SpecialRules::new(&g, moo3_data::rules::specials::MORE)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..8)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut home_finds = 0;
    for seed in 1..7 {
        let s = GameState::with_empires(seed, &config, &setups);
        for e in &s.empires {
            let home = s.galaxy.systems[e.home.unwrap().0 as usize]
                .as_ref()
                .unwrap();
            for p in &home.planets {
                let regions = p.body.regions.iter().flat_map(|r| &r.specials);
                let all: Vec<_> = p.specials.iter().chain(regions).collect();
                if Some(p.orbit) == e.capital {
                    assert!(all.is_empty(), "seed {seed} {}: {all:?}", e.name);
                }
                assert!(all.iter().all(|x| x.flags[0] == 1), "seed {seed}");
                home_finds += all.len();
            }
        }
        // Without the Guardian the one artifact out is an Antaran X's
        // still on its planet, or found and held.
        let left = s
            .galaxy
            .systems
            .iter()
            .flatten()
            .flat_map(|s| &s.planets)
            .flat_map(|p| &p.body.regions)
            .flat_map(|r| &r.specials)
            .filter(|x| x.class == Class::AntaranX && x.extra != Extra::AntaranX(0xff))
            .count();
        let out = s.antarans.claimed.iter().filter(|c| **c).count();
        assert!(out <= left, "seed {seed}: {out} artifacts out, {left} left");
        let told = |k: &str| k == SPECIAL_DISCOVERED || k == SPLINTER_COLONY;
        assert!(!s.reports.iter().any(|r| told(&r.kind)), "seed {seed}");
    }
    assert!(home_finds > 20, "{home_finds}");
}

/// With the premade designs the Guardian holds a big planet in each
/// Antaran X system that has one, keeps it with no people, and lets it go
/// once its ship is gone, its artifact to the empires there.
#[test]
fn real_guardians_hold_antaran_x_planets_until_their_ships_fall() {
    use moo3_sim::guardian::{GUARDIAN, MIN_REGIONS};
    use moo3_sim::specials::{Class, Extra, Found, SpecialRules};
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 120,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        planet_specials: Some(SpecialRules::new(&g, moo3_data::rules::specials::AVERAGE)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(4, &config, &setups);
    let guarded = |s: &GameState| -> Vec<(moo3_core::StarId, u8, u8)> {
        let mut out = Vec::new();
        for (i, sys) in s.galaxy.systems.iter().enumerate() {
            for p in sys.iter().flat_map(|x| &x.planets) {
                for sp in &p.specials {
                    if let Extra::Guardian { field_40, .. } = sp.extra {
                        out.push((moo3_core::StarId(i as u32), p.orbit, field_40));
                    }
                }
            }
        }
        out
    };
    let list = guarded(&s);
    assert!(!list.is_empty() && list.len() <= 5);
    assert!(list.iter().filter(|g| g.2 != 0xff).count() <= 1);
    for &(star, orbit, k) in &list {
        assert!(s.galaxy.antaran_x.contains(&star));
        let p = s.galaxy.systems[star.0 as usize]
            .as_ref()
            .unwrap()
            .planets
            .iter()
            .find(|p| p.orbit == orbit)
            .unwrap();
        assert_eq!(p.owner, Some(GUARDIAN));
        assert!(p.body.regions.len() > MIN_REGIONS);
        assert_eq!(p.specials.len(), 1);
        assert_eq!(p.specials[0].class, Class::Guardian);
        if k != 0xff {
            assert!(s.antarans.claimed[usize::from(k)]);
        }
        let ships = s
            .fleets
            .ships
            .iter()
            .filter(|x| x.owner == GUARDIAN && x.star == star)
            .count();
        assert_eq!(ships, 1);
        assert!(s.design(GUARDIAN, 0).is_some());
    }
    // A few turns on, still held: no people, but no loss.
    for _ in 0..3 {
        s.advance_turn();
    }
    let still = guarded(&s);
    for &(star, orbit, _) in &list {
        let p = s.galaxy.systems[star.0 as usize]
            .as_ref()
            .unwrap()
            .planets
            .iter()
            .find(|p| p.orbit == orbit)
            .unwrap();
        assert_eq!(p.owner, Some(GUARDIAN));
    }
    // The ship falls and an empire's task force is there when it is found.
    let (star, orbit, k) = *still.iter().find(|g| g.2 != 0xff).unwrap_or(&still[0]);
    for x in &mut s.fleets.ships {
        if x.owner == GUARDIAN && x.star == star {
            x.gone = true;
        }
    }
    let me = s.empires[1].id;
    let tf = s
        .fleets
        .task_forces
        .iter_mut()
        .find(|t| t.owner == me && !t.disbanded)
        .unwrap();
    tf.star = star;
    tf.travel = None;
    let mark_found = |s: &mut GameState| {
        s.galaxy.systems[star.0 as usize]
            .as_mut()
            .unwrap()
            .planets
            .iter_mut()
            .find(|p| p.orbit == orbit)
            .unwrap()
            .specials[0]
            .flags[0] = 1;
    };
    mark_found(&mut s);
    s.fog.found.clear();
    s.free_guardians();
    let p = s.galaxy.systems[star.0 as usize]
        .as_ref()
        .unwrap()
        .planets
        .iter()
        .find(|p| p.orbit == orbit)
        .unwrap();
    assert_eq!(p.owner, None);
    assert!(matches!(
        p.specials[0].extra,
        Extra::Guardian { field_40: 0xff, .. }
    ));
    if k != 0xff {
        assert!(s.fog.found.contains(&(me, Found::Artifact(k))));
    }
}

#[test]
#[allow(clippy::unwrap_used)]
fn real_games_raise_reports_the_report_table_knows() {
    use moo3_sim::specials::SpecialRules;
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let rules = install.rules().unwrap();
    let g = rules.game_rules().unwrap();
    let types = moo3_data::rules::sitrep::load(&rules).unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 120,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 3)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        planet_specials: Some(SpecialRules::new(&g, moo3_data::rules::specials::AVERAGE)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..3)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(6, &config, &setups);
    let mut all = Vec::new();
    let mut built = 0;
    for _ in 0..40 {
        let reports = s.advance_turn().reports;
        for e in &s.empires {
            // What its planets built comes before what the spies and battles
            // did.
            let own = reports.iter().filter(|r| r.empire == e.id);
            let own: Vec<_> = own.collect();
            let done = |r: &&moo3_sim::reports::Report| r.kind.ends_with("ConstructionComplete");
            let later = own.iter().position(|r| {
                let spies = r.kind.starts_with("Spy") && r.kind != "SpyBuilt";
                spies || r.kind.starts_with("SB") || r.kind.starts_with("Unrest")
            });
            let later = later.unwrap_or(own.len());
            assert!(!own[later..].iter().any(done), "{own:?}");
            built += own.iter().filter(|r| done(r)).count();
        }
        all.extend(reports);
    }
    assert!(built > 0);
    assert!(s.reports.is_empty());
    // Finding the home systems' specials alone reports something.
    assert!(all
        .iter()
        .any(|r| r.kind == moo3_sim::reports::kind::SPECIAL_DISCOVERED));
    // A senate proposal's (`OSP...SRP`) has no row, nor has a sabotaged
    // project's, so they are never shown.
    let proposal = |k: &str| {
        k.starts_with("OSP") && k.ends_with("SRP")
            || k == moo3_sim::reports::kind::TECH_OVERRUN_UNKNOWN
    };
    for r in &all {
        assert!(
            moo3_data::rules::sitrep::find(&types, &r.kind).is_some() || proposal(&r.kind),
            "{}",
            r.kind
        );
        assert!(s.empires.iter().any(|e| e.id == r.empire), "{r:?}");
    }
}

#[test]
#[allow(clippy::unwrap_used)]
fn a_conqueror_of_an_empires_last_planet_takes_its_artifacts() {
    use moo3_core::EmpireId;
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let rules = install.unwrap().rules().unwrap();
    let g = rules.game_rules().unwrap();
    assert!(
        g.diplomacy.moral_outrage.len() > 1,
        "MoralOutrage has CulturalGenocide"
    );
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(2, &config, &setups);
    let (victim, by) = (EmpireId(1), EmpireId(2));
    s.antarans.holders[0].push(victim);
    s.capital_taken(victim, by);
    assert!(s.antarans.holders[0].contains(&by));
    let told: Vec<_> = s
        .reports
        .iter()
        .map(|r| (r.empire, r.kind.as_str()))
        .collect();
    assert!(told.contains(&(by, moo3_sim::reports::kind::EMPIRE_KILLED)));
    assert!(!told.iter().any(|t| t.0 == victim));
}

/// From turn 11 a computer empire chooses an enemy: an empire whose
/// artifacts would complete its five, weighed far above no one late in
/// the game; the choice lowers its casus belli towards it and is noted,
/// and kept while the artifacts still fit.
#[test]
fn a_computer_empire_chooses_an_enemy() {
    use moo3_sim::{Command, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer};
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("Synth {i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(3, &GalaxyConfig::default(), &setups);
    let (me, other) = (s.empires[1].id, s.empires[2].id);
    let mut rng = s.rng(1, 9);
    // Before the original's turn 11, nothing.
    s.turn = 9;
    assert!(moo3_sim::military_ai::fight_target(&s, me, &mut rng).is_empty());
    // No one to weigh: it notes no one.
    s.turn = 150;
    assert_eq!(
        moo3_sim::military_ai::fight_target(&s, me, &mut rng),
        vec![Command::SetFightTarget { empire: None }]
    );
    let party = |id| moo3_sim::diplomacy::Party {
        id,
        species: 0,
        government: 0,
        no_slaves: false,
        mods: Default::default(),
        gross_product: 0,
        research: 0,
        taxes: 0,
        series: 0,
        member: false,
        stars: Default::default(),
    };
    moo3_sim::diplomacy::establish(
        &mut s.diplomacy,
        &Default::default(),
        &party(me),
        &party(other),
        1,
    );
    for (k, list) in s.antarans.holders.iter_mut().enumerate() {
        list.push(if k < 3 { me } else { other });
    }
    s.antarans.claimed[0] = false;
    let cb = |s: &GameState| {
        s.diplomacy
            .relation(me, other)
            .and_then(|r| r.side(me))
            .unwrap()
            .casus_belli
    };
    let before = cb(&s);
    // Weight: -cb / 3, place 1 x 20, and 200 for completing the five; no
    // one's (at most 20) falls under the list's floor.
    let w = (-before / 3) + 20 + 200;
    let orders = moo3_sim::military_ai::fight_target(&s, me, &mut rng);
    assert_eq!(
        orders,
        vec![
            Command::AddCasusBelli {
                toward: other,
                value: -w,
            },
            Command::SetFightTarget {
                empire: Some(other)
            },
        ]
    );
    // The turn runs the same choice among its own orders.
    let report = s.advance(&[]);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    for o in &orders {
        assert!(report.applied.contains(&(Issuer::Empire(me), o.clone())));
    }
    assert_eq!(s.empire(me).unwrap().fight, Some(other));
    assert!(
        cb(&s) < before,
        "the casus belli fell: {} to {}",
        before,
        cb(&s)
    );
    // Chosen already, and the artifacts still fit: it keeps the choice.
    assert!(moo3_sim::military_ai::fight_target(&s, me, &mut rng).is_empty());
}

/// With the real install, a planet deep in debt scraps its system ships,
/// defences, improvements and areas, and its owner is told; one that pays
/// its way keeps them.
#[test]
fn real_planets_scrap_what_they_cannot_keep_up() {
    use moo3_sim::fleet::HullKind;
    use moo3_sim::reports::kind::{ECON_MAINT_SCRAP, SECURITY_MAINT_SCRAP};
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 30,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setup = EmpireSetup {
        name: "One".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    };
    let mut s = GameState::with_empires(3, &config, &[setup]);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap().0 as usize;
    let orbit = s.empires[1].capital.unwrap();
    let told = |r: &moo3_sim::TurnReport, kind: &str| {
        r.reports
            .iter()
            .filter(|r| r.empire == me && r.kind == kind)
            .count()
    };
    let areas = |s: &GameState| -> usize {
        let system = s.galaxy.systems[home].as_ref().unwrap();
        let p = system.planets.iter().find(|p| p.orbit == orbit).unwrap();
        p.body.regions.iter().map(|r| r.areas.iter().count()).sum()
    };
    // Twenty ships the home planet has to pay for.
    let design = s.empires[1].designs[0].clone();
    s.empires[1].designs.push(moo3_sim::fleet::Design {
        kind: HullKind::System,
        cost: moo3_core::Fixed::from_int(2000),
        ..design
    });
    let index = u16::try_from(s.empires[1].designs.len() - 1).unwrap();
    let mut ship = s
        .fleets
        .ships
        .iter()
        .find(|x| x.owner == me)
        .unwrap()
        .clone();
    ship.design = index;
    ship.task_force = None;
    ship.star = moo3_core::StarId(home as u32);
    s.fleets.ships.extend(vec![ship; 20]);
    let hulls = |s: &GameState| {
        let mine = s.fleets.ships.iter().filter(|x| x.owner == me);
        mine.filter(|x| x.design == index && !x.gone).count()
    };
    let budget = |s: &mut GameState, balance| {
        let system = s.galaxy.systems[home].as_mut().unwrap();
        let p = system.planets.iter_mut().find(|p| p.orbit == orbit);
        p.unwrap().budget.balance = balance;
    };
    // With plenty to pay from, nothing goes.
    budget(&mut s, 1_000_000);
    let r = s.advance(&[]);
    assert_eq!(
        told(&r, ECON_MAINT_SCRAP) + told(&r, SECURITY_MAINT_SCRAP),
        0
    );
    assert_eq!(hulls(&s), 20);
    let had = areas(&s);
    assert!(had > 0);
    // With nothing, nearly all of it does.
    budget(&mut s, -1_000_000);
    let r = s.advance(&[]);
    assert_eq!(told(&r, ECON_MAINT_SCRAP), 1);
    assert_eq!(told(&r, SECURITY_MAINT_SCRAP), 1);
    assert!(hulls(&s) < 10, "{}", hulls(&s));
    assert!(areas(&s) < had, "{} of {had}", areas(&s));
}

/// With the real install, a computer empire deep in debt cuts its
/// maintenance budget and its military scraps what that no longer pays
/// for, reserves first; one that pays its way scraps nothing, and
/// neither does a person, whose maintenance budget follows their upkeep.
#[test]
fn real_empires_scrap_what_they_cannot_maintain() {
    use moo3_sim::ground::Trooper;
    use moo3_sim::reports::kind::MILITARY_MAINT_RESERVE_SCRAP as SCRAP;
    use moo3_sim::{Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 30,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setup = |controller| EmpireSetup {
        name: "One".into(),
        controller,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    };
    let told = |r: &moo3_sim::TurnReport, e| {
        r.reports
            .iter()
            .filter(|r| r.empire == e && r.kind == SCRAP)
            .count()
    };
    let ships = |s: &GameState, e| {
        s.fleets
            .ships
            .iter()
            .filter(|x| x.owner == e && !x.gone)
            .count()
    };
    for controller in [Controller::Ai, Controller::Human] {
        // A game whose empire has more by then than the ships it never scraps.
        let mut s = GameState::with_empires(1, &config, &[setup(controller)]);
        let me = s.empires[1].id;
        // Twenty turns of paying its way: nothing is scrapped, and the
        // budget is what the units cost.
        for _ in 0..20 {
            let owed = s.unit_upkeep(me);
            let r = s.advance(&[]);
            assert_eq!(told(&r, me), 0, "{controller:?} turn {}", s.turn);
            if controller == Controller::Human {
                assert_eq!(s.empires[1].maintenance, s.unit_upkeep(me));
            } else {
                assert_eq!(s.empires[1].maintenance, owed);
            }
        }
        assert!(ships(&s, me) > 0);
        // A debt far past what it can draw on.
        s.empires[1].treasury = -100_000_000;
        let had = ships(&s, me);
        if controller == Controller::Human {
            // A person's budget is not cut for them.
            let r = s.advance(&[]);
            assert_eq!(told(&r, me), 0);
            assert!(ships(&s, me) >= had);
            continue;
        }
        // And a thousand recruits in the pool.
        s.empires[1]
            .troop_pool
            .extend(vec![Some(Trooper::default()); 1000]);
        let owed = s.unit_upkeep(me);
        let r = s.advance(&[]);
        let pool = s.empires[1].troop_pool.iter().flatten().count();
        assert_eq!(told(&r, me), 1);
        assert!(owed > 1);
        // Ships in service count for a fifth of what they cost, so a
        // budget of nothing scraps everything.
        assert!(pool < 10, "{pool} left in the pool");
        assert!(ships(&s, me) < had, "{} ships of {had} left", ships(&s, me));
        assert!(s.fleets.task_forces.iter().all(|t| t.owner != me
            || !t.active()
            || t.rings.core.len() + t.rings.escorts.len() + t.rings.pickets.len() > 0));
        eprintln!(
            "owed {owed}: {} of {had} ships left, {pool} in the pool",
            ships(&s, me)
        );
    }
}

/// With the real install, a system's own defences count as defenders
/// when the military weighs a threat to it (`0x632260`), and an empire
/// gathers its fleets at its capital and at its Mobilization Centers
/// (empire slot 205).
#[test]
fn real_systems_count_their_own_defences() {
    use moo3_sim::military_ai::{deploy, gathering_systems, system_guard};
    use moo3_sim::modifiers::Tag;
    use moo3_sim::{
        Command, Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let me = s.empires[1].id;
    let them = s.empires[2].id;
    let home = s.empires[1].home.unwrap();
    let h = home.0 as usize;
    let theirs = s.empires[2].home.unwrap().0 as usize;
    // Each gathers at its own capital's system.
    assert_eq!(gathering_systems(&s, me), vec![h]);
    assert_eq!(gathering_systems(&s, them), vec![theirs]);
    // A colony elsewhere is not a gathering system until it has a
    // Mobilization Center.
    let other = (0..s.galaxy.systems.len())
        .find(|&i| {
            i != h
                && i != theirs
                && s.galaxy.systems[i]
                    .as_ref()
                    .is_some_and(|x| x.planets.iter().any(|p| p.owner.is_none()))
        })
        .unwrap();
    let colony = |s: &mut GameState| {
        s.galaxy.systems[other]
            .as_mut()
            .unwrap()
            .planets
            .iter_mut()
            .find(|p| p.owner.is_none() || p.owner == Some(me))
            .unwrap()
            .buildings
            .push(Tag::new("MoblCent"))
    };
    s.galaxy.systems[other]
        .as_mut()
        .unwrap()
        .planets
        .iter_mut()
        .find(|p| p.owner.is_none())
        .unwrap()
        .owner = Some(me);
    assert_eq!(gathering_systems(&s, me), vec![h]);
    colony(&mut s);
    let mut both = vec![h, other];
    both.sort_unstable();
    assert_eq!(gathering_systems(&s, me), both);
    assert_eq!(gathering_systems(&s, them), vec![theirs]);

    // The system's guard: its system warships' hull points.
    let bare = system_guard(&s, me, h);
    let system = s.empires[1]
        .designs
        .iter()
        .position(|d| !d.deleted && d.kind == moo3_sim::fleet::HullKind::System && d.mission < 7);
    let mut guard = bare;
    if let Some(d) = system {
        let hull = s.empires[1].designs[d].combat.defenses.hull;
        assert!(hull > moo3_core::Fixed::ZERO);
        let id = moo3_core::ShipId(s.fleets.ships.len() as u32);
        s.fleets.ships.push(moo3_sim::fleet::Ship {
            id,
            owner: me,
            design: d as u16,
            star: home,
            task_force: None,
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        });
        guard += hull;
        assert_eq!(system_guard(&s, me, h), guard);
    }
    // Another empire's ships and its own elsewhere add nothing.
    assert_eq!(system_guard(&s, them, h), moo3_core::Fixed::ZERO);
    // And the defences of its least defended planet there: bases on
    // every one of its planets raise it, bases on all but one do not.
    let arm = |s: &mut GameState, skip: usize| {
        let mut n = 0;
        for p in s.galaxy.systems[h]
            .as_mut()
            .unwrap()
            .planets
            .iter_mut()
            .filter(|p| p.owner == Some(me))
        {
            n += 1;
            if n > skip {
                p.buildings.extend(vec![Tag::new("MisBase1"); 40]);
            }
        }
        n
    };
    let planets = arm(&mut s, 1);
    if planets > 1 {
        assert_eq!(system_guard(&s, me, h), guard);
    }
    let mut before = s.clone();
    arm(&mut s, 0);
    let armed = system_guard(&s, me, h);
    assert!(armed > guard, "{armed:?} against {guard:?}");

    // Their task forces at its home threaten it. Unarmed, it sends or
    // forms defenders; armed past three times the threat, it does not.
    let defends = |c: &Command| {
        matches!(
            c,
            Command::SetDuty { kind: 3, .. } | Command::FormTaskForceFor { kind: 3, .. }
        )
    };
    let design = s.empires[1]
        .designs
        .iter()
        .position(|d| !d.deleted && d.kind == moo3_sim::fleet::HullKind::Star && d.mission < 2)
        .expect("a starship warship design") as u16;
    for state in [&mut before, &mut s] {
        for _ in 0..3 {
            give_task_force(state, them, home);
        }
        for _ in 0..6 {
            let id = moo3_core::ShipId(state.fleets.ships.len() as u32);
            state.fleets.ships.push(moo3_sim::fleet::Ship {
                id,
                owner: me,
                design,
                star: home,
                task_force: None,
                gone: false,
                regroup: 0,
                settle: None,
                people: None,
                orbit: None,
            });
        }
    }
    // Strip the first state's bases so only the second is armed.
    for p in before.galaxy.systems[h]
        .as_mut()
        .unwrap()
        .planets
        .iter_mut()
    {
        p.buildings.retain(|b| *b != Tag::new("MisBase1"));
    }
    assert!(deploy(&before, me, &[], &mut moo3_core::GameRng::new(3))
        .iter()
        .any(defends));
    assert!(!deploy(&s, me, &[], &mut moo3_core::GameRng::new(3))
        .iter()
        .any(defends));
    // Nor does the unarmed one form more with an armada already bound there,
    // though the gather, which takes new task forces only, leaves it out.
    let armada = give_task_force(&mut before, me, home);
    let tf = &mut before.fleets.task_forces[armada.0 as usize];
    tf.size = 5;
    tf.fresh = false;
    tf.duty = Some(moo3_sim::fleet::Duty {
        kind: 3,
        target: home,
        against: None,
    });
    assert!(!deploy(&before, me, &[], &mut moo3_core::GameRng::new(3))
        .iter()
        .any(|c| matches!(c, Command::FormTaskForceFor { kind: 3, .. })));
}

/// The gathering systems and a system's guard, without an install: the
/// capital's system, then a colony once it has a Mobilization Center;
/// system warships there add their hull points.
#[test]
fn fleets_gather_at_mobilization_centers() {
    use moo3_sim::fleet::{Design, HullKind, Ship};
    use moo3_sim::military_ai::{gathering_systems, system_guard};
    use moo3_sim::modifiers::Tag;
    let (mut s, _, _, target, orbit) = invasion_setup(Vec::new());
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    let h = home.0 as usize;
    let other = target.0 as usize;
    assert_ne!(h, other);
    let mine = s.galaxy.systems[h]
        .as_ref()
        .unwrap()
        .planets
        .iter()
        .find(|p| p.owner == Some(me))
        .unwrap()
        .orbit;
    // Without a capital it has nowhere to gather.
    s.empires[1].capital = None;
    assert!(gathering_systems(&s, me).is_empty());
    s.empires[1].capital = Some(mine);
    assert_eq!(gathering_systems(&s, me), vec![h]);
    // Someone else's Mobilization Center is not its; its own is.
    fn planet(
        s: &mut moo3_sim::GameState,
        star: usize,
        orbit: u8,
    ) -> &mut moo3_sim::system::Planet {
        s.galaxy.systems[star]
            .as_mut()
            .unwrap()
            .planets
            .iter_mut()
            .find(|p| p.orbit == orbit)
            .unwrap()
    }
    planet(&mut s, other, orbit)
        .buildings
        .push(Tag::new("MoblCent"));
    assert_ne!(planet(&mut s, other, orbit).owner, Some(me));
    assert_eq!(gathering_systems(&s, me), vec![h]);
    planet(&mut s, other, orbit).owner = Some(me);
    let mut both = vec![h, other];
    both.sort_unstable();
    assert_eq!(gathering_systems(&s, me), both);

    // Designs: a system warship, a system colony ship (mission 8) and a
    // starship, each with 30 hull points.
    let design = |kind, mission| {
        let mut d = Design {
            data: None,
            name: String::new(),
            kind,
            mission,
            warp_speed: moo3_core::Fixed::ZERO,
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: moo3_core::Fixed::ZERO,
            cost: moo3_core::Fixed::ZERO,
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        };
        d.combat.defenses.hull = moo3_core::Fixed::from_int(30);
        d
    };
    s.empires[1].designs = vec![
        design(HullKind::System, 0),
        design(HullKind::System, 8),
        design(HullKind::Star, 0),
    ];
    s.fleets.ships.clear();
    s.fleets.task_forces.clear();
    let before = system_guard(&s, me, h);
    let mut add = |design: u16, star, gone| {
        let id = moo3_core::ShipId(s.fleets.ships.len() as u32);
        s.fleets.ships.push(Ship {
            id,
            owner: me,
            design,
            star,
            task_force: None,
            gone,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        });
    };
    // Two system warships at home count; a lost one, a colony ship, a
    // starship and one in another system do not.
    add(0, home, false);
    add(0, home, false);
    add(0, home, true);
    add(1, home, false);
    add(2, home, false);
    add(0, target, false);
    assert_eq!(
        system_guard(&s, me, h),
        before + moo3_core::Fixed::from_int(60)
    );
}

/// A task force disbanded with ground units aboard sends them back to
/// its empire's pool, where they regroup (`0x49a340`, `0x59d920`).
#[test]
fn disbanding_a_task_force_sends_its_troops_home() {
    use moo3_sim::ground::Trooper;
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (mut s, tf, _, _, _) = invasion_setup(vec![Trooper::default(); 3]);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    s.fleets.task_forces[tf.0 as usize].star = home;
    let before = s.empires[1].troop_pool.iter().flatten().count();
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::DisbandTaskForce { task_force: tf });
    let r = s.advance(&[b]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    let t = &s.fleets.task_forces[tf.0 as usize];
    assert!(t.disbanded && t.troops.is_empty());
    let pool = &s.empires[1].troop_pool;
    assert_eq!(pool.iter().flatten().count(), before + 3);
    // Five turns to regroup, counted down at both ends of the same turn.
    assert_eq!(pool.iter().flatten().filter(|u| u.regroup == 3).count(), 3);
}

/// A broken-up force's units are free in three turns, though the report says
/// five (original bug 146). In version 1.3 they wait the five, from the turn the
/// report is read on, whether an order or a lost battle broke it up.
#[test]
fn in_1_3_broken_up_troops_wait_five_turns() {
    use moo3_sim::ground::{GroundForce, Siege, Trooper};
    use moo3_sim::{Command, CommandBuffer, Edition, Issuer};
    let (mut s, tf, _, star, orbit) = invasion_setup(vec![Trooper::default(); 3]);
    let me = s.empires[1].id;
    s.fleets.task_forces[tf.0 as usize].star = s.empires[1].home.unwrap();
    let waits = |s: &moo3_sim::GameState| -> Vec<u8> {
        let pool = s.empires[1].troop_pool.iter().flatten();
        pool.map(|u| u.regroup).filter(|&n| n > 0).collect()
    };
    for (edition, seen) in [
        (Edition::Original, vec![3, 1, 0]),
        (Edition::V1_3, vec![5, 4, 3, 2, 1, 0]),
    ] {
        let mut s = s.clone();
        s.edition = edition;
        let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
        b.push(Command::DisbandTaskForce { task_force: tf });
        s.advance(&[b]);
        for n in seen {
            let want = if n > 0 { vec![n; 3] } else { Vec::new() };
            assert_eq!(waits(&s), want, "{edition:?}");
            s.advance(&[]);
        }
    }
    // Beaten back from a planet that thirty hold: who is left waits as long.
    s.edition = Edition::V1_3;
    let force = |empire, n| GroundForce {
        empire,
        units: vec![Trooper::default(); n],
        breaking: false,
        kind: 0,
        formed: None,
        fought: false,
        name: String::new(),
    };
    let them = s.empires[2].id;
    planet_at(&mut s, star, orbit).troops = vec![force(them, 60), force(me, 10)];
    s.ground.sieges = vec![Siege {
        star,
        orbit,
        turns: 0,
    }];
    let r = s.advance(&[]);
    assert_eq!(r.ground[0].result, moo3_sim::ground::REPULSED);
    assert!(waits(&s).iter().all(|&n| n == 5), "{:?}", waits(&s));
}

/// Transports follow the warships they came for: when free warships
/// where a transport is going pick a new target, it goes along (`0x630560`).
/// Then all are kept or all disbanded, by whether the star of the last group of
/// free warships is under attack, not their own (`0x630a50`, original bug 232).
#[test]
fn real_transports_follow_the_attack() {
    use moo3_sim::ground::{GroundForce, Trooper};
    use moo3_sim::{
        Command, Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 40,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    for _ in 0..20 {
        let r = s.advance(&[]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    }
    let me = s.empires[1].id;
    let them = s.empires[2].id;
    let home = s.empires[1].home.unwrap();
    send_home(&mut s, them);
    // Only stars the other empire has lately seen threatened are attacked.
    let theirs = s.empires[2].home.unwrap();
    s.empires[2].threatened_stars = vec![theirs];
    // It knows the whole map and is at war with the other empire.
    for i in 0..s.galaxy.systems.len() {
        s.fog
            .explore(&mut s.galaxy, me, moo3_core::StarId(i as u32));
    }
    let party = |id| moo3_sim::diplomacy::Party {
        id,
        species: 0,
        government: 0,
        no_slaves: false,
        mods: Default::default(),
        gross_product: 0,
        research: 0,
        taxes: 0,
        series: 0,
        member: false,
        stars: Default::default(),
    };
    moo3_sim::diplomacy::establish(
        &mut s.diplomacy,
        &Default::default(),
        &party(me),
        &party(them),
        1,
    );
    s.diplomacy.relation_mut(me, them).unwrap().stance = moo3_sim::diplomacy::Stance::War;
    // Its task forces so far are out of the way; three new squadrons
    // form at home with no duty.
    for tf in s.fleets.task_forces.iter_mut().filter(|t| t.owner == me) {
        tf.disbanded = true;
    }
    let design = s.empires[1]
        .designs
        .iter()
        .position(|d| !d.deleted && d.kind == moo3_sim::fleet::HullKind::Star && d.mission < 2)
        .expect("a starship warship design") as u16;
    let fleet = s.fleet_rules.clone().unwrap();
    // The transports are the same ships with room for troops.
    let mut transport = s.empires[1].designs[usize::from(design)].clone();
    transport.troop_capacity = 2;
    let transports = s.empires[1].designs.len() as u16;
    s.empires[1].designs.push(transport);
    let designs = s.empires[1].designs.clone();
    let squadron = |s: &mut GameState, design: u16| {
        for _ in 0..6 {
            let id = moo3_core::ShipId(s.fleets.ships.len() as u32);
            s.fleets.ships.push(moo3_sim::fleet::Ship {
                id,
                owner: me,
                design,
                star: home,
                task_force: None,
                gone: false,
                regroup: 0,
                settle: None,
                people: None,
                orbit: None,
            });
        }
        moo3_sim::fleet::form_task_force(
            &fleet.task_forces,
            moo3_sim::fleet::ShipOrder::FastestFirst,
            &mut s.fleets,
            me,
            &designs,
            home,
            designs[usize::from(design)].mission as u8,
            1,
            0,
            None,
        )
        .expect("a squadron forms")
    };
    let free = squadron(&mut s, design);
    let carrier = squadron(&mut s, transports);
    let stray = squadron(&mut s, transports);
    let aboard = || {
        vec![GroundForce {
            empire: me,
            units: vec![Trooper::default(); 3],
            breaking: false,
            kind: 0,
            formed: None,
            fought: false,
            name: String::new(),
        }]
    };
    s.fleets.task_forces[carrier.0 as usize].troops = aboard();
    s.fleets.task_forces[stray.0 as usize].troops = aboard();
    // The stray one sits at a star neither empire has a planet at.
    let elsewhere = (0..s.galaxy.systems.len())
        .find(|&i| {
            s.galaxy.systems[i]
                .as_ref()
                .is_some_and(|x| x.planets.iter().all(|p| p.owner.is_none()))
        })
        .unwrap();
    s.fleets.task_forces[stray.0 as usize].star = moo3_core::StarId(elsewhere as u32);

    let mut rng = moo3_core::GameRng::new(3);
    let orders = moo3_sim::military_ai::deploy(&s, me, &[], &mut rng);
    let attack = |orders: &[Command], id| {
        orders.iter().find_map(|c| match c {
            Command::SetDuty {
                task_force,
                kind: 5,
                target,
                against,
            } if *task_force == id => Some((*target, *against)),
            _ => None,
        })
    };
    let disbands =
        |orders: &[Command], id| orders.contains(&Command::DisbandTaskForce { task_force: id });
    let (target, against) = attack(&orders, free).expect("the free squadron attacks");
    assert_eq!(against, Some(them));
    assert_ne!(target, home);
    // The transport at the same star goes with it, against the same
    // empire. Home, the last group's star, is not under attack: both
    // transports are disbanded, the one whose target is as well.
    assert_eq!(attack(&orders, carrier), Some((target, Some(them))));
    assert!(disbands(&orders, carrier) && !disbands(&orders, free));
    assert_eq!(attack(&orders, stray), None);
    assert!(disbands(&orders, stray));
    // Free warships at a star the empire attacks: both are kept, though nothing
    // attacks where they are.
    let mut kept = s.clone();
    let attacker = squadron(&mut kept, design);
    for id in [attacker, free] {
        kept.fleets.task_forces[id.0 as usize].star = theirs;
    }
    kept.fleets.task_forces[attacker.0 as usize].duty = Some(moo3_sim::fleet::Duty {
        kind: 5,
        target: theirs,
        against: Some(them),
    });
    let orders = moo3_sim::military_ai::deploy(&kept, me, &[], &mut rng);
    assert!(attack(&orders, free).is_some());
    assert!(!disbands(&orders, carrier) && !disbands(&orders, stray));
    // A squadron that got away from a battle is given no duty: it is
    // disbanded, whatever else it could have done.
    s.fleets.task_forces[free.0 as usize].blocked = true;
    let blocked = moo3_sim::military_ai::deploy(&s, me, &[], &mut rng);
    assert!(!blocked.iter().any(|c| matches!(
        c,
        Command::SetDuty { task_force, .. } if *task_force == free
    )));
    assert!(blocked.contains(&Command::DisbandTaskForce { task_force: free }));
    s.fleets.task_forces[free.0 as usize].blocked = false;
    // With no free warships there, the transport at home is going where
    // nothing attacks, and is disbanded too.
    s.fleets.task_forces[free.0 as usize].disbanded = true;
    let orders = moo3_sim::military_ai::deploy(&s, me, &[], &mut rng);
    assert!(orders.contains(&Command::DisbandTaskForce {
        task_force: carrier
    }));
    s.fleets.task_forces[free.0 as usize].disbanded = false;

    // A turn on, both transports' units are back in the pool.
    let mut now = s.clone();
    let r = now.advance(&[]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    for id in [carrier, stray] {
        let t = &now.fleets.task_forces[id.0 as usize];
        assert!(t.disbanded && t.troops.is_empty());
    }
    // Until protocol 145 each transport went by its own star.
    let past = moo3_sim::PastRules {
        transports_by_own_star: true,
        ..Default::default()
    };
    let r = s.advance_by(&[], past);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    let t = &s.fleets.task_forces[stray.0 as usize];
    assert!(t.disbanded && t.troops.is_empty());
    let t = &s.fleets.task_forces[carrier.0 as usize];
    assert!(t.active() && !t.troops.is_empty());
    assert!(t
        .duty
        .is_some_and(|d| d.kind == 5 && d.against == Some(them)));
    assert!(s.empires[1]
        .troop_pool
        .iter()
        .flatten()
        .any(|u| u.regroup > 0));
}

/// Before the original's turn 9 an empire's military sends no colony
/// ships until every star a star lane from its capital's is explored
/// (empire `+0x2f8`); from turn 9 it always may.
#[test]
fn settling_waits_for_the_neighbours_to_be_explored() {
    use moo3_sim::ai::may_settle;
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState};
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(9, &GalaxyConfig::default(), &setups);
    let me = s.empires[1].id;
    let home = s.empires[1].home.unwrap();
    if s.empires[1].capital.is_none() {
        s.empires[1].capital = Some(0);
    }
    let near: Vec<moo3_core::StarId> = s
        .galaxy
        .lanes
        .iter()
        .filter_map(|l| {
            if l.from == home {
                Some(l.to)
            } else if l.to == home {
                Some(l.from)
            } else {
                None
            }
        })
        .collect();
    assert!(!near.is_empty(), "the home star has no lanes");
    assert!(near.iter().any(|&n| !s.fog.is_explored(me, n)));
    assert!(!may_settle(&s, me), "its neighbours are not explored yet");
    // All but one explored is not enough.
    for &n in &near[1..] {
        s.fog.explore(&mut s.galaxy, me, n);
    }
    assert!(!may_settle(&s, me));
    // From the original's turn 9 it may anyway.
    s.turn = 7;
    assert!(!may_settle(&s, me));
    s.turn = 8;
    assert!(may_settle(&s, me));
    // A turn that ends with all of them explored lets it, not the map as it
    // stands before (network protocol 126).
    s.turn = 3;
    s.fog.explore(&mut s.galaxy, me, near[0]);
    assert!(!may_settle(&s, me));
    let mut lost = s.clone();
    s.advance(&[]);
    assert!(may_settle(&s, me));
    // The other empire's map does not help it.
    assert!(!may_settle(&s, s.empires[2].id));
    // It goes on when the capital falls, but does not start without one.
    s.empires[1].capital = None;
    assert!(may_settle(&s, me));
    lost.empires[1].capital = None;
    lost.advance(&[]);
    assert!(!may_settle(&lost, me));
    lost.turn = 8;
    assert!(may_settle(&lost, me));
}

/// The Colonization policy (order 80) is each empire's own, off at the
/// start, and part of the state.
#[test]
fn the_colonization_policy_is_ordered() {
    use moo3_sim::{
        Command, CommandBuffer, Controller, EmpireSetup, GalaxyConfig, GameState, Issuer,
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(9, &GalaxyConfig::default(), &setups);
    let mut other = s.clone();
    let me = s.empires[1].id;
    assert!(s.empires.iter().all(|e| !e.auto_colonize));
    let order = |on| {
        let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
        b.push(Command::SetAutoColonize { on });
        b
    };
    let r = s.advance(&[order(true)]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    assert!(s.empires[1].auto_colonize && !s.empires[2].auto_colonize);
    let plain = other.advance(&[]);
    assert_ne!(r.hash, plain.hash);
    let mut b = order(false);
    b.turn = s.turn;
    s.advance(&[b]);
    assert!(!s.empires[1].auto_colonize);
}

/// With the Colonization policy on, a person's advisers send their
/// colony ships out as a computer empire's military does; with it off
/// the ships wait for the person.
#[test]
fn real_colonization_policy_settles_for_a_person() {
    use moo3_sim::{
        Command, CommandBuffer, Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState,
        Issuer, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 60,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups = [EmpireSetup {
        name: "P".into(),
        controller: Controller::Human,
        start: Default::default(),
        race: 0,
        banner: Default::default(),
        picks: None,
    }];
    let run = |on: bool| {
        let mut s = GameState::with_empires(5, &config, &setups);
        let me = s.empires[1].id;
        let owned = |s: &GameState| {
            s.galaxy
                .systems
                .iter()
                .flatten()
                .flat_map(|x| &x.planets)
                .filter(|p| p.owner == Some(me))
                .count()
        };
        let had = owned(&s);
        // The person has looked next door: the advisers send no scouts,
        // wait for the home's neighbours to be explored, and only weigh
        // planets near systems the empire has explored.
        let home = s.empires[1].home.unwrap();
        let near: Vec<moo3_core::StarId> = s
            .galaxy
            .lanes
            .iter()
            .filter(|l| l.from == home || l.to == home)
            .map(|l| if l.from == home { l.to } else { l.from })
            .collect();
        for n in near {
            s.fog.explore(&mut s.galaxy, me, n);
        }
        let mut sent = 0;
        for turn in 0..40 {
            let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
            if turn == 0 && on {
                b.push(Command::SetAutoColonize { on: true });
            }
            let r = s.advance(&[b]);
            assert!(r.rejected.is_empty(), "{:?}", r.rejected);
            sent += s
                .fleets
                .task_forces
                .iter()
                .filter(|t| t.owner == me && t.active() && t.colonize.is_some())
                .count();
        }
        (sent, owned(&s) - had)
    };
    let (sent, settled) = run(true);
    eprintln!("policy on: colony task forces under way {sent} turn-counts, {settled} settled");
    assert!(sent > 0, "the advisers sent no colony ship");
    assert!(settled > 0, "no planet was settled");
    assert_eq!(run(false), (0, 0), "the ships wait for the person");
}

/// A colony task force whose planet somebody else took tries another
/// planet of the same star, or goes back to the reserves when there is
/// none; after two failures it goes back whatever there is, and a person
/// is told (`0x65b200`).
#[test]
fn real_colony_ships_that_fail_try_the_same_star_once_more() {
    use moo3_sim::reports::kind;
    use moo3_sim::{
        Command, Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 60,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setup = |name: &str, controller, race| EmpireSetup {
        name: name.into(),
        controller,
        start: Default::default(),
        race,
        banner: Default::default(),
        picks: None,
    };
    let setups = [
        setup("P", Controller::Human, 0),
        setup("AI", Controller::Ai, 1),
    ];
    let mut s = GameState::with_empires(5, &config, &setups);
    let (me, other) = (s.empires[1].id, s.empires[2].id);
    s.empires[1].auto_colonize = true;
    for star in 0..s.galaxy.stars.len() {
        s.fog
            .explore(&mut s.galaxy, me, moo3_core::StarId(star as u32));
    }
    let under_way = |s: &GameState| {
        let mine = |t: &&moo3_sim::fleet::TaskForce| t.owner == me && t.active();
        let settling = s.fleets.task_forces.iter().filter(mine);
        settling
            .filter(|t| t.colonize.is_some())
            .map(|t| t.id)
            .next()
    };
    let tf = (0..40)
        .find_map(|_| {
            s.advance(&[]);
            under_way(&s)
        })
        .expect("a colony task force");
    let at = tf.0 as usize;
    // The star with the most planets nobody has, and somebody on the first.
    let free = |s: &GameState, star: usize| -> Vec<u8> {
        let planets = s.galaxy.systems[star].iter().flat_map(|x| &x.planets);
        let open = planets.filter(|p| p.owner.is_none() && !p.body.regions.is_empty());
        open.map(|p| p.orbit).collect()
    };
    let star = (0..s.galaxy.systems.len())
        .max_by_key(|&i| free(&s, i).len())
        .unwrap();
    let orbits = free(&s, star);
    assert!(orbits.len() > 1);
    let to = moo3_core::StarId(star as u32);
    let take = |s: &mut GameState, orbits: &[u8]| {
        let system = s.galaxy.systems[star].as_mut().unwrap();
        for p in &mut system.planets {
            if orbits.contains(&p.orbit) {
                p.owner = Some(other);
            }
        }
    };
    let t = &mut s.fleets.task_forces[at];
    (t.star, t.travel, t.colonize) = (to, None, Some((to, orbits[0])));
    t.route.clear();
    take(&mut s, &orbits[..1]);
    let orders = |s: &GameState, tries: u8| {
        let mut s = s.clone();
        s.fleets.task_forces[at].landings = tries;
        let all = moo3_sim::ai::advisers(&s, me);
        let ours = all.into_iter().filter(|c| match c {
            Command::Colonize { task_force, .. }
            | Command::AddWaypoint { task_force, .. }
            | Command::DisbandTaskForce { task_force } => *task_force == tf,
            _ => false,
        });
        ours.collect::<Vec<_>>()
    };
    let gone = vec![Command::DisbandTaskForce { task_force: tf }];
    // Not tried yet: it waits for its turn to land.
    assert_eq!(orders(&s, 0), []);
    let again = orders(&s, 1);
    let [Command::Colonize {
        star: there, orbit, ..
    }] = again[..]
    else {
        panic!("{again:?}");
    };
    assert_eq!(there, to);
    assert!(orbits[1..].contains(&orbit));
    assert_eq!(orders(&s, 2), gone);
    // As the second landing fails, the person hears of both.
    let mut twice = s.clone();
    twice.fleets.task_forces[at].landings = 1;
    let told = twice.advance(&[]).reports;
    let about = |k: &str| {
        let mine = told.iter().filter(|r| r.empire == me && r.kind == k);
        mine.map(|r| r.value1.clone()).collect::<Vec<_>>()
    };
    assert_eq!(about(kind::COLONY_FAILED_COLONY_EXISTS).len(), 1);
    let place = Some(moo3_sim::reports::Value::Star(to));
    assert_eq!(about(kind::COLONY_TF_DISBANDED), [place]);
    assert!(twice.fleets.task_forces[at].disbanding);
    twice.advance(&[]);
    assert!(!twice.fleets.task_forces[at].active());
    // With no other planet free it goes at once.
    take(&mut s, &orbits);
    assert_eq!(orders(&s, 1), gone);
}

/// Computer empires hold their colony ships back while the stars next
/// to their home are unexplored, in the first 8 turns.
#[test]
fn real_computers_explore_next_door_before_settling() {
    use moo3_sim::{
        Command, Controller, EmpireSetup, FleetRules, GalaxyConfig, GameState, RaceRules,
    };
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 60,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..4)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let (mut held, mut sent) = (0, 0);
    for _ in 0..12 {
        let may: Vec<bool> = s
            .empires
            .iter()
            .map(|e| moo3_sim::ai::may_settle(&s, e.id))
            .collect();
        held += may.iter().skip(1).filter(|m| !**m).count();
        let r = s.advance(&[]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        for (issuer, c) in &r.applied {
            if matches!(
                c,
                Command::Colonize { .. } | Command::FormColonyTaskForce { .. }
            ) {
                let moo3_sim::Issuer::Empire(id) = issuer else {
                    panic!("{issuer:?}");
                };
                assert!(may[id.0 as usize], "{id:?} settled too early");
                sent += 1;
            }
        }
    }
    eprintln!("empire-turns held back {held}; settling orders {sent}");
    assert!(held > 0, "no empire ever waited");
    assert!(sent > 0, "no empire ever settled");
}

/// A task force that gets away from a space battle drops what it was
/// doing and flies back to the star it last left; until it has moved it
/// takes no orders. A person whose colony ship it was is told. Made-up
/// ships: one that cannot fight but takes a long time to destroy, against
/// one gun.
#[test]
fn a_task_force_that_gets_away_turns_back() {
    use moo3_core::{Fixed, ShipId, StarId, TaskForceId};
    use moo3_sim::combat::{Armor, Defenses, Weapon};
    use moo3_sim::fleet::{CombatProfile, Design, HullKind, Rings, Ship, TaskForce};
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let config = fleet_config();
    let setups: Vec<EmpireSetup> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let gun = Weapon {
        max_accuracy: Fixed::ONE,
        accuracy_start: Fixed::from_int(10_000),
        accuracy_end: Fixed::from_int(20_000),
        near_damage: Fixed::from_int(10),
        far_damage: Fixed::from_int(10),
        damage_start: Fixed::from_int(10_000),
        damage_end: Fixed::from_int(20_000),
        damage_delta: None,
        shots: 1,
        fire_delay: Fixed::ONE,
        shield_penetration: Fixed::ONE,
        armor_piercing: Fixed::ONE,
        visual: 0,
    };
    let design = |guns: usize, hull: i64| Design {
        data: None,
        name: "W".into(),
        kind: HullKind::Star,
        mission: 0,
        warp_speed: Fixed::ONE,
        colony_pods: 0,
        outpost_pods: 0,
        troop_capacity: 0,
        hull_size: 0,
        bombard: Fixed::ZERO,
        cost: Fixed::ZERO,
        deleted: false,
        obsolete: false,
        combat: CombatProfile {
            speed: Fixed::from_int(1500),
            mounts: vec![gun; guns],
            racks: Vec::new(),
            bays: Vec::new(),
            defenses: Defenses {
                shield: None,
                armor: Armor {
                    points: Fixed::ZERO,
                    max: Fixed::ZERO,
                    threshold: Fixed::ZERO,
                },
                hull: Fixed::from_int(hull),
                destroyed: false,
            },
            weapons: Vec::new(),
        }
        .into(),
    };
    let ids: Vec<_> = s.empires.iter().map(|e| e.id).collect();
    s.empires[1].designs.push(design(0, 1_000_000));
    s.empires[2].designs.push(design(1, 100));
    // A lane with no colony at either end: the battle is at one end, and
    // the task force came from the other.
    let empty = |star: StarId| {
        s.galaxy.systems[star.0 as usize]
            .as_ref()
            .map_or(true, |x| x.planets.iter().all(|p| p.owner.is_none()))
    };
    let lane = s
        .galaxy
        .lanes
        .iter()
        .find(|l| empty(l.from) && empty(l.to))
        .unwrap();
    let (from, star) = (lane.from, lane.to);
    let add = |s: &mut GameState, n: usize| {
        let owner = ids[n];
        let design = (s.empires[n].designs.len() - 1) as u16;
        let ship = ShipId(s.fleets.ships.len() as u32);
        let id = TaskForceId(s.fleets.task_forces.len() as u32);
        s.fleets.ships.push(Ship {
            id: ship,
            owner,
            design,
            star,
            task_force: Some(id),
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        });
        s.fleets.task_forces.push(TaskForce {
            id,
            owner,
            name: "T".into(),
            mission: 0,
            size: 0,
            stealth: 0,
            star,
            rings: Rings {
                core: vec![ship],
                ..Default::default()
            },
            travel: None,
            route: Vec::new(),
            colonize: None,
            disbanded: false,
            disbanding: false,
            scrapping: false,
            troops: Vec::new(),
            expedition: false,
            duty: None,
            last_star: None,
            blocked: false,
            fresh: true,
            strike_orbit: None,
            landings: 0,
        });
        id.0 as usize
    };
    let weak = add(&mut s, 1);
    let strong = add(&mut s, 2);
    s.fleets.task_forces[weak].last_star = Some(from);
    s.fleets.task_forces[weak].colonize = Some((from, 0));
    let party = |id| moo3_sim::diplomacy::Party {
        id,
        species: 0,
        government: 0,
        no_slaves: false,
        mods: Default::default(),
        gross_product: 0,
        research: 0,
        taxes: 0,
        series: 0,
        member: false,
        stars: Default::default(),
    };
    moo3_sim::diplomacy::establish(
        &mut s.diplomacy,
        &Default::default(),
        &party(ids[1]),
        &party(ids[2]),
        1,
    );
    // On a defensive front a side meeting ships away from its planets
    // holds; at total war the stronger intercepts.
    total_war(&mut s);

    let report = s.advance_turn();
    let b: Vec<_> = report.battles.iter().filter(|b| b.star == star).collect();
    assert_eq!(b.len(), 1);
    assert_eq!(
        (b[0].ships, b[0].lost, b[0].retreated),
        ([1, 1], [0, 0], [1, 0])
    );
    assert_eq!(b[0].winner, Some(ids[2]));
    let t = &s.fleets.task_forces[weak];
    assert!(t.blocked && t.active());
    assert_eq!(
        (t.route.as_slice(), t.colonize, t.duty),
        (&[from][..], None, None)
    );
    assert!(!s.fleets.task_forces[strong].blocked);
    let told = |reports: &[moo3_sim::reports::Report], who| {
        reports
            .iter()
            .filter(|r| r.empire == who && r.kind == "ColonyShipBlocked")
            .count()
    };
    assert_eq!(
        (told(&report.reports, ids[1]), told(&report.reports, ids[2])),
        (1, 0)
    );

    // Its owner's orders do nothing this turn: it sets off for the star
    // it came from, and may be ordered again after that.
    let id = TaskForceId(weak as u32);
    let order = CommandBuffer {
        issuer: Issuer::Empire(ids[1]),
        turn: s.turn,
        commands: vec![
            Command::AddWaypoint {
                task_force: id,
                star: None,
            },
            Command::AddWaypoint {
                task_force: id,
                star: Some(star),
            },
            Command::SetDuty {
                task_force: id,
                kind: 2,
                target: star,
                against: None,
            },
        ],
    };
    let r = s.advance(&[order]);
    assert!(r.rejected.is_empty(), "{:?}", r.rejected);
    assert!(r.battles.iter().all(|b| b.star != star));
    let t = &s.fleets.task_forces[weak];
    assert!(!t.blocked && t.duty.is_none());
    assert!(t.route.is_empty());
    assert_eq!(t.last_star, Some(star));
    assert!(t.travel.map_or(t.star == from, |l| l.to == from));

    // One that never moved goes to a star one lane away, and with the
    // Colonization policy on nobody is told.
    let t = &mut s.fleets.task_forces[strong];
    t.last_star = None;
    t.colonize = Some((from, 0));
    s.empires[2].auto_colonize = true;
    moo3_sim::battle::turn_back(&mut s, strong);
    let t = &s.fleets.task_forces[strong];
    assert!(t.blocked && t.colonize.is_none());
    assert_eq!(t.route.len(), 1);
    let to = t.route[0];
    assert!(s
        .galaxy
        .lanes
        .iter()
        .any(|l| (l.from, l.to) == (star, to) || (l.from, l.to) == (to, star)));
    assert_eq!(told(&s.reports, ids[2]), 0);
    // With it off the person is told.
    s.fleets.task_forces[strong].colonize = Some((from, 0));
    s.empires[2].auto_colonize = false;
    moo3_sim::battle::turn_back(&mut s, strong);
    assert_eq!(told(&s.reports, ids[2]), 1);
}

/// Made-up migration tables that move nobody until a test fills in the
/// rows it is about.
fn still_tables() -> moo3_data::rules::MigrationTables {
    use moo3_core::Fixed;
    let f = |t: &str| Fixed::parse_decimal(t).unwrap();
    moo3_data::rules::MigrationTables {
        stay: [100; moo3_data::rules::migration::SPECIES],
        room: [[0; 3]; 8],
        moving: [(Fixed::from_int(100), f("0.25")); 7],
        pull: [[1, 1]; 11],
        pull_cut: [[1, 1]; 11],
        misc: [
            [Fixed::ZERO; 2],
            [Fixed::ZERO; 2],
            [Fixed::ZERO; 2],
            [f("0.01"), f("0.75")],
            [Fixed::from_int(100), Fixed::ONE],
        ],
        push: [0; 5],
        planet_pull: [0; 12],
        region_pull: [0; 13],
    }
}

fn set_migration(s: &mut moo3_sim::GameState, tables: moo3_data::rules::MigrationTables) {
    std::sync::Arc::make_mut(s.races.as_mut().unwrap()).migration = Some(tables);
}

/// A quarter of every crowded region's people move to the planet their
/// empire made a migration target, and the empire is told how many came.
/// The ownership check comes after they move (`0x403a50`), so the planet
/// is its colony the same turn.
#[test]
fn migrants_settle_the_target_planet() {
    use moo3_core::Fixed;
    use moo3_sim::reports::{kind, Value};
    let (mut s, me, home, orbit, _) = settlers_at_home();
    assert_ne!(me.0, 0);
    let mut t = still_tables();
    // Every region with people pushes harder than any roll; only a
    // target pulls, and on it every region but another people's.
    t.push[1] = 200;
    t.planet_pull[8] = 500;
    t.region_pull = [-999, 0, -999, -999, -999, 0, 0, 100, 100, 0, 0, 0, 0];
    planet_at(&mut s, home, orbit).migration_targets = 1 << me.0;
    // The same turn with nobody moving: what growth alone leaves.
    let mut quiet = s.clone();
    set_migration(&mut quiet, still_tables());
    quiet.advance(&[]);
    set_migration(&mut s, t);
    let turn = s.advance(&[]);
    let system = |s: &moo3_sim::GameState| s.galaxy.systems[home.0 as usize].clone().unwrap();
    let settled = system(&s);
    let settled = settled.planets.iter().find(|p| p.orbit == orbit).unwrap();
    assert_eq!(settled.owner, Some(me));
    // They are the empire's own people, in its own regions.
    let mut regions = settled.body.regions.iter();
    assert!(regions.all(|r| r.others().is_none() && r.holder.is_none()));
    let (mine, theirs) = (system(&s), system(&quiet));
    let quarter = Fixed::from_ratio(1, 4).unwrap();
    let mut moved = Fixed::ZERO;
    for (p, q) in mine.planets.iter().zip(&theirs.planets) {
        if p.orbit == orbit {
            continue;
        }
        for (r, was) in p.body.regions.iter().zip(&q.body.regions) {
            let lot = if q.owner == Some(me) {
                was.population * quarter
            } else {
                Fixed::ZERO
            };
            assert_eq!(r.population, was.population - lot);
            moved += lot;
        }
    }
    assert!(moved > Fixed::ZERO);
    let target = mine.planets.iter().find(|p| p.orbit == orbit).unwrap();
    let came = target
        .body
        .regions
        .iter()
        .fold(Fixed::ZERO, |a, r| a + r.population);
    assert_eq!(came, moved);
    let told = |turn: &moo3_sim::TurnReport, k: &str| {
        turn.reports
            .iter()
            .find(|r| r.kind == k && r.empire == me)
            .unwrap_or_else(|| panic!("no {k}"))
            .clone()
    };
    let report = told(&turn, kind::TARGETED_MIGRATION);
    assert_eq!(report.value1, Some(Value::Planet { star: home, orbit }));
    let thousandths = (came * Fixed::from_int(1000)).round();
    assert_eq!(report.value2, Some(Value::Number(thousandths)));
    assert_eq!(
        told(&turn, kind::NEW_COLONY).value1,
        Some(Value::Planet { star: home, orbit })
    );
    // The other empire has no target, so its people stayed.
    let other = s.empires[0].home.unwrap();
    assert_eq!(
        s.galaxy.systems[other.0 as usize],
        quiet.galaxy.systems[other.0 as usize]
    );
}

/// A planet struck in the last few turns takes nobody in, target or not.
#[test]
fn migrants_stay_away_from_a_struck_planet() {
    use moo3_core::Fixed;
    let (mut s, me, home, orbit, _) = settlers_at_home();
    let mut t = still_tables();
    t.push[1] = 200;
    t.planet_pull[8] = 500;
    t.region_pull = [-999, 0, -999, -999, -999, 0, 0, 100, 100, 0, 0, 0, 0];
    set_migration(&mut s, t);
    let p = planet_at(&mut s, home, orbit);
    p.migration_targets = 1 << me.0;
    let mut calm = s.clone();
    planet_at(&mut s, home, orbit).standing.struck = 5;
    let came = |s: &mut moo3_sim::GameState| {
        s.advance(&[]);
        let regions = &planet_at(s, home, orbit).body.regions;
        regions.iter().any(|r| r.population > Fixed::ZERO)
    };
    let mut old = s.clone();
    assert!(came(&mut calm));
    // Only an empire's planets count it down, in its turn (`0x699100`): one
    // nobody owns stays struck for good.
    for _ in 0..12 {
        assert!(!came(&mut s));
        assert_eq!(planet_at(&mut s, home, orbit).standing.struck, 5);
    }
    // Until network protocol 97 every planet's ran down.
    let past = moo3_sim::PastRules {
        nobodys_planets_calm: true,
        ..Default::default()
    };
    for left in (0..5).rev() {
        old.advance_by(&[], past);
        assert_eq!(planet_at(&mut old, home, orbit).standing.struck, left);
    }
}

/// A planet's turn works out its worth and keeps it until the next; one nobody
/// owns has no turn and keeps what it had. Until network protocol 100 nothing
/// was kept.
#[test]
fn a_planet_keeps_its_worth_until_its_next_turn() {
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    let worth = |s: &mut moo3_sim::GameState| planet_at(s, star, orbit).standing.worth;
    let mut old = s.clone();
    planet_at(&mut s, star, orbit).standing.worth = None;
    s.advance(&[]);
    assert!(worth(&mut s).unwrap() > 0);
    let p = planet_at(&mut s, star, orbit);
    (p.owner, p.standing.worth) = (None, Some(77));
    p.body.regions.iter_mut().for_each(|r| {
        r.population = Fixed::ZERO;
        r.holder = None;
    });
    s.advance(&[]);
    assert_eq!(worth(&mut s), Some(77));
    let past = moo3_sim::PastRules {
        stations_guard_all: true,
        ..Default::default()
    };
    planet_at(&mut old, star, orbit).standing.worth = Some(77);
    old.advance_by(&[], past);
    assert_eq!(worth(&mut old), None);
}

/// A planet's class now goes by the worth its last turn kept, not by what it
/// would be worth since (`0x6a6420` and `0x6a6620` read planet `+0x168`).
/// With none kept it is worked out.
#[test]
fn a_planets_class_goes_by_the_worth_its_last_turn_kept() {
    use moo3_sim::classes::{CORE, PRIMARY, SECONDARY};
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    // Not its capital, and long since settled: it goes by size.
    s.empires[1].home = None;
    s.empires[1].capital = None;
    s.turn = 100;
    planet_at(&mut s, star, orbit).standing = Default::default();
    let classes = |s: &mut moo3_sim::GameState, worth| {
        planet_at(s, star, orbit).standing.worth = worth;
        s.planet_class(star.0 as usize, orbit).unwrap()
    };
    for (worth, class) in [(450, SECONDARY), (451, PRIMARY), (667, CORE)] {
        let c = classes(&mut s, Some(worth));
        assert!(c.contains(&class), "{worth}: {c:?}");
    }
    let p = planet_at(&mut s, star, orbit).clone();
    let now = moo3_sim::planet_value::planet_value(&s, star.0 as usize, &p).total();
    assert_eq!(classes(&mut s, None), classes(&mut s, Some(now)));
}

/// A planet taken on turn 1 counts as new or newly conquered up to turn 15, on
/// the screen as in what the turn keeps: on a save of turn 15 the original's
/// counter is at 15, and only at 16 while the next turn is played. Conquered,
/// since a capital is never New.
#[test]
fn a_planet_shows_as_new_as_long_as_its_turns_keep_it_new() {
    use moo3_sim::classes::{Standing, NEWLY_CONQUERED};
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    // The game at 12 is the original's save of turn 13.
    s.turn = 12;
    planet_at(&mut s, star, orbit).standing = Standing {
        since: 1,
        conquered: true,
        ..Default::default()
    };
    for (turn, new) in [(14, true), (15, true), (16, false), (17, false)] {
        s.advance(&[]);
        assert_eq!(s.turn + 1, turn);
        let shown = s.planet_class(star.0 as usize, orbit).unwrap();
        let kept = planet_at(&mut s, star, orbit).standing.classes;
        let is_new = |c: [u8; 2]| c[0] == NEWLY_CONQUERED;
        assert_eq!(is_new(kept), new, "kept on turn {turn}: {kept:?}");
        assert_eq!(is_new(shown), new, "shown on turn {turn}: {shown:?}");
    }
}

/// A planet whose economy areas hold every building known is worth no more for
/// them: the original adds up the `+` and `-` entries of their `Cost`, and every
/// one is an `=` (original bug 233).
#[test]
fn full_economy_areas_add_nothing_to_a_planets_worth() {
    use moo3_sim::economy::AreaKind;
    use moo3_sim::modifiers::{Combine, Entry, Tag};
    use moo3_sim::planet_buildings::Place;
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    let mut races = (**s.races.as_ref().unwrap()).clone();
    let apps = &mut races.research.applications;
    apps.iter_mut().for_each(|a| a.building.place = None);
    let (id, cost) = (Tag::new(&apps[0].id), Fixed::from_int(40));
    apps[0].building.place = Some(Place::Area(AreaKind::Research));
    apps[0].cost = Some(cost);
    apps[0].values = vec![Entry {
        tag: Tag::new("Cost"),
        op: Combine::Set,
        value: cost,
    }];
    s.races = Some(std::sync::Arc::new(races));
    for app in &mut s.empires[1].tech.apps[..1] {
        app.project = Some(moo3_sim::projects::Project {
            state: moo3_sim::projects::state::COMPLETE,
            ..Default::default()
        });
    }
    let p = planet_at(&mut s, star, orbit);
    for r in &mut p.body.regions {
        r.areas.0[..2].fill(Some(AreaKind::Research));
        r.area_buildings[..2].fill(vec![id]);
    }
    let p = p.clone();
    let value = moo3_sim::planet_value::planet_value(&s, star.0 as usize, &p);
    assert_eq!(value.areas, 0, "{value:?}");

    // Saves of before were played with a point for each of them.
    let past = moo3_sim::PastRules {
        full_areas_add_worth: true,
        ..Default::default()
    };
    let mut old = s.clone();
    s.advance(&[]);
    old.advance_by(&[], past);
    let worth = |s: &mut moo3_sim::GameState| planet_at(s, star, orbit).standing.worth;
    let regions = p.body.regions.len() as u32;
    assert_eq!(worth(&mut old), worth(&mut s).map(|w| w + 2 * regions));
}

/// An empire's planet counts the turns since it was struck down.
#[test]
fn an_owned_planet_calms_down_after_a_strike() {
    let mut s = two_races();
    let (star, orbit) = home_planet(&s, 1);
    planet_at(&mut s, star, orbit).standing.struck = 5;
    for left in [4, 3, 2, 1, 0, 0] {
        s.advance(&[]);
        assert_eq!(planet_at(&mut s, star, orbit).standing.struck, left);
    }
}

/// A new colony's growth settles the planet's empty regions, one lot a
/// turn, and no people are made or lost on the way.
#[test]
fn growth_spills_into_empty_regions() {
    use moo3_core::Fixed;
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (mut s, me, home, orbit, tf) = settlers_at_home();
    let mut t = still_tables();
    // Nobody stays, and every region with room draws them.
    t.stay = [0; moo3_data::rules::migration::SPECIES];
    t.room = [[3, 2, 1]; 8];
    let mut quiet = s.clone();
    set_migration(&mut quiet, still_tables());
    set_migration(&mut s, t);
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::Colonize {
        task_force: tf,
        star: home,
        orbit,
    });
    quiet.advance(std::slice::from_ref(&b));
    s.advance(&[b]);
    let total = |s: &mut moo3_sim::GameState| {
        let p = planet_at(s, home, orbit);
        assert_eq!(p.owner, Some(me));
        let regions = &p.body.regions;
        (
            regions.iter().fold(Fixed::ZERO, |a, r| a + r.population),
            regions
                .iter()
                .filter(|r| r.population > Fixed::ZERO)
                .count(),
        )
    };
    // The colony grows on the turn it lands.
    let (landed, one) = total(&mut quiet);
    assert_eq!(one, 1);
    assert!(landed > Fixed::from_int(2), "{landed}");
    let (people, _) = total(&mut s);
    assert_eq!(people, landed);
    let mut settled = 0;
    for _ in 0..6 {
        s.advance(&[]);
        settled = total(&mut s).1;
    }
    assert!(settled > 1, "{settled}");
    assert!(planet_at(&mut s, home, orbit)
        .body
        .regions
        .iter()
        .all(|r| r.others().is_none()));
}

/// A region settled by the growth spill goes by what it held while empty until
/// the next turn starts: the spill asks every region how full it is first.
#[test]
fn a_region_growth_spills_into_remembers_its_empty_limit() {
    use moo3_core::Fixed;
    use moo3_sim::{Command, CommandBuffer, Issuer, PastRules};
    let (mut s, me, home, orbit, tf) = settlers_at_home();
    let mut t = still_tables();
    t.stay = [0; moo3_data::rules::migration::SPECIES];
    t.room = [[3, 2, 1]; 8];
    set_migration(&mut s, still_tables());
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::Colonize {
        task_force: tf,
        star: home,
        orbit,
    });
    s.advance(&[b]);
    set_migration(&mut s, t);
    let mut old = s.clone();
    let settled = |s: &mut moo3_sim::GameState| {
        let regions = &planet_at(s, home, orbit).body.regions;
        let lived = |r: &&moo3_sim::system::Region| r.population > Fixed::ZERO;
        regions.iter().filter(lived).count()
    };
    assert_eq!(settled(&mut s), 1);
    // Turns until the roll sends the growth to an empty region.
    let mut turns = 0;
    while settled(&mut s) == 1 {
        s.advance(&[]);
        let past = PastRules {
            spills_forget: true,
            ..Default::default()
        };
        old.advance_by(&[], past);
        turns += 1;
        assert!(turns < 20, "nobody moved");
    }
    let (p, q) = (
        planet_at(&mut s, home, orbit).clone(),
        planet_at(&mut old, home, orbit).clone(),
    );
    let kept = |p: &moo3_sim::system::Planet| {
        let regions = p.body.regions.iter();
        regions
            .filter(|r| r.population > Fixed::ZERO)
            .filter_map(|r| r.remembered)
            .collect::<Vec<_>>()
    };
    assert_eq!((kept(&p).len(), kept(&q).len()), (1, 0));
    assert_ne!(s.planet_limit(&p), old.planet_limit(&q));
    // Only the empty limit of that one region is different.
    let one = p.body.regions.len() as i64;
    let usual = old.planet_limit(&q).div_int(one);
    let gap = old.planet_limit(&q) - s.planet_limit(&p);
    assert_eq!((usual - kept(&p)[0]).round(), gap.round());
    // The turn after, the region has its people's own limit.
    set_migration(&mut s, still_tables());
    s.advance(&[]);
    let p = planet_at(&mut s, home, orbit).clone();
    assert!(kept(&p).is_empty());
}

/// How far `who`'s migrants reach from a star, by today's rules or by those
/// until network protocol 73.
fn reach_by(
    s: &moo3_sim::GameState,
    from: moo3_core::StarId,
    who: moo3_core::EmpireId,
    today: bool,
) -> Vec<Option<u8>> {
    use moo3_sim::migration::{jumps, old_systems, Ways};
    let had = old_systems(&s.empires, s.galaxy.stars.len());
    let ways = Ways {
        lanes: &s.galaxy.lanes,
        wormholes: if today { &s.galaxy.wormholes } else { &[] },
        fog: &s.fog,
        fleets: &s.fleets,
        had: today.then_some(had.as_slice()),
    };
    jumps(&ways, &s.galaxy.systems, from, who)
}

/// Migrants go through a wormhole as along a lane, and through another
/// empire's system when theirs has people on a planet nobody owns there, or
/// once had a planet there. Another empire's system of that kind stops them.
#[test]
fn migrants_go_through_wormholes_and_old_systems() {
    use moo3_core::StarId;
    let (mut s, me, home, _, _) = settlers_at_home();
    let other = s.empires.iter().find(|e| e.id != me && e.id.0 != 0);
    let other = other.unwrap().id;
    // A star with planets and nobody there, with no lane to home.
    let empty = |n: usize| {
        let star = StarId(n as u32);
        let system = s.galaxy.systems[n].as_ref();
        n != 0
            && star != home
            && system.is_some_and(|y| {
                y.planets.iter().any(|p| !p.body.regions.is_empty())
                    && y.planets.iter().all(|p| {
                        p.owner.is_none() && p.body.regions.iter().all(|r| r.holder.is_none())
                    })
            })
            && !s.fleets.task_forces.iter().any(|t| t.star == star)
    };
    let far = (0..s.galaxy.systems.len()).find(|&n| empty(n)).unwrap();
    let to = StarId(far as u32);
    s.galaxy.lanes.clear();
    s.fog.lanes.clear();
    s.galaxy.wormholes = vec![moo3_sim::galaxy::Wormhole {
        a: to,
        b: home,
        two_way: true,
        length: 5,
    }];
    assert_eq!(reach_by(&s, home, me, true)[far], None, "not explored");
    s.fog.explore(&mut s.galaxy, me, to);
    assert_eq!(reach_by(&s, home, me, true)[far], Some(1));
    assert_eq!(reach_by(&s, home, me, false)[far], None);

    // By a lane from here on, as the old rules know those.
    s.galaxy.wormholes.clear();
    s.galaxy.lanes = vec![moo3_sim::lanes::Lane {
        from: home,
        to,
        level: 0,
    }];
    s.fog.lanes = vec![[1 << me.0, 0]];
    let both =
        |s: &moo3_sim::GameState| [true, false].map(|today| reach_by(s, home, me, today)[far]);
    assert_eq!(both(&s), [Some(1), Some(1)]);
    let at = {
        let planets = &s.galaxy.systems[far].as_ref().unwrap().planets;
        planets.iter().position(|p| !p.body.regions.is_empty())
    };
    let at = at.unwrap();
    let hold = |s: &mut moo3_sim::GameState, who| {
        let planets = &mut s.galaxy.systems[far].as_mut().unwrap().planets;
        planets[at].body.regions[0].holder = Some(who);
    };
    let had = |s: &mut moo3_sim::GameState, who| {
        let e = s.empires.iter_mut().find(|e| e.id == who).unwrap();
        e.systems.push(to);
    };
    // Another empire's people, or a planet it had once, close the way.
    let mut theirs = s.clone();
    hold(&mut theirs, other);
    assert_eq!(both(&theirs), [None, Some(1)]);
    let mut once = s.clone();
    had(&mut once, other);
    assert_eq!(both(&once), [None, Some(1)]);
    // Their own open it again.
    hold(&mut once, me);
    assert_eq!(both(&once), [Some(1), Some(1)]);
    had(&mut theirs, me);
    assert_eq!(both(&theirs), [Some(1), Some(1)]);
    // Through a system another empire has a planet in, too.
    let planets = &mut theirs.galaxy.systems[far].as_mut().unwrap().planets;
    planets[at].owner = Some(other);
    assert_eq!(both(&theirs), [Some(1), None]);
    // But not one where they are blockaded.
    theirs.galaxy.systems[far].as_mut().unwrap().blockaded = vec![me];
    assert_eq!(both(&theirs), [None, None]);
}

/// How far migrants reach: along lanes their empire knows, to stars it
/// has explored where no one else is.
#[test]
fn migrants_reach_explored_stars_along_known_lanes() {
    use moo3_core::StarId;
    let (mut s, me, home, _, _) = settlers_at_home();
    let reach = |s: &moo3_sim::GameState, from, who| reach_by(s, from, who, true);
    let near: Vec<StarId> = s
        .galaxy
        .lanes
        .iter()
        .filter_map(|l| {
            if l.from == home {
                Some(l.to)
            } else if l.to == home {
                Some(l.from)
            } else {
                None
            }
        })
        .filter(|n| n.0 != 0)
        .collect();
    let next = *near
        .iter()
        .find(|n| {
            s.galaxy.systems[n.0 as usize]
                .iter()
                .flat_map(|sys| &sys.planets)
                .all(|p| p.owner.is_none())
                && !s.fleets.task_forces.iter().any(|t| t.star == **n)
        })
        .unwrap();
    let before = reach(&s, home, me);
    assert_eq!(before[home.0 as usize], Some(0));
    // Not explored yet: out of reach.
    assert!(!s.fog.is_explored(me, next));
    assert_eq!(before[next.0 as usize], None);
    s.fog.explore(&mut s.galaxy, me, next);
    let after = reach(&s, home, me);
    assert_eq!(after[next.0 as usize], Some(1));
    // Star 0 is never reached.
    assert_eq!(after[0], None);
    // Another empire's task force there closes the way.
    let mut blocked = s.clone();
    let other = blocked.empires[0].id;
    give_task_force(&mut blocked, other, next);
    assert_eq!(reach(&blocked, home, me)[next.0 as usize], None);
    // The empire in slot 0 reaches only the star it starts from.
    assert_eq!(other.0, 0);
    let start = s.empires[0].home.unwrap();
    for n in 0..s.galaxy.systems.len() {
        s.fog.explore(&mut s.galaxy, other, StarId(n as u32));
    }
    let first = reach(&s, start, other);
    assert_eq!(first.iter().flatten().count(), 1);
    assert_eq!(first[start.0 as usize], Some(0));
}

/// A person's order marks and unmarks any planet there is; a planet that
/// has filled up loses its marks, and so does one that leaves its owner,
/// unless its people died out.
#[test]
fn migration_target_marks_come_and_go() {
    use moo3_core::Fixed;
    use moo3_sim::{breakaway::reason, Command, CommandBuffer, Issuer};
    let (mut s, human, home, orbit, _) = settlers_at_home();
    let mine = 1u32 << human.0;
    let mark = |s: &mut moo3_sim::GameState, orbit: u8, on: bool| {
        let mut b = CommandBuffer::new(Issuer::Empire(human), s.turn);
        b.push(Command::SetMigrationTarget {
            star: home,
            orbit,
            on,
        });
        let turn = s.advance(&[b]);
        let mine = turn.rejected.iter();
        mine.filter(|r| r.issuer == Issuer::Empire(human)).count()
    };
    assert_eq!(mark(&mut s, orbit, true), 0);
    assert_eq!(planet_at(&mut s, home, orbit).migration_targets, mine);
    assert_eq!(mark(&mut s, orbit, false), 0);
    assert_eq!(planet_at(&mut s, home, orbit).migration_targets, 0);
    assert_eq!(mark(&mut s, 250, true), 1);

    // The person's own home, not full: its mark stays a turn.
    let e = s.empires.iter().find(|e| e.id == human).unwrap();
    let (at, cap) = (e.home.unwrap(), e.capital.unwrap());
    let mut full = s.clone();
    planet_at(&mut s, at, cap).migration_targets = mine;
    for r in &mut planet_at(&mut s, at, cap).body.regions {
        r.population = Fixed::ONE;
    }
    s.advance(&[]);
    assert_eq!(planet_at(&mut s, at, cap).migration_targets, mine);
    assert!(s.may_target(at, cap, human));
    assert!(!s.may_target(at, cap, s.empires[0].id));
    assert!(!s.may_target(home, orbit, human));
    // Nobody's planet, where one empire has a region: that empire may
    // call more people there, and a computer player does.
    // Only its own systems have the AI that does it.
    let mut far = s.clone();
    let computer = far.empires[0].id;
    planet_at(&mut far, home, orbit).body.regions[0].holder = Some(computer);
    planet_at(&mut far, home, orbit).body.regions[0].population = Fixed::from_int(1).div_int(2);
    let away = Command::SetMigrationTarget {
        star: home,
        orbit,
        on: true,
    };
    assert!(far.may_target(home, orbit, computer));
    assert!(!moo3_sim::ai::orders(&far, computer).contains(&away));
    let mut held = s.clone();
    planet_at(&mut held, at, cap).owner = Some(computer);
    planet_at(&mut held, home, orbit).body.regions[0].holder = Some(computer);
    planet_at(&mut held, home, orbit).body.regions[0].population = Fixed::from_int(1).div_int(2);
    assert!(held.may_target(home, orbit, computer));
    assert!(!held.may_target(home, orbit, human));
    let call = Command::SetMigrationTarget {
        star: home,
        orbit,
        on: true,
    };
    assert!(moo3_sim::ai::orders(&held, computer).contains(&call));
    planet_at(&mut held, home, orbit).migration_targets = 1 << computer.0;
    assert!(!moo3_sim::ai::orders(&held, computer).contains(&call));
    // Nearly full (about five people fit a region here): every empire's
    // mark goes.
    planet_at(&mut full, at, cap).migration_targets = mine | 1;
    for r in &mut planet_at(&mut full, at, cap).body.regions {
        r.population = Fixed::from_int(5);
    }
    assert!(!full.may_target(at, cap, human));
    full.advance(&[]);
    assert_eq!(planet_at(&mut full, at, cap).migration_targets, 0);

    let mut dead = s.clone();
    s.abandon(at, cap, reason::REVOLT);
    assert_eq!(planet_at(&mut s, at, cap).migration_targets, 0);
    dead.abandon(at, cap, reason::DEPOPULATED);
    assert_eq!(planet_at(&mut dead, at, cap).migration_targets, mine);
}

/// RENAME's order (99) names one's own planet: 1 to 20 letters, spaces
/// at the ends dropped; the name counts in the hash.
#[test]
fn a_planet_takes_the_name_its_owner_gives() {
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (mut s, human, home, orbit, _) = settlers_at_home();
    let e = s.empires.iter().find(|e| e.id == human).unwrap();
    let (at, cap) = (e.home.unwrap(), e.capital.unwrap());
    let refused = |s: &mut moo3_sim::GameState, star, orbit, name: &str| {
        let mut b = CommandBuffer::new(Issuer::Empire(human), s.turn);
        b.push(Command::SetPlanetName {
            star,
            orbit,
            name: name.into(),
        });
        let turn = s.advance(&[b]);
        let mine = turn.rejected.iter();
        mine.filter(|r| r.issuer == Issuer::Empire(human)).count() == 1
    };
    let mut plain = s.clone();
    assert!(!refused(&mut s, at, cap, "  New Terra "));
    assert_eq!(planet_at(&mut s, at, cap).name, "New Terra");
    plain.advance(&[]);
    assert_ne!(s.state_hash(), plain.state_hash());
    assert!(refused(&mut s, at, cap, "   "));
    assert!(refused(&mut s, at, cap, "123456789012345678901"));
    assert!(!refused(&mut s, at, cap, "12345678901234567890"));
    // Not a planet of its own.
    assert!(refused(&mut s, home, orbit, "Mine"));
}

/// The star system screen's RENAME (order 98) names a star where the
/// issuer has a planet; no two stars have one name.
#[test]
fn a_star_takes_the_name_a_colonist_gives() {
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (mut s, human, _, _, _) = settlers_at_home();
    let e = s.empires.iter().find(|e| e.id == human).unwrap();
    let (at, cap) = (e.home.unwrap(), e.capital.unwrap());
    let refused = |s: &mut moo3_sim::GameState, star, name: &str| {
        let mut b = CommandBuffer::new(Issuer::Empire(human), s.turn);
        b.push(Command::SetStarName {
            star,
            name: name.into(),
        });
        let turn = s.advance(&[b]);
        let mine = turn.rejected.iter();
        mine.filter(|r| r.issuer == Issuer::Empire(human)).count() == 1
    };
    let other = (0..s.galaxy.names.len() as u32)
        .map(moo3_core::StarId)
        .find(|o| {
            let there = s.galaxy.systems[o.0 as usize].as_ref();
            !there.is_some_and(|x| x.planets.iter().any(|p| p.owner == Some(human)))
        })
        .unwrap();
    assert!(!refused(&mut s, at, " New Sol "));
    assert_eq!(s.galaxy.names[at.0 as usize], "New Sol");
    // A star's name again, none, one too long, and a star with no planet
    // of the issuer's.
    assert!(refused(&mut s, at, "New Sol"));
    let taken = s.galaxy.names[other.0 as usize].clone();
    assert!(refused(&mut s, at, &taken));
    assert!(refused(&mut s, at, "  "));
    assert!(refused(&mut s, at, "123456789012345678901"));
    assert!(refused(&mut s, other, "Mine"));
    // It leaves the planets' own names alone.
    assert!(planet_at(&mut s, at, cap).name.is_empty());
}

/// The planet screen's figures: the turn's growth and people sent away,
/// and what the regions' unrest comes from.
#[test]
fn a_planet_keeps_last_turns_growth_and_unrest_causes() {
    use moo3_core::Fixed;
    let (mut s, human, _, _, _) = settlers_at_home();
    let e = s.empires.iter().find(|e| e.id == human).unwrap();
    let (at, cap) = (e.home.unwrap(), e.capital.unwrap());
    s.advance(&[]);
    let people = |s: &mut moo3_sim::GameState| -> Fixed {
        let p = planet_at(s, at, cap);
        p.body
            .regions
            .iter()
            .fold(Fixed::ZERO, |n, r| n + r.population)
    };
    let before = people(&mut s);
    s.advance(&[]);
    let after = people(&mut s);
    let moves = planet_at(&mut s, at, cap).moves;
    assert_eq!(moves.net(), after - before, "{moves:?}");
    let causes = &planet_at(&mut s, at, cap).unrest_causes;
    assert!(causes.windows(2).all(|w| w[0].1 >= w[1].1));
}

/// Each region works and eats as its own people do: another people on an
/// empire's planet want their own food, and an economy area among them
/// has their race's modifiers, not the owner's.
#[test]
fn a_region_works_and_eats_as_its_own_people() {
    use moo3_core::Fixed;
    use moo3_sim::economy::{AreaKind, Areas};
    let (mut s, me, _, _, _) = settlers_at_home();
    let e = s.empires.iter().find(|e| e.id == me).unwrap();
    let (at, cap) = (e.home.unwrap(), e.capital.unwrap());
    {
        // One research area, and everyone in its region.
        let p = planet_at(&mut s, at, cap);
        for r in &mut p.body.regions {
            r.areas = Areas::default();
            r.population = Fixed::ZERO;
        }
        p.body.regions[0].areas = Areas([Some(AreaKind::Research), None, None]);
        p.body.regions[0].population = Fixed::from_int(4);
    }
    let mut theirs = s.clone();
    planet_at(&mut theirs, at, cap).body.regions[0].people = Some(NATIVES);
    s.advance(&[]);
    theirs.advance(&[]);
    let ours = planet_at(&mut s, at, cap).economy;
    let theirs = planet_at(&mut theirs, at, cap).economy;
    // The fixture's empires list no food; its natives eat 80% bio and 20%
    // mineral.
    assert_eq!(ours.bio_food_needed, Fixed::ZERO);
    let want = |pct: i64| (Fixed::from_int(4) * Fixed::from_int(pct)).div_int(100);
    let near = |a: Fixed, b: Fixed| (a.raw() - b.raw()).abs() < 16;
    assert!(near(theirs.bio_food_needed, want(80)), "{theirs:?}");
    assert!(near(theirs.mineral_food_needed, want(20)), "{theirs:?}");
    // The owner's race adds to research areas; the natives' does not.
    assert!(theirs.research > Fixed::ZERO);
    assert!(theirs.research < ours.research);
}

/// An empire's planets share their minerals before industry runs, so a
/// planet with factories and no mines works in the same turn with what a
/// mine elsewhere dug up.
#[test]
fn industry_works_with_minerals_shared_the_same_turn() {
    use moo3_core::Fixed;
    use moo3_sim::economy::{AreaKind, Areas};
    let (mut s, me, _, orbit, _) = settlers_at_home();
    let e = s.empires.iter().find(|e| e.id == me).unwrap();
    let (at, cap) = (e.home.unwrap(), e.capital.unwrap());
    assert_ne!(orbit, cap);
    let only = |s: &mut moo3_sim::GameState, orbit: u8, people: i64, area: Option<AreaKind>| {
        let p = planet_at(s, at, orbit);
        p.owner = Some(me);
        for r in &mut p.body.regions {
            r.areas = Areas::default();
            r.population = Fixed::ZERO;
        }
        p.body.regions[0].areas = Areas([area, None, None]);
        p.body.regions[0].population = Fixed::from_int(people);
    };
    only(&mut s, cap, 4, Some(AreaKind::Industry));
    let mut mined = s.clone();
    only(&mut s, orbit, 1, None);
    only(&mut mined, orbit, 1, Some(AreaKind::Mine));
    s.advance(&[]);
    mined.advance(&[]);
    let without = planet_at(&mut s, at, cap).economy;
    let with = planet_at(&mut mined, at, cap).economy;
    let mine = planet_at(&mut mined, at, orbit).economy;
    // The same factories, the same minerals of their own.
    assert_eq!(with.minerals, without.minerals);
    assert_eq!(
        with.industry_minerals_wanted,
        without.industry_minerals_wanted
    );
    // What the mine gave (first pass: counted as eaten) fills the want.
    assert!(mine.minerals_eaten > Fixed::ZERO);
    assert_eq!(with.minerals_used, with.industry_minerals_wanted);
    assert!(without.minerals_used < without.industry_minerals_wanted);
    assert!(with.industry > without.industry);
    assert!(with.gross_product > without.gross_product);
    // Each area keeps what it made and used, for its planet's screen.
    let factory = planet_at(&mut mined, at, cap).body.regions[0].kept;
    assert_eq!(factory[0].minerals, with.minerals_used);
    assert!(factory[0].made > Fixed::ZERO);
    assert_eq!(factory[1], Default::default());
    let dug = planet_at(&mut mined, at, orbit).body.regions[0].kept[0].made;
    assert!(dug > Fixed::ZERO && dug <= mine.minerals);
}

#[test]
fn debt_interest_is_paid_the_turn_after() {
    let mut s = calm_world(|_| {});
    s.empires[1].ledger.debt_interest = -40;
    let mut free = s.clone();
    free.empires[1].ledger.debt_interest = 0;
    s.advance(&[]);
    free.advance(&[]);
    assert_eq!(free.empires[1].treasury - s.empires[1].treasury, 40);
    assert_eq!((s.empires[1].owed, free.empires[1].owed), (40, 0));
    // What it can put into its sliders is that much less, too.
    let id = s.empires[1].id;
    let before = s.budget_available(id).unwrap();
    s.empires[1].ledger.debt_interest -= 10;
    assert_eq!(s.budget_available(id).unwrap(), before - 10);
}

#[test]
fn money_lost_on_the_way_adds_up() {
    let loss = Fixed::from_ratio(1, 20).unwrap();
    let mut s = calm_world(|r| r.government.transfer_loss = vec![loss; 4]);
    for _ in 0..2 {
        s.empires[1].budget_items = [100, 0, 0, 0];
        s.empires[2].budget_items = [0, 0, 0, 100];
        s.advance(&[]);
    }
    // Nothing ever takes it off again, and only grants count.
    assert_eq!(s.empires[1].transfers_lost, 2 * 5);
    assert_eq!(s.empires[2].transfers_lost, 0);
}

/// EXPENSES counts the clean-up a planet starts with in its upkeep and with
/// its building's; in 1.3 once, so they are what the turn takes.
#[test]
fn in_1_3_the_expenses_count_the_first_clean_up_once() {
    let mut s = calm_world(|_| {});
    let [home, ..] = calm_places(&mut s);
    let p = planet_at(&mut s, home.0, home.1);
    p.economy.pollution_from_people = Fixed::from_int(40);
    p.economy.pollution_absorbed = Fixed::ZERO;
    let p = p.clone();
    let spent = |s: &moo3_sim::GameState| moo3_sim::spending::planet_spending(s, &p).0;
    let was = spent(&s);
    s.edition = moo3_sim::Edition::V1_3;
    let is = spent(&s);
    assert!(was.pollution > 0);
    assert_eq!(
        (was.maintenance, was.production),
        (is.maintenance, is.production)
    );
    let first = is.maintenance - p.budget.upkeep.iter().sum::<i64>();
    assert!(first > 0);
    assert_eq!(was.total() - is.total(), first);
}

#[test]
fn systems_stay_in_the_order_they_were_gained() {
    let mut s = calm_world(|_| {});
    let [home, near, far] = calm_places(&mut s);
    let me = s.empires[1].id;
    s.empires[1].systems = vec![far.0, home.0];
    // The one not noted yet comes last.
    assert_eq!(s.system_order(me), [far.0, home.0, near.0]);
    s.advance(&[]);
    assert_eq!(s.empires[1].systems, [far.0, home.0, near.0]);
    planet_at(&mut s, far.0, far.1).owner = None;
    assert_eq!(s.system_order(me), [home.0, near.0]);
}

#[test]
fn the_adviser_reads_this_turns_orders_and_the_last_planets_research() {
    use moo3_sim::Command;
    let mut s = calm_world(|r| r.dea.overdrive_research = vec![vec![Fixed::ONE]; 8]);
    let [home, near, far] = calm_places(&mut s);
    let me = s.empires[1].id;
    for (star, orbit) in [home, near, far] {
        let p = planet_at(&mut s, star, orbit);
        p.economy.research = Fixed::from_int(50);
        p.economy.gross_product = 1000;
        p.budget.balance = 1000;
        p.budget.income = 0;
        p.budget.shares = [0; 7];
    }
    s.empires[1].systems = vec![home.0, near.0, far.0];
    let read = |s: &moo3_sim::GameState, c: &[Command]| {
        let i = moo3_sim::finance_ai::input(s, me, true, c).unwrap();
        (i.planet_spending, i.planet_military, i.research_room)
    };
    let set = |(star, orbit): (moo3_core::StarId, u8), category, share| Command::SetSpendingShare {
        star,
        orbit,
        category,
        share,
    };
    assert_eq!(read(&s, &[]), (0, 0, 150));
    // Military money ordered this turn counts already.
    assert_eq!(read(&s, &[set(home, 1, 200)]), (200, 200, 150));
    // Every planet's research money is spending, but only what the last
    // planet buys fills the room (the original's slip).
    let (spent, _, room) = read(&s, &[set(home, 5, 900), set(near, 5, 900)]);
    assert_eq!((spent, room), (1800, 150));
    let (spent, _, room) = read(&s, &[set(far, 5, 900)]);
    assert_eq!((spent, room), (900, 100));
}

#[test]
fn the_adviser_counts_fixed_military_costs_and_pollution_as_it_stands() {
    let mut s = calm_world(|_| {});
    let [home, near, far] = calm_places(&mut s);
    let me = s.empires[1].id;
    for (star, orbit) in [home, near, far] {
        let p = planet_at(&mut s, star, orbit);
        p.economy.gross_product = 1000;
        p.budget.balance = 1000;
        p.budget.income = 0;
        p.budget.shares = [0; 7];
        p.budget.upkeep = [0; 5];
    }
    s.empires[1].systems = vec![home.0, near.0, far.0];
    let read = |s: &moo3_sim::GameState| {
        let i = moo3_sim::finance_ai::input(s, me, true, &[]).unwrap();
        (i.planet_spending, i.planet_military)
    };
    assert_eq!(read(&s), (0, 0));
    // A fixed military cost is spending, and military spending too.
    planet_at(&mut s, home.0, home.1).budget.upkeep = [0, 16, 0, 80, 0];
    assert_eq!(read(&s), (96, 16));
    // Pollution left over from last turn is priced from the planet's own
    // figures, not from what its last economy turn kept.
    let p = planet_at(&mut s, near.0, near.1);
    p.economy.pollution_from_people = Fixed::from_int(30);
    assert_eq!(read(&s), (96 + 30, 16));
}

/// Planets ask for money (order 20); the grants go to those that asked,
/// arrive with the taxes, and the request is done with.
#[test]
fn grants_reach_the_planets_that_asked() {
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let loss = Fixed::from_ratio(1, 20).unwrap();
    let mut s = calm_world(|r| r.government.transfer_loss = vec![loss; 4]);
    let [_, near, far] = calm_places(&mut s);
    let me = s.empires[1].id;
    for (star, orbit) in [near, far] {
        let b = &mut planet_at(&mut s, star, orbit).budget;
        (b.balance, b.income) = (10, 10);
    }
    let ask = |(star, orbit): (moo3_core::StarId, u8), amount| Command::AskMoney {
        star,
        orbit,
        amount,
    };
    // More than the home planet's own governor asks for.
    const MUCH: u32 = 1_000_000;
    // Another empire's planet.
    let mut b = CommandBuffer::new(Issuer::Empire(s.empires[2].id), s.turn);
    b.push(ask(near, 50));
    assert_eq!(s.clone().advance(&[b]).rejected.len(), 1);
    let turn = |s: &moo3_sim::GameState, money, asked: &[(moo3_core::StarId, u8)]| {
        let mut s = s.clone();
        s.empires[1].budget_items[moo3_sim::empire::GRANTS] = money;
        let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
        for &p in asked {
            b.push(ask(p, MUCH));
        }
        let r = s.advance(&[b]);
        assert!(r.rejected.is_empty(), "{:?}", r.rejected);
        s
    };
    let mut without = turn(&s, 0, &[far]);
    let asked = |s: &moo3_sim::GameState| {
        let mut asks = s.empires[1].asks.iter();
        asks.any(|&a| a == (far.0, far.1, i64::from(MUCH)))
    };
    // With nothing to give, the request waits.
    assert!(asked(&without));
    let mut with = turn(&s, 200, &[far]);
    assert!(!asked(&with));
    assert_eq!(with.empires[1].transfers_lost, 10);
    let money = |s: &mut moo3_sim::GameState, (star, orbit): (moo3_core::StarId, u8)| {
        let b = &planet_at(s, star, orbit).budget;
        (b.granting, b.granted, b.balance)
    };
    let before = money(&mut without, far);
    assert_eq!(money(&mut with, far), (0, 190, before.2 + 190));
    assert_eq!(money(&mut with, near), money(&mut without, near));
    // Next turn it was granted nothing.
    with.empires[1].budget_items[moo3_sim::empire::GRANTS] = 0;
    with.advance(&[]);
    assert_eq!(money(&mut with, far).1, 0);
}

/// Military grants (budget item 1) buy build points for the military
/// queues on top of the planets' own money, and what finds nothing to
/// build comes back. A person's empire spends them too (a computer's
/// finance ministry would set the item afresh here).
#[test]
fn military_grants_speed_up_the_military_queues() {
    use moo3_sim::empire::{Controller, MILITARY_GRANTS};
    use moo3_sim::shipyard::BuildItem;
    let mut s = calm_world(|_| {});
    let (star, orbit) = home_planet(&s, 1);
    let ship = |cost| BuildItem {
        design: 0,
        count: 1,
        cost,
        min_turns: 1,
        turns: 1,
        progress: 0,
        building: None,
        troop: false,
        governor: false,
        region: None,
        scrap: false,
    };
    s.empires[1].controller = Controller::Human;
    let turn = |cost: Option<i64>, money| {
        let mut s = s.clone();
        s.empires[1].budget_items[MILITARY_GRANTS] = money;
        let p = planet_at(&mut s, star, orbit);
        assert!(p.economy.industry > Fixed::ZERO);
        p.ship_queue = cost.map(ship).into_iter().collect();
        s.advance(&[]);
        let treasury = s.empires[1].treasury;
        let q = &planet_at(&mut s, star, orbit).ship_queue;
        (q.first().map_or(0, |i| i.progress), treasury)
    };
    let (own, before) = turn(Some(1_000_000), 0);
    let (helped, after) = turn(Some(1_000_000), 40);
    assert!(helped > own, "{helped} after {own}");
    assert_eq!(after, before - 40);
    // Nothing to build: all of it comes back.
    assert_eq!(turn(None, 40).1, turn(None, 0).1);
}

/// A fighter base finished this turn already guards its system against
/// piracy, as the ships do: it takes the same unrest off as one that
/// stood before.
#[test]
fn a_base_calms_its_system_the_turn_it_is_finished() {
    use moo3_sim::modifiers::{Combine, Entry, Tag};
    let mut base = Tag::new("");
    let mut s = calm_world(|r| {
        r.government.unrest_bad = [0, 0, 3].map(Fixed::from_int).to_vec();
        let app = &mut r.research.applications[0];
        base = Tag::new(&app.id);
        app.building.place = Some(moo3_sim::planet_buildings::Place::Planet);
        app.values = vec![Entry {
            tag: Tag::new("FightBas"),
            op: Combine::Add,
            value: Fixed::ONE,
        }];
    });
    s.advance(&[]);
    s.advance(&[]);
    let (star, orbit) = home_planet(&s, 1);
    // Nothing else guards it.
    let me = s.empires[1].id;
    for ship in s.fleets.ships.iter_mut().filter(|x| x.owner == me) {
        ship.gone = true;
    }
    let item = moo3_sim::shipyard::BuildItem {
        design: 0,
        count: 1,
        cost: 1,
        min_turns: 0,
        turns: 1,
        progress: 0,
        building: Some((base, 0x0300_0000)),
        troop: false,
        governor: false,
        region: None,
        scrap: false,
    };
    let unrest = |edit: &dyn Fn(&mut moo3_sim::system::Planet)| {
        let mut s = s.clone();
        s.empires[1].budget_items[moo3_sim::empire::MILITARY_GRANTS] = 40;
        edit(planet_at(&mut s, star, orbit));
        s.advance(&[]);
        let p = planet_at(&mut s, star, orbit);
        let stands = p.buildings.contains(&base);
        (
            stands,
            moo3_sim::government::unrest_count(&p.body.regions).0,
        )
    };
    let none = unrest(&|_| {});
    let stood = unrest(&|p| p.buildings.push(base));
    let built = unrest(&|p| p.ship_queue = vec![item.clone()]);
    assert!(
        !none.0 && stood.0 && built.0,
        "{none:?} {stood:?} {built:?}"
    );
    assert!(none.1 > stood.1, "{none:?} {stood:?}");
    assert_eq!(built, stood);
}

/// With no seat in a system, its main planet is the one its tax goes to:
/// the first the empire gained, not the innermost. Only there may a
/// `System` building go (`0x6d9d60`, `0x666680`).
#[test]
fn the_first_planet_gained_is_the_main_one() {
    use moo3_sim::planet_buildings::Rank;
    let mut s = calm_world(|_| {});
    let (star, orbit) = home_planet(&s, 1);
    let me = s.empires[1].id;
    let at = star.0 as usize;
    let system = s.galaxy.systems[at].as_mut().unwrap();
    let home = system
        .planets
        .iter()
        .position(|p| p.orbit == orbit)
        .unwrap();
    let copy = |new: u8| {
        let mut p = system.planets[home].clone();
        p.orbit = new;
        p.budget = Default::default();
        for r in &mut p.body.regions {
            r.area_buildings = Default::default();
        }
        p
    };
    system.planets = vec![copy(1), copy(2), copy(3)];
    let main = |s: &moo3_sim::GameState| -> Vec<u8> {
        (1..=3).filter(|&o| Rank::of(s, me, at, o).main).collect()
    };
    s.empires[1].holdings = vec![(star.0, vec![3, 2, 1])];
    assert_eq!(main(&s), [3]);
    // The planet a save names collects, whatever the order.
    let planets = |s: &mut moo3_sim::GameState| s.galaxy.systems[at].take().unwrap();
    let mut system = planets(&mut s);
    system.planets[1].budget.collects_for = Some(me);
    s.galaxy.systems[at] = Some(system);
    assert_eq!(main(&s), [2]);
    // A system seat finished on another planet makes that one the main
    // one (`0x6a26e0`, `0x6d9d30`), and it stays the only one.
    let mut system = planets(&mut s);
    moo3_sim::system::set_main(&mut system, 0);
    s.galaxy.systems[at] = Some(system);
    assert_eq!(main(&s), [1]);
    let mut system = planets(&mut s);
    moo3_sim::system::set_main(&mut system, 1);
    s.galaxy.systems[at] = Some(system);
    assert_eq!(main(&s), [2]);
    // Lost, it hands on to the first left in that order.
    let mut system = planets(&mut s);
    system.planets[1].owner = None;
    s.galaxy.systems[at] = Some(system);
    assert_eq!(main(&s), [3]);
}

/// The system's tax goes to one of the empire's planets there: the first
/// it had, until it loses it.
#[test]
fn one_planet_collects_its_systems_tax() {
    use moo3_sim::system::collector;
    let mut s = calm_world(|_| {});
    let (star, orbit) = home_planet(&s, 1);
    let me = s.empires[1].id;
    let other = s.empires[2].id;
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let home = system
        .planets
        .iter()
        .position(|p| p.orbit == orbit)
        .unwrap();
    let held = [(star.0, vec![orbit])];
    assert_eq!(collector(system, me, star.0, &held), Some(home));
    assert_eq!(collector(system, other, star.0, &[]), None);
    // A planet further in, gained later, does not take over.
    let mut inner = system.planets[home].clone();
    inner.budget = Default::default();
    system.planets.insert(0, inner);
    assert_eq!(collector(system, me, star.0, &held), Some(home + 1));
    // Losing the first hands it on, and the new owner collects there.
    system.planets[home + 1].owner = Some(other);
    assert_eq!(collector(system, me, star.0, &held), Some(0));
    assert_eq!(collector(system, other, star.0, &[]), Some(home + 1));

    // The home planet's income has both taxes.
    let mut s = calm_world(|_| {});
    s.empires[1].taxes.system = Fixed::ZERO;
    let mut taxed = s.clone();
    taxed.empires[1].taxes.system = Fixed::from_ratio(1, 10).unwrap();
    s.advance(&[]);
    taxed.advance(&[]);
    let own = planet_at(&mut s, star, orbit).budget.income;
    let p = planet_at(&mut taxed, star, orbit);
    let gross = p.economy.gross_product;
    assert!(gross >= 10, "{gross}");
    assert!(p.budget.income > own);
}

/// Tax Income goes by the collection rate the turn collected at until the
/// next turn: the original fills the government areas' lists before the
/// turn's forced labour and only reads them for the screen (`0x69d930`).
#[test]
fn tax_income_keeps_the_rate_the_turn_collected_at() {
    use moo3_sim::economy::AreaKind;
    let half = Fixed::from_ratio(1, 2).unwrap();
    let mut s = calm_world(|r| r.dea.gov_tax_money = [[half; 5]; 4]);
    let (star, orbit) = home_planet(&s, 1);
    let other = s.empires[2].id;
    let p = planet_at(&mut s, star, orbit);
    p.body.regions[0].areas.0[0] = Some(AreaKind::Government);
    // It would set the next turn's rate, which the screen goes by.
    p.viceroy_off = true;
    let tax = |s: &mut moo3_sim::GameState| {
        let p = planet_at(s, star, orbit).clone();
        let shown = moo3_sim::homeworld::tax_income(s, star.0 as usize, &p);
        (shown, p.budget.income)
    };
    s.advance(&[]);
    let (shown, took) = tax(&mut s);
    assert!(took > 0);
    assert_eq!(shown, took);
    // What the area gives by now does not count until the next turn.
    planet_at(&mut s, star, orbit).body.regions[0].areas.0[0] = None;
    assert_eq!(tax(&mut s).0, took);
    let mut anew = s.clone();
    planet_at(&mut anew, star, orbit).budget.collected_at = None;
    assert!(tax(&mut anew).0 < took, "as things stand it is less");
    // So does a system rate just ordered, in place of the empire's.
    let mut ordered = s.clone();
    ordered.empires[1].taxes.system = half;
    let p = planet_at(&mut s, star, orbit).clone();
    let at_half = moo3_sim::homeworld::tax_income_at(&s, star.0 as usize, &p, half);
    assert!(at_half > took);
    assert_eq!(tax(&mut ordered).0, at_half);
    // The planet's rate counts at once, and a new owner's rate is its own.
    let mut free = s.clone();
    free.empires[1].taxes.system = Fixed::ZERO;
    planet_at(&mut free, star, orbit).tax_rate = Fixed::ZERO;
    assert_eq!(tax(&mut free).0, 0);
    let mut lost = s.clone();
    planet_at(&mut lost, star, orbit).owner = Some(other);
    let mut fresh = lost.clone();
    planet_at(&mut fresh, star, orbit).budget = Default::default();
    assert_eq!(tax(&mut lost).0, tax(&mut fresh).0);
    // It is in a stored state, so a loaded game shows the same.
    let again = s.to_snapshot().unwrap();
    let mut again = moo3_sim::GameState::from_snapshot(&again, &s).unwrap();
    assert_eq!(tax(&mut again).0, took);
}

/// A queued item can be taken out of any of the three queues, by the
/// planet's owner only.
#[test]
fn queued_items_can_be_taken_out() {
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let mut s = calm_world(|_| {});
    let (star, orbit) = home_planet(&s, 1);
    let item = |design| moo3_sim::shipyard::BuildItem {
        design,
        count: 1,
        cost: 1_000_000,
        min_turns: 5,
        turns: 0,
        progress: 0,
        building: None,
        troop: false,
        governor: false,
        region: None,
        scrap: false,
    };
    planet_at(&mut s, star, orbit).improvement_queue = vec![item(1), item(2), item(3)];
    let take = |queue, at| Command::RemoveBuild {
        star,
        orbit,
        queue,
        at,
    };
    let mut mine = CommandBuffer::new(Issuer::Empire(s.empires[1].id), s.turn);
    mine.push(take(2, 1))
        .push(take(2, 2))
        .push(take(3, 0))
        .push(take(0, 0));
    let mut theirs = CommandBuffer::new(Issuer::Empire(s.empires[2].id), s.turn);
    theirs.push(take(2, 0));
    let r = s.advance(&[mine, theirs]);
    assert_eq!(r.rejected.len(), 4, "{:?}", r.rejected);
    let left: Vec<u16> = planet_at(&mut s, star, orbit)
        .improvement_queue
        .iter()
        .map(|i| i.design)
        .collect();
    // (The governor may have added one of its own.)
    assert!(left.contains(&1) && left.contains(&3), "{left:?}");
    assert!(!left.contains(&2), "{left:?}");
    // Marked items go once all the orders are in; a mark taken off leaves
    // the item.
    planet_at(&mut s, star, orbit).improvement_queue = vec![item(1), item(2), item(3)];
    let mark = |at, on| Command::ScrapBuild {
        star,
        orbit,
        queue: 2,
        at,
        on,
    };
    let mut mine = CommandBuffer::new(Issuer::Empire(s.empires[1].id), s.turn);
    mine.push(mark(0, true))
        .push(mark(1, true))
        .push(mark(1, false))
        .push(mark(9, true));
    let r = s.advance(&[mine]);
    assert_eq!(r.rejected.len(), 1, "{:?}", r.rejected);
    let queue = &planet_at(&mut s, star, orbit).improvement_queue;
    let left: Vec<u16> = queue.iter().map(|i| i.design).collect();
    assert!(!left.contains(&1), "{left:?}");
    assert!(left.contains(&2) && left.contains(&3), "{left:?}");
}

/// A queued item can be moved to one of the first three places (order 61's
/// move), by the planet's owner only.
#[test]
fn queued_items_can_be_moved_forward() {
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let mut s = calm_world(|_| {});
    let (star, orbit) = home_planet(&s, 1);
    let item = |design| moo3_sim::shipyard::BuildItem {
        design,
        count: 1,
        cost: 1_000_000,
        min_turns: 5,
        turns: 0,
        progress: 0,
        building: None,
        troop: false,
        governor: false,
        region: None,
        scrap: false,
    };
    planet_at(&mut s, star, orbit).improvement_queue = (1..=5).map(item).collect();
    let shift = |queue, from, to| Command::MoveBuild {
        star,
        orbit,
        queue,
        from,
        to,
    };
    let mut mine = CommandBuffer::new(Issuer::Empire(s.empires[1].id), s.turn);
    mine.push(shift(2, 4, 0))
        .push(shift(2, 0, 3))
        .push(shift(2, 5, 0))
        .push(shift(3, 0, 0));
    let mut theirs = CommandBuffer::new(Issuer::Empire(s.empires[2].id), s.turn);
    theirs.push(shift(2, 1, 0));
    let r = s.advance(&[mine, theirs]);
    assert_eq!(r.rejected.len(), 4, "{:?}", r.rejected);
    let order: Vec<u16> = planet_at(&mut s, star, orbit)
        .improvement_queue
        .iter()
        .map(|i| i.design)
        .collect();
    // (The governor may have added one of its own at the end.)
    assert_eq!(order[..5], [5, 1, 2, 3, 4], "{order:?}");
}

/// A spaceport pays for local travel into its planet's gross product, and
/// two planets of one system with ports trade, which is taxed beside it.
#[test]
fn spaceports_bring_in_money() {
    use moo3_sim::economy::AreaKind;
    let mut s = calm_world(|rules| {
        let names = std::iter::repeat_n(String::new(), 18);
        rules.dea.base_values = names.map(|n| (n, Fixed::ZERO)).collect();
        for v in [2, 1, 1, 1, 1, 1] {
            let v = Fixed::from_int(v);
            rules.dea.base_values.push((String::new(), v));
        }
        rules.dea.population_req[7] = [Fixed::ZERO; 2];
    });
    let (star, orbit) = home_planet(&s, 1);
    // A second planet like the home planet, in the same system.
    let mut twin = planet_at(&mut s, star, orbit).clone();
    twin.orbit = (0..20)
        .find(|o| {
            let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
            system.planets.iter().all(|p| p.orbit != *o)
        })
        .unwrap();
    twin.budget = Default::default();
    let second = twin.orbit;
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    system.planets.push(twin);
    let port = |s: &mut moo3_sim::GameState, orbit| {
        let p = planet_at(s, star, orbit);
        let region = p.body.regions.iter_mut();
        let region = region.max_by_key(|r| r.population).unwrap();
        assert!(region.population > Fixed::ONE);
        region.areas.0[2] = Some(AreaKind::Spaceport);
    };
    let turn = |s: &moo3_sim::GameState| {
        let mut s = s.clone();
        s.advance(&[]);
        let p = planet_at(&mut s, star, orbit);
        (p.economy.gross_product, p.economy.trade, p.budget.income)
    };
    let without = turn(&s);
    assert_eq!(without.1, 0);
    // One port: local travel, and nobody to trade with.
    port(&mut s, orbit);
    let alone = turn(&s);
    assert!(alone.0 > without.0, "{alone:?} {without:?}");
    assert_eq!(alone.1, 0);
    // Two: the same gross product, and trade on top.
    port(&mut s, second);
    let both = turn(&s);
    assert_eq!(both.0, alone.0);
    assert!(both.1 > 0, "{both:?}");
    assert!(both.2 >= alone.2);
}

/// Ports reach through a wormhole as along a lane (star slot 64 walks every
/// link of a star). Until network protocol 137 they did not.
#[test]
fn spaceports_trade_through_wormholes() {
    use moo3_sim::economy::AreaKind;
    let mut s = calm_world(|rules| {
        let names = std::iter::repeat_n(String::new(), 18);
        rules.dea.base_values = names.map(|n| (n, Fixed::ZERO)).collect();
        for v in [2, 1, 1, 1, 1, 1] {
            let v = Fixed::from_int(v);
            rules.dea.base_values.push((String::new(), v));
        }
        rules.dea.population_req[7] = [Fixed::ZERO; 2];
        // Ports reach one jump.
        rules.dea.base_capacity[7][0] = 2;
        rules.dea.port_distance = [[Fixed::ONE; 12]; 4];
    });
    let homes = [home_planet(&s, 1), home_planet(&s, 2)];
    for (star, orbit) in homes {
        let p = planet_at(&mut s, star, orbit);
        let region = p.body.regions.iter_mut();
        let region = region.max_by_key(|r| r.population).unwrap();
        region.areas.0[2] = Some(AreaKind::Spaceport);
    }
    s.galaxy.lanes.clear();
    s.galaxy.offroad.clear();
    s.galaxy.wormholes.clear();
    let trade = |s: &moo3_sim::GameState, past| {
        let mut s = s.clone();
        s.advance_by(&[], past);
        homes.map(|(star, orbit)| planet_at(&mut s, star, orbit).economy.trade)
    };
    assert_eq!(trade(&s, Default::default()), [0, 0]);
    s.galaxy.wormholes.push(moo3_sim::galaxy::Wormhole {
        a: homes[0].0,
        b: homes[1].0,
        two_way: false,
        length: 4,
    });
    let [mine, theirs] = trade(&s, Default::default());
    assert!(mine > 0 && theirs > 0, "{mine} {theirs}");
    let past = moo3_sim::PastRules {
        wormholes_untraded: true,
        ..Default::default()
    };
    assert_eq!(trade(&s, past), [0, 0]);
}

/// The relations' trade multiplier (sanctions, an embargo, an open
/// border) is back at 1 before the orders (`0x5bebf0`), so planets of two
/// empires trade in full whatever the last turn left there; and an
/// intelligence agreement shares what the two have explored, with no
/// report.
#[test]
fn trade_multipliers_start_afresh_and_intelligence_shares_the_map() {
    use moo3_sim::diplomacy::{Message, INTELLIGENCE_TRADE};
    use moo3_sim::economy::AreaKind;
    let mut s = calm_world(|rules| {
        let names = std::iter::repeat_n(String::new(), 18);
        rules.dea.base_values = names.map(|n| (n, Fixed::ZERO)).collect();
        for v in [2, 1, 1, 1, 1, 1] {
            let v = Fixed::from_int(v);
            rules.dea.base_values.push((String::new(), v));
        }
        rules.dea.population_req[7] = [Fixed::ZERO; 2];
    });
    let (me, them) = (s.empires[1].id, s.empires[2].id);
    let (star, orbit) = home_planet(&s, 1);
    // The other empire has a planet like the home planet beside it.
    let mut twin = planet_at(&mut s, star, orbit).clone();
    twin.orbit = (0..20)
        .find(|o| {
            let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
            system.planets.iter().all(|p| p.orbit != *o)
        })
        .unwrap();
    twin.budget = Default::default();
    twin.owner = Some(them);
    let second = twin.orbit;
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    system.planets.push(twin);
    for orbit in [orbit, second] {
        let p = planet_at(&mut s, star, orbit);
        let region = p.body.regions.iter_mut();
        let region = region.max_by_key(|r| r.population).unwrap();
        region.areas.0[2] = Some(AreaKind::Spaceport);
    }
    s.advance(&[]);
    assert!(s.diplomacy.relation(me, them).unwrap().contact > 0);
    let trade = |mult: i64| {
        let mut s = s.clone();
        s.diplomacy.relation_mut(me, them).unwrap().trade_mult = Fixed::from_int(mult);
        s.advance(&[]);
        planet_at(&mut s, star, orbit).economy.trade
    };
    assert!(trade(1) > 0);
    assert_eq!(trade(0), trade(1), "an embargo's multiplier is gone");

    // Each knows a star the other does not.
    let unknown: Vec<_> = (0..s.galaxy.stars.len() as u32)
        .map(moo3_core::StarId)
        .filter(|&x| !s.fog.is_explored(me, x) && !s.fog.is_explored(them, x))
        .take(3)
        .collect();
    s.fog.explore(&mut s.galaxy, me, unknown[0]);
    s.fog.explore(&mut s.galaxy, them, unknown[1]);
    let mut apart = s.clone();
    apart.advance(&[]);
    assert!(!apart.fog.is_explored(them, unknown[0]));
    let deal = Message::new(INTELLIGENCE_TRADE, them, me, 3, false);
    let r = s.diplomacy.relation_mut(me, them).unwrap();
    r.war_declaration = None;
    r.trade.push(deal);
    let report = s.advance(&[]);
    for e in [me, them] {
        assert!(s.fog.is_explored(e, unknown[0]) && s.fog.is_explored(e, unknown[1]));
        assert!(!s.fog.is_explored(e, unknown[2]));
    }
    let told = moo3_sim::reports::kind::EXP_ENTIRE_SYSTEM;
    assert!(report.reports.iter().all(|r| r.kind != told));
}

/// A task force with a planet destroyer destroys an empire's planet: its
/// people, areas and buildings go, nobody can live there again, its
/// troops go home, and both empires hear of it.
#[test]
fn a_planet_is_destroyed() {
    use moo3_sim::ground::{GroundForce, Trooper};
    use moo3_sim::reports::kind;
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (mut s, tf, _, star, orbit) = invasion_setup(Vec::new());
    let (me, them) = (s.empires[1].id, s.empires[2].id);
    let destroy = Command::DestroyPlanet {
        task_force: tf,
        star,
        orbit,
    };
    let order = |s: &moo3_sim::GameState| {
        let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
        b.push(destroy.clone());
        b
    };
    // Without a destroyer aboard the order is refused.
    let mut plain = s.clone();
    let b = order(&plain);
    assert_eq!(plain.advance(&[b]).rejected.len(), 1);

    // The weapon counts only on a mount that can carry it.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let mut tech = g.tech.clone();
    for (key, id, value) in [
        ("TAMadeUp", "MadeUpWp", "PntDstWp = 1"),
        ("TABigOne", "BigMount", "PntDstMt = 1"),
    ] {
        let mut a = g.tech.applications[0].clone();
        a.string_key = key.into();
        a.type_id = id.into();
        a.values = moo3_data::modifier::parse_list(value).unwrap();
        tech.applications.push(a);
    }
    let mut rules = (**s.fleet_rules.as_ref().unwrap()).clone();
    rules.design = Some(std::sync::Arc::new(moo3_sim::designer::DesignRules {
        tech,
        combat: g.combat.clone(),
    }));
    s.fleet_rules = Some(std::sync::Arc::new(rules));
    let tag = moo3_data::ships::Tag::new;
    for (mount, refused) in [("TASMALL", 1), ("TABIGONE", 0)] {
        for d in &mut s.empires[1].designs {
            d.combat.weapons = vec![(tag("MadeUpWp"), tag(mount))];
        }
        let mut s = s.clone();
        let b = order(&s);
        assert_eq!(s.advance(&[b]).rejected.len(), refused, "{mount}");
    }

    let planet = |s: &moo3_sim::GameState| {
        let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
        system
            .planets
            .iter()
            .find(|p| p.orbit == orbit)
            .unwrap()
            .clone()
    };
    for p in &mut s.galaxy.systems[star.0 as usize].as_mut().unwrap().planets {
        if p.orbit == orbit {
            p.troops = vec![GroundForce {
                empire: them,
                units: vec![Trooper::default(); 2],
                breaking: false,
                kind: 0,
                formed: None,
                fought: false,
                name: String::new(),
            }];
        }
    }
    let pool = s.empires[2].troop_pool.iter().flatten().count();
    let mut rng = moo3_core::rng::GameRng::new(1);
    let mut direct = s.clone();
    assert!(direct.destroy_planet(star, orbit, me, &mut rng));
    assert!(!direct.destroy_planet(star, orbit, me, &mut rng));
    let back = direct.empires[2].troop_pool.iter().flatten().count();
    assert_eq!(back, pool + 2);
    assert_eq!(disbands(&direct.reports).len(), 1, "told once");
    assert_eq!(direct.empires[2].capital, None);

    let b = order(&s);
    let report = s.advance(&[b]);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    let p = planet(&s);
    assert!(p.body.destroyed && p.owner.is_none() && p.troops.is_empty());
    assert!(p.buildings.is_empty());
    for r in &p.body.regions {
        assert_eq!(r.population, moo3_core::Fixed::ZERO);
        assert!(r.areas.0.iter().all(Option::is_none) && r.holder.is_none());
        assert_eq!(r.ecosystem, moo3_sim::destroy::NO_ECOSYSTEM);
    }
    let told = |e, k: &str| {
        let all = report.reports.iter();
        all.filter(|r| r.empire == e && r.kind == k).count()
    };
    assert_eq!(told(me, kind::WE_DESTROYED), 1);
    assert_eq!(told(them, kind::THEY_DESTROYED), 1);
    assert_eq!(told(them, kind::THEY_BOMBARDED), 0);
    // Nothing lives there again.
    for _ in 0..3 {
        s.advance_turn();
    }
    let p = planet(&s);
    assert!(p.owner.is_none());
    assert!(p
        .body
        .regions
        .iter()
        .all(|r| r.population == moo3_core::Fixed::ZERO));
}

/// The AI's planet destroyers, designed with every technology, can
/// destroy planets; its other ships only when they carry the same weapon.
#[test]
fn real_planet_destroyers_can_destroy() {
    use moo3_sim::designer::{self, Catalog};
    let Some(install) = moo3_data::Install::from_env() else {
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let catalog = Catalog::new(&g.tech, &g.combat, |_| true);
    let rules = &g.task_forces.ships;
    let mut able = 0;
    for hull in 0..catalog.hulls.len() {
        for mission in [2usize, 3] {
            let made = designer::auto_design(
                &catalog,
                &rules[mission],
                mission as u32,
                Some(hull),
                Some(2),
                1,
                0,
            );
            let Some(made) = made else { continue };
            let d = moo3_sim::fleet::Design::from_data(&made.design, &[]);
            let can = moo3_sim::destroy::can_destroy(&g.tech, &d);
            eprintln!(
                "mission {mission} hull {hull}: {can} {:?}",
                d.combat.weapons
            );
            able += usize::from(can && mission == 2);
        }
    }
    assert!(able > 0);
}

/// Plan 5.10: every colony gets two classes each turn, a person's own
/// class (31 and up) stays, and order 45 sets a class's development plan.
#[test]
fn planets_get_classes_and_plans_follow_orders() {
    use moo3_sim::modifiers::Tag;
    use moo3_sim::{classes, Command, CommandBuffer, Issuer};
    let (mut s, human, home, orbit, _) = settlers_at_home();
    let e = s.empires.iter().find(|e| e.id == human).unwrap();
    let (at, cap) = (e.home.unwrap(), e.capital.unwrap());
    s.advance(&[]);
    // The homeworld is in its capital's system: Core.
    assert_eq!(
        planet_at(&mut s, at, cap).standing.classes[0],
        classes::CORE
    );
    let mine = classes::PLAYER_DEFINED + 2;
    let plan = Some(Tag::new("PlanMine"));
    let mut b = CommandBuffer::new(Issuer::Empire(human), s.turn);
    b.push(Command::SetPlanetClass {
        star: at,
        orbit: cap,
        which: 1,
        class: mine,
    });
    b.push(Command::SetDevelopmentPlan {
        class: classes::CORE,
        slot: 1,
        plan,
    });
    // Not its planet, and no such slot.
    b.push(Command::SetPlanetClass {
        star: home,
        orbit,
        which: 0,
        class: classes::SMALL,
    });
    b.push(Command::SetDevelopmentPlan {
        class: classes::CORE,
        slot: 3,
        plan,
    });
    let turn = s.advance(&[b]);
    assert_eq!(turn.rejected.len(), 2);
    let p = planet_at(&mut s, at, cap);
    assert_eq!(p.standing.classes, [classes::CORE, mine]);
    let e = s.empires.iter().find(|e| e.id == human).unwrap();
    assert_eq!(e.plans.0, vec![(classes::CORE, [None, plan, None])]);
}

/// The Master's notes from the install's `MastersNotes.txt`, and the seen
/// flags the original's saves keep for them (`MASTERSV`).
#[test]
fn masters_notes_from_the_install() {
    use moo3_data::rules::masters_notes::{self, SCREENS};
    use moo3_sim::masters_notes::{Button, MastersNotes};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let notes = masters_notes::load(&install.rules().unwrap());
    assert_eq!(notes.len(), 50);
    let by = |key: &str| notes.iter().find(|n| n.key == key).unwrap().clone();
    let planet = SCREENS
        .iter()
        .position(|s| *s == "kMNPlanetScreen")
        .unwrap() as u8;
    assert_eq!(by("Plan1").screen, planet);
    assert_eq!((by("Plan1").next, by("Plan2").next), (4, 5));
    assert_eq!(by("Plan4").min_turn, 5);
    // `ShpF1` names a next note `ShpDF` that no row has.
    assert_eq!(by("ShpF1").next, 0);
    assert_eq!(
        (by("GMap1").size, by("GMap1").across, by("GMap1").down),
        (1, 0, 2)
    );

    let mut m = MastersNotes::new(notes);
    assert_eq!(m.open(planet, 1).map(|n| n.key.as_str()), Some("Plan1"));
    assert_eq!(m.button(), Some(Button::Next));
    assert_eq!(m.press_next().map(|n| n.key.as_str()), Some("Plan2"));
    assert_eq!(m.press_next().map(|n| n.key.as_str()), Some("Plan3"));
    assert_eq!(m.button(), Some(Button::Close));
    assert_eq!(m.close(1), None);
    assert_eq!(m.open(planet, 5).map(|n| n.key.as_str()), Some("Plan4"));

    // Saves list every note by number, 1 to 50, with its flag.
    let dir = std::env::var("MOO3_COMPARE_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| install.root().join("SaveGameFiles"));
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for path in entries.flatten().map(|e| e.path()) {
        if path.extension().and_then(|e| e.to_str()) != Some("gam") {
            continue;
        }
        let data = std::fs::read(&path).unwrap();
        let file = path.to_string_lossy();
        let save = moo3_data::gam::Save::parse(&file, &data).unwrap();
        let saved = save.small_sections(&file).unwrap().master;
        let numbers: Vec<u32> = saved.iter().map(|&(n, _)| n).collect();
        assert_eq!(numbers, (1..=50).collect::<Vec<_>>(), "{file}");
        let mut again = MastersNotes::new(m.notes().to_vec());
        again.load_saved(&saved);
        assert_eq!(again.saved(), saved, "{file}");
        let seen: Vec<&str> = saved
            .iter()
            .filter(|s| s.1)
            .map(|s| m.notes()[s.0 as usize - 1].key.as_str())
            .collect();
        eprintln!("{file}: seen {seen:?}");
    }
}

/// Two empires for battle staging: a person (slot 1) and the computer.
fn staging_game() -> moo3_sim::GameState {
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: if i == 0 {
                Controller::Human
            } else {
                Controller::Ai
            },
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &fleet_config(), &setups);
    // The fixture's designs carry no weapons: give every one a gun.
    let gun = moo3_sim::combat::Weapon {
        max_accuracy: Fixed::ONE,
        accuracy_start: Fixed::from_int(10_000),
        accuracy_end: Fixed::from_int(20_000),
        near_damage: Fixed::from_int(10),
        far_damage: Fixed::from_int(10),
        damage_start: Fixed::from_int(10_000),
        damage_end: Fixed::from_int(20_000),
        damage_delta: None,
        shots: 1,
        fire_delay: Fixed::ONE,
        shield_penetration: Fixed::ONE,
        armor_piercing: Fixed::ONE,
        visual: 0,
    };
    for e in &mut s.empires {
        for d in &mut e.designs {
            d.combat.mounts = vec![gun];
        }
    }
    s
}

/// A ship a planet finishes this turn is in this turn's battle there, and
/// counts in the strength the scheduler shows. Until network protocol 68
/// planets built after the battles.
#[test]
fn a_ship_finished_this_turn_is_in_this_turns_battle() {
    use moo3_sim::staging::{stage_battle, Staging};
    let played = |queued: bool, spends_after_battles: bool| {
        let mut s = staging_game();
        let (star, orbit) = home_planet(&s, 2);
        // One of the owner's designs guards the system it is built in.
        let mut guard = s.empires[2].designs[0].clone();
        guard.kind = moo3_sim::fleet::HullKind::System;
        let design = u16::try_from(s.empires[2].designs.len()).unwrap();
        s.empires[2].designs.push(guard);
        let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
        let home = system.planets.iter_mut().find(|p| p.orbit == orbit);
        let home = home.unwrap();
        home.ship_queue.clear();
        if queued {
            home.ship_queue.push(moo3_sim::shipyard::BuildItem {
                design,
                count: 1,
                cost: 1,
                min_turns: 0,
                turns: 1,
                progress: 0,
                building: None,
                troop: false,
                governor: false,
                region: None,
                scrap: false,
            });
        }
        let me = s.empires[1].id;
        stage_battle(&mut s, me, Some(star), Staging::Space).unwrap();
        let past = moo3_sim::PastRules {
            spends_after_battles,
            ..Default::default()
        };
        let report = s.advance_by(&[], past);
        let fight = report.schedule.iter().find(|c| c.star == star).unwrap();
        let own = s.fleets.ships.iter().filter(|x| x.design == design).count();
        (fight.strength_of(0) + fight.strength_of(1), own)
    };
    let (without, none) = played(false, false);
    assert_eq!(none, 0);
    assert_eq!(played(true, false).0, without + 1);
    // It is built either way.
    assert_eq!(played(true, true), (without, 1));
}

/// Task forces marked to disband or be scrapped are gone before the turn's
/// battles (`0x6c34a0`), so they neither fight nor count in the strength the
/// scheduler shows. Until network protocol 70 they went after them.
#[test]
fn a_marked_task_force_is_not_in_this_turns_battle() {
    use moo3_sim::staging::{stage_battle, Staging};
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let mut start = staging_game();
    let (star, _) = home_planet(&start, 2);
    let me = start.empires[1].id;
    stage_battle(&mut start, me, Some(star), Staging::Space).unwrap();
    let there: Vec<_> = start
        .fleets
        .task_forces
        .iter()
        .filter(|t| t.owner == me && t.active() && t.star == star)
        .map(|t| t.id)
        .collect();
    assert_eq!(there.len(), 2);
    let ships = |s: &moo3_sim::GameState, id| {
        let of = |x: &&moo3_sim::fleet::Ship| !x.gone && x.task_force == Some(id);
        s.fleets.ships.iter().filter(of).count()
    };
    let mine = ships(&start, there[1]);
    assert!(mine > 0);
    let marks = [
        Command::DisbandTaskForce {
            task_force: there[1],
        },
        Command::ScrapTaskForce {
            task_force: there[1],
            on: true,
        },
    ];
    let played = |commands: &[Command], disbands_after_battles: bool| {
        let mut s = start.clone();
        let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
        b.commands.extend(commands.iter().cloned());
        let past = moo3_sim::PastRules {
            disbands_after_battles,
            ..Default::default()
        };
        let report = s.advance_by(&[b], past);
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        let fight = report.schedule.iter().find(|c| c.star == star).unwrap();
        let strength = fight.strength_of(0) + fight.strength_of(1);
        (
            strength,
            s.fleets.task_forces[there[1].0 as usize].disbanded,
        )
    };
    let (all, _) = played(&[], false);
    for mark in marks {
        let mark = [mark];
        assert_eq!(played(&mark, false), (all - mine, true), "{mark:?}");
        assert_eq!(played(&mark, true).0, all, "{mark:?}");
    }
}

/// A ground force marked by order 78 breaks up before the battles too
/// (`0x6c34a0`), so it does not defend its planet that turn. Until network
/// protocol 70 it did.
#[test]
fn a_marked_ground_force_does_not_defend_its_planet() {
    use moo3_sim::ground::Trooper;
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (mut start, tf, _, target, orbit) = invasion_setup(vec![Trooper::default(); 3]);
    let (me, them) = (start.empires[1].id, start.empires[2].id);
    let at = (target, orbit);
    lay_troops(&mut start, at, &[("A", them, 2), ("B", them, 1)]);
    let system = start.galaxy.systems[target.0 as usize].as_mut().unwrap();
    let planet = system.planets.iter_mut().find(|p| p.orbit == orbit);
    planet.unwrap().troops[0].breaking = true;
    let defended = |disbands_after_battles: bool| {
        let mut s = start.clone();
        let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
        b.push(Command::LandTroops {
            task_force: tf,
            star: target,
            orbit,
        });
        let past = moo3_sim::PastRules {
            disbands_after_battles,
            ..Default::default()
        };
        let report = s.advance_by(&[b], past);
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        assert!(troops_on(&s, at).iter().all(|f| f.name != "A"));
        let forces = report.ground[0].forces.iter();
        let named = forces.filter(|f| ["A", "B"].contains(&f.name.as_str()));
        named.map(|f| f.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(defended(false), ["B"]);
    assert_eq!(defended(true), ["A", "B"]);
}

/// `--battle space`: staging moves the attacker's task forces to the
/// nearest enemy's home, makes them enemies, and the next turn fights a
/// space battle there, the same way every time.
#[test]
fn staged_battles_are_fought() {
    let run = |person: bool| {
        let mut s = staging_game();
        if !person {
            s.empires[1].controller = moo3_sim::Controller::Ai;
        }
        let me = s.empires[1].id;
        let staged =
            moo3_sim::staging::stage_battle(&mut s, me, None, moo3_sim::staging::Staging::Space)
                .unwrap();
        assert_eq!(staged.star, s.empires[2].home.unwrap());
        assert_eq!(staged.defender, s.empires[2].id);
        assert!(!staged.task_forces.is_empty());
        assert_eq!(staged.orbit, None);
        assert!(s.diplomacy.hostile(me, staged.defender));
        let found = moo3_sim::battle::find_battles(&s);
        assert!(found.iter().any(|c| c.star == staged.star));
        let report = s.advance_turn();
        // With a person in it the combat scheduler shows it; between
        // computers it is fought at once.
        let here = |star: moo3_core::StarId, empires: &[moo3_core::EmpireId; 2]| {
            star == staged.star && empires.contains(&me) && empires.contains(&staged.defender)
        };
        if person {
            assert!(
                report.schedule.iter().any(|b| here(b.star, &b.empires)),
                "{:?}",
                report.schedule
            );
        } else {
            assert!(
                report.battles.iter().any(|b| here(b.star, &b.empires)),
                "{:?}",
                report.battles
            );
        }
        s.state_hash()
    };
    assert_eq!(run(true), run(true));
    assert_eq!(run(false), run(false));
}

/// `--battle invade`: the staged task force carries troops, a Land Troops
/// order on the defender's planet is taken and a ground battle follows.
#[test]
fn staged_invasions_land() {
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let mut s = staging_game();
    let me = s.empires[1].id;
    let staged =
        moo3_sim::staging::stage_battle(&mut s, me, None, moo3_sim::staging::Staging::Invade)
            .unwrap();
    let tf = staged.task_forces[0];
    assert!(!s.fleets.task_forces[tf.0 as usize].troops.is_empty());
    let orbit = staged.orbit.unwrap();
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::LandTroops {
        task_force: tf,
        star: staged.star,
        orbit,
    });
    let report = s.advance(&[b]);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    assert!(
        report
            .ground
            .iter()
            .any(|g| g.star == staged.star && g.orbit == orbit && g.empires[0] == me),
        "{:?}",
        report.ground
    );
}

/// `--battle invaded`: another empire's troops stand on a colony of the
/// player's and win it that turn; it is theirs when the turn is over.
#[test]
fn staged_landings_take_a_colony() {
    use moo3_sim::staging::{stage_battle, Staging};
    let mut s = staging_game();
    let me = s.empires[1].id;
    let staged = stage_battle(&mut s, me, None, Staging::Invaded).unwrap();
    assert_eq!((staged.defender, staged.escorts), (me, 0));
    let orbit = staged.orbit.unwrap();
    assert_eq!(planet_at(&mut s, staged.star, orbit).owner, Some(me));
    let report = s.advance(&[]);
    let fought = report.ground.iter().find(|g| g.star == staged.star);
    let g = fought.expect("a ground battle");
    assert_eq!((g.orbit, g.result), (orbit, moo3_sim::ground::CONQUERED));
    let owner = planet_at(&mut s, staged.star, orbit).owner;
    assert_eq!(owner, Some(g.empires[0]));
    assert_ne!(owner, Some(me));
}

/// An enemy landing can be staged on the capital or on a planet named, and
/// on no planet that is not the player's.
#[test]
fn a_landing_is_staged_where_asked() {
    use moo3_sim::staging::{stage_landing, Site};
    let game = staging_game();
    let me = moo3_core::EmpireId(1);
    let e = game.empire(me).unwrap();
    let seat = (e.home.unwrap(), e.capital.unwrap());
    let landed = |site| {
        let mut s = game.clone();
        let staged = stage_landing(&mut s, me, site)?;
        let at = (staged.star, staged.orbit.unwrap());
        let system = s.galaxy.systems[at.0 .0 as usize].as_ref().unwrap();
        let planet = system.planets.iter().find(|p| p.orbit == at.1).unwrap();
        assert!(planet.owner == Some(me) && planet.troops.iter().any(|f| f.empire != me));
        Ok::<_, String>(at)
    };
    assert_eq!(landed(Site::Capital), Ok(seat));
    assert_eq!(landed(Site::Planet(seat.0, seat.1)), Ok(seat));
    let theirs = game.empires.iter().find(|e| e.id.0 == 2).unwrap();
    let theirs = Site::Planet(theirs.home.unwrap(), theirs.capital.unwrap());
    assert!(landed(theirs).is_err());
}

/// A star nobody else holds, or an attacker that is not alive, is refused.
#[test]
fn staging_refuses_what_cannot_be_fought() {
    let mut s = staging_game();
    let me = s.empires[1].id;
    let mine = s.empires[1].home.unwrap();
    assert!(moo3_sim::staging::stage_battle(
        &mut s,
        me,
        Some(mine),
        moo3_sim::staging::Staging::Space
    )
    .is_err());
    assert!(moo3_sim::staging::stage_battle(
        &mut s,
        moo3_core::EmpireId(30),
        None,
        moo3_sim::staging::Staging::Space
    )
    .is_err());
}

/// With the original's rules and starting fleets, a staged invasion's
/// troops land on the defender's homeworld and a ground battle is fought
/// there in the same turn (what `moo3-client --battle invade` gives QA).
#[test]
fn real_staged_invasions_fight_on_the_ground() {
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, FleetRules, GalaxyConfig};
    use moo3_sim::{GameState, Issuer, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 60,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: if i == 0 {
                Controller::Human
            } else {
                Controller::Ai
            },
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let me = s.empires[1].id;
    let staged =
        moo3_sim::staging::stage_battle(&mut s, me, None, moo3_sim::staging::Staging::Invade)
            .unwrap();
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::LandTroops {
        task_force: staged.task_forces[0],
        star: staged.star,
        orbit: staged.orbit.unwrap(),
    });
    let report = s.advance(&[b]);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    assert!(
        report
            .ground
            .iter()
            .any(|g| g.star == staged.star && g.empires[0] == me),
        "{:?}",
        report.ground
    );
}

/// `--battle` on a new game with no install galaxy (the client's default
/// `GalaxyConfig`): its stars have no planets and no empire has ships, so
/// staging is refused, saying why.
#[test]
fn staging_refuses_a_galaxy_with_no_planets() {
    use moo3_sim::{Controller, EmpireSetup, GalaxyConfig, GameState};
    let setups: Vec<_> = (0..8)
        .map(|i| EmpireSetup {
            name: format!("Empire {}", i + 1),
            controller: Controller::Ai,
            start: Default::default(),
            race: i as u8,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(7, &GalaxyConfig::default(), &setups);
    let me = s.empires[1].id;
    let before = s.state_hash();
    let e = moo3_sim::staging::stage_battle(&mut s, me, None, moo3_sim::staging::Staging::Space)
        .unwrap_err();
    assert!(e.contains("no planets"), "{e}");
    assert_eq!(s.state_hash(), before);
}

/// Gives `owner` `n` more ships of its first armed design in its first
/// task force at its home (a defender's home fleet as big as the turn-100
/// autosave's 25 ships).
fn reinforce_home(s: &mut moo3_sim::GameState, owner: moo3_core::EmpireId, n: usize) {
    let home = s.empire(owner).unwrap().home.unwrap();
    let design = s
        .empire(owner)
        .unwrap()
        .designs
        .iter()
        .position(|d| !d.combat.mounts.is_empty())
        .unwrap() as u16;
    let tf = s
        .fleets
        .task_forces
        .iter()
        .find(|t| t.owner == owner && t.star == home && !t.disbanded)
        .map(|t| t.id);
    for _ in 0..n {
        let id = moo3_core::ShipId(s.fleets.ships.len() as u32);
        s.fleets.ships.push(moo3_sim::fleet::Ship {
            id,
            owner,
            design,
            star: home,
            task_force: tf,
            gone: false,
            regroup: 0,
            settle: None,
            people: None,
            orbit: None,
        });
        if let Some(tf) = tf {
            s.fleets.task_forces[tf.0 as usize].rings.escorts.push(id);
        }
    }
}

/// `--battle invade` against a big home fleet: the staged escort
/// outweighs it, wins the space battle, and the troops' ground battle is
/// fought (QA saw 1 ship against 25 lose before).
#[test]
fn staged_invasions_bring_an_escort_that_wins() {
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let mut s = staging_game();
    // The fixture's designs have no hull points: give every one some.
    for e in &mut s.empires {
        for d in &mut e.designs {
            d.combat.defenses.hull = Fixed::from_int(50);
        }
    }
    let (me, them) = (s.empires[1].id, s.empires[2].id);
    reinforce_home(&mut s, them, 25);
    let staged =
        moo3_sim::staging::stage_battle(&mut s, me, None, moo3_sim::staging::Staging::Invade)
            .unwrap();
    assert!(staged.escorts > 0, "{staged:?}");
    let hull = |s: &moo3_sim::GameState, e: moo3_core::EmpireId| -> i64 {
        s.fleets
            .ships
            .iter()
            .filter(|x| x.owner == e && x.star == staged.star && !x.gone)
            .filter_map(|x| s.design(x.owner, x.design))
            .map(|d| d.combat.defenses.hull.round())
            .sum()
    };
    assert!(hull(&s, me) >= moo3_sim::staging::ESCORT_MARGIN * hull(&s, them));
    // The escort is not in the troops' task force, which a landing disbands.
    let troops = &s.fleets.task_forces[staged.task_forces[0].0 as usize];
    assert!(staged.task_forces.len() < 2 || troops.rings.escorts.len() < staged.escorts);
    // It comes in several task forces, so that it goes after several
    // enemies at once, and no more than fight in a battle (plan row 8.2).
    let mine: Vec<_> = s
        .fleets
        .ships
        .iter()
        .filter(|x| x.owner == me && x.star == staged.star && !x.gone)
        .filter(|x| x.task_force != Some(staged.task_forces[0]))
        .collect();
    let forces: std::collections::BTreeSet<_> = mine.iter().filter_map(|x| x.task_force).collect();
    assert!(
        forces.len() > staged.task_forces.len()
            && forces.len() < moo3_sim::battle::MOST_TASK_FORCES,
        "{forces:?}"
    );
    let fighting = mine.len() as u32;
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::LandTroops {
        task_force: staged.task_forces[0],
        star: staged.star,
        orbit: staged.orbit.unwrap(),
    });
    let report = s.advance(&[b]);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    // The fixture's guns decide nothing; the real rules' test below
    // checks who wins. Every ship of the escort is in the battle.
    let space = report
        .battles
        .iter()
        .find(|b| b.star == staged.star && b.empires.contains(&me))
        .expect("a space battle at the target");
    let side = space.side_of(me).unwrap();
    assert_eq!(space.ships[side], fighting, "{space:?}");
    assert!(
        report
            .ground
            .iter()
            .any(|g| g.star == staged.star && g.empires[0] == me),
        "{:?}",
        report.ground
    );
}

/// `--battle undefended`: with a big home fleet, bases and ships under way
/// to help, the assault is still won with nothing lost, and the bombardment
/// phase follows with its orders.
#[test]
fn undefended_invasions_reach_the_bombardment_phase() {
    use moo3_sim::bombardment::Act;
    use moo3_sim::modifiers::Tag;
    use moo3_sim::staging::{stage_battle, Staging};
    let mut s = staging_game();
    for d in s.empires.iter_mut().flat_map(|e| &mut e.designs) {
        d.combat.defenses.hull = Fixed::from_int(50);
        d.bombard = Fixed::from_int(100);
    }
    let (me, them) = (s.empires[1].id, s.empires[2].id);
    let home = s.empires[2].home.unwrap();
    reinforce_home(&mut s, them, 140);
    let lab = Tag::new("Lab");
    for p in &mut s.galaxy.systems[home.0 as usize].as_mut().unwrap().planets {
        if p.owner == Some(them) {
            p.buildings.extend([lab, Tag::new("MisBase1")]);
            // Held by nobody's troops, the computer lands ours unasked.
            p.troops.clear();
        }
    }
    let staged = stage_battle(&mut s, me, None, Staging::Undefended).unwrap();
    assert_eq!((staged.star, staged.defender), (home, them));
    assert_eq!(staged.escorts, moo3_sim::staging::UNDEFENDED_ESCORTS);
    assert!(s.fleets.ships.iter().all(|x| x.owner != them || x.gone));
    let system = s.galaxy.systems[home.0 as usize].as_ref().unwrap();
    let p = system
        .planets
        .iter()
        .find(|p| Some(p.orbit) == staged.orbit);
    let kept = &p.unwrap().buildings;
    assert!(kept.contains(&lab) && !kept.contains(&Tag::new("MisBase1")));

    let (_, r) = orbital_turn(&s, &[Act::Control, Act::Bombard, Act::LandAll]);
    let b = r.battles.iter().find(|b| b.star == home).unwrap();
    assert_eq!((b.winner, b.lost), (Some(me), [0, 0]));
    let a = &r.attacks[0];
    assert_eq!((a.by, a.star, Some(a.orbit)), (me, home, staged.orbit));
    assert!(a.before.troops > 0 && a.before.population > Fixed::ZERO);
    assert!(a.steps[1].after.population < a.before.population);
    assert!(r.ground.iter().any(|g| g.star == home), "{:?}", r.ground);
    // Left to the computer, the troops land too.
    let (_, r) = orbital_turn(&s, &[]);
    assert_eq!(r.attacks[0].now().troops, 0);
    // With no mission picked the computer's own choice is the assault.
    let r = s.clone().advance(&[]);
    assert_eq!(r.attacks.len(), 1, "{:?}", r.schedule);
}

/// Our fleet stands by a planet of an empire we have a trade agreement with, in a
/// system where we have a planet too, and the battle is left to the computer. The
/// agreement does not stop the two from meeting, but it makes the person's border
/// policy a quiet front (`0x6378f0`), on which the computer attacks no planet: the
/// battle is called off. Until network protocol 124 a person's policy never
/// followed the stance, and the partner's planet was bombarded.
#[test]
fn a_ceded_battle_spares_a_trade_partners_planet() {
    use moo3_sim::battle_missions::{Came, ASSAULT, DEFEND};
    use moo3_sim::diplomacy::{self as d, Stance};
    use moo3_sim::staging::{stage_battle, Staging};
    use moo3_sim::{Command, PastRules};
    let mut s = staging_game();
    s.races = rules_of(&s, [1, 0, 1, 2]);
    for d in s.empires.iter_mut().flat_map(|e| &mut e.designs) {
        d.combat.defenses.hull = Fixed::from_int(50);
        d.bombard = Fixed::from_int(100);
    }
    let (me, them) = (s.empires[1].id, s.empires[2].id);
    let staged = stage_battle(&mut s, me, None, Staging::Undefended).unwrap();
    let star = staged.star;
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let mut ours = system.planets[0].clone();
    ours.orbit = system.planets.iter().map(|p| p.orbit).max().unwrap() + 1;
    ours.owner = Some(me);
    ours.troops.clear();
    system.planets.push(ours);
    let r = s.diplomacy.relation_mut(me, them).unwrap();
    r.stance = Stance::Treaty;
    r.trade = vec![d::Message::new(d::ECONOMIC_TRADE, me, them, 3, false)];
    let side = r.side_mut(me).unwrap();
    side.border_policy = d::DEFENSIVE_FRONT;
    side.seen_stance = Stance::Neutral.code() as i8;
    assert!(
        s.diplomacy.hostile(me, them),
        "they still meet as strangers do"
    );

    let fought = |s: &moo3_sim::GameState| {
        let r = s.clone().advance(&[]);
        let row = r.schedule.iter().find(|b| b.star == star).unwrap();
        let mine = row.side_of(me).unwrap();
        (row.missions[mine], row.came, r.attacks.len())
    };
    // On the front as it was, as QA saw it.
    let (mission, _, attacks) = fought(&s);
    assert_eq!((mission, attacks), (ASSAULT, 1));

    // The person's own AI player follows the stance as the turn opens.
    let policies = |s: &moo3_sim::GameState| -> Vec<Command> {
        let mut all = moo3_sim::ai::advisers(s, me);
        all.retain(|c| {
            matches!(c, Command::NoteStance { empire, .. }
                | Command::SetBorderPolicy { empire, .. } if *empire == them)
        });
        all
    };
    let (stance, policy) = (Stance::Treaty.code(), d::QUIET_FRONT);
    let note = Command::NoteStance {
        empire: them,
        stance,
    };
    let quiet = Command::SetBorderPolicy {
        empire: them,
        policy,
    };
    assert_eq!(policies(&s), [note, quiet]);
    let side = |s: &mut moo3_sim::GameState, seen: Stance, policy: u8| {
        let side = s.diplomacy.relation_mut(me, them).unwrap();
        let side = side.side_mut(me).unwrap();
        (side.seen_stance, side.border_policy) = (seen.code() as i8, policy);
    };
    side(&mut s, Stance::Treaty, d::QUIET_FRONT);
    assert_eq!(fought(&s), (DEFEND, Came::CalledOff, 0));
    // The person's own choice stands while the stance does.
    side(&mut s, Stance::Treaty, d::TOTAL_WAR_FRONT);
    assert_eq!(policies(&s), []);
    assert_eq!(fought(&s).0, ASSAULT);

    // A turn does it by itself, but not by the older rules.
    side(&mut s, Stance::Neutral, d::DEFENSIVE_FRONT);
    let after = |past| {
        let mut s = s.clone();
        s.advance_by(&[], past);
        let r = s.diplomacy.relation(me, them).unwrap();
        let mine = r.side(me).unwrap();
        (r.stance, mine.seen_stance, mine.border_policy)
    };
    let mut all = PastRules::ALL.into_iter();
    let past = all.find(|p| p.person_keeps_policies).unwrap();
    assert_eq!(after(past), (Stance::Treaty, 2, d::DEFENSIVE_FRONT));
    let today = after(PastRules::default());
    assert_eq!(today, (Stance::Treaty, 1, d::QUIET_FRONT));

    // A war makes it total war.
    s.diplomacy.relation_mut(me, them).unwrap().stance = Stance::War;
    let (stance, policy) = (Stance::War.code(), d::TOTAL_WAR_FRONT);
    let note = Command::NoteStance {
        empire: them,
        stance,
    };
    let total = Command::SetBorderPolicy {
        empire: them,
        policy,
    };
    assert_eq!(policies(&s), [note, total]);
}

/// The game's rules with these default border policies.
fn rules_of(
    s: &moo3_sim::GameState,
    border_policy: [i64; 4],
) -> Option<std::sync::Arc<moo3_sim::RaceRules>> {
    let mut rules = (**s.races.as_ref()?).clone();
    rules.military_build.border_policy = border_policy;
    Some(std::sync::Arc::new(rules))
}

/// The original builds right after the orders (planet slot 45), so what a
/// planet finished is told before the turn's battles and the planets' unrest,
/// in the order the empire gained the planets.
#[test]
fn what_was_built_is_told_before_the_battles() {
    use moo3_sim::reports::{kind, Value};
    use moo3_sim::staging::{stage_battle, Staging};
    let mut s = staging_game();
    let me = s.empires[1].id;
    let (star, orbit) = home_planet(&s, 1);
    // A second planet like the first, gained before it.
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let at = system.planets.iter().position(|p| p.orbit == orbit);
    let mut home = system.planets[at.unwrap()].clone();
    let item = moo3_sim::shipyard::BuildItem {
        design: 0,
        count: 1,
        cost: 1,
        min_turns: 0,
        turns: 1,
        progress: 0,
        building: None,
        troop: false,
        governor: false,
        region: None,
        scrap: false,
    };
    home.ship_queue = vec![item];
    let twin = 200;
    system.planets[at.unwrap()] = home.clone();
    home.orbit = twin;
    system.planets.push(home);
    s.empires[1].holdings = vec![(star.0, vec![twin, orbit])];
    stage_battle(&mut s, me, None, Staging::Undefended).unwrap();
    let r = s.advance(&[]);
    let own: Vec<_> = r.reports.iter().filter(|r| r.empire == me).collect();
    let built: Vec<_> = own
        .iter()
        .enumerate()
        .filter(|(_, r)| r.kind == kind::MILT_CONSTRUCTION_COMPLETE)
        .collect();
    let planet = |orbit| Some(Value::Planet { star, orbit });
    assert_eq!(built.len(), 2, "{own:?}");
    assert_eq!(built[0].1.value1, planet(twin));
    assert_eq!(built[1].1.value1, planet(orbit));
    let battle = own
        .iter()
        .position(|r| r.kind.starts_with("SB") || r.kind == kind::THEIR_PLANET_DEFENSELESS);
    assert!(built[1].0 < battle.expect("a battle is told"), "{own:?}");
}

/// With the original's rules and starting fleets, and the defender's home
/// fleet raised to 25 more warships: the staged invasion's escort wins the
/// space battle and the ground battle is fought.
#[test]
fn real_staged_invasions_win_their_space_battle() {
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, FleetRules, GalaxyConfig};
    use moo3_sim::{GameState, Issuer, RaceRules};
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let install = install.unwrap();
    let g = install.rules().unwrap().game_rules().unwrap();
    let designs = install.ship_designs().unwrap();
    let config = GalaxyConfig {
        star_count: 60,
        systems: Some(std::sync::Arc::new(g.stars.clone())),
        races: Some(RaceRules::new(&g, 2)),
        fleet: Some(std::sync::Arc::new(FleetRules::new(&g, &designs))),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: if i == 0 {
                Controller::Human
            } else {
                Controller::Ai
            },
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &config, &setups);
    let (me, them) = (s.empires[1].id, s.empires[2].id);
    reinforce_home(&mut s, them, 25);
    let staged =
        moo3_sim::staging::stage_battle(&mut s, me, None, moo3_sim::staging::Staging::Invade)
            .unwrap();
    assert!(staged.escorts > 0, "{staged:?}");
    let mut b = CommandBuffer::new(Issuer::Empire(me), 0);
    b.push(Command::LandTroops {
        task_force: staged.task_forces[0],
        star: staged.star,
        orbit: staged.orbit.unwrap(),
    });
    let report = s.advance(&[b]);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    let space = report
        .battles
        .iter()
        .find(|b| b.star == staged.star && b.empires.contains(&me))
        .expect("a space battle at the target");
    assert_eq!(
        space.winner,
        Some(me),
        "ships {:?} hull {:?} lost {:?}",
        space.ships,
        space.hull,
        space.lost
    );
    assert!(
        report
            .ground
            .iter()
            .any(|g| g.star == staged.star && g.empires[0] == me),
        "{:?}",
        report.ground
    );
}

/// A person's assault on an enemy home that nothing defends, with its ships
/// able to bombard and `troops` units aboard one task force.
fn orbital_setup(
    troops: usize,
) -> (
    moo3_sim::GameState,
    moo3_core::EmpireId,
    moo3_core::StarId,
    u8,
) {
    orbital_among(2, troops)
}

/// [`orbital_setup`] in a game of `empires`.
fn orbital_among(
    empires: usize,
    troops: usize,
) -> (
    moo3_sim::GameState,
    moo3_core::EmpireId,
    moo3_core::StarId,
    u8,
) {
    use moo3_sim::diplomacy::Stance;
    let units = vec![Default::default(); troops];
    let (mut s, first, second, target, orbit) = invasion_among(empires, units);
    let (me, them) = (s.empires[1].id, s.empires[2].id);
    if troops == 0 {
        s.fleets.task_forces[first.0 as usize].troops.clear();
    }
    for id in [first, second] {
        let rings = s.fleets.task_forces[id.0 as usize].rings.clone();
        for ship in rings
            .core
            .iter()
            .chain(&rings.escorts)
            .chain(&rings.pickets)
        {
            s.fleets.ships[ship.0 as usize].star = target;
        }
    }
    for ship in s.fleets.ships.iter_mut().filter(|x| x.owner == them) {
        ship.gone = true;
    }
    for d in &mut s.empires[1].designs {
        d.bombard = moo3_core::Fixed::from_int(1500);
        d.mission = 0;
    }
    let mut a = [me, them];
    a.sort();
    if s.diplomacy.relation(a[0], a[1]).is_none() {
        let staged = moo3_sim::staging::stage_battle(
            &mut s,
            me,
            Some(target),
            moo3_sim::staging::Staging::Space,
        );
        assert!(staged.is_ok(), "{staged:?}");
    }
    s.diplomacy.relation_mut(me, them).unwrap().stance = Stance::War;
    (s, me, target, orbit)
}

fn orbital_turn(
    s: &moo3_sim::GameState,
    acts: &[moo3_sim::bombardment::Act],
) -> (moo3_sim::GameState, moo3_sim::TurnReport) {
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let mut s = s.clone();
    let me = s.empires[1].id;
    let them = s.empires[2].id;
    let star = s.empires[2].home.unwrap();
    let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
    let orbit = system.planets.iter().find(|p| p.owner == Some(them));
    let orbit = orbit.unwrap().orbit;
    let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
    b.push(Command::BattleMission {
        star,
        against: them,
        mission: moo3_sim::battle_missions::ASSAULT,
    });
    for &act in acts {
        b.push(Command::OrbitalAttack { star, orbit, act });
    }
    let report = s.advance(&[b]);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    (s, report)
}

/// The strength a battle is found with goes by the computer's missions, and a
/// person's choice of Assault Planet does not change it (`0x474d00`). Only the
/// count of `0x47f2ad` has the planet, once one is picked.
#[test]
fn a_person_s_assault_counts_the_planet_only_when_counted_again() {
    use moo3_sim::battle_missions::{ASSAULT, BLOCKADE};
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (s, me, star, orbit) = orbital_setup(0);
    let them = s.empires[2].id;
    let with = |mission: u8, orbit: Option<u8>| {
        let mut s = s.clone();
        let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
        b.push(Command::BattleMission {
            star,
            against: them,
            mission,
        });
        if let Some(orbit) = orbit {
            b.push(Command::BattleTarget {
                star,
                against: them,
                orbit,
            });
        }
        let report = s.advance(&[b]);
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        let row = report.schedule.into_iter().find(|b| b.star == star);
        let row = row.unwrap();
        let theirs = 1 - row.side_of(me).unwrap();
        let recount = row.recount[theirs].iter().sum::<usize>();
        (row.strength_of(theirs), recount)
    };
    let (brought, without) = with(BLOCKADE, None);
    assert_eq!(with(ASSAULT, Some(orbit)), (brought, without + 1));
    // With none picked there is no planet to count (`0x6921c0`).
    assert_eq!(with(ASSAULT, None), (brought, without));
}

/// In a game of version 1.3 the planet counts as soon as it is assaulted, by
/// whatever planet the battle is at, so no more is ever left than was brought.
#[test]
fn an_assaulted_planet_counts_from_the_start_in_1_3() {
    use moo3_sim::battle_missions::{ASSAULT, BLOCKADE};
    use moo3_sim::{Command, CommandBuffer, Edition, Issuer};
    let (s, me, star, orbit) = orbital_setup(0);
    let them = s.empires[2].id;
    for edition in Edition::ALL {
        let counts = |mission: u8, orbit: Option<u8>| {
            let mut s = s.clone();
            s.edition = edition;
            let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
            b.push(Command::BattleMission {
                star,
                against: them,
                mission,
            });
            if let Some(orbit) = orbit {
                b.push(Command::BattleTarget {
                    star,
                    against: them,
                    orbit,
                });
            }
            let report = s.advance(&[b]);
            let row = report.schedule.into_iter().find(|b| b.star == star);
            let row = row.unwrap();
            let theirs = 1 - row.side_of(me).unwrap();
            [&row.recount, &row.left].map(|of| of[theirs].iter().sum::<usize>())
        };
        let [without, _] = counts(BLOCKADE, None);
        for picked in [Some(orbit), None] {
            let [began, left] = counts(ASSAULT, picked);
            let counted = !edition.is_original() || picked.is_some();
            assert_eq!(began, without + usize::from(counted), "{edition:?}");
            assert_eq!(left <= began, counted, "{left} / {began}, {edition:?}");
        }
    }
}

/// The planet a person picks in the scheduler's system view is the one their
/// side assaults (`0x48fb00`); one that is not the other side's is passed over.
#[test]
fn a_person_picks_the_planet_to_assault() {
    use moo3_sim::battle_missions::{Came, ASSAULT, BLOCKADE};
    use moo3_sim::{Command, CommandBuffer, Issuer};
    let (mut s, me, star, _) = orbital_setup(0);
    let them = s.empires[2].id;
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    // Three planets, the first and the last of them the enemy's.
    while system.planets.len() < 3 {
        let mut p = system.planets[0].clone();
        p.orbit = system.planets.iter().map(|q| q.orbit).max().unwrap() + 1;
        system.planets.push(p);
    }
    let n = system.planets.len();
    for (i, p) in system.planets.iter_mut().enumerate() {
        p.owner = (i == 0 || i == n - 1).then_some(them);
    }
    let orbits: Vec<u8> = system.planets.iter().map(|p| p.orbit).collect();
    let fought = |mission: u8, orbit: Option<u8>| {
        let mut s = s.clone();
        let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
        b.push(Command::BattleMission {
            star,
            against: them,
            mission,
        });
        if let Some(orbit) = orbit {
            b.push(Command::BattleTarget {
                star,
                against: them,
                orbit,
            });
        }
        let report = s.advance(&[b]);
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        let row = report.schedule.iter().find(|b| b.star == star).unwrap();
        let mine = row.side_of(me).unwrap();
        (row.targets[mine], row.came)
    };
    // No ship of theirs is left, so it is won there without a fight.
    for i in [0, n - 1] {
        let (target, came) = fought(ASSAULT, Some(orbits[i]));
        assert_eq!(target, Some(i));
        assert!(
            matches!(came, Came::Won(_, at) if at == i),
            "the battle is at the planet picked: {came:?}"
        );
    }
    // Nobody's planet, and another mission: as if none were picked.
    assert_eq!(
        fought(ASSAULT, Some(orbits[1])),
        fought(ASSAULT, None),
        "a planet that is not theirs"
    );
    assert_eq!(
        fought(BLOCKADE, Some(orbits[n - 1])),
        fought(BLOCKADE, None)
    );
}

#[test]
fn a_won_assault_leads_to_the_bombardment_phase() {
    use moo3_sim::bombardment::Act;
    use moo3_sim::reports::kind;
    let (s, me, star, orbit) = orbital_setup(0);
    let told = |r: &moo3_sim::TurnReport| {
        let mine = r.reports.iter().filter(|x| x.empire == me);
        mine.filter(|x| x.kind == kind::WE_BOMBARDED).count()
    };
    // Nothing said: the computer bombards once at full strength.
    let (_, r) = orbital_turn(&s, &[]);
    assert_eq!(r.attacks.len(), 1, "{:?}", r.battles);
    let a = &r.attacks[0];
    assert_eq!((a.by, a.star, a.orbit), (me, star, orbit));
    assert_eq!(a.steps.len(), 1);
    assert!(a.before.population > moo3_core::Fixed::ZERO && a.before.ships > 0);
    assert!(a.now().population < a.before.population, "{a:?}");
    assert_eq!(told(&r), 1);
    // In control: nothing until ordered, then at most four levels in all.
    let (_, r) = orbital_turn(&s, &[Act::Control]);
    let calm = r.attacks[0].clone();
    assert_eq!((calm.now(), calm.before), (a.before, a.before));
    assert_eq!(told(&r), 0);
    let acts = [
        Act::Control,
        Act::Bombard,
        Act::Unload,
        Act::Bombard,
        Act::Unload,
    ];
    let (_, r) = orbital_turn(&s, &acts);
    let steps = &r.attacks[0].steps;
    assert!(steps[1].after.population < a.before.population);
    assert!(steps[2].after.population < steps[1].after.population);
    assert_eq!(steps[4].after, steps[2].after);
    assert_eq!(told(&r), 1, "only the first is reported");
    // More orders leave what came before them as it was.
    let (_, one) = orbital_turn(&s, &acts[..2]);
    assert_eq!(one.attacks[0].steps[..], steps[..2]);
    // No planet destroyer: nothing.
    let (_, r) = orbital_turn(&s, &[Act::Control, Act::Destroy]);
    assert_eq!(r.attacks[0].now(), a.before);
    // CEDE ALL attacks a committed planet again (original bug).
    let (_, r) = orbital_turn(&s, &[Act::Auto, Act::Auto]);
    let steps = &r.attacks[0].steps;
    assert_eq!(steps[0].after, a.now());
    assert!(steps[1].after.population < steps[0].after.population);
}

/// A computer empire attacks from orbit only the planet it won by assault,
/// in the same phase (`0x4758f0`), and not where its ships merely stand.
#[test]
fn computer_winners_attack_the_planet_they_won() {
    let (mut s, me, star, orbit) = orbital_setup(0);
    s.empires[1].controller = moo3_sim::Controller::Ai;
    let far = moo3_core::Fixed::from_int(20_000);
    let gun = moo3_sim::combat::Weapon {
        max_accuracy: moo3_core::Fixed::ONE,
        accuracy_start: far,
        accuracy_end: far + far,
        near_damage: moo3_core::Fixed::from_int(10),
        far_damage: moo3_core::Fixed::from_int(10),
        damage_start: far,
        damage_end: far + far,
        damage_delta: None,
        shots: 1,
        fire_delay: moo3_core::Fixed::ONE,
        shield_penetration: moo3_core::Fixed::ONE,
        armor_piercing: moo3_core::Fixed::ONE,
        visual: 0,
    };
    // With armed ships it always goes for the planet in a holy war.
    for d in &mut s.empires[1].designs {
        d.combat.defenses.hull = moo3_core::Fixed::from_int(100);
        d.combat.mounts = vec![gun];
    }
    let foe = s.galaxy.systems[star.0 as usize]
        .iter()
        .flat_map(|y| &y.planets)
        .find(|p| p.orbit == orbit)
        .and_then(|p| p.owner)
        .unwrap();
    let rel = s.diplomacy.relation_mut(me, foe).unwrap();
    for side in &mut rel.sides {
        side.border_policy = moo3_sim::diplomacy::HOLY_WAR_FRONT;
    }
    let attacks = |s: &moo3_sim::GameState| {
        let mut s = s.clone();
        let found = moo3_sim::battle::find_battles(&s);
        let (battles, planned) = moo3_sim::battle::fight_scheduled_battles(&mut s, &found);
        assert!(planned.iter().all(|b| !b.person), "{planned:?}");
        moo3_sim::bombardment::phase(&mut s, &battles, &planned)
    };
    let won = attacks(&s);
    assert_eq!(won.len(), 1, "{won:?}");
    let a = &won[0];
    assert_eq!((a.by, a.star, a.orbit, a.person), (me, star, orbit, false));
    assert!(a.now().population < a.before.population, "{a:?}");
    // With a quiet front they only blockade it.
    let rel = s.diplomacy.relation_mut(me, foe).unwrap();
    for side in &mut rel.sides {
        side.border_policy = moo3_sim::diplomacy::QUIET_FRONT;
    }
    assert!(attacks(&s).is_empty());
    // And no attack is ordered with the turn.
    assert!(!moo3_sim::ai::orders(&s, me).iter().any(|c| matches!(
        c,
        moo3_sim::Command::Bombard { .. } | moo3_sim::Command::LandTroops { .. }
    )));
}

/// A planet won at a star where the winner had another battle called off, or
/// lost it, is not attacked from orbit (original bug 108, `0x475ec0`). QA met
/// it with a third empire's fleet in the system.
#[test]
fn a_third_empires_fleet_keeps_a_won_planet_from_attack() {
    use moo3_sim::battle_missions::Came;
    let (s, me, star, orbit) = orbital_setup(0);
    let mut fought = s.clone();
    let found = moo3_sim::battle::find_battles(&s);
    let (mut battles, mut planned) = moo3_sim::battle::fight_scheduled_battles(&mut fought, &found);
    let attacks = |battles: &[_], planned: &[_]| {
        moo3_sim::bombardment::phase(&mut fought.clone(), battles, planned).len()
    };
    // As when the player orders Assault Planet and wins.
    battles[0].winner = Some(me);
    battles[0].called_off = false;
    let won = battles[0].clone();
    assert_eq!((battles.len(), won.star), (1, star));
    let ours = won.side_of(me).unwrap();
    let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
    let at = system.planets.iter().position(|p| p.orbit == orbit);
    planned[0].missions[ours] = moo3_sim::battle_missions::ASSAULT;
    planned[0].came = Came::Fought(at);
    assert_eq!(attacks(&battles, &planned), 1);
    let third = moo3_core::EmpireId(9);
    let plan = planned[0].clone();
    let mut other = won.clone();
    other.empires[1 - ours] = third;
    other.winner = None;
    other.called_off = true;
    let mut off = plan.clone();
    off.empires[1 - ours] = third;
    off.sides[1 - ours] = vec![third];
    off.came = Came::CalledOff;
    battles.push(other);
    planned.push(off);
    assert_eq!(attacks(&battles, &planned), 0, "called off");
    // Lost instead: the same. Won: the planet is attacked.
    let last = battles.last_mut().unwrap();
    last.called_off = false;
    last.winner = Some(third);
    planned.last_mut().unwrap().came = Came::Fought(None);
    assert_eq!(attacks(&battles, &planned), 0, "lost");
    battles.last_mut().unwrap().winner = Some(me);
    assert_eq!(attacks(&battles, &planned), 1, "won");
}

/// [`orbital_among`] with troops for an empty garrison, and the fleet of a
/// third empire, a person's, in the system. It holds its position against the
/// winner, who does the same, so that battle is called off; against the planet's
/// owner it is on `mission`, or at peace with them for `None`. The winner is a
/// person or the computer. The orders are given, and no battle is fought yet.
fn beside_a_third(
    edition: moo3_sim::Edition,
    person: bool,
    mission: Option<u8>,
) -> (moo3_sim::GameState, [moo3_core::EmpireId; 3]) {
    use moo3_sim::battle_missions::{ASSAULT, HOLD};
    use moo3_sim::battle_orders::Chosen;
    use moo3_sim::diplomacy::{Stance, DEFENSIVE_FRONT, HOLY_WAR_FRONT};
    use moo3_sim::Controller;
    let (mut s, me, star, orbit) = orbital_among(3, 12);
    s.edition = edition;
    let (them, third) = (s.empires[2].id, s.empires[3].id);
    if !person {
        // With armed ships it goes for the planet in a holy war.
        s.empires[1].controller = Controller::Ai;
        let one = moo3_core::Fixed::ONE;
        let far = moo3_core::Fixed::from_int(20_000);
        let gun = moo3_sim::combat::Weapon {
            max_accuracy: one,
            accuracy_start: far,
            accuracy_end: far + far,
            near_damage: one,
            far_damage: one,
            damage_start: far,
            damage_end: far + far,
            damage_delta: None,
            shots: 1,
            fire_delay: one,
            shield_penetration: one,
            armor_piercing: one,
            visual: 0,
        };
        for d in &mut s.empires[1].designs {
            d.combat.defenses.hull = moo3_core::Fixed::from_int(100);
            d.combat.mounts = vec![gun];
        }
    }
    s.empires[3].controller = Controller::Human;
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let p = system.planets.iter_mut().find(|p| p.orbit == orbit);
    p.unwrap().troops.clear();
    // One ship of theirs in a task force like the winner's.
    let mut force = s.fleets.task_forces.iter();
    let mut force = force
        .find(|t| t.owner == me && t.star == star)
        .unwrap()
        .clone();
    let mut ship = s.fleets.ships.iter();
    let mut ship = ship
        .find(|x| x.task_force == Some(force.id))
        .unwrap()
        .clone();
    (force.owner, ship.owner) = (third, third);
    force.id = moo3_core::TaskForceId(s.fleets.task_forces.len() as u32);
    ship.id = moo3_core::ShipId(s.fleets.ships.len() as u32);
    ship.task_force = Some(force.id);
    force.troops.clear();
    force.rings = Default::default();
    force.rings.core.push(ship.id);
    s.fleets.ships.push(ship);
    s.fleets.task_forces.push(force);
    let first = s.diplomacy.relation(me, them).unwrap().clone();
    let met = [(me, them), (me, third), (them, third)];
    s.diplomacy.relations.retain(|r| !met.contains(&r.empires));
    for pair in met {
        let mut r = first.clone();
        let peace = pair == (them, third) && mission.is_none();
        (r.empires, r.stance) = (
            pair,
            if peace {
                Stance::EnforcedPeace
            } else {
                Stance::War
            },
        );
        for side in &mut r.sides {
            side.border_policy = match pair == (me, them) {
                true => HOLY_WAR_FRONT,
                false => DEFENSIVE_FRONT,
            };
        }
        s.diplomacy.relations.push(r);
    }
    s.diplomacy.relations.sort_by_key(|r| r.empires);
    let order = |by, against, mission| Chosen {
        by,
        star,
        against,
        mission,
    };
    let missions = &mut s.fleets.battle_orders.missions;
    if person {
        missions.extend([order(me, them, ASSAULT), order(me, third, HOLD)]);
    }
    missions.push(order(third, me, HOLD));
    missions.extend(mission.map(|m| order(third, them, m)));
    (s, [me, them, third])
}

/// The battles of [`beside_a_third`], and how they were set up: the winner's
/// for the planet, the winner's with the third empire, and the third's with the
/// planet's owner.
fn battles_of(
    s: &mut moo3_sim::GameState,
) -> (
    Vec<moo3_sim::battle::BattleRecord>,
    Vec<moo3_sim::battle_missions::Scheduled>,
) {
    let found = moo3_sim::battle::find_battles(s);
    let (mut battles, mut planned) = moo3_sim::battle::fight_scheduled_battles(s, &found);
    // The third empire's fleet is found before the planet.
    battles.swap(0, 1);
    planned.swap(0, 1);
    (battles, planned)
}

/// In version 1.3 a battle called off takes no planet from the one who won it
/// in another (bug 108); in the original's games it does.
#[test]
fn in_1_3_a_battle_called_off_bars_nobody_from_a_won_planet() {
    use moo3_sim::battle_missions::{Came, HOLD};
    use moo3_sim::Edition;
    for person in [true, false] {
        for (edition, attacks) in [(Edition::Original, 0), (Edition::V1_3, 1)] {
            let (mut s, [me, them, third]) = beside_a_third(edition, person, None);
            let (battles, planned) = battles_of(&mut s);
            let pairs: Vec<_> = battles.iter().map(|b| b.empires).collect();
            assert_eq!(pairs, [[me, them], [me, third]]);
            assert_eq!(battles[0].winner, Some(me));
            assert_eq!(planned[1].came, Came::CalledOff);
            assert_eq!(planned[1].missions, [HOLD, HOLD]);
            let out = moo3_sim::bombardment::phase(&mut s, &battles, &planned);
            assert_eq!(out.len(), attacks, "{edition:?}, a person: {person}");
            for a in out {
                assert_eq!((a.by, a.owner, a.person), (me, them, person));
                assert!(a.before.troops > 0 && a.before.landers > 0);
                assert_eq!(a.now().troops, 0, "landed");
            }
        }
    }
}

/// Whoever had a battle with the winner called off and blockades the system
/// keeps the transports away, but not the bombs, as long as it has ships there
/// (cthis, 2026-12-31).
#[test]
fn in_1_3_a_blockade_keeps_troops_from_landing() {
    use moo3_sim::battle_missions::{Came, ASSAULT, BLOCKADE, DEFEND, INTERCEPT};
    use moo3_sim::bombardment::Act;
    use moo3_sim::Edition;
    for person in [true, false] {
        let (mut s, [me, them, third]) = beside_a_third(Edition::V1_3, person, Some(BLOCKADE));
        let (battles, planned) = battles_of(&mut s);
        assert_eq!(battles[0].winner, Some(me));
        assert_eq!(planned[1].came, Came::CalledOff);
        assert_eq!(planned[2].missions, [BLOCKADE, DEFEND]);
        let phase = |s: &moo3_sim::GameState, planned: &[_], acts: &[Act]| {
            let mut s = s.clone();
            let (star, orbit) = (battles[0].star, planned_orbit(&s, them));
            let order = |&act| moo3_sim::bombardment::Ordered {
                by: me,
                star,
                orbit,
                act,
            };
            s.ground.attacks = acts.iter().map(order).collect();
            let out = moo3_sim::bombardment::phase(&mut s, &battles, planned);
            assert_eq!(out.len(), 1);
            (out[0].clone(), s)
        };
        // The computer's step: as with no troops aboard, once at full strength.
        let (a, after) = phase(&s, &planned, &[]);
        assert_eq!(a.before.landers, 0, "the page offers no landing");
        assert!(a.now().population < a.before.population, "{a:?}");
        assert!(a.before.troops > 0);
        assert_eq!(a.now().troops, a.before.troops, "all still aboard");
        let units = |s: &moo3_sim::GameState| -> usize {
            let aboard = s.fleets.task_forces.iter().flat_map(|t| &t.troops);
            aboard.map(|f| f.units.len()).sum()
        };
        assert_eq!(units(&after), units(&s));
        let mut none = s.clone();
        for t in &mut none.fleets.task_forces {
            t.troops.clear();
        }
        assert_eq!(
            phase(&none, &planned, &[]).0.now().population,
            a.now().population
        );
        // Nor by order.
        for act in [Act::Land, Act::LandAll] {
            let (a, _) = phase(&s, &planned, &[Act::Control, act]);
            assert_eq!(a.now(), a.before);
        }
        let (a, _) = phase(&s, &planned, &[Act::Control, Act::Bombard]);
        assert!(a.now().population < a.before.population);

        let lands =
            |s: &moo3_sim::GameState, planned: &[_]| phase(s, planned, &[]).0.now().troops == 0;
        assert!(!lands(&s, &planned));
        // Gone, or got away: no blockade is left.
        let mut gone = s.clone();
        for ship in gone.fleets.ships.iter_mut().filter(|x| x.owner == third) {
            ship.gone = true;
        }
        assert!(lands(&gone, &planned));
        let mut away = s.clone();
        for t in away
            .fleets
            .task_forces
            .iter_mut()
            .filter(|t| t.owner == third)
        {
            t.blocked = true;
        }
        assert!(lands(&away, &planned));
        // On any other mission it blocks nothing.
        for mission in [ASSAULT, INTERCEPT] {
            let mut other = planned.clone();
            other[2].missions[0] = mission;
            assert!(lands(&s, &other));
        }
        // An ally of the winner lets them by; a lesser treaty, or peace, does not.
        // None of these has a battle with the winner.
        use moo3_sim::diplomacy::{
            Message, Stance, DEFENSIVE_ALLIANCE, FULL_ALLIANCE, NON_AGGRESSION_PACT,
        };
        let apart = [planned[0].clone(), planned[2].clone()];
        for (kind, by) in [
            (Some(DEFENSIVE_ALLIANCE), true),
            (Some(FULL_ALLIANCE), true),
            (Some(NON_AGGRESSION_PACT), false),
            (None, false),
        ] {
            let mut s = s.clone();
            let r = s.diplomacy.relation_mut(me, third).unwrap();
            r.contact = 1;
            r.stance = match kind {
                Some(_) => Stance::Treaty,
                None => Stance::EnforcedPeace,
            };
            r.treaty = kind.map(|k| Message::new(k, me, third, 3, false));
            assert_eq!(lands(&s, &apart), by, "treaty {kind:?}");
            // In the original's games the blockade is not asked.
            s.edition = Edition::Original;
            let own = [battles[0].clone(), battles[2].clone()];
            let out = moo3_sim::bombardment::phase(&mut s, &own, &apart);
            assert_eq!(out[0].now().troops, 0, "landed");
        }
        // One the winner beat holds no blockade, whatever it has left there.
        let mut beaten = battles.clone();
        (beaten[1].winner, beaten[1].called_off) = (Some(me), false);
        let mut fought = planned.clone();
        fought[1].came = Came::Fought(None);
        for edition in [Edition::V1_3, Edition::Original] {
            let mut s = s.clone();
            s.edition = edition;
            let out = moo3_sim::bombardment::phase(&mut s, &beaten, &fought);
            assert_eq!(out[0].now().troops, 0, "landed");
        }
        // A blockade of the winner's own planet there counts as well.
        let mut ours = planned.clone();
        ours[1].missions = [DEFEND, BLOCKADE];
        ours[2].missions[0] = INTERCEPT;
        assert!(!lands(&s, &ours));
    }
}

/// The orbit of an empire's home planet.
fn planned_orbit(s: &moo3_sim::GameState, e: moo3_core::EmpireId) -> u8 {
    let home = s.empire(e).unwrap().home.unwrap();
    let system = s.galaxy.systems[home.0 as usize].as_ref().unwrap();
    let planet = system.planets.iter().find(|p| p.owner == Some(e));
    planet.unwrap().orbit
}

/// A battle fought and not won bars its side from a planet won in another in
/// 1.3 as before, from bombarding and from landing.
#[test]
fn in_1_3_a_battle_lost_or_drawn_still_costs_the_planet() {
    use moo3_sim::battle_missions::Came;
    let (mut s, [me, _, third]) = beside_a_third(moo3_sim::Edition::V1_3, true, None);
    let (battles, mut planned) = battles_of(&mut s);
    planned[1].came = Came::Fought(None);
    for (winner, attacks) in [(None, 0), (Some(third), 0), (Some(me), 1)] {
        let mut battles = battles.clone();
        (battles[1].winner, battles[1].called_off) = (winner, false);
        let out = moo3_sim::bombardment::phase(&mut s.clone(), &battles, &planned);
        assert_eq!(out.len(), attacks, "{winner:?}");
    }
}

/// The whole turn: troops kept aboard by a blockade fight no ground battle.
#[test]
fn in_1_3_a_blockaded_landing_leads_to_no_ground_battle() {
    use moo3_sim::battle_missions::BLOCKADE;
    use moo3_sim::Edition;
    let played = |edition, mission| {
        let (mut s, [me, _, _]) = beside_a_third(edition, true, mission);
        let r = s.advance(&[]);
        assert_eq!(r.battles[1].winner, Some(me));
        (r.attacks.len(), r.ground.len())
    };
    assert_eq!(played(Edition::V1_3, None), (1, 1));
    assert_eq!(played(Edition::V1_3, Some(BLOCKADE)), (1, 0));
    assert_eq!(played(Edition::Original, None), (0, 0));
    assert_eq!(played(Edition::Original, Some(BLOCKADE)), (0, 0));
    // A 1.3 game of a build before protocol 149 plays on as it was played.
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.called_off_counts_as_lost).unwrap();
    let (mut s, _) = beside_a_third(Edition::V1_3, true, None);
    let r = s.advance_by(&[], before);
    assert_eq!((r.attacks.len(), r.ground.len()), (0, 0));
}

#[test]
fn troops_land_in_the_bombardment_phase() {
    use moo3_sim::bombardment::Act;
    let (mut s, me, star, orbit) = orbital_setup(12);
    let planet = |s: &mut moo3_sim::GameState| {
        let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
        let at = system.planets.iter().position(|p| p.orbit == orbit);
        at.unwrap()
    };
    let at = planet(&mut s);
    // Held by nobody's troops, the computer lands them unasked.
    s.galaxy.systems[star.0 as usize].as_mut().unwrap().planets[at]
        .troops
        .clear();
    let (_, r) = orbital_turn(&s, &[]);
    assert!(r.attacks[0].before.troops > 0);
    assert_eq!(r.attacks[0].now().troops, 0, "landed");
    assert_eq!(r.ground.len(), 1);
    assert_eq!(r.ground[0].empires[0], me);
    // In control, none land until told.
    let (_, r) = orbital_turn(&s, &[Act::Control]);
    assert!(r.ground.is_empty());
    let (_, r) = orbital_turn(&s, &[Act::Control, Act::Land]);
    assert_eq!(r.attacks[0].now().troops, 0, "a quarter of one is one");
    assert_eq!(r.ground.len(), 1);
}

/// What a transport shot down in the space battle carried is lost only as the
/// turn ends (`0x49ba50`, from sector slot 70), so the landing still finds it
/// (original bug 186). ORBITAL ATTACK offers no landing then (`0x442050`).
#[test]
fn troops_of_a_transport_shot_down_can_still_land() {
    use moo3_core::Fixed;
    use moo3_sim::bombardment::Act;
    let (mut s, me, star, orbit) = orbital_setup(12);
    let them = s.empires[2].id;
    let far = Fixed::from_int(20_000);
    let gun = |damage| moo3_sim::combat::Weapon {
        max_accuracy: Fixed::ONE,
        accuracy_start: far,
        accuracy_end: far + far,
        near_damage: Fixed::from_int(damage),
        far_damage: Fixed::from_int(damage),
        damage_start: far,
        damage_end: far + far,
        damage_delta: None,
        shots: 1,
        fire_delay: Fixed::ONE,
        shield_penetration: Fixed::ONE,
        armor_piercing: Fixed::ONE,
        visual: 0,
    };
    let lost = s
        .fleets
        .task_forces
        .iter()
        .position(|t| t.owner == me && !t.troops.is_empty())
        .unwrap();
    // The warships cannot be hurt; the transports fall to one hit, and the
    // enemy's ships to many.
    let speed = Fixed::from_int(1500);
    for d in &mut s.empires[1].designs {
        d.combat.speed = speed;
        d.combat.defenses.hull = Fixed::from_int(1_000_000);
        d.combat.mounts = vec![gun(200)];
    }
    let rings = s.fleets.task_forces[lost].rings.clone();
    let aboard = rings
        .core
        .iter()
        .chain(&rings.escorts)
        .chain(&rings.pickets);
    let aboard: Vec<_> = aboard.copied().collect();
    let design = s.fleets.ships[aboard[0].0 as usize].design;
    let mut weak = s.empires[1].designs[usize::from(design)].clone();
    weak.combat.defenses.hull = Fixed::ONE;
    weak.combat.mounts.clear();
    let weak_at = s.empires[1].designs.len() as u16;
    s.empires[1].designs.push(weak);
    for ship in &aboard {
        s.fleets.ships[ship.0 as usize].design = weak_at;
    }
    for d in &mut s.empires[2].designs {
        d.combat.speed = speed;
        d.combat.defenses.hull = Fixed::from_int(60_000);
        d.combat.mounts = vec![gun(5); 40];
    }
    // Time enough to win.
    s.fleets.combat_timer = Some(60);
    // Three ships of theirs meet them.
    let mut guard = s.fleets.task_forces[lost].clone();
    guard.id = moo3_core::TaskForceId(s.fleets.task_forces.len() as u32);
    guard.owner = them;
    guard.troops.clear();
    guard.rings = Default::default();
    for _ in 0..3 {
        let mut ship = s.fleets.ships[aboard[0].0 as usize].clone();
        ship.id = moo3_core::ShipId(s.fleets.ships.len() as u32);
        ship.owner = them;
        ship.design = 0;
        ship.task_force = Some(guard.id);
        guard.rings.core.push(ship.id);
        s.fleets.ships.push(ship);
    }
    s.fleets.task_forces.push(guard);
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let p = system.planets.iter_mut().find(|p| p.orbit == orbit);
    p.unwrap().troops.clear();

    let (after, r) = orbital_turn(&s, &[Act::Control]);
    let a = &r.attacks[0];
    let gone = |x: &moo3_core::ShipId| after.fleets.ships[x.0 as usize].gone;
    assert!(aboard.iter().all(gone), "{:?}", r.battles);
    assert!(a.before.troops > 0, "{a:?}");
    assert_eq!((a.before.carriers, a.before.landers), (1, 0));
    assert!(r.ground.is_empty());
    assert!(!after.fleets.task_forces[lost].active());
    assert!(after.fleets.task_forces[lost].troops.is_empty());
    // An order to land that the screen does not offer lands nothing.
    let (_, r) = orbital_turn(&s, &[Act::Control, Act::LandAll]);
    assert!(r.ground.is_empty(), "{:?}", r.ground);
    // The computer's step does not ask who is left.
    let (_, r) = orbital_turn(&s, &[]);
    assert_eq!(r.ground.len(), 1);
    assert_eq!(r.ground[0].before[0].units, 12);

    // In version 1.3 the troops are lost with their ships: neither weighed nor
    // landed, by order or by the computer.
    s.edition = moo3_sim::Edition::V1_3;
    for acts in [&[][..], &[Act::Control, Act::LandAll]] {
        let (after, r) = orbital_turn(&s, acts);
        let a = &r.attacks[0];
        assert!(aboard.iter().all(|x| after.fleets.ships[x.0 as usize].gone));
        assert_eq!((a.before.troops, a.before.carriers), (0, 0));
        assert!(r.ground.is_empty(), "{:?}", r.ground);
        assert!(after.fleets.task_forces[lost].troops.is_empty());
    }
}

/// With all 32 slots used, a breakaway empire takes the lowest a dead
/// empire left (`0x4adbf0`), and nothing of the dead one is left but its
/// history. A person's slot, and one that still owns a planet, stay.
#[test]
fn a_breakaway_empire_takes_a_dead_ones_slot() {
    use moo3_core::{EmpireId, StarId};
    use moo3_sim::victory::{reason, Death};
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: moo3_sim::StartPreference::Inner,
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(6, &fleet_config(), &setups);
    s.advance_turn();
    let parent = s.empires[1].id;
    let owned = |s: &GameState, id: EmpireId| -> Vec<_> {
        let systems = s.galaxy.systems.iter().enumerate();
        systems
            .filter_map(|(i, sys)| Some((StarId(i as u32), sys.as_ref()?)))
            .flat_map(|(i, sys)| sys.planets.iter().map(move |p| (i, p)))
            .filter(|(_, p)| p.owner == Some(id))
            .map(|(i, p)| (i, p.orbit))
            .collect()
    };
    let (star, orbit) = owned(&s, parent)[0];
    let die = |s: &mut GameState, id: EmpireId| {
        s.empires[id.0 as usize].alive = false;
        s.victory.deaths.push(Death {
            empire: id,
            reason: reason::REVOLT,
            turn: s.turn,
        });
    };
    while s.empires.len() < 32 {
        let mut e = s.empires[2].clone();
        e.id = EmpireId(s.empires.len() as u32);
        e.name = format!("Dead {}", e.id.0);
        s.empires.push(e);
    }
    assert_eq!(s.found_empire(parent, star, orbit), None, "nobody is dead");
    for id in [2, 5, 7, 9] {
        die(&mut s, EmpireId(id));
    }
    // Empire 2 resigned and still owns its planets; 5 was a person's.
    assert!(!owned(&s, EmpireId(2)).is_empty());
    s.empires[5].controller = Controller::Human;
    let gone = EmpireId(7);
    let snapshots = s.events.history.len();
    s.antarans.claimed[1] = true;
    s.antarans.holders[1] = vec![EmpireId(3), gone];
    s.senate.seats[7] = moo3_sim::senate::seat::MEMBER;
    s.senate.president = Some(gone);
    s.fog.explored[0] |= 1 << 7;
    s.empires[3].fight = Some(gone);
    assert_eq!(s.found_empire(parent, star, orbit), Some(gone));
    let e = &s.empires[7];
    assert!(e.alive && e.id == gone && e.name != "Dead 7");
    assert_eq!((e.home, e.capital), (Some(star), Some(orbit)));
    let past = &s.events.fallen[0];
    assert_eq!((past.name.as_str(), past.empire), ("Dead 7", gone));
    assert_eq!((past.from, past.until), (0, snapshots));
    assert_eq!(past.death.unwrap().reason, reason::REVOLT);
    assert_eq!(s.events.since(gone), snapshots);
    assert!(s.victory.deaths.iter().all(|d| d.empire != gone));
    assert!(!s.antarans.holders[1].contains(&gone));
    assert!(!s.senate.sits(gone) && s.senate.president.is_none());
    assert_eq!(s.empires[3].fight, None);
    assert!(s
        .diplomacy
        .relations
        .iter()
        .all(|r| r.other(gone).is_none()));
    // It dies too, and the slot goes to a third.
    die(&mut s, gone);
    assert_eq!(s.found_empire(parent, star, orbit), Some(gone));
    assert_eq!(s.events.fallen.len(), 2);
    assert_eq!(s.found_empire(parent, star, orbit), Some(EmpireId(9)));
    assert_eq!(s.found_empire(parent, star, orbit), None);
    // The game goes on.
    s.advance_turn();
}

/// Whoever holds a region has explored its star, an outpost's too
/// (`0x6bcb82`), and is told; an outpost sees the task forces at its own
/// star and none further off (`0x6dc3d0`).
#[test]
fn an_outpost_explores_and_watches_its_star() {
    use moo3_core::{EmpireId, StarId};
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("O{i}"),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &fleet_config(), &setups);
    let me = EmpireId(1);
    let star = (0..s.galaxy.systems.len())
        .find(|&i| {
            let free = s.galaxy.systems[i]
                .as_ref()
                .is_some_and(|x| x.planets.first().is_some_and(|p| p.owner.is_none()));
            free && !s.fog.is_explored(me, StarId(i as u32))
        })
        .unwrap();
    let id = StarId(star as u32);
    let region = |s: &mut GameState, holder| {
        let system = s.galaxy.systems[star].as_mut().unwrap();
        let r = &mut system.planets[0].body.regions[0];
        r.holder = holder;
        r.population = moo3_core::Fixed::from_int(1);
    };
    let mut theirs = s.fleets.task_forces[0].clone();
    (theirs.owner, theirs.star, theirs.travel) = (EmpireId(2), id, None);
    let mut near = theirs.clone();
    near.star = s
        .galaxy
        .lanes
        .iter()
        .find_map(|l| match id {
            x if x == l.from => Some(l.to),
            x if x == l.to => Some(l.from),
            _ => None,
        })
        .unwrap();
    assert!(!moo3_sim::sight::of_empire(&s, me, false).sees(&theirs, false));
    region(&mut s, Some(me));
    let sight = moo3_sim::sight::of_empire(&s, me, false);
    assert!(sight.sees(&theirs, false) && sight.sees(&theirs, true));
    assert!(!sight.sees(&near, false));
    assert_eq!(s.fog.claim_owned(&mut s.galaxy), [(me, id)]);
    assert!(s.fog.is_explored(me, id));
    assert!(s.fog.claim_owned(&mut s.galaxy).is_empty(), "only once");
}

/// What an empire sees is worked out once, as the turn ends (`0x4a38f0`), and
/// along a lane only when both its ends are explored; the New Orions know
/// every lane (7.14, QA's turn 28 and 50).
#[test]
fn a_fleet_on_its_way_shows_once_the_lane_is_explored() {
    use moo3_core::{EmpireId, Fixed, StarId};
    use moo3_sim::sight::seen_by;
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let setups: Vec<_> = (0..3)
        .map(|i| EmpireSetup {
            name: format!("P{i}"),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &fleet_config(), &setups);
    s.advance(&[]);
    let (me, them) = (EmpireId(1), EmpireId(2));
    // A lane from one of its stars to one it has not explored.
    let own = |s: &GameState, who, star: StarId| {
        let system = s.galaxy.systems[star.0 as usize].as_ref();
        system.is_some_and(|x| x.planets.iter().any(|p| p.owner == Some(who)))
    };
    let way = |s: &GameState, who| {
        let lanes = s.galaxy.lanes.iter();
        let both = lanes.flat_map(|l| [(l.from, l.to), (l.to, l.from)]);
        let mut from_home = both.filter(|&(a, b)| own(s, who, a) && !s.fog.is_explored(who, b));
        from_home.next().expect("an unexplored neighbour")
    };
    let coming = |s: &mut GameState, (home, far): (StarId, StarId)| {
        let mut tf = s.fleets.task_forces[0].clone();
        tf.id = moo3_core::TaskForceId(s.fleets.task_forces.len() as u32);
        (tf.owner, tf.star, tf.rings) = (them, far, Default::default());
        tf.travel = Some(moo3_sim::travel::Leg {
            to: home,
            progress: Fixed::from_int(995),
            total: Fixed::from_int(1000),
        });
        s.fleets.task_forces.push(tf.clone());
        tf
    };
    let (home, far) = way(&s, me);
    let tf = coming(&mut s, (home, far));
    // Made since the last scan: only its owner sees it.
    assert!(!s.fleets.seen.is_empty(), "the turn has had its scan");
    assert!(!seen_by(&s, me)(&tf) && seen_by(&s, them)(&tf));
    // A scan now would not reach it along a lane it has seen one end of.
    let sees = |s: &GameState, who, old| moo3_sim::sight::of_empire(s, who, old).sees(&tf, false);
    assert!(!sees(&s, me, false));
    assert!(sees(&s, me, true), "as until network protocol 87");
    // With the other end explored it does, though the last scan stands.
    let mut galaxy = s.galaxy.clone();
    assert!(s.fog.explore(&mut galaxy, me, far));
    s.galaxy = galaxy;
    assert!(sees(&s, me, false) && !seen_by(&s, me)(&tf));
    // Bits of the scan are what counts.
    s.fleets.seen.resize(tf.id.0 as usize + 1, 0);
    s.fleets.seen[tf.id.0 as usize] = 1 << me.0;
    assert!(seen_by(&s, me)(&tf));

    // The New Orions need not have explored anything.
    let orions = moo3_sim::empire::NEW_ORIONS;
    let systems = s.galaxy.systems.iter_mut().flatten();
    for p in systems.flat_map(|x| &mut x.planets) {
        if p.owner == Some(them) {
            p.owner = Some(orions);
        }
    }
    let ends = way(&s, orions);
    let tf = coming(&mut s, ends);
    assert!(moo3_sim::sight::of_empire(&s, orions, false).sees(&tf, false));
}

/// The SHIP TASK FORCE screen's order makes the task force the player put
/// together; one that breaks a rule, names a ship that is not free or
/// forms where no planet gathers the fleets changes nothing (8.7).
#[test]
fn a_task_force_put_together_by_hand() {
    use moo3_core::{EmpireId, ShipId, StarId};
    use moo3_sim::command::Army;
    use moo3_sim::fleet::Rings;
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let setups: Vec<_> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("P{i}"),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &fleet_config(), &setups);
    let (me, them) = (s.empires[1].id, s.empires[2].id);
    let (home, their_home) = (s.empires[1].home.unwrap(), s.empires[2].home.unwrap());
    // Three scouts of mine and one of theirs wait in the reserve.
    let mut wait = |owner: EmpireId| {
        let mut ship = s.fleets.ships[0].clone();
        ship.id = ShipId(s.fleets.ships.len() as u32);
        (ship.owner, ship.design, ship.star) = (owner, 1, home);
        ship.task_force = None;
        s.fleets.ships.push(ship);
        ShipId(s.fleets.ships.len() as u32 - 1)
    };
    let [a, b, c] = [wait(me), wait(me), wait(me)];
    let foreign = wait(them);
    let form = |star: StarId, ship: ShipId, name: &str| Command::FormChosenTaskForce {
        star,
        mission: 1,
        size: 0,
        name: name.into(),
        rings: Rings {
            pickets: vec![ship],
            ..Default::default()
        },
        army: None,
    };
    let army = Command::FormChosenTaskForce {
        star: home,
        mission: 5,
        size: 0,
        name: String::new(),
        rings: Rings {
            core: vec![c],
            ..Default::default()
        },
        army: Some(Army {
            units: vec![9999],
            level: 0,
            name: String::new(),
        }),
    };
    let before = s.fleets.task_forces.len();
    let long = "x".repeat(200);
    let order = CommandBuffer {
        issuer: Issuer::Empire(me),
        turn: s.turn,
        commands: vec![
            form(home, b, "15  Recon Det"),
            // Taken by the order before it.
            form(home, b, "again"),
            form(home, foreign, "theirs"),
            form(their_home, c, "away"),
            form(StarId(60_000), c, "nowhere"),
            army,
            form(home, a, &long),
        ],
    };
    let r = s.advance(&[order]);
    assert_eq!(r.rejected.len(), 5, "{:?}", r.rejected);
    let made = &s.fleets.task_forces[before..];
    let made: Vec<_> = made.iter().filter(|t| t.owner == me).collect();
    assert_eq!(made.len(), 2);
    assert_eq!(made[0].name, "15  Recon Det");
    assert_eq!((made[0].mission, made[0].size), (1, 0));
    assert_eq!(made[0].rings.pickets, [b]);
    assert_eq!(made[1].rings.pickets, [a]);
    assert_eq!(made[1].name.len(), moo3_sim::ground::MAX_FORCE_NAME);
    assert!(s.fleets.ships[c.0 as usize].task_force.is_none());
    assert!(s.fleets.ships[foreign.0 as usize].task_force.is_none());
}

/// A player sends a task force the turn it is made, by the number it has on
/// their screen, whatever the turn's own number for it is: another player's
/// orders, played before theirs, form some too.
#[test]
fn a_new_task_force_goes_the_turn_it_is_made() {
    use moo3_core::{EmpireId, ShipId, StarId, TaskForceId};
    use moo3_sim::fleet::Rings;
    use moo3_sim::{Command, CommandBuffer, Controller, EmpireSetup, GameState, Issuer};
    let setups: Vec<EmpireSetup> = (0..2)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(5, &fleet_config(), &setups);
    let (them, me) = (s.empires[1].id, s.empires[2].id);
    let homes = [s.empires[1].home.unwrap(), s.empires[2].home.unwrap()];
    let mut wait = |owner: EmpireId, star: StarId| {
        let mut ship = s.fleets.ships[0].clone();
        ship.id = ShipId(s.fleets.ships.len() as u32);
        (ship.owner, ship.design, ship.star) = (owner, 1, star);
        (ship.task_force, ship.gone, ship.regroup) = (None, false, 0);
        s.fleets.ships.push(ship);
        ShipId(s.fleets.ships.len() as u32 - 1)
    };
    let theirs = [wait(them, homes[0]), wait(them, homes[0])];
    let mine = [wait(me, homes[1]), wait(me, homes[1])];
    let form = |star: StarId, ship: ShipId| Command::FormChosenTaskForce {
        star,
        mission: 1,
        size: 0,
        name: format!("Of {}", ship.0),
        rings: Rings {
            pickets: vec![ship],
            ..Default::default()
        },
        army: None,
    };
    let count = s.fleets.task_forces.len() as u32;
    let to = |star: StarId| {
        let next = |l: &&moo3_sim::lanes::Lane| l.from == star || l.to == star;
        let l = s.galaxy.lanes.iter().find(next).unwrap();
        if l.from == star {
            l.to
        } else {
            l.from
        }
    };
    let go = |n: u32, star: StarId| Command::AddWaypoint {
        task_force: TaskForceId(count + n),
        star: Some(star),
    };
    let away = [to(homes[0]), to(homes[1])];
    let their_orders = vec![
        form(homes[0], theirs[0]),
        form(homes[0], theirs[1]),
        go(1, away[0]),
    ];
    // My second is refused (its ship is taken) and keeps its number.
    let my_orders = vec![
        form(homes[1], mine[0]),
        form(homes[1], mine[0]),
        form(homes[1], mine[1]),
        go(2, away[1]),
        go(1, away[1]),
        go(9, away[1]),
    ];

    // What I see before the turn: mine, by those numbers; nothing else.
    let hash = s.state_hash();
    let seen = s.with_orders_shown(me, &my_orders);
    assert_eq!(s.state_hash(), hash);
    let new = &seen.fleets.task_forces[count as usize..];
    let shown: Vec<_> = new.iter().map(|t| (t.id.0 - count, t.active())).collect();
    assert_eq!(shown, [(0, true), (1, false), (2, true)]);
    assert_eq!(new[2].rings.pickets, [mine[1]]);
    assert_eq!(new[2].star, homes[1]);
    assert!(new[2].route.is_empty());

    let buffer = |id, commands| CommandBuffer {
        issuer: Issuer::Empire(id),
        turn: s.turn,
        commands,
    };
    let orders = [buffer(me, my_orders), buffer(them, their_orders)];
    let mut twin = s.clone();
    let r = s.advance(&orders);
    assert_eq!(r.rejected.len(), 3, "{:?}", r.rejected);
    assert!(r.rejected.iter().all(|r| r.issuer == Issuer::Empire(me)));
    let of = |ship: ShipId| {
        let id = s.fleets.ships[ship.0 as usize].task_force.unwrap();
        &s.fleets.task_forces[id.0 as usize]
    };
    let moved = |ship, home| of(ship).travel.is_some() || of(ship).star != home;
    assert!(moved(theirs[1], homes[0]) && !moved(theirs[0], homes[0]));
    assert!(moved(mine[1], homes[1]) && !moved(mine[0], homes[1]));
    // Not the number I knew it by.
    assert_ne!(of(mine[1]).id, TaskForceId(count + 2));

    // Every machine, whoever's orders came in first.
    let [a, b] = orders;
    assert_eq!(twin.advance(&[b, a]).hash, r.hash);
}

/// Taking back an order that formed a task force takes its orders too, and
/// the later ones' orders stay theirs.
#[test]
fn an_order_that_formed_a_task_force_is_taken_back() {
    use moo3_core::{ShipId, StarId, TaskForceId};
    use moo3_sim::Command;
    let form = |ship: u32| Command::FormColonyTaskForce {
        ship: ShipId(ship),
        star: None,
        target: None,
        route: Vec::new(),
    };
    let go = |n: u32| Command::AddWaypoint {
        task_force: TaskForceId(n),
        star: Some(StarId(1)),
    };
    let mut orders = vec![form(1), go(10), form(2), go(11), go(3), form(3), go(12)];
    Command::take_back(&mut orders, 2, 10);
    assert_eq!(orders, [form(1), go(10), go(3), form(3), go(11)]);
    Command::take_back(&mut orders, 1, 10);
    assert_eq!(orders, [form(1), go(3), form(3), go(11)]);
}

/// Two more tables as the running original has them in its memory (`0x6b8aa3`
/// and `0x95c36c`): how a region pulls on people who move there, with every
/// digit of a fraction, and the chance of a mobilization center, whose last
/// three figures it looks for in the wrong place. Earlier builds' turns are
/// played by the files' own figures, and today's again after them.
#[test]
fn real_tables_are_read_as_the_original_reads_them() {
    use moo3_core::Fixed;
    let Some(install) = moo3_data::Install::from_env() else {
        eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
        return;
    };
    let g = install.unwrap().rules().unwrap().game_rules().unwrap();
    let mut rules = moo3_sim::RaceRules::clone(&moo3_sim::RaceRules::new(&g, 1));
    let today = rules.clone();
    let pull = |r: &moo3_sim::RaceRules| r.migration.as_ref().unwrap().pull;
    let center = |r: &moo3_sim::RaceRules| {
        let d = r.military_build.deployment_center;
        (d.base, d.per_jump, d.border, d.cap)
    };
    let two = Fixed::from_int(2);
    let jobs = [1, 141, 173, 2, 224, 245, 265, 283, 3, 316, 332];
    let fertility = [1, 1, 117, 135, 155, 176, 2, 227, 259, 3, 1];
    assert_eq!(pull(&rules).map(|p| p[0]), jobs);
    assert_eq!(pull(&rules).map(|p| p[1]), fertility);
    assert_eq!(center(&rules), (-7, 10, two, 10));
    rules.read_tables(true);
    assert_eq!(pull(&rules)[..4], [[1, 1], [1, 1], [1, 1], [2, 1]]);
    assert_eq!(center(&rules), (-7, 5, two, 40));
    assert_eq!(rules.diplomacy.government[1][5..9], [0; 4]);
    rules.read_tables(true);
    assert_eq!(center(&rules), (-7, 5, two, 40));
    rules.read_tables(false);
    assert!(rules == today);
}

/// Whoever has explored a star has at least a surface scan of each planet
/// there, whatever happens in the game: so the screens of 1.3, which go by
/// the scan, show who holds every planet of a star explored.
#[test]
fn an_explored_star_has_no_planet_unscanned() {
    use moo3_core::StarId;
    use moo3_sim::{Controller, EmpireSetup, GameState};
    let setups: Vec<_> = (0..6)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Ai,
            start: Default::default(),
            race: i,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(11, &fleet_config(), &setups);
    for _ in 0..40 {
        s.advance(&[]);
        for (i, system) in s.galaxy.systems.iter().enumerate() {
            for p in system.iter().flat_map(|x| &x.planets) {
                for e in &s.empires {
                    if s.fog.is_explored(e.id, StarId(i as u32)) {
                        assert!(moo3_sim::fog::scan(p, e.id) >= moo3_sim::fog::Scan::Surface);
                    }
                }
            }
        }
    }
}

/// What only version 1.3 tells (plan row 10.34, original bugs 22 and 51): an
/// outpost landed, settlers the Guardian keeps out, planetary buildings
/// scrapped. The same turn of the original's game tells everything else, in
/// the same words' places, and comes out the same.
#[test]
fn only_a_newer_game_tells_of_outposts_the_guardian_and_scrapped_buildings() {
    use moo3_sim::reports::{kind, Report, Value};
    use moo3_sim::{Edition, GameState};
    let (mut s, me, home, orbit, tf) = settlers_at_home();
    s.empires[1].controller = moo3_sim::Controller::Human;
    let cap = s.empires[1].capital.unwrap();
    let pods = |s: &mut GameState, colony: bool| {
        for d in &mut s.empires[1].designs {
            if d.colony_pods > 0 || d.outpost_pods > 0 {
                (d.colony_pods, d.outpost_pods) = (i64::from(colony), i64::from(!colony));
            }
        }
        s.fleets.task_forces[tf.0 as usize].colonize = Some((home, orbit));
    };
    // The turn in both versions, and what `me` hears in 1.3 alone.
    let only_newer = |s: &GameState| -> Vec<Report> {
        let mut games = [s.clone(), s.clone()];
        games[1].edition = Edition::V1_3;
        let [old, new] = games.each_mut().map(|g| g.advance(&[]).reports);
        let is_new = |r: &Report| kind::NEWER.contains(&r.kind.as_str());
        assert!(!old.iter().any(is_new));
        let (more, same): (Vec<_>, Vec<_>) = new.into_iter().partition(is_new);
        assert_eq!(same, old);
        // All but the version itself, which the first part holds.
        let [a, b] = games.each_ref().map(|g| g.state_hash().parts);
        assert_eq!(a[1..], b[1..]);
        more.into_iter().filter(|r| r.empire == me).collect()
    };
    let here = Value::Planet { star: home, orbit };

    let mut outpost = s.clone();
    pods(&mut outpost, false);
    let told = [Report::new(me, kind::OUTPOST_SHIP_LANDED).value1(here.clone())];
    assert_eq!(only_newer(&outpost), told);

    // A colony ship's landing is told in both.
    let mut colony = s.clone();
    pods(&mut colony, true);
    assert_eq!(only_newer(&colony), []);

    for colony in [true, false] {
        let mut kept = s.clone();
        pods(&mut kept, colony);
        planet_at(&mut kept, home, orbit).owner = Some(moo3_sim::guardian::GUARDIAN);
        let told = [Report::new(me, kind::COLONY_FAILED_GUARDIAN).value1(here.clone())];
        assert_eq!(only_newer(&kept), told, "colony ship: {colony}");
    }

    // A planetary building its planet cannot pay for.
    let fleet = std::sync::Arc::make_mut(s.fleet_rules.as_mut().unwrap());
    fleet.maintenance = [moo3_core::Fixed::from_ratio(1, 100).unwrap(); 10];
    let races = std::sync::Arc::make_mut(s.races.as_mut().unwrap());
    let app = races.research.applications.first_mut().unwrap();
    app.class = "PlanPlan".into();
    app.cost = Some(moo3_core::Fixed::from_int(5000));
    let id = moo3_sim::modifiers::Tag::new(&app.id);
    planet_at(&mut s, home, cap).buildings = vec![id; 5];
    s.advance(&[]);
    planet_at(&mut s, home, cap).budget.balance = -1_000_000;
    let told = only_newer(&s);
    let place = Value::Planet {
        star: home,
        orbit: cap,
    };
    assert!(
        told.contains(&Report::new(me, kind::SOCIAL_MAINT_SCRAP).value1(place)),
        "{told:?}"
    );
}

/// The turn says how many starved where some did (plan row 10.34, original
/// bug 105), which a planet's own figures only count in its growth.
#[test]
fn the_turn_tells_how_many_starved() {
    use moo3_core::Fixed;
    let (mut s, _, home, orbit, _) = settlers_at_home();
    let p = planet_at(&mut s, home, orbit);
    let me = Some(moo3_core::EmpireId(1));
    p.body.regions[0].holder = me;
    p.body.regions[0].people = None;
    let fed = s.advance(&[]);
    assert_eq!(fed.starved, []);
    // Nobody owns it, so no economy of its own sets what it eats.
    let p = planet_at(&mut s, home, orbit);
    p.owner = None;
    let natives = moo3_sim::system::People {
        species: 1,
        race: 0,
    };
    p.body.regions[0].people = Some(natives);
    p.body.regions[0].population = Fixed::from_int(2);
    for (needed, short) in [
        (&mut p.economy.bio_food_needed, &mut p.economy.bio_shortage),
        (
            &mut p.economy.mineral_food_needed,
            &mut p.economy.mineral_shortage,
        ),
    ] {
        *needed = Fixed::from_int(10);
        *short = Fixed::from_int(-10);
    }
    let hungry = s.advance(&[]);
    let [(star, at, gone)] = hungry.starved[..] else {
        panic!("{:?}", hungry.starved);
    };
    assert_eq!((star, at), (home, orbit));
    let p = planet_at(&mut s, home, orbit);
    assert!(gone > Fixed::ZERO);
    assert_eq!(p.moves.growth, -gone);
}
