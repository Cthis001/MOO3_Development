//! Bombed, half-taken and orphaned planets come right again in a game of version
//! 1.3 and stay as they are in one of the original's (original bugs 167, 168,
//! 214, 219 and 231, plan row 10.31), on moo3-data's made-up rules. Each test
//! plays one start by both versions.

#![allow(clippy::unwrap_used)]

use moo3_core::{EmpireId, Fixed, StarId};
use moo3_data::rules::ground::{stat, GroundRow, GroundTable, PlanLimits};
use moo3_data::rules::{MigrationTables, RuleSet};
use moo3_sim::economy::AreaKind;
use moo3_sim::government::REVOLT;
use moo3_sim::ground::{place_force, GroundForce, Trooper};
use moo3_sim::modifiers::{Combine, Entry, Tag};
use moo3_sim::system::{OldClaim, Planet, StarSystem};
use moo3_sim::{Controller, Edition, EmpireSetup, GalaxyConfig, GameState, PastRules, RaceRules};
use std::sync::{Arc, OnceLock};

const ME: EmpireId = EmpireId(1);
const THEM: EmpireId = EmpireId(2);
const THIRD: EmpireId = EmpireId(3);

/// A building that adds to its region's infrastructure, and falls to any shot
/// that lands on it.
const WORKS: Tag = Tag::new("TstWorks");

fn config() -> &'static GalaxyConfig {
    static CONFIG: OnceLock<GalaxyConfig> = OnceLock::new();
    CONFIG.get_or_init(|| {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../moo3-data/tests/fixtures/spreadsheets");
        let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
        let mut races = RaceRules::new(&g, 2);
        let rules = Arc::make_mut(&mut races);
        // Nobody moves, unless a test says so.
        rules.migration = None;
        // Battles of a few rounds with plans that all do.
        rules.ground.plan_matrix = vec![[100; 23]; 23];
        rules.ground.plan_params = vec![[1; 14]; 46];
        rules.ground.plan_limits = vec![PlanLimits::default(); 46];
        let mut stats = [0.0; 18];
        for (s, v) in [
            (stat::ATTACKS, 2.0),
            (stat::ACCURACY, 60.0),
            (stat::ATTACK_STRENGTH, 50.0),
            (stat::HITS, 3.0),
            (stat::MORALE, 5.0),
            (stat::RALLY, 5.0),
            (stat::STRENGTH, 3.0),
        ] {
            stats[s] = v;
        }
        let grunt = GroundRow {
            name: "Grunt".into(),
            tag: String::new(),
            stats,
            special: String::new(),
        };
        rules.ground.tables = vec![GroundTable {
            name: "UnitTypes".into(),
            rows: vec![grunt; 11],
        }];
        let mut works = rules.research.applications[0].clone();
        works.id = "TstWorks".into();
        works.effects = Vec::new();
        let value = |(tag, op, n)| Entry {
            tag: Tag::new(tag),
            op,
            value: Fixed::from_int(n),
        };
        works.values = [
            ("CollatSz", Combine::Set, 100),
            ("CollatDs", Combine::Set, 100),
            ("Infrastr", Combine::Add, 1),
        ]
        .map(value)
        .into();
        rules.research.applications.push(works);
        let key = |id: &str| moo3_sim::research::map_key(id);
        rules.research.applications.sort_by_key(|a| key(&a.id));
        GalaxyConfig {
            star_count: 40,
            systems: Some(Arc::new(g.stars.clone())),
            races: Some(races),
            ..GalaxyConfig::default()
        }
    })
}

/// Three people's empires, with no ground battles but those a test wants.
fn start() -> GameState {
    static MADE: OnceLock<GameState> = OnceLock::new();
    let made = MADE.get_or_init(|| {
        let setups = [0, 1, 2].map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        });
        GameState::with_empires(5, config(), &setups)
    });
    made.clone()
}

/// The rules of the build before.
fn before() -> PastRules {
    let mut all = PastRules::ALL.into_iter();
    all.find(|p| p.planets_never_recover).unwrap()
}

/// Those with none of version 1.3's other rules either.
fn bare() -> PastRules {
    PastRules {
        laws_do_nothing: true,
        tribute_adds_up: true,
        called_off_counts_as_lost: true,
        ground_picks_do_nothing: true,
        expeditions_may_start_at_zero: true,
        breakaways_lack_effects: true,
        force_cuts_overshoot: true,
        full_areas_idle: true,
        trades_unweighed: true,
        spies_fall_short: true,
        planets_sold_cheaply: true,
        ..before()
    }
}

