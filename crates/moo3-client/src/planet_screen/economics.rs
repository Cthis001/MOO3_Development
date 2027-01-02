//! The larger ECONOMICS panel (`0x576ac0`, `0x577470`): the planet's
//! revenue and income, its build queues and how its budget is shared,
//! and the ITEMIZED BUILD LIST of a queue (`0x574de0`, `0x575f20`).

use super::funds::{Held, HALF};
use super::*;
use moo3_sim::fleet::HullKind;
use moo3_sim::modifiers::Tag;
use moo3_sim::planet_buildings::Queue;
use moo3_sim::shipyard::BuildItem;
use moo3_sim::spending;

/// Something the build list offers, or a queue holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Choice {
    Item(ms::BuildPick),
    Building(Tag),
}

/// Where the panel, the build list and its two struts go.
pub(super) const AT: [f32; 2] = [4.0, 49.0];
pub(super) const LIST_AT: [f32; 2] = [385.0, 52.0];
const STRUTS: [(&str, &str, f32); 2] = [
    ("Planet_MilitaryBQ_Strut", "MiltBQuR", 329.0),
    ("Planet_PlanetaryBQ_Strut", "PlntBQuR", 374.0),
];

/// The build queue whose tab is `name`.
pub(super) fn list_tab(name: &str) -> Option<usize> {
    STRUTS.iter().position(|(_, tab, _)| *tab == name)
}

/// The layout of a build list's strut, and its tab.
pub(super) fn list_strut(which: u8) -> (&'static str, &'static str) {
    let (strut, tab, _) = STRUTS[usize::from(which.min(1))];
    (strut, tab)
}

/// The categories whose sliders show how hard the planet is driven.
const INDUSTRIAL: [usize; 3] = [
    spending::MILITARY,
    spending::PLANETARY,
    spending::IMPROVEMENTS,
];
/// The bar behind a slider's thumb by how far past its means the planet
/// goes (`0x577160`).
const STRAINS: [[u8; 4]; 6] = [
    [0, 255, 0, 255],
    [255, 255, 0, 255],
    [255, 123, 0, 255],
    [197, 123, 0, 255],
    [255, 0, 0, 255],
    [123, 0, 0, 255],
];
/// Each slider of [`ms::FUNDING`]: where its figure goes, and the sign
/// beside it when its money has nothing to go to.
const FIGURES: [(&str, &str); 5] = [
    ("EconFndR", "DntEconR"),
    ("EnvrFndR", "DntEnvrR"),
    ("RschFndR", "DntRschR"),
    ("MiltFndR", "DntMiltR"),
    ("PlntFndR", "DntPlntR"),
];
/// The numbers of an order the list offers (`0x575f20`).
const COUNTS: [u8; 3] = [1, 5, 10];
/// An offer's own line, which is picked apart from the numbers under it
/// (`0x575d60`) and orders one.
pub(super) const GROUP: u8 = 0;
/// A queue holds no more than this many entries (`0x5750e0`).
const PLACES: usize = 3;
/// From where the panel shortens its sums and what they add up
/// (`0x576ac0`).
const TOTALS: i64 = ms::SUMS_FROM;
const PARTS: i64 = ms::PARTS_FROM;
const GREEN: [u8; 4] = [0, 255, 0, 255];
/// The name of an entry to be scrapped (`0x574de0`).
pub(super) const SCRAPPED: [u8; 3] = [255, 0, 0];

/// The green bar of what is built of an item, 30 by 4.
pub(super) fn bar(i: &BuildItem, at: [f32; 2]) -> Extra<'static> {
    let share = i.progress.clamp(0, i.cost.max(1)) as f32 / i.cost.max(1) as f32;
    Extra::Fill(GREEN, at, [(30.0 * share).round(), 4.0])
}

/// Each category's rect on the system screen's panel: its bar and its
/// figure (tables at `0x912458`, `0x912490`), from category 1 on. The last
/// is what the others leave, saved or paid off the debt.
const SYSTEM_FUNDS: [(&str, &str); 6] = [
    ("MiltSldR", "MiltFndR"),
    ("PlntSldR", "PlntFndR"),
    ("EconSldR", "EconFndR"),
    ("EnvrSldR", "EnvrFndR"),
    ("RschSldR", "RschFndR"),
    ("DebtSldR", "DebtFndR"),
];
/// Its buttons to the planet screen's build queues (`0x58bc30`).
const TO_QUEUES: [&str; 2] = ["ToMiltQR", "ToPlntQR"];

