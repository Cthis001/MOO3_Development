//! What empires give, demand and exchange: the items of a `Gift`, a
//! `Demand` and an `Exhange Items` message, what they are worth to each
//! side, and how a computer empire fills them. See `diplomacy.md`, "Gifts,
//! demands and exchanges of technologies (pass 182)".
//!
//! Technologies, planets (pass 183, "Planets as items") and promised
//! pronouncements (pass 184, "Promises as items") are ported.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x5b3410: Items of a message: whether two are the same, what they are worth to each side, and
//   handing them over.
// - 0x5b3450: Items of a message: whether two are the same, what they are worth to each side, and
//   handing them over.
// - 0x5b9570: Items of a message: whether two are the same, what they are worth to each side, and
//   handing them over.
// - 0x5b95c0: Items of a message: whether two are the same, what they are worth to each side, and
//   handing them over.
// - 0x5b9b90: Items of a message: whether two are the same, what they are worth to each side, and
//   handing them over.
// - 0x5baa90: Items of a message: whether two are the same, what they are worth to each side, and
//   handing them over.
// - 0x5bb170: Items of a message: whether two are the same, what they are worth to each side, and
//   handing them over.
// - 0x5bcb30: Items of a message: whether two are the same, what they are worth to each side, and
//   handing them over.
// - 0x5bcc30: Items of a message: whether two are the same, what they are worth to each side, and
//   handing them over.
// - 0x5bd240: Items of a message: whether two are the same, what they are worth to each side, and
//   handing them over.
// - 0x5bd550: Items of a message: whether two are the same, what they are worth to each side, and
//   handing them over.

use moo3_core::rng::GameRng;
use moo3_core::{EmpireId, Fixed, StarId};

use crate::diplomacy::{self as d, Diplomacy, Message};
use crate::modifiers::fixed_from_f64;
use crate::projects::{state::COMPLETE, App};
use crate::research::{level_cost, Research, ResearchRules};
use crate::state::GameState;

/// The most items an empire can put in one message.
pub const MAX_ITEMS: usize = 3;
/// How many levels past what a technology needs its giver must be before
/// a computer empire gives it away (`0x6210b0` passes 10).
const GIFT_LEAD: i64 = 10;

/// Above this a planet's value (`+0x168`) raises its price (`0x5b9960`).
const DEAR_PLANET: i64 = 200;
/// The unrest state an empire no longer gives a planet away in.
const REVOLT: u8 = 4;

/// What can change hands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Goods {
    /// A technology (`tTechnologyExchangeItem`), by
    /// [`ResearchRules::applications`].
    Tech(u16),
    /// A planet (`tPlanetExchangeItem`).
    Planet { star: StarId, orbit: u8 },
    /// The promise of a pronouncement, by kind of message: to the empire
    /// it is given to (`tPronouncementExchangeItem`), or to a third one
    /// (`tThirdPartyPronouncementExchangeItem`).
    Promise { kind: u8, against: Option<EmpireId> },
}

/// Something in a message (`tExchangeItem`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Item {
    pub goods: Goods,
    /// What it is worth to the message's sender (`+4`) and to its receiver
    /// (`+8`), whichever of them gives it.
    pub worth: [i32; 2],
}

/// Items that change hands once a message is settled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandOver {
    pub from: EmpireId,
    pub to: EmpireId,
    pub items: Vec<Item>,
    /// Whether they earn the giver lasting goodwill ([`warm`]): a gift's
    /// and a demand's do, an exchange's and a counter-offer's do not.
    pub goodwill: bool,
    /// Whether they are a gift's that waited for its answer, in version 1.3:
    /// only what the giver still can give then counts ([`still_given`]).
    pub gift: bool,
}

/// Whether `from` can still give `to` what a gift promised. A gift of version
/// 1.3 may be put off for turns before it is accepted: by then a planet can be
/// lost or given to another, a technology found, and a war or an embargo begun.
pub(crate) fn still_given(state: &GameState, from: EmpireId, to: EmpireId, goods: Goods) -> bool {
    match goods {
        Goods::Tech(app) => state
            .empire(to)
            .is_some_and(|e| !knows(&e.tech, usize::from(app))),
        Goods::Planet { star, orbit } => {
            let system = state.galaxy.systems.get(star.0 as usize);
            let mut planets = system
                .iter()
                .flat_map(|s| s.iter())
                .flat_map(|s| &s.planets);
            planets.any(|p| p.orbit == orbit && p.owner == Some(from))
        }
        Goods::Promise {
            kind,
            against: Some(third),
        } => {
            let alive = state.empire(third).is_some_and(|e| e.alive);
            let done = |r: &d::Relation| match kind {
                d::DECLARE_WAR => r.stance == d::Stance::War,
                d::IMPOSE_SANCTIONS | d::IMPOSE_EMBARGO => {
                    // An embargo is more than sanctions.
                    let as_much = [kind, d::IMPOSE_EMBARGO];
                    let mut all = r.pronouncements.iter();
                    all.any(|m| as_much.contains(&m.kind) && m.from == from)
                }
                _ => false,
            };
            let held = state.diplomacy.relation(from, third);
            alive && held.is_some_and(|r| !done(r))
        }
        Goods::Promise { against: None, .. } => true,
    }
}

