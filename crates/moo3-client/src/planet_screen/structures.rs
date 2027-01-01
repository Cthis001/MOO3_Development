//! PLANETARY INFRASTRUCTURE (`0x583430`): the planet's own buildings,
//! then a block a region of its people, buildings and economy areas and
//! what is zoned for it (`0x5815e0`), and the picked line's particulars.

use super::military::tech_name;
use super::*;
use moo3_core::Fixed;
use moo3_sim::demolition::{Condemned, NOWHERE};
use moo3_sim::economy::{shown_calm, AreaFigures, AreaKind};
use moo3_sim::modifiers::Tag;
use moo3_sim::shipyard::BuildItem;
use moo3_sim::system::Region;
use moo3_sim::zoning;

/// A line that can be picked. Regions are picked by their heading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Line {
    Region(u8),
    /// A building, and the region its line is in.
    Building(Tag, Option<u8>, u8),
    Area(u8, u8),
    /// A place zoned for an area, and its region.
    Request(u8, u8),
    /// A place in the improvement queue.
    Improvement(u8),
    /// A special, by its place among its region's or the planet's.
    Special(Option<u8>, u8),
}

impl Line {
    fn region(self) -> Option<u8> {
        match self {
            Line::Region(r) | Line::Area(r, _) | Line::Request(_, r) => Some(r),
            Line::Building(_, r, _) | Line::Special(r, _) => r,
            Line::Improvement(_) => None,
        }
    }
}

/// What the panel's foot asks for: its words and its button's (`+0x68` of
/// the button). A region, an area and a zoned place set it; any other line
/// leaves it as it was (`0x580c0f`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Asks {
    #[default]
    Add,
    Change,
    Replace,
}

/// What last set whether that button works.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Last {
    /// A line picked, or nothing yet.
    #[default]
    Picked,
    /// A kind picked in the box (`0x583270`).
    Offered,
    /// A zoned place taken back.
    Cleared,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Foot {
    asks: Asks,
    last: Last,
    /// The PLANETARY: heading was clicked: no line is picked any more and the
    /// planet's own block is lit, but all else stays as the last line left it.
    planetary: bool,
}

/// Where the panel goes, and the bar that ties it to its heading.
pub(super) const AT: [f32; 2] = [67.0, 151.0];
pub(super) const STRUT_AT: [f32; 2] = [541.0, 293.0];

const PEOPLE_MOODS: [&str; 6] = [
    "ico_plnts_stable2",
    "ico_plnts_unrest2",
    "ico_plnts_unrest2",
    "ico_plnts_unrest2",
    "ico_plnts_revolt2",
    "ico_plnts_stable2",
];
const TERRAINS: [&str; 3] = ["Icon_TerrPlain", "Icon_TerrBrok", "Icon_TerrMount"];
const DENSITIES: [(&str, &str); 5] = [
    ("ECOVSPRS", "Very Sparse"),
    ("ECOSPRSE", "Sparse"),
    ("ECOAVERG", "Average"),
    ("ECODENSE", "Dense"),
    ("ECOVDENS", "Very Dense"),
];
/// The areas' small pictures in the list and large ones beside it
/// (`0x90fb7c`), by kind.
const AREA_ICONS: [&str; 9] = [
    "",
    "ico_plnts_foodprod",
    "ico_plnts_minprod",
    "ico_plnts_industry",
    "Icon_researchpoints",
    "ico_dea_govt",
    "ico_dea_military",
    "ico_dea_rec",
    "",
];
const AREA_PICTURES: [&str; 9] = [
    "",
    "Ecological",
    "Mining",
    "Manufacturing",
    "Research",
    "Governmental",
    "Infantry",
    "Recreation",
    "TFAstEng",
];
/// A picked block's ground, the colour of its tile (`c4vii_2pb`).
const LIT: [u8; 4] = [110, 203, 250, 255];
/// The names of areas marked to go, and of forces to break up.
const MARKED: [u8; 3] = [200, 0, 0];

