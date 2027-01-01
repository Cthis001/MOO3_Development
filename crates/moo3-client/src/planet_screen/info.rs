//! The screen itself, and its ENVIRONMENT, PLANET CLASSIFICATIONS and
//! DEMOGRAPHIC INFO panels.

use moo3_core::Fixed;
use moo3_sim::system::{Body, People};

use super::*;
use crate::dev_plans;

/// ENVIRONMENT's drop-down, by its place (it has no name of its own).
pub(super) const SPECIES_BOX: &str = "EUINRect";
/// The two classifications' drop-downs, on the small panel and the larger.
pub(super) const CLASS_BOXES: [&str; 2] = ["PlClsD1R", "PlClsD2R"];

/// The black strip over BACK and the arrows' place.
const STRIP: &str = "BtnMaskR";

/// Whether the button `name` does nothing while a panel is open: the game
/// then puts a still picture (`tSnapshotUINodeRect`, `0x571f00`) in the place
/// of all that is in `PlntView`, BACK, the arrows and RENAME among it.
pub(super) fn stilled(name: &str) -> bool {
    [
        ms::PLANET_BACK,
        ms::PLANET_PREVIOUS,
        ms::PLANET_NEXT,
        "RnmePltR",
    ]
    .contains(&name)
}

/// The income sources' pictures by area kind (`0x5780e0`).
const INCOME_ICONS: [&str; 9] = [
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
/// How far apart they stand.
const INCOME_STEP: f32 = 24.0;

/// The bars' scale on DEMOGRAPHIC INFO's CURRENT POPULATION.
const POPULATION_WIDE: f32 = 265.0;
/// The words of the tab that is shut under them, as the layout has UNREST's.
const SHUT_TAB: [u8; 3] = [123, 123, 123];

/// A climate's place on the environment map (`0x57e290`), from its
/// temperature index (10 to 100, across) and atmosphere (10 to 120, up).
fn map_place([t, a]: [f32; 2], size: [f32; 2]) -> [f32; 2] {
    [
        (t - 10.0) / 90.0 * size[0],
        size[1] - (a - 10.0) / 110.0 * size[1],
    ]
}

/// What an environment map shows: a race's rings, the climate the planet
/// began with and the one it has, and its moons'.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ClimateMap {
    /// The race's ideal.
    pub ideal: Option<[f32; 2]>,
    pub began: [f32; 2],
    pub now: [f32; 2],
    pub moons: Vec<[f32; 2]>,
}

/// The map's size, frame and all.
const MAP: f32 = 127.0;

impl ClimateMap {
    fn of(planet: &Planet, ideal: Option<[f32; 2]>, original: bool) -> ClimateMap {
        let began = |b: &Body| [f32::from(b.temperature_index), f32::from(b.atmosphere)];
        let now = |b: &Body| {
            if original {
                began(b)
            } else {
                moo3_sim::population::climate(b).map(|v| v.to_f64() as f32)
            }
        };
        ClimateMap {
            ideal,
            began: began(&planet.body),
            now: now(&planet.body),
            moons: planet.moons.iter().map(now).collect(),
        }
    }

    /// The map drawn, in the order of `0x57e790`: the ground, the rings,
    /// the two crosses, the frame, then a dot for each moon.
    pub fn image(&self, paint: &mut dyn Painter) -> Image {
        let mut out = Image::new(MAP as u32, MAP as u32);
        let size = [MAP, MAP];
        let mut centred = |name: &str, at: [f32; 2]| {
            if let Some(p) = paint.picture(name) {
                let x = (at[0] - p.width as f32 / 2.0).round() as i64;
                let y = (at[1] - p.height as f32 / 2.0).round() as i64;
                blend(&mut out, &p, [x, y]);
            }
        };
        let middle = [MAP / 2.0, MAP / 2.0];
        centred("pic_habbkg", middle);
        if let Some(ideal) = self.ideal {
            centred("pic_habrings2", map_place(ideal, size));
        }
        centred("pic_x2", map_place(self.began, size));
        centred("pic_x", map_place(self.now, size));
        centred("pic_habitabilityframe", middle);
        for m in &self.moons {
            let at = map_place(*m, size).map(|v| (v - 1.0).clamp(0.0, MAP - 4.0) as i64);
            let mut dot = Image::new(2, 2);
            dot.rgba = [0, 0, 0, 255].repeat(4);
            blend(&mut out, &dot, at);
        }
        out
    }
}

