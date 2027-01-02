//! Saves written by earlier builds still load, and a change to the turn's
//! rules or to the save's layout does not go unnoticed.
//!
//! `tests/saves/rules-N.moo3save` was written by a build whose
//! [`moo3_net::PROTOCOL`] was N, by `write_a_save` below;
//! `rules-22-40ec0b2.moo3save` by the older build it names, which had the same
//! number; `rules-N-v13.moo3save` is a game of version 1.3, with laws of the
//! senate in force since 148 tribute, since 149 a battle called off, since 151 a
//! ground battle, since 152 a ground combat pick, since 153 an expedition from a
//! black hole, since 155 a planet that breaks away, since 156 forces not paid for,
//! since 158 a homeworld whose areas are all fully built, since 159 a demand, since 161 spies whose missions and
//! scandals count, since 163 a planet offered too little for, since 168 a pact whose
//! reader finds nothing to ask for besides, since 169 an embargo raised from sanctions and
//! since 172 a gift.
//! The empires settled over in it have no old claims since 166, and since 167 a side of
//! its ground battle that draws nuclear weapons is minded for them. When a test here
//! fails after a change to the simulation, see "When a rule changes" in
//! `docs/decisions/save-format.md`.

#![allow(clippy::unwrap_used)]

use moo3_core::{EmpireId, Fixed, ShipId, StarId, TaskForceId};
use moo3_data::rules::{MigrationTables, RuleSet};
use moo3_net::{SaveGame, Settings, StartGame, PROTOCOL};
use moo3_sim::galaxy::StarKind;
use moo3_sim::{
    Command, CommandBuffer, Controller, Edition, EmpireSetup, FleetRules, GalaxyConfig, GameState,
    Issuer, RaceRules,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const TURNS: u32 = 30;

/// The start of the kept game, which begins under auto-run.
fn start() -> StartGame {
    start_with(true)
}

/// The kept game by version 1.3.
fn start_v13() -> StartGame {
    let mut s = start();
    s.game = WITH_GIFT.into();
    s.settings.edition = Edition::V1_3;
    s
}

/// What the kept game of version 1.3 is called since an empire is given something in it.
const WITH_GIFT: &str =
    "Kept with tribute, no combat, a landing, picks, an expedition, a breakaway, a shortfall, full areas, a demand, spies, a planet's price, a refusal, an embargo and a gift";

/// And what it was called since an empire in it has raised its
/// sanctions on another to an embargo.
const WITH_SANCTIONS: &str =
    "Kept with tribute, no combat, a landing, picks, an expedition, a breakaway, a shortfall, full areas, a demand, spies, a planet's price, a refusal and an embargo";

/// And what it was called since an empire in it wants something
/// besides what it is offered and finds nothing to ask for.
const WITH_REFUSAL: &str =
    "Kept with tribute, no combat, a landing, picks, an expedition, a breakaway, a shortfall, full areas, a demand, spies, a planet's price and a refusal";

/// And what it was called since a friend is offered too little for
/// a planet in it.
const WITH_PLANET: &str =
    "Kept with tribute, no combat, a landing, picks, an expedition, a breakaway, a shortfall, full areas, a demand, spies and a planet's price";

/// And what it was called since a spy's missions frighten an empire's people in it
/// and one ends in a scandal.
const WITH_SPIES: &str =
    "Kept with tribute, no combat, a landing, picks, an expedition, a breakaway, a shortfall, full areas, a demand and spies";

/// And what it was called since an empire demands something
/// of another in it.
const WITH_DEMAND: &str =
    "Kept with tribute, no combat, a landing, picks, an expedition, a breakaway, a shortfall, full areas and a demand";

/// And what it was called since an empire's homeworld has
/// every economy area fully built in it.
const WITH_AREAS: &str =
    "Kept with tribute, no combat, a landing, picks, an expedition, a breakaway, a shortfall and full areas";

/// And what it was called since an empire deep in debt
/// cannot pay for all its forces in it.
const WITH_SHORTFALL: &str =
    "Kept with tribute, no combat, a landing, picks, an expedition, a breakaway and a shortfall";

/// And what it was called since a planet breaks away in it, from protocol 155.
const WITH_BREAKAWAY: &str =
    "Kept with tribute, no combat, a landing, picks, an expedition and a breakaway";

/// And what it was called since an expedition is sent from a black hole in it, from
/// protocol 153.
const WITH_EXPEDITION: &str = "Kept with tribute, no combat, a landing, picks and an expedition";

/// And what it was called since its race has a ground combat pick and troops are
/// raised in it, from protocol 152.
const WITH_PICKS: &str = "Kept with tribute, no combat, a landing and picks";

/// What the kept game of version 1.3 was called from 148 on, since there is
/// tribute in it.
/// `rules-147-v13.moo3save` is called as the other game and has none.
const WITH_TRIBUTE: &str = "Kept with tribute";

/// And since there is a battle called off in it too, from protocol 149.
const WITH_BATTLE: &str = "Kept with tribute and no combat";

/// And since a ground battle is ordered in it too, from protocol 151.
const WITH_GROUND: &str = "Kept with tribute, no combat and a landing";

fn start_with(auto_run: bool) -> StartGame {
    StartGame {
        game: "Kept".into(),
        settings: Settings::new("", Some(40), 2),
        seed: 5,
        empires: (0..5u8)
            .map(|i| EmpireSetup {
                name: format!("E{i}"),
                controller: match i {
                    0 if !auto_run => Controller::Human,
                    _ => Controller::Ai,
                },
                start: Default::default(),
                race: 0,
                banner: Default::default(),
                picks: None,
            })
            .collect(),
        people: vec![(0, 1, "host".into())],
    }
}

/// Made-up migration tables by which every region with people sends some
/// away, and a planet takes in only a few.
fn migration() -> MigrationTables {
    let f = |t: &str| Fixed::parse_decimal(t).unwrap();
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
            [f("0.5"), Fixed::ONE],
        ],
        push: [0, 60, 0, 0, 0],
        planet_pull: [0, 0, 0, 0, 0, 0, 0, 0, 500, 0, 0, 0],
        region_pull: [-999, 0, -999, -999, -999, 0, 0, 100, 100, 0, 0, 0, 0],
    }
}

/// moo3-data's made-up rules, read once: an old save tries many starts.
fn rules() -> &'static moo3_data::rules::GameRules {
    static RULES: std::sync::OnceLock<moo3_data::rules::GameRules> = std::sync::OnceLock::new();
    RULES.get_or_init(|| {
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../moo3-data/tests/fixtures/spreadsheets");
        RuleSet::from_dir(&dir).unwrap().game_rules().unwrap()
    })
}

/// Laws for the game of version 1.3: on relations, payments, growth, work,
/// unrest and the price of cleaning.
fn laws() -> Vec<moo3_data::rules::senate::LawRules> {
    let of = [
        "DiploPts += 2, MeansWar += -1",
        "mAddGold += -500",
        "mPopGrow *= 0.8, TFormCst *= 1.2",
        "ManufCap *= 0.9, MineRare *= 1.3, ReseaCap *= 0.75",
        "MdUnrest += 3, HFofGovt += 30",
        "PolluCln *= 1.15, gTaxColl *= 0.95, FltMaint *= 0.8",
    ];
    let law = |(i, m): (usize, &&str)| moo3_data::rules::senate::LawRules {
        id: format!("SenLaw{:02}", i + 1),
        duration: 9,
        modifiers: moo3_data::rules::diplomacy::modifiers(m),
        ..Default::default()
    };
    of.iter().enumerate().map(law).collect()
}

/// The first state: on moo3-data's made-up rules, each empire with a few
/// colonies it gained from the farthest star to the nearest, one planet
/// marked for migrants, and people on planets nobody owns.
fn first(s: &StartGame) -> GameState {
    first_by(s, moo3_sim::PastRules::default())
}

/// [`first`] as an earlier build made it.
fn first_by(s: &StartGame, past: moo3_sim::PastRules) -> GameState {
    let g = rules();
    let mut races = RaceRules::new(g, 2);
    Arc::make_mut(&mut races).migration = Some(migration());
    let v13 = s.settings.edition == Edition::V1_3;
    if v13 {
        Arc::make_mut(&mut races).senate.laws = laws();
    }
    if [
        WITH_PICKS,
        WITH_EXPEDITION,
        WITH_BREAKAWAY,
        WITH_SHORTFALL,
        WITH_AREAS,
        WITH_DEMAND,
        WITH_SPIES,
        WITH_PLANET,
        WITH_REFUSAL,
        WITH_SANCTIONS,
        WITH_GIFT,
    ]
    .contains(&s.game.as_str())
    {
        let pick = moo3_data::modifier::parse_list("GndCombt += 2").unwrap();
        Arc::make_mut(&mut races).races[0].picks.extend(pick);
    }
    if [WITH_REFUSAL, WITH_SANCTIONS, WITH_GIFT].contains(&s.game.as_str()) {
        // Every offer of this kind makes its reader want something besides.
        let kind = usize::from(moo3_sim::diplomacy::NON_AGGRESSION_PACT);
        let m = &mut Arc::make_mut(&mut races).diplomacy.messages[kind];
        (m.max_refuse, m.max_no_answer, m.max_stall) = (-10_000, -10_000, -10_000);
        m.max_counter = 10_000;
    }
    let fights = [
        WITH_GROUND,
        WITH_PICKS,
        WITH_EXPEDITION,
        WITH_BREAKAWAY,
        WITH_SHORTFALL,
        WITH_AREAS,
        WITH_DEMAND,
        WITH_SPIES,
        WITH_PLANET,
        WITH_REFUSAL,
        WITH_SANCTIONS,
        WITH_GIFT,
    ]
    .contains(&s.game.as_str());
    if fights {
        ground_rules(&mut Arc::make_mut(&mut races).ground);
    }
    let fleet = match [
        WITH_BATTLE,
        WITH_GROUND,
        WITH_PICKS,
        WITH_EXPEDITION,
        WITH_BREAKAWAY,
        WITH_SHORTFALL,
        WITH_AREAS,
        WITH_DEMAND,
        WITH_SPIES,
        WITH_PLANET,
        WITH_REFUSAL,
        WITH_SANCTIONS,
        WITH_GIFT,
    ]
    .contains(&s.game.as_str())
    {
        true => fleets(s).fleet,
        false => Some(Arc::new(FleetRules::new(g, &Default::default()))),
    };
    let config = GalaxyConfig {
        edition: s.settings.edition,
        star_count: s.settings.stars.unwrap(),
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(races),
        fleet,
        planet_specials: Some(moo3_sim::specials::SpecialRules::new(g, 1)),
        ..GalaxyConfig::default()
    };
    let mut state = s.new_game(&config, past);
    let ids: Vec<EmpireId> = state.empires.iter().skip(1).map(|e| e.id).collect();
    if v13 {
        // All but the last have a seat, and a few laws are in force.
        for e in &ids[..4] {
            state.senate.seats[e.0 as usize] = moo3_sim::senate::seat::MEMBER;
        }
        for (row, turns) in [(0, 9), (1, 1), (2, 20), (3, 99), (4, 15), (5, 99)] {
            let law = moo3_sim::senate::BillId::Law(row);
            let mut bill = moo3_sim::senate::Bill::new(law, None, None);
            bill.turns = turns;
            state.senate.laws.push(bill);
        }
        state.senate.ignore(ids[1], 2, true);
    }
    let mut next = 0;
    for star in (0..state.galaxy.systems.len()).rev() {
        let Some(system) = &mut state.galaxy.systems[star] else {
            continue;
        };
        if system.planets.iter().any(|p| p.owner.is_some()) {
            continue;
        }
        let Some(p) = system
            .planets
            .iter_mut()
            .find(|p| !p.body.regions.is_empty())
        else {
            continue;
        };
        let me = ids[next % ids.len()];
        p.owner = Some(me);
        // The first planet of each is the one its migrants go to.
        if next < ids.len() {
            p.migration_targets = 1 << me.0;
        }
        for r in &mut p.body.regions {
            r.population = Fixed::from_int(2);
        }
        let mine = state.empires.iter_mut().find(|e| e.id == me).unwrap();
        mine.systems.push(StarId(star as u32));
        // A planet nobody owns where two empires have people: whoever gets it
        // settles over the other.
        if let Some(p) = system
            .planets
            .iter_mut()
            .find(|p| p.owner.is_none() && p.body.regions.len() > 2)
        {
            for (i, r) in p.body.regions.iter_mut().enumerate() {
                r.holder = Some(ids[(next + usize::from(i == 0)) % ids.len()]);
                r.population = Fixed::ONE;
            }
        }
        next += 1;
        if next == 5 * ids.len() {
            break;
        }
    }
    if fights {
        land(&mut state, ids[0], ids[1]);
    }
    if [
        WITH_TRIBUTE,
        WITH_BATTLE,
        WITH_GROUND,
        WITH_PICKS,
        WITH_EXPEDITION,
        WITH_BREAKAWAY,
        WITH_SHORTFALL,
        WITH_AREAS,
        WITH_DEMAND,
        WITH_SPIES,
        WITH_PLANET,
        WITH_REFUSAL,
        WITH_SANCTIONS,
        WITH_GIFT,
    ]
    .contains(&s.game.as_str())
    {
        tribute(&mut state, (ids[1], ids[0]), 7);
        tribute(&mut state, (ids[2], ids[3]), 9);
    }
    if [
        WITH_BATTLE,
        WITH_GROUND,
        WITH_PICKS,
        WITH_EXPEDITION,
        WITH_BREAKAWAY,
        WITH_SHORTFALL,
        WITH_AREAS,
        WITH_DEMAND,
        WITH_SPIES,
        WITH_PLANET,
        WITH_REFUSAL,
        WITH_SANCTIONS,
        WITH_GIFT,
    ]
    .contains(&s.game.as_str())
    {
        no_combat(&mut state, [ids[0], ids[3], ids[4]]);
    }
    if [
        WITH_PICKS,
        WITH_EXPEDITION,
        WITH_BREAKAWAY,
        WITH_SHORTFALL,
        WITH_AREAS,
        WITH_DEMAND,
        WITH_SPIES,
        WITH_PLANET,
        WITH_REFUSAL,
        WITH_SANCTIONS,
        WITH_GIFT,
    ]
    .contains(&s.game.as_str())
    {
        raise_troops(&mut state, ids[0]);
    }
    if [
        WITH_EXPEDITION,
        WITH_BREAKAWAY,
        WITH_SHORTFALL,
        WITH_AREAS,
        WITH_DEMAND,
        WITH_SPIES,
        WITH_PLANET,
        WITH_REFUSAL,
        WITH_SANCTIONS,
        WITH_GIFT,
    ]
    .contains(&s.game.as_str())
    {
        force_at_hole(&mut state, ids[0]);
    }
    if [
        WITH_BREAKAWAY,
        WITH_SHORTFALL,
        WITH_AREAS,
        WITH_DEMAND,
        WITH_SPIES,
        WITH_PLANET,
        WITH_REFUSAL,
        WITH_SANCTIONS,
        WITH_GIFT,
    ]
    .contains(&s.game.as_str())
    {
        rebel(&mut state, ids[4]);
    }
    if [
        WITH_SHORTFALL,
        WITH_AREAS,
        WITH_DEMAND,
        WITH_SPIES,
        WITH_PLANET,
        WITH_REFUSAL,
        WITH_SANCTIONS,
        WITH_GIFT,
    ]
    .contains(&s.game.as_str())
    {
        carriers(&mut state, ids[2]);
    }
    if [
        WITH_AREAS,
        WITH_DEMAND,
        WITH_SPIES,
        WITH_PLANET,
        WITH_REFUSAL,
        WITH_SANCTIONS,
        WITH_GIFT,
    ]
    .contains(&s.game.as_str())
    {
        build_up(&mut state, ids[3]);
    }
    if [
        WITH_DEMAND,
        WITH_SPIES,
        WITH_PLANET,
        WITH_REFUSAL,
        WITH_SANCTIONS,
        WITH_GIFT,
    ]
    .contains(&s.game.as_str())
    {
        demand(&mut state, (ids[2], ids[3]));
    }
    if [
        WITH_SPIES,
        WITH_PLANET,
        WITH_REFUSAL,
        WITH_SANCTIONS,
        WITH_GIFT,
    ]
    .contains(&s.game.as_str())
    {
        spy_ring(&mut state, (ids[2], ids[3]), !past.spies_fall_short);
    }
    if [WITH_PLANET, WITH_REFUSAL, WITH_SANCTIONS, WITH_GIFT].contains(&s.game.as_str()) {
        planet_wanted(&mut state, (ids[1], ids[2]));
    }
    if [WITH_REFUSAL, WITH_SANCTIONS, WITH_GIFT].contains(&s.game.as_str()) {
        pact_wanted(&mut state, (ids[0], ids[3]));
    }
    if [WITH_SANCTIONS, WITH_GIFT].contains(&s.game.as_str()) {
        raised_embargo(&mut state, (ids[1], ids[3]));
    }
    if s.game == WITH_GIFT {
        gift(&mut state, (ids[0], ids[1]));
    }
    state
}