/// What a click on the system screen's ECONOMICS panel does.
pub enum SystemPress {
    Order(Command),
    /// Opens the planet screen on a build queue: 0 military, 1 planetary.
    Queue(u8),
}

/// The share of `budget` that `money` is, in thousandths, rounded up
/// (`0x69b2c0`).
fn share_of(money: i64, budget: i64) -> i64 {
    if budget > 0 {
        (money.max(0) * 1000 + budget - 1) / budget
    } else {
        0
    }
}

/// The system screen's ECONOMICS panel of the player's own planet
/// (`0x58bee0`): its bank, its build queues and how its budget is shared.
pub fn system_panel<'a>(g: &Game<'a>, name: &str, at: [f32; 2]) -> Option<SystemPanel<'a>> {
    let p = ordered(g)?;
    let mut l = Layer::new(g.layout(name)?, at);
    let index = g
        .system()?
        .planets
        .iter()
        .position(|o| o.orbit == g.orbit)?;
    l.text("PlntNmeR", ms::planet_name(g.state, g.star, index));
    let r = ms::revenue(g.state, g.star, &p, g.queued);
    // Always short here (`0x576ac0` with 1), not from 10,000 on.
    l.text("StrBankR#2", ms::amount(g.names, r.start, i64::MIN));
    l.text("EndBankR#2", ms::amount(g.names, r.end(), i64::MIN));
    let funding = spending::funding(g.state, &p, &p.budget.shares);
    build_queues(g, &p, &funding, &mut l);
    l.view
        .checks
        .insert(ms::ECON_AI.into(), ms::viceroy_on(&p, g.star, g.queued));
    let budget = spending::to_split(&p.budget, p.economy.gross_product).max(0);
    let given: i64 = funding.money[1..=spending::RESEARCH].iter().sum();
    for (k, (bar, figure)) in SYSTEM_FUNDS.iter().enumerate() {
        let k = k + 1;
        let money = if k > spending::RESEARCH {
            (budget - given).max(0)
        } else {
            funding.money[k]
        };
        // The planet's own screen rounds them, and so does this in 1.3.
        let percent = if g.state.edition.is_original() {
            share_of(money, budget) / 10
        } else {
            ms::whole_percent(money, budget)
        };
        l.text(figure, format!("{percent}%"));
        let [red, green, blue, _] = match k {
            k if INDUSTRIAL.contains(&k) => STRAINS[funding.strain[0]],
            spending::RESEARCH => STRAINS[funding.strain[1]],
            _ => GREEN,
        };
        let part = money as f32 / budget.max(1) as f32;
        l.view
            .bars
            .insert((*bar).into(), (part, [red, green, blue]));
    }
    Some(SystemPanel(l))
}

/// The system screen's ECONOMICS panel, laid out.
pub struct SystemPanel<'a>(Layer<'a>);

impl SystemPanel<'_> {
    pub fn pieces(&self, paint: &mut dyn Painter) -> Vec<Placed> {
        let mut out = screen::lay_out(self.0.layout, self.0.at, &self.0.view, paint);
        for p in &self.0.parts {
            draw(p, paint, &mut out);
        }
        out
    }

    /// A click at `q`: on Planet Econ AI or on a queue's arrows.
    pub fn press(&self, g: &Game, q: [f32; 2]) -> Option<SystemPress> {
        let on = |name: &str| self.0.area(name).is_some_and(|a| a.contains(q));
        if on(ms::ECON_AI) {
            let order = ms::viceroy_order(g.state, g.at(), g.queued)?;
            return Some(SystemPress::Order(order));
        }
        let which = TO_QUEUES.iter().position(|b| on(b))?;
        Some(SystemPress::Queue(which as u8))
    }

    /// The box the panel is in.
    pub fn area(&self) -> Option<screen::Area> {
        self.0.areas().first().cloned()
    }

    /// Whether `q` is on the panel.
    pub fn contains(&self, q: [f32; 2]) -> bool {
        self.area().is_some_and(|a| a.contains(q))
    }

    /// Whether `q` is on one of its buttons, which keep a press from
    /// dragging the panel.
    pub fn takes(&self, q: [f32; 2]) -> bool {
        let mut names = std::iter::once(ms::ECON_AI).chain(TO_QUEUES);
        names.any(|n| self.0.area(n).is_some_and(|a| a.contains(q)))
    }

    #[cfg(test)]
    pub(super) fn words(&self) -> &BTreeMap<String, String> {
        &self.0.view.texts
    }
}