/// `p` laid over `out` with its corner at `at`, by its opacity.
fn blend(out: &mut Image, p: &Image, at: [i64; 2]) {
    for y in 0..i64::from(p.height) {
        for x in 0..i64::from(p.width) {
            let (tx, ty) = (x + at[0], y + at[1]);
            if tx < 0 || ty < 0 || tx >= i64::from(out.width) || ty >= i64::from(out.height) {
                continue;
            }
            let from = ((y * i64::from(p.width) + x) * 4) as usize;
            let to = ((ty * i64::from(out.width) + tx) * 4) as usize;
            let a = u32::from(p.rgba[from + 3]);
            for k in 0..3 {
                let (new, old) = (u32::from(p.rgba[from + k]), u32::from(out.rgba[to + k]));
                out.rgba[to + k] = ((new * a + old * (255 - a) + 127) / 255) as u8;
            }
            out.rgba[to + 3] = out.rgba[to + 3].max(p.rgba[from + 3]);
        }
    }
}

/// The planet's name with a RENAME ordered this turn.
pub(super) fn name_now(g: &Game) -> String {
    let ordered = g.queued.iter().rev().find_map(|c| match c {
        Command::SetPlanetName { star, orbit, name } if (star.0 as usize, *orbit) == g.at() => {
            Some(name.clone())
        }
        _ => None,
    });
    ordered.unwrap_or_else(|| {
        let index = g
            .system()
            .and_then(|s| s.planets.iter().position(|p| p.orbit == g.orbit));
        index.map_or(String::new(), |i| ms::planet_name(g.state, g.star, i))
    })
}

/// A planet in the row along the top of the screen (`0x493c50`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowSpot {
    pub orbit: u8,
    pub at: [f32; 2],
    pub size: f32,
    /// The planet the screen shows.
    pub current: bool,
    /// Another of the viewer's planets, which a click goes to.
    pub own: bool,
    /// Whose colour the ring round it has (`0x493c50`): any empire's, but
    /// not the Guardian's, and not on the planet shown.
    pub mark: Option<EmpireId>,
}

/// How wide a planet of each size is there, before the row's scale.
const ROW_SIZES: [f32; 12] = [
    8.0, 10.0, 13.0, 17.0, 22.0, 28.0, 35.0, 44.0, 55.0, 69.0, 79.0, 83.0,
];
const ROW_SCALE: f32 = 0.4;
/// The row's middle, down the screen.
const ROW_MIDDLE: f32 = 85.0;

/// The system's planets as the row shows them, by their orbits.
pub fn row_spots(g: &Game) -> Vec<RowSpot> {
    let (Some(system), me) = (g.system(), g.me()) else {
        return Vec::new();
    };
    let live = system.planets.iter().filter(|p| !p.body.destroyed);
    live.map(|p| {
        let k = usize::from(p.body.size.clamp(1, 12)) - 1;
        let size = ROW_SIZES[k] * ROW_SCALE;
        let x = 0.5 * (51.0 + 95.0 * f32::from(p.orbit)) + 7.0;
        RowSpot {
            orbit: p.orbit,
            at: [x, ROW_MIDDLE - size / 2.0],
            size,
            current: p.orbit == g.orbit,
            own: p.orbit != g.orbit && me.is_some() && p.owner == me,
            mark: p
                .owner
                .filter(|o| p.orbit != g.orbit && g.state.empire(*o).is_some()),
        }
    })
    .collect()
}

/// A classification's words.
pub(super) fn class_name(g: &Game, class: u8) -> String {
    g.list_or("PLCLS", usize::from(class), "")
}

/// The planet's classification `k` with this turn's orders. The original works
/// it out as the panel is filled (`0x5846d0`, planet slot `0x49c`): the colony
/// keeps the last turn's, from before a planet just conquered was handed over.
/// Only a class of the player's own is shown as kept.
pub(super) fn class_now(g: &Game, k: u8) -> u8 {
    let ordered = g.queued.iter().rev().find_map(|c| match c {
        Command::SetPlanetClass {
            star,
            orbit,
            which,
            class,
        } if (star.0 as usize, *orbit, *which) == (g.star, g.orbit, k) => Some(*class),
        _ => None,
    });
    let shown = || Some(ms::shown_classes(g.state, g.star, g.planet()?)[usize::from(k.min(1))]);
    ordered.or_else(shown).unwrap_or(0)
}

