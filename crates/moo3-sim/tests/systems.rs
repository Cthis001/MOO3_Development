//! Star-system generation on the synthetic star sheet in moo3-data's test
//! fixtures (made-up numbers, not the game's).

#![allow(clippy::unwrap_used)]

use moo3_core::{stable_hash, Fixed, GameRng};
use moo3_data::RuleSet;
use moo3_sim::{StarMass, StarSystem};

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
        assert_eq!(b.regions[0].population, 4);
        assert_eq!(p.moons.len(), 1);
        if i == 0 {
            sys.place_homeworld(&sheet(), p);
        }
    }
    let hw = sys.planets.iter().find(|p| p.orbit == 3).unwrap();
    assert!(hw.year > Fixed::ZERO && hw.body.regions[0].population == 4);
    assert!(sys.planets.windows(2).all(|w| w[0].orbit < w[1].orbit));
}

#[test]
fn golden_systems() {
    let h = stable_hash(&generate(42, 100, StarMass::LowerBound)[..]);
    assert_eq!(h, GOLDEN, "generation changed: {h:#x}");
}

const GOLDEN: u64 = 0x096d_ccd6_a4c8_e393;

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