/// The two build queues: their first items' pictures, with what is built
/// of each, and the turns the first one takes.
fn build_queues(g: &Game, p: &Planet, funding: &spending::Funding, l: &mut Layer) {
    for (k, (list, turns, queue)) in [
        ("MiltBldQ", "MltTurnR", &p.ship_queue),
        ("PlntBldQ", "PltTurnR", &p.planet_queue),
    ]
    .into_iter()
    .enumerate()
    {
        let left = moo3_sim::shipyard::turns_left(queue, 0, funding.points[k]);
        let words = left.filter(|t| *t > 0).map(|t| {
            let values = [("turnsLeft", t.to_string())];
            g.fill("BLDQTURN", "%turnsLeft% /pturns", &values)
        });
        l.text(turns, words.unwrap_or_default());
        for (i, rect) in ["BldItem1", "BldItem2", "BldItem3"].iter().enumerate() {
            l.view
                .pictures
                .insert(format!("{list}/{rect}"), String::new());
            let Some((_, at)) = l.inside(list, rect) else {
                continue;
            };
            if let Some(item) = queue.get(i) {
                l.part(Extra::Stretched(icon(g, choice_of(item)), at, [32.0, 32.0]));
                // `ItmScrpG`, lit by the entry's mark (`0x574a20`).
                if item.scrap {
                    l.part(Extra::Picture("pic_builditem_scrapped".into(), at));
                }
                l.part(bar(item, [at[0] + 1.0, at[1] + 27.0]));
            }
        }
    }
}

/// The queue and the place in it of the picture at `q` ([`build_queues`]).
pub(super) fn pictured_entry(l: &Layer, q: [f32; 2]) -> Option<(u8, u8)> {
    let queues = ["MiltBldQ", "PlntBldQ"].into_iter().zip(0..);
    queues
        .flat_map(|(list, queue)| (0..3).map(move |k| (list, queue, k)))
        .find(|(list, _, k)| {
            let picture = l.inside(list, &format!("BldItem{}", k + 1));
            picture.is_some_and(|(_, at)| super::inside(q, at, [32.0, 32.0]))
        })
        .map(|(_, queue, k)| (queue, k))
}

/// The planet as this turn's orders leave it.
pub(super) fn ordered(g: &Game) -> Option<Planet> {
    ms::ordered_planet(g.state, g.me()?, g.at(), g.queued).map(|p| p.into_owned())
}

fn queue_of(p: &mut Planet, which: u8) -> &mut Vec<BuildItem> {
    ms::build_queue_mut(p, which)
}

/// The turns until the improvement at `place` is done: one after another,
/// each at the queue's whole points (`0x69b7e0`).
pub(super) fn improvement_turns(g: &Game, p: &Planet, place: usize) -> Option<i64> {
    let points = spending::funding(g.state, p, &p.budget.shares).points[2];
    (0..=place)
        .map(|k| moo3_sim::shipyard::turns_left(&p.improvement_queue, k, points))
        .sum()
}

/// The number before "turns" on the line of the improvement at `place`, whose
/// turns are `turns` ([`improvement_turns`]); `None` leaves the line empty.
/// `area` is a place in a region (`0x580ff0`), else it is one of PLANETARY's
/// lines (`0x581330`).
///
/// With no points (`turns` is `None`) 1.3 says "--". The original says 0 for
/// a building without money, nothing for an area without, and its largest
/// number for money that buys none, as without industry (bug 235).
pub(super) fn turns_said(
    edition: moo3_sim::Edition,
    area: bool,
    money: i64,
    place: usize,
    turns: Option<i64>,
) -> Option<String> {
    if let Some(t) = turns {
        return Some(t.to_string());
    }
    // The original's table holds the queue's first four.
    if !edition.is_original() || place > 3 {
        return Some("--".into());
    }
    if money == 0 {
        return (!area).then(|| "0".into());
    }
    // `0x6651a0` gives the largest number for no points, and each entry adds
    // it to those before it in 32 bits (`0x69b660`, `0x69b7e0`).
    let sum = (i32::MAX as u32).wrapping_mul(place as u32 + 1);
    Some(if area {
        (sum as i32).to_string()
    } else {
        sum.to_string()
    })
}

fn choice_of(i: &BuildItem) -> Choice {
    match i.building {
        Some((tag, _)) => Choice::Building(tag),
        None if i.troop => Choice::Item(ms::BuildPick::Troop(i.design as u8)),
        None => Choice::Item(ms::BuildPick::Design(i.design)),
    }
}