/// An empire has asked a neighbour it gets on with for something worth more than a
/// quarter of its gross product.
fn demand(s: &mut GameState, (from, to): (EmpireId, EmpireId)) {
    use moo3_sim::diplomacy as d;
    let goods = moo3_sim::exchange::Goods::Promise {
        kind: d::END_SANCTIONS,
        against: None,
    };
    let worth = [1, 1_000_000];
    let mut m = d::Message::new(d::DEMAND, from, to, 3, true);
    m.items[1] = vec![moo3_sim::exchange::Item { goods, worth }];
    let r = s.diplomacy.relation_mut(from, to).unwrap();
    r.relation = 100;
    r.side_mut(to).unwrap().inbox.push(m);
}

/// An empire has offered its close friend three fifths of what one of the friend's
/// planets is worth for it.
fn planet_wanted(s: &mut GameState, (from, to): (EmpireId, EmpireId)) {
    use moo3_sim::diplomacy as d;
    use moo3_sim::exchange::{Goods, Item};
    let e = s.empire(to).unwrap();
    let away = e.systems.iter().filter(|x| Some(**x) != e.home);
    let mut colonies = away.filter_map(|&star| Some((star, colony(s, star, to)?)));
    let (star, orbit) = colonies.next().unwrap();
    let mut m = d::Message::new(d::EXCHANGE, from, to, 3, true);
    m.items[0] = vec![Item {
        goods: Goods::Promise {
            kind: d::END_SANCTIONS,
            against: None,
        },
        worth: [1, 600],
    }];
    m.items[1] = vec![Item {
        goods: Goods::Planet { star, orbit },
        worth: [1_000; 2],
    }];
    meet(s, from, to);
    let r = s.diplomacy.relation_mut(from, to).unwrap();
    (r.relation, r.contact) = (200, 1);
    r.side_mut(to).unwrap().inbox.push(m);
}

/// An empire has proposed a pact to another, and has nothing in the price range that
/// could be asked for besides.
fn pact_wanted(s: &mut GameState, (from, to): (EmpireId, EmpireId)) {
    use moo3_sim::diplomacy as d;
    let mut m = d::Message::new(d::NON_AGGRESSION_PACT, from, to, 3, true);
    m.mods = vec![Vec::new(); 4];
    meet(s, from, to);
    let r = s.diplomacy.relation_mut(from, to).unwrap();
    r.contact = 1;
    r.side_mut(to).unwrap().inbox.push(m);
}

/// An empire has raised its sanctions on another to an embargo, which leaves both the
/// embargo and the message that raised it.
fn raised_embargo(s: &mut GameState, (from, to): (EmpireId, EmpireId)) {
    use moo3_sim::diplomacy as d;
    meet(s, from, to);
    let r = s.diplomacy.relation_mut(from, to).unwrap();
    r.contact = 1;
    r.side_mut(from).unwrap().flags |= d::EMBARGO;
    for kind in [d::IMPOSE_EMBARGO, d::SANCTIONS_TO_EMBARGO] {
        let mut m = d::Message::new(kind, from, to, 3, false);
        m.status = d::status::DONE;
        m.mods = vec![Vec::new(); 4];
        m.mods[3].push(d::Rolled {
            tag: moo3_sim::modifiers::Tag::new("TradeAmt"),
            op: moo3_data::modifier::Op::Mul,
            value: Fixed::ONE.div_int(10),
        });
        r.pronouncements.push(m);
    }
}

/// What is left of the trade between the two empires of [`raised_embargo`].
fn embargoed(s: &GameState) -> Fixed {
    let (from, to) = (s.empires[2].id, s.empires[4].id);
    s.diplomacy.relation(from, to).unwrap().trade_mult
}

/// The answer to the pact that [`pact_wanted`] proposed, once it is given.
fn pact_answer(s: &GameState) -> Option<u8> {
    let (from, to) = (s.empires[1].id, s.empires[4].id);
    let r = s.diplomacy.relation(from, to).unwrap();
    let mut all = r.sides.iter().flat_map(|x| x.read.iter().chain(&x.inbox));
    let pact = all.find(|m| m.kind == moo3_sim::diplomacy::NON_AGGRESSION_PACT && m.from == from);
    pact.map(|m| m.status)
}

/// An empire gives another a promise.
fn gift(s: &mut GameState, (from, to): (EmpireId, EmpireId)) {
    use moo3_sim::diplomacy as d;
    let goods = moo3_sim::exchange::Goods::Promise {
        kind: d::END_SANCTIONS,
        against: None,
    };
    let mut m = d::Message::new(d::GIFT, from, to, 3, true);
    m.items[0] = vec![moo3_sim::exchange::Item {
        goods,
        worth: [1, 100],
    }];
    meet(s, from, to);
    let r = s.diplomacy.relation_mut(from, to).unwrap();
    r.contact = 1;
    r.side_mut(to).unwrap().inbox.push(m);
}

/// Whether the giver of [`gift`] has just heard that it is accepted.
fn gift_taken(s: &GameState) -> bool {
    let (from, to) = (s.empires[1].id, s.empires[2].id);
    let r = s.diplomacy.relation(from, to).unwrap();
    let mut heard = r.sides[usize::from(r.empires.0 != from)].read.iter();
    heard.any(|m| {
        let yes = m.status == moo3_sim::diplomacy::status::ACCEPTED;
        yes && m.kind == moo3_sim::diplomacy::GIFT && m.from == from
    })
}

/// The orbit of a planet of `of` at `star`.
fn colony(s: &GameState, star: StarId, of: EmpireId) -> Option<u8> {
    let system = s.galaxy.systems[star.0 as usize].as_ref()?;
    let mine = system.planets.iter().find(|p| p.owner == Some(of));
    mine.map(|p| p.orbit)
}

/// A spy of `of` in `target` whose first mission ends in a scandal that names it, a
/// mission that frightens the target's people for some turns, and a spy in
/// training that remembers what was `paid` for it.
fn spy_ring(s: &mut GameState, (of, target): (EmpireId, EmpireId), paid: bool) {
    use moo3_data::rules::spies::{row, DieRow, MissionRow, SpyRules, ROWS, SKILLS};
    let always = |outcome: usize| {
        let mut outcomes = vec![-1000; outcome];
        outcomes.push(1000);
        DieRow { size: 10, outcomes }
    };
    let fear = MissionRow {
        id: "Fear".into(),
        class: "EvEmpMod".into(),
        turns: 4,
        modifiers: "MdUnrest+=5".into(),
        ..MissionRow::default()
    };
    let loud = MissionRow {
        circle: 6,
        balls: 10,
        cover_up: 5,
        scandal: 200,
        turns: 1,
        ..fear.clone()
    };
    let mut r = SpyRules {
        time: 4,
        cost: 100,
        max_training: 2,
        loyalty: 90,
        reserve_per_oppression: 5,
        saving_die: 100,
        names: 3,
        activity: [Fixed::ONE; 4],
        skill_balls: [1; SKILLS],
        dice: vec![always(0); ROWS],
        missions: vec![fear, loud],
        ..SpyRules::default()
    };
    r.dice[row::MISSION] = always(6);
    r.dice[row::SECRET_POLICE] = always(5);
    let c = &mut r.scandals;
    c.cover_up[4] = Fixed::ONE;
    c.die = 1;
    for (f, max) in c.fallout.iter_mut().zip([0, 0, 0, 999, 999]) {
        (f.max, f.unrest_die, f.unrest_mod) = (max, 5, 5);
    }
    c.attribution[0] = [50, 0, 0];
    let d = &mut c.diplomatic[3];
    (d.casus_belli_die, d.casus_belli_dice) = (20, 4);
    (d.relation_die, d.relation_dice, d.core) = (10, 3, -5);
    Arc::make_mut(s.races.as_mut().unwrap()).spies = r;
    let mut spy = moo3_sim::spies::Spy::new(of);
    (spy.circle, spy.luck, spy.loyalty) = (6, 50, 90);
    (spy.target, spy.status) = (Some(target), moo3_sim::spies::status::FIELD);
    let office = s.spies.office_mut(of);
    office.spies.push(Some(spy));
    office.queue.push(Some(moo3_sim::spies::Recruit {
        circle: 1,
        time: 40,
        left: 40,
        cost: 100,
        loyalty: 90,
        paid: paid.then_some(75),
    }));
    s.spies.lasting.push(Some(moo3_sim::spies::Lasting {
        turns: 3,
        row: 0,
        owner: of,
        target,
        dagger: 3,
    }));
}

/// An empire's core reaction to another: a scandal's stays for good.
fn grudge(s: &GameState, of: EmpireId, against: EmpireId) -> i32 {
    let r = s.diplomacy.relation(of, against).unwrap();
    r.side(of).unwrap().base_core
}

/// An empire knows a building for research areas, and every area of its homeworld
/// is one with that building.
fn build_up(s: &mut GameState, of: EmpireId) {
    use moo3_sim::economy::AreaKind;
    use moo3_sim::modifiers::{Combine, Entry, Tag};
    let races = Arc::make_mut(s.races.as_mut().unwrap());
    let apps = &mut races.research.applications;
    let at = apps.iter().position(|a| a.effects.is_empty()).unwrap();
    let (app, value) = (&mut apps[at], Fixed::from_int(40));
    app.building.place = Some(moo3_sim::planet_buildings::Place::Area(AreaKind::Research));
    app.cost = Some(value);
    let (tag, op) = (Tag::new("Cost"), Combine::Set);
    app.values.push(Entry { tag, op, value });
    let id = Tag::new(&app.id);
    let rules = s.races.clone().unwrap();
    let e = s.empires.iter_mut().find(|e| e.id == of).unwrap();
    let mut rng = moo3_core::GameRng::stream(1, &[1]);
    moo3_sim::projects::know(&rules.research, &mut e.tech, at, 0, &mut rng);
    for r in &mut capital(s, of).body.regions {
        r.areas.0[..2].fill(Some(AreaKind::Research));
        r.area_buildings[..2].fill(vec![id]);
    }
}

fn capital(s: &mut GameState, of: EmpireId) -> &mut moo3_sim::system::Planet {
    let e = s.empire(of).unwrap();
    let (star, orbit) = (e.home.unwrap(), e.capital.unwrap());
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let mut planets = system.planets.iter_mut();
    planets.find(|p| p.orbit == orbit).unwrap()
}