/// Something `from` gives `to` warms the taker's view of the giver for
/// good (`0x5b3410` for a planet, `0x5b3450` for a technology). The
/// original does it just before the thing changes hands, and does not ask
/// whether it then does: a planet the giver has lost since and a
/// technology the taker knows by now count as well.
pub(crate) fn warm(
    state: &mut GameState,
    rules: &ResearchRules,
    from: EmpireId,
    to: EmpireId,
    goods: Goods,
) {
    let view = |state: &mut GameState, warm: &dyn Fn(&mut d::Side)| {
        if let Some(r) = state.diplomacy.relation_mut(to, from) {
            let i = usize::from(r.empires.0 != to);
            warm(&mut r.sides[i]);
        }
    };
    match goods {
        Goods::Planet { star, orbit } => {
            let system = state.galaxy.systems.get(star.0 as usize);
            let planets = system.and_then(|s| s.as_ref()).map(|s| &s.planets);
            let planet = planets.and_then(|l| l.iter().find(|p| p.orbit == orbit));
            let Some(planet) = planet else {
                return;
            };
            let regions = &planet.body.regions;
            let people = regions.iter().fold(Fixed::ZERO, |a, r| a + r.population);
            let count = regions.len();
            view(state, &|s| s.planet_given(people, count));
        }
        Goods::Tech(app) => {
            let app = usize::from(app);
            let Some(e) = state.empire(to) else {
                return;
            };
            let first = rules.applications.get(app).and_then(|a| a.requires.first());
            let field = first
                .and_then(|r| r.field)
                .and_then(|f| e.tech.fields.get(f));
            let need = e.tech.apps.get(app).map(|a| a.first_level);
            let short = match (field, need) {
                (Some(f), Some(need)) => i32::from(need) - i32::from(f.level),
                _ => 0,
            };
            view(state, &|s| s.technology_given(short));
        }
        Goods::Promise { .. } => {}
    }
}

/// What a message's items of one side are worth to its sender (0) or its
/// receiver (1).
fn sum(list: &[Item], who: usize) -> i64 {
    list.iter().map(|i| i64::from(i.worth[who])).sum()
}

/// What a message gives its receiver, by the receiver's reckoning (slot
/// 30, `0x5bcbb0`).
pub fn received(message: &Message) -> i64 {
    sum(&message.items[0], 1)
}

/// Whether the empire knows a technology (`0x55be00`).
pub fn knows(research: &Research, app: usize) -> bool {
    let project = research.apps.get(app).and_then(|a| a.project);
    project.is_some_and(|p| p.state == COMPLETE)
}

/// What a technology is worth to its giver and to its taker (the second
/// half of `0x5b9cb0`): 0.3 of what its project costs the empire and 0.05
/// of what its first field level costs it. The giver's part shrinks while
/// its own field is below that level; the taker's doubles when it could
/// never research the technology itself. `None` when the first
/// requirement is not a field of study, as the Antaran ones' is not.
fn worth(
    rules: &ResearchRules,
    app: usize,
    giver: &Research,
    taker: &Research,
) -> Option<(Fixed, Fixed)> {
    let rule = rules.applications.get(app)?;
    let (g, t) = (giver.apps.get(app)?, taker.apps.get(app)?);
    let first = rule.requires.first().filter(|r| !r.antaran)?;
    let field = first.field?;
    let field_rule = rules.fields.get(field)?;
    let part = |a: &App| {
        let cost = match a.project {
            Some(p) => p.cost,
            None => crate::projects::project_cost(rules, rule, a.first_level),
        };
        let level = level_cost(field_rule, a.first_level);
        fixed_from_f64(0.3) * Fixed::from_int(cost) + fixed_from_f64(0.05) * Fixed::from_int(level)
    };
    let (mut give, mut take) = (part(g), part(t));
    let level = giver.fields.get(field).map_or(0, |f| f.level);
    if level < g.first_level {
        give = give * Fixed::from_int(i64::from(level) + 1).div_int(i64::from(g.first_level) + 1);
    }
    if !t.in_tree {
        take = take * Fixed::from_int(2);
    }
    Some((give, take))
}

/// The technologies `giver` knows and `taker` does not, as items of a
/// message from `sender`, one of the two, with the weight each has when a
/// computer empire draws one (`0x5b9cb0`): 5 for every technology on this
/// list when they are the sender's to give, 10 when they are asked for,
/// and then more for one that helps the sender's research goal. They come
/// in the order of the original's map (`0x55bfe0`, [`map_key`]). With
/// `lead`, only those whose first field the giver is at least that many
/// levels past.
///
/// [`map_key`]: crate::research::map_key
pub fn technologies(
    state: &GameState,
    giver: EmpireId,
    taker: EmpireId,
    sender: EmpireId,
    lead: Option<i64>,
) -> Vec<(Item, i64)> {
    let Some(rules) = state.races.as_ref() else {
        return Vec::new();
    };
    let (Some(g), Some(t)) = (state.empire(giver), state.empire(taker)) else {
        return Vec::new();
    };
    let research = &rules.research;
    let people = |e: &crate::empire::Empire| {
        let info = rules.race_for(e.id, e.race);
        info.map(|i| match rules.peoples.by_table() {
            true => (i.race.species, i.race.race),
            false => {
                let who = crate::migration::people_of(&i);
                (who.species.into(), who.race.into())
            }
        })
    };
    // How alike the two empires' people are: one people, only the same
    // species, or neither.
    let alike = match (people(g), people(t)) {
        (Some(a), Some(b)) if a == b => Fixed::ONE,
        (Some(a), Some(b)) if a.0 == b.0 => fixed_from_f64(0.9),
        _ => fixed_from_f64(0.75),
    };
    let whole = |v: Fixed| (v * alike).trunc().clamp(0, i64::from(i32::MAX)) as i32;
    let asked = sender != giver;
    let all = 0..research.applications.len().min(usize::from(u16::MAX));
    let goal = t.research_goal;
    let mut out = Vec::new();
    let mut order: Vec<usize> = all
        .clone()
        .filter(|&i| knows(&g.tech, i) && !knows(&t.tech, i))
        .collect();
    // Until network protocol 114 all that the giver knows were counted.
    let count = match state.past.technologies_only_traded {
        true => all.filter(|&i| knows(&g.tech, i)).count(),
        false => order.len(),
    } as i64;
    order.sort_by_key(|&i| crate::research::map_key(&research.applications[i].id));
    for i in order {
        let Some((give, take)) = worth(research, i, &g.tech, &t.tech) else {
            continue;
        };
        let rule = &research.applications[i];
        if let Some(lead) = lead {
            let field = rule.requires.first().and_then(|r| r.field);
            let level = field
                .and_then(|f| g.tech.fields.get(f))
                .map_or(0, |f| f.level);
            if i64::from(level) - i64::from(g.tech.apps[i].first_level) < lead {
                continue;
            }
        }
        let mut weight = count * if asked { 10 } else { 5 };
        if let (true, Some(tag)) = (asked, goal.tag) {
            for e in rule.values.iter().filter(|e| e.tag == tag) {
                let more = e.value * Fixed::from_int(i64::from(goal.weight));
                weight += more.div_int(10).round();
            }
        }
        let (give, take) = (whole(give), whole(take));
        let worth = if asked { [take, give] } else { [give, take] };
        let goods = Goods::Tech(i as u16);
        out.push((Item { goods, worth }, weight));
    }
    out
}