/// What the drop-down offers (`PLTDEACF`): the seven kinds of area.
pub(super) fn offer_names(g: &Game) -> Vec<String> {
    let me = g.me().and_then(|id| g.state.empire(id));
    (1..=7u8)
        .map(|kind| {
            let cost = me.and_then(|e| ms::area_cost(g.state, e, kind));
            let name = g.names.area_kinds.get(usize::from(kind));
            let values = [
                ("DEA", name.cloned().unwrap_or_default()),
                ("cost", cost.unwrap_or_default().to_string()),
            ];
            g.fill("PLTDEACF", "%DEA%, %cost% PP", &values)
        })
        .collect()
}

pub(super) fn offer_index(_g: &Game, i: usize) -> usize {
    i.min(6)
}

/// What an area made on its last turn (`0x5815e0`), a picture and a figure
/// each, from left to right. The original puts the first it adds furthest
/// right, and the calming before those. `calm` is what each of the planet's
/// areas of the kind takes off its unrest.
pub(super) fn makes(kind: AreaKind, m: &AreaFigures, calm: i64) -> Vec<(&'static str, String)> {
    let made = |icon| vec![(icon, format!("+{}", m.made.round()))];
    let calms = ("ico_plnts_revolt2", format!("-{calm}"));
    match kind {
        AreaKind::Farm => made(AREA_ICONS[1]),
        AreaKind::Mine => made(AREA_ICONS[2]),
        AreaKind::Industry => {
            let parts = [
                ("ico_plnts_cement", "+", m.made.round()),
                (AREA_ICONS[2], "-", m.minerals.round()),
                (AREA_ICONS[1], "-", m.food.round()),
            ];
            let some = parts.into_iter().filter(|p| p.2 != 0);
            some.map(|(icon, sign, v)| (icon, format!("{sign}{v}")))
                .collect()
        }
        AreaKind::Research => made("ico_plnts_ttubes"),
        AreaKind::Government => {
            let share = (m.infrastructure * Fixed::from_int(100)).round();
            vec![(AREA_ICONS[3], format!("+{share}%")), calms]
        }
        AreaKind::Military => vec![("ico_dea_military", String::new()), calms],
        AreaKind::Recreation => vec![("ico_plnts_au", String::new()), calms],
        AreaKind::Spaceport => made("ico_plnts_au"),
    }
}

/// How many more areas a region has room for: two places, less its own
/// areas and those zoned for it.
fn room(p: &Planet, region: u8) -> usize {
    let r = p.body.regions.get(usize::from(region));
    let built = r.map_or(2, |r| r.areas.0[..2].iter().flatten().count());
    let zones = p
        .zones
        .iter()
        .filter(|z| z.kind != 0 && z.state != zoning::BUILT && z.region == region);
    2usize.saturating_sub(built + zones.count())
}