/// `turns` turns from `start` by the original's rules and by version 1.3's. A
/// game of 1.3 without its other rules is played as the original's by the build
/// before.
fn both(start: &GameState, turns: u32) -> [GameState; 2] {
    let play = |edition, past| {
        let mut s = start.clone();
        s.edition = edition;
        for _ in 0..turns {
            s.advance_by(&[], past);
        }
        s
    };
    let old = play(Edition::Original, PastRules::default());
    let mut earlier = play(Edition::V1_3, bare());
    earlier.edition = Edition::Original;
    let races = Arc::make_mut(earlier.races.as_mut().unwrap());
    races.specials_once = false;
    assert!(earlier == old, "1.3 of the build before is the original's");
    [old, play(Edition::V1_3, PastRules::default())]
}

fn system(s: &mut GameState, star: StarId) -> &mut StarSystem {
    s.galaxy.systems[star.0 as usize].as_mut().unwrap()
}

fn planet(s: &mut GameState, (star, orbit): (StarId, u8)) -> &mut Planet {
    let mut planets = system(s, star).planets.iter_mut();
    planets.find(|p| p.orbit == orbit).unwrap()
}

fn home(s: &GameState, of: EmpireId) -> (StarId, u8) {
    let e = s.empire(of).unwrap();
    (e.home.unwrap(), e.capital.unwrap())
}

/// A planet nobody owns with at least three regions, at the home of an empire
/// (who it is comes first) or at a star where nobody has anything.
fn free(s: &GameState, at_home: bool) -> (Option<EmpireId>, (StarId, u8)) {
    let systems = (0..).zip(&s.galaxy.systems);
    let mut all = systems.filter_map(|(i, x)| {
        let planets = &x.as_ref()?.planets;
        let owner = planets.iter().find_map(|p| p.owner);
        let players = owner.is_some_and(|o| [ME, THEM, THIRD].contains(&o));
        let fits = if at_home { players } else { owner.is_none() };
        let mut free = planets.iter().filter(|p| p.owner.is_none());
        let p = free.find(|p| p.body.regions.len() > 2)?;
        fits.then_some((owner, (StarId(i), p.orbit)))
    });
    all.next().unwrap()
}

/// Migrants go to targets, and every region with people sends some.
fn migration() -> MigrationTables {
    let f = |t: &str| Fixed::parse_decimal(t).unwrap();
    let mut planet_pull = [0; 12];
    planet_pull[8] = 500;
    MigrationTables {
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
        push: [0, 200, 0, 0, 0],
        planet_pull,
        region_pull: [-999, 0, -999, -999, -999, 0, 0, 100, 100, 0, 0, 0, 0],
    }
}

/// Bug 219: a planet bombed empty is calm five turns later, and migrants settle
/// it. In the original it stays bombed for good.
#[test]
fn migrants_come_back_to_a_bombed_planet() {
    let mut s = start();
    Arc::make_mut(s.races.as_mut().unwrap()).migration = Some(migration());
    let (owner, at) = free(&s, true);
    let owner = owner.unwrap();
    let p = planet(&mut s, at);
    p.standing.struck = 5;
    p.migration_targets = 1 << owner.0;
    for turns in 1..=8 {
        let [mut old, mut new] = both(&s, turns);
        let p = planet(&mut old, at);
        assert_eq!((p.standing.struck, p.owner), (5, None));
        let p = planet(&mut new, at);
        let left = 5u32.saturating_sub(turns);
        assert_eq!(u32::from(p.standing.struck), left);
        assert_eq!(p.owner, (left == 0).then_some(owner), "turn {turns}");
    }
}

/// `THEM` hold the first region of `ME`'s home and nobody lives in it.
fn half_taken() -> (GameState, (StarId, u8)) {
    let mut s = start();
    s.skip.ground_battles = true;
    let at = home(&s, ME);
    let first = &mut planet(&mut s, at).body.regions[0];
    (first.holder, first.unrest_state) = (Some(THEM), 5);
    first.population = Fixed::ZERO;
    (s, at)
}