/// An item's name, "x 5" after it for five.
fn name(g: &Game, c: Choice, count: u8) -> String {
    let name = match c {
        Choice::Building(tag) => military::tech_name(g, tag),
        Choice::Item(ms::BuildPick::Troop(k)) => {
            ms::unit_name(g.names, usize::from(k)).unwrap_or_else(|| "Unit".to_owned())
        }
        Choice::Item(ms::BuildPick::Design(d)) => {
            design(g, d).map(|d| d.name.clone()).unwrap_or_default()
        }
    };
    if count > 1 {
        format!("{name} x {count}")
    } else {
        name
    }
}

fn design<'a>(g: &Game<'a>, d: u16) -> Option<&'a moo3_sim::fleet::Design> {
    let e = g.state.empire(g.me()?)?;
    e.designs.get(usize::from(d))
}

/// The technology that gives a building or a ground unit.
fn tech(g: &Game, c: Choice) -> Option<String> {
    match c {
        Choice::Building(tag) => Some(g.names.tech_id(&tag.to_string()).to_owned()),
        Choice::Item(ms::BuildPick::Troop(k)) => {
            let all = moo3_sim::ground::UNIT_TECH;
            all.get(usize::from(k))?.map(str::to_owned)
        }
        Choice::Item(ms::BuildPick::Design(_)) => None,
    }
}

/// An item's small picture (`0x574110`): a design's ship, or what its
/// technology shows, ground units too.
fn icon(g: &Game, c: Choice) -> String {
    let family = g.me().map_or(0, |me| military::family(g, me));
    match c {
        Choice::Item(ms::BuildPick::Design(d)) => match design(g, d) {
            Some(d) if d.kind == moo3_sim::fleet::HullKind::Orbital => {
                military::orbital_icon(family)
            }
            Some(d) => military::ship_icon(family, d),
            None => String::new(),
        },
        _ => tech(g, c)
            .and_then(|id| ms::tech_pictures(g.names, &id))
            .map(|[small, _]| small)
            .unwrap_or_default(),
    }
}

/// An item's large picture and what is said of it.
fn about(g: &Game, c: Choice) -> [String; 2] {
    if let Choice::Item(ms::BuildPick::Design(d)) = c {
        let Some(d) = design(g, d) else {
            return Default::default();
        };
        let (picture, class) = match d.kind {
            moo3_sim::fleet::HullKind::Orbital => ("SystemShips", 0),
            moo3_sim::fleet::HullKind::System => ("SystemShips", 1),
            moo3_sim::fleet::HullKind::Star => ("StarShips", 2),
        };
        let mission = d.mission as usize;
        let values = [
            (
                "hullType",
                g.word(&format!("TAHULL{:02}", d.hull_size - 1), ""),
            ),
            ("shipClass", g.list_or("SCLSS", class, "")),
            ("missionType", g.list_or("MISNL", mission, "")),
            ("missionDesc", g.list_or("MISND", mission, "")),
        ];
        return [picture.into(), g.fill("BQSHPDSC", "", &values)];
    }
    let id = tech(g, c).unwrap_or_default();
    let picture = ms::tech_pictures(g.names, &id).map(|[_, large]| large);
    [
        picture.unwrap_or_else(|| "pic_techwidget".into()),
        g.names.tech_texts.get(&id).cloned().unwrap_or_default(),
    ]
}

/// The build item an order of `count` makes.
fn item(g: &Game, c: Choice, count: u8) -> Option<BuildItem> {
    let me = g.me()?;
    match c {
        Choice::Item(ms::BuildPick::Design(d)) => g.state.ship_item(me, d, count).ok(),
        Choice::Item(ms::BuildPick::Troop(k)) => {
            ms::unit_item(g.state, g.state.empire(me)?, usize::from(k), count)
        }
        Choice::Building(tag) => {
            let item = g.state.building_item(me, g.star_id(), g.orbit, tag);
            item.ok().map(|(i, _)| i)
        }
    }
}

/// Whether the planet has room for one more orbital: it holds three, and
/// three more for each moon (slots 157 and 158, read at `0x665b60`).
fn orbital_room(g: &Game, p: &Planet) -> bool {
    let me = g.me();
    let mut there = moo3_sim::fleet::Stations::default();
    let ships = g.state.fleets.ships.iter().filter(|s| !s.gone);
    for s in ships.filter(|s| Some(s.owner) == me) {
        if design(g, s.design).is_some_and(|d| d.kind == HullKind::Orbital) {
            there.add(s, 1);
        }
    }
    let room = 3 * p.moons.len() as i64 + 3;
    me.is_some_and(|me| there.at(me, g.star_id(), g.orbit) < room)
}

