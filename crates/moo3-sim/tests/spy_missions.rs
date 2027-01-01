//! Every spy mission has its effect, and scandals, refunds and the spies' dice
//! go by the original's tables, in a game of version 1.3 and not in one of the
//! original's (plan rows 10.12 and 10.28), on moo3-data's made-up rules with
//! each mission's entries.

#![allow(clippy::unwrap_used)]

use moo3_core::{EmpireId, Fixed, ShipId, StarId};
use moo3_data::rules::spies::{row, DieRow, MissionRow, SpyRules, ROWS, SKILLS};
use moo3_data::rules::RuleSet;
use moo3_sim::economy::AreaKind;
use moo3_sim::fleet::{Design, HullKind, Ship};
use moo3_sim::modifiers::{Entry, Tag};
use moo3_sim::reports::kind;
use moo3_sim::senate::seat;
use moo3_sim::spies::{status, Lasting, Spy};
use moo3_sim::system::Planet;
use moo3_sim::{
    Command, CommandBuffer, Controller, Edition, EmpireSetup, FleetRules, GalaxyConfig, GameState,
    Issuer, PastRules, RaceRules,
};
use std::sync::Arc;

/// The spies' owner, their target, and a third empire.
const ME: EmpireId = EmpireId(1);
const TARGET: EmpireId = EmpireId(2);
const THIRD: EmpireId = EmpireId(3);

/// The missions whose modifiers the original drops, as its sheet has them: the
/// class, how many turns and what they change.
const MISSIONS: [(&str, &str, u8, &str); 4] = [
    ("ProductionSabotage", "EvPltMod", 3, "ManufEff *= .95"),
    ("CivilTrade", "EvEmpMod", 1, "SPortEff *= .92"),
    ("CitizenFear", "EvEmpMod", 1, "MdUnrest+=5"),
    ("RepairFacilities", "EvEmpMod", 3, "BoxDelay += (1:2)"),
];
const SABOTAGE: usize = 0;
const TRADE: usize = 1;
const FEAR: usize = 2;
const REPAIR: usize = 3;
/// Then the three that count ships and troops, each 3 times up to the dagger.
const DELAY_SHIPS: usize = 4;
const DELAY_TROOPS: usize = 5;

fn spy_rules() -> SpyRules {
    let mission = |&(id, class, turns, modifiers): &(&str, &str, u8, &str)| MissionRow {
        id: id.into(),
        target: format!("{id}T"),
        class: class.into(),
        turns,
        modifiers: modifiers.into(),
        ..MissionRow::default()
    };
    let mut missions: Vec<MissionRow> = MISSIONS.iter().map(mission).collect();
    for (id, class) in [
        ("TrainingDepots", "EvShRDly"),
        ("SupportDisrupted", "EvGrRDly"),
    ] {
        missions.push(MissionRow {
            dagger: 2,
            ..mission(&(id, class, 1, "3"))
        });
    }
    let mut r = SpyRules {
        time: 4,
        cost: 100,
        max_training: 4,
        loyalty: 90,
        reserve_per_oppression: 5,
        saving_die: 100,
        names: 3,
        activity: [Fixed::ONE; 4],
        skill_balls: [1; SKILLS],
        dice: vec![
            DieRow {
                size: 10,
                outcomes: vec![999],
            };
            ROWS
        ],
        missions,
        ..SpyRules::default()
    };
    // Every mission comes off, and its scandal is a Big one.
    let always = |outcome: usize| {
        let mut o = vec![-1000; outcome];
        o.push(1000);
        o
    };
    r.dice[row::MISSION].outcomes = always(6);
    r.dice[row::SCANDAL].outcomes = always(0);
    // The secret police see nothing.
    r.dice[row::SECRET_POLICE].outcomes = always(9);
    r.scandals.cover_up[4] = Fixed::ONE;
    r.scandals.die = 1;
    let max = [0, 0, 0, 999, 999];
    for (f, max) in r.scandals.fallout.iter_mut().zip(max) {
        (f.max, f.unrest_die, f.unrest_mod) = (max, 1, 5);
    }
    let d = &mut r.scandals.diplomatic[3];
    (d.casus_belli_die, d.casus_belli_dice) = (1, 30);
    (d.relation_die, d.relation_dice, d.core) = (1, 12, -5);
    r
}