/// Bug 214: a planet where nobody lives is lost, whoever holds its first region.
#[test]
fn a_half_taken_planet_with_nobody_left_is_lost() {
    let (mut s, at) = half_taken();
    for r in &mut planet(&mut s, at).body.regions {
        r.population = Fixed::ZERO;
    }
    let [mut old, mut new] = both(&s, 1);
    let p = planet(&mut old, at);
    assert_eq!((p.owner, p.body.regions[0].holder), (Some(ME), Some(THEM)));
    let p = planet(&mut new, at);
    assert_eq!(p.owner, None);
    // And no claim of anyone's is left.
    assert!(p.body.regions.iter().all(|r| r.holder.is_none()));
}

/// Bug 214: it breaks away when all who live there are in revolt.
#[test]
fn a_half_taken_planet_in_revolt_breaks_away() {
    let (mut s, at) = half_taken();
    for r in &mut planet(&mut s, at).body.regions[1..] {
        r.unrest_state = REVOLT;
    }
    let [mut old, mut new] = both(&s, 1);
    assert_eq!(planet(&mut old, at).owner, Some(ME));
    let p = planet(&mut new, at);
    assert!(p.owner.is_some_and(|o| o != ME), "{:?}", p.owner);
    // With the planet the new owner has the invader's region.
    assert!(p.body.regions.iter().all(|r| r.holder.is_none()));
}

/// And the empire it founds has the effects of what its people know (bug 130),
/// with the region the invader held and nothing of the invader's.
#[test]
fn what_a_half_taken_planet_founds_has_its_technologies() {
    let (mut s, at) = half_taken();
    for r in &mut planet(&mut s, at).body.regions[1..] {
        r.unrest_state = REVOLT;
    }
    let races = s.races.clone().unwrap();
    let apps = &races.research.applications;
    let lab = apps.iter().position(|a| !a.effects.is_empty()).unwrap();
    let mut rng = moo3_core::GameRng::stream(1, &[1]);
    let knows = s.empires.iter_mut().find(|e| e.id == ME).unwrap();
    moo3_sim::projects::know(&races.research, &mut knows.tech, lab, 0, &mut rng);
    let played = |past| {
        let mut s = s.clone();
        s.edition = Edition::V1_3;
        s.advance_by(&[], past);
        let owner = planet(&mut s, at).owner.unwrap();
        (owner, s.empire(owner).unwrap().tech.effects.0.clone())
    };
    assert_eq!(played(before()).0, ME, "it stayed");
    let (founded, effects) = played(PastRules::default());
    assert!(![ME, THEM, THIRD].contains(&founded));
    assert_eq!(effects, apps[lab].effects);
}

/// Bug 214: it stops being a migration target once it is full, and not before.
#[test]
fn a_full_half_taken_planet_is_no_target() {
    for (people, full) in [(40, true), (1, false)] {
        let (mut s, at) = half_taken();
        let p = planet(&mut s, at);
        p.migration_targets = 1 << ME.0;
        for r in &mut p.body.regions[1..] {
            r.population = Fixed::from_int(people);
        }
        let [mut old, mut new] = both(&s, 1);
        assert_eq!(planet(&mut old, at).migration_targets, 1 << ME.0);
        let left = planet(&mut new, at).migration_targets;
        assert_eq!(left == 0, full, "{people} a region");
    }
}

/// One whose every region an invader has is the invader's in both.
#[test]
fn a_planet_wholly_taken_is_its_conquerors() {
    let (mut s, at) = half_taken();
    for r in &mut planet(&mut s, at).body.regions {
        (r.holder, r.unrest_state) = (Some(THEM), 5);
    }
    for mut s in both(&s, 1) {
        assert_eq!(planet(&mut s, at).owner, Some(THEM));
    }
}

/// The infrastructure of each region of a planet.
fn infrastructure(s: &mut GameState, at: (StarId, u8)) -> Vec<Fixed> {
    let regions = planet(s, at).body.regions.iter();
    regions.map(|r| r.infrastructure).collect()
}

/// What stands on a planet: areas, seats and the building of each region.
fn standing(s: &mut GameState, at: (StarId, u8)) -> Vec<(bool, usize, usize)> {
    let regions = planet(s, at).body.regions.iter();
    let of = |r: &moo3_sim::system::Region| {
        let governs = r.areas.0[0] == Some(AreaKind::Government);
        (governs, r.area_buildings[0].len(), r.buildings.len())
    };
    regions.map(of).collect()
}