/// What an empire's homeworld was worth as its last turn left it.
fn worth(s: &mut GameState, of: EmpireId) -> u32 {
    capital(s, of).standing.worth.unwrap()
}

/// An empire knows a technology that gives an empire something, and a planet of its
/// that is not its homeworld is in revolt, so that it breaks away this turn.
fn rebel(s: &mut GameState, of: EmpireId) {
    let rules = s.races.clone().unwrap();
    let mut apps = rules.research.applications.iter();
    let gives = apps.position(|a| !a.effects.is_empty()).unwrap();
    let e = s.empires.iter_mut().find(|e| e.id == of).unwrap();
    let mut rng = moo3_core::GameRng::stream(1, &[1]);
    moo3_sim::projects::know(&rules.research, &mut e.tech, gives, 0, &mut rng);
    let home = e.home.unwrap();
    let mut systems = s.galaxy.systems.iter_mut().enumerate();
    let planet = systems.find_map(|(star, system)| {
        let mut planets = system.as_mut()?.planets.iter_mut();
        planets.find(|p| star != home.0 as usize && p.owner == Some(of))
    });
    // In one region only: each has its own chance to calm down first.
    for (i, r) in planet.unwrap().body.regions.iter_mut().enumerate() {
        r.unrest_state = moo3_sim::government::REVOLT;
        if i > 0 {
            r.population = Fixed::ZERO;
        }
    }
}

/// The figures technologies give the empire founded last.
fn given(s: &GameState) -> usize {
    s.empires.last().unwrap().tech.effects.0.len()
}

/// One more task force of an empire, with a ship in it, at a star where
/// nobody has a planet, now a black hole.
fn force_at_hole(s: &mut GameState, of: EmpireId) {
    let mut stars = s.galaxy.stars.iter().zip(&s.galaxy.systems);
    let owned = |system: &moo3_sim::system::StarSystem| {
        let mut planets = system.planets.iter();
        planets.any(|p| p.owner.is_some())
    };
    let free = stars.find(|(_, system)| !system.as_ref().is_some_and(owned));
    let hole = free.unwrap().0.id;
    s.galaxy.stars[hole.0 as usize].kind = StarKind::BlackHole;
    let fleets = &mut s.fleets;
    let mut forces = fleets.task_forces.iter();
    let mut force = forces.find(|t| t.owner == of).unwrap().clone();
    let mut ship = fleets.ships.iter().find(|x| x.owner == of).unwrap().clone();
    ship.id = ShipId(fleets.ships.len() as u32);
    force.id = TaskForceId(fleets.task_forces.len() as u32);
    (ship.star, ship.task_force) = (hole, Some(force.id));
    (force.star, force.rings) = (hole, Default::default());
    force.rings.core.push(ship.id);
    fleets.ships.push(ship);
    fleets.task_forces.push(force);
}

/// A computer empire has five carriers at home in a task force, with twelve units
/// aboard, and one in reserve. Its forces cost something from now on, 250 a turn for a
/// carrier in service, and it is so deep in debt that it pays for some of them only.
fn carriers(s: &mut GameState, of: EmpireId) {
    use moo3_data::rules::fleet::upkeep;
    use moo3_sim::ground::{GroundForce, Trooper};
    let part = |n| Fixed::from_ratio(n, 64).unwrap();
    let rules = Arc::make_mut(s.fleet_rules.as_mut().unwrap());
    rules.maintenance[upkeep::SHIPS_IN_RESERVE] = part(1);
    rules.maintenance[upkeep::SHIPS_IN_SERVICE] = part(5);
    rules.maintenance[upkeep::DIVISIONS_IN_SERVICE] = part(1);
    // It can go nine tenths of twice its product into debt before it cuts.
    let most = s.gross_product(of).0 * 2 * 9 / 10;
    let mut empires = s.empires.iter_mut();
    let empire = empires.find(|e| e.id == of).unwrap();
    empire.treasury = -most - 400;
    let home = empire.home.unwrap();
    let mut design = empire.designs[1].clone();
    design.name = "Carrier".into();
    (design.cost, design.troop_capacity) = (Fixed::from_int(3200), 2);
    let index = empire.designs.len() as u16;
    empire.designs.push(design);
    let fleets = &mut s.fleets;
    let mut force = fleets.task_forces[0].clone();
    let old = fleets.ships[0].clone();
    force.id = TaskForceId(fleets.task_forces.len() as u32);
    (force.owner, force.star, force.rings) = (of, home, Default::default());
    for i in 0..6 {
        let mut ship = old.clone();
        ship.id = ShipId(fleets.ships.len() as u32);
        (ship.owner, ship.design, ship.star) = (of, index, home);
        (ship.task_force, ship.gone) = (None, false);
        if i < 5 {
            ship.task_force = Some(force.id);
            force.rings.core.push(ship.id);
        }
        fleets.ships.push(ship);
    }
    force.troops.push(GroundForce {
        empire: of,
        units: vec![Trooper::default(); 12],
        breaking: false,
        kind: 0,
        formed: None,
        fought: false,
        name: String::new(),
    });
    fleets.task_forces.push(force);
}

/// An empire's carriers, and the units aboard them and in its pool.
fn carried(s: &GameState, of: EmpireId) -> (usize, usize, usize) {
    let e = s.empire(of).unwrap();
    let carrier = |x: &&moo3_sim::fleet::Ship| {
        let design = e.designs.get(usize::from(x.design));
        x.owner == of && !x.gone && design.is_some_and(|d| d.name == "Carrier")
    };
    let forces = s.fleets.task_forces.iter().filter(|t| t.owner == of);
    let aboard = forces.flat_map(|t| &t.troops).map(|f| f.units.len());
    (
        s.fleets.ships.iter().filter(carrier).count(),
        aboard.sum(),
        e.troop_pool.iter().flatten().count(),
    )
}

/// The order that sends an empire's task force at a black hole away, if it has
/// one there.
fn leave_hole(s: &GameState, of: EmpireId) -> Option<Command> {
    let hole = |star: StarId| s.galaxy.stars[star.0 as usize].kind == StarKind::BlackHole;
    let mut forces = s.fleets.task_forces.iter();
    let force = forces.find(|t| t.owner == of && t.active() && hole(t.star))?;
    Some(Command::SendExpedition {
        task_force: force.id,
    })
}

/// An empire's homeworld has infantry all but paid for.
fn raise_troops(s: &mut GameState, of: EmpireId) {
    let home = s.empire(of).unwrap().home.unwrap();
    let system = s.galaxy.systems[home.0 as usize].as_mut().unwrap();
    let mut planets = system.planets.iter_mut();
    let planet = planets.find(|p| p.owner == Some(of)).unwrap();
    let infantry = moo3_sim::shipyard::BuildItem {
        design: moo3_sim::ground::unit::INFANTRY as u16,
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
    };
    planet.ship_queue.insert(0, infantry);
}

/// The ground combat ratings of the infantry an empire has raised and not
/// placed yet. Troops back from the staged landing were given none.
fn ratings(s: &GameState, of: EmpireId) -> Vec<usize> {
    let pool = s.empire(of).unwrap().troop_pool.iter().flatten();
    pool.filter(|u| u.rows.kind == moo3_sim::ground::unit::INFANTRY)
        .map(|u| u.rows.race_trait)
        .filter(|&r| r > 0)
        .collect()
}

/// The attacker's plan in the kept ground battle, which leaves the intensity
/// open.
const OPEN_PLAN: u8 = 4;

/// Where a plan's rounds are in its figures (`MiscParams`).
const ROUNDS: usize = 11;

/// Made-up units and plans by which a battle goes on for a few rounds.
fn ground_rules(rules: &mut moo3_data::rules::GroundRules) {
    use moo3_data::rules::ground::{stat, GroundRow, GroundTable, Intensity, PlanLimits};
    rules.plan_matrix = vec![[100; 23]; 23];
    rules.plan_params = vec![[0; 14]; 46];
    for plan in &mut rules.plan_params {
        plan[ROUNDS] = 1;
    }
    rules.plan_limits = vec![PlanLimits::default(); 46];
    rules.plan_limits[usize::from(OPEN_PLAN)].intensity = Intensity::Either;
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
    rules.tables = vec![GroundTable {
        name: "UnitTypes".into(),
        rows: vec![grunt; 11],
    }];
}

/// Troops of `from` stand on the homeworld of `on`, with some of its own.
fn land(s: &mut GameState, from: EmpireId, on: EmpireId) {
    use moo3_sim::ground::{place_force, GroundForce, Trooper};
    let star = s.empire(on).unwrap().home.unwrap();
    let system = s.galaxy.systems[star.0 as usize].as_mut().unwrap();
    let mut planets = system.planets.iter_mut();
    let planet = planets.find(|p| p.owner == Some(on)).unwrap();
    for (empire, n) in [(on, 12), (from, 14)] {
        let force = GroundForce {
            empire,
            units: vec![Trooper::default(); n],
            breaking: false,
            kind: 0,
            formed: None,
            fought: false,
            name: String::new(),
        };
        place_force(planet, star, force, &mut s.ground);
    }
}

/// Two empires meet, if they have not.
fn meet(s: &mut GameState, a: EmpireId, b: EmpireId) {
    use moo3_sim::diplomacy as d;
    let party = |id| d::Party {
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
    if s.diplomacy.relation(a, b).is_none() {
        let rules = s.races.clone().unwrap();
        let (a, b) = (party(a), party(b));
        d::establish(&mut s.diplomacy, &rules.diplomacy, &a, &b, 1);
    }
}

/// The first empire's fleet is at the home of the second, which has no ships, in a
/// holy war. A third's is there too, at peace with the second, and the first two
/// fleets hold their positions: no combat. The missions are ordered, for the computer
/// that shares the first turn sets its own border policies.
fn no_combat(s: &mut GameState, [winner, owner, third]: [EmpireId; 3]) {
    use moo3_sim::diplomacy::{Stance, DEFENSIVE_FRONT, HOLY_WAR_FRONT};
    let rules = fleets(&start()).fleet.unwrap();
    let home = s.empire(owner).unwrap().home.unwrap();
    // Nobody else has any: their colony ships could not settle by these designs.
    for ship in &mut s.fleets.ships {
        ship.gone = ![winner, third].contains(&ship.owner);
    }
    for d in s.empires.iter_mut().flat_map(|e| &mut e.designs) {
        d.combat.mounts = vec![gun()];
        d.combat.defenses.hull = Fixed::from_int(60);
        d.bombard = Fixed::from_int(5);
    }
    for id in [winner, third] {
        let e = s.empires.iter().find(|e| e.id == id).unwrap();
        if !s.fleets.task_forces.iter().any(|t| t.owner == id) {
            moo3_sim::fleet::form_starting_task_forces(&rules, &mut s.fleets, e);
        }
        for t in s.fleets.task_forces.iter_mut().filter(|t| t.owner == id) {
            (t.star, t.colonize) = (home, None);
        }
        for ship in s.fleets.ships.iter_mut().filter(|x| x.owner == id) {
            if ship.task_force.is_some() {
                ship.star = home;
            }
        }
    }
    for (a, b, stance, front) in [
        (winner, owner, Stance::War, HOLY_WAR_FRONT),
        (winner, third, Stance::War, DEFENSIVE_FRONT),
        (owner, third, Stance::EnforcedPeace, DEFENSIVE_FRONT),
    ] {
        meet(s, a, b);
        let r = s.diplomacy.relation_mut(a, b).unwrap();
        (r.stance, r.contact) = (stance, 1);
        for side in &mut r.sides {
            side.border_policy = front;
        }
    }
    let order = |by, against, mission| moo3_sim::battle_orders::Chosen {
        by,
        star: home,
        against,
        mission,
    };
    use moo3_sim::battle_missions::{ASSAULT, HOLD};
    s.fleets.battle_orders.missions = vec![
        order(winner, owner, ASSAULT),
        order(winner, third, HOLD),
        order(third, winner, HOLD),
    ];
}

/// The gun of every design in the games with battles.
fn gun() -> moo3_sim::combat::Weapon {
    moo3_sim::combat::Weapon {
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
    }
}

/// The first of two empires pays the other `amount` a turn. Both have a seat in
/// the senate, which keeps them in contact; without it nothing is paid.
fn tribute(s: &mut GameState, (from, to): (EmpireId, EmpireId), amount: i64) {
    use moo3_sim::diplomacy as d;
    meet(s, from, to);
    let mut m = d::Message::new(d::PAY_TRIBUTE, from, to, 3, true);
    m.status = d::status::DONE;
    m.tribute = amount;
    let r = s.diplomacy.relation_mut(from, to).unwrap();
    r.contact = 1;
    r.pronouncements.push(m);
}

/// The game played by this build.
fn played() -> SaveGame {
    played_from(start())
}

fn played_from(start: StartGame) -> SaveGame {
    let mut save = SaveGame::new([1; 32], [2; 32], start);
    let mut state = first(&save.start);
    let me = state.empires[1].id;
    for turn in 0..TURNS {
        let mut orders = Vec::new();
        // An auto-run: the computer has the empire on these turns, handed
        // over as the turn before them and the last of them end.
        let computers = 10..13;
        let hands = [
            (computers.start - 1, Controller::Ai),
            (computers.end - 1, Controller::Human),
        ];
        for (_, controller) in hands.into_iter().filter(|h| h.0 == turn) {
            let mut b = CommandBuffer::new(Issuer::System, state.turn);
            b.push(Command::HandOver {
                empire: me,
                controller,
            });
            orders.push(b);
        }
        // A network player who left for a turn is back.
        let gone = 24;
        let seat = [(gone, Controller::Ai), (gone + 1, Controller::Human)];
        for (_, to) in seat.into_iter().filter(|s| s.0 == turn) {
            let mut b = CommandBuffer::new(Issuer::System, state.turn);
            b.push(Command::SetController {
                empire: me,
                controller: to,
            });
            orders.push(b);
        }
        // The auto-run the game begins with, and one more, as they are since
        // protocol 90: the computer's orders come first on two turns that the
        // player ends, and it plays the turns between.
        let shared = [
            (0, Controller::Ai),
            (2, Controller::Human),
            (28, Controller::Ai),
            (29, Controller::Human),
        ];
        if turn == shared[2].0 - 1 {
            let mut b = CommandBuffer::new(Issuer::System, state.turn);
            b.push(Command::HandOver {
                empire: me,
                controller: Controller::Ai,
            });
            orders.push(b);
        }
        for (_, controller) in shared.into_iter().filter(|s| s.0 == turn) {
            let mut b = CommandBuffer::new(Issuer::System, state.turn);
            b.push(Command::ShareTurn {
                empire: me,
                controller,
            });
            orders.push(b);
        }
        if !computers.contains(&turn) && turn != gone && turn != 1 {
            let mut b = CommandBuffer::new(Issuer::Empire(me), state.turn);
            // Another auto-run would have been stopped here.
            if turn == 20 {
                b.push(Command::EndDuties);
            }
            b.push(Command::SetName {
                name: format!("Name {turn}"),
            });
            // The battle for the other's homeworld, if there is one.
            if turn == 0 && !state.ground.sieges.is_empty() {
                let (star, orbit) = (state.ground.sieges[0].star, state.ground.sieges[0].orbit);
                let plan = OPEN_PLAN;
                b.push(Command::GroundPlan { star, orbit, plan });
                let high = true;
                b.push(Command::GroundIntensity { star, orbit, high });
            }
            if turn == 0 {
                b.commands.extend(leave_hole(&state, me));
            }
            // Taxes and spending set by hand, which hold the viceroy a while.
            if turn == 2 {
                let home = state.empires[1].home.unwrap();
                let system = state.galaxy.systems[home.0 as usize].as_ref().unwrap();
                let p = system.planets.iter().find(|p| p.owner == Some(me)).unwrap();
                let (star, orbit) = (home, p.orbit);
                b.push(Command::SetPlanetTax {
                    star,
                    orbit,
                    rate: 300,
                });
                b.push(Command::SetSpendingShare {
                    star,
                    orbit,
                    category: 1,
                    share: 600,
                });
                b.push(Command::PushSpendingShare {
                    star,
                    orbit,
                    category: 5,
                    share: 100,
                });
            }
            orders.push(b);
        }
        let report = state.advance(&orders);
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        save.record(&orders, report.hash.full);
    }
    save.notes = vec![(1, true), (2, false)];
    let mut waiting = CommandBuffer::new(Issuer::Empire(me), state.turn);
    waiting.push(Command::SetName {
        name: "Waiting".into(),
    });
    save.waiting = Some(waiting);
    save
}

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/saves")
}

