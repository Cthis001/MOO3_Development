//! What empires give, demand and exchange: the items of a `Gift`, a
//! `Demand` and an `Exhange Items` message, what they are worth to each
//! side, and how a computer empire fills them. See `diplomacy.md`, "Gifts,
//! demands and exchanges of technologies (pass 182)".
//!
//! Only technologies are ported as items. Planets and promised
//! pronouncements are not yet.

use moo3_core::rng::GameRng;
use moo3_core::{EmpireId, Fixed};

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

/// A technology in a message (`tTechnologyExchangeItem`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    /// By [`ResearchRules::applications`].
    pub app: u16,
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
/// computer empire draws one (`0x5b9cb0`): 5 for every technology the
/// giver knows when it is the sender's to give, 10 when it is asked for,
/// and then more for one that helps the sender's research goal. With
/// `lead`, only those whose first field the giver is at least that many
/// levels past.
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
        info.map(|i| (i.race.species, i.race.race))
    };
    // How alike the two empires' people are: the same race, only the same
    // species, or neither.
    let alike = match (people(g), people(t)) {
        (Some(a), Some(b)) if a == b => Fixed::ONE,
        (Some(a), Some(b)) if a.0 == b.0 => fixed_from_f64(0.9),
        _ => fixed_from_f64(0.75),
    };
    let whole = |v: Fixed| (v * alike).trunc().clamp(0, i64::from(i32::MAX)) as i32;
    let asked = sender != giver;
    let all = 0..research.applications.len().min(usize::from(u16::MAX));
    let known = all.clone().filter(|&i| knows(&g.tech, i)).count() as i64;
    let goal = t.research_goal;
    let mut out = Vec::new();
    for i in all {
        if !knows(&g.tech, i) || knows(&t.tech, i) {
            continue;
        }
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
        let mut weight = known * if asked { 10 } else { 5 };
        if let (true, Some(tag)) = (asked, goal.tag) {
            for e in rule.values.iter().filter(|e| e.tag == tag) {
                let more = e.value * Fixed::from_int(i64::from(goal.weight));
                weight += more.div_int(10).round();
            }
        }
        let (give, take) = (whole(give), whole(take));
        let worth = if asked { [take, give] } else { [give, take] };
        let app = i as u16;
        out.push((Item { app, worth }, weight));
    }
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
    let mut list = wanted(technologies(state, other, me, me, None));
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
/// empty and drops the whole exchange; kept.
pub fn exchange(
    state: &GameState,
    me: EmpireId,
    other: EmpireId,
    percent: i64,
    rng: &mut GameRng,
) -> Option<[Vec<Item>; 2]> {
    let mine = wanted(technologies(state, me, other, me, None));
    let theirs = wanted(technologies(state, other, me, me, None));
    balance(mine, theirs, percent, rng)
}

fn balance(
    mut mine: Vec<(Item, i64)>,
    mut theirs: Vec<(Item, i64)>,
    percent: i64,
    rng: &mut GameRng,
) -> Option<[Vec<Item>; 2]> {
    let mut asks = vec![take(&mut theirs, rng)?];
    while asks.len() < MAX_ITEMS && rng.range_i64(1, 4) == 1 {
        let Some(item) = take(&mut theirs, rng) else {
            break;
        };
        asks.push(item);
    }
    let least = percent * sum(&asks, 0) / 100;
    let most = (percent + 10) * sum(&asks, 0) / 100;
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
            break;
        }
    }
    (sum(&gives, 0) >= least && counted > 0).then_some([gives, asks])
}

/// Make the message an empire's order describes, its items valued (slot
/// 26). `gives` and `asks` are technologies by
/// [`ResearchRules::applications`].
pub fn message(
    state: &GameState,
    (from, to): (EmpireId, EmpireId),
    (kind, emphasis): (u8, u8),
    gives: &[u16],
    asks: &[u16],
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
    let pick = |giver, taker, apps: &[u16]| {
        let list = technologies(state, giver, taker, from, None);
        let mut out: Vec<Item> = Vec::new();
        for &app in apps {
            let item = list.iter().map(|e| e.0).find(|i| i.app == app);
            match item.filter(|_| out.iter().all(|o| o.app != app)) {
                Some(item) => out.push(item),
                None => return Err(format!("technology {app} cannot change hands")),
            }
        }
        Ok(out)
    };
    let mut m = Message::new(kind, from, to, emphasis, true);
    m.items = [pick(from, to, gives)?, pick(to, from, asks)?];
    Ok(m)
}

/// A technology is worth nothing to an empire that knows it by the time
/// the message is read (item slots 7 and 8).
pub fn revalue(diplomacy: &mut Diplomacy, empires: &[crate::empire::Empire]) {
    let known = |id: EmpireId, app: u16| {
        let e = empires.iter().find(|e| e.id == id);
        e.is_some_and(|e| knows(&e.tech, usize::from(app)))
    };
    let sides = diplomacy.relations.iter_mut().flat_map(|r| &mut r.sides);
    for m in sides.flat_map(|s| &mut s.inbox) {
        for i in &mut m.items[0] {
            if known(m.to, i.app) {
                i.worth[1] = 0;
            }
        }
        for i in &mut m.items[1] {
            if known(m.from, i.app) {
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
        (Item { app, worth }, 1)
    }

    #[test]
    fn an_exchange_is_balanced_to_the_percentage() {
        // 100 asked for at 75%: 40 and then 40 is 80, between 75 and 85.
        let mine = vec![item(1, 40), item(2, 40), item(3, 500)];
        for seed in 0..20 {
            let mut rng = GameRng::new(seed);
            let [gives, asks] = balance(mine.clone(), vec![item(9, 100)], 75, &mut rng).unwrap();
            assert_eq!(asks.len(), 1);
            assert_eq!(sum(&gives, 0), 80, "the dear one is put back");
        }
    }

    #[test]
    fn one_item_that_fits_by_itself_is_no_exchange() {
        // The original's count is never raised for it.
        let mut rng = GameRng::new(1);
        let theirs = vec![item(9, 100)];
        assert_eq!(
            balance(vec![item(1, 80)], theirs.clone(), 75, &mut rng),
            None
        );
        // Nor is too little, or nothing to ask for.
        assert_eq!(balance(vec![item(1, 20)], theirs, 75, &mut rng), None);
        assert_eq!(balance(vec![item(1, 20)], Vec::new(), 75, &mut rng), None);
    }
}
