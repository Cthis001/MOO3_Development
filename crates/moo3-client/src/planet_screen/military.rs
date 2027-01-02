//! MILITARY INFO (`0x57c750`): the planet's bases, what it defends itself
//! with, and the forces on it (GROUND, `0x579cb0`) and over it (SPACE,
//! `0x57b860`).

use super::*;
use crate::formation_window::{row_name, unit_figures};
use crate::system_screen::{self as ss, Force};
use moo3_core::{Fixed, ShipId, TaskForceId};
use moo3_data::rules::ground::stat;
use moo3_sim::fleet::HullKind;
use moo3_sim::ground::GroundForce;

/// A line of the two lists of forces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForcePick {
    /// A ground force, by its place in the planet's list.
    Ground(usize),
    /// One of its units.
    Unit(usize, usize),
    Task(TaskForceId),
    /// The planet's orbital stations.
    Orbitals,
    /// An empire's system ships here.
    System(EmpireId),
    Ship(ShipId),
}

/// Where the panel goes: its foot stays where the small panel's was
/// (`0x728c60`: 466 + 20 - 454, and 22 for the top bar).
const AT: [f32; 2] = [208.0, 54.0];
/// The heading's panel (`MilInfo2`) has the same top; the bar itself is 22
/// above it.
const HEAD_AT: [f32; 2] = [386.0, AT[1]];
const DISBAND: &str = "DsbndSlR";
/// A ground unit's three lists of figures, and the blank before them.
const FIGURES: [&str; 3] = ["CbtValsR", "PrfValsR", "EqpValsR"];
/// Each unit type's picture (`GroundCombat`'s `UnitIcon`), after its
/// species' three letters (`0x4b5b30`).
const UNIT_ICONS: [&str; 11] = [
    "Trp",
    "Marine",
    "Mobile",
    "Tnk",
    "Bat",
    "Trp",
    "PsiHack",
    "Trp",
    "PsiHack",
    "CommandCenter",
    "Magazine",
];
/// A force's picture, by the viewer's species group (`0x90fbe8`).
const SQUADS: [&str; 8] = [
    "Squad_Human",
    "Squad_Ether",
    "Squad_Geo",
    "Squad_cyb",
    "Squad_Icthys",
    "Squad_Harv",
    "Squad_Insect",
    "Squad_saur",
];
/// Where a unit's or a force's combat values go.
const COMBAT: [(&str, usize); 6] = [
    ("@2,17/@52,0", stat::INITIATIVE),
    ("@2,31/@52,0", stat::ATTACKS),
    ("@2,44/@52,0", stat::EVADE),
    ("@2,58/@88,0", stat::ATTACK_STRENGTH),
    ("@2,72/@43,0", stat::ARMOR),
    ("@2,86/@32,0", stat::HITS),
];
pub(crate) const FAMILIES: [&str; 8] = ["Hum", "Eth", "Geo", "Cyb", "Ich", "Har", "Ins", "Sau"];

/// The small picture of a race family's orbital stations (`0x4d65d0`).
/// The fish races' is spelt its own way.
pub(super) fn orbital_icon(family: usize) -> String {
    let family = match FAMILIES.get(family) {
        Some(&"Ich") => "Ith",
        Some(family) => family,
        None => "Ori",
    };
    format!("{family}OrbitalIcon")
}

/// The species of an empire's race; the first for one with none of the
/// eight.
pub(super) fn family(g: &Game, owner: EmpireId) -> usize {
    family_of(g.state, owner)
}

/// [`family`] from the game alone.
pub(crate) fn family_of(state: &moo3_sim::GameState, owner: EmpireId) -> usize {
    crate::system_screen::species_of(state, owner).unwrap_or(0)
}

pub(crate) fn unit_icon(species: usize, kind: usize) -> String {
    let family = FAMILIES.get(species).unwrap_or(&FAMILIES[0]);
    format!("{family}{}", UNIT_ICONS.get(kind).unwrap_or(&UNIT_ICONS[0]))
}