/// `ME`'s home with a government area and a building in its first region, and
/// nothing else, and a start without them.
fn built() -> ([GameState; 2], (StarId, u8)) {
    let mut s = start();
    let at = home(&s, ME);
    let p = planet(&mut s, at);
    p.buildings.clear();
    for r in &mut p.body.regions {
        r.areas.0 = [None; 3];
        r.area_buildings = Default::default();
        r.buildings.clear();
    }
    let bare = s.clone();
    let r = &mut planet(&mut s, at).body.regions[0];
    r.areas.0[0] = Some(AreaKind::Government);
    r.buildings = vec![WORKS];
    ([s, bare], at)
}

/// Two forces on a planet, `ME`'s and `THEM`'s.
fn fight(s: &mut GameState, at: (StarId, u8)) {
    for (empire, n) in [(ME, 40), (THEM, 40)] {
        let force = GroundForce {
            empire,
            units: vec![Trooper::default(); n],
            breaking: false,
            kind: 0,
            formed: None,
            fought: false,
            name: String::new(),
        };
        let star = at.0;
        let mut ground = std::mem::take(&mut s.ground);
        place_force(planet(s, at), star, force, &mut ground);
        s.ground = ground;
    }
}

/// Bug 231: an area and a building that fall in a turn's battles give nothing in
/// that turn any more. In the original they do once more.
#[test]
fn what_falls_in_a_battle_stops_counting_at_once() {
    let ([mut s, mut bare], at) = built();
    for s in [&mut s, &mut bare] {
        fight(s, at);
    }
    let (mut areas, mut works) = (0, 0);
    for seed in 0..60 {
        (s.seed, bare.seed) = (seed, seed);
        let [mut old, mut new] = both(&s, 1);
        let stands = standing(&mut new, at);
        assert_eq!(standing(&mut old, at), stands, "the dice are the same");
        let (area, _, building) = stands[0];
        let held = [&mut old, &mut new].map(|s| infrastructure(s, at));
        let none = infrastructure(&mut both(&bare, 1)[1], at);
        if !area && building == 0 {
            areas += 1;
            assert_eq!(held[1], none, "seed {seed}");
            assert!(held[0].iter().zip(&none).all(|(a, b)| a > b), "{held:?}");
        } else if building == 0 {
            works += 1;
            assert!(held[0][0] > held[1][0], "{held:?}");
            assert_eq!(held[0][1..], held[1][1..]);
        } else {
            assert_eq!(held[0], held[1], "nothing fell");
        }
    }
    assert!(areas > 0 && works > 0, "{areas} {works}");
}

/// The value a turn leaves, which the turn rules go by, has nothing for a fully
/// built area (bug 233) that fell in that turn's battle.
#[test]
fn a_full_area_that_fell_is_worth_nothing() {
    use moo3_sim::planet_buildings::Place;
    use moo3_sim::planet_value::planet_value;
    let (mut s, at) = (start(), home(&start(), ME));
    let races = Arc::make_mut(s.races.as_mut().unwrap());
    let apps = &mut races.research.applications;
    apps.iter_mut().for_each(|a| a.building.place = None);
    let works = apps.iter().position(|a| a.id == "TstWorks").unwrap();
    let cost = Fixed::from_int(40);
    apps[works].building.place = Some(Place::Area(AreaKind::Research));
    apps[works].cost = Some(cost);
    apps[works].values.push(Entry {
        tag: Tag::new("Cost"),
        op: Combine::Set,
        value: cost,
    });
    let knows = s.empires.iter_mut().find(|e| e.id == ME).unwrap();
    knows.tech.apps.resize(works + 1, Default::default());
    knows.tech.apps[works].project = Some(moo3_sim::projects::Project {
        state: moo3_sim::projects::state::COMPLETE,
        ..Default::default()
    });
    for r in &mut planet(&mut s, at).body.regions {
        r.areas.0[..2].fill(Some(AreaKind::Research));
        r.area_buildings[..2].fill(vec![WORKS]);
    }
    s.edition = Edition::V1_3;
    fight(&mut s, at);
    let all = 2 * planet(&mut s, at).body.regions.len() as u32;
    let points = |s: &mut GameState| {
        let p = planet(s, at).clone();
        planet_value(s, at.0 .0 as usize, &p).areas
    };
    assert_eq!(points(&mut s), all);
    let mut fell = 0;
    for seed in 0..20 {
        s.seed = seed;
        let mut left = [false, true].map(|full_areas_idle| {
            let mut s = s.clone();
            let past = PastRules {
                full_areas_idle,
                ..Default::default()
            };
            s.advance_by(&[], past);
            s
        });
        let worth = left.each_mut().map(|s| planet(s, at).standing.worth);
        let stands = points(&mut left[0]);
        assert_eq!(worth[0].unwrap(), worth[1].unwrap() + stands);
        fell += u32::from(stands < all);
    }
    assert!(fell > 0);
}