/// The planets `giver` could hand to `taker`, as items of a message from
/// `sender`, one of the two (`0x5b9630`): all but its capital, and of the
/// sender's own, none with a region in revolt. They come as the empire
/// lists them (slot 181, `0x6763b0`; [`GameState::planet_order`]).
///
/// The weight a computer empire draws one by: the fewer regions and the
/// higher the value the more, but none above 200 nor where most people
/// are of the giver's own race, and half where they are of another race of
/// its species. One asked for goes by its regions too, twice as likely where
/// most people are of the giver's own race and half where they are of another
/// species, times the sender's figure in the system over the giver's
/// ([`crate::presence`]): it asks for none where it has no figure.
///
/// To the taker a planet is worth what [`planet_value::worth_to`] gives
/// (item slots 7 and 8, `0x5b9960` and `0x5b9a60`). To its owner it is
/// worth 3 times its value more when that is above 200, and all of that
/// twice when most people there are the owner's own. Asked for a planet,
/// the original adds those 3 times to the sender's side instead; kept, but not
/// in version 1.3 ([`GameState::weighs_trades`]).
///
/// [`planet_value::worth_to`]: crate::planet_value::worth_to
pub fn planets(
    state: &GameState,
    giver: EmpireId,
    taker: EmpireId,
    sender: EmpireId,
) -> Vec<(Item, i64)> {
    planet_items(state, giver, taker, sender, false)
}

/// [`planets`], or with `drawn` as a computer empire's draw values them
/// (`0x5b9630` itself): the plain worth to the giver, then to the taker,
/// whoever sends the message. The rest comes when the message is made (slot
/// 26).
fn planet_items(
    state: &GameState,
    giver: EmpireId,
    taker: EmpireId,
    sender: EmpireId,
    drawn: bool,
) -> Vec<(Item, i64)> {
    let (Some(rules), Some(g)) = (state.races.as_ref(), state.empire(giver)) else {
        return Vec::new();
    };
    let own = rules.race_for(g.id, g.race);
    let own = own.map(|i| crate::migration::people_of(&i));
    let whole = |v: i64| v.clamp(0, i64::from(i32::MAX)) as i32;
    let mut out = Vec::new();
    let values = crate::planet_value::Valuer::new(state);
    for (at, orbits) in state.planet_order(giver) {
        let star = at.0 as usize;
        let system = state.galaxy.systems.get(star).and_then(Option::as_ref);
        let find = |o: &u8| system?.planets.iter().find(|p| p.orbit == *o);
        for p in orbits.iter().filter_map(find) {
            let capital = g.home == Some(at) && g.capital == Some(p.orbit);
            if p.owner != Some(giver) || capital {
                continue;
            }
            let regions = &p.body.regions;
            if sender == giver && regions.iter().any(|r| r.unrest_state >= REVOLT) {
                continue;
            }
            let worth = |e| crate::planet_value::worth_to(state, star, p, e).round();
            let (mut give, mut take) = (worth(giver), worth(taker));
            let value = values.kept(star, p);
            if !drawn && i64::from(value) > DEAR_PLANET {
                let more = 3 * i64::from(value);
                if sender == giver || state.weighs_trades() {
                    give += more;
                } else {
                    take += more;
                }
            }
            let most = crate::migration::main_people(regions, own);
            if !drawn && own.is_some() && most == own {
                give *= 2;
            }
            let mut weight = 13 - regions.len() as i64;
            let kin = most.map(|p| p.species) == own.map(|p| p.species);
            if sender == giver {
                if most == own {
                    weight = 0;
                } else if kin {
                    weight /= 2;
                }
                weight *= (i64::from(value) + 5) / 10;
                if i64::from(value) > DEAR_PLANET {
                    weight = 0;
                }
            } else {
                let counts = |e| state.presence.counts(&state.galaxy, at, e);
                let (asker, holder) = (counts(taker), counts(giver));
                if most == own {
                    weight *= 2;
                } else if !kin {
                    weight /= 2;
                }
                weight = match asker > 0 && holder > 0 {
                    true => weight * asker / holder,
                    false => 0,
                };
            }
            let (give, take) = (whole(give), whole(take));
            let goods = Goods::Planet {
                star: at,
                orbit: p.orbit,
            };
            let worth = if drawn || sender == giver {
                [give, take]
            } else {
                [take, give]
            };
            out.push((Item { goods, worth }, weight));
        }
    }
    out
}

/// The giver's worth and the taker's, as an item of a message from one of
/// them.
fn promised(kind: u8, against: Option<EmpireId>, asked: bool, worth: [i64; 2]) -> Item {
    let [give, take] = worth.map(|v| v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32);
    Item {
        goods: Goods::Promise { kind, against },
        worth: if asked { [take, give] } else { [give, take] },
    }
}

/// How many empires have `flag` ([`d::SANCTIONS`], [`d::EMBARGO`]) on this
/// one (empire slots 310 and 311).
fn suffers(diplomacy: &Diplomacy, e: EmpireId, flag: u32) -> i64 {
    let others = diplomacy
        .relations
        .iter()
        .filter_map(|r| r.side(r.other(e)?));
    others.filter(|s| s.flags & flag != 0).count() as i64
}