/// The number of a design's picture and model (design `+0x6c`): its hull
/// size's `UseGraph`, 1 to 7, whatever the ship is for. 8 is a transport's,
/// which no hull of the game's has, so a Troop Ship looks like its hull.
pub(crate) fn graphic(design: &moo3_sim::fleet::Design) -> usize {
    let own = design.data.as_deref().map_or(0, |d| d.tail_u32 as usize);
    match own {
        1..=8 => own,
        _ => hull_place(design) / 2 + 1,
    }
}

/// A design's small picture (`0x4dfe60`), by its [`graphic`].
pub(super) fn ship_icon(family: usize, design: &moo3_sim::fleet::Design) -> String {
    let family = FAMILIES.get(family).unwrap_or(&FAMILIES[0]);
    match graphic(design) {
        8 => format!("GuiIco{family}ShpTran"),
        n => format!("GuiIco{family}Shp0{n}"),
    }
}

/// The small picture of an empire's design.
pub(crate) fn ship_picture(
    state: &moo3_sim::GameState,
    owner: EmpireId,
    design: &moo3_sim::fleet::Design,
) -> String {
    ship_icon(family_of(state, owner), design)
}

/// How a picked ship's model turns, stands and is scaled on MILITARY INFO
/// (`0x57affa`) and in the task force window (`0x4df490`), whatever their
/// layouts say.
pub(crate) const SHIP_POSE: ([f32; 3], [f32; 3], f32) =
    ([0.0, 0.0, 40.0], [-20.0, 0.0, 180.0], 0.5);

/// The hull's place in the ship size box, as the models go by it.
fn hull_place(design: &moo3_sim::fleet::Design) -> usize {
    usize::try_from(design.hull_size - 1).unwrap_or(0).min(13)
}

/// How much of a task force is left, as a row of `TFRCH` (`0x49ad30`): 0 Full
/// Strength, 1 Combat Ready, 2 Fit for Duty, 3 Questionable, 4 Unfit for Duty,
/// 5 Depleted, 6 Cadre. Each down to 4 is for more than nine, eight, seven and
/// six tenths of the ships it was `formed_with`, then four and two tenths.
///
/// The original compares with 1 ship whatever it was formed with, and with 55
/// for the six (original bug 165), so any ship left is full strength. So is one
/// in a game of 1.3 that no turn has noted yet.
fn strength(left: usize, formed_with: Option<u32>) -> usize {
    let formed = formed_with.map_or(1, |n| n as usize);
    let tenths = [9, 8, 7, 6, 4, 2];
    let over = tenths.iter().position(|t| left * 10 > t * formed);
    over.unwrap_or(tenths.len())
}

/// The value most of them have, the first on a tie.
fn most(values: impl Iterator<Item = usize> + Clone) -> usize {
    let count = |v: usize| values.clone().filter(|o| *o == v).count();
    let all: Vec<usize> = values.clone().collect();
    let best = all.iter().rev().max_by_key(|v| count(**v));
    best.copied().unwrap_or(0)
}

impl PlanetScreen {
    /// Whether SPACE shows: the tab picked, or at first the ground forces
    /// if the planet has any.
    fn in_space(&self, p: &Planet) -> bool {
        self.space.unwrap_or(p.troops.is_empty())
    }