/// Bug 231: the seat of government a spy mission destroys is gone at once. In the
/// original it governs for the rest of the turn.
#[test]
fn a_seat_that_spies_destroy_stops_counting_at_once() {
    use moo3_data::rules::spies::MissionRow;
    use moo3_sim::planet_buildings::IMPERIAL_SEAT;
    let ([mut s, _], at) = built();
    let races = Arc::make_mut(s.races.as_mut().unwrap());
    races.spies.missions = vec![MissionRow {
        class: "EvBldDes".into(),
        turns: 1,
        modifiers: AreaKind::Government.code().to_string(),
        ..Default::default()
    }];
    let apps = &mut races.research.applications;
    let works = apps.iter_mut().find(|a| a.id == "TstWorks");
    works.unwrap().id = IMPERIAL_SEAT.to_string();
    let key = |id: &str| moo3_sim::research::map_key(id);
    apps.sort_by_key(|a| key(&a.id));
    let r = &mut planet(&mut s, at).body.regions[0];
    r.buildings.clear();
    r.area_buildings[0] = vec![IMPERIAL_SEAT];
    s.spies.lasting.push(Some(moo3_sim::spies::Lasting {
        turns: 1,
        row: 0,
        owner: THEM,
        target: ME,
        dagger: 1,
    }));
    let [mut old, mut new] = both(&s, 1);
    for s in [&mut old, &mut new] {
        assert_eq!(standing(s, at)[0].1, 0, "it is destroyed");
    }
    assert!(planet(&mut new, at).ruins.is_empty());
    let held = [&mut old, &mut new].map(|s| infrastructure(s, at)[0]);
    assert!(
        held[0] > held[1],
        "{held:?} {:?}",
        planet(&mut old, at).ruins
    );
}

/// Bug 231: what a revolt pulls down at a turn's end is gone in the next.
#[test]
fn what_a_revolt_pulls_down_is_gone_the_next_turn() {
    let ([mut s, _], at) = built();
    for r in &mut planet(&mut s, at).body.regions[..1] {
        r.unrest_state = REVOLT;
    }
    let mut fell = 0;
    for seed in 0..40 {
        s.seed = seed;
        let [mut old, mut new] = both(&s, 1);
        assert_eq!(standing(&mut old, at), standing(&mut new, at));
        if standing(&mut new, at)[0].2 > 0 {
            continue;
        }
        fell += 1;
        assert!(!planet(&mut old, at).ruins.is_empty());
        assert!(planet(&mut new, at).ruins.is_empty());
        let [mut old, mut new] = both(&s, 2);
        let held = [&mut old, &mut new].map(|s| infrastructure(s, at)[0]);
        assert!(held[0] > held[1], "{held:?}");
    }
    assert!(fell > 0);
}

/// Bug 168: a dead empire holds nothing on anybody's planet or on a free one,
/// with its troops there or without.
#[test]
fn a_dead_empire_holds_no_region() {
    let mut s = start();
    s.skip.ground_battles = true;
    let (theirs, loose) = (home(&s, ME), free(&s, false).1);
    for p in s
        .galaxy
        .systems
        .iter_mut()
        .flatten()
        .flat_map(|x| &mut x.planets)
    {
        if p.owner == Some(THEM) {
            p.owner = None;
            p.body.regions.iter_mut().for_each(|r| r.holder = None);
        }
    }
    let half = Fixed::from_ratio(1, 2).unwrap();
    for at in [theirs, loose] {
        let r = &mut planet(&mut s, at).body.regions[1];
        (r.holder, r.population, r.unrest_state) = (Some(THEM), half, 5);
    }
    let [mut old, mut new] = both(&s, 1);
    for s in [&old, &new] {
        assert!(s.victory.deaths.iter().any(|d| d.empire == THEM));
    }
    for at in [theirs, loose] {
        let holder = |s: &mut GameState| planet(s, at).body.regions[1].holder;
        assert_eq!((holder(&mut old), holder(&mut new)), (Some(THEM), None));
    }
    let r = &planet(&mut new, theirs).body.regions[1];
    assert_eq!(r.unrest_state, 2, "as where its troops stood");
    // So the star is open again to who was at peace with all others there.
    let open = |s: &GameState| goes_through(s, THIRD, loose.0);
    assert_eq!([open(&old), open(&new)], [false, true]);
}