fn game(edition: Edition) -> GameState {
    with_rules(edition, spy_rules())
}

/// Three people's empires that have met, a turn in.
fn with_rules(edition: Edition, spies: SpyRules) -> GameState {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moo3-data/tests/fixtures/spreadsheets");
    let g = RuleSet::from_dir(&dir).unwrap().game_rules().unwrap();
    let mut races = RaceRules::new(&g, 2);
    let r = Arc::make_mut(&mut races);
    r.spies = spies;
    // Factories that turn minerals into goods.
    r.dea.factory_conversion = [[Fixed::ONE; 2]; 7];
    let mut fleet = FleetRules::new(&g, &Default::default());
    for row in &mut fleet.start {
        row.design = Some(Design {
            data: None,
            name: "Scout".into(),
            kind: HullKind::Star,
            mission: 1,
            warp_speed: Fixed::from_int(40),
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: Fixed::ZERO,
            cost: Fixed::from_int(50),
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        });
    }
    let config = GalaxyConfig {
        edition,
        star_count: 40,
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(races),
        fleet: Some(Arc::new(fleet)),
        ..GalaxyConfig::default()
    };
    let setups: Vec<_> = (0..3)
        .map(|i| EmpireSetup {
            name: format!("E{i}"),
            controller: Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        })
        .collect();
    let mut s = GameState::with_empires(7, &config, &setups);
    // Members of the Senate have met.
    s.senate.seats = [seat::OUT; 32];
    s.senate.seats[0] = seat::ORION;
    s.senate.seats[1..=3].fill(seat::MEMBER);
    s.senate.next_law = 1000;
    s.senate.term = 1000;
    s.advance(&[]);
    for e in &mut s.empires {
        e.treasury = 10_000;
    }
    s
}

/// Mission `row` strikes the target at each of the next `turns` turns.
fn strikes(s: &mut GameState, row: usize, turns: i64) {
    s.spies.lasting.push(Some(Lasting {
        turns,
        row,
        owner: ME,
        target: TARGET,
        dagger: 4,
    }));
}

/// The rules of the build before this one.
fn before() -> PastRules {
    let mut all = PastRules::ALL.into_iter();
    all.find(|p| p.spies_fall_short).unwrap()
}

/// Plays a turn without orders; its reports are then the state's.
fn step(s: &mut GameState, past: PastRules) {
    s.reports.clear();
    let report = s.advance_by(&[], past);
    assert!(report.rejected.is_empty());
    s.reports = report.reports;
}

/// The game with `row` at work for a turn and without it, both a turn later. The
/// target has a mine, and a factory in each other region.
fn both(edition: Edition, row: usize) -> [GameState; 2] {
    let mut without = game(edition);
    let all = without.galaxy.systems.iter_mut().flatten();
    let all = all.flat_map(|s| &mut s.planets);
    for p in all.filter(|p| p.owner == Some(TARGET)) {
        for r in &mut p.body.regions {
            r.areas.0[0] = Some(AreaKind::Industry);
        }
        p.body.regions[0].areas.0[0] = Some(AreaKind::Mine);
    }
    let mut with = without.clone();
    strikes(&mut with, row, 1);
    [with, without].map(|mut s| {
        step(&mut s, PastRules::default());
        s
    })
}

fn planets(s: &GameState, of: EmpireId) -> Vec<&Planet> {
    let all = s.galaxy.systems.iter().flatten().flat_map(|s| &s.planets);
    all.filter(|p| p.owner == Some(of)).collect()
}