/// What a queue of the planet `p`, as this turn's orders leave it, still
/// takes: buildings (`0x666020`), then for the military queue ground units
/// and ships.
fn offers(g: &Game, p: &Planet, which: u8) -> Vec<Choice> {
    let me = g.me().and_then(|id| g.state.empire(id));
    let (Some(e), Some(rules)) = (me, g.state.races.as_deref()) else {
        return Vec::new();
    };
    let want = [Queue::Military, Queue::Planetary][usize::from(which.min(1))];
    let picks = match which {
        0 => ms::build_picks(g.state, e, p),
        _ => Vec::new(),
    };
    let (units, mut ships): (Vec<_>, Vec<_>) = picks
        .into_iter()
        .partition(|p| matches!(p, ms::BuildPick::Troop(_)));
    if which == 0 && !orbital_room(g, p) {
        ships.retain(|s| match s {
            ms::BuildPick::Design(d) => design(g, *d).is_some_and(|d| d.kind != HullKind::Orbital),
            ms::BuildPick::Troop(_) => true,
        });
    }
    // Ground units are technologies like the buildings, so the two share
    // the order of the technologies' map (`0x55be80`, `0x666020`).
    let unit = |id: &str| {
        let kind = moo3_sim::ground::UNIT_TECH
            .iter()
            .position(|t| *t == Some(id))?;
        let pick = ms::BuildPick::Troop(u8::try_from(kind).ok()?);
        units.contains(&pick).then_some(Choice::Item(pick))
    };
    let taken = g.state.building_offers(e.id, g.star, p, want);
    let building = |a: &moo3_sim::projects::AppRule| {
        let tag = Tag::new(&a.id);
        taken.contains(&tag).then_some(Choice::Building(tag))
    };
    let mut apps: Vec<_> = rules.research.applications.iter().collect();
    apps.sort_by_cached_key(|a| ms::map_key(&a.id));
    let known = apps
        .into_iter()
        .filter_map(|a| unit(&a.id).or_else(|| building(a)));
    known.chain(ships.into_iter().map(Choice::Item)).collect()
}

/// Whether the planet sends its gift, with this turn's orders.
fn gift_on(g: &Game, p: &Planet) -> bool {
    let last = g.queued.iter().rev().find_map(|c| match c {
        Command::SetGift { star, orbit, on } if *star == g.star_id() && *orbit == g.orbit => {
            Some(*on)
        }
        _ => None,
    });
    last.unwrap_or(p.budget.gift_on)
}