/// Whether `who`'s task forces go through `star`, which lies on the shorter of
/// two ways between two others.
fn goes_through(s: &GameState, who: EmpireId, star: StarId) -> bool {
    let mut s = s.clone();
    let empty = |i: &u32| {
        let system = s.galaxy.systems[*i as usize].as_ref();
        let mut planets = system.iter().flat_map(|x| &x.planets);
        *i != star.0
            && planets.all(|p| {
                let mut regions = p.body.regions.iter();
                p.owner.is_none() && regions.all(|r| r.holder.is_none())
            })
    };
    let stars: Vec<StarId> = (0..s.galaxy.stars.len() as u32)
        .filter(empty)
        .map(StarId)
        .collect();
    let lane = |from, to| moo3_sim::lanes::Lane {
        from,
        to,
        ..s.galaxy.lanes[0]
    };
    let far = |a: StarId, b: StarId| moo3_sim::travel::distance(&s.galaxy, a, b).unwrap();
    // The star is well nearer to both than the other way round is.
    let (a, b, round) = stars
        .iter()
        .flat_map(|&a| stars.iter().map(move |&b| (a, b)))
        .flat_map(|(a, b)| stars.iter().map(move |&c| (a, b, c)))
        .find(|&(a, b, c)| {
            a < b && c != a && c != b && far(a, star) + far(star, b) < far(a, c) + far(c, b)
        })
        .unwrap();
    s.galaxy.lanes = vec![lane(a, star), lane(star, b), lane(a, round), lane(round, b)];
    s.galaxy.wormholes.clear();
    for at in [a, b, round, star] {
        s.fog.explore(&mut s.galaxy, who, at);
    }
    let way = moo3_sim::travel::path(&s, who, a, b);
    assert!(way == [star, b] || way == [round, b], "{way:?}");
    way[0] == star
}

/// Bug 167: who is settled over has nothing at the star any more.
#[test]
fn an_empire_settled_over_may_not_pass() {
    let mut s = start();
    let at = free(&s, false).1;
    for (i, r) in planet(&mut s, at).body.regions.iter_mut().enumerate() {
        r.holder = Some(if i == 0 { THEM } else { ME });
        r.population = Fixed::ONE;
    }
    assert!(goes_through(&s, THEM, at.0), "it has people there");
    let [mut old, mut new] = both(&s, 1);
    for s in [&mut old, &mut new] {
        assert_eq!(planet(s, at).owner, Some(ME));
    }
    let claim = OldClaim {
        empire: THEM,
        orbit: at.1,
        region: 0,
    };
    assert_eq!(system(&mut old, at.0).old_claims, [claim]);
    assert!(system(&mut new, at.0).old_claims.is_empty());
    // They have no treaty.
    let open = |who| [&old, &new].map(|s| goes_through(s, who, at.0));
    assert_eq!(open(THEM), [true, false]);
    assert_eq!(open(ME), [true; 2]);
    assert_eq!(open(THIRD), [false; 2]);
}

/// A game of 1.3 begun on the build before sheds what it has of these on its
/// next turn, and one of the original's keeps it.
#[test]
fn a_game_of_the_build_before_sheds_its_old_claims() {
    let mut s = start();
    let at = home(&s, ME);
    system(&mut s, at.0).old_claims = vec![OldClaim {
        empire: THEM,
        orbit: at.1,
        region: 0,
    }];
    let [mut old, mut new] = both(&s, 1);
    assert_eq!(system(&mut old, at.0).old_claims.len(), 1);
    assert!(system(&mut new, at.0).old_claims.is_empty());
}