impl PlanetScreen {
    pub(super) fn structures<'a>(&self, g: &Game<'a>) -> Option<Vec<Layer<'a>>> {
        let p = ms::own_planet(g.state, g.player, g.star, g.orbit, g.queued)?;
        let strut = Layer::seated(g, "Planetary_structures_strut", STRUT_AT)?;
        let mut l = Layer::seated(g, ms::STRUCTURES_PANEL, AT)?;
        l.hide(&["BldgList"]);
        let rows = self.structure_rows(g, &p, l.layout)?;
        l.rows(ms::STRUCTURE_LIST, self.bar_of(ms::STRUCTURE_LIST), rows);
        let names = offer_names(g);
        let offer = names.get(offer_index(g, self.offer)).cloned();
        l.text(ms::AREA_BOX, offer.unwrap_or_default());
        // What the two buttons do with the picked line.
        let add = ("PLADDTOR", "Add the following DEA to selected region:");
        let replace = ("PLREPTOT", "Replace this DEA with the selected type:");
        let change = (
            "PLCHGTOT",
            "Change the DEA in progress to the selected type:",
        );
        let (key, or) = match self.foot.asks {
            Asks::Add => add,
            Asks::Change => change,
            Asks::Replace => replace,
        };
        let (can, remove) = (self.adds(g, &p), self.removes(&p));
        l.text("EUINRect@57,315", g.word(key, or));
        let (key, or) = if self.foot.asks == Asks::Add {
            ("PLADDDEA", "ADD TO REGION")
        } else {
            ("PLCHGDEA", "CHANGE TYPE")
        };
        l.text(ms::ADD_TO_REGION, g.word(key, or));
        let marked = match self.line {
            Some(Line::Area(r, s)) => {
                let r = p.body.regions.get(usize::from(r));
                r.is_some_and(|r| r.marked[usize::from(s)].is_some())
            }
            Some(Line::Building(tag, r, k)) => marked(&p, tag, r, k).1,
            _ => false,
        };
        let (key, or) = if marked {
            ("PLCANREM", "CANCEL REMOVE")
        } else {
            ("PLREMITM", "REMOVE THIS ITEM")
        };
        l.text(ms::REMOVE_STRUCTURE, g.word(key, or));
        for (name, on) in [(ms::ADD_TO_REGION, can), (ms::REMOVE_STRUCTURE, remove)] {
            if !on {
                l.view.buttons.insert(name.into(), 3);
            }
        }
        self.structure_details(g, &p, &mut l);
        Some(vec![strut, l])
    }

    /// A line picked: a region, an area or a zoned place says what the foot
    /// asks for, and an area to be replaced shows its new kind in the box.
    pub(super) fn pick_line(&mut self, g: &Game, line: Line) {
        self.line = Some(line);
        self.foot.last = Last::Picked;
        self.foot.planetary = false;
        match line {
            Line::Region(_) => self.foot.asks = Asks::Add,
            Line::Request(..) => self.foot.asks = Asks::Change,
            Line::Area(r, slot) => {
                self.foot.asks = Asks::Replace;
                let p = ms::own_planet(g.state, g.player, g.star, g.orbit, g.queued);
                let region = p.and_then(|p| p.body.regions.get(usize::from(r)).cloned());
                let new = region.and_then(|r| r.marked[usize::from(slot)]);
                if let Some(kind @ 1..=7) = new {
                    self.offer = usize::from(kind) - 1;
                }
            }
            Line::Building(..) | Line::Improvement(_) | Line::Special(..) => {}
        }
    }

    /// A click on the PLANETARY: heading (`0x5802b0`).
    pub(super) fn pick_planetary(&mut self) {
        self.foot.planetary = true;
    }

    /// A kind picked in the box, which works out anew whether the foot's
    /// button works.
    pub(super) fn pick_offer(&mut self, i: usize) {
        self.offer = i;
        self.foot.last = Last::Offered;
    }

    /// Whether ADD TO REGION, or CHANGE TYPE, works.
    fn adds(&self, g: &Game, p: &Planet) -> bool {
        // Bioharvesting where farms cannot work for those who live there.
        let barren = |r: Option<usize>| {
            let figures = moo3_sim::homeworld::region_figures(g.state, p);
            let here = r.and_then(|r| figures.get(r));
            offer_index(g, self.offer) == 0 && here.is_some_and(|f| !f.farms_reach)
        };
        let line = match self.foot {
            Foot {
                planetary: true,
                last: Last::Offered,
                ..
            } => None,
            _ => self.line,
        };
        match (self.foot.last, line) {
            (Last::Cleared, _) => false,
            (Last::Picked, Some(Line::Region(r))) => room(p, r) > 0 && !barren(Some(r.into())),
            (Last::Picked, Some(l @ Line::Request(..))) => !barren(l.region().map(usize::from)),
            (Last::Picked, line) => matches!(line, Some(Line::Area(..))),
            (Last::Offered, Some(l @ (Line::Area(..) | Line::Request(..)))) => {
                !barren(l.region().map(usize::from))
            }
            (Last::Offered, line) => match line.and_then(Line::region) {
                Some(r) => room(p, r) > 0 && !barren(Some(r.into())),
                None => true,
            },
        }
    }

    /// Whether REMOVE THIS ITEM works: not for a structure that goes with
    /// its area.
    fn removes(&self, p: &Planet) -> bool {
        match self.line.filter(|_| !self.foot.planetary) {
            None | Some(Line::Region(_) | Line::Special(..)) => false,
            Some(Line::Area(..) | Line::Request(..) | Line::Improvement(_)) => true,
            Some(Line::Building(_, r, k)) => {
                let region = r.and_then(|r| p.body.regions.get(usize::from(r)));
                let slot = k.checked_sub(100).map(|k| usize::from(k / 30));
                let area = region.zip(slot).and_then(|(r, s)| r.marked.get(s).copied());
                area.flatten().is_none()
            }
        }
    }

    /// The list's rows, block by block.
    fn structure_rows<'a>(
        &self,
        g: &Game<'a>,
        p: &Planet,
        layout: &'a Layout,
    ) -> Option<Vec<Row<'a>>> {
        let node = |name: &str| Some((layout, rect_named(layout, name)?));
        let (head, item, sub, effect) = (
            node("RegInfoR")?,
            node("RgDEATmp")?,
            node("BldngTmp")?,
            node("PrdFXTmp")?,
        );
        let request = template(g, "Planet_DEARequest_Template")?;
        let improving = template(g, "Planet_EconBuildItem_Template")?;
        let picked = |line: Line| self.line == Some(line) && !self.foot.planetary;
        let large = |name: String, icon: &str, line: Option<Line>| {
            let mut r = Row::new(item, 0.0, 30.0);
            r.text("DEANameR", name);
            r.view.sizes.insert("DEANameR".into(), [170.0, 18.0]);
            r.picture("DEAIconR", icon);
            r.view.hide.push("DEAEffxR".into());
            r.lit("RgDEATmp", line.is_some_and(picked));
            r.act = line.map(Act::Structure);
            r
        };
        let small = |name: String, line: Option<Line>| {
            let mut r = Row::new(sub, 0.0, 19.0);
            r.text("BldgNmeR", name);
            r.lit("BldngTmp", line.is_some_and(picked));
            r.act = line.map(Act::Structure);
            r
        };
        // A building, its name red when it is to be pulled down, by itself
        // or with its area (`0x580ea0`).
        let building = |b: Tag, region: Option<u8>, k: u8, goes: bool| {
            let line = Some(Line::Building(b, region, k));
            let (mut r, name) = match k {
                0..100 => (large(tech_name(g, b), "", line), "DEANameR"),
                _ => (small(tech_name(g, b), line), "BldgNmeR"),
            };
            if goes || marked(p, b, region, k).1 {
                r.view.colours.insert(name.into(), MARKED);
            }
            r
        };
        // How far along a queued item is, and the turns it still takes.
        let funds = moo3_sim::spending::funding(g.state, p, &p.budget.shares);
        let money = funds.money[moo3_sim::spending::IMPROVEMENTS];
        let progress = |r: &mut Row<'a>, k: usize, area: bool, bar: [f32; 2]| {
            let Some(i) = p.improvement_queue.get(k) else {
                r.view
                    .hide
                    .extend(["BldProgR", "TrnsLftR"].map(String::from));
                return;
            };
            let turns = economics::improvement_turns(g, p, k);
            let words = economics::turns_said(g.state.edition, area, money, k, turns)
                .map(|t| g.fill("BQDEATRN", "%turnsLeft% turns", &[("turnsLeft", t)]));
            r.text("TrnsLftR", words.unwrap_or_default());
            r.over.push(economics::bar(i, bar));
        };
        let figures = moo3_sim::homeworld::region_figures(g.state, p);
        let special = |s: &moo3_sim::specials::Special| {
            let key = s.name.to_string();
            let key = key.trim_matches(|c: char| c == '\0' || c == ' ');
            g.word(key, key)
        };
        // One that has lost its name, as an event's does when it is found,
        // has no line (`0x5815e0`).
        let named = |(_, s): &(usize, &moo3_sim::specials::Special)| {
            s.name != moo3_sim::specials::name_tag("")
        };
        let mut blocks: Vec<(Option<u8>, Vec<Row<'a>>)> = Vec::new();
        // PLANETARY: its specials, its buildings, and the improvements
        // under way.
        let mut rows = Vec::new();
        let mut r = Row::new(head, 0.0, 31.0);
        r.text("RegInfoR", g.word("PSTRPLNT", "PLANETARY:"));
        r.view.hide = ["TrrnTypR", "FertLvlR"].map(String::from).into();
        r.act = Some(Act::Planetary);
        rows.push(r);
        for (k, s) in p.specials.iter().enumerate().filter(named) {
            let line = Line::Special(None, k as u8);
            rows.push(large(special(s), "Icon_PlanSpec", Some(line)));
        }
        for (k, &b) in p.buildings.iter().enumerate() {
            rows.push(building(b, None, k as u8, false));
        }
        let queue = p.improvement_queue.iter().enumerate();
        let works: Vec<(usize, &BuildItem)> = queue.filter(|(_, i)| planetary(i)).collect();
        if !works.is_empty() {
            let words = g.word("PLTIMPRP", "Planetary Improvements in Progress");
            rows.push(large(words, "ico_plnts_cement", None));
        }
        for (k, i) in works {
            let line = Line::Improvement(k as u8);
            let mut r = Row::new(improving, 0.0, 24.0);
            r.text("BldgNmeR", item_name(g, i));
            r.lit("PltImTmp", picked(line));
            if i.scrap {
                r.view.colours.insert("BldgNmeR".into(), MARKED);
            }
            r.act = Some(Act::Structure(line));
            progress(&mut r, k, false, [232.0, 15.0]);
            rows.push(r);
        }
        blocks.push((None, rows));
        for (i, region) in p.body.regions.iter().enumerate() {
            let n = i as u8;
            let mut rows = Vec::new();
            let values = [("regionNum", (i + 1).to_string())];
            let mut r = Row::new(head, 0.0, 31.0);
            r.text(
                "RegInfoR",
                g.fill("PSTRREGN", "REGION %regionNum%:", &values),
            );
            let terrain = (region.terrain as usize).min(2);
            r.picture("TrrnTypR", TERRAINS[terrain]);
            let density = density(region);
            r.picture("FertLvlR", format!("ico_fertility0{density}"));
            let fertility = figures.get(i).map(|f| g.list_or("PLFRT", f.fertility, ""));
            r.text("FertLvlR", fertility.unwrap_or_default());
            r.act = Some(Act::Structure(Line::Region(n)));
            rows.push(r);
            for (k, s) in region.specials.iter().enumerate().filter(named) {
                let line = Line::Special(Some(n), k as u8);
                rows.push(large(special(s), "Icon_PlanSpec", Some(line)));
            }
            if region.population > Fixed::ZERO {
                let who = region.people.or_else(|| info::own_people(g));
                let name = who.map_or(String::new(), |w| info::people_name(g, w));
                let mood = PEOPLE_MOODS[usize::from(region.unrest_state).min(5)];
                let mut r = large(name, mood, None);
                r.act = Some(Act::Structure(Line::Region(n)));
                rows.push(r);
            }
            for (k, &b) in region.buildings.iter().enumerate() {
                rows.push(building(b, Some(n), k as u8, false));
            }
            for (slot, area) in region.areas.0.iter().enumerate() {
                let Some(area) = area else { continue };
                let code = area.code();
                let line = Line::Area(n, slot as u8);
                let icon = AREA_ICONS.get(usize::from(code)).unwrap_or(&"");
                let mut r = large(ms::area_name(g.names, code), icon, Some(line));
                if region.marked[slot].is_some() {
                    r.view.colours.insert("DEANameR".into(), MARKED);
                }
                // From the right, the last at the row's end.
                let made = makes(*area, &region.kept[slot], shown_calm(p, *area));
                let mut x = 267.0;
                for (icon, words) in made.iter().rev() {
                    x -= if words.is_empty() { 27.0 } else { 53.0 };
                    let mut view = View::default();
                    // The picture keeps its size.
                    view.pictures.insert("PrdFXTmp".into(), String::new());
                    r.over.push(Extra::Picture((*icon).into(), [x, 5.0]));
                    view.texts.insert("PrdFXTmp".into(), words.clone());
                    r.over.push(Extra::Row {
                        layout,
                        node: effect.1,
                        at: [x, 5.0],
                        view: Box::new(view),
                    });
                }
                rows.push(r);
                for (k, &b) in region.area_buildings[slot].iter().enumerate() {
                    // Told apart from the region's own by its place.
                    let place = (100 + 30 * slot + k) as u8;
                    let goes = region.marked[slot].is_some();
                    rows.push(building(b, Some(n), place, goes));
                }
                let held = region.labourers[slot].len();
                if held > 0 {
                    let or = "%FLUs% Organic FLU";
                    let words = g.list_or("FLUCF", if held > 1 { 2 } else { 0 }, or);
                    rows.push(small(words.replace("%FLUs%", &held.to_string()), None));
                }
            }
            for (place, z) in p.zones.iter().enumerate() {
                if z.kind == 0 || z.state == zoning::BUILT || z.region != n {
                    continue;
                }
                let line = Line::Request(place as u8, n);
                let mut r = Row::new(request, 0.0, 30.0);
                r.text("DEANameR", ms::area_name(g.names, z.kind));
                let icon = AREA_ICONS.get(usize::from(z.kind)).unwrap_or(&"");
                r.picture("DEAIconR", *icon);
                let queued = z.state == zoning::QUEUED;
                let or = ["Planned", "In Progress"][usize::from(queued)];
                r.text("DEAStatR", g.list_or("DEABS", usize::from(queued), or));
                r.lit("RgDEATmp", picked(line));
                r.act = Some(Act::Structure(line));
                let k = queued_at(p, place).unwrap_or(usize::MAX);
                progress(&mut r, k, true, [232.0, 20.0]);
                rows.push(r);
            }
            blocks.push((Some(n), rows));
        }
        let lit = match self.foot.planetary {
            true => Some(None),
            false => self.line.map(Line::region),
        };
        let mut out = Vec::new();
        for (region, mut rows) in blocks {
            if lit == Some(region) {
                rows.iter_mut().for_each(|r| r.ground = Some(LIT));
            }
            out.append(&mut rows);
        }
        Some(out)
    }

    /// Selected Item Information (`0x5802b0`, `0x57f570`).
    fn structure_details(&self, g: &Game, p: &Planet, l: &mut Layer) {
        let not = || g.word("CMNNOTAP", "N/A");
        let built = |tag: Tag| {
            let regions = p.body.regions.iter();
            let all = regions.flat_map(|r| {
                let areas = r.area_buildings.iter().flatten();
                r.buildings.iter().chain(areas)
            });
            all.chain(&p.buildings).filter(|b| **b == tag).count()
        };
        let areas = |code: u8| {
            let all = p
                .body
                .regions
                .iter()
                .flat_map(|r| r.areas.0.iter().flatten());
            all.filter(|a| a.code() == code).count()
        };
        let building = |tag: Tag| {
            let tag_words = tag.to_string();
            let id = g.names.tech_id(&tag_words);
            let picture = ms::tech_pictures(g.names, id).map(|[_, large]| large);
            let picture = picture.unwrap_or_else(|| "pic_techwidget".into());
            let words = g.names.tech_texts.get(id).cloned().unwrap_or_default();
            [tech_name(g, tag), built(tag).to_string(), words, picture]
        };
        let area = |code: u8, name: String| {
            let k = usize::from(code);
            let picture = AREA_PICTURES.get(k).unwrap_or(&"");
            let words = g.list_or("DEADP", k, "");
            [name, areas(code).to_string(), words, (*picture).to_owned()]
        };
        let [name, number, words, picture] = match self.line {
            None => Default::default(),
            // A zoned place taken back leaves nothing to tell of.
            Some(_) if self.foot.last == Last::Cleared => {
                let picture = "pic_techwidget".to_owned();
                [String::new(), String::new(), String::new(), picture]
            }
            Some(Line::Region(r)) => {
                let words = region_words(g, p, usize::from(r)).unwrap_or_default();
                [not(), not(), words, AREA_PICTURES[1].into()]
            }
            Some(Line::Building(tag, ..)) => building(tag),
            Some(Line::Area(r, slot)) => {
                let r = p.body.regions.get(usize::from(r));
                let kind = r.and_then(|r| r.areas.0[usize::from(slot)]);
                let code = kind.map_or(0, |a| a.code());
                area(code, ms::area_name(g.names, code))
            }
            Some(Line::Request(place, _)) => {
                let code = zoning::get(p, usize::from(place)).kind;
                area(code, g.list_or("DEARQ", usize::from(code), ""))
            }
            Some(Line::Improvement(k)) => {
                let item = p.improvement_queue.get(usize::from(k));
                match item.map(|i| (i, i.building)) {
                    Some((_, Some((tag, _)))) => building(tag),
                    Some((i, None)) => {
                        let [name, number, words, _] = area(i.design as u8, item_name(g, i));
                        [name, number, words, AREA_PICTURES[8].into()]
                    }
                    None => Default::default(),
                }
            }
            Some(Line::Special(r, k)) => {
                let list = match r {
                    Some(r) => p.body.regions.get(usize::from(r)).map(|r| &r.specials),
                    None => Some(&p.specials),
                };
                let key = list.and_then(|l| l.get(usize::from(k)));
                let key = key.map(|s| s.name.to_string()).unwrap_or_default();
                let key = key.trim_matches(|c: char| c == '\0' || c == ' ');
                let picture = "ICO_SitRep_PlanetarySpecial".to_owned();
                [g.word(key, key), "1".into(), String::new(), picture]
            }
        };
        l.text("ItmNameR", name);
        l.text("ItmQuanR", number);
        l.text(TEXT_LIST, words);
        l.view
            .scroll
            .insert(TEXT_LIST.into(), self.bar_of(TEXT_LIST));
        l.view.bare.push(TEXT_LIST.into());
        // None: the layout's own, black with a white edge.
        let picture = match picture.is_empty() {
            true => "pic_techwidget".into(),
            false => picture,
        };
        l.view.pictures.insert("ItmBmpR".into(), picture);
    }

    pub(super) fn structures_button(&mut self, g: &Game, name: &str, right: bool) -> Option<Done> {
        let here = || ms::own_planet(g.state, g.player, g.star, g.orbit, g.queued);
        let line = self.line.and_then(|l| {
            Some(match l {
                Line::Region(r) => ms::StructureLine::Region(r),
                Line::Area(region, slot) => ms::StructureLine::Area { region, slot },
                Line::Request(place, _) => ms::StructureLine::Request { place },
                Line::Building(tag, r, k) => {
                    let (at, on) = marked(&here()?, tag, r, k);
                    ms::StructureLine::Building(at, on)
                }
                Line::Improvement(k) => ms::StructureLine::Improvement(k),
                Line::Special(..) => return None,
            })
        });
        Some(match name {
            ms::AREA_BOX => {
                if !right {
                    self.menu = Some(Menu::Offer);
                }
                Done::Stay
            }
            ms::ADD_TO_REGION => {
                if !here().is_some_and(|p| self.adds(g, &p)) {
                    return Some(Done::Stay);
                }
                // What it does goes by what the foot asks, not by the line:
                // any line lights its region, which takes the new area.
                let line = match (self.foot.asks, self.line) {
                    // The original goes on with the memory of a line let go.
                    _ if self.foot.planetary => None,
                    (Asks::Add, l) => l.and_then(Line::region).map(ms::StructureLine::Region),
                    (Asks::Change, Some(Line::Request(..)))
                    | (Asks::Replace, Some(Line::Area(..))) => line,
                    _ => None,
                };
                let kind = offer_index(g, self.offer) as u8 + 1;
                let order = ms::structure_order(g.state, g.at(), kind, line, g.queued);
                if order.is_some() {
                    self.foot.last = Last::Picked;
                    if let Some(ms::StructureLine::Region(r)) = line {
                        self.line = Some(Line::Region(r));
                    }
                }
                order.into()
            }
            ms::REMOVE_STRUCTURE => {
                if !here().is_some_and(|p| self.removes(&p)) {
                    return Some(Done::Stay);
                }
                let order = line.and_then(|l| ms::remove_order(g.state, g.at(), l, g.queued));
                self.foot.last = Last::Picked;
                // A zoned place is gone once cleared; its words stay.
                if let Some(Line::Request(_, r)) = self.line {
                    self.line = Some(Line::Region(r));
                    self.foot.last = Last::Cleared;
                }
                order.into()
            }
            _ => return None,
        })
    }
}