fn told(s: &GameState, kind: &str) -> Vec<EmpireId> {
    let of = s.reports.iter().filter(|r| r.kind == kind);
    of.map(|r| r.empire).collect()
}

fn effects<'a>(s: &'a GameState, of: EmpireId, tag: &str) -> Vec<&'a Entry> {
    let all = &s.empire(of).unwrap().event_effects;
    all.iter().filter(|m| m.tag == Tag::new(tag)).collect()
}

/// A mission against a whole empire is on its list when the economy reads it, for
/// that turn only, and on nobody else's.
#[test]
fn a_mission_reaches_the_empires_list_in_1_3_only() {
    for (row, tag) in [
        (TRADE, "SPortEff"),
        (FEAR, "MdUnrest"),
        (REPAIR, "BoxDelay"),
    ] {
        let [mut with, without] = both(Edition::V1_3, row);
        assert_eq!(told(&with, &format!("{}T", MISSIONS[row].0)), [TARGET]);
        assert_eq!(effects(&with, TARGET, tag).len(), 1, "{tag}");
        assert!(effects(&without, TARGET, tag).is_empty());
        assert!(effects(&with, ME, tag).is_empty());
        step(&mut with, PastRules::default());
        assert!(effects(&with, TARGET, tag).is_empty(), "over");
        let [with, _] = both(Edition::Original, row);
        assert_eq!(told(&with, &format!("{}T", MISSIONS[row].0)), [TARGET]);
        assert!(effects(&with, TARGET, tag).is_empty());
    }
}

/// The people of the target are as much more restless as the mission says.
#[test]
fn citizens_fear() {
    let unrest = |s: &GameState| {
        let all = planets(s, TARGET);
        let regions = all.iter().flat_map(|p| &p.body.regions);
        regions.map(|r| r.unrest.raw()).sum::<i64>()
    };
    let [with, without] = both(Edition::V1_3, FEAR);
    assert!(unrest(&with) > unrest(&without));
    let [with, without] = both(Edition::Original, FEAR);
    assert_eq!(unrest(&with), unrest(&without));
}

/// A planet of the target works 5% worse for each of the three turns.
#[test]
fn production_is_sabotaged_for_three_turns() {
    let mut s = game(Edition::V1_3);
    strikes(&mut s, SABOTAGE, 3);
    let struck = |s: &GameState| {
        let all = planets(s, TARGET);
        let of = all.iter().flat_map(|p| &p.event_effects);
        of.filter(|m| m.tag == Tag::new("ManufEff")).count()
    };
    for want in [1, 1, 1, 0] {
        step(&mut s, PastRules::default());
        assert_eq!(struck(&s), want);
    }
    let made = |s: &GameState| {
        let all = planets(s, TARGET);
        all.iter().map(|p| p.economy.industry.raw()).sum::<i64>()
    };
    let [with, without] = both(Edition::V1_3, SABOTAGE);
    assert!(made(&without) > 0);
    assert!(made(&with) < made(&without));
    let [with, without] = both(Edition::Original, SABOTAGE);
    assert_eq!(made(&with), made(&without));
}

fn ship(s: &mut GameState, owner: EmpireId, regroup: u8) -> usize {
    let n = s.fleets.ships.len();
    let star = s.empire(owner).unwrap().home.unwrap();
    s.fleets.ships.push(Ship {
        id: ShipId(n as u32),
        owner,
        design: 0,
        star,
        task_force: None,
        gone: false,
        regroup,
        settle: None,
        orbit: None,
        people: None,
    });
    n
}