#[test]
#[ignore = "writes the save this build leaves for later ones"]
fn write_a_save() {
    std::fs::create_dir_all(folder()).unwrap();
    for (end, start) in [("", start()), ("-v13", start_v13())] {
        let path = folder().join(format!("rules-{PROTOCOL}{end}.moo3save"));
        std::fs::write(path, played_from(start).encode()).unwrap();
    }
}

/// Every kept save loads, whichever build wrote it.
#[test]
fn saves_of_earlier_builds_load() {
    // The saves share their few starts, and each tries many.
    let made = std::sync::Mutex::new(Vec::<(StartGame, moo3_sim::PastRules, GameState)>::new());
    let begun = |s: &StartGame, past| {
        let mut made = made.lock().unwrap();
        let at = made.iter().position(|m| m.0 == *s && m.1 == past);
        let at = at.unwrap_or_else(|| {
            made.push((s.clone(), past, first_by(s, past)));
            made.len() - 1
        });
        made[at].2.clone()
    };
    let files = std::fs::read_dir(folder()).unwrap();
    let mut paths: Vec<PathBuf> = files.map(|f| f.unwrap().path()).collect();
    paths.retain(|p| p.extension().is_some_and(|e| e == "moo3save"));
    assert!(paths.len() >= 2, "{} saves", paths.len());
    let wrong = at_once(&paths, |path| {
        let name = path.display();
        let save = SaveGame::decode(&std::fs::read(path).unwrap());
        let save = save.unwrap_or_else(|e| panic!("{name}: {e}"));
        let start = |past| Ok(begun(&save.start, past));
        match save.replay_started(start, &|_, _| {}) {
            Ok((state, _)) if state.turn == TURNS => None,
            Ok((state, _)) => Some(format!("{name}: turn {}", state.turn)),
            Err(e) => Some(format!("{name}: {e}")),
        }
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

const CHANGED: &str = "the turn's rules or the save's layout changed: see \
    \"When a rule changes\" in docs/decisions/save-format.md";

/// A game begun from one of the original's saves by a build that dropped the
/// person's kept orders, or the picks of a changed race, loads from the start
/// that build made.
#[test]
fn a_game_begun_without_the_originals_kept_orders_loads() {
    let kept = moo3_sim::government::KeptOrder {
        star: StarId(0),
        orbit: 1,
        category: None,
        value: 250,
        weight: Fixed::from_int(8),
        turns: 6,
    };
    let start = |past: moo3_sim::PastRules| {
        let mut state = first(&start_with(false));
        if !past.before_kept_orders {
            state.empires[1].kept_orders = vec![kept.clone()];
        }
        if !past.before_seen_stances {
            state.empires[1].treasury += 1;
        }
        if !past.loads_without_effects {
            state.empires[1].maintenance += 6;
        }
        if !past.loads_without_picks {
            state.empires[1].treasury += 20;
        }
        if !past.loads_ruins_by_slot {
            state.empires[1].treasury += 300;
        }
        if !past.loads_destroyed_buildings {
            state.empires[1].treasury += 4000;
        }
        if !past.loads_without_items {
            state.empires[1].treasury += 50_000;
        }
        Ok(state)
    };
    let all = moo3_sim::PastRules::ALL;
    let before = all.into_iter().find(|p| p.before_kept_orders).unwrap();
    let today = moo3_sim::PastRules::default();
    let seen = all.into_iter().find(|p| p.before_seen_stances).unwrap();
    let bare = all.into_iter().find(|p| p.loads_without_effects).unwrap();
    assert!(!bare.before_seen_stances);
    let plain = all.into_iter().find(|p| p.loads_without_picks).unwrap();
    assert!(!plain.loads_without_effects);
    let by_slot = all.into_iter().find(|p| p.loads_ruins_by_slot).unwrap();
    assert!(!by_slot.loads_without_picks);
    let ruined = all
        .into_iter()
        .find(|p| p.loads_destroyed_buildings)
        .unwrap();
    assert!(!ruined.loads_ruins_by_slot);
    let bare_words = all.into_iter().find(|p| p.loads_without_items).unwrap();
    assert!(!bare_words.loads_destroyed_buildings);
    for past in [
        today, bare_words, ruined, by_slot, plain, bare, seen, before,
    ] {
        let mut state = start(past).unwrap();
        let mut save = SaveGame::new([1; 32], [2; 32], start_with(false));
        save.original = Some(Vec::new());
        for _ in 0..3 {
            let report = state.advance_by(&[], past);
            save.record(&[], report.hash.full);
        }
        let (mut loaded, _) = save.replay_started(start, &|_, _| {}).unwrap();
        // The newest rules that fit are taken, which may name the peoples
        // otherwise until the next turn.
        assert_eq!(loaded.state_hash(), state.state_hash(), "{past:?}");
        loaded.advance(&[]);
        state.advance(&[]);
        assert_eq!(loaded, state, "{past:?}");
        // A damaged one still stops.
        save.turns[1].hash ^= 1;
        assert!(save.replay_started(start, &|_, _| {}).is_err());
    }
}

/// A new game begun on a build that made its start otherwise, with the
/// people's ships in task forces from the first, loads from that start.
#[test]
fn a_game_begun_with_task_forces_formed_loads() {
    let start = |past: moo3_sim::PastRules| {
        let mut state = first(&start_with(false));
        if past.starts_in_task_forces {
            state.empires[1].maintenance += 6;
        }
        Ok(state)
    };
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.starts_in_task_forces).unwrap();
    let mut state = start(before).unwrap();
    let mut save = SaveGame::new([1; 32], [2; 32], start_with(false));
    for _ in 0..3 {
        let report = state.advance_by(&[], before);
        save.record(&[], report.hash.full);
    }
    assert!(save.replay(first).is_err(), "today's start is another");
    let (loaded, _) = save.replay_started(start, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
    // A damaged one still stops.
    save.turns[1].hash ^= 1;
    assert!(save.replay_started(start, &|_, _| {}).is_err());
}

/// An auto-run game begun on a build that gave the player's empire what
/// computer players get for the difficulty loads from that start.
#[test]
fn an_auto_run_game_with_the_computers_bonus_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.auto_run_gets_bonus).unwrap();
    assert!(!before.cuts_star_specials);
    let begun = |auto_run, past| first_by(&start_with(auto_run), past);
    assert!(begun(true, Default::default()).empires[1].auto_run);
    assert!(!begun(true, before).empires[1].auto_run);
    // Without auto-run that rule alone changes nothing.
    let mut after = before;
    after.auto_run_gets_bonus = false;
    assert_eq!(begun(false, after), begun(false, before));
    let mut state = begun(true, before);
    let mut save = SaveGame::new([1; 32], [2; 32], start());
    for _ in 0..3 {
        let report = state.advance_by(&[], before);
        save.record(&[], report.hash.full);
    }
    assert!(save.replay(first).is_err(), "today's start is another");
    let again = |past| Ok(first_by(&save.start, past));
    let (loaded, _) = save.replay_started(again, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
}

/// A new game begun on a build that left its homeworlds unstaffed until their
/// first turn loads from that start, by the newest rules that had it.
#[test]
fn a_game_begun_with_unstaffed_homeworlds_loads() {
    let start = |past: moo3_sim::PastRules| {
        let mut state = first(&start_with(false));
        if past.starts_unstaffed {
            state.empires[1].maintenance += 6;
        }
        Ok(state)
    };
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.starts_unstaffed).unwrap();
    assert!(!before.starts_in_task_forces);
    let mut state = start(before).unwrap();
    let mut save = SaveGame::new([1; 32], [2; 32], start_with(false));
    for _ in 0..3 {
        let report = state.advance_by(&[], before);
        save.record(&[], report.hash.full);
    }
    assert!(save.replay(first).is_err(), "today's start is another");
    let (loaded, _) = save.replay_started(start, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
}

/// This build plays and writes the kept save of its own [`PROTOCOL`]
/// exactly. When it does not, saves and network games of the build before
/// would break without a word.
#[test]
fn a_changed_rule_or_layout_raises_the_protocol() {
    for (end, start) in [("", start()), ("-v13", start_v13())] {
        let path = folder().join(format!("rules-{PROTOCOL}{end}.moo3save"));
        let kept =
            std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}: {CHANGED}", path.display()));
        let (now, then) = (played_from(start), SaveGame::decode(&kept).expect(CHANGED));
        if !end.is_empty() {
            let last = now.replay(first).unwrap();
            assert_eq!(last.tributes().len(), 2, "what 1.3 changes comes up");
            assert_eq!(claims(&last), 0, "an empire settled over has nothing left");
            let mut early = first(&now.start);
            early.advance(&now.turns[0].orders);
            let ours = ratings(&early, early.empires[1].id);
            assert_eq!(ours, [4, 4], "the race's own 2 and its pick's");
            let out = &early.antarans.expeditions;
            assert_eq!(
                out.iter().map(|x| x.phase).collect::<Vec<_>>(),
                [moo3_sim::antarans::phase::DESTINATION],
                "the expedition has arrived"
            );
            let count = first(&now.start).empires.len();
            assert_eq!(early.empires.len(), count + 1, "a planet breaks away");
            assert_eq!(given(&early), 1, "with what its technology gives");
            let (left, ..) = carried(&early, early.empires[3].id);
            assert_eq!(left, 4, "two of its six carriers pay for it");
            let mut all = moo3_sim::PastRules::ALL.into_iter();
            let past = all.find(|p| p.full_areas_idle).unwrap();
            let mut plain = first(&now.start);
            plain.advance_by(&now.turns[0].orders, past);
            let of = early.empires[4].id;
            let worths = (worth(&mut early, of), worth(&mut plain, of));
            assert!(worths.0 > worths.1, "full areas count: {worths:?}");
            let spies = early.empires[3].id;
            let grudges = [&early, &plain].map(|s| grudge(s, of, spies));
            assert!(grudges[0] < grudges[1], "a scandal counts: {grudges:?}");
            let line = &early.spies.office(spies).unwrap().queue;
            assert_eq!(line[0].unwrap().paid, Some(75), "what was paid is kept");
            let asks = |s: &GameState| {
                let (a, b) = (s.empires[3].id, s.empires[4].id);
                s.diplomacy.relation(a, b).unwrap().relation
            };
            assert!(asks(&early) + 20 < asks(&plain), "a demand sours them");
            let refused = Some(moo3_sim::diplomacy::status::REFUSED);
            let pact = (1..5).any(|n| {
                let mut s = first(&now.start);
                now.turns[..n]
                    .iter()
                    .for_each(|t| drop(s.advance(&t.orders)));
                pact_answer(&s) == refused
            });
            assert!(pact, "with nothing to ask for besides, a pact is refused");
            let mut s = first(&now.start);
            let taken = now.turns[..4].iter().any(|t| {
                s.advance(&t.orders);
                gift_taken(&s)
            });
            assert!(taken, "a computer accepts a gift");
            assert_eq!(embargoed(&early), Fixed::ONE.div_int(10), "counted once");
            // The first turn's battle goes by the intensity ordered.
            let fought = |wanted: bool| {
                let mut orders = now.turns[0].orders.clone();
                let mut all = orders.iter_mut().flat_map(|b| &mut b.commands);
                let order = all.find_map(|c| match c {
                    Command::GroundIntensity { high, .. } => Some(high),
                    _ => None,
                });
                *order.unwrap() = wanted;
                first(&now.start).advance(&orders).hash.full
            };
            assert_eq!(fought(true), now.turns[0].hash);
            assert_ne!(fought(false), now.turns[0].hash);
        }
        let turns = now.turns.iter().zip(&then.turns);
        for (turn, (a, b)) in turns.enumerate() {
            assert_eq!(a.hash, b.hash, "turn {}{end}: {CHANGED}", turn + 1);
        }
        // The kept one may have been written before a save told its rules.
        let now = SaveGame {
            build: kept[10..42].try_into().unwrap(),
            ..now
        };
        assert!(now.encode() == kept, "{end}: {CHANGED}");
    }
}

/// A game of version 1.3 begun before its laws had effects loads, and goes on
/// with them; the same game of the original's never has any.
#[test]
fn a_1_3_game_of_before_the_laws_acted_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.laws_do_nothing).unwrap();
    let begun = first(&start_v13());
    let mut state = begun.clone();
    let mut save = SaveGame::new([1; 32], [2; 32], start_v13());
    for _ in 0..3 {
        let report = state.advance_by(&[], before);
        save.record(&[], report.hash.full);
    }
    let mut today = begun.clone();
    for t in &save.turns {
        assert_ne!(today.advance(&[]).hash.full, t.hash);
    }
    let loaded = save.replay(|_| begun.clone()).unwrap();
    assert_eq!(loaded, state);
    let mut original = begun;
    original.edition = Edition::Original;
    let mut old = original.clone();
    // Its full areas counted in the original's games too by then, a planet's
    // value was worked out anew and its tribute added up.
    let before = moo3_sim::PastRules {
        full_areas_add_worth: false,
        worth_anew: false,
        tribute_never_cleared: false,
        ..before
    };
    for _ in 0..5 {
        let (a, b) = (original.advance(&[]), old.advance_by(&[], before));
        assert_eq!(a.hash, b.hash);
    }
}