/// What a classification's drop-down offers (`0x5846d0`): what the game
/// makes of the planet, then the player's own five.
pub(super) fn class_choices(g: &Game, k: u8) -> Vec<u8> {
    use moo3_sim::classes::{LAST_CLASS, PLAYER_DEFINED};
    let own = g.state.planet_class(g.star, g.orbit);
    let own = own.map_or_else(|| class_now(g, k), |c| c[usize::from(k.min(1))]);
    std::iter::once(own)
        .chain((PLAYER_DEFINED..=LAST_CLASS).filter(|c| *c != own))
        .collect()
}

impl PlanetScreen {
    /// The screen itself.
    pub(super) fn main<'a>(&self, g: &Game<'a>) -> Option<Layer<'a>> {
        let layout = g.layout(ms::PLANET_INFO_SCREEN)?;
        let mut l = Layer::new(layout, ORIGIN);
        let content =
            ms::planet_info_content(g.state, g.player, g.names, g.star, g.orbit, g.queued);
        let (Some(content), Some(planet)) = (content, g.planet()) else {
            // Lost meanwhile: an empty screen with its way back.
            l.hide(&["PlntStat", "PlntProd", "PlntEcon", "PlntEnvr", "PlntClss"]);
            l.hide(&["PlntMtry", "PlntDemg", "PStrBtnR", "BtnMaskR", "PStrcDst"]);
            return Some(l);
        };
        l.view = content.view;
        if let Some(p) = self.rate.and_then(|_| self.standing(g)) {
            let r = ms::revenue(g.state, g.star, &p, g.queued);
            ms::income_texts(g.names, &r, &mut l.view.texts);
        }
        // They wait while the larger ECONOMICS is open.
        if let Some((_, points)) = self.points.filter(|(t, _)| *t == g.state.turn) {
            for (row, n) in ["ProdPtsR", "RsrcPtsR"].iter().zip(points) {
                l.text(&format!("{row}/EUINRect@121,0"), n.to_string());
            }
        }
        l.hide(&["DEACnTmp", "PStrcDst"]);
        l.draw_by_hand(&["PlntImgR", "EnvrMaps"]);
        if self.held().is_some() {
            l.view.stills.push("PlntView".into());
        }
        // The strip is there wherever BACK is (`0x573f9d`), half black
        // (its layout's `+0x40`). It lies under the live buttons, which are
        // deeper in the tree, but over their still picture ([`stilled`]),
        // and an open ECONOMICS over both.
        if self.held().is_some() && !self.opener.over_system() {
            l.view.fades.insert(STRIP.into(), 0.5);
        } else {
            l.hide(&[STRIP]);
        }
        self.hide_ways(&mut l);
        // The name, in the middle of the space over the double line.
        if let Some(a) = l.area("PlntStat") {
            let named = rect_named(layout, "PlntStat");
            let styled = named.and_then(|n| {
                let hooks = layout.hooks(n);
                hooks.iter().find_map(|h| TextStyle::of(h))
            });
            l.view.top.clear();
            l.text("PlntStat", "");
            if self.rename.is_none() {
                let style = TextStyle {
                    align: Align::Centre,
                    valign: Align::Centre,
                    drop: 0.0,
                    inset: 0.0,
                    ..styled.unwrap_or_else(|| style(14.0, Align::Centre))
                };
                let room = [a.size[0], 34.0];
                l.part(Extra::Words(name_now(g), a.at, room, Box::new(style)));
            } else {
                l.view.buttons.insert("RnmePltR".into(), 3);
            }
        }
        for k in 0..2 {
            let words = class_name(g, class_now(g, k));
            l.text(CLASS_BOXES[usize::from(k)], words);
        }
        let row = self.opener.over_system().then(|| row_spots(g));
        for s in row.iter().flatten().filter(|s| s.own) {
            // Small planets are easier to hit than they look.
            let grown = (16.0 - s.size).max(0.0) / 2.0;
            let at = s.at.map(|v| v - grown);
            let size = s.size + 2.0 * grown;
            l.spots.push((Act::Planet(s.orbit), at, [size, size]));
        }
        let held = self.held();
        match held {
            Some(Panel::Environment) => l.hide(&["PlntEnvr"]),
            Some(Panel::Economics) => l.hide(&["PlntEcon"]),
            Some(Panel::Classes) => l.hide(&["PlntClss"]),
            Some(Panel::Military) => l.hide(&["PlntMtry"]),
            Some(Panel::Demographics) => l.hide(&["PlntDemg"]),
            Some(Panel::Structures) => l.view.open = Some(ms::STRUCTURES_PANEL.into()),
            None => {}
        }
        if held != Some(Panel::Economics) {
            income(&mut l, planet, false);
        }
        if held != Some(Panel::Environment) {
            l.text("ETypeTxt", climate_type(g, planet, false));
            if let Some(a) = l.area("EnvrMaps") {
                let map = ClimateMap::of(planet, ideal(g, dwellers(g)), false);
                l.part(Extra::Map(map, a.at));
            }
        }
        Some(l)
    }

    /// The drop-down's species, natives' too (`PltEnvVB`, 0 to 19).
    pub(super) fn species_names(&self, g: &Game) -> Vec<String> {
        let list = g.names.strings.list("SPECS").unwrap_or_default();
        list.iter().take(20).cloned().collect()
    }

    /// The species ENVIRONMENT's maps are for, by its number.
    pub(super) fn species(&self, g: &Game) -> usize {
        let first = || dwellers(g).or_else(|| own_group(g));
        self.species.or_else(first).unwrap_or(0)
    }

    pub(super) fn environment<'a>(&self, g: &Game<'a>) -> Option<Vec<Layer<'a>>> {
        let planet = g.planet()?;
        let mut l = Layer::seated(g, "Environment_panel2", [611.0, 134.0])?;
        // The original keeps the small panel's ground under it.
        let size = l.layout.roots().next()?.size().unwrap_or_default();
        let corner = l.areas().first()?.at;
        l.under = Some(("b5iii_wb_1pb", corner, size));
        let ideal = ideal(g, Some(self.species(g)));
        for (name, original) in [("EnvrMaps", false), ("EnvMapsO", true)] {
            if let Some(a) = l.area(name) {
                let map = ClimateMap::of(planet, ideal, original);
                l.part(Extra::Map(map, a.at));
            }
        }
        l.draw_by_hand(&["EnvrMaps", "EnvMapsO"]);
        l.text("ETypeTxt@60,21", climate_type(g, planet, false));
        l.text("ETypeTxt@60,400", climate_type(g, planet, true));
        let names = self.species_names(g);
        let shown = names.get(self.species(g)).cloned().unwrap_or_default();
        l.text("EUINRect@30,226", shown);
        Some(vec![l])
    }

    pub(super) fn classes<'a>(&self, g: &Game<'a>) -> Option<Vec<Layer<'a>>> {
        let me = g.state.empire(g.me()?)?;
        let corner = [343.0, 201.0];
        let back = Layer::seated(g, "Planet_Classifications_background", corner)?;
        let mut l = Layer::seated(g, "Planet_Classifications", corner)?;
        let head = Layer::seated(g, "Planet_Classifications_panel2", [386.0, 201.0])?;
        let plans = dev_plans::shown(&me.plans, g.queued);
        let (row, node) = template(g, "PlanetClassification_Policy_Template")?;
        for (k, name) in ["PCls1Scr", "PCls2Scr"].into_iter().enumerate() {
            let class = class_now(g, k as u8);
            l.text(CLASS_BOXES[k], class_name(g, class));
            let slots = plans.of(class);
            let rows = (0..3).filter_map(|s| {
                let tag = slots?[s]?;
                let mut out = Row::new((row, node), 0.0, 16.0);
                let priority = g.list_or("PLNGR", s, ["Primary", "Secondary", "Tertiary"][s]);
                out.text("PltClTmp", priority);
                let plan = dev_plans::plan_name(g.state, Some(&g.names.strings), tag);
                out.text("PltClTmp#2", plan);
                Some(out)
            });
            let rows = rows.collect();
            l.rows(name, self.bar_of(name), rows);
        }
        l.hide(&["PCls1Lst", "PCls2Lst"]);
        Some(vec![back, l, head])
    }

    pub(super) fn demographics<'a>(&self, g: &Game<'a>) -> Option<Vec<Layer<'a>>> {
        let planet = g.planet()?;
        let corner = [318.0, 102.0];
        let back = Layer::seated(g, "Demographics_Info_background", corner)?;
        let mut l = Layer::seated(g, "Demographics_Info", corner)?;
        let head = Layer::seated(g, "Demographics_info_panel2", [386.0, 102.0])?;
        let regions = &planet.body.regions;
        let total = regions.iter().fold(Fixed::ZERO, |a, r| a + r.population);
        // The bar runs to what the planet holds; 85% of it is crowded and
        // three quarters where growth slows.
        let most = g.state.planet_limit(planet);
        let whole = |v: Fixed| v.round().to_string();
        l.text("CurrPopu/@27,35", "0");
        let limit = (most * Fixed::from_int(3)).div_int(4);
        l.text("CurrPopu/@208,35", whole(limit));
        let crowded = (most * Fixed::from_int(85)).div_int(100);
        l.text("CurrPopu/@265,35", whole(crowded));
        l.text("CurrPopu/@292,35", whole(most));
        l.text("CurrPopu/@112,50#2", format!("{:.2}", total.to_f64()));
        let along = share(total, most) * POPULATION_WIDE;
        l.view.shift.insert("CrPopThm".into(), [along - 7.0, 0.0]);
        // Up to three races, the most people first.
        let mut races: Vec<(People, Fixed)> = Vec::new();
        for (r, own) in regions.iter().filter_map(|r| Some((r, own_people(g)?))) {
            let who = r.others().unwrap_or(own);
            match races.iter_mut().find(|(p, _)| *p == who) {
                Some((_, n)) => *n += r.population,
                None => races.push((who, r.population)),
            }
        }
        races.retain(|(_, n)| *n > Fixed::ZERO);
        races.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        for (i, (who, n)) in races.iter().take(3).enumerate() {
            let i = i + 1;
            l.text(&format!("Rce{i}NTxt"), people_name(g, *who));
            l.text(&format!("Rce{i}PTxt"), format!("{:.1}", n.to_f64()));
            if let Some(a) = l.area(&format!("Rce{i}BarR")) {
                let wide = share(*n, total) * a.size[0];
                l.part(Extra::Tile("pic_h_bargraph", a.at, [wide, a.size[1]]));
            }
        }
        let labourers = regions.iter().flat_map(|r| r.labourers.iter().flatten());
        let units = labourers.chain(&planet.labourers).count();
        l.text("FLUsCntR#2", units.to_string());
        // The port has no robotic workers.
        l.text("RbtsCntR#2", "0");
        // The idle are a share already. The original adds a half and then
        // rounds, so both come out rounded up (`0x57d7f5`).
        let percent = |part: f64| format!("{:.0}%", part * 100.0 + 0.5);
        let idle = planet.economy.idle.to_f64();
        l.text("Unemploy/@20,8#2", percent(idle));
        let employed = f64::from(share(planet.economy.employed, total));
        l.text("Unemploy/@180,8#2", percent(employed));
        l.hide(&["PopuChng"]);
        let name = if self.unrest {
            "Planet_DemographicsUnrest_Panel"
        } else {
            "Planet_DemographicsPopChanges_Panel"
        };
        l.view.open = Some(name.into());
        // The open tab is over the box, the shut one under its edge and grey.
        // The layout has them so for POPULATION CHANGES alone.
        if self.unrest {
            l.view.raise = ["DemogDst", "UnrestR"].map(String::from).into();
            l.view.colours.insert("PopChngR".into(), SHUT_TAB);
        }
        let mut tab = Layer::seated(g, name, l.area("DemogDst")?.at)?;
        if self.unrest {
            let (points, peopled) = moo3_sim::government::unrest_count(regions);
            let count = g.fill(
                "URSTCNTF",
                "%unrestCount% across %numRegions% regions",
                &[
                    ("unrestCount", format!("{:.1}", points.to_f64())),
                    ("numRegions", peopled.to_string()),
                ],
            );
            tab.text("UnrstCtR/EUINRect@76,0", count);
            let causes = planet.unrest_causes.iter().take(4);
            let causes: Vec<String> = causes.map(|(c, _)| cause_name(g, c)).collect();
            tab.text("UrstFctR#2", causes.join("/p"));
        } else {
            let m = planet.moves;
            let n = |v: Fixed| format!("{:.3}", v.to_f64());
            tab.text("@20,37#3", n(m.growth));
            tab.text("@20,37#4", n(m.arrived));
            // Nothing in the original counts the starved.
            tab.text("@194,37#3", n(Fixed::ZERO));
            tab.text("@194,37#4", n(m.left));
            tab.text("@234,86", n(m.net()));
        }
        Some(vec![back, l, head, tab])
    }
}