/// The pronouncements `giver` could promise `taker`, as items of a message
/// from `sender`, one of the two: those between them (`0x5babd0`), then
/// those about every empire both are in contact with (`0x5bb350`).
///
/// The original looks for the embargo or sanctions to end among the
/// taker's, not the giver's, so what is promised ends nothing; kept. In version 1.3
/// ([`GameState::sanctions_act`]) the giver must have them, as its flags say.
///
/// A computer empire draws one asked for by the same weight as its own, but
/// for the two about tribute.
pub fn promises(
    state: &GameState,
    giver: EmpireId,
    taker: EmpireId,
    sender: EmpireId,
) -> Vec<(Item, i64)> {
    let dip = &state.diplomacy;
    let (Some(rules), Some(r)) = (state.races.as_ref(), dip.relation(giver, taker)) else {
        return Vec::new();
    };
    let parties = state.parties(rules);
    let product = |e| {
        let p = parties.iter().find(|p| p.id == e);
        p.map_or(0, |p| p.gross_product)
    };
    let place = |e: EmpireId| {
        let rank = state.events.ranks.get(e.0 as usize);
        rank.map_or(0, |&v| i64::from(v))
    };
    let act = state.sanctions_act();
    let holds = |r: &d::Relation, kind, by| {
        if act {
            return r.punishment(by) == Some(kind);
        }
        let mut list = r.pronouncements.iter();
        list.any(|m| m.kind == kind && m.from == by)
    };
    let asked = sender != giver;
    let between = i64::from(r.relation);
    let least = rules.diplomacy.promise_relation;
    let mut out = Vec::new();

    let behind = place(giver) - place(taker);
    // How many empires punish one.
    let punished = |e| suffers(dip, e, d::EMBARGO) + suffers(dip, e, d::SANCTIONS);
    let mut end = |kind, least, part, weight: i64| {
        if between >= least {
            let worth = [product(taker) / part, product(giver) / part];
            let weight = behind.max(1) * weight * punished(taker);
            out.push((promised(kind, None, asked, worth), weight));
        }
    };
    let punisher = if act { giver } else { taker };
    if holds(r, d::IMPOSE_EMBARGO, punisher) {
        end(d::END_EMBARGO, least[1], 100, 5);
        end(d::EASE_EMBARGO, least[0], 200, 12);
    } else if holds(r, d::IMPOSE_SANCTIONS, punisher) {
        end(d::END_SANCTIONS, least[2], 300, 20);
    }
    // Tribute, from an empire placed well below the other, worth 1% to 3%
    // of its taxes, 18 times to it and 12 times to the other.
    let empires = parties.len() as i64;
    let far = ((empires + 2) / 3).clamp(2, 10);
    if r.stance == d::Stance::Neutral && behind > far {
        let taxes = state.empire(giver).map_or(0, |e| e.ledger.taxes);
        let pair = [4, u64::from(giver.0), u64::from(taker.0)];
        let mut rng = state.diplomacy_rng(&pair);
        let pays = taxes * rng.range_i64(2, 7) / 200;
        let item = promised(d::PAY_TRIBUTE, None, asked, [18 * pays, 12 * pays]);
        let weight = match asked {
            true => behind - far,
            false => (behind + 1 - far).pow(2),
        };
        out.push((item, weight));
    }
    let paid = r.pronouncements.iter();
    let paid = paid.filter(|m| m.kind == d::PAY_TRIBUTE && m.from == taker);
    let paid = 2 * paid.count() as i64;
    if paid > 0 && between >= least[3] {
        let worth = [15 * paid, 15 * between];
        let weight = Fixed::from_int(between - least[3]).sqrt().trunc() + 3 * place(taker);
        let item = promised(d::END_THEIR_TRIBUTE, None, asked, worth);
        let weight = match asked {
            true => paid * 1000 / product(giver).max(1),
            false => weight,
        };
        out.push((item, weight));
    }

    for third in crate::foreign_ai::known_to_both(dip, giver, taker) {
        let (Some(mine), Some(theirs)) = (dip.relation(giver, third), dip.relation(taker, third))
        else {
            continue;
        };
        let embargo = holds(mine, d::IMPOSE_EMBARGO, giver);
        let sanctions = holds(mine, d::IMPOSE_SANCTIONS, giver);
        let rich = product(third);
        // Each 10 places the third empire is above one of the two.
        let above = |e| ((place(e) - place(third)).max(0) + 1) / 10;
        let cost = 10 * suffers(dip, taker, d::EMBARGO) + 5 * suffers(dip, taker, d::SANCTIONS);
        let allied = |r: &d::Relation| r.stance == d::Stance::Treaty;
        let (friend, theirs_is) = (allied(mine), allied(theirs));
        let war = mine.stance == d::Stance::War;
        let punish = |part: i64| [cost + rich / part, rich / part * above(taker)];
        let mut add = |kind: u8, may: bool, worth: [i64; 2], weight: i64| {
            let row = usize::from(kind - d::IMPOSE_SANCTIONS);
            let row = rules.diplomacy.third_party.get(row);
            let now = [mine.relation, theirs.relation, r.relation].map(i64::from);
            let fits = row.is_some_and(|row| {
                let mut pairs = row.relation.iter().zip(now);
                pairs.all(|(b, v)| b[0] <= v && v <= b[1])
            });
            if may && fits {
                let item = promised(kind, Some(third), asked, worth);
                out.push((item, weight));
            }
        };
        let free = !friend && !theirs_is && !embargo;
        // The worse the giver gets on with the third empire, the likelier.
        let likes = i64::from(mine.relation);
        let sanction = free && !sanctions;
        add(d::IMPOSE_SANCTIONS, sanction, punish(150), 5 - likes / 5);
        let raise = free && sanctions;
        add(d::SANCTIONS_TO_EMBARGO, raise, punish(80), 5 - likes / 7);
        add(d::IMPOSE_EMBARGO, sanction, punish(50), 5 - likes / 10);
        let ease = theirs_is && !war;
        let pity = (place(giver) - place(third)).max(1) * punished(third);
        add(
            d::END_EMBARGO,
            ease && embargo,
            [rich / 85, rich * 35 / 1000],
            2 * pity,
        );
        add(
            d::EASE_EMBARGO,
            ease && embargo,
            [rich / 100, rich * 3 / 100],
            3 * pity,
        );
        add(
            d::END_SANCTIONS,
            ease && sanctions,
            [rich / 150, rich * 2 / 100],
            5 * pity,
        );
        // A war costs the giver what the relation is, and is worth more to
        // the taker the more wars the giver has and the stronger the third
        // empire is.
        let peace = d::Stance::EnforcedPeace;
        let may = !war && !theirs_is && mine.stance != peace && theirs.stance != peace;
        let wars = dip.relations.iter();
        let wars = wars.filter(|r| r.stance == d::Stance::War && r.side(giver).is_some());
        let wars = wars.count() as i64;
        let share = Fixed::from_int(rich).div_int(100);
        let share = share.div_int(((place(third) + 1) / 2).max(1));
        let worth = (share * Fixed::from_int(wars)).trunc();
        let weight = if theirs.stance == d::Stance::War {
            wars * (-likes / 10)
        } else {
            wars - likes / 10
        };
        add(d::DECLARE_WAR, may, [between, worth], weight);
        let turn = i64::from(state.turn);
        add(
            d::END_TRADE_AGREEMENTS,
            !theirs_is && !mine.trade.is_empty(),
            [
                (empires + 1 - place(third)) * (turn + 150),
                rich / 100 * above(giver),
            ],
            7 - likes / 10,
        );
    }
    out
}