/// Where the building of a line stands, and whether it is marked to be
/// pulled down: of several alike in one place the first ones are.
fn marked(p: &Planet, id: Tag, region: Option<u8>, k: u8) -> (Condemned, bool) {
    let (slot, k) = match k.checked_sub(100) {
        Some(k) => (k / 30, k % 30),
        None => (NOWHERE, k),
    };
    let r = region.and_then(|r| p.body.regions.get(usize::from(r)));
    let list = match r {
        None => Some(&p.buildings),
        Some(r) if slot == NOWHERE => Some(&r.buildings),
        Some(r) => r.area_buildings.get(usize::from(slot)),
    };
    let region = region.unwrap_or(NOWHERE);
    let at = Condemned { region, slot, id };
    let before = list.into_iter().flatten().take(usize::from(k));
    let before = before.filter(|b| **b == id).count();
    let marks = p.condemned.iter().filter(|c| **c == at).count();
    (at, before < marks)
}

fn density(r: &Region) -> usize {
    usize::try_from(i64::from(r.ecosystem) + 2)
        .unwrap_or(2)
        .min(4)
}

/// Where in the improvement queue the area zoned at `place` is, if it is
/// queued. Two of a kind in one region take their entries in turn: the
/// original strikes out the entry a line has taken (`0x5815e0`).
pub(super) fn queued_at(p: &Planet, place: usize) -> Option<usize> {
    let z = p.zones.get(place).filter(|z| z.state == zoning::QUEUED)?;
    let same = |o: &&zoning::Zone| (o.kind, o.region, o.state) == (z.kind, z.region, z.state);
    let before = p.zones[..place].iter().filter(same).count();
    let queue = p.improvement_queue.iter().enumerate();
    queue
        .filter(|(_, i)| {
            i.building.is_none() && i.region == Some(z.region) && i.design == u16::from(z.kind)
        })
        .nth(before)
        .map(|(k, _)| k)
}