/// Ships in repair stay there a turn longer for each turn the mission acts; those
/// ready stay so, and no wait grows past the longest.
#[test]
fn repairs_take_longer() {
    for (edition, want) in [
        (Edition::V1_3, [4, 9, 0, 3]),
        (Edition::Original, [1, 7, 0, 3]),
    ] {
        let mut s = game(edition);
        let ships = [(TARGET, 4), (TARGET, 10), (TARGET, 0), (THIRD, 6)];
        let ships = ships.map(|(owner, wait)| ship(&mut s, owner, wait));
        strikes(&mut s, REPAIR, 3);
        for _ in 0..3 {
            step(&mut s, PastRules::default());
        }
        assert_eq!(ships.map(|i| s.fleets.ships[i].regroup), want);
        // Then the wait goes on as ever.
        step(&mut s, PastRules::default());
        let next = want.map(|w: u8| w.saturating_sub(1));
        assert_eq!(ships.map(|i| s.fleets.ships[i].regroup), next);
    }
}

/// Reserve ships held up by a mission wait, and the target hears how many.
#[test]
fn reserve_ships_are_held_up() {
    for (edition, held) in [(Edition::V1_3, true), (Edition::Original, false)] {
        let mut s = game(edition);
        let all: Vec<usize> = (0..6).map(|_| ship(&mut s, TARGET, 0)).collect();
        strikes(&mut s, DELAY_SHIPS, 1);
        step(&mut s, PastRules::default());
        let waiting = all.iter().filter(|&&i| s.fleets.ships[i].regroup > 0);
        assert_eq!(waiting.count() > 0, held);
        assert_eq!(told(&s, "TrainingDepotsT").len(), usize::from(held));
    }
    // With no troops to hold up nobody hears of anything.
    let mut s = game(Edition::V1_3);
    s.empires[2].troop_pool.clear();
    strikes(&mut s, DELAY_TROOPS, 1);
    step(&mut s, PastRules::default());
    assert!(told(&s, "SupportDisruptedT").is_empty());
}

/// A game in which a spy of `ME` is at work in the target, each mission ends in a
/// Big scandal, and the target blames by `attribution`.
fn scandal(edition: Edition, attribution: [i64; 3]) -> GameState {
    let mut r = spy_rules();
    r.missions = vec![MissionRow {
        id: "Loud".into(),
        circle: 6,
        balls: 10,
        cover_up: 5,
        // Past what the target's ruler takes off.
        scandal: 200,
        class: "EvEmpMod".into(),
        ..MissionRow::default()
    }];
    r.scandals.attribution[0] = attribution;
    r.scandals.social = [-7; 5];
    let mut s = with_rules(edition, r);
    let mut spy = Spy::new(ME);
    (spy.circle, spy.luck, spy.loyalty) = (6, 50, 90);
    (spy.target, spy.status) = (Some(TARGET), status::FIELD);
    s.spies.office_mut(ME).spies = vec![Some(spy)];
    s
}

/// The target's view of `of`: relation, casus belli and core reaction.
fn view(s: &GameState, of: EmpireId) -> [i32; 3] {
    let r = s.diplomacy.relation(TARGET, of).unwrap();
    let side = r.side(TARGET).unwrap();
    [r.relation, side.casus_belli, side.base_core]
}

/// The state a turn after the scandal, and after the same turn by the build before.
fn after(s: &GameState) -> [GameState; 2] {
    [PastRules::default(), before()].map(|past| {
        let mut s = s.clone();
        step(&mut s, past);
        s
    })
}

#[test]
fn the_spys_owner_is_blamed_and_the_target_resents_it() {
    let [now, then] = after(&scandal(Edition::V1_3, [50, 0, 0]));
    let (a, b) = (view(&now, ME), view(&then, ME));
    assert!(a[0] < b[0] && a[1] < b[1], "{a:?} {b:?}");
    assert_eq!(a[2], b[2] - 5);
    assert_eq!(view(&now, THIRD), view(&then, THIRD));
    assert_eq!(told(&now, kind::SCANDAL_ACCUSER), [TARGET]);
    assert_eq!(told(&now, kind::SCANDAL_CORRECT), [ME]);
    // A rise of 6 among its people.
    let [m] = effects(&now, TARGET, "MdUnrest")[..] else {
        panic!("{:?}", now.empire(TARGET).unwrap().event_effects);
    };
    assert_eq!(m.value, Fixed::from_int(6));
    assert!(effects(&then, TARGET, "MdUnrest").is_empty());
}