/// Everything `giver` could hand to `taker` in a message from `sender`,
/// planets first, with the weights a computer empire draws by
/// (`0x5bcd40`).
pub fn all_goods(
    state: &GameState,
    giver: EmpireId,
    taker: EmpireId,
    sender: EmpireId,
) -> Vec<(Item, i64)> {
    let mut out = planets(state, giver, taker, sender);
    out.extend(technologies(state, giver, taker, sender, None));
    out.extend(promises(state, giver, taker, sender));
    out
}

/// [`all_goods`] as a computer empire draws from them.
fn drawn_goods(
    state: &GameState,
    giver: EmpireId,
    taker: EmpireId,
    sender: EmpireId,
) -> Vec<(Item, i64)> {
    let mut out = planet_items(state, giver, taker, sender, true);
    out.extend(technologies(state, giver, taker, sender, None));
    out.extend(promises(state, giver, taker, sender));
    out
}

/// Draw one item by weight and take it off the list (`0x6209b0`).
fn take(list: &mut Vec<(Item, i64)>, rng: &mut GameRng) -> Option<Item> {
    let weights: Vec<(usize, i64)> = list.iter().map(|e| e.1).enumerate().collect();
    let i = crate::foreign_ai::plain_draw(&weights, rng)?;
    Some(list.remove(i).0)
}

/// The items worth something to the sender (`0x6207e0` with 0 and no top).
fn wanted(mut list: Vec<(Item, i64)>) -> Vec<(Item, i64)> {
    list.retain(|(i, _)| i.worth[0] > 0);
    list
}

/// What a computer empire gives after a demanding answer (`0x6210b0`):
/// any technology it is well past, each as likely as the next.
pub fn gift(state: &GameState, me: EmpireId, other: EmpireId, rng: &mut GameRng) -> Option<Item> {
    let list = technologies(state, me, other, me, Some(GIFT_LEAD));
    if list.is_empty() {
        return None;
    }
    let i = rng.range_i64(0, list.len() as i64);
    list.get(i as usize).map(|e| e.0)
}

/// What a computer empire demands (`0x6210b0`, kind 32): up to three
/// items, until they are worth a roll's share, at most a 20th, of the
/// other's gross product.
pub fn demand(
    state: &GameState,
    me: EmpireId,
    other: EmpireId,
    gross_product: i64,
    rng: &mut GameRng,
) -> Vec<Item> {
    let mut list = wanted(match state.past.technologies_only_traded {
        true => technologies(state, other, me, me, None),
        false => drawn_goods(state, other, me, me),
    });
    let limit = gross_product * rng.range_i64(1, 21) / 400;
    let mut out = Vec::new();
    while out.len() < MAX_ITEMS && sum(&out, 0) < limit {
        let Some(item) = take(&mut list, rng) else {
            break;
        };
        out.push(item);
    }
    out
}

/// An exchange a computer empire proposes (`0x6210b0`, kind 33): what it
/// gives and what it asks for. It asks for one item, sometimes a second
/// and a third, and adds its own until they are worth `percent` of those
/// to it, or up to 10 more (`MinTradeAmt`, by the band of the relation).
///
/// An item that brings its side into that range ends the search without
/// being counted. When it is the first, the original takes the side for
/// empty and drops the whole exchange; kept, but not in version 1.3
/// ([`GameState::weighs_trades`]).
///
/// Where a planet costs its full worth ([`GameState::planets_cost_full`]) it offers
/// at least that for one it asks for, by what the planet is worth to it, and
/// gives none of its own in an exchange that it would refuse.
pub fn exchange(
    state: &GameState,
    me: EmpireId,
    other: EmpireId,
    percent: i64,
    rng: &mut GameRng,
) -> Option<[Vec<Item>; 2]> {
    let full = state.planets_cost_full();
    let goods = |giver, taker| match state.past.technologies_only_traded {
        true => technologies(state, giver, taker, me, None),
        false if full => all_goods(state, giver, taker, me),
        false => drawn_goods(state, giver, taker, me),
    };
    let mine = wanted(goods(me, other));
    let theirs = wanted(goods(other, me));
    let shares = [percent, if full { percent.max(100) } else { percent }];
    let sides = balance(mine, theirs, shares, state.weighs_trades(), rng)?;
    let [gives, asks] = &sides;
    let refused = full && gives.iter().any(is_planet) && sum(asks, 0) < priced(gives, 0, shares);
    (!refused).then_some(sides)
}

fn is_planet(item: &Item) -> bool {
    matches!(item.goods, Goods::Planet { .. })
}

/// These shares, in percent, of what the items are worth to one side: the first of
/// technologies and promises, the second of planets. Rounded up.
fn priced(list: &[Item], who: usize, shares: [i64; 2]) -> i64 {
    (weighted(list, who, shares) + 99).div_euclid(100)
}

/// [`priced`] before it is divided by 100.
fn weighted(list: &[Item], who: usize, [others, planets]: [i64; 2]) -> i64 {
    let of = |i: &Item| {
        let share = if is_planet(i) { planets } else { others };
        i64::from(i.worth[who]).saturating_mul(share)
    };
    list.iter().map(of).fold(0, i64::saturating_add)
}