/// A game of 1.3 begun before its tribute was paid once a turn loads, and goes on by
/// today's rule.
#[test]
fn a_game_of_1_3_with_tribute_adding_up_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.tribute_adds_up).unwrap();
    let start = start_v13();
    let begun = |past| Ok(first_by(&start, past));
    let mut state = first_by(&start, before);
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    for _ in 0..4 {
        let report = state.advance_by(&[], before);
        save.record(&[], report.hash.full);
    }
    let mut today = first(&start);
    let same = |t: &moo3_net::SavedTurn| today.advance(&[]).hash.full == t.hash;
    assert!(!save.turns.iter().all(same), "today's rule is another");
    let (mut loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
    let payer = state.empires[2].id;
    let item = loaded.tribute_item(loaded.empire(payer).unwrap());
    assert_eq!(item, 7, "not the total");
    for _ in 0..2 {
        let report = loaded.advance(&[]);
        save.record(&[], report.hash.full);
    }
    let (again, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert_eq!(again, loaded);
}

/// The kept game of version 1.3 has a planet won beside a battle called off,
/// which is attacked from orbit since protocol 149; begun before, it loads.
#[test]
fn a_game_of_1_3_with_battles_called_off_counting_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.called_off_counts_as_lost).unwrap();
    let start = start_v13();
    let begun = |past| Ok(first_by(&start, past));
    let me = first(&start).empires[1].id;
    // As the kept game's first turn, which the player shares with the computer.
    let share = |turn| {
        let mut b = CommandBuffer::new(Issuer::System, turn);
        b.push(Command::ShareTurn {
            empire: me,
            controller: Controller::Ai,
        });
        vec![b]
    };
    let mut today = first(&start);
    let report = today.advance(&share(0));
    let off = report.battles.iter().filter(|b| b.called_off).count();
    assert!(
        off > 0 && !report.attacks.is_empty(),
        "{:?}",
        report.battles
    );
    let mut state = first_by(&start, before);
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    let old = state.advance_by(&share(0), before);
    assert!(old.attacks.is_empty());
    assert_ne!(old.hash.full, report.hash.full);
    save.record(&share(0), old.hash.full);
    let (loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
}

/// A game of 1.3 begun before its races' ground combat picks counted loads: the
/// units raised then keep their rating.
#[test]
fn a_game_of_1_3_with_ground_picks_doing_nothing_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.ground_picks_do_nothing).unwrap();
    let start = start_v13();
    let begun = |past| Ok(first_by(&start, past));
    let (mut today, mut state) = (first(&start), first_by(&start, before));
    let me = state.empires[1].id;
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    for turn in 0..4 {
        let report = state.advance_by(&[], before);
        if turn == 0 {
            assert_ne!(today.advance(&[]).hash.full, report.hash.full);
            assert_eq!(
                (ratings(&state, me), ratings(&today, me)),
                (vec![2; 2], vec![4; 2])
            );
        }
        save.record(&[], report.hash.full);
    }
    let (loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
}

/// A game of 1.3 begun before expeditions from a black hole arrived loads: the one
/// sent then stays lost.
#[test]
fn a_game_of_1_3_with_a_lost_expedition_loads() {
    use moo3_sim::antarans::phase::{DESTINATION, TRAVEL};
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.expeditions_may_start_at_zero).unwrap();
    let start = start_v13();
    let begun = |past| Ok(first_by(&start, past));
    let (mut today, mut state) = (first(&start), first_by(&start, before));
    let me = state.empires[1].id;
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    let phase = |s: &GameState| s.antarans.expeditions[0].phase;
    for turn in 0..4 {
        let mut orders = Vec::new();
        if turn == 0 {
            // The game begins under auto-run, and the person ends this turn.
            let mut share = CommandBuffer::new(Issuer::System, state.turn);
            share.push(Command::ShareTurn {
                empire: me,
                controller: Controller::Ai,
            });
            let mut b = CommandBuffer::new(Issuer::Empire(me), state.turn);
            b.push(leave_hole(&state, me).unwrap());
            orders = vec![share, b];
        }
        let report = state.advance_by(&orders, before);
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        if turn == 0 {
            assert_ne!(today.advance(&orders).hash.full, report.hash.full);
            assert_eq!((phase(&state), phase(&today)), (TRAVEL, DESTINATION));
        }
        save.record(&orders, report.hash.full);
    }
    assert_eq!(phase(&state), TRAVEL);
    let (loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
}

/// A game of 1.3 begun before an empire that breaks away had the effects of its
/// technologies loads: the one founded then stays without.
#[test]
fn a_game_of_1_3_with_a_breakaway_without_effects_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.breakaways_lack_effects).unwrap();
    let start = start_v13();
    let begun = |past| Ok(first_by(&start, past));
    let (mut today, mut state) = (first(&start), first_by(&start, before));
    let count = state.empires.len();
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    for turn in 0..4 {
        let report = state.advance_by(&[], before);
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        if turn == 0 {
            assert_ne!(today.advance(&[]).hash.full, report.hash.full);
            assert_eq!(
                (state.empires.len(), today.empires.len()),
                (count + 1, count + 1)
            );
            assert_eq!((given(&state), given(&today)), (0, 1));
        }
        save.record(&[], report.hash.full);
    }
    assert_eq!(given(&state), 0);
    let (loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
}

/// A game of 1.3 begun before an empire scrapped only what it could not pay for
/// loads: what it scrapped then stays scrapped.
#[test]
fn a_game_of_1_3_with_too_much_scrapped_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.force_cuts_overshoot).unwrap();
    let start = start_v13();
    let begun = |past| Ok(first_by(&start, past));
    let (mut today, mut state) = (first(&start), first_by(&start, before));
    let poor = state.empires[3].id;
    let had = carried(&state, poor);
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    for turn in 0..4 {
        let report = state.advance_by(&[], before);
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        if turn == 0 {
            assert_ne!(today.advance(&[]).hash.full, report.hash.full);
            let (then, now) = (carried(&state, poor), carried(&today, poor));
            assert!(then.0 < now.0 && now.0 < had.0, "{had:?} {then:?} {now:?}");
            assert!(then.1 + then.2 < had.1, "{then:?}");
            assert_eq!(now.1 + now.2, had.1, "no unit aboard is lost now");
        }
        save.record(&[], report.hash.full);
    }
    let (loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
}

/// A game of the original's begun before the troops of an empire that breaks away
/// started with the lowest equipment loads: those of the one founded then keep
/// what it knows.
#[test]
fn a_game_with_a_fully_equipped_breakaway_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.breakaways_fully_equipped).unwrap();
    let start = start();
    // The technology it knows gives a weapon as well.
    let begun = |past| {
        let mut s = first_by(&start, past);
        let races = Arc::make_mut(s.races.as_mut().unwrap());
        let mut apps = races.research.applications.iter_mut();
        apps.find(|a| !a.effects.is_empty()).unwrap().gear.weapon = 2;
        let last = s.empires.last().unwrap().id;
        rebel(&mut s, last);
        s
    };
    let weapon = |s: &GameState| {
        let gear = moo3_sim::ground::equipment(s);
        gear.last().unwrap().1.weapon
    };
    let (mut today, mut state) = (begun(Default::default()), begun(before));
    let count = state.empires.len();
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    for turn in 0..4 {
        let report = state.advance_by(&[], before);
        assert!(report.rejected.is_empty(), "{:?}", report.rejected);
        if turn == 0 {
            assert_ne!(today.advance(&[]).hash.full, report.hash.full);
            let now = (state.empires.len(), today.empires.len());
            assert_eq!(now, (count + 1, count + 1));
            assert_eq!((weapon(&state), weapon(&today)), (2, 0));
        }
        save.record(&[], report.hash.full);
    }
    assert_eq!(weapon(&state), 2);
    let (loaded, _) = save.replay_started(|p| Ok(begun(p)), &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
}

/// A game of 1.3 begun before fully built areas counted for what a planet is worth
/// loads, and goes on by today's rule.
#[test]
fn a_game_of_1_3_with_full_areas_idle_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.full_areas_idle).unwrap();
    assert!(!before.full_areas_add_worth);
    let start = start_v13();
    let begun = |past| Ok(first_by(&start, past));
    let (mut today, mut state) = (first(&start), first_by(&start, before));
    let of = state.empires[4].id;
    let areas = 2 * capital(&mut state, of).body.regions.len() as u32;
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    for turn in 0..4 {
        let report = state.advance_by(&[], before);
        if turn == 0 {
            assert_ne!(today.advance(&[]).hash.full, report.hash.full);
            assert_eq!(worth(&mut today, of), worth(&mut state, of) + areas);
        }
        save.record(&[], report.hash.full);
    }
    let (mut loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
    let mut old = loaded.clone();
    loaded.advance(&[]);
    old.advance_by(&[], before);
    assert!(worth(&mut loaded, of) > worth(&mut old, of));
}

/// A game of 1.3 begun before the weapons of a ground battle angered anyone loads.
#[test]
fn a_game_of_1_3_with_weapons_angering_nobody_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.weapons_anger_nobody).unwrap();
    let start = start_v13();
    let begun = |past| Ok(first_by(&start, past));
    let (mut today, mut state) = (first(&start), first_by(&start, before));
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    for turn in 0..4 {
        let report = state.advance_by(&[], before);
        if turn == 0 {
            let used = report.ground.iter().flat_map(|g| g.special);
            assert!(
                used.into_iter().any(|w| w[0]),
                "a side draws nuclear weapons"
            );
            assert_ne!(today.advance(&[]).hash.full, report.hash.full);
        }
        save.record(&[], report.hash.full);
    }
    let (loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
}

/// Games begun while the turn rules worked a planet's value out anew load, turn
/// for turn by that rule, which is not today's.
#[test]
fn games_with_values_worked_out_anew_load() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.worth_anew).unwrap();
    for start in [start(), start_v13()] {
        let begun = |past| Ok(first_by(&start, past));
        let (mut today, mut state) = (first(&start), first_by(&start, before));
        let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
        let mut same = true;
        for _ in 0..12 {
            let report = state.advance_by(&[], before);
            same &= today.advance(&[]).hash.full == report.hash.full;
            save.record(&[], report.hash.full);
        }
        assert!(!same, "the rule comes up");
        let (loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
        assert_eq!(loaded, state);
    }
}

/// A game of 1.3 begun before its empires weighed what they trade loads, and goes
/// on by today's rule.
#[test]
fn a_game_of_1_3_with_trades_unweighed_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.trades_unweighed).unwrap();
    let start = start_v13();
    let begun = |past| Ok(first_by(&start, past));
    let (mut today, mut state) = (first(&start), first_by(&start, before));
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    for turn in 0..4 {
        let report = state.advance_by(&[], before);
        if turn == 0 {
            assert_ne!(today.advance(&[]).hash.full, report.hash.full);
        }
        save.record(&[], report.hash.full);
    }
    let (mut loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
    // The same demand once more sours them this time.
    let (a, b) = (loaded.empires[3].id, loaded.empires[4].id);
    demand(&mut loaded, (a, b));
    let mut old = loaded.clone();
    loaded.advance(&[]);
    old.advance_by(&[], before);
    let of = |s: &GameState| s.diplomacy.relation(a, b).unwrap().relation;
    assert!(of(&loaded) + 20 < of(&old));
}