#[test]
fn an_enemy_the_target_knows_is_blamed() {
    let mut s = scandal(Edition::V1_3, [0, 50, 0]);
    // It likes everybody: nobody is blamed, and the government pays.
    for of in [EmpireId(0), ME, THIRD] {
        if let Some(r) = s.diplomacy.relation_mut(TARGET, of) {
            r.relation = 50;
        }
    }
    let [now, _] = after(&s);
    assert!(told(&now, kind::SCANDAL_ACCUSER).is_empty());
    let hits: Vec<Fixed> = effects(&now, TARGET, "MdUnrest")
        .iter()
        .map(|m| m.value)
        .collect();
    // A social state hit of 7 is half as much unrest.
    assert_eq!(hits, [12, 7].map(|n| Fixed::from_int(n).div_int(2)));
    // Its enemy is, though the spy is another's.
    s.diplomacy.relation_mut(TARGET, THIRD).unwrap().relation = -60;
    let [now, then] = after(&s);
    assert_eq!(told(&now, kind::SCANDAL_LIE), [THIRD]);
    let (a, b) = (view(&now, THIRD), view(&then, THIRD));
    assert!(a[0] < b[0] && a[1] < b[1] && a[2] == b[2] - 5);
    assert_eq!(view(&now, ME), view(&then, ME));
}

/// What was paid for a recruit comes back when it is taken out at once, and a
/// recruit from before gives the full price.
#[test]
fn a_recruit_is_refunded_as_paid() {
    let cheap = Entry {
        tag: Tag::new("SpyCost"),
        op: moo3_sim::modifiers::Combine::Mul,
        value: Fixed::ONE.div_int(2),
    };
    for (edition, past, gain) in [
        (Edition::V1_3, PastRules::default(), 0),
        (Edition::V1_3, before(), 50),
        (Edition::Original, PastRules::default(), 50),
    ] {
        let mut s = game(edition);
        s.empires[1].event_effects.push(cheap);
        let mut other = s.clone();
        let order = |commands: &[Command]| {
            vec![CommandBuffer {
                issuer: Issuer::Empire(ME),
                turn: 1,
                commands: commands.to_vec(),
            }]
        };
        let hire = Command::RecruitSpy { circle: 1 };
        let fire = Command::CancelRecruit { index: 0 };
        let report = s.advance_by(&order(&[hire, fire]), past);
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        other.advance_by(&order(&[]), past);
        let money = |s: &GameState| s.empire(ME).unwrap().treasury;
        assert_eq!(money(&s) - money(&other), gain, "{edition:?}");
    }
}

/// An original game with every kind of mission and scandal at work is the same
/// turn for turn as by the build before, and one of 1.3 is not.
#[test]
fn an_original_game_plays_as_before() {
    for edition in [Edition::Original, Edition::V1_3] {
        for blame in [[50, 0, 0], [0, 50, 0], [0, 0, 50]] {
            let mut now = scandal(edition, blame);
            let r = Arc::make_mut(now.races.as_mut().unwrap());
            let loud = r.spies.missions.len();
            assert_eq!(loud, 1);
            r.spies.missions.extend(spy_rules().missions);
            for row in 0..6 {
                strikes(&mut now, loud + row, 3);
            }
            let star: StarId = now.empire(TARGET).unwrap().home.unwrap();
            assert!(now.galaxy.systems[star.0 as usize].is_some());
            ship(&mut now, TARGET, 5);
            let mut then = now.clone();
            for turn in 0..5 {
                let same = now.advance(&[]).hash == then.advance_by(&[], before()).hash;
                assert_eq!(same, edition.is_original(), "turn {turn} of {edition:?}");
            }
        }
    }
}