fn balance(
    mut mine: Vec<(Item, i64)>,
    mut theirs: Vec<(Item, i64)>,
    shares: [i64; 2],
    one_will_do: bool,
    rng: &mut GameRng,
) -> Option<[Vec<Item>; 2]> {
    let mut asks = vec![take(&mut theirs, rng)?];
    while asks.len() < MAX_ITEMS && rng.range_i64(1, 4) == 1 {
        let Some(item) = take(&mut theirs, rng) else {
            break;
        };
        asks.push(item);
    }
    let least = weighted(&asks, 0, shares) / 100;
    let most = weighted(&asks, 0, shares.map(|s| s + 10)) / 100;
    let mut gives = Vec::new();
    let mut counted = 0;
    while counted < MAX_ITEMS {
        let Some(item) = take(&mut mine, rng) else {
            break;
        };
        gives.push(item);
        let worth = sum(&gives, 0);
        if worth <= least {
            counted += 1;
        } else if worth > most {
            gives.pop();
        } else {
            counted += usize::from(one_will_do);
            break;
        }
    }
    (sum(&gives, 0) >= least && counted > 0).then_some([gives, asks])
}

/// What a computer empire wants besides, to take what `other` proposed
/// (`0x620a70`): one thing worth to the other, as its own to give, 2% to
/// 8% of the other's gross product, give or take a tenth. No planet that the
/// other would sell below its worth ([`sells_cheaply`]).
pub fn counter(
    state: &GameState,
    me: EmpireId,
    message: &Message,
    gross_product: i64,
    rng: &mut GameRng,
) -> Option<Item> {
    let other = message.from;
    let mut list = match state.past.technologies_only_traded {
        true => all_goods(state, other, me, other),
        false => drawn_goods(state, other, me, other),
    };
    let dice = rng.range_i64(1, 5) + rng.range_i64(1, 5);
    let (low, high) = price(gross_product, dice);
    list.retain(|(i, _)| low < i64::from(i.worth[0]) && i64::from(i.worth[0]) < high);
    let cheap = sells_cheaply(state, me, message);
    list.retain(|(i, _)| !cheap.contains(&i.goods));
    take(&mut list, rng)
}

/// The planets that the sender of an exchange would give for less than it may
/// ([`least`]) if they were asked for on top, so that a computer empire in its
/// place would refuse. None where a planet does not cost its full worth
/// ([`GameState::planets_cost_full`]), and none for another kind of message.
fn sells_cheaply(state: &GameState, me: EmpireId, message: &Message) -> Vec<Goods> {
    let other = message.from;
    let known = state
        .races
        .as_ref()
        .zip(state.diplomacy.relation(me, other));
    let Some((rules, r)) = known.filter(|_| state.planets_cost_full()) else {
        return Vec::new();
    };
    if message.kind != d::EXCHANGE {
        return Vec::new();
    }
    let gets = sum(&message.items[1], 0);
    let cheap = |i: &Item| {
        let gives: Vec<Item> = message.items[0].iter().chain([i]).copied().collect();
        gets < least(&rules.diplomacy, r.relation, (&gives, 0), true)
    };
    let all = planets(state, other, me, other).into_iter().map(|e| e.0);
    all.filter(cheap).map(|i| i.goods).collect()
}

/// How a computer empire sees a proposal of goods in version 1.3
/// ([`judge`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Verdict {
    /// What is added to its roll ([`d::weighed_reply_roll`]).
    pub points: i64,
    /// How much more an exchange would have to give it to be fair, above 0
    /// when it is not.
    pub short: i64,
    /// Of 100 times that a strong empire gives in to a weak one, how often it
    /// still does.
    pub mercy: i64,
}

/// The most that a generous exchange adds to the roll.
const GENEROUS: i64 = 25;

/// What an empire must get at least for what it `gives` at this relation, by the
/// worth to that side of the message: the share of `MinTradeAmt`, which the
/// original uses to put an exchange together, rounded up. With `full`, a
/// planet counts by its whole worth where the share is less.
fn least(
    rules: &moo3_data::rules::diplomacy::DiplomacyRules,
    relation: i32,
    (gives, who): (&[Item], usize),
    full: bool,
) -> i64 {
    let band = crate::foreign_ai::band(&rules.relation_bar, relation);
    let percent = rules.min_trade.get(band).copied().unwrap_or(0);
    let planets = if full { percent.max(100) } else { percent };
    priced(gives, who, [percent, planets]).max(0)
}

/// How the computer empire that gets `message` sees it by what it gives and
/// takes, in version 1.3 (`docs/plans/fair-trades-1.3.md`). The original asks
/// the relation alone.
///
/// An exchange must bring it [`least`]; a quarter of each percent of what it
/// gives that comes on top helps, to 25. With `full` a planet costs its whole worth at
/// least ([`GameState::planets_cost_full`]). A demand is the harder to accept the more it
/// asks for ([`d::demand_size`], of its `gross_product`).
pub fn judge(
    rules: &moo3_data::rules::diplomacy::DiplomacyRules,
    r: &d::Relation,
    message: &Message,
    gross_product: i64,
    full: bool,
) -> Verdict {
    match message.kind {
        d::DEMAND => {
            let size = d::demand_size(message, gross_product);
            Verdict {
                points: -size,
                short: 0,
                mercy: 100 - size,
            }
        }
        d::EXCHANGE => {
            let (gets, gives) = (received(message), sum(&message.items[1], 1));
            let more = gets - least(rules, r.relation, (&message.items[1], 1), full);
            if more < 0 {
                return Verdict {
                    short: -more,
                    ..Verdict::default()
                };
            }
            let points = match gives {
                ..=0 => GENEROUS,
                _ => (more.saturating_mul(25) / gives).min(GENEROUS),
            };
            Verdict {
                points,
                short: 0,
                mercy: 100,
            }
        }
        _ => Verdict {
            mercy: 100,
            ..Verdict::default()
        },
    }
}