impl PlanetScreen {
    pub(super) fn economics<'a>(&self, g: &Game<'a>) -> Option<Vec<Layer<'a>>> {
        let p = self.standing(g)?;
        let mut l = Layer::seated(g, ms::ECONOMICS_PANEL, AT)?;
        let size = l.area("PlEcnPn2")?.size;
        l.under = Some(("b5iii_wb_1pb", AT, size));
        l.hide(&["DEADestR", "DEACnTmp", "Thumb"]);
        // Its heading stands a little into it.
        l.view.shift.insert("ToPF1Btn".into(), [0.0, 2.0]);
        info::income(&mut l, &p, true);
        self.revenue(g, &p, &mut l);
        self.queues(g, &p, &mut l);
        let mut out = vec![l];
        if let Some(which) = self.list_held() {
            let (strut, _, y) = STRUTS[usize::from(which.min(1))];
            match self.sliding_list(g) {
                Some(slab) => out.push(slab),
                None => out.extend(self.build_list(g, &p, which)),
            }
            let mut l = Layer::seated(g, strut, [LIST_AT[0] - 10.0, y])?;
            // Its picture is wider than its rect, which cuts it.
            let (node, a) = (l.layout.roots().next()?, l.areas().into_iter().next()?);
            l.hide(&[&a.name]);
            let what = Extra::Row {
                layout: l.layout,
                node,
                at: a.at,
                view: Box::default(),
            };
            let clip = Some((a.at, [a.at[0] + a.size[0], a.at[1] + a.size[1]]));
            l.parts.push(Part { what, clip });
            out.push(l);
        }
        Some(out)
    }

    fn revenue(&self, g: &Game, p: &Planet, l: &mut Layer) {
        let r = ms::revenue(g.state, g.star, p, g.queued);
        let x = r.expenses;
        for (at, n) in [
            ("17,25", r.gdp),
            ("17,39", r.tax),
            ("17,53", r.trade),
            ("17,67", r.grants),
            ("39,86", r.income()),
            ("17,108", x.production),
            ("17,122", x.maintenance),
            ("17,136", x.pollution),
            ("17,150", x.gift),
            ("39,171", x.total()),
            ("16,194", r.start),
            ("16,210", r.end()),
        ] {
            // The sums and the bank are shortened sooner than their parts.
            let sum = ["39,86", "39,171", "16,194", "16,210"].contains(&at);
            let from = if sum { TOTALS } else { PARTS };
            l.text(&format!("RevnuRct/@{at}#2"), ms::amount(g.names, n, from));
        }
        let rate = ms::planet_tax_percent(p, g.star, g.queued);
        l.text("Outline/EUINRect@16,0", format!("{rate}%"));
        l.view.checks.insert("GiftEmpR".into(), gift_on(g, p));
        let ai = ms::viceroy_on(p, g.star, g.queued);
        l.view.checks.insert(ms::ECON_AI.into(), ai);
        l.view
            .radio
            .insert("FndVwByR".into(), usize::from(self.by_money));
    }

    /// BUILD QUEUES and FUNDING LEVELS.
    fn queues(&self, g: &Game, p: &Planet, l: &mut Layer) {
        let funding = spending::funding(g.state, p, &p.budget.shares);
        let funds = self.funds(g, p);
        build_queues(g, p, &funding, l);
        for (k, (slider, category, _)) in ms::FUNDING.iter().enumerate() {
            let (figure, sign) = FIGURES[k];
            l.text(figure, funds.words(*category, self.by_money, g.names));
            if !funding.idle[*category] {
                l.hide(&[sign]);
            }
            let queue = match *category {
                spending::MILITARY => Some(&p.ship_queue),
                spending::PLANETARY => Some(&p.planet_queue),
                spending::IMPROVEMENTS => Some(&p.improvement_queue),
                _ => None,
            };
            if queue.is_some_and(|q| !q.is_empty()) {
                l.view
                    .pictures
                    .insert(sign.into(), "ico_Fund_exclam".into());
            }
            let Some(a) = l.area(slider) else { continue };
            // A thumb being dragged takes its bar along; the figures wait
            // until it is let go.
            let along = match self.held {
                Some(Held::Thumb {
                    category: held,
                    now,
                    ..
                }) if held == *category => now,
                _ => funds.along(*category, a.size[0]),
            };
            let strain = if INDUSTRIAL.contains(category) {
                Some(funding.strain[0])
            } else {
                (*category == spending::RESEARCH).then_some(funding.strain[1])
            };
            if let Some(s) = strain {
                let at = [a.at[0], a.at[1] + 1.0];
                l.part(Extra::Fill(STRAINS[s], at, [along.round(), 18.0]));
            }
            let thumb = [a.at[0] + along.round() - HALF, a.at[1] + 1.0];
            l.part(Extra::Picture("pic_sliderarrow01".into(), thumb));
            let k8 = *category as u8;
            l.spots.push((Act::Bar(k8), a.at, a.size));
            l.spots.push((Act::Thumb(k8), thumb, [2.0 * HALF; 2]));
            for (x, up) in [(-13.0, false), (a.size[0], true)] {
                let at = [a.at[0] + x, a.at[1]];
                l.spots.push((Act::Funding(k, up), at, [13.0, a.size[1]]));
            }
        }
        if let Some(which) = self.list_held() {
            let name = STRUTS[usize::from(which.min(1))].1;
            l.view.buttons.insert(name.into(), 2);
        }
    }

    /// ITEMIZED BUILD LIST: the queue's first three, what it can take,
    /// and the picked one's particulars.
    fn build_list<'a>(&self, g: &Game<'a>, p: &Planet, which: u8) -> Option<Layer<'a>> {
        let queue = if which == 0 {
            &p.ship_queue
        } else {
            &p.planet_queue
        };
        let mut l = Layer::seated(g, ms::BUILD_QUEUE_SCREEN, LIST_AT)?;
        l.hide(&["BItmsTre"]);
        if which == 0 {
            let on = ms::repeat_on(p, g.star, g.queued);
            l.view.checks.insert(ms::REPEAT_LOCK.into(), on);
            // Set by the game (`0x5768c6`).
            let lock = "but_lock-i".to_owned();
            l.view.pictures.insert(ms::REPEAT_LOCK.into(), lock);
        } else {
            l.hide(&[ms::REPEAT_LOCK]);
        }
        for (k, rect) in ms::BUILD_ENTRIES.iter().enumerate() {
            let entry = queue.get(k);
            let picked = entry.is_some() && self.entry == Some(k as u8);
            l.view
                .fades
                .insert((*rect).into(), f32::from(u8::from(picked)));
            let picture = entry.map(|i| icon(g, choice_of(i))).unwrap_or_default();
            l.view.pictures.insert(format!("{rect}/TechIcnR"), picture);
            l.text(
                rect,
                entry
                    .map(|i| name(g, choice_of(i), i.count))
                    .unwrap_or_default(),
            );
            if entry.is_some_and(|i| i.scrap) {
                l.view.colours.insert((*rect).into(), SCRAPPED);
            }
            if let Some(a) = l.area(rect).filter(|_| entry.is_some()) {
                l.spots.push((Act::Entry(k as u8), a.at, a.size));
            }
        }
        // An item's line and those in its branch each have their own.
        let row = template(g, "Planet_BuildQueueItem")?;
        let branch = template(g, "Planet_BQItem_Branch")?;
        let mut rows = Vec::new();
        let offered = offers(g, p, which);
        let build = self.build.filter(|(c, _)| offered.contains(c));
        for c in offered {
            let several = matches!(c, Choice::Item(_));
            let mut line = |of, x: f32, count: u8, act: Act, lit: bool| {
                let mut r = Row::new(of, x, 19.0);
                r.text("BldQItmR", name(g, c, count));
                r.lit("BldQItmR", lit);
                r.act = Some(act);
                rows.push(r);
            };
            let open = self.opened.contains(&c);
            let picked = |n: u8| build == Some((c, n));
            line(row, 8.0, 1, Act::Build(c, 1), picked(GROUP));
            if open {
                for n in COUNTS {
                    line(branch, 14.0, n, Act::Number(c, n), picked(n));
                }
                // The branch starts at its item's foot, a pixel before the
                // next line would.
                let at = rows.len() - COUNTS.len();
                rows[at..].iter_mut().for_each(|r| r.lift = 1.0);
            }
            if several {
                let at = rows.len() - 1 - if open { COUNTS.len() } else { 0 };
                rows[at].edge = Some(Act::Branch(c));
                rows[at]
                    .over
                    .push(Extra::Arrow(open, [if open { -8.0 } else { -7.0 }, 5.0]));
            }
        }
        l.rows(ms::BUILD_ITEMS, self.bar_of(ms::BUILD_ITEMS), rows);
        let entry = self.entry.and_then(|k| queue.get(usize::from(k)));
        // What was picked last still shows once it is out of the queue, or
        // offered no more: only a pick writes there (`0x5754b0`).
        let last = entry.or(self.scrapped.as_ref());
        let shown = match (last, self.build) {
            (Some(i), _) => Some((choice_of(i), i.clone())),
            (None, Some((c, n))) => item(g, c, n.max(1)).map(|i| (c, i)),
            _ => None,
        };
        let mut picture = String::new();
        if let Some((c, i)) = &shown {
            let [large, words] = about(g, *c);
            picture = large;
            l.text(TEXT_LIST, words);
            let values = [
                ("cost", i.cost.to_string()),
                ("turnsToBuild", i.min_turns.to_string()),
            ];
            let or = "Cost: %cost% PP, Min. turns to build: %turnsToBuild%";
            l.text("BldQCstR", g.fill("PLTBQCST", or, &values));
        }
        l.view.pictures.insert("IBmapRct".into(), picture);
        l.view
            .scroll
            .insert(TEXT_LIST.into(), self.bar_of(TEXT_LIST));
        let (key, or) = match last {
            Some(i) if i.scrap => ("BQUNSCRP", "UNSCRAP ITEM"),
            Some(_) => ("BQSCRAP", "SCRAP ITEM"),
            None => ("BQBUILD", "BUILD ITEM"),
        };
        l.text(ms::BUILD_ITEM, g.word(key, or));
        if entry.is_none() && (build.is_none() || queue.len() >= PLACES) {
            l.view.buttons.insert(ms::BUILD_ITEM.into(), 3);
        }
        Some(l)
    }

    pub(super) fn pick_build(&mut self, c: Choice, count: u8) {
        self.build = Some((c, count));
        self.entry = None;
        self.scrapped = None;
        self.scroll.remove(TEXT_LIST);
    }

    /// Opens or folds an item's branch of numbers.
    pub(super) fn branch_of(&mut self, c: Choice) {
        match self.opened.iter().position(|o| *o == c) {
            Some(i) => drop(self.opened.remove(i)),
            None => self.opened.push(c),
        }
    }

    /// A press on a queue's entry: it is picked. A right one with Shift
    /// down does what SCRAP ITEM does to it (`0x575a80`; without Shift it
    /// does nothing, `0x6e4b80`), and so does the second press of a double
    /// click (`last` is what the first was on; `0x5756d0` presses
    /// the button).
    pub(super) fn entry(&mut self, g: &Game, k: u8, right: bool, last: Option<Act>) -> Done {
        if right && !g.shift {
            return Done::Stay;
        }
        self.build = None;
        self.scrapped = None;
        self.scroll.remove(TEXT_LIST);
        self.entry = Some(k);
        if right || last == Some(Act::Entry(k)) {
            return self.build_or_scrap(g);
        }
        self.clicked = Some(Act::Entry(k));
        Done::Stay
    }

    /// Scraps an entry by its picture; what is picked in the open build
    /// list stays so.
    pub(super) fn scrap_pictured(&mut self, g: &Game, queue: u8, k: u8) -> Done {
        let shown = self.scrapped.clone();
        let held = (self.queue.replace(queue), self.entry.replace(k));
        let done = self.build_or_scrap(g);
        (self.queue, self.entry) = held;
        self.scrapped = shown;
        done
    }

    fn open_queue(&mut self, which: Option<u8>) {
        self.queue = which;
        self.build = None;
        self.entry = None;
        self.scrapped = None;
        self.opened.clear();
        self.scroll.clear();
    }

    pub(super) fn economics_button(&mut self, g: &Game, a: &Area) -> Option<Done> {
        if let Some(k) = list_tab(&a.name) {
            let which = Some(k as u8);
            self.open_queue(which.filter(|w| self.queue != Some(*w)));
            return Some(Done::Stay);
        }
        match a.name.as_str() {
            "RBtnR001" => self.by_money = false,
            "RBtnR002" => self.by_money = true,
            "CloseRct" => self.open_queue(None),
            "GiftEmpR" => {
                let p = g.planet()?;
                return Some(Done::Order(Command::SetGift {
                    star: g.star_id(),
                    orbit: g.orbit,
                    on: !gift_on(g, p),
                }));
            }
            ms::REPEAT_LOCK => return Some(ms::repeat_order(g.state, g.at(), g.queued).into()),
            ms::BUILD_ITEM => return Some(self.build_or_scrap(g)),
            _ => return None,
        }
        Some(Done::Stay)
    }

    /// BUILD ITEM, or SCRAP ITEM or UNSCRAP ITEM with an entry of the
    /// queue picked (`0x5750e0`).
    pub(super) fn build_or_scrap(&mut self, g: &Game) -> Done {
        let (Some(queue), Some(mut p)) = (self.queue, ordered(g)) else {
            return Done::Stay;
        };
        let (star, orbit) = (g.star_id(), g.orbit);
        let held = queue_of(&mut p, queue).len();
        if let Some(at) = self.entry {
            let Some(item) = queue_of(&mut p, queue).get(usize::from(at)) else {
                self.entry = None;
                return Done::Stay;
            };
            // What points went into is marked, and stays picked; the rest
            // goes at once.
            if item.progress > 0 {
                return Done::Order(Command::ScrapBuild {
                    star,
                    orbit,
                    queue,
                    at,
                    on: !item.scrap,
                });
            }
            // The list of what can be built is made anew (`0x57545a`), its
            // branches folded; an entry only marked leaves it (`0x57538e`).
            // The particulars and the button's words stay as they were.
            self.scrapped = Some(item.clone());
            self.entry = None;
            self.opened.clear();
            return Done::Order(Command::RemoveBuild {
                star,
                orbit,
                queue,
                at,
            });
        }
        // A building just ordered is no longer offered.
        let offered = |c: &Choice| offers(g, &p, queue).contains(c);
        let picked = self.build.filter(|(c, _)| held < PLACES && offered(c));
        let Some((c, count)) = picked.map(|(c, n)| (c, n.max(1))) else {
            return Done::Stay;
        };
        // So it is once what was built is offered no more (`0x5752ac`).
        if matches!(c, Choice::Building(_)) {
            self.opened.clear();
        }
        Done::Order(match c {
            Choice::Item(ms::BuildPick::Design(design)) => Command::BuildShips {
                star,
                orbit,
                design,
                count,
            },
            Choice::Item(ms::BuildPick::Troop(kind)) => Command::RecruitTroops {
                star,
                orbit,
                kind,
                count,
            },
            Choice::Building(tech) => Command::BuildBuilding {
                star,
                orbit,
                tech,
                at: u8::MAX,
            },
        })
    }
}