/// What a cause of unrest is called (`0x57d4b0`): the text its tag has, or
/// the tag itself (`HighTax` has none). A race's is its name.
pub(super) fn cause_name(g: &Game, cause: &str) -> String {
    let races = g.state.races.as_deref();
    let race = races.and_then(|r| r.row_named(cause)).and_then(|(s, r)| {
        // The rules' own name where the game's texts are missing.
        crate::system_screen::race_name(g.names, s, r)
    });
    race.unwrap_or_else(|| g.word(cause, cause))
}

/// `part` of `whole`, 0 to 1.
fn share(part: Fixed, whole: Fixed) -> f32 {
    if whole <= Fixed::ZERO {
        return 0.0;
    }
    ((part.to_f64() / whole.to_f64()) as f32).clamp(0.0, 1.0)
}

/// INCOME SOURCES: the planet's areas by kind, built and in its queue,
/// each kind's picture and count (`0x5780e0`). Of the built ones the small
/// panel leaves out government and recreation; what is in the queue shows
/// in both (`0x578540` asks for all of it). Spaceports never show.
pub(super) fn income<'a>(l: &mut Layer<'a>, planet: &Planet, large: bool) {
    let (built, planned) = ms::area_counts(planet);
    for (list, counts, all) in [("DEAsBltR", built, large), ("DEAsPrgR", planned, true)] {
        let Some((node, at)) = l.inside(list, "DEACnTmp") else {
            continue;
        };
        let mut y = at[1];
        for (kind, n) in counts.iter().enumerate().filter(|(_, n)| **n > 0) {
            if matches!(kind, 0 | 8) || !all && matches!(kind, 5 | 7) {
                continue;
            }
            let mut view = View::default();
            view.texts.insert("DEACnTmp".into(), format!("x {n}"));
            let icon = INCOME_ICONS[kind].to_owned();
            view.pictures.insert("DEAIconT".into(), icon);
            l.row(node, [at[0], y], view);
            y += INCOME_STEP;
        }
    }
}