/// What a computer empire wants besides to take an unfair exchange in version
/// 1.3: one thing worth to it at least what it is `short` of, and to the other,
/// as its own to give, no more than a counter-offer may ask for ([`counter`]), nor a
/// planet below its worth.
pub fn make_fair(
    state: &GameState,
    me: EmpireId,
    message: &Message,
    gross_product: i64,
    short: i64,
    rng: &mut GameRng,
) -> Option<Item> {
    let other = message.from;
    let mut list = drawn_goods(state, other, me, other);
    let (_, high) = price(gross_product, 8);
    list.retain(|(i, _)| {
        let [costs, worth] = i.worth.map(i64::from);
        // Not what it offers already.
        let new = message.items[0].iter().all(|o| o.goods != i.goods);
        new && worth >= short && costs < high
    });
    let cheap = sells_cheaply(state, me, message);
    list.retain(|(i, _)| !cheap.contains(&i.goods));
    take(&mut list, rng)
}

/// What a counter-offer's item must be worth more and less than.
fn price(gross_product: i64, dice: i64) -> (i64, i64) {
    let share = Fixed::from_int(gross_product * dice).div_int(1000);
    let high = share * Fixed::from_int(11);
    let up = i64::from(Fixed::from_int(high.trunc()) < high);
    ((share * Fixed::from_int(9)).trunc(), high.trunc() + up)
}

/// Whether the computer empire that sent `message` takes the counter-offer
/// it came back with (slot 7). Only an exchange's can be: on a roll of 1 to
/// 100 plus the message's value above the kind's `MaxCounter`, or when all
/// it would give is worth no more to it than `MinTradeAmt` and 10 percent
/// of what it gets (`0x5bd5c0`). Anything else is refused (`0x5b74d0`).
///
/// The wanted items count by what they are worth to the empire that wants
/// them (`0x5bc780` reads `+8`), but for a planet by its worth to its
/// owner; kept. In version 1.3 ([`GameState::weighs_trades`]) they count by what
/// giving them costs, and the roll is no help with an exchange that they make
/// unfair ([`judge`]). One in which it gives a planet must be fair either way
/// ([`GameState::planets_cost_full`]).
pub fn takes_counter(
    state: &GameState,
    rules: &moo3_data::rules::diplomacy::DiplomacyRules,
    r: &d::Relation,
    message: &Message,
    rng: &mut GameRng,
) -> bool {
    if message.kind != d::EXCHANGE {
        return false;
    }
    let roll = rng.range_i64(1, 101) + i64::from(d::message_value(r, message));
    let row = rules.messages.get(usize::from(message.kind));
    let weighs = state.weighs_trades();
    let full = state.planets_cost_full();
    let gives: Vec<Item> = message.items[0]
        .iter()
        .chain(&message.counter)
        .copied()
        .collect();
    let fair = || sum(&message.items[1], 0) >= least(rules, r.relation, (&gives, 0), full);
    if row.is_some_and(|k| roll > k.max_counter) && (!weighs || fair()) {
        return true;
    }
    if full && gives.iter().any(is_planet) && !fair() {
        return false;
    }
    let wanted: i64 = message
        .counter
        .iter()
        .map(|i| match i.goods {
            _ if weighs => i64::from(i.worth[0]),
            Goods::Planet { star, orbit } => planet_worth(state, message.from, star, orbit),
            _ => i64::from(i.worth[1]),
        })
        .sum();
    let band = crate::foreign_ai::band(&rules.relation_bar, r.relation);
    let percent = rules.min_trade.get(band).copied().unwrap_or(0) + 10;
    wanted + sum(&message.items[0], 0) <= percent * sum(&message.items[1], 0) / 100
}

/// What a planet is worth to an empire, twice that when it owns it and
/// most people there are its own (the item's slot 8, `0x5b9a60`).
fn planet_worth(state: &GameState, e: EmpireId, star: StarId, orbit: u8) -> i64 {
    let system = state.galaxy.systems.get(star.0 as usize);
    let mut planets = system
        .iter()
        .flat_map(|s| s.iter())
        .flat_map(|s| &s.planets);
    let Some(p) = planets.find(|p| p.orbit == orbit) else {
        return 0;
    };
    let worth = crate::planet_value::worth_to(state, star.0 as usize, p, e).round();
    let own = state.races.as_ref().and_then(|rules| {
        let info = rules.race_for(e, state.empire(e)?.race)?;
        Some(crate::migration::people_of(&info))
    });
    let most = crate::migration::main_people(&p.body.regions, own);
    if p.owner == Some(e) && own.is_some() && most == own {
        worth * 2
    } else {
        worth
    }
}

/// The items of a counter-offer to `message`: what its sender is to give
/// besides.
pub fn counter_items(
    state: &GameState,
    (from, to): (EmpireId, EmpireId),
    goods: &[Goods],
) -> Result<Vec<Item>, String> {
    if goods.is_empty() || goods.len() > MAX_ITEMS {
        return Err(format!(
            "a counter-offer cannot carry {} items",
            goods.len()
        ));
    }
    pick(state, from, to, from, goods)
}

/// The items `goods` names, of all `giver` could hand to `taker`.
fn pick(
    state: &GameState,
    giver: EmpireId,
    taker: EmpireId,
    sender: EmpireId,
    goods: &[Goods],
) -> Result<Vec<Item>, String> {
    let mut out: Vec<Item> = Vec::new();
    if goods.is_empty() {
        return Ok(out);
    }
    let list = all_goods(state, giver, taker, sender);
    for &g in goods {
        let item = list.iter().map(|e| e.0).find(|i| i.goods == g);
        match item.filter(|_| out.iter().all(|o| o.goods != g)) {
            Some(item) => out.push(item),
            None => return Err(format!("{g:?} cannot change hands")),
        }
    }
    Ok(out)
}