    pub(super) fn military<'a>(&self, g: &Game<'a>) -> Option<Vec<Layer<'a>>> {
        let (me, p) = (g.me()?, g.planet()?);
        let back = Layer::seated(g, "Military_Info_background", AT)?;
        let head = Layer::seated(g, "Military_info_panel2", HEAD_AT)?;
        let mut l = Layer::seated(g, "Military_Info", AT)?;
        // The bases it has, each in the next free line.
        let bases = [
            ("MSSLBASE", "Missile Bases"),
            ("BEAMBASE", "Beam Bases"),
            ("FGHTBASE", "Fighter Bases"),
        ];
        let counts = ss::base_counts(p);
        let have = bases.iter().zip(counts).filter(|(_, n)| *n > 0);
        for (i, ((key, or), n)) in have.enumerate() {
            let words = g.fill(key, or, &[("numBases", n.to_string())]);
            l.text(&format!("PlBseRct@0,{}", 36 * i), words);
        }
        // The layout misspells it; the original shows it right.
        l.text("CurMissR@10,42", "Current Missile Base:");
        let mine = p.troops.iter().filter(|f| f.empire == me);
        let strength: usize = mine.map(|f| f.units.len()).sum();
        l.text("ArmyStrR/EUINRect@102,0", strength.to_string());
        let orbitals = self.orbitals(g).len();
        l.text("OrbtCntR/EUINRect@47,0", orbitals.to_string());
        if let Some([stops, strength]) = moo3_sim::battle::shield_shown(g.state, p) {
            let stops = (stops * Fixed::from_int(100)).round().to_string();
            let values = [("stopPow", stops), ("str", strength.round().to_string())];
            let or = "Stopping Power: %stopPow%%% / Strength: %str%";
            let words = g.fill("PLTSHLDD", or, &values).replace("%%", "%");
            l.text("PltShldR", words);
        }
        if let Some(races) = g.state.races.as_deref() {
            for &b in &p.buildings {
                for v in moo3_sim::planet_buildings::values(&races.research, b) {
                    let rect = match v.tag.to_string().trim() {
                        "FireBase" => "CurBeamR/EUINRect@102,0",
                        "MisBase" => "CurMissR@10,42/EUINRect@102,0",
                        "FightBas" => "CurMissR@10,57/EUINRect@102,0",
                        _ => continue,
                    };
                    l.text(rect, tech_name(g, b));
                }
            }
        }
        let place = l.area("PlntFrcR")?.at;
        let forces = if self.in_space(p) {
            self.space_forces(g, me, place)?
        } else {
            self.ground_forces(g, me, p, place)?
        };
        Some(vec![back, l, forces, head])
    }

    /// The planet's orbitals: the viewer's ships here on an orbital hull.
    fn orbitals(&self, g: &Game) -> Vec<ShipId> {
        crate::system_screen::orbitals_at(g.state, g.me(), g.at())
    }

    /// An empire's ships at the star outside task forces, but for orbitals.
    fn ships(&self, g: &Game, owner: Option<EmpireId>) -> Vec<ShipId> {
        let at = g.star_id();
        let ships = g.state.fleets.ships.iter();
        ships
            .filter(|s| !s.gone && s.star == at && s.task_force.is_none())
            .filter(|s| !moo3_sim::battle::in_reserve(g.state, s))
            .filter(|s| Some(s.owner) == owner)
            .filter(|s| design_of(g, s.id).map(|d| d.kind) != Some(HullKind::Orbital))
            .map(|s| s.id)
            .collect()
    }

    fn ground_forces<'a>(
        &self,
        g: &Game<'a>,
        me: EmpireId,
        p: &'a Planet,
        place: [f32; 2],
    ) -> Option<Layer<'a>> {
        let layout = g.layout("Planet_GroundForces_Panel")?;
        let mut l = Layer::new(layout, place);
        l.hide(&["ArmyFLst"]);
        let rules = &g.state.races.as_deref()?.ground;
        let strings = &g.names.strings;
        let named = |table: &str, row: usize| row_name(rules, strings, table, row);
        let force_node = template(g, "Planet_GroundForces_Template")?;
        let unit_node = template(g, "Planet_Grunt_Template")?;
        let mut rows = Vec::new();
        let all = || p.troops.iter().enumerate();
        for (i, f) in all().filter(|(_, f)| f.empire == me) {
            self.ground_rows(g, (i, f), force_node, unit_node, &named, &mut rows);
        }
        if all().any(|(_, f)| f.empire != me) {
            let label = rect_named(layout, "EFrcsLbl")?;
            rows.push(Row::new((layout, label), 0.0, 25.0));
        }
        for (i, f) in all().filter(|(_, f)| f.empire != me) {
            self.ground_rows(g, (i, f), force_node, unit_node, &named, &mut rows);
        }
        l.rows("ArmyFRct", self.bar_of("ArmyFRct"), rows);
        // The picked unit's figures, one list at a time.
        let force = self.picked_force(p);
        let picked = match force {
            Some(ForcePick::Unit(i, k)) => p.troops.get(i).and_then(|f| {
                let unit = f.units.get(k)?;
                Some((f.empire, unit))
            }),
            _ => None,
        };
        if let Some((owner, unit)) = picked {
            unit_figures(g.state, owner, Some(unit), strings, &mut l.view.texts);
            let shown = usize::from(self.more) % FIGURES.len();
            for (k, name) in FIGURES.iter().enumerate() {
                if k == shown {
                    let by = -152.0 * (k + 1) as f32;
                    l.view.shift.insert((*name).into(), [by, 0.0]);
                } else {
                    l.hide(&[name]);
                }
            }
            let icon = unit_icon(unit.rows.species, unit.rows.kind);
            l.view.pictures.insert("GFrcIcnR".into(), icon);
        } else {
            // A force has its combat values alone (`0x579000`), and the
            // viewer's own people for a picture.
            let shown = match force {
                Some(ForcePick::Ground(i)) => p.troops.get(i),
                _ => None,
            };
            if let Some(f) = shown {
                let all = moo3_sim::ground::equipment(g.state);
                let gear = moo3_sim::ground::gear_of(&all, f.empire);
                let leader = moo3_sim::ground::sector_leader(g.state, f.empire);
                for (rect, of) in COMBAT {
                    let n = moo3_sim::ground::force_stat(rules, f, gear.as_ref(), leader, of);
                    l.text(rect, n.to_string());
                }
                l.view.shift.insert(FIGURES[0].into(), [-152.0, 0.0]);
                l.hide(&FIGURES[1..]);
                let squad = SQUADS[family(g, me)].to_owned();
                l.view.pictures.insert("GFrcIcnR".into(), squad);
            } else {
                l.hide(&FIGURES);
            }
            // More... is for a unit alone: gone, not grey (`0x734960`).
            l.hide(&["MreGFDtR"]);
        }
        self.disband_button(g, &mut l);
        Some(l)
    }

    /// The line picked among the ground forces: the first force until one
    /// is (`0x579cb0`).
    fn picked_force(&self, p: &Planet) -> Option<ForcePick> {
        let first = || (!p.troops.is_empty()).then_some(ForcePick::Ground(0));
        self.force.or_else(first)
    }

    /// The line picked in SPACE: the first task force until one is.
    fn picked_ship(&self, g: &Game) -> Option<ForcePick> {
        self.force
            .or_else(|| first_task_force(g.state, g.star_id()))
    }

    /// A ground force's row and its units'.
    fn ground_rows<'a>(
        &self,
        g: &Game<'a>,
        (i, f): (usize, &GroundForce),
        force: (&'a Layout, &'a Node),
        unit: (&'a Layout, &'a Node),
        named: &dyn Fn(&str, usize) -> String,
        rows: &mut Vec<Row<'a>>,
    ) {
        let picked = g.planet().and_then(|p| self.picked_force(p));
        let pick = ForcePick::Ground(i);
        let mut r = Row::new(force, 9.0, 29.0);
        // One the computer formed has no name here: its size and number.
        let size = ms::force_size(g.names, f.kind);
        let units = || f.units.iter().map(|u| u.rows);
        // The type and level it was formed with, not its units'.
        let [kind, level] = f.formed.map_or_else(
            || {
                [
                    most(units().map(|u| u.kind)),
                    most(units().map(|u| u.level)),
                ]
            },
            |of| of.map(usize::from),
        );
        let name = match f.name.as_str() {
            "" => format!("{size} {}", i + 1),
            name => name.to_owned(),
        };
        r.text("ArmyFTmp", name);
        r.text("ArmyFTmp#2", size);
        r.text("ArmyFTmp#3", named("UnitTypes", kind));
        r.text("ArmyFTmp#4", named("UnitLevels", level));
        r.picture("MilExprR", format!("MilExp0{}", level.min(5) + 1));
        r.lit("ArmyFTmp", picked == Some(pick));
        r.act = Some(Act::Force(pick));
        self.fold(&mut r, pick);
        rows.push(r);
        if self.folded.contains(&pick) {
            return;
        }
        for (k, u) in f.units.iter().enumerate() {
            let pick = ForcePick::Unit(i, k);
            let mut r = Row::new(unit, 17.0, 29.0);
            r.text("GruntTmp", named("UnitTypes", u.rows.kind));
            r.text("GruntTmp#2", named("UnitLevels", u.rows.level));
            r.text("GruntTmp#3", named("SpeciesModifier", u.rows.species));
            let icon = unit_icon(u.rows.species, u.rows.kind);
            r.picture("TrpTypeR", format!("{icon}_SM"));
            r.lit("GruntTmp", picked == Some(pick));
            r.act = Some(Act::Force(pick));
            rows.push(r);
        }
    }

    /// The arrow left of a branch, down while it is open.
    fn fold(&self, r: &mut Row, pick: ForcePick) {
        let open = !self.folded.contains(&pick);
        r.over.push(Extra::Arrow(open, [-8.0, 11.0]));
        r.edge = Some(Act::Fold(pick));
    }

    fn space_forces<'a>(&self, g: &Game<'a>, me: EmpireId, place: [f32; 2]) -> Option<Layer<'a>> {
        let layout = g.layout("Planet_SpaceForces_Panel")?;
        let mut l = Layer::new(layout, place);
        l.hide(&["OrbtFLst"]);
        let mut rows = Vec::new();
        let (own, others): (Vec<EmpireId>, Vec<EmpireId>) = {
            let ids = g.state.empires.iter().map(|e| e.id);
            ids.partition(|e| *e == me)
        };
        for e in own {
            self.space_rows(g, e, &mut rows);
        }
        let mut enemies = Vec::new();
        for e in others {
            self.space_rows(g, e, &mut enemies);
        }
        if !enemies.is_empty() {
            let label = rect_named(layout, "EFrcsLbl")?;
            rows.push(Row::new((layout, label), 0.0, 25.0));
            rows.extend(enemies);
        }
        l.rows("OrbtFRct", self.bar_of("OrbtFRct"), rows);
        self.space_details(g, &mut l);
        self.disband_button(g, &mut l);
        Some(l)
    }

    /// An empire's forces over the planet: its task forces, its orbital
    /// stations if it is the planet's owner, and its system ships.
    fn space_rows<'a>(&self, g: &Game<'a>, owner: EmpireId, rows: &mut Vec<Row<'a>>) {
        let at = g.star_id();
        let tasks = g.state.fleets.task_forces.iter();
        let here = tasks.filter(|t| at_star(t, at) && t.owner == owner);
        for t in here {
            let icon = ss::MISSION_ICONS.get(usize::from(t.mission));
            let mission = g.list_or("TFRCM", usize::from(t.mission), "");
            let r = &t.rings;
            let ships: Vec<ShipId> = [&r.core, &r.escorts, &r.pickets]
                .into_iter()
                .flatten()
                .copied()
                .collect();
            let state = strength(ships.len(), t.formed_with);
            let words = [t.name.clone(), g.list_or("TFRCH", state, ""), mission];
            let icon = icon.unwrap_or(&ss::SYSTEM_SHIP_ICON);
            self.branch(g, ForcePick::Task(t.id), icon, words, owner, &ships, rows);
        }
        if Some(owner) == g.me() {
            let ships = self.orbitals(g);
            if !ships.is_empty() {
                let icon = orbital_icon(family(g, owner));
                let words = [
                    g.word("TFSYSORB", "Orbital stations"),
                    ships.len().to_string(),
                    String::new(),
                ];
                self.branch(g, ForcePick::Orbitals, &icon, words, owner, &ships, rows);
            }
        }
        let ships = self.ships(g, Some(owner));
        if !ships.is_empty() {
            let words = [
                g.word("TFSYSSHP", "System ships"),
                ships.len().to_string(),
                String::new(),
            ];
            let pick = ForcePick::System(owner);
            self.branch(g, pick, ss::SYSTEM_SHIP_ICON, words, owner, &ships, rows);
        }
    }

    /// A force's row, with its owner's name, and its ships'.
    #[allow(clippy::too_many_arguments)]
    fn branch<'a>(
        &self,
        g: &Game<'a>,
        pick: ForcePick,
        icon: &str,
        [name, count, mission]: [String; 3],
        owner: EmpireId,
        ships: &[ShipId],
        rows: &mut Vec<Row<'a>>,
    ) {
        let (Some(force), Some(ship)) = (
            template(g, "Planet_Taskforces_Template"),
            template(g, "Planet_TFShip_Template"),
        ) else {
            return;
        };
        let mut r = Row::new(force, 8.0, 33.0);
        let empire = g.state.empire(owner);
        r.text("TFrcsTmp/@35,2", name);
        r.text("TFrcsTmp/@35,2#2", count);
        r.text("TFrcsTmp/@35,17", mission);
        r.text(
            "TFrcsTmp/@35,17#2",
            empire.map(|e| e.name.clone()).unwrap_or_default(),
        );
        r.picture("TFrcMsnR", icon);
        r.lit("TFrcsTmp", self.picked_ship(g) == Some(pick));
        r.act = Some(Act::Force(pick));
        self.fold(&mut r, pick);
        rows.push(r);
        if self.folded.contains(&pick) {
            return;
        }
        let scrapped = ms::scrap_marks(g.queued);
        for &id in ships {
            let Some(d) = design_of(g, id) else {
                continue;
            };
            let mut r = Row::new(ship, 16.0, 27.0);
            r.text("ShipTmpR", d.name.clone());
            let icon = if d.kind == HullKind::Orbital {
                orbital_icon(family(g, owner))
            } else {
                ship_icon(family(g, owner), d)
            };
            r.picture("ShipIcnR", icon);
            r.lit("ShipTmpR", self.picked_ship(g) == Some(ForcePick::Ship(id)));
            r.act = Some(Act::Force(ForcePick::Ship(id)));
            if scrapped.contains(&id) {
                let colours = &mut r.view.colours;
                colours.insert("ShipTmpR".into(), super::economics::SCRAPPED);
            }
            rows.push(r);
        }
    }

    /// The picked force's or ship's figures and picture (`0x57a6f0`).
    fn space_details(&self, g: &Game, l: &mut Layer) {
        let mut shown = "";
        let none = || g.word("CMNNONE2", "None");
        match self.picked_ship(g) {
            Some(ForcePick::Task(id)) => {
                let all = &g.state.fleets.task_forces;
                if let Some(t) = all.iter().find(|t| t.id == id) {
                    shown = "TaskFrcR";
                    let to = t.route.last().copied().or(t.colonize.map(|c| c.0));
                    let to = to.filter(|_| Some(t.owner) == g.me());
                    let to = to.and_then(|s| g.state.galaxy.names.get(s.0 as usize).cloned());
                    let words = [
                        ("TFrcNmeR", t.name.clone()),
                        ("NumPcktR", t.rings.pickets.len().to_string()),
                        ("NumEsctR", t.rings.escorts.len().to_string()),
                        ("NumCoreR", t.rings.core.len().to_string()),
                        ("TFrcDstR", to.unwrap_or_else(none)),
                    ];
                    for (rect, w) in words {
                        l.text(&format!("{rect}/EUINRect@43,0"), w);
                    }
                    let picture = ss::force_pictures(g.state, Force::TaskForce(id));
                    let picture = picture.map(|p| p.0).unwrap_or_default();
                    l.view.pictures.insert("ShipVoxR".into(), picture);
                }
            }
            Some(ForcePick::Ship(id)) => {
                let ship = g.state.fleets.ships.iter().find(|s| s.id == id);
                if let Some((s, d)) = ship.zip(design_of(g, id)) {
                    shown = "TFrcShpR";
                    let task = s.task_force.and_then(|t| {
                        let all = &g.state.fleets.task_forces;
                        all.iter().find(|o| o.id == t)
                    });
                    // Core, escort, picket, or none of a task force's.
                    let ring = task.map_or(3, |t| {
                        let rings = [&t.rings.core, &t.rings.escorts, &t.rings.pickets];
                        rings.iter().position(|r| r.contains(&id)).unwrap_or(3)
                    });
                    // "Style" is the hull's size (design `+0x20`), not whether
                    // it is an orbital, and the speed the one inside a
                    // system (`+0x88`), cut to a whole number (`0x57adc5`,
                    // `0x57ae08`): every hull has it, a base's too.
                    let hull = g.word(&format!("TAHULL{:02}", d.hull_size - 1), "");
                    let words = [
                        ("ShipNmeR", d.name.clone()),
                        ("TFrcRngR", g.list_or("TFRNG", ring, "n/a")),
                        ("ShpStylR", hull),
                        ("ShpSpedR", d.system_speed().to_string()),
                        ("ShipDstR", g.word("CMNNOTAP", "N/A")),
                        ("ShpMssnR", g.list_or("MISNL", d.mission as usize, "")),
                    ];
                    for (rect, w) in words {
                        l.text(&format!("{rect}/EUINRect@43,0"), w);
                    }
                    if d.kind == HullKind::Orbital {
                        let hull = hull_place(d);
                        let file = moo3_data::qsm::orbital_file(species(g, s.owner), hull);
                        let model = (file, String::new());
                        l.view.models.insert("OrbtQSMR".into(), model);
                        l.hide(&["ShipVoxR"]);
                    } else {
                        let file = moo3_data::model::ships_file(species(g, s.owner), true);
                        let object = moo3_data::model::ship_object(hull_place(d));
                        l.view.models.insert("ShipVoxR".into(), (file, object));
                        l.view.poses.insert("ShipVoxR".into(), SHIP_POSE);
                    }
                }
            }
            // The stations' large picture, and a system ship.
            Some(ForcePick::Orbitals) => {
                let own = g.me().map_or(0, |me| family(g, me));
                let icon = format!("{}_LG", orbital_icon(own));
                l.view.pictures.insert("ShipVoxR".into(), icon);
            }
            Some(ForcePick::System(owner)) => {
                let icon = format!("{}SysShip", FAMILIES[family(g, owner)]);
                l.view.pictures.insert("ShipVoxR".into(), icon);
            }
            _ => l.hide(&["ShipVoxR"]),
        }
        for rect in ["TaskFrcR", "TFrcShpR"] {
            if rect == shown {
                l.view.shift.insert(rect.into(), [0.0, -158.0]);
            } else {
                l.hide(&[rect]);
            }
        }
    }

    /// Disband Selected, greyed with nothing of the viewer's picked. Once
    /// the pick is marked it takes the mark off again, and says so
    /// (`0x57ac62`, `0x57b1f9`).
    fn disband_button(&self, g: &Game, l: &mut Layer) {
        match self.disband(g) {
            Some(((key, or), _)) => l.text(DISBAND, g.word(key, or)),
            None => drop(l.view.buttons.insert(DISBAND.into(), 3)),
        }
    }

    /// What the button says and does for what is picked: a force is
    /// disbanded, a system ship or an orbital station scrapped
    /// (`0x57b430`).
    fn disband(&self, g: &Game) -> Option<((&'static str, &'static str), Command)> {
        const DISBANDS: [(&str, &str); 2] = [
            ("PLNTDSBD", "Disband Selected"),
            ("PLTCNDSB", "Cancel Disband"),
        ];
        const SCRAPS: [(&str, &str); 2] =
            [("PLTSCRAP", "Scrap Selected"), ("PLTUNSCR", "Cancel Scrap")];
        let me = g.me()?;
        let p = g.planet()?;
        let force = if self.in_space(p) {
            self.picked_ship(g)
        } else {
            self.picked_force(p)
        };
        match force? {
            ForcePick::Ground(i) => {
                let f = p.troops.get(i).filter(|f| f.empire == me)?;
                let (star, orbit) = (g.star_id(), g.orbit);
                let force = u16::try_from(i).ok()?;
                let breaks = Command::BreakUpForce { star, orbit, force };
                let keeps = Command::KeepForce { star, orbit, force };
                let last = g.queued.iter().rfind(|c| [&breaks, &keeps].contains(c));
                let marked = last.map_or(f.breaking, |c| *c == breaks);
                Some((
                    DISBANDS[usize::from(marked)],
                    if marked { keeps } else { breaks },
                ))
            }
            ForcePick::Task(id) => {
                let all = &g.state.fleets.task_forces;
                all.iter().find(|t| t.id == id && t.owner == me)?;
                let (marked, _) = ms::fleet_marks(g.state, id, g.queued);
                let order = ms::fleet_button_order(g.state, id, 0, g.queued);
                Some((DISBANDS[usize::from(marked)], order))
            }
            ForcePick::Ship(id) => {
                let s = g.state.fleets.ships.iter().find(|s| s.id == id)?;
                if s.owner != me || s.task_force.is_some() {
                    return None;
                }
                let marked = ms::scrap_marks(g.queued).contains(&id);
                let (ships, on) = (vec![id], !marked);
                let order = Command::ScrapShips { ships, on };
                Some((SCRAPS[usize::from(marked)], order))
            }
            _ => None,
        }
    }

    pub(super) fn military_button(&mut self, g: &Game, name: &str) -> Option<Done> {
        let tab = |s: &mut Self, space| {
            s.space = Some(space);
            s.force = None;
            Done::Stay
        };
        Some(match name {
            "ToSpcFrR" => tab(self, true),
            "ToGrdFrR" => tab(self, false),
            "MreGFDtR" => {
                self.more = (self.more + 1) % FIGURES.len() as u8;
                Done::Stay
            }
            DISBAND => self.disband(g).map(|(_, order)| order).into(),
            crate::formation_window::OPEN => Done::Form,
            _ => return None,
        })
    }
}