/// A game of 1.3 in which a close friend sold a planet for less than its worth loads
/// with the planet sold, and the same offer is not taken by today's rule.
#[test]
fn a_game_of_1_3_with_planets_sold_cheaply_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.planets_sold_cheaply).unwrap();
    assert!(!before.trades_unweighed);
    let start = start_v13();
    let begun = |past| Ok(first_by(&start, past));
    let (mut today, mut state) = (first(&start), first_by(&start, before));
    let (buys, sells) = (state.empires[2].id, state.empires[3].id);
    let inbox = &state.diplomacy.relation(buys, sells).unwrap().side(sells);
    let wanted = inbox.unwrap().inbox[0].items[1][0].goods;
    let owner = |s: &GameState| {
        let moo3_sim::exchange::Goods::Planet { star, orbit } = wanted else {
            panic!("{wanted:?}");
        };
        let system = s.galaxy.systems[star.0 as usize].as_ref().unwrap();
        system
            .planets
            .iter()
            .find(|p| p.orbit == orbit)
            .unwrap()
            .owner
    };
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    for _ in 0..4 {
        let report = state.advance_by(&[], before);
        today.advance(&[]);
        save.record(&[], report.hash.full);
    }
    assert_eq!((owner(&state), owner(&today)), (Some(buys), Some(sells)));
    let (loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
}

/// A game of 1.3 in which an empire that found nothing to ask for gave no answer loads,
/// and by today's rule it refuses.
#[test]
fn a_game_of_1_3_with_silence_for_a_refusal_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.silent_without_counter).unwrap();
    assert!(!before.planets_sold_cheaply);
    let start = start_v13();
    let begun = |past| Ok(first_by(&start, past));
    let (mut today, mut state) = (first(&start), first_by(&start, before));
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    let mut told = Vec::new();
    for _ in 0..4 {
        let report = state.advance_by(&[], before);
        let now = today.advance(&[]);
        told.push((
            pact_answer(&state),
            pact_answer(&today),
            now.hash.full == report.hash.full,
        ));
        save.record(&[], report.hash.full);
    }
    let refused = Some(moo3_sim::diplomacy::status::REFUSED);
    assert!(told.iter().any(|t| t.1 == refused), "{told:?}");
    assert!(told.iter().all(|t| t.0 != refused), "{told:?}");
    assert!(told.iter().any(|t| !t.2), "{told:?}");
    let (loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
}

/// A game of 1.3 in which an embargo raised from sanctions counted twice loads, and by
/// today's rule it counts once.
#[test]
fn a_game_of_1_3_with_an_embargo_counted_twice_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.sanctions_spare_trade).unwrap();
    assert!(!before.silent_without_counter);
    let start = start_v13();
    let begun = |past| Ok(first_by(&start, past));
    let (mut today, mut state) = (first(&start), first_by(&start, before));
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    for _ in 0..3 {
        let report = state.advance_by(&[], before);
        let now = today.advance(&[]);
        assert!(embargoed(&state) < embargoed(&today));
        assert_ne!(now.hash.full, report.hash.full);
        save.record(&[], report.hash.full);
    }
    let (loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
}

/// A game of 1.3 whose powers counted people over and over loads, from its start on, and
/// goes on by today's rule.
#[test]
fn a_game_of_1_3_with_powers_counted_over_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.counts_repeat).unwrap();
    assert!(!before.battles_weighed_wrongly && !before.gifts_moved_unasked);
    let start = start_v13();
    let begun = |past| Ok(first_by(&start, past));
    let (mut today, mut state) = (first(&start), first_by(&start, before));
    assert_ne!(today.events.power, state.events.power);
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    for _ in 0..3 {
        let report = state.advance_by(&[], before);
        assert_ne!(today.advance(&[]).hash.full, report.hash.full);
        save.record(&[], report.hash.full);
    }
    let (mut loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert!(loaded == state, "loaded by the past rule");
    let report = loaded.advance(&[]);
    save.record(&[], report.hash.full);
    state.advance_by(&[], before);
    assert_ne!(loaded.events.power, state.events.power);
    let (again, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert!(again == loaded, "loaded with a turn of each");
}

/// A game of 1.3 in which an order for migrants started the count of the colony ships
/// over loads, and goes on by today's rule.
#[test]
fn a_game_of_1_3_with_settlers_miscounted_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.settlers_miscounted).unwrap();
    assert!(!before.counts_repeat && !before.battles_weighed_wrongly);
    let start = start_v13();
    // Too few of my people for a colony live on a planet nobody owns.
    let few = |past| {
        let mut s = first_by(&start, past);
        let me = s.empires[1].id;
        let systems = s.galaxy.systems.iter_mut().enumerate();
        let mut all = systems.flat_map(|(i, s)| {
            let planets = s.iter_mut().flat_map(|s| &mut s.planets);
            planets.map(move |p| (StarId(i as u32), p))
        });
        let empty = |p: &moo3_sim::system::Planet| {
            let mut regions = p.body.regions.iter();
            p.owner.is_none() && p.body.regions.len() > 1 && regions.all(|r| r.holder.is_none())
        };
        let (star, p) = all.find(|(_, p)| empty(p)).unwrap();
        let r = &mut p.body.regions[0];
        (r.holder, r.population) = (Some(me), Fixed::ONE.div_int(2));
        let orbit = p.orbit;
        (s, star, orbit)
    };
    let begun = |past| Ok(few(past).0);
    let (mut state, star, orbit) = few(before);
    let mut today = few(moo3_sim::PastRules::default()).0;
    let empire = state.empires[1].id;
    // The game begins under auto-run.
    let mut shared = CommandBuffer::new(Issuer::System, state.turn);
    let controller = Controller::Human;
    shared.push(Command::ShareTurn { empire, controller });
    let mut mine = CommandBuffer::new(Issuer::Empire(empire), state.turn);
    let on = true;
    mine.push(Command::SetColonyTarget { star, orbit, on });
    mine.push(Command::SetMigrationTarget { star, orbit, on });
    let orders = [shared, mine];
    let report = state.advance_by(&orders, before);
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    today.advance(&orders);
    let sent = [&state, &today].map(|s| s.empires[1].colony_targets[0].sent);
    // A ship goes there as the next turn opens; only 1.3 counts the people as well.
    assert!(sent[0] + 40 < sent[1], "{sent:?}");
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    save.record(&orders, report.hash.full);
    let (mut loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert!(loaded == state, "loaded by the past rule");
    let report = loaded.advance(&[]);
    let counted = loaded.empires[1].colony_targets.first().map(|t| t.sent);
    assert!(counted.map_or(true, |n| n >= 40), "{counted:?}");
    save.record(&[], report.hash.full);
    let (again, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert!(again == loaded, "loaded with a turn of each");
}

/// A game of 1.3 in which a gift was handed over whatever the answer loads, and goes
/// on by today's rule.
#[test]
fn a_game_of_1_3_with_gifts_moved_unasked_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.gifts_moved_unasked).unwrap();
    assert!(!before.sanctions_spare_trade);
    let start = start_v13();
    let begun = |past| Ok(first_by(&start, past));
    let (mut today, mut state) = (first(&start), first_by(&start, before));
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    let mut told = Vec::new();
    for _ in 0..4 {
        let report = state.advance_by(&[], before);
        let now = today.advance(&[]);
        let same = now.hash.full == report.hash.full;
        told.push((gift_taken(&state), gift_taken(&today), same));
        save.record(&[], report.hash.full);
    }
    assert!(
        told.iter().any(|t| t.1) && told.iter().any(|t| !t.2),
        "{told:?}"
    );
    assert!(!told.iter().any(|t| t.0), "{told:?}");
    let (loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
}

/// A game of 1.3 begun before spy missions and scandals counted loads, with the
/// recruits it trained then, and goes on by today's rule.
#[test]
fn a_game_of_1_3_with_spies_falling_short_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.spies_fall_short).unwrap();
    let start = start_v13();
    let begun = |past| Ok(first_by(&start, past));
    let (mut today, mut state) = (first(&start), first_by(&start, before));
    let (spies, target) = (state.empires[3].id, state.empires[4].id);
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    for turn in 0..3 {
        let report = state.advance_by(&[], before);
        if turn == 0 {
            assert_ne!(today.advance(&[]).hash.full, report.hash.full);
            let now = grudge(&today, target, spies);
            assert_eq!(now, grudge(&state, target, spies) - 5);
        }
        save.record(&[], report.hash.full);
    }
    let paid = |s: &GameState| s.spies.office(spies).unwrap().queue[0].unwrap().paid;
    let (mut loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
    assert_eq!(paid(&loaded), None);
    assert_eq!(paid(&today), Some(75));
    let mut old = loaded.clone();
    for _ in 0..3 {
        let report = loaded.advance(&[]);
        save.record(&[], report.hash.full);
        old.advance_by(&[], before);
    }
    assert!(grudge(&loaded, target, spies) < grudge(&old, target, spies));
    let (again, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert_eq!(again, loaded);
}

/// A game of the original's begun while tribute added up loads, and goes on by
/// today's rule: the turn after next costs the payer one turn's tribute.
#[test]
fn a_game_with_tribute_never_cleared_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.tribute_never_cleared).unwrap();
    let start = start();
    let begun = |past| {
        let mut s = first_by(&start, past);
        // Those with a seat in the senate stay in contact.
        let ids = [s.empires[1].id, s.empires[2].id];
        for id in ids {
            s.senate.seats[id.0 as usize] = moo3_sim::senate::seat::MEMBER;
        }
        tribute(&mut s, (ids[0], ids[1]), 40);
        s
    };
    let (mut today, mut state) = (begun(Default::default()), begun(before));
    let of = |s: &GameState| (s.empires[1].tribute_paid, s.empires[2].tribute_received);
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    for turn in 1..=4 {
        let report = state.advance_by(&[], before);
        let now = today.advance(&[]);
        assert_eq!((of(&state), of(&today)), ((40 * turn, 40 * turn), (40, 40)));
        assert_eq!(now.hash.full == report.hash.full, turn == 1, "turn {turn}");
        save.record(&[], report.hash.full);
    }
    let (mut loaded, _) = save
        .replay_started(|past| Ok(begun(past)), &|_, _| {})
        .unwrap();
    assert_eq!(loaded, state);
    loaded.advance(&[]);
    assert_eq!(of(&loaded), (40, 40));
}

/// How many old claims there are at all stars.
fn claims(s: &GameState) -> usize {
    let systems = s.galaxy.systems.iter().flatten();
    systems.map(|x| x.old_claims.len()).sum()
}