/// Make the message an empire's order describes, its items valued (slot
/// 26).
pub fn message(
    state: &GameState,
    (from, to): (EmpireId, EmpireId),
    (kind, emphasis): (u8, u8),
    gives: &[Goods],
    asks: &[Goods],
) -> Result<Message, String> {
    let fits = match kind {
        d::GIFT => !gives.is_empty() && asks.is_empty(),
        d::DEMAND => gives.is_empty() && !asks.is_empty(),
        d::EXCHANGE => !gives.is_empty() || !asks.is_empty(),
        _ => false,
    };
    if !fits || gives.len() > MAX_ITEMS || asks.len() > MAX_ITEMS {
        return Err(format!("message kind {kind} cannot carry those items"));
    }
    let mut m = Message::new(kind, from, to, emphasis, true);
    m.items = [
        pick(state, from, to, from, gives)?,
        pick(state, to, from, from, asks)?,
    ];
    Ok(m)
}

/// A planet given is worth to its taker what it is when the gift is read,
/// not when it was sent: `0x5bce20` asks the message for its worth again
/// (slot 26) before it reckons the points.
pub fn revalue_gifts(state: &mut GameState) {
    let mut now = Vec::new();
    for (r, relation) in state.diplomacy.relations.iter().enumerate() {
        for (s, side) in relation.sides.iter().enumerate() {
            for (m, message) in side.inbox.iter().enumerate() {
                if message.kind != d::GIFT {
                    continue;
                }
                for (i, item) in message.items[0].iter().enumerate() {
                    let Goods::Planet { star, orbit } = item.goods else {
                        continue;
                    };
                    let star = star.0 as usize;
                    let system = state.galaxy.systems.get(star).and_then(Option::as_ref);
                    let planet = system.and_then(|s| s.planets.iter().find(|p| p.orbit == orbit));
                    if let Some(p) = planet {
                        let worth = crate::planet_value::worth_to(state, star, p, message.to);
                        let worth = worth.round().clamp(0, i64::from(i32::MAX)) as i32;
                        now.push(((r, s, m, i), worth));
                    }
                }
            }
        }
    }
    for ((r, s, m, i), worth) in now {
        state.diplomacy.relations[r].sides[s].inbox[m].items[0][i].worth[1] = worth;
    }
}

/// Goods are worth nothing to an empire that has them by the time the
/// message is read (item slots 7 and 8).
pub fn revalue(
    diplomacy: &mut Diplomacy,
    empires: &[crate::empire::Empire],
    galaxy: &crate::galaxy::Galaxy,
) {
    let has = |id: EmpireId, goods: Goods| match goods {
        Goods::Tech(app) => {
            let e = empires.iter().find(|e| e.id == id);
            e.is_some_and(|e| knows(&e.tech, usize::from(app)))
        }
        Goods::Planet { star, orbit } => {
            let system = galaxy.systems.get(star.0 as usize);
            let mut planets = system
                .iter()
                .flat_map(|s| s.iter())
                .flat_map(|s| &s.planets);
            planets.any(|p| p.orbit == orbit && p.owner == Some(id))
        }
        // A promise keeps its worth (its slots 7 and 8 do nothing).
        Goods::Promise { .. } => false,
    };
    let sides = diplomacy.relations.iter_mut().flat_map(|r| &mut r.sides);
    for m in sides.flat_map(|s| &mut s.inbox) {
        for i in &mut m.items[0] {
            if has(m.to, i.goods) {
                i.worth[1] = 0;
            }
        }
        for i in &mut m.items[1] {
            if has(m.from, i.goods) {
                i.worth[0] = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn item(app: u16, worth: i32) -> (Item, i64) {
        let worth = [worth, worth];
        let goods = Goods::Tech(app);
        (Item { goods, worth }, 1)
    }

    #[test]
    fn an_exchange_is_balanced_to_the_percentage() {
        // 100 asked for at 75%: 40 and then 40 is 80, between 75 and 85.
        let mine = vec![item(1, 40), item(2, 40), item(3, 500)];
        for seed in 0..20 {
            let mut rng = GameRng::new(seed);
            for one_will_do in [false, true] {
                let asks = vec![item(9, 100)];
                let both = balance(mine.clone(), asks, [75; 2], one_will_do, &mut rng);
                let [gives, asks] = both.unwrap();
                assert_eq!(asks.len(), 1);
                assert_eq!(sum(&gives, 0), 80, "the dear one is put back");
            }
        }
    }

    #[test]
    fn a_planet_asked_for_is_paid_in_full() {
        let star = StarId(0);
        let goods = Goods::Planet { star, orbit: 0 };
        let worth = [100, 100];
        let mine = |worth| vec![item(1, worth), item(3, 500)];
        for seed in 0..20 {
            let mut rng = GameRng::new(seed);
            let asks = vec![(Item { goods, worth }, 1)];
            let both = balance(mine(110), asks.clone(), [25, 100], true, &mut rng);
            assert_eq!(sum(&both.unwrap()[0], 0), 110);
            let cheap = balance(mine(30), asks.clone(), [25, 25], true, &mut rng);
            assert_eq!(sum(&cheap.unwrap()[0], 0), 30);
            assert_eq!(balance(mine(30), asks, [25, 100], true, &mut rng), None);
        }
        let both = [Item { goods, worth }, item(1, 100).0];
        assert_eq!(priced(&both, 0, [25, 100]), 125);
    }

    #[test]
    fn a_counter_offer_is_a_few_percent_of_the_product() {
        // 5% of 10000, less and more a tenth.
        assert_eq!(price(10_000, 5), (450, 550));
        // 2% of 130: 2.34 down and 2.86 up.
        assert_eq!(price(130, 2), (2, 3));
    }

    #[test]
    fn one_item_that_fits_by_itself_is_no_exchange() {
        // The original's count is never raised for it.
        let mut rng = GameRng::new(1);
        let theirs = vec![item(9, 100)];
        assert_eq!(
            balance(vec![item(1, 80)], theirs.clone(), [75; 2], false, &mut rng),
            None
        );
        // Version 1.3 sends it.
        let both = balance(vec![item(1, 80)], theirs.clone(), [75; 2], true, &mut rng);
        assert_eq!(both.unwrap().map(|l| sum(&l, 0)), [80, 100]);
        // Nor is too little, or nothing to ask for.
        for one in [false, true] {
            for theirs in [theirs.clone(), Vec::new()] {
                let none = balance(vec![item(1, 20)], theirs, [75; 2], one, &mut rng);
                assert_eq!(none, None);
            }
        }
    }
}