/// Whether a task force is at the star, not on its way.
fn at_star(t: &moo3_sim::fleet::TaskForce, star: StarId) -> bool {
    t.active() && t.star == star && t.travel.is_none()
}

/// The task force SPACE opens on: the first at the star, whoever's. With
/// only orbital stations or system ships there, nothing is picked
/// (`0x57b860`).
pub(super) fn first_task_force(state: &moo3_sim::GameState, star: StarId) -> Option<ForcePick> {
    let mut all = state.fleets.task_forces.iter();
    all.find(|t| at_star(t, star))
        .map(|t| ForcePick::Task(t.id))
}

fn design_of<'a>(g: &Game<'a>, ship: ShipId) -> Option<&'a moo3_sim::fleet::Design> {
    let s = g.state.fleets.ships.iter().find(|s| s.id == ship)?;
    let e = g.state.empire(s.owner)?;
    e.designs.get(usize::from(s.design))
}

/// The race's species, as the ships' models go by it.
fn species(g: &Game, owner: EmpireId) -> i64 {
    let races = g.state.races.as_deref();
    let e = g.state.empire(owner);
    let race = races.zip(e).and_then(|(r, e)| r.race_for(e.id, e.race));
    race.map_or(0, |i| i.race.species)
}

/// A building's name: its technology's, else its code.
pub(super) fn tech_name(g: &Game, id: moo3_sim::modifiers::Tag) -> String {
    g.names.tech_name(&id.to_string())
}

#[cfg(test)]
mod tests {
    use super::strength;

    #[test]
    fn a_task_force_reads_how_much_of_it_is_left() {
        // The original's, and one of 1.3 just formed.
        for left in [1, 2, 30] {
            assert_eq!(strength(left, None), 0);
        }
        assert_eq!(strength(0, None), 6);
        // Of ten ships, each number left.
        let of_ten: Vec<usize> = (0..=10).map(|n| strength(n, Some(10))).collect();
        assert_eq!(of_ten, [6, 6, 6, 5, 5, 4, 4, 3, 2, 1, 0]);
        assert_eq!([1, 2, 3].map(|n| strength(n, Some(3))), [5, 3, 0]);
        assert_eq!(strength(1, Some(1)), 0);
        assert_eq!(strength(0, Some(7)), 6);
    }
}