/// Whether PLANETARY lists a queued improvement (`0x583430`): every one but an
/// economy area, which its region's place shows, and spaceports, which have no
/// place.
fn planetary(i: &BuildItem) -> bool {
    let area = i.building.is_none() && !i.troop;
    !area || i.design == u16::from(AreaKind::Spaceport.code())
}

/// An improvement's name: a building's technology, or an area's kind.
fn item_name(g: &Game, i: &BuildItem) -> String {
    match i.building {
        Some((tag, _)) => tech_name(g, tag),
        None => ms::area_name(g.names, i.design as u8),
    }
}

/// What the panel says of a region (`PREGINFO`).
fn region_words(g: &Game, p: &Planet, i: usize) -> Option<String> {
    let r = p.body.regions.get(i)?;
    let f = moo3_sim::homeworld::region_figures(g.state, p);
    let f = f.get(i)?;
    let tenth = |v: Fixed| format!("{:.1}", v.to_f64());
    let (key, or) = DENSITIES[density(r)];
    let state = usize::from(r.unrest_state);
    let values = [
        ("raceName", info::people_name(g, f.people)),
        (
            "habitatRing",
            g.list_or("PLHAB", usize::from(f.class) + 1, ""),
        ),
        ("currentPop", tenth(r.population)),
        ("maxPop", tenth(f.limit)),
        ("growthRate", tenth(f.growth * Fixed::from_int(100))),
        ("mineEff", tenth(f.mining)),
        ("bioHarvEff", tenth(f.farming)),
        ("unrestLevel", g.list_or("UNRST", state, "")),
        ("unrest", r.unrest.trunc().to_string()),
        ("terrain", g.list_or("TRTYP", r.terrain as usize, "")),
        ("ecoDensity", g.word(key, or)),
        ("fertility", g.list_or("PLFRT", f.fertility, "")),
    ];
    let words = g.fill("PREGINFO", "", &values);
    Some(words.replace('\n', "").replace("%%", "%"))
}