/// A game of 1.3 begun before bombed, half-taken and orphaned planets recovered
/// loads with what its turns left, and sheds it on the next.
#[test]
fn a_game_of_1_3_with_old_claims_loads() {
    let mut all = moo3_sim::PastRules::ALL.into_iter();
    let before = all.find(|p| p.planets_never_recover).unwrap();
    let start = start_v13();
    let begun = |past| Ok(first_by(&start, past));
    let (mut today, mut state) = (first(&start), first_by(&start, before));
    let mut save = SaveGame::new([1; 32], [2; 32], start.clone());
    for turn in 0..4 {
        let report = state.advance_by(&[], before);
        if turn == 0 {
            assert_ne!(today.advance(&[]).hash.full, report.hash.full);
            assert_eq!(claims(&today), 0);
        }
        save.record(&[], report.hash.full);
    }
    assert_ne!(claims(&state), 0);
    let (mut loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert_eq!(loaded, state);
    loaded.advance(&[]);
    assert_eq!(claims(&loaded), 0);
}

/// A game begun in the build before and carried on in this one loads: each
/// turn comes out by the rules it was played by.
#[test]
fn a_game_carried_on_by_a_newer_build_loads() {
    let bytes = std::fs::read(folder().join("rules-22.moo3save")).unwrap();
    let mut save = SaveGame::decode(&bytes).unwrap();
    let first = |s: &StartGame| {
        let past = moo3_sim::PastRules {
            unrest_before_work: true,
            crumbs_stay: true,
            spills_forget: true,
            homes_unmarked: true,
            technologies_only_traded: true,
            orions_explore: true,
            wormholes_unscouted: true,
            person_keeps_policies: true,
            tables_by_file: true,
            leaders_go_at_once: true,
            explores_after_settling: true,
            antaran_field_opens: true,
            terraforms_for_owner: true,
            listed_regions_idle: true,
            wormholes_untraded: true,
            ..Default::default()
        };
        first_by(s, past)
    };
    let mut state = save.replay(first).unwrap();
    for _ in 0..5 {
        let report = state.advance(&[]);
        save.record(&[], report.hash.full);
    }
    let (loaded, last) = save.replay_to_last(first).unwrap();
    assert_eq!(loaded, state);
    let last = last.unwrap();
    assert_eq!(last.before.turn, TURNS + 4);
    assert_eq!(last.report.hash.full, save.turns.last().unwrap().hash);
    // A damaged one still stops, at the turn that is wrong.
    save.turns[32].hash ^= 1;
    let stopped = save.replay(first);
    assert!(matches!(
        stopped,
        Err(moo3_net::LoadError::Diverged { turn: 33, .. })
    ));
}

/// What an empire's leaders do is not in a turn's hash, and since protocol 134
/// one hired as a turn ends counts a turn later. So that turn comes out right
/// by either build's rules, and only the next one tells which played it. A save
/// loads whichever they were, also where the builds changed between the two.
#[test]
fn a_save_loads_when_the_rules_first_differ_unseen() {
    use moo3_sim::modifiers::{Combine, Entry, Tag};
    // The last build to play by the old rule and the first by the new one.
    // Later rules may show in every turn's hash.
    let all = moo3_sim::PastRules::ALL;
    let at = all.iter().position(|p| p.leaders_go_at_once).unwrap();
    let (old, now) = (all[at], all[at - 1]);
    // Whoever is hired doubles what buildings and factories do, so that the
    // turn shows whether they counted.
    let mut begun = first(&start_with(false));
    let races = Arc::make_mut(begun.races.as_mut().unwrap());
    for l in &mut races.leaders.entourage {
        let double = |tag| Entry {
            tag: Tag::new(tag),
            op: Combine::Mul,
            value: Fixed::from_int(2),
        };
        l.modifiers = ["mBuildAU", "mMaintAU", "ManufEff"].map(double).to_vec();
    }
    let mut unseen = [0; 2];
    // The old build plays up to the turn `change`, and it or the next one after it.
    for (i, after) in [old, now].into_iter().enumerate() {
        for change in 1..4 {
            let mut save = SaveGame::new([1; 32], [2; 32], start_with(false));
            let mut state = begun.clone();
            // The same game, but for the turn `change` played by the other
            // build: that turn looks alike and the next one does not.
            let mut other = None;
            for turn in 1..change + 3 {
                let (by, not) = if turn <= change {
                    (old, now)
                } else {
                    (after, old)
                };
                if turn == change {
                    let mut wrong = state.clone();
                    let hash = wrong.advance_by(&[], not).hash.full;
                    other = Some((wrong, hash));
                }
                let hash = state.advance_by(&[], by).hash.full;
                if turn == change {
                    other = other.filter(|(_, h)| *h == hash);
                } else if let Some((mut wrong, _)) = other.take() {
                    unseen[i] += u32::from(wrong.advance_by(&[], by).hash.full != hash);
                }
                save.record(&[], hash);
            }
            let loaded = save.replay(|_| begun.clone());
            let loaded = loaded.unwrap_or_else(|e| panic!("changed after turn {change}: {e}"));
            assert_eq!(loaded.state_hash().full, state.state_hash().full);
        }
    }
    assert!(unseen.iter().all(|&n| n > 0), "differ unseen: {unseen:?}");
}

/// The kept game, the state it ends in, and its last turn.
fn ended() -> (SaveGame, GameState, moo3_net::LastTurn) {
    let save = played();
    let (state, last) = save.replay_to_last(first).unwrap();
    (save, state, last.unwrap())
}

/// Loading from the stored state is loading from the start, but for the turns
/// played: the same game in every field, the same reports, the same turn next.
#[test]
fn a_stored_state_loads_the_same_game() {
    let (mut save, state, last) = ended();
    let whole = save.clone();
    assert!(save.store(&last.before));
    let mut save = SaveGame::decode(&save.encode()).unwrap();
    assert_eq!((&save.turns, &save.waiting), (&whole.turns, &whole.waiting));
    let told = std::cell::RefCell::new(Vec::new());
    let start = |_| Ok(first(&start()));
    let hear = |done, of| told.borrow_mut().push((done, of));
    let (mut loaded, again) = save.replay_started(start, &hear).unwrap();
    assert_eq!(*told.borrow(), [(0, 1)], "one turn is played");
    let again = again.unwrap();
    assert_eq!(loaded, state);
    assert_eq!(again.before, last.before);
    assert_eq!(again.report.hash, last.report.hash);
    assert_eq!(again.report.reports, last.report.reports);
    let mut unloaded = state;
    for _ in 0..5 {
        let (a, b) = (loaded.advance(&[]), unloaded.advance(&[]));
        assert_eq!(a.hash, b.hash);
    }
    assert_eq!(loaded, unloaded);
    // The turn after has none until it is stored anew.
    save.record(&[], 0);
    assert_eq!(save.stored, None);
}

/// What a save tells of the rules of its last turn is only what to try first:
/// with a wrong or damaged note, and with none as older saves, it loads the same.
#[test]
fn a_wrong_note_of_the_rules_loads_the_same_game() {
    let all = moo3_sim::PastRules::ALL;
    let old = all.iter().find(|p| p.ruins_go_at_once).unwrap();
    for by in [Default::default(), *old] {
        let mut save = SaveGame::new([1; 32], [2; 32], start_with(false));
        let mut state = embattled(&save.start, by);
        let begun = state.clone();
        let mut before = state.clone();
        for _ in 0..4 {
            before = state.clone();
            let hash = state.advance_by(&[], by).hash.full;
            save.record(&[], hash);
        }
        assert!(save.store(&before));
        // As saves of before loaded, which have no note.
        let mut plain = save.clone();
        plain.build = [1; 32];
        let without = plain.replay(|_| begun.clone());
        assert_eq!(without.as_ref().unwrap().state_hash(), state.state_hash());
        let note = |known: u32| {
            let mut build = save.build;
            build[20..24].copy_from_slice(&known.to_le_bytes());
            build
        };
        // As an older build played the last turn, the note it has here is wrong too.
        let mut torn = save.build;
        torn[27] ^= 0x10;
        for build in [save.build, note(0), note(40), note(u32::MAX), torn, [1; 32]] {
            let mut save = save.clone();
            save.build = build;
            let save = SaveGame::decode(&save.encode()).unwrap();
            let loaded = save.replay(|_| begun.clone());
            assert!(loaded == without, "note {:?}", &build[20..]);
        }
    }
}

/// Whatever is wrong with the stored state, the save loads from its orders.
#[test]
fn a_stored_state_that_does_not_fit_is_passed_over() {
    let (mut save, state, last) = ended();
    // Only the state before the last turn is taken.
    assert!(!save.store(&state));
    assert!(!save.store(&first(&start())));
    assert_eq!(save.stored, None);
    assert!(save.store(&last.before));
    let good = save.stored.clone().unwrap();
    let mut cut = good.clone();
    cut.state.truncate(good.state.len() / 2);
    let mut damaged = good.clone();
    damaged.state[good.state.len() / 2] ^= 0x55;
    let mut other = good.clone();
    other.state = state.to_snapshot().unwrap();
    let mut early = good.clone();
    early.played = 3;
    let mut late = good.clone();
    late.played = TURNS + 9;
    let none = moo3_net::Stored {
        played: 0,
        state: Vec::new(),
    };
    for bad in [cut, damaged, other, early, late, none] {
        save.stored = Some(bad);
        let turns = std::cell::Cell::new(0);
        let start = |_| Ok(first(&start()));
        let (loaded, _) = save.replay_started(start, &|_, of| turns.set(of)).unwrap();
        assert_eq!(turns.get(), TURNS as usize);
        assert_eq!(loaded, state);
    }
}

/// A save that cannot load is refused at the turn that is wrong, and without
/// playing the whole game once for every earlier build.
#[test]
fn a_damaged_save_is_refused_at_its_turn_and_soon() {
    let mut save = played();
    save.turns.last_mut().unwrap().hash ^= 1;
    let begun = |past| Ok(first_by(&start(), past));
    let later = std::cell::Cell::new(0);
    let hear = |done, _| later.set(later.get() + u32::from(done > 0));
    let error = save.replay_started(begun, &hear).unwrap_err();
    assert!(error.contains(&format!("turn {TURNS} ")), "{error}");
    assert!(later.get() < 4 * TURNS, "{} turns played", later.get());
}

/// The unrest state of a region in revolt.
const REVOLT: u8 = 4;

/// Turns of [`embattled`]'s game.
const BATTLE_TURNS: u32 = 6;

/// The rules of the kept saves' game, with a warship of each kind in the
/// starting fleets.
fn fleets(s: &StartGame) -> GalaxyConfig {
    use moo3_sim::fleet::{Design, HullKind, StartRow};
    let g = rules();
    let mut races = RaceRules::new(g, 2);
    Arc::make_mut(&mut races).migration = Some(migration());
    let mut fleet = FleetRules::new(g, &Default::default());
    // By ship mission: 2 settler, 1 lookout, 3 guard.
    let made = [
        ("Colony", HullKind::Star, 2),
        ("Scout", HullKind::Star, 1),
        ("Guard", HullKind::System, 3),
        ("Special", HullKind::Star, 0),
    ];
    let rows = g.starting_ships.designs.iter().zip(made);
    let row = |(r, (name, kind, mission)): (&moo3_data::rules::fleet::StartDesign, _)| StartRow {
        design: Some(Design {
            data: None,
            name: String::from(name),
            kind,
            mission,
            warp_speed: Fixed::from_int(40),
            colony_pods: i64::from(name == "Colony"),
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: Fixed::ZERO,
            cost: Fixed::from_int(50),
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        }),
        count: r.count,
        species: r.species,
        race: r.race,
    };
    fleet.start = rows.map(row).collect();
    GalaxyConfig {
        star_count: s.settings.stars.unwrap(),
        systems: Some(Arc::new(g.stars.clone())),
        races: Some(races),
        fleet: Some(Arc::new(fleet)),
        planet_specials: Some(moo3_sim::specials::SpecialRules::new(g, 1)),
        edition: s.settings.edition,
        ..GalaxyConfig::default()
    }
}

/// A game of wars from its first turn, on a start as `past` made it: the kept
/// saves' own game has no space battle, so a rule for those could change
/// unseen there. Every design has a gun, all the fleets stand at one home star,
/// where several battles are fought in a turn, and troops have landed on the
/// person's planet.
fn embattled(start: &StartGame, past: moo3_sim::PastRules) -> GameState {
    use moo3_sim::fleet::HullKind;
    use moo3_sim::staging::{stage_battle, Staging};
    let config = fleets(start);
    let mut s = start.new_game(&config, past);
    let rules = config.fleet.unwrap();
    let computers = s.empires.iter().skip(1);
    for e in computers.filter(|e| e.controller == Controller::Ai) {
        moo3_sim::fleet::form_starting_task_forces(&rules, &mut s.fleets, e);
    }
    for d in s.empires.iter_mut().flat_map(|e| &mut e.designs) {
        d.combat.mounts = vec![gun()];
        // Without a hull a ship has no strength, and the computer draws no
        // target for its battle.
        d.combat.defenses.hull = Fixed::from_int(60);
        d.bombard = Fixed::from_int(5);
    }
    let ids: Vec<EmpireId> = s.empires.iter().skip(1).map(|e| e.id).collect();
    let star = s.empires[2].home.unwrap();
    // Guards of the star's owner: two system ships and an orbital one.
    let owner = &mut s.empires[2];
    let capital = owner.capital;
    for (kind, count) in [(HullKind::System, 2), (HullKind::Orbital, 1)] {
        let mut design = owner.designs[0].clone();
        design.kind = kind;
        let index = owner.designs.len() as u16;
        owner.designs.push(design);
        for _ in 0..count {
            let mut ship = s.fleets.ships[0].clone();
            ship.id = moo3_core::ShipId(s.fleets.ships.len() as u32);
            (ship.owner, ship.design, ship.star) = (ids[1], index, star);
            (ship.task_force, ship.gone) = (None, false);
            ship.orbit = capital.filter(|_| kind == HullKind::Orbital);
            s.fleets.ships.push(ship);
        }
    }
    for &id in ids.iter().filter(|&&id| id != ids[1]) {
        stage_battle(&mut s, id, Some(star), Staging::Space).unwrap();
    }
    stage_battle(&mut s, ids[0], None, Staging::Invaded).unwrap();
    s
}

/// [`embattled`]'s game by version 1.3, with missile racks and fighters besides guns, and
/// its first turn's orders: the person leads the battle they are in.
fn embattled_v13(past: moo3_sim::PastRules) -> (StartGame, GameState, Vec<CommandBuffer>) {
    use moo3_sim::battle_orders::{Order, Party};
    use moo3_sim::combat::{Bay, Defenses, Rack, Weapon};
    let mut start = start_with(false);
    start.settings.edition = Edition::V1_3;
    let mut s = embattled(&start, past);
    let craft = |hull| Defenses::of_craft(Fixed::from_int(hull), &[Fixed::ZERO; 5]);
    for (i, d) in s
        .empires
        .iter_mut()
        .flat_map(|e| &mut e.designs)
        .enumerate()
    {
        let slow = Weapon {
            fire_delay: Fixed::from_ratio(5, 2).unwrap(),
            ..gun()
        };
        d.combat.mounts.push(slow);
        d.combat.defenses.hull = Fixed::from_int(90);
        d.combat.speed = Fixed::from_int(1500);
        if i % 2 == 0 {
            d.combat.racks = vec![Rack {
                warhead: Weapon {
                    fire_delay: Fixed::from_int(10),
                    ..gun()
                },
                ammo: 3,
                missile: craft(1),
            }];
        } else {
            d.combat.bays = vec![
                Bay {
                    weapon: slow,
                    fighter: craft(20),
                };
                2
            ];
        }
    }
    let me = s.empires[1].id;
    // So that the few hold out against the many.
    for d in &mut s.empires[1].designs {
        d.combat.defenses.hull = Fixed::from_int(400);
        for m in &mut d.combat.mounts {
            (m.near_damage, m.far_damage) = (Fixed::from_int(28), Fixed::from_int(28));
        }
    }
    let found = moo3_sim::battle::find_battles(&s);
    let with_me = |c: &&moo3_sim::battle::Conflict| [c.empires.0, c.empires.1].contains(&me);
    let its = found.iter().find(with_me).unwrap();
    let (a, b) = its.empires;
    let other = if a == me { b } else { a };
    let mut b = CommandBuffer::new(Issuer::Empire(me), s.turn);
    b.push(Command::TakePart {
        star: its.star,
        against: other,
        control: true,
        at: 0,
    });
    let forces = s.fleets.task_forces.iter();
    for t in forces.filter(|t| t.owner == me && t.star == its.star) {
        b.push(Command::BattleOrder {
            star: its.star,
            at: 300,
            who: Party::TaskForce(t.id),
            order: Order::Move([500, 0]),
        });
    }
    (start, s, vec![b])
}

/// [`embattled_v13`]'s game where the computers' ships have missiles and fighters alone, so
/// that whether those count decides who breaks off.
fn without_guns_v13(past: moo3_sim::PastRules) -> (StartGame, GameState, Vec<CommandBuffer>) {
    let (start, mut s, orders) = embattled_v13(past);
    for e in s
        .empires
        .iter_mut()
        .filter(|e| e.controller == Controller::Ai)
    {
        for d in &mut e.designs {
            d.combat.mounts.clear();
        }
    }
    (start, s, orders)
}

/// What [`embattled_v13`]'s game came to by the build of network protocol 169, when
/// weapons fired on the original's ticks in 1.3 too.
const ON_TICKS: [u64; 4] = [
    0x93cf336e48f8d7cc,
    0x86db75542d8d7fff,
    0xcb9b2e777f077956,
    0x44c9c8cb8ccb7885,
];

/// What [`without_guns_v13`]'s game came to by the build of network protocol 171, when
/// computers weighed a battle as wrongly as the original's in 1.3 too.
const WEIGHED_WRONGLY: [u64; 4] = [
    0x6846d66e7cedc727,
    0xc2f6587a2a841912,
    0x635931c2d8a21dd1,
    0xccbfd49c33da8611,
];

/// A game of 1.3 whose battles were fought by an earlier build's rules loads, one of them led
/// by a person, and by the next build's rules they come out otherwise. The original's version
/// has none of these rules.
#[test]
fn games_of_1_3_with_battles_by_earlier_rules_load() {
    let built = |by: fn(&moo3_sim::PastRules) -> bool| {
        moo3_sim::PastRules::ALL.into_iter().find(by).unwrap()
    };
    let wrongly = built(|p| p.gifts_moved_unasked);
    assert!(
        wrongly.battles_weighed_wrongly && !wrongly.fires_on_ticks,
        "the build before"
    );
    let rightly = moo3_sim::PastRules {
        battles_weighed_wrongly: false,
        ..wrongly
    };
    let on_ticks = built(|p| p.fires_on_ticks);
    assert!(!on_ticks.sanctions_spare_trade, "the build before");
    let games: [(Begun, _, _, _); 2] = [
        (without_guns_v13, wrongly, rightly, WEIGHED_WRONGLY),
        (embattled_v13, on_ticks, wrongly, ON_TICKS),
    ];
    for (begun, before, after, kept) in games {
        battles_by_earlier_rules(begun, before, after, kept);
    }
}

/// A game full of battles as it begins by some rules, with its first turn's orders.
type Begun = fn(moo3_sim::PastRules) -> (StartGame, GameState, Vec<CommandBuffer>);

fn battles_by_earlier_rules(
    game: Begun,
    before: moo3_sim::PastRules,
    after: moo3_sim::PastRules,
    kept: [u64; 4],
) {
    let (start, _, orders) = game(before);
    let played = |past| {
        let (_, mut state, _) = game(past);
        let turn = |n| {
            let orders = if n == 0 { &orders[..] } else { &[] };
            let report = state.advance_by(orders, past);
            assert!(report.rejected.is_empty(), "{:?}", report.rejected);
            report.hash.full
        };
        let hashes: Vec<u64> = (0..4).map(turn).collect();
        (hashes, state)
    };
    let (hashes, state) = played(before);
    assert_eq!(hashes, kept, "{hashes:#018x?}");
    let (now, _) = played(after);
    assert_ne!(now[0], kept[0], "the battles go by the rule");
    assert_eq!(now, played(after).0, "on another machine");

    let mut save = SaveGame::new([1; 32], [2; 32], start);
    for (turn, &hash) in hashes.iter().enumerate() {
        save.record(if turn == 0 { &orders[..] } else { &[] }, hash);
    }
    let begun = |past| Ok(game(past).1);
    let (loaded, _) = save.replay_started(begun, &|_, _| {}).unwrap();
    assert!(loaded == state, "loaded by the past rule");

    let original = |past| {
        let (_, mut state, _) = game(past);
        state.edition = Edition::Original;
        state.advance_by(&orders, past).hash.full
    };
    assert_eq!(original(before), original(after), "the original's version");
}

/// The fields of [`moo3_sim::PastRules`] that
/// [`moo3_sim::PastRules::in_a_turn`] leaves out change no turn, in a game of
/// either version: a load never tries two rules that differ only in those.
#[test]
fn rules_no_turn_asks_change_none() {
    let games = [played_from(start()), played_from(start_v13())];
    let all: Vec<usize> = (1..=moo3_sim::PastRules::ALL.len()).collect();
    let wrong = at_once(&all, |&n| {
        let past = numbered(n);
        let begun = games.iter().map(|g| (first(&g.start), &g.turns[..3]));
        let none = [moo3_net::SavedTurn {
            orders: Vec::new(),
            hash: 0,
        }];
        let fight = embattled(&start_with(false), past);
        for (mut state, turns) in begun.chain([(fight, &none[..])]) {
            let asked = past.in_a_turn(state.edition);
            for (i, t) in turns.iter().enumerate() {
                let mut other = state.clone();
                other.advance_by(&t.orders, asked);
                state.advance_by(&t.orders, past);
                if state != other {
                    return Some(format!("rules {n}, {:?}, turn {}", state.edition, i + 1));
                }
            }
        }
        None
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The rules numbered `n` in `past-battles.txt`, the oldest build's 1: those of
/// [`moo3_sim::PastRules::ALL`] from its end, and today's after them. A new
/// entry goes in front, so a number stays the same build's.
fn numbered(n: usize) -> moo3_sim::PastRules {
    let all = moo3_sim::PastRules::ALL;
    let past = all.len().checked_sub(n).map(|i| all[i]);
    past.unwrap_or_default()
}

/// [`embattled`]'s game by the rules numbered `n`, as a save.
fn fought(n: usize) -> SaveGame {
    let past = numbered(n);
    let mut save = SaveGame::new([1; 32], [2; 32], start_with(false));
    let mut state = embattled(&save.start, past);
    let mut battles = 0;
    for _ in 0..BATTLE_TURNS {
        let report = state.advance_by(&[], past);
        battles += report.battles.len();
        save.record(&[], report.hash.full);
    }
    assert!(battles > 3, "{n}: {battles} battles");
    save
}

fn past_battles() -> PathBuf {
    folder().join("past-battles.txt")
}

/// The hash after each turn of [`embattled`]'s game where much is destroyed,
/// by the rules numbered `n`. Every turn begins with two areas and a building in
/// every region of the empires' planets, a building on each planet and the same
/// one ordered, another area ordered for each region, half of the regions in
/// revolt, and an enemy landing on a planet of every empire. So what falls in the
/// battles and the revolts matters to what the planets do in the same turn.
fn wrecked(n: usize) -> Vec<u64> {
    use moo3_sim::economy::AreaKind;
    use moo3_sim::modifiers::{Combine, Entry, Tag};
    use moo3_sim::staging::{stage_battle, Staging};
    let past = numbered(n);
    let mut state = embattled(&start_with(false), past);
    let lab = Tag::new("TstLab01");
    let races = Arc::make_mut(state.races.as_mut().unwrap());
    let mut apps = races.research.applications.iter_mut();
    let lab_rule = apps.find(|a| Tag::new(&a.id) == lab).unwrap();
    // A shot at what stands beside it falls on it as often, and fells it.
    for (tag, value) in [("CollatSz", 100), ("CollatDs", 100)] {
        lab_rule.values.push(Entry {
            tag: Tag::new(tag),
            op: Combine::Set,
            value: Fixed::from_int(value),
        });
    }
    let order = |building, region| moo3_sim::shipyard::BuildItem {
        design: u16::from(AreaKind::Industry.code()),
        count: 1,
        cost: 100_000,
        min_turns: 1,
        turns: 0,
        progress: 0,
        building,
        troop: false,
        governor: false,
        region,
        scrap: false,
    };
    let ids: Vec<EmpireId> = state.empires.iter().skip(1).map(|e| e.id).collect();
    let mut hashes = Vec::new();
    for _ in 0..BATTLE_TURNS {
        let planets = state.galaxy.systems.iter_mut().flatten();
        let planets = planets.flat_map(|s| &mut s.planets);
        for p in planets.filter(|p| p.owner.is_some()) {
            p.buildings = vec![lab];
            p.improvement_queue.clear();
            for (i, r) in (0u8..).zip(&mut p.body.regions) {
                r.areas.0 = [Some(AreaKind::Farm), Some(AreaKind::Mine), None];
                r.area_buildings = Default::default();
                r.buildings = vec![lab];
                r.population = r.population.max(Fixed::from_int(3));
                r.unrest_state = if i % 2 == 0 { REVOLT } else { 0 };
                p.improvement_queue.push(order(None, Some(i)));
            }
            p.planet_queue = vec![order(Some((lab, 0x0300_0000)), None)];
        }
        for &id in &ids {
            // The last of its planets may be gone.
            let _ = stage_battle(&mut state, id, None, Staging::Invaded);
        }
        hashes.push(state.advance_by(&[], past).hash.full);
    }
    hashes
}

fn past_ruins() -> PathBuf {
    folder().join("past-ruins.txt")
}

/// What `of` finds wrong with each of `all`, several at a time.
fn at_once<T: Sync>(all: &[T], of: impl Fn(&T) -> Option<String> + Sync) -> Vec<String> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let take = || all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let work = || std::iter::from_fn(take).filter_map(&of).collect::<Vec<_>>();
    std::thread::scope(|s| {
        let hands: Vec<_> = (0..4).map(|_| s.spawn(work)).collect();
        hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

/// The kept hashes in `file`: a line for each build's rules, its number and the
/// hash after each turn.
fn kept_lines(file: &Path) -> std::collections::BTreeMap<usize, Vec<u64>> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let line = |l: &str| {
        let mut words = l.split_whitespace();
        let n = words.next()?.parse().ok()?;
        let hashes = words.map(|w| u64::from_str_radix(w, 16).unwrap());
        Some((n, hashes.collect()))
    };
    text.lines().filter_map(line).collect()
}

/// Adds the lines `file` lacks under its `head`, and never changes one: each was
/// written by the build whose rules it stands for.
fn add_lines(file: &Path, head: &str, of: impl Fn(usize) -> Vec<u64>) {
    let mut kept = kept_lines(file);
    for n in 1..=moo3_sim::PastRules::ALL.len() + 1 {
        kept.entry(n).or_insert_with(|| of(n));
    }
    let mut text = String::from(head);
    for (n, hashes) in kept {
        let words: Vec<String> = hashes.iter().map(|h| format!("{h:016x}")).collect();
        text += &format!("{n} {}\n", words.join(" "));
    }
    std::fs::write(file, text).unwrap();
}

#[test]
#[ignore = "writes what this build's battles come to for later ones"]
fn write_past_battles() {
    let head = "# The state's hash after each turn of a game full of battles, by each\n\
         # build's rules, the oldest first: see `embattled` in ../saves.rs.\n";
    let of = |n| fought(n).turns.iter().map(|t| t.hash).collect();
    add_lines(&past_battles(), head, of);
}

#[test]
#[ignore = "writes what this build makes of destroyed buildings for later ones"]
fn write_past_ruins() {
    let head = "# The state's hash after each turn of a game where much is destroyed, by\n\
         # each build's rules, the oldest first: see `wrecked` in ../saves.rs.\n";
    add_lines(&past_ruins(), head, wrecked);
}

/// What battles and revolts destroy counts for the rest of the turn as it did in
/// each earlier build.
#[test]
fn what_was_destroyed_counts_as_in_every_earlier_build() {
    let kept = kept_lines(&past_ruins());
    let all: Vec<usize> = (1..=moo3_sim::PastRules::ALL.len() + 1).collect();
    let wrong = at_once(&all, |&n| match kept.get(&n) {
        None => Some(format!("rules {n} have no line")),
        Some(hashes) => {
            let got = wrecked(n);
            let turn = got.iter().zip(hashes).position(|(a, b)| a != b)?;
            Some(format!("rules {n}, turn {}: {:016x}", turn + 1, got[turn]))
        }
    });
    assert!(wrong.is_empty(), "{CHANGED}\n{}", wrong.join("\n"));
}

/// Games full of battles, played by each earlier build's rules, load: every
/// turn comes out as that build had it.
#[test]
fn battles_of_every_earlier_build_load() {
    let kept = kept_lines(&past_battles());
    let all = moo3_sim::PastRules::ALL.len() + 1;
    let begun = |n| (numbered(n), embattled(&start_with(false), numbered(n)));
    let starts: Vec<(moo3_sim::PastRules, GameState)> = (1..=all).map(begun).collect();
    let start = |past| {
        let made = starts.iter().find(|(p, _)| *p == past);
        Ok(made.unwrap().1.clone())
    };
    let wrong = |(&n, hashes): (&usize, &Vec<u64>)| {
        let mut save = SaveGame::new([1; 32], [2; 32], start_with(false));
        for &hash in hashes {
            save.record(&[], hash);
        }
        let past = numbered(n);
        let mut state = start(past).unwrap_or_else(|e: String| panic!("{e}"));
        for (turn, &hash) in hashes.iter().enumerate() {
            let got = state.advance_by(&[], past).hash.full;
            if got != hash {
                return Some(format!("rules {n}, turn {}: {got:016x}", turn + 1));
            }
        }
        // Builds whose battles come to the same share one save.
        if kept.range(..n).any(|(_, other)| other == hashes) {
            return None;
        }
        let loaded = save.replay_started(start, &|_, _| {});
        loaded.err().map(|e| format!("rules {n} do not load: {e}"))
    };
    let mut wrong: Vec<String> = at_once(&kept.iter().collect::<Vec<_>>(), |&l| wrong(l));
    let missing = (1..=all).filter(|n| !kept.contains_key(n));
    wrong.extend(missing.map(|n| format!("rules {n} have no line")));
    assert!(wrong.is_empty(), "{CHANGED}\n{}", wrong.join("\n"));
}