/// A people's name.
pub(super) fn people_name(g: &Game, who: People) -> String {
    let rules = g.state.races.as_deref();
    let key = rules
        .and_then(|r| r.people(who))
        .map_or((who.species.into(), who.race.into()), |i| {
            (i.race.species, i.race.race)
        });
    crate::system_screen::race_name(g.names, key.0, key.1).unwrap_or_else(|| "People".into())
}

/// The viewer's own people.
pub(super) fn own_people(g: &Game) -> Option<People> {
    let e = g.state.empire(g.me()?)?;
    let info = g.state.races.as_deref()?.race_for(e.id, e.race)?;
    Some(moo3_sim::migration::people_of(&info))
}

/// The species most of the planet's people are of (planet slot 170, `0x6958a0`),
/// whose ideal ENVIRONMENT's rings are round (`0x57e790`).
fn dwellers(g: &Game) -> Option<usize> {
    let ((species, _), _) = crate::system_screen::dominant(g.state, g.planet()?)?;
    usize::try_from(species).ok()
}

/// The species the viewer's race is of, 0 to 7.
fn own_group(g: &Game) -> Option<usize> {
    crate::system_screen::species_of(g.state, g.me()?)
}

/// The climate a species likes best, or the viewer's own race.
fn ideal(g: &Game, group: Option<usize>) -> Option<[f32; 2]> {
    let rules = g.state.races.as_deref()?;
    let e = g.state.empire(g.me()?)?;
    let own = rules.race_for(e.id, e.race)?;
    let h = match group.filter(|k| own_group(g) != Some(*k)) {
        None => own.habitability,
        // Natives have an ideal too (`0x6ca8f0`).
        Some(k) => {
            let mut all = rules.habitability.iter();
            all.find(|h| usize::try_from(h.species) == Ok(k))?
        }
    };
    Some([h.temperature_factor as f32, h.atmosphere_factor as f32])
}

/// The planet's type by its climate (`PLTYP`), now or as it began.
fn climate_type(g: &Game, planet: &Planet, original: bool) -> String {
    let b = &planet.body;
    let [t, a] = if original {
        [i64::from(b.temperature_index), i64::from(b.atmosphere)]
    } else {
        moo3_sim::population::climate(b).map(Fixed::round)
    };
    let kind = g.pictures.and_then(|p| p.planet_type(t, a));
    kind.map_or_else(String::new, |k| g.list_or("PLTYP", k, ""))
}
