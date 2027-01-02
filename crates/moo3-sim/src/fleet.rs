//! Ships and task forces (plan 3.9): each empire's starting designs and
//! ships, the task-force builder, and travel along routes.
//!
//! See `docs/reverse-engineering/ships-and-task-forces.md`.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x672960: Empire slot 9: runs its sectors' slot 9 and empties the seen task force lists
//   (0x6240b0).
// - 0x6c3060: Sector slot 70: deletes its task forces marked to disband, after a ship is destroyed.
// - 0x6c31b0: Sector slot 30: troop room of its task forces' ships (TrpCap) plus the system's.
// - 0x6c32f0: Sector slot 99: registers each of its task forces at the place it is (deep space, a
//   star and its neighbours, a lane); the port keeps the place on the task force.
// - 0x49a260: A task force's ships, speed, cost, or the design's index in its empire.
// - 0x49ca90: A task force's ships, speed, cost, or the design's index in its empire.
// - 0x677030: A task force's ships, speed, cost, or the design's index in its empire.
// - 0x67c8a0: A task force's ships, speed, cost, or the design's index in its empire.
// - 0x49e410: A task force: its owner, class, size and mission.
// - 0x5a1660: A task force: its owner, class, size and mission.
// - 0x5a1890: A task force: its owner, class, size and mission.
// - 0x5a1900: A task force: its owner, class, size and mission.

use crate::combat::WeaponRow;
use crate::targets::List;
use moo3_core::{EmpireId, Fixed, GameRng, ShipId, StableHash, StarId, StateHasher, TaskForceId};
use moo3_data::rules::fleet::{StartTaskForce, TaskForceRules};
use moo3_data::rules::GameRules;
use moo3_data::ShipDesigns;
use std::sync::Arc;

/// Where a design's ships live (`0x49f150`, from the hull style code).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HullKind {
    /// `Orbital`: stays at a planet.
    Orbital,
    /// `Systship`: stays in its star system.
    System,
    /// `Starship` and anything else: can leave the system and join task
    /// forces.
    Star,
}

impl HullKind {
    pub fn from_code(code: &str) -> Self {
        match code.trim() {
            "Orbital" => Self::Orbital,
            "Systship" => Self::System,
            _ => Self::Star,
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Orbital => 0,
            Self::System => 1,
            Self::Star => 2,
        }
    }
}

/// What the simulation keeps of a ship design.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Design {
    pub name: String,
    pub kind: HullKind,
    /// A row of `MissionShipRules` (design `+0x48`).
    pub mission: u32,
    /// Speed between stars (design `+0x90`, the fifth cached total); 0
    /// for ships without a warp drive.
    pub warp_speed: Fixed,
    /// Colony pods: the design's `  Colony` tag total (`0x49f2e0`).
    pub colony_pods: i64,
    /// Outpost pods: the design's ` Outpost` tag total (`0x49f330`).
    pub outpost_pods: i64,
    /// Ground units one ship carries: the design's `  TrpCap` tag total
    /// (`0x49f380`; troop pods give 4 each).
    pub troop_capacity: i64,
    /// Its hull size's number plus one (`0x49f0f0`: the last two digits of
    /// the hull tech application, such as `TAHULL13`, read as a number,
    /// plus one). Antaran expeditions add these up.
    pub hull_size: i64,
    /// What one ship adds to a bombardment (`tQuery_BombardmentStrength`,
    /// kind 7): each weapon mount's near damage (`tSC_Weapon` `+0x20`,
    /// design item `+0x70`), and each missile rack with missiles its
    /// warhead's near damage once (`tSC_MissileRack` `+0x60`).
    pub bombard: Fixed,
    /// What one ship costs to build before modifiers (design `+0xb0`, the
    /// last cached total).
    pub cost: Fixed,
    /// Deleted by its empire (order 52): it can no longer be built.
    pub deleted: bool,
    /// Replaced by a computer empire's new designs (order 53; design
    /// `+0xba`) while a ship or a queue used it: it can still be built, but
    /// the AI no longer picks it.
    pub obsolete: bool,
    /// What its ships fight with. Derived from the design data, so not
    /// part of the state hash.
    pub combat: crate::shared::Shared<CombatProfile>,
    /// The design as made (its armour, hull and parts), for the
    /// shipyards' CURRENT DESIGNS view; `None` for designs made up in
    /// tests. Derived from the design data, so not part of the state
    /// hash.
    pub data: Option<std::sync::Arc<moo3_data::ShipDesign>>,
}

/// How often the strength of sensors, ECCM, ECM and cloaks in a space battle of 1.3 is halved:
/// each time the square root of a part's figure is taken, so that the parts keep their order
/// and a sensor still makes up for a cloak. 0 is the original's own figures, by which every
/// cloak and the last two ECM win an even fight for certain
/// (docs/plans/sensors-cloaks-1.3.md).
pub const RANGE_PARTS_HALVED: u32 = 3;

/// A design's weapons and defenses as combat builds them.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CombatProfile {
    /// One weapon per mount.
    pub mounts: Vec<crate::combat::Weapon>,
    /// One per copy of each missile rack.
    pub racks: Vec<crate::combat::Rack>,
    /// One per copy of each fighter bay.
    pub bays: Vec<crate::combat::Bay>,
    pub defenses: crate::combat::Defenses,
    /// Its sub-light speed, which it moves at in battle.
    pub speed: Fixed,
    /// Each weapon's technology (`Type_ID`) and its mount's (`TA...`).
    pub weapons: Vec<(moo3_data::ships::Tag, moo3_data::ships::Tag)>,
}

impl Default for CombatProfile {
    fn default() -> Self {
        use crate::combat::{Armor, Defenses};
        Self {
            mounts: Vec::new(),
            racks: Vec::new(),
            bays: Vec::new(),
            defenses: Defenses {
                shield: None,
                armor: Armor {
                    points: Fixed::ZERO,
                    max: Fixed::ZERO,
                    threshold: Fixed::ZERO,
                },
                hull: Fixed::ZERO,
                destroyed: false,
            },
            speed: Fixed::ZERO,
            weapons: Vec::new(),
        }
    }
}

impl CombatProfile {
    /// One mount for each copy of each weapon (left off if its
    /// `WeaponsTable` row is missing), one rack for each copy of each
    /// missile rack, defenses from the design.
    pub fn from_data(d: &moo3_data::ShipDesign, weapons: &[WeaponRow]) -> Self {
        use moo3_data::ships::Item;
        let mut mounts = Vec::new();
        let mut racks = Vec::new();
        let mut bays = Vec::new();
        let mut tags = Vec::new();
        for c in &d.items {
            match &c.item {
                Item::Weapon(w) => {
                    tags.push((w.standard.base.code, w.mount));
                    if let Some(weapon) = crate::combat::Weapon::from_design(w, weapons) {
                        for _ in 0..w.standard.count {
                            mounts.push(weapon);
                        }
                    }
                }
                Item::MissileRack {
                    standard,
                    number,
                    chassis,
                } => {
                    let rack = crate::combat::Rack::from_design(*number, chassis);
                    for _ in 0..standard.count {
                        racks.push(rack);
                    }
                }
                Item::FighterChassis(f) => {
                    let bay = crate::combat::Bay::from_design(f);
                    for _ in 0..f.standard.count {
                        bays.push(bay);
                    }
                }
                _ => {}
            }
        }
        Self {
            mounts,
            racks,
            bays,
            defenses: crate::combat::Defenses::from_design(d),
            speed: Fixed::from_raw(d.totals[crate::designer::total::SPEED].0),
            weapons: tags,
        }
    }
}

impl Design {
    /// What of [`Self::bombard`] is gone once `ammo` is left in the ship's
    /// racks ([`CombatProfile::racks`]). The copies of one rack are one rack
    /// to the original, with one ammunition (`tSC_MissileRack` `+0x8`).
    pub(crate) fn emptied(&self, ammo: &[u32]) -> Fixed {
        use moo3_data::ships::Item;
        let mut ammo = ammo.iter();
        let items = self.data.iter().flat_map(|d| &d.items);
        items.fold(Fixed::ZERO, |total, c| match &c.item {
            Item::MissileRack {
                standard,
                number,
                chassis,
            } => {
                let copies = ammo.by_ref().take(standard.count as usize);
                let left = copies.fold(0, |a, &n| a.max(n));
                if *number == 0 || left > 0 {
                    return total;
                }
                total + crate::combat::Weapon::from_warhead(&chassis.warhead).near_damage
            }
            _ => total,
        })
    }

    /// As until network protocol 72: a ship's guns with the shots and fire
    /// delay of their `WeaponsTable` rows, whatever their mounts and
    /// modifications.
    pub fn guns_by_the_table(&self, weapons: &[WeaponRow]) -> CombatProfile {
        let mut profile = CombatProfile::clone(&self.combat);
        let items = self.data.as_deref().map_or(&[][..], |d| &d.items);
        let rows = items.iter().flat_map(|c| {
            let (row, count) = match &c.item {
                moo3_data::ships::Item::Weapon(w) => (
                    weapons.iter().find(|r| r.index == w.kind),
                    w.standard.count as usize,
                ),
                _ => (None, 0),
            };
            std::iter::repeat(row).take(count).flatten()
        });
        for (mount, row) in profile.mounts.iter_mut().zip(rows) {
            mount.shots = row.shots;
            mount.fire_delay = row.fire_delay;
        }
        profile
    }

    /// How the fighters of each of its bays' shots look, in the order of
    /// [`CombatProfile::bays`].
    pub fn bay_looks(&self, rules: &crate::designer::DesignRules) -> Vec<u16> {
        let table = &rules.combat.fighter_weapons;
        let items = self.data.as_deref().map_or(&[][..], |d| &d.items);
        let bays = items.iter().filter_map(|c| match &c.item {
            moo3_data::ships::Item::FighterChassis(f) => Some(f),
            _ => None,
        });
        bays.flat_map(|f| {
            let look = crate::combat::fighter_look(table, &f.weapon);
            vec![look; f.standard.count as usize]
        })
        .collect()
    }

    /// What its best sensor or ECCM makes of a distance (`OffTgtRg`), and its best ECM
    /// or cloak (`DefTgtRg`), in a space battle where they count
    /// (`GameState::range_parts_count`): the part's own figure, brought nearer to 1 by
    /// [`RANGE_PARTS_HALVED`]. The original would multiply all that a design has
    /// (`0x520260`), which here more than one of a kind would make a sure win.
    pub fn range_parts(&self) -> (Fixed, Fixed) {
        let best = |tag: &[u8; 8], better: fn(Fixed, Fixed) -> Fixed| {
            let parts = self.data.iter().flat_map(|d| standards(d));
            let its = parts
                .flat_map(|s| &s.modifiers)
                .filter(|m| m.target.0 == *tag)
                .map(|m| Fixed::from_raw(m.value.0));
            let figure = its.fold(Fixed::ONE, better);
            (0..RANGE_PARTS_HALVED).fold(figure, |x, _| x.sqrt())
        };
        (best(b"OffTgtRg", Fixed::min), best(b"DefTgtRg", Fixed::max))
    }

    /// Whether its ships are hidden on the galaxy screen: a `Cloaking`
    /// total above 1 (`0x49f4d0`).
    pub fn cloaked(&self) -> bool {
        self.data
            .as_deref()
            .is_some_and(|d| tag_sum(d, b"Cloaking").is_some_and(|v| v > Fixed::ONE))
    }

    /// Whether the SHIP TASK FORCE screen's Stealth box keeps it in the
    /// list: a `DefTgtRg` total above 1 (`0x5a3c40`; 1 when no part has
    /// the tag).
    pub fn stealthy(&self) -> bool {
        self.data
            .as_deref()
            .is_some_and(|d| tag_sum(d, b"DefTgtRg").is_some_and(|v| v > Fixed::ONE))
    }

    /// Its speed in a system (design `+0x88`, the fourth cached total),
    /// cut to a whole number.
    pub fn system_speed(&self) -> i64 {
        let total = |d: &moo3_data::ShipDesign| Fixed::from_raw(d.totals[3].0).trunc();
        self.data.as_deref().map_or(0, total)
    }

    /// `weapons` is the `WeaponsTable`, for how the guns look, which the
    /// design does not store.
    pub fn from_data(d: &moo3_data::ShipDesign, weapons: &[WeaponRow]) -> Self {
        Self {
            name: d.name.clone(),
            kind: HullKind::from_code(d.hull_style_code.as_str()),
            mission: d.mission,
            warp_speed: Fixed::from_raw(d.totals[4].0),
            colony_pods: tag_total(d, b"  Colony"),
            outpost_pods: tag_total(d, b" Outpost"),
            troop_capacity: tag_total(d, b"  TrpCap"),
            hull_size: hull_number(&d.hull.0),
            bombard: bombard_power(d),
            cost: Fixed::from_raw(d.totals[8].0),
            deleted: false,
            obsolete: false,
            combat: CombatProfile::from_data(d, weapons).into(),
            data: Some(std::sync::Arc::new(d.clone())),
        }
    }
}

/// `0x49f0f0`: `(c6 - '0') x 10 + c7 - '0' + 1` for the tag's bytes 6
/// and 7, whatever they are.
fn hull_number(tag: &[u8; 8]) -> i64 {
    (i64::from(tag[6]) - 48) * 10 + i64::from(tag[7]) - 47
}

/// A design's [`Design::bombard`].
fn bombard_power(d: &moo3_data::ShipDesign) -> Fixed {
    use moo3_data::ships::Item;
    let fx = |v: moo3_data::ships::Fixed| Fixed::from_raw(v.raw());
    d.items.iter().fold(Fixed::ZERO, |total, c| match &c.item {
        Item::Weapon(w) => {
            total + fx(w.stats().near_damage) * Fixed::from_int(i64::from(w.standard.count))
        }
        Item::MissileRack {
            number, chassis, ..
        } if *number > 0 => {
            total + crate::combat::Weapon::from_warhead(&chassis.warhead).near_damage
        }
        _ => total,
    })
}

/// `0x49ec80`: a tag's total over a design's items. Each item's value for
/// the tag counts once per copy of the item; `*` multiplies the running
/// total, anything else adds to it. The total is truncated to a whole
/// number. 0 when no item has the tag.
fn tag_total(d: &moo3_data::ShipDesign, tag: &[u8; 8]) -> i64 {
    tag_sum(d, tag).map_or(0, Fixed::trunc)
}

/// [`tag_total`] before it is cut to a whole number; `None` when no part
/// has the tag.
fn tag_sum(d: &moo3_data::ShipDesign, tag: &[u8; 8]) -> Option<Fixed> {
    let mut total: Option<Fixed> = None;
    for standard in standards(d) {
        for m in standard.modifiers.iter().filter(|m| m.target.0 == *tag) {
            let v = Fixed::from_raw(m.value.0) * Fixed::from_int(i64::from(standard.count));
            total = Some(match total {
                None => v,
                Some(t) if m.op == b'*' => t * v,
                Some(t) => t + v,
            });
        }
    }
    total
}

/// Each of a design's parts that a ship can carry several of.
fn standards(d: &moo3_data::ShipDesign) -> impl Iterator<Item = &moo3_data::ships::Standard> {
    use moo3_data::ships::Item;
    d.items.iter().filter_map(|c| match &c.item {
        Item::Weapon(w) => Some(&w.standard),
        Item::Empty(s) | Item::Standard(s) => Some(s),
        Item::Engine { standard, .. }
        | Item::Shield { standard, .. }
        | Item::ShieldSize { standard, .. }
        | Item::Warp { standard, .. }
        | Item::MissileRack { standard, .. } => Some(standard),
        Item::FighterChassis(f) => Some(&f.standard),
        _ => None,
    })
}

impl StableHash for Design {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.str(&self.name);
        h.u8(self.kind.code());
        h.u32(self.mission);
        h.value(&self.warp_speed);
        h.i64(self.colony_pods);
        h.i64(self.outpost_pods);
        h.i64(self.troop_capacity);
        h.i64(self.hull_size);
        h.value(&self.bombard);
        h.value(&self.cost);
        h.bool(self.deleted);
        h.bool(self.obsolete);
    }
}

/// A `StartingShipDesigns` row with its design found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartRow {
    /// `None` when no design file has the row's name; the row is then
    /// skipped.
    pub design: Option<Design>,
    pub count: i64,
    pub species: i64,
    pub race: i64,
}

/// What `empire`'s ships cost a turn (empire slot 334, `0x678770`, kept
/// at `+0x2bc` by slot 44): each ship's price (design `+0xb0`) times the
/// rate for ships in reserve (`rates[2]`) when it is in no task force, or
/// in service (`rates[3]`) when it is in one, halved for `Orbital` and
/// `Systship` hulls (`0x4626b0`), summed in fixed point and truncated.
///
/// System ships and orbitals outside task forces cost nothing: the New
/// Orions' 64 system ships are not in the sum their saves show, so the
/// original keeps them off the empire's reserve list (`+0x29c`). Nor do
/// ships away on an Antaran expedition ([`Fleets::away`]). What its
/// ground units cost (slot 335, `+0x2c0`) is [`crate::ground::upkeep`].
pub fn maintenance(
    rates: &[Fixed; 10],
    designs: &[Design],
    fleets: &Fleets,
    empire: EmpireId,
) -> i64 {
    use moo3_data::rules::fleet::upkeep;
    let mut sum = Fixed::ZERO;
    let on_map = |s: &&Ship| s.owner == empire && !s.gone && !fleets.away(s);
    for s in fleets.ships.iter().filter(on_map) {
        let Some(d) = designs.get(usize::from(s.design)) else {
            continue;
        };
        let rate = match (s.task_force.is_some(), d.kind) {
            (true, _) => rates[upkeep::SHIPS_IN_SERVICE],
            (false, HullKind::Star) => rates[upkeep::SHIPS_IN_RESERVE],
            (false, _) => continue,
        };
        let mut c = d.cost * rate;
        if d.kind != HullKind::Star {
            c = c.div_int(2);
        }
        sum += c;
    }
    sum.trunc()
}

/// A system ship or orbital, as the planet that pays for it sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hull {
    /// Its index in [`Fleets::ships`].
    pub ship: usize,
    pub orbital: bool,
    /// An orbital's planet ([`Ship::orbit`]).
    pub orbit: Option<u8>,
    /// What it costs a turn, before it is rounded.
    pub upkeep: Fixed,
}

/// Each empire's system ships and orbitals at a star.
pub type Garrisons = std::collections::BTreeMap<(u32, EmpireId), Vec<Hull>>;

/// What every empire's `Orbital` and `Systship` hulls cost a turn, by
/// star: half their price times the rate for ships in service
/// (`0x4626b0`). The planets pay it, not the empire
/// (`0x6a9780`): a planet for its orbitals and an empire's main planet in
/// a system for the system ships.
pub fn garrison_upkeep(
    rates: &[Fixed; 10],
    empires: &[crate::empire::Empire],
    fleets: &Fleets,
) -> Garrisons {
    use moo3_data::rules::fleet::upkeep;
    let mut out = Garrisons::new();
    for (ship, s) in fleets.ships.iter().enumerate().filter(|(_, s)| !s.gone) {
        let design = empires
            .iter()
            .find(|e| e.id == s.owner)
            .and_then(|e| e.designs.get(usize::from(s.design)));
        let Some(d) = design.filter(|d| d.kind != HullKind::Star) else {
            continue;
        };
        out.entry((s.star.0, s.owner)).or_default().push(Hull {
            ship,
            orbital: d.kind == HullKind::Orbital,
            orbit: s.orbit,
            upkeep: (d.cost * rates[upkeep::SHIPS_IN_SERVICE]).div_int(2),
        });
    }
    out
}

/// The rules for ships and task forces.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FleetRules {
    pub start: Vec<StartRow>,
    pub start_task_forces: Vec<StartTaskForce>,
    pub task_forces: TaskForceRules,
    pub travel: crate::travel::TravelCosts,
    pub colonists: crate::colonize::Colonists,
    /// `WeaponsTable`, for designs sent as orders.
    pub weapons: Vec<WeaponRow>,
    /// What the ship designer builds designs from (none in small test
    /// setups).
    pub design: Option<Arc<crate::designer::DesignRules>>,
    /// What units cost a turn, as a share of their price
    /// ([`moo3_data::rules::fleet::load_maintenance`]).
    pub maintenance: [Fixed; 10],
    /// What a ground unit of each type is priced at
    /// ([`crate::ground::unit_prices`]).
    pub unit_prices: [Fixed; crate::ground::unit::COUNT],
    /// What a scrapped unit pays back, as a share of its price
    /// ([`moo3_data::rules::fleet::load_scrap_values`]).
    pub scrap_values: [Fixed; 10],
    /// The premade design named `Guardian` (`0x49f070`), the Guardian's
    /// one design ([`crate::guardian`]); without it there is no Guardian.
    pub guardian: Option<Design>,
}

impl FleetRules {
    pub fn new(rules: &GameRules, designs: &ShipDesigns) -> Self {
        let weapons = WeaponRow::from_table(&rules.combat.weapons);
        let guardian = designs
            .iter()
            .find(|(_, d)| d.name == "Guardian")
            .map(|(_, d)| Design::from_data(d, &weapons));
        Self {
            start: rules
                .starting_ships
                .designs
                .iter()
                .map(|r| StartRow {
                    design: designs
                        .by_file_name(&r.file)
                        .map(|(_, d)| Design::from_data(d, &weapons)),
                    count: r.count,
                    species: r.species,
                    race: r.race,
                })
                .collect(),
            start_task_forces: rules.starting_ships.task_forces.clone(),
            task_forces: rules.task_forces.clone(),
            travel: crate::travel::TravelCosts::from_data(&rules.star_lanes.speed),
            colonists: crate::colonize::Colonists::from_data(&rules.colonists),
            weapons,
            design: Some(Arc::new(crate::designer::DesignRules {
                tech: rules.tech.clone(),
                combat: rules.combat.clone(),
            })),
            maintenance: rules.maintenance,
            unit_prices: crate::ground::unit_prices(&rules.tech),
            scrap_values: rules.scrap_values,
            guardian,
        }
    }

    /// The starting rows for an empire of this species and race
    /// (`0x672d40`): the rows made for it if there are any, otherwise the
    /// rows for every empire (species and race both below 0).
    pub fn start_rows(&self, species: Option<i64>, race: Option<i64>) -> Vec<&StartRow> {
        let own: Vec<_> = self
            .start
            .iter()
            .filter(|r| Some(r.species) == species && Some(r.race) == race)
            .collect();
        if own.is_empty() {
            self.start
                .iter()
                .filter(|r| r.species < 0 && r.race < 0)
                .collect()
        } else {
            own
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Ship {
    pub id: ShipId,
    pub owner: EmpireId,
    /// Index into the owner's [`crate::Empire::designs`].
    pub design: u16,
    pub star: StarId,
    pub task_force: Option<TaskForceId>,
    /// Gone for good: landed as a colony or outpost, or destroyed in
    /// battle. Its id is not reused.
    pub gone: bool,
    /// Turns it still waits in the reserve before it may join a task
    /// force (`+8`, the "delay box"): set when its task force disbands
    /// ([`regroup_turns`]), counted down at the start of its empire's
    /// turn.
    pub regroup: u8,
    /// For a system ship with colony or outpost pods, the orbit in its
    /// own system of the planet it is to settle at the end of the turn
    /// (system `+0x12c`, a map by ship; order `0x41`).
    pub settle: Option<u8>,
    /// For an orbital, the orbit of the planet it was built at and stays
    /// at (planet `+0x15c`'s list). `None` for every other hull, and for an
    /// orbital whose planet is not known, which counts at all of its
    /// owner's there.
    pub orbit: Option<u8>,
    /// The people aboard, when not its owner's own (`+0xa` the race,
    /// `+0xb` the species): the most numerous of the planet that built it
    /// (`0x666e50`, `0x4622e0`). They are who a colony or outpost ship
    /// settles.
    pub people: Option<crate::system::People>,
}

impl Ship {
    /// Whether an orbital is at the planet in `orbit` of `star`.
    pub fn guards(&self, star: StarId, orbit: u8) -> bool {
        self.star == star && self.orbit.map_or(true, |o| o == orbit)
    }
}

/// A figure added up over the orbitals at each planet.
#[derive(Debug, Clone, Default)]
pub struct Stations(std::collections::BTreeMap<(EmpireId, StarId, Option<u8>), i64>);

impl Stations {
    pub fn add(&mut self, ship: &Ship, n: i64) {
        let key = (ship.owner, ship.star, ship.orbit);
        *self.0.entry(key).or_insert(0) += n;
    }

    /// `owner`'s at the planet in `orbit` of `star`.
    pub fn at(&self, owner: EmpireId, star: StarId, orbit: u8) -> i64 {
        let of = |o| self.0.get(&(owner, star, o)).copied().unwrap_or(0);
        of(Some(orbit)) + of(None)
    }
}

/// The longest a ship waits after its task force disbands.
pub(crate) const LONGEST_REGROUP: u8 = 10;

/// The turns a ship waits after its task force disbands (`0x462490`):
/// `5 x 70 / speed x sqrt(systems)`, rounded up, held to 2 to 10.
/// `speed` is the design's warp speed and `systems` the systems of the
/// empire's first sector (empire slot 206), in the port the systems it
/// holds. The original checks the speed against 70 and 700 and the
/// systems against 0 but keeps neither result; a speed of 0 would divide
/// by zero, which only star ships, all with a warp drive, can reach. The
/// port gives such a ship the longest wait.
pub fn regroup_turns(speed: Fixed, systems: i64) -> u8 {
    if speed.raw() <= 0 {
        return LONGEST_REGROUP;
    }
    let ratio = Fixed::from_raw((70i64 << 32) / speed.raw());
    let root = Fixed::from_int(i64::from(systems as i16)).sqrt();
    let turns = Fixed::from_int(5) * (ratio * root);
    if turns <= Fixed::from_int(2) {
        2
    } else if turns >= Fixed::from_int(10) {
        LONGEST_REGROUP
    } else {
        crate::projects::ceil(turns) as u8
    }
}

impl StableHash for Ship {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.id);
        h.bool(self.gone);
        h.value(&self.owner);
        h.u32(u32::from(self.design));
        h.value(&self.star);
        match self.task_force {
            Some(t) => {
                h.bool(true);
                h.value(&t);
            }
            None => h.bool(false),
        }
        if self.regroup != 0 {
            h.u8(0x52);
            h.u8(self.regroup);
        }
        if let Some(orbit) = self.settle {
            h.u8(0x53);
            h.u8(orbit);
        }
        if let Some(orbit) = self.orbit {
            h.u8(0x54);
            h.u8(orbit);
        }
        if let Some(p) = self.people {
            h.u8(0x55);
            h.u8(p.species);
            h.u8(p.race);
        }
    }
}

/// A task force's three rings of ships.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rings {
    pub core: Vec<ShipId>,
    pub escorts: Vec<ShipId>,
    pub pickets: Vec<ShipId>,
}

impl Rings {
    /// Ring 0 the core, 1 the escorts, 2 the pickets.
    fn nth(&mut self, k: usize) -> &mut Vec<ShipId> {
        self.ring(match k {
            0 => Role::Core,
            1 => Role::Escort,
            _ => Role::Picket,
        })
    }

    pub fn len(&self) -> usize {
        self.core.len() + self.escorts.len() + self.pickets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn ring(&mut self, role: Role) -> &mut Vec<ShipId> {
        match role {
            Role::Core => &mut self.core,
            Role::Escort => &mut self.escorts,
            Role::Picket => &mut self.pickets,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TaskForce {
    pub id: TaskForceId,
    pub owner: EmpireId,
    pub name: String,
    /// A row of `MissionShips`.
    pub mission: u8,
    /// A row of `ShipNumbers`.
    pub size: u8,
    pub stealth: u8,
    /// The star it is at, or last left.
    pub star: StarId,
    pub rings: Rings,
    /// The lane it is on, if it is between stars.
    pub travel: Option<crate::travel::Leg>,
    /// Stars still to go to, after the one it is heading for (orders 64).
    pub route: Vec<StarId>,
    /// The planet it is to settle when it gets there (order 73, mission
    /// `1`): its star and orbit.
    pub colonize: Option<(StarId, u8)>,
    /// Its mission is over (`0x49a340`): its ships went back to the empire.
    pub disbanded: bool,
    /// Order 79 marked it to be disbanded before the turn's battles
    /// (`tFlotilla` `+0x09`).
    pub disbanding: bool,
    /// Order 77 marked it to be scrapped before the turn's battles
    /// (`tFlotilla` `+0x0a`, the FLEETS tab's SCRAP TASK FORCE).
    pub scrapping: bool,
    /// Ground forces aboard (`+0x94`).
    pub troops: Vec<crate::ground::GroundForce>,
    /// Away on an Antaran expedition (order 86 took its ships off the
    /// map, `tFlotilla` `+0x50`): it is in no battle, moves nowhere and
    /// takes no orders.
    pub expedition: bool,
    /// What the military AI has it doing (order 73 kinds 2 to 5, the AI's
    /// own bookkeeping: the engine acts only on kind 1, settling).
    pub duty: Option<Duty>,
    /// The star it last left (`tFlotilla` `+0x2a`), which a retreat from
    /// a space battle takes it back to. `None` until it has moved.
    pub last_star: Option<StarId>,
    /// It got away from a space battle (`+0x2c`, set by `0x639770`): it
    /// takes no route, duty or settling order until the turn's move step,
    /// which clears this (`0x49c8b0`).
    pub blocked: bool,
    /// Made since the empire's military last gave its orders: it is on
    /// the military's list of its own task forces (military `+0x50`,
    /// added by the constructor `0x49bc30` through `0x49e520`), so the
    /// military's next deployment looks at it. The empire's slot 9
    /// (`0x6240b0`) empties the lists after the computer players' orders
    /// are given; a task force is on its own empire's list only once.
    pub fresh: bool,
    /// The planet a New Orions strike force was sent at, by its orbit
    /// (order 73 `+0x24`); `None` for any other.
    pub strike_orbit: Option<u8>,
    /// How often it has tried to settle its planet while a ministry sends
    /// it (`+0x6c`, `0x49aef0`; not in a save): after the first failure it
    /// tries another planet of the star, after the second it is disbanded
    /// (`0x65b200`).
    pub landings: u8,
}

/// A computer empire's task force duty (order 73, `tFlotilla` `+0x20`
/// kind and `+0x26` star).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Duty {
    /// 2 guard, 3 defend a threatened system, 5 attack; see
    /// [`duty`](self::duty).
    pub kind: u8,
    pub target: StarId,
    /// The empire it attacks (`+0x27`).
    pub against: Option<EmpireId>,
}

/// Order 73 kinds the AI sets (task force `+0x20`). A new task force has
/// none (-1, `None` here); finishing an order (`0x49bfa0`) leaves none.
pub mod duty {
    /// Explore a star: the sector admiral's scouts (`0x65a0b0`). The
    /// military leaves these alone.
    pub const EXPLORE: u8 = 0;
    /// Guard the system it is in: a settling task force left with only
    /// ships without pods (`0x49aef0`).
    pub const GUARD: u8 = 2;
    /// The military counts it free, as one with no order (`0x62e3b0`).
    /// What sets it is not traced; no sample holds one.
    pub const FREE: u8 = 4;
    /// Defend a system an enemy threatens (`0x62fde0`).
    pub const DEFEND: u8 = 3;
    /// Attack another empire's system (`0x630b10`, `0x630560`).
    pub const ATTACK: u8 = 5;
}

impl TaskForce {
    /// On the map and not finished: it can be given orders.
    pub fn active(&self) -> bool {
        !self.disbanded && !self.expedition
    }

    /// Whether it has one of the orders a computer or a viceroy gives, or
    /// COLONY and OUTPOST (`+0x20`, -1 for none). A route alone is none.
    pub fn has_order(&self) -> bool {
        self.colonize.is_some() || self.duty.is_some()
    }
}

impl StableHash for TaskForce {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.id);
        h.value(&self.owner);
        h.str(&self.name);
        h.u8(self.mission);
        h.u8(self.size);
        h.u8(self.stealth);
        h.value(&self.star);
        h.value(&self.rings.core);
        h.value(&self.rings.escorts);
        h.value(&self.rings.pickets);
        match &self.travel {
            Some(leg) => {
                h.bool(true);
                h.value(leg);
            }
            None => h.bool(false),
        }
        h.value(&self.route);
        match self.colonize {
            Some((star, orbit)) => {
                h.bool(true);
                h.value(&star);
                h.u8(orbit);
            }
            None => h.bool(false),
        }
        h.bool(self.disbanded);
        h.bool(self.disbanding);
        h.value(&self.troops);
        h.bool(self.expedition);
        match self.duty {
            Some(d) => {
                h.bool(true);
                h.u8(d.kind);
                h.value(&d.target);
                match d.against {
                    Some(e) => {
                        h.bool(true);
                        h.value(&e);
                    }
                    None => h.bool(false),
                }
            }
            None => h.bool(false),
        }
        // Hashed only when set, each behind a tag.
        if let Some(s) = self.last_star {
            h.u8(0x4c);
            h.value(&s);
        }
        if self.blocked {
            h.u8(0x42);
        }
        if self.fresh {
            h.u8(0x46);
        }
        if let Some(o) = self.strike_orbit {
            h.u8(0x53);
            h.u8(o);
        }
        if self.scrapping {
            h.u8(0x58);
        }
        if self.landings > 0 {
            h.u8(0x4e);
            h.u8(self.landings);
        }
    }
}

/// Every ship and task force in the game.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Fleets {
    /// A ship's id is its index.
    pub ships: crate::shared::Shared<Vec<Ship>>,
    /// A task force's id is its index.
    pub task_forces: crate::shared::Shared<Vec<TaskForce>>,
    /// The game's space combat timer in minutes, `None` for no limit
    /// ([`crate::GalaxyConfig::combat_timer`]).
    pub combat_timer: Option<u32>,
    /// This turn's orders for the space battles.
    pub battle_orders: crate::battle_orders::BattleOrders,
    /// Task forces on their military's list twice, until the computer
    /// players have given their orders ([`Fleets::relist`]).
    pub listed_twice: Vec<TaskForceId>,
    /// The empires that see each task force, by its id, a bit each: what the
    /// scan of the last turn's end found ([`crate::sight::scan`]; task force
    /// `+0x1c`). One made since has no entry: only its owner sees it. Empty
    /// before the first scan, and in games by older rules
    /// ([`crate::state::PastRules::sees_unexplored_lanes`]).
    pub seen: Vec<u32>,
    /// How many places each empire's list of task forces has, the empty
    /// ones too ([`Fleets::places_of`]).
    pub places: std::collections::BTreeMap<EmpireId, u32>,
    /// The ships this turn's space battles destroyed: their task force, the
    /// ring they were in and their design. The original takes them out of the
    /// rings only as the turn ends; empty between turns.
    #[serde(skip)]
    pub fallen: Vec<(TaskForceId, u8, u16)>,
    /// What the missile racks each ship fired empty in this turn's space
    /// battles would have added to a bombardment ([`Design::bombard`]): a
    /// rack answers only while it has missiles left. Every battle starts
    /// with full racks; empty between turns.
    #[serde(skip)]
    pub emptied: std::collections::BTreeMap<ShipId, Fixed>,
    /// The system ships that were in this turn's space battles, the lost ones
    /// too. Each empire's there are one task force in a battle, and bombard with
    /// the others after it ([`crate::bombardment::phase`]); empty between turns.
    #[serde(skip)]
    pub defended: std::collections::BTreeSet<ShipId>,
}

impl Fleets {
    /// Ground units a task force can carry (`0x49ba50`): the troop
    /// capacity of each ship in it (`0x462340`), from its owner's
    /// `designs`.
    pub fn troop_capacity(&self, task_force: usize, designs: &[Design]) -> i64 {
        let Some(tf) = self.task_forces.get(task_force) else {
            return 0;
        };
        tf.rings
            .core
            .iter()
            .chain(&tf.rings.escorts)
            .chain(&tf.rings.pickets)
            .filter_map(|id| self.ships.get(id.0 as usize))
            .filter(|s| !s.gone)
            .filter_map(|s| designs.get(usize::from(s.design)))
            .map(|d| d.troop_capacity)
            .sum()
    }

    /// Whether a task force without `fallen`, a ship just taken out of it, ends
    /// (`0x4998c0`): it was a colony or outpost ship and none of either is
    /// left, or it carried troops and no other does. Only one with an order
    /// does ([`TaskForce::has_order`]); that is for the caller to ask.
    fn spent(&self, task_force: usize, fallen: &Design, designs: &[Design]) -> bool {
        let Some(tf) = self.task_forces.get(task_force) else {
            return false;
        };
        if fallen.troop_capacity != 0 {
            return self.troop_capacity(task_force, designs) == 0;
        }
        let settles = |d: &Design| d.colony_pods != 0 || d.outpost_pods != 0;
        let r = &tf.rings;
        settles(fallen)
            && !(r.core.iter().chain(&r.escorts).chain(&r.pickets))
                .filter_map(|id| self.ships.get(id.0 as usize))
                .filter(|s| !s.gone)
                .filter_map(|s| designs.get(usize::from(s.design)))
                .any(settles)
    }

    /// The ships `fallen` in battle, with their rings and designs, are taken
    /// out of a task force, ring by ring (`0x499b10`): whether it ends for it
    /// ([`Self::spent`]). Until it does, each that carried troops leaves it
    /// only those it still has room for.
    pub(crate) fn take_fallen(
        &mut self,
        task_force: usize,
        fallen: &[(u8, u16)],
        designs: &[Design],
    ) -> bool {
        let tf = self.task_forces.get(task_force);
        if !tf.is_some_and(|t| t.active() && t.has_order()) {
            return false;
        }
        for (_, design) in fallen {
            let Some(d) = designs.get(usize::from(*design)) else {
                continue;
            };
            if self.spent(task_force, d, designs) {
                return true;
            }
            if d.troop_capacity != 0 {
                self.cap_troops(task_force, designs);
            }
        }
        false
    }

    /// `EvShADes` on one task force (empire slot 151, `0x67b950`): for
    /// each of `n`, a random ring or, when it is empty, the next (the
    /// third is never looked at: none is found and the draws stop), and a
    /// random ship of it, taken out (`0x4998c0`) and destroyed. Returns
    /// how many were destroyed.
    ///
    /// Taking a ship out can end the task force, when it has an order
    /// (`+0x20` not -1, `ordered`): a colony or outpost ship when none of either is
    /// left, or a transport when the rest carry no troops. It disbands
    /// (`0x49a340`), its other ships going to wait, and the ship taken
    /// out is lost without being counted. A transport taken out of one
    /// that still carries troops makes it drop any it has no room for
    /// (`0x49ba50`).
    pub(crate) fn destroy_drawn(
        &mut self,
        task_force: usize,
        n: i64,
        designs: &[Design],
        ordered: bool,
        regroup: impl Fn(&Ship) -> (u8, Option<StarId>),
        rng: &mut GameRng,
    ) -> i64 {
        let mut destroyed = 0;
        for _ in 0..n.max(0) {
            let Some(t) = self.task_forces.get_mut(task_force) else {
                break;
            };
            let mut ring = rng.range_i64(0, 3) as usize;
            if t.rings.nth(ring).is_empty() {
                ring = (ring + 1) % 3;
            }
            let count = t.rings.nth(ring).len();
            if count == 0 {
                break;
            }
            let k = rng.range_i64(0, count as i64) as usize;
            let id = t.rings.nth(ring).remove(k);
            let figures = |ships: &[Ship], id: ShipId| {
                ships
                    .get(id.0 as usize)
                    .and_then(|s| designs.get(usize::from(s.design)))
                    .map_or((0, 0, 0), |d| {
                        (d.colony_pods, d.outpost_pods, d.troop_capacity)
                    })
            };
            let (colony, outpost, carry) = figures(&self.ships, id);
            let left = |f: fn((i64, i64, i64)) -> i64| -> i64 {
                let r = &self.task_forces[task_force].rings;
                r.core
                    .iter()
                    .chain(&r.escorts)
                    .chain(&r.pickets)
                    .map(|&s| f(figures(&self.ships, s)))
                    .sum()
            };
            let ends = if carry == 0 {
                ordered && (colony != 0 || outpost != 0) && left(|x| x.0) == 0 && left(|x| x.1) == 0
            } else {
                left(|x| x.2) == 0 && ordered
            };
            let reroom = carry != 0 && !ends && left(|x| x.2) != 0;
            if let Some(s) = self.ships.get_mut(id.0 as usize) {
                s.gone = true;
                s.task_force = None;
            }
            if ends {
                self.disband(task_force, &regroup);
                continue;
            }
            if reroom {
                self.cap_troops(task_force, designs);
            }
            destroyed += 1;
        }
        destroyed
    }

    /// Take the dead ships out of every task force's rings (`0x499b10`)
    /// and give the task forces on the map that have none left (`+0x75`,
    /// `0x49bb90`).
    pub(crate) fn drop_dead_ships(&mut self) -> Vec<usize> {
        let ships = &self.ships;
        let lives = |s: &ShipId| ships.get(s.0 as usize).is_some_and(|s| !s.gone);
        let mut empty = Vec::new();
        for (i, tf) in self.task_forces.iter_mut().enumerate() {
            if !tf.active() {
                continue;
            }
            tf.rings.core.retain(lives);
            tf.rings.escorts.retain(lives);
            tf.rings.pickets.retain(lives);
            if tf.rings.is_empty() {
                empty.push(i);
            }
        }
        empty
    }

    /// Drop the ground units a task force has no room for (`0x49ba50`),
    /// last force and last unit first; they are lost. Forces left empty
    /// stay.
    pub(crate) fn cap_troops(&mut self, task_force: usize, designs: &[Design]) {
        let room = self.troop_capacity(task_force, designs);
        let Some(tf) = self.task_forces.get_mut(task_force) else {
            return;
        };
        let carried: i64 = tf.troops.iter().map(|f| f.units.len() as i64).sum();
        let mut over = carried - room;
        for force in tf.troops.iter_mut().rev() {
            while over > 0 && force.units.pop().is_some() {
                over -= 1;
            }
        }
    }

    /// End a task force's mission (`0x49a340`): its ships go back to the
    /// empire.
    /// Disband a task force (`0x49a340`): its ships go back to the
    /// reserve, each to wait as `regroup` gives (`0x499b90`, ring by ring,
    /// last ship first). The reserve is a list of the empire's own
    /// (`+0x29c`, `tEmpire_v236`, `0x676980`) and at no star: a save keeps
    /// it apart from the sectors' ships, and the port puts it at the
    /// empire's home star as [`crate::original::fleets`] does on loading,
    /// the second value `regroup` gives. So a ship whose task force
    /// disbands far away is back where new task forces form.
    pub(crate) fn disband(
        &mut self,
        task_force: usize,
        regroup: impl Fn(&Ship) -> (u8, Option<StarId>),
    ) {
        let Some(tf) = self.task_forces.get_mut(task_force) else {
            return;
        };
        tf.disbanded = true;
        let ships: Vec<_> = tf
            .rings
            .core
            .drain(..)
            .chain(tf.rings.escorts.drain(..))
            .chain(tf.rings.pickets.drain(..))
            .collect();
        for id in ships {
            if let Some(s) = self.ships.get_mut(id.0 as usize) {
                s.task_force = None;
                let (wait, home) = regroup(s);
                s.regroup = wait;
                if let Some(home) = home {
                    s.star = home;
                }
            }
        }
    }
}

impl StableHash for Fleets {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.ships);
        h.value(&self.task_forces);
        h.bool(self.combat_timer.is_some());
        h.u32(self.combat_timer.unwrap_or(0));
        h.value(&self.battle_orders);
        // Only the turn an original save is opened has any.
        for t in &self.listed_twice {
            h.value(t);
        }
        for (&e, &places) in &self.places {
            h.u32(e.0);
            h.u32(places);
        }
        // None by the older rules, whose hashes stay as they were.
        for &seen in &self.seen {
            h.u32(seen);
        }
    }
}

impl Fleets {
    /// How many places `owner`'s list of task forces has (its sector's
    /// `+0x70`). A new task force takes the first empty one, and the list
    /// grows only when there is none (`0x6c3640`, `0x6c3710`); it never
    /// shrinks. The original numbers the next task force's name by it
    /// (`0x5a37b0`).
    pub fn places_of(&self, owner: EmpireId) -> u32 {
        self.places.get(&owner).copied().unwrap_or(0)
    }

    /// Adds a task force that is not there: the place of one an order did not
    /// form ([`crate::GameState::with_orders_shown`]).
    pub(crate) fn push_none(&mut self, owner: EmpireId) {
        let places = self.places.clone();
        let none = Rings::default();
        let id = push_task_force(self, owner, StarId(0), 0, 0, 0, None, none);
        self.task_forces[id.0 as usize].disbanded = true;
        self.places = places;
    }

    /// Makes `owner`'s list long enough for its task forces, less those on
    /// an expedition, which are on another.
    pub(crate) fn make_places(&mut self, owner: EmpireId) {
        let mine = |t: &&TaskForce| t.owner == owner && t.active() && !t.expedition;
        let held = self.task_forces.iter().filter(mine).count() as u32;
        let places = self.places.entry(owner).or_default();
        *places = held.max(*places);
    }

    /// Put every task force on its military's list, as the original does
    /// when it loads a save (bug 104): it makes each one with the
    /// constructor (`0x6108c0`, `0x49bc30`), which lists it, after it read
    /// the saved lists. One a saved list held is then listed twice.
    pub fn relist(&mut self) {
        let active = |t: &&mut TaskForce| t.active();
        self.listed_twice.clear();
        for tf in self.task_forces.iter_mut().filter(active) {
            if tf.fresh {
                self.listed_twice.push(tf.id);
            }
            tf.fresh = true;
        }
    }

    /// Empty every military's lists (`0x6240b0`): a task force made from
    /// here on is new to its military's next orders.
    pub fn empty_lists(&mut self) {
        for tf in &mut self.task_forces {
            tf.fresh = false;
        }
        self.listed_twice.clear();
    }

    /// It is off the map on an Antaran expedition. The original takes such
    /// a task force off its empire's list (order 86), so its ships are in
    /// none of the empire's sums: they cost no upkeep, for one.
    pub fn away(&self, ship: &Ship) -> bool {
        ship.task_force
            .and_then(|t| self.task_forces.get(t.0 as usize))
            .is_some_and(|t| t.expedition)
    }

    /// The task forces in the order their militaries' lists hold them,
    /// those listed twice first and again.
    pub fn listed(&self) -> impl Iterator<Item = &TaskForce> {
        self.listed_twice
            .iter()
            .filter_map(|t| self.task_forces.get(t.0 as usize))
            .chain(&self.task_forces)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Core,
    Escort,
    Picket,
}

/// A ring holds at most 12 stacks; ships of one design share a stack
/// (`0x5a1a90`).
const RING_STACKS: usize = 12;

struct Builder<'a> {
    rules: &'a TaskForceRules,
    designs: &'a [Design],
    ships: &'a [Ship],
    rings: Rings,
}

impl Builder<'_> {
    fn design(&self, ship: ShipId) -> Option<&Design> {
        let s = self.ships.get(ship.0 as usize)?;
        self.designs.get(usize::from(s.design))
    }

    /// `MissionShipRules` for the ship's mission, column `role`
    /// (`0x5a0940`); 0 when there is no such row.
    fn role_value(&self, ship: ShipId, role: Role) -> u8 {
        let Some(d) = self.design(ship) else { return 0 };
        let Some(row) = self.rules.ships.get(d.mission as usize) else {
            return 0;
        };
        match role {
            Role::Core => row.core,
            Role::Escort => row.escort,
            Role::Picket => row.picket,
        }
    }

    /// Put a ship in a ring (`0x5a1a90`): only star ships, only in a ring
    /// its mission allows, and only if the ring has the design's stack or
    /// room for a new one.
    fn add(&mut self, ship: ShipId, role: Role) -> bool {
        let Some(d) = self.design(ship) else {
            return false;
        };
        if d.kind != HullKind::Star || self.role_value(ship, role) == 0 {
            return false;
        }
        let design = self.ships[ship.0 as usize].design;
        let ships = self.ships;
        let ring = self.rings.ring(role);
        let mut stacks: Vec<u16> = ring.iter().map(|s| ships[s.0 as usize].design).collect();
        stacks.sort_unstable();
        stacks.dedup();
        if !stacks.contains(&design) && stacks.len() >= RING_STACKS {
            return false;
        }
        ring.push(ship);
        true
    }
}

/// Every empire's two size settings (`+0x210` and `+0x211`): its starting
/// government sets both to 4 (`0x685140`), so a task force is filled to
/// its size's most ships while the pool lasts.
pub const SIZE_SETTINGS: (u8, u8) = (4, 4);

/// Which ships of the reserve a new task force takes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShipOrder {
    /// The fastest between stars, of equals the fastest in a system, then as
    /// they stand in the reserve: the builder sorts its ships so each time
    /// it takes them (`0x5a3a90`, by `0x5a42e0`).
    FastestFirst,
    /// As they stand in the reserve
    /// ([`crate::PastRules::ships_as_listed`]).
    AsListed,
}

impl ShipOrder {
    /// Put `pool`, ships in the reserve's order, in this one.
    ///
    /// The original's sort mixes ships of the same speeds (`0x5a4650`), by a
    /// count no save keeps, unless its switch for a repeatable game is on
    /// (`0x5a4390`). The port keeps those as they stand in the reserve, as the
    /// original does with the switch.
    pub fn sort(self, designs: &[Design], ships: &[Ship], pool: &mut [ShipId]) {
        if self == ShipOrder::AsListed {
            return;
        }
        pool.sort_by_cached_key(|id| {
            let ship = ships.get(id.0 as usize);
            let design = ship.and_then(|s| designs.get(usize::from(s.design)));
            let speeds = design.map(|d| (d.warp_speed, d.combat.speed));
            std::cmp::Reverse(speeds.unwrap_or_default())
        });
    }
}

/// Fill a task force of `mission` and `size` from `pool` (`0x5a2170`),
/// in `order`, taking the ships it uses out of `pool`. `spread` is the empire's two
/// size settings (empire `+0x210`, each 0 to 4): how far between the
/// size's least and most ships to fill, and how many of those extra ships
/// must fit the mission. `None` when the pool cannot make the task force.
///
/// Transport task forces (mission 5) take a separate path
/// ([`build_transport`]): they get `None` here.
#[allow(clippy::too_many_arguments)]
pub fn build(
    rules: &TaskForceRules,
    order: ShipOrder,
    designs: &[Design],
    ships: &[Ship],
    pool: &mut Vec<ShipId>,
    mission: u8,
    size: u8,
    spread: (u8, u8),
) -> Option<Rings> {
    let sizes = rules.sizes.get(usize::from(size))?;
    let row = rules.missions.get(usize::from(mission))?;
    if mission == 5 || sizes.max < sizes.min {
        return None;
    }
    order.sort(designs, ships, pool);
    let (a, b) = (i32::from(spread.0.min(4)), i32::from(spread.1.min(4)));
    let span = (i32::from(sizes.max) - i32::from(sizes.min)) * a / 4;
    let fill_to = i32::from(sizes.min) + span;
    let core_target = b * span / 4 + i32::from(sizes.mission);
    let escorts = if row.escort_rules {
        i32::from(sizes.escorts)
    } else {
        0
    };
    let pickets = i32::from(sizes.pickets);
    let mut bld = Builder {
        rules,
        designs,
        ships,
        rings: Rings::default(),
    };
    // A mission ship for this task force (`0x5a06b0`).
    let fits = |bld: &Builder<'_>, s: ShipId| {
        bld.design(s).is_some_and(|d| {
            d.mission <= 9 && row.ships.get(d.mission as usize).copied() == Some(1)
        })
    };
    let mut total = 0;
    let mut core = 0;
    let mut picket = 0;
    // Mission ships: core if they may be, otherwise pickets.
    let mut i = 0;
    while i < pool.len() && core < core_target {
        let s = pool[i];
        if fits(&bld, s) {
            if !bld.add(s, Role::Core) {
                if !bld.add(s, Role::Picket) {
                    return None;
                }
                picket += 1;
            }
            total += 1;
            core += 1;
            pool.remove(i);
        } else {
            i += 1;
        }
    }
    if core < i32::from(sizes.mission) {
        return None;
    }
    let mut escort = 0;
    let mut i = 0;
    while i < pool.len() && escort < escorts {
        let s = pool[i];
        if bld.role_value(s, Role::Escort) == 1 {
            if !bld.add(s, Role::Escort) {
                return None;
            }
            total += 1;
            escort += 1;
            pool.remove(i);
        } else {
            i += 1;
        }
    }
    if escort < escorts {
        return None;
    }
    let mut i = 0;
    while i < pool.len() && picket < pickets {
        let s = pool[i];
        if bld.role_value(s, Role::Picket) == 1 {
            if !bld.add(s, Role::Picket) {
                return None;
            }
            total += 1;
            picket += 1;
            pool.remove(i);
        } else {
            i += 1;
        }
    }
    if picket < pickets {
        return None;
    }
    // Up to the size wanted: mission ships, then escorts, pickets and core
    // ships of any mission.
    let mut i = 0;
    while i < pool.len() && total < fill_to {
        let s = pool[i];
        if fits(&bld, s) {
            if !bld.add(s, Role::Core) && !bld.add(s, Role::Picket) {
                return None;
            }
            total += 1;
            pool.remove(i);
        } else {
            i += 1;
        }
    }
    for role in [Role::Escort, Role::Picket, Role::Core] {
        let mut i = 0;
        while i < pool.len() && total < fill_to {
            let s = pool[i];
            if bld.role_value(s, role) == 1 {
                if !bld.add(s, role) {
                    return None;
                }
                total += 1;
                pool.remove(i);
            } else {
                i += 1;
            }
        }
    }
    Some(bld.rings)
}

/// The ship mission of transports (design `+0x48`).
pub const TRANSPORT_SHIP: u32 = 7;

/// Fill a transport task force for `troops` ground units from `pool`
/// (`0x5a3190`) in `order`, taking the ships it uses out of `pool`. `None` when the
/// pool's ships cannot carry them all (their `TrpCap`, counted over every
/// ship in the pool), when the transports among them cannot, when no size
/// has room for the transports with its escorts and pickets, or when there
/// are not enough of those.
///
/// Transports go in the core, last in the pool first (so the slowest of
/// them), until they carry the troops. The size is the smallest whose `MaxShip` holds them with
/// its `Escorts` and `Pickets`; escort-capable ships then fill the
/// escorts and picket-capable ones the pickets, first in the pool first.
pub fn build_transport(
    rules: &TaskForceRules,
    order: ShipOrder,
    designs: &[Design],
    ships: &[Ship],
    pool: &mut Vec<ShipId>,
    troops: i64,
) -> Option<(Rings, u8)> {
    let mut bld = Builder {
        rules,
        designs,
        ships,
        rings: Rings::default(),
    };
    let capacity = |bld: &Builder<'_>, s: ShipId| bld.design(s).map_or(0, |d| d.troop_capacity);
    if pool.iter().map(|&s| capacity(&bld, s)).sum::<i64>() < troops {
        return None;
    }
    order.sort(designs, ships, pool);
    let mut carried = 0;
    let mut transports = 0;
    let mut i = pool.len();
    while carried < troops && i > 0 {
        i -= 1;
        let s = pool[i];
        let c = capacity(&bld, s);
        let transport = bld.design(s).is_some_and(|d| d.mission == TRANSPORT_SHIP);
        if transport && c > 0 && bld.add(s, Role::Core) {
            transports += 1;
            carried += c;
            pool.remove(i);
        }
    }
    if carried < troops {
        return None;
    }
    let size = rules.sizes.iter().position(|z| {
        transports + i32::from(z.escorts) + i32::from(z.pickets) <= i32::from(z.max)
    })?;
    let sizes = &rules.sizes[size];
    for (role, want) in [(Role::Escort, sizes.escorts), (Role::Picket, sizes.pickets)] {
        let mut have = 0u8;
        let mut i = 0;
        while i < pool.len() && have < want {
            let s = pool[i];
            if bld.role_value(s, role) == 1 {
                if !bld.add(s, role) {
                    return None;
                }
                have += 1;
                pool.remove(i);
            } else {
                i += 1;
            }
        }
        if have < want {
            return None;
        }
    }
    Some((bld.rings, size as u8))
}

/// Give an empire its starting designs and ships at its home star
/// (`0x672d40`). Every row's design joins the empire's designs, even with
/// a count of 0. Orbital and system ships stay where they are made; the
/// rest wait at the home star for a task force.
pub fn give_starting_ships(
    rules: &FleetRules,
    fleets: &mut Fleets,
    empire: &mut crate::Empire,
    species: Option<i64>,
    race: Option<i64>,
) {
    let Some(home) = empire.home else { return };
    for row in rules.start_rows(species, race) {
        let Some(design) = &row.design else { continue };
        let Ok(index) = u16::try_from(empire.designs.len()) else {
            return;
        };
        empire.designs.push(design.clone());
        for _ in 0..row.count.max(0) {
            let id = ShipId(fleets.ships.len() as u32);
            fleets.ships.push(Ship {
                id,
                owner: empire.id,
                design: index,
                star: home,
                task_force: None,
                gone: false,
                regroup: 0,
                settle: None,
                people: None,
                orbit: empire.capital.filter(|_| design.kind == HullKind::Orbital),
            });
        }
    }
}

/// The ships a finished queue item makes (`0x666e70`): `count` ships of
/// the design at `star`, an orbital at the planet in `orbit`. System and orbital ships stay where they were
/// built; star ships join the empire's reserve, which is at no star
/// (`+0x29c`, `0x673140`), and the port's caller gives its home star.
/// `people` is [`Ship::people`].
pub fn launch(
    fleets: &mut Fleets,
    owner: EmpireId,
    (star, orbit): (StarId, Option<u8>),
    item: &crate::shipyard::BuildItem,
    people: Option<crate::system::People>,
) {
    for _ in 0..item.count.max(1) {
        let id = ShipId(fleets.ships.len() as u32);
        fleets.ships.push(Ship {
            id,
            owner,
            design: item.design,
            star,
            task_force: None,
            gone: false,
            regroup: 0,
            settle: None,
            orbit,
            people,
        });
    }
}

/// An empire's starting task forces (`0x6383b0`), from its free star
/// ships, at home. Only a person's empire starts with any
/// (`tAIMilitary_v9`, `0x6242e0`, on turn 1): a computer's ships all start
/// in its reserve.
pub fn form_starting_task_forces(rules: &FleetRules, fleets: &mut Fleets, empire: &crate::Empire) {
    let Some(home) = empire.home else { return };
    for row in &rules.start_task_forces {
        for _ in 0..row.count.max(0) {
            form_task_force(
                &rules.task_forces,
                ShipOrder::FastestFirst,
                fleets,
                empire.id,
                &empire.designs,
                home,
                row.mission,
                row.size,
                row.stealth,
                Some(row.name.clone()),
            );
        }
    }
}

/// The free star ships of `owner`, by id: a task force builder's ships
/// (`0x5a11c0`). The reserve is the whole empire's: a task force formed at
/// any system it gathers its fleets at takes from all of it.
pub fn free_ships(fleets: &Fleets, owner: EmpireId, designs: &[Design]) -> Vec<ShipId> {
    fleets
        .ships
        .iter()
        .filter(|s| {
            s.owner == owner
                && !s.gone
                && s.task_force.is_none()
                && s.regroup == 0
                && designs
                    .get(usize::from(s.design))
                    .is_some_and(|d| d.kind == HullKind::Star)
        })
        .map(|s| s.id)
        .collect()
}

/// The system ships of `owner` that can settle a planet of their star and
/// are not sent to one yet, by id, of every star that has any, by star.
/// Found in one look at the ships, which are over 100,000 late in a big
/// game.
pub(crate) fn system_settlers_by_star(
    fleets: &Fleets,
    owner: EmpireId,
    designs: &[Design],
) -> Vec<(StarId, Vec<ShipId>)> {
    let mut out = std::collections::BTreeMap::<u32, Vec<ShipId>>::new();
    for s in &fleets.ships {
        if s.owner == owner && free_to_settle(s, designs, List::Colony) {
            out.entry(s.star.0).or_default().push(s.id);
        }
    }
    out.into_iter().map(|(s, v)| (StarId(s), v)).collect()
}

/// Whether a ship is a system ship with the pods `list` wants, not sent to
/// a planet yet.
fn free_to_settle(s: &Ship, designs: &[Design], list: List) -> bool {
    !s.gone
        && s.settle.is_none()
        && designs
            .get(usize::from(s.design))
            .is_some_and(|d| d.kind == HullKind::System && list.pods(d) > 0)
}

/// The system ships of `owner` at `star` with the pods `list` wants that
/// are not sent to a planet yet, by id.
pub(crate) fn free_system_ships(
    fleets: &Fleets,
    owner: EmpireId,
    designs: &[Design],
    star: StarId,
    list: List,
) -> Vec<ShipId> {
    let here = |s: &&Ship| s.owner == owner && s.star == star;
    let ships = fleets.ships.iter().filter(here);
    ships
        .filter(|s| free_to_settle(s, designs, list))
        .map(|s| s.id)
        .collect()
}

/// Form a transport task force (mission 5) of `owner` at `star` that can
/// carry `troops` units ([`build_transport`]), with a made name.
/// `None` if the free ships cannot form it.
pub fn form_transport(
    rules: &TaskForceRules,
    order: ShipOrder,
    fleets: &mut Fleets,
    owner: EmpireId,
    designs: &[Design],
    star: StarId,
    troops: i64,
) -> Option<TaskForceId> {
    let mut pool = free_ships(fleets, owner, designs);
    let (rings, size) = build_transport(rules, order, designs, &fleets.ships, &mut pool, troops)?;
    Some(push_task_force(
        fleets, owner, star, 5, size, 0, None, rings,
    ))
}

/// Form a task force of `mission` and `size` at `star` from `owner`'s free
/// starships ([`build`]). A task force without a name
/// gets a made one ([`made_name`]). `None` when the free ships cannot
/// make it.
#[allow(clippy::too_many_arguments)]
pub fn form_task_force(
    rules: &TaskForceRules,
    order: ShipOrder,
    fleets: &mut Fleets,
    owner: EmpireId,
    designs: &[Design],
    star: StarId,
    mission: u8,
    size: u8,
    stealth: u8,
    name: Option<String>,
) -> Option<TaskForceId> {
    let mut pool = free_ships(fleets, owner, designs);
    let rings = build(
        rules,
        order,
        designs,
        &fleets.ships,
        &mut pool,
        mission,
        size,
        SIZE_SETTINGS,
    )?;
    Some(push_task_force(
        fleets, owner, star, mission, size, stealth, name, rings,
    ))
}

/// A rule a task force put together by hand must keep (`0x5a2d70`), in
/// the order the original lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingRule {
    /// The ships in the core must have room for this many ground units.
    Capacity(i64),
    /// How many ships it has, at least and at most.
    Ships { min: u8, max: u8 },
    /// At least this many ships that fit the mission, in the core and
    /// picket rings (`0x5a34e0`).
    Mission(u8),
    /// At least this many ships in the escort ring; only for missions the
    /// escort rules apply to.
    Escorts(u8),
    /// At least this many ships in the picket ring.
    Pickets(u8),
}

/// The rules a task force of `mission` and `size` must keep, and whether
/// one with these `rings` does (`0x5a2d70`). `troops` is how many ground
/// units go aboard a transport. Empty when there is no such size or
/// mission.
pub fn ring_rules(
    rules: &TaskForceRules,
    designs: &[Design],
    ships: &[Ship],
    mission: u8,
    size: u8,
    rings: &Rings,
    troops: Option<i64>,
) -> Vec<(RingRule, bool)> {
    let (Some(sizes), Some(row)) = (
        rules.sizes.get(usize::from(size)),
        rules.missions.get(usize::from(mission)),
    ) else {
        return Vec::new();
    };
    let design = |s: &ShipId| {
        let ship = ships.get(s.0 as usize)?;
        designs.get(usize::from(ship.design))
    };
    let mut out = Vec::new();
    if let Some(troops) = troops {
        let core = rings.core.iter().filter_map(design);
        let room: i64 = core.map(|d| d.troop_capacity).sum();
        out.push((RingRule::Capacity(troops), room >= troops));
    }
    let (min, max) = (sizes.min, sizes.max);
    let within = (usize::from(min)..=usize::from(max)).contains(&rings.len());
    out.push((RingRule::Ships { min, max }, within));
    let fit = rings.core.iter().chain(&rings.pickets).filter_map(design);
    let fit = fit.filter(|d| row.ships.get(d.mission as usize) == Some(&1));
    let enough = fit.count() >= usize::from(sizes.mission);
    out.push((RingRule::Mission(sizes.mission), enough));
    if row.escort_rules && sizes.escorts != 0 {
        let enough = rings.escorts.len() >= usize::from(sizes.escorts);
        out.push((RingRule::Escorts(sizes.escorts), enough));
    }
    if sizes.pickets != 0 {
        let enough = rings.pickets.len() >= usize::from(sizes.pickets);
        out.push((RingRule::Pickets(sizes.pickets), enough));
    }
    out
}

/// Form the task force a player put together at `star`: these ships in
/// these rings (`0x5a27d0`: order 46, then order 55 for each ship). With
/// `troops` it is a transport for that many ground units; the caller puts
/// them aboard. Refused, changing nothing, unless every ship is `owner`'s
/// and free, is named once, and may be in its ring (`0x5a1a90`), and the
/// task force keeps every one of [`ring_rules`].
#[allow(clippy::too_many_arguments)]
pub fn form_chosen(
    rules: &TaskForceRules,
    fleets: &mut Fleets,
    owner: EmpireId,
    designs: &[Design],
    star: StarId,
    mission: u8,
    size: u8,
    name: String,
    rings: &Rings,
    troops: Option<i64>,
) -> Result<TaskForceId, String> {
    // A transport is only for an army, and an army only goes aboard one.
    if (mission == TRANSPORT_TASK_FORCE) != troops.is_some() {
        return Err("only a transport carries an army, and it needs one".into());
    }
    let mut free = free_ships(fleets, owner, designs);
    let mut bld = Builder {
        rules,
        designs,
        ships: &fleets.ships,
        rings: Rings::default(),
    };
    for (role, ring) in [
        (Role::Core, &rings.core),
        (Role::Escort, &rings.escorts),
        (Role::Picket, &rings.pickets),
    ] {
        for &ship in ring {
            // Taken off the list, so a ship named twice is refused.
            let Some(i) = free.iter().position(|&f| f == ship) else {
                return Err(format!("ship {} is not free", ship.0));
            };
            free.remove(i);
            if !bld.add(ship, role) {
                return Err(format!("ship {} cannot be in that ring", ship.0));
            }
        }
    }
    let kept = ring_rules(rules, designs, &fleets.ships, mission, size, rings, troops);
    if kept.is_empty() {
        return Err(format!(
            "no task force of mission {mission} and size {size}"
        ));
    }
    if let Some((rule, _)) = kept.iter().find(|r| !r.1) {
        return Err(format!("the task force breaks a rule: {rule:?}"));
    }
    let rings = bld.rings;
    let name = Some(name);
    Ok(push_task_force(
        fleets, owner, star, mission, size, 0, name, rings,
    ))
}

/// Make a colony task force (mission 6, the smallest size) of `owner`
/// from one free colony ship at `star` (the military AI's `0x6274c0`:
/// `0x5a2100(0, 6, 0)` with the ship it took), or an outpost task force
/// (mission 7, `0x627e30`) from an outpost ship. `None` if the ship is not
/// a free starship of `owner` with either pods or cannot form one alone.
pub fn form_colony_task_force(
    rules: &TaskForceRules,
    fleets: &mut Fleets,
    owner: EmpireId,
    designs: &[Design],
    ship: ShipId,
    star: StarId,
) -> Option<TaskForceId> {
    let s = fleets.ships.get(ship.0 as usize)?;
    let design = designs.get(usize::from(s.design));
    let design = design.filter(|d| d.kind == HullKind::Star)?;
    let mission = match (design.colony_pods > 0, design.outpost_pods > 0) {
        (true, _) => COLONY_TASK_FORCE,
        (_, true) => OUTPOST_TASK_FORCE,
        _ => return None,
    };
    if s.owner != owner || s.gone || s.task_force.is_some() {
        return None;
    }
    let mut pool = vec![ship];
    let rings = build(
        rules,
        ShipOrder::AsListed,
        designs,
        &fleets.ships,
        &mut pool,
        mission,
        0,
        SIZE_SETTINGS,
    )?;
    Some(push_task_force(
        fleets, owner, star, mission, 0, 0, None, rings,
    ))
}

/// The `TaskForceRules.txt` mission of transport task forces.
pub const TRANSPORT_TASK_FORCE: u8 = 5;

/// The `TaskForceRules.txt` mission of colony task forces.
pub const COLONY_TASK_FORCE: u8 = 6;

/// The `TaskForceRules.txt` mission of outpost task forces.
pub const OUTPOST_TASK_FORCE: u8 = 7;

/// The short words of the missions in a task force's name, by mission.
const MISSION_WORDS: [&str; 8] = [
    "Long", "Short", "I.F.", "Carr", "Recon", "Trans", "Col", "Out",
];

/// The short words of the sizes, by size.
const SIZE_WORDS: [&str; 6] = ["Det", "Squad", "Flot", "Wave", "Pack", "Armad"];

/// The name a task force gets when nobody types one (`0x5a37b0`): how many
/// places its empire's list has before it joins ([`Fleets::places_of`]),
/// `*` if it is a stealth one, its mission and its size: "15  Col Det". The
/// list's empty places are taken first, so several can share a number. The
/// words are always the English ones: names are part of the game's state,
/// which has to be the same on every machine.
fn made_name(places: u32, mission: u8, size: u8, stealth: u8) -> String {
    let star = if stealth != 0 { "*" } else { "" };
    let word = |words: &[&'static str], i: u8| words.get(usize::from(i)).copied().unwrap_or("");
    let mission = word(&MISSION_WORDS, mission);
    let size = word(&SIZE_WORDS, size);
    format!("{places} {star} {mission} {size}")
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn push_task_force(
    fleets: &mut Fleets,
    owner: EmpireId,
    star: StarId,
    mission: u8,
    size: u8,
    stealth: u8,
    name: Option<String>,
    rings: Rings,
) -> TaskForceId {
    let id = TaskForceId(fleets.task_forces.len() as u32);
    let places = fleets.places_of(owner);
    for s in rings
        .core
        .iter()
        .chain(&rings.escorts)
        .chain(&rings.pickets)
    {
        let ship = &mut fleets.ships[s.0 as usize];
        ship.task_force = Some(id);
        ship.star = star;
    }
    fleets.task_forces.push(TaskForce {
        id,
        owner,
        name: name.unwrap_or_else(|| made_name(places, mission, size, stealth)),
        mission,
        size,
        stealth,
        star,
        rings,
        travel: None,
        route: Vec::new(),
        colonize: None,
        disbanded: false,
        disbanding: false,
        scrapping: false,
        expedition: false,
        duty: None,
        last_star: None,
        blocked: false,
        fresh: true,
        strike_orbit: None,
        landings: 0,
        troops: Vec::new(),
    });
    fleets.make_places(owner);
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The best of each kind counts, once, and by less than its own figure.
    #[test]
    fn the_best_range_part_of_each_kind_counts() {
        use moo3_data::ships::{Component, Item, ItemBase, Standard, Tag, TagModifier};
        let part = |count, modifiers: &[(&str, i64)]| Component {
            class: Tag::new("ShpMItem"),
            item: Item::Empty(Standard {
                base: ItemBase {
                    category: Tag::default(),
                    code: Tag::default(),
                    value: Default::default(),
                    application: Tag::default(),
                    tech: Tag::default(),
                    number: 0,
                },
                amount: Default::default(),
                count,
                modifiers: { modifiers.iter() }
                    .map(|&(target, quarters)| TagModifier {
                        target: Tag::new(target),
                        value: moo3_data::ships::Fixed(quarters << 14),
                        op: b'*',
                    })
                    .collect(),
            }),
        };
        let with = |items| Design {
            data: Some(std::sync::Arc::new(moo3_data::ShipDesign {
                name: String::new(),
                hull: Tag::default(),
                hull_style: Tag::default(),
                hull_style_code: Tag::default(),
                armor_thickness: Tag::default(),
                armor_class: Tag::default(),
                mission: 0,
                header_flag: 0,
                items,
                frame: Vec::new(),
                tail_bytes: [0; 2],
                tail_u16: 0,
                tail_u32: 0,
                totals: Default::default(),
                tail_flags: [0; 3],
            })),
            name: String::new(),
            kind: HullKind::Star,
            mission: 0,
            warp_speed: Fixed::ZERO,
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: Fixed::ZERO,
            cost: Fixed::ZERO,
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        };
        let soft = |looks, hides| {
            let of = |n| {
                let figure = Fixed::from_ratio(n, 4).unwrap();
                (0..RANGE_PARTS_HALVED).fold(figure, |x, _| x.sqrt())
            };
            (of(looks), of(hides))
        };
        let plain = (Fixed::ONE, Fixed::ONE);
        let (half, cloak) = (("OffTgtRg", 2), ("DefTgtRg", 10));
        let other = ("UniSpace", 3);
        assert_eq!(with(vec![part(1, &[other])]).range_parts(), plain);
        let d = with(vec![part(3, &[half]), part(2, &[cloak, ("Cloaking", 8)])]);
        assert_eq!(d.range_parts(), soft(2, 10));
        let (looks, hides) = d.range_parts();
        assert!(looks > Fixed::from_ratio(1, 2).unwrap() && looks < Fixed::ONE);
        assert!(hides < Fixed::from_ratio(5, 2).unwrap() && hides > Fixed::ONE);
        let d = with(vec![
            part(1, &[("OffTgtRg", 3)]),
            part(1, &[half]),
            part(1, &[cloak]),
            part(1, &[("DefTgtRg", 6)]),
        ]);
        assert_eq!(d.range_parts(), soft(2, 10));
        let bare = Design { data: None, ..d };
        assert_eq!(bare.range_parts(), plain);
    }

    /// One look at the ships finds at every star what a look for that star
    /// alone finds.
    #[test]
    fn settlers_by_star_are_what_each_star_has() {
        let me = EmpireId(1);
        let design = |kind, colony_pods| Design {
            data: None,
            name: String::new(),
            kind,
            mission: 0,
            warp_speed: Fixed::ZERO,
            colony_pods,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: Fixed::ZERO,
            cost: Fixed::ZERO,
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        };
        let designs = [
            design(HullKind::System, 1),
            design(HullKind::System, 0),
            design(HullKind::Star, 1),
        ];
        let mut fleets = Fleets::default();
        for n in 0..240u32 {
            fleets.ships.push(Ship {
                id: ShipId(n),
                owner: EmpireId(1 + u32::from(n % 5 == 0)),
                design: (n % 3) as u16,
                star: StarId((n * 7) % 11),
                task_force: None,
                gone: n % 4 == 0,
                regroup: 0,
                settle: (n % 13 == 0).then_some(1),
                orbit: None,
                people: None,
            });
        }
        let by_star = system_settlers_by_star(&fleets, me, &designs);
        let each: Vec<_> = (0..11)
            .map(StarId)
            .map(|s| (s, free_system_ships(&fleets, me, &designs, s, List::Colony)))
            .filter(|(_, ships)| !ships.is_empty())
            .collect();
        assert!(each.len() > 5);
        assert_eq!(by_star, each);
    }

    /// A new task force takes an empty place in its empire's list, which
    /// grows only without one and never shrinks.
    #[test]
    fn an_empires_list_keeps_its_empty_places() {
        let mut fleets = Fleets::default();
        let me = EmpireId(1);
        assert_eq!(fleets.places_of(me), 0);
        // As a save has it: three places, all empty.
        fleets.places.insert(me, 3);
        let mut made = Vec::new();
        for n in 0..4 {
            let rings = Rings::default();
            let id = push_task_force(&mut fleets, me, StarId(0), 0, 0, 0, None, rings);
            made.push(id);
            assert_eq!(fleets.places_of(me), 3.max(n + 1));
        }
        fleets.task_forces[made[0].0 as usize].disbanded = true;
        fleets.make_places(me);
        assert_eq!(fleets.places_of(me), 4);
        assert_eq!(fleets.places_of(EmpireId(2)), 0);
    }

    /// The number in a made name is the list's length before the task force
    /// joins it, so those that fill empty places share it.
    #[test]
    fn a_made_name_is_the_lists_length_the_mission_and_the_size() {
        let mut fleets = Fleets::default();
        let me = EmpireId(1);
        // As the turn-200 save has it: 15 places. Here 13 are taken.
        for _ in 0..13 {
            let named = Some(String::from("Old"));
            push_task_force(&mut fleets, me, StarId(0), 0, 0, 0, named, Rings::default());
        }
        fleets.places.insert(me, 15);
        let mut make = |mission, size, stealth| {
            let rings = Rings::default();
            let id = push_task_force(
                &mut fleets,
                me,
                StarId(0),
                mission,
                size,
                stealth,
                None,
                rings,
            );
            fleets.task_forces[id.0 as usize].name.clone()
        };
        assert_eq!(make(COLONY_TASK_FORCE, 0, 0), "15  Col Det");
        assert_eq!(make(TRANSPORT_TASK_FORCE, 5, 0), "15  Trans Armad");
        // Both places are taken now, so this one lengthens the list.
        assert_eq!(make(OUTPOST_TASK_FORCE, 0, 0), "15  Out Det");
        assert_eq!(make(2, 2, 1), "16 * I.F. Flot");
    }

    /// Opening an original save lists every task force, those made since
    /// their military's last orders twice.
    #[test]
    fn a_loaded_save_lists_every_task_force_and_the_new_ones_twice() {
        let tf = |id: u32, fresh| TaskForce {
            id: TaskForceId(id),
            owner: EmpireId(1),
            name: String::new(),
            mission: 0,
            size: 0,
            stealth: 0,
            star: StarId(0),
            rings: Rings::default(),
            travel: None,
            route: Vec::new(),
            colonize: None,
            disbanded: false,
            disbanding: false,
            scrapping: false,
            expedition: false,
            duty: None,
            last_star: None,
            blocked: false,
            fresh,
            strike_orbit: None,
            landings: 0,
            troops: Vec::new(),
        };
        let mut fleets = Fleets {
            task_forces: vec![tf(0, false), tf(1, true), tf(2, false)].into(),
            ..Default::default()
        };
        let listed =
            |f: &Fleets| -> Vec<u32> { f.listed().filter(|t| t.fresh).map(|t| t.id.0).collect() };
        assert_eq!(listed(&fleets), [1]);
        fleets.relist();
        assert_eq!(listed(&fleets), [1, 0, 1, 2]);
        fleets.empty_lists();
        assert!(listed(&fleets).is_empty());
    }

    #[test]
    fn a_disbanded_ship_waits_by_speed_and_systems() {
        let f = Fixed::from_int;
        // Warp 85 and one system: 5 x 70 / 85 = 4.12, up to 5.
        assert_eq!(regroup_turns(f(85), 1), 5);
        // Four systems double it (8.24, up to 9); six pass the cap.
        assert_eq!(regroup_turns(f(85), 4), 9);
        assert_eq!(regroup_turns(f(85), 6), 10);
        // Fast ships wait at least two turns, even with no systems.
        assert_eq!(regroup_turns(f(350), 1), 2);
        assert_eq!(regroup_turns(f(85), 0), 2);
        // 5 x 70 / 175 x 1 is exactly 2.
        assert_eq!(regroup_turns(f(175), 1), 2);
        // 5 x 70 / 100 x sqrt(2) = 4.95, up to 5.
        assert_eq!(regroup_turns(f(100), 2), 5);
        assert_eq!(regroup_turns(Fixed::ZERO, 1), 10);
    }

    #[test]
    fn hull_number_reads_the_last_two_digits() {
        assert_eq!(hull_number(b"TAHULL13"), 14);
        assert_eq!(hull_number(b"TAHULL01"), 2);
    }
    use moo3_data::rules::fleet::{ShipMission, TaskForceMission, TaskForceSize};

    fn mission_row(name: &str, core: u8, escort: u8, picket: u8) -> ShipMission {
        ShipMission {
            name: name.into(),
            core,
            escort,
            picket,
            mandatory: String::new(),
            recommended: String::new(),
            maximize: String::new(),
            defense: 0,
            speed: 100,
        }
    }

    /// Ship missions: 0 fighter (core or escort), 1 lookout (picket only),
    /// 2 settler (core only). Task force missions: 0 battle (fighters),
    /// 1 look (lookouts), 2 settle (settlers).
    fn rules() -> TaskForceRules {
        let size = |min, max, pickets, escorts, mission| TaskForceSize {
            name: String::new(),
            min,
            max,
            pickets,
            escorts,
            mission,
        };
        let tf = |escort_rules, ships: [u8; 3]| TaskForceMission {
            name: String::new(),
            escort_rules,
            ships: ships.to_vec(),
        };
        TaskForceRules {
            sizes: vec![size(1, 1, 0, 0, 1), size(3, 7, 1, 1, 1)],
            missions: vec![
                tf(true, [1, 0, 0]),
                tf(false, [0, 1, 0]),
                tf(true, [0, 0, 1]),
            ],
            ships: vec![
                mission_row("Fighter", 1, 1, 0),
                mission_row("Lookout", 0, 0, 1),
                mission_row("Settler", 1, 0, 0),
            ],
        }
    }

    fn designs() -> Vec<Design> {
        let d = |name: &str, kind, mission| Design {
            data: None,
            name: name.into(),
            kind,
            mission,
            warp_speed: Fixed::ZERO,
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: 0,
            bombard: Fixed::ZERO,
            cost: Fixed::ZERO,
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        };
        vec![
            d("Fighter", HullKind::Star, 0),
            d("Lookout", HullKind::Star, 1),
            d("Settler", HullKind::Star, 2),
            d("Guard", HullKind::System, 0),
        ]
    }

    fn ships(designs: &[u16]) -> Vec<Ship> {
        designs
            .iter()
            .enumerate()
            .map(|(i, &d)| Ship {
                id: ShipId(i as u32),
                owner: EmpireId(0),
                design: d,
                star: StarId(0),
                task_force: None,
                gone: false,
                regroup: 0,
                settle: None,
                people: None,
                orbit: None,
            })
            .collect()
    }

    #[test]
    fn ships_cost_a_share_of_their_price_each_turn() {
        let mut designs = designs();
        for d in &mut designs {
            d.cost = Fixed::from_int(1000);
        }
        // Fighter (star) idle and in a task force; Guard (system) idle and
        // in a task force; another empire's fighter; a lost fighter.
        let mut ships = ships(&[0, 0, 3, 3, 0, 0]);
        ships[1].task_force = Some(TaskForceId(0));
        ships[3].task_force = Some(TaskForceId(0));
        ships[4].owner = EmpireId(1);
        ships[5].gone = true;
        let fleets = Fleets {
            ships: ships.into(),
            ..Fleets::default()
        };
        let mut rates = [Fixed::ZERO; 10];
        rates[2] = Fixed::parse_decimal("0.001").unwrap();
        rates[3] = Fixed::parse_decimal("0.005").unwrap();
        // 0.99 + 4.99 + nothing for the idle guard + 2.49, in 16.16.
        assert_eq!(maintenance(&rates, &designs, &fleets, EmpireId(0)), 8);
        // Away on an expedition, a ship costs nothing.
        let mut away = fleets.clone();
        away.task_forces = vec![TaskForce {
            expedition: true,
            ..task_force(Vec::new(), Vec::new())
        }]
        .into();
        assert!(away.away(&away.ships[1]) && !away.away(&away.ships[0]));
        assert_eq!(maintenance(&rates, &designs, &away, EmpireId(0)), 0);
        // Ten idle fighters: 9.9, the rate as 65/65536.
        let fleets = Fleets {
            ships: super::tests::ships(&[0; 10]).into(),
            ..Fleets::default()
        };
        assert_eq!(maintenance(&rates, &designs, &fleets, EmpireId(0)), 9);
    }

    fn ids(n: u32) -> Vec<ShipId> {
        (0..n).map(ShipId).collect()
    }

    #[test]
    fn transport_task_forces_carry_the_troops() {
        let mut r = rules();
        for _ in 3..7 {
            r.ships.push(mission_row("", 0, 0, 0));
        }
        r.ships.push(mission_row("Transport", 1, 0, 0));
        let mut d = designs();
        let mut transport = d[0].clone();
        transport.mission = TRANSPORT_SHIP;
        transport.troop_capacity = 4;
        d.push(transport);
        // A fighter, two transports, a lookout, a fighter.
        let s = ships(&[0, 4, 4, 1, 0]);
        let mut pool = ids(5);
        let (rings, size) =
            build_transport(&r, ShipOrder::FastestFirst, &d, &s, &mut pool, 6).unwrap();
        // Last transports first; a cruiser fits two of them with its
        // escort and picket.
        assert_eq!(rings.core, vec![ShipId(2), ShipId(1)]);
        assert_eq!(rings.escorts, vec![ShipId(0)]);
        assert_eq!(rings.pickets, vec![ShipId(3)]);
        assert_eq!(size, 1);
        assert_eq!(pool, vec![ShipId(4)]);
        // Room for 8 at most.
        assert!(build_transport(&r, ShipOrder::FastestFirst, &d, &s, &mut ids(5), 9).is_none());
        // No transports, no task force.
        assert!(build_transport(
            &r,
            ShipOrder::FastestFirst,
            &d,
            &ships(&[0, 1]),
            &mut ids(2),
            1
        )
        .is_none());
    }

    #[test]
    fn the_fastest_ships_leave_the_reserve_first() {
        let (r, mut d) = (rules(), designs());
        // Three fighters: slow, fast, and as fast but quicker in a system.
        let speed = Fixed::from_int;
        let mut fast = d[0].clone();
        d[0].warp_speed = speed(105);
        fast.warp_speed = speed(133);
        let mut quick = fast.clone();
        quick.combat = CombatProfile {
            speed: speed(240),
            ..CombatProfile::default()
        }
        .into();
        d.extend([fast, quick]);
        let s = ships(&[0, 4, 5, 4, 5, 0]);
        let mut pool = ids(6);
        ShipOrder::FastestFirst.sort(&d, &s, &mut pool);
        assert_eq!(pool, [2, 4, 1, 3, 0, 5].map(ShipId));
        let mut pool = ids(6);
        let took = |order, pool: &mut Vec<ShipId>| {
            build(&r, order, &d, &s, pool, 0, 0, (0, 0)).unwrap().core
        };
        assert_eq!(took(ShipOrder::FastestFirst, &mut pool)[0], ShipId(2));
        assert_eq!(took(ShipOrder::AsListed, &mut ids(6))[0], ShipId(0));
    }

    /// The rings of a task force put together by hand.
    fn rings(core: &[u32], escorts: &[u32], pickets: &[u32]) -> Rings {
        let ids = |ring: &[u32]| ring.iter().copied().map(ShipId).collect();
        Rings {
            core: ids(core),
            escorts: ids(escorts),
            pickets: ids(pickets),
        }
    }

    #[test]
    fn a_chosen_task_force_shows_the_rules_it_breaks() {
        let (r, d) = (rules(), designs());
        // Fighters 0 to 2, a lookout, a settler.
        let s = ships(&[0, 0, 0, 1, 2]);
        let kept =
            |mission, size, rings: &Rings| ring_rules(&r, &d, &s, mission, size, rings, None);
        let none = rings(&[], &[], &[]);
        assert_eq!(
            kept(0, 0, &none),
            [
                (RingRule::Ships { min: 1, max: 1 }, false),
                (RingRule::Mission(1), false)
            ]
        );
        // The larger size wants an escort and a picket too.
        assert_eq!(
            kept(0, 1, &rings(&[0, 1], &[], &[3])),
            [
                (RingRule::Ships { min: 3, max: 7 }, true),
                (RingRule::Mission(1), true),
                (RingRule::Escorts(1), false),
                (RingRule::Pickets(1), true),
            ]
        );
        // Escorts do not count as mission ships, and no escort is asked
        // for when the mission's escort rules do not apply.
        assert!(!kept(0, 1, &rings(&[], &[0, 1, 2], &[3]))[1].1);
        assert_eq!(kept(1, 1, &none).len(), 3);
        assert!(kept(9, 0, &none).is_empty() && kept(0, 9, &none).is_empty());
    }

    #[test]
    fn a_chosen_task_force_is_formed_as_asked_or_not_at_all() {
        let (r, d) = (rules(), designs());
        let mut fleets = Fleets {
            // Fighters 0 to 2, a lookout, a settler, a system guard, then
            // a waiting fighter, another empire's, and one in a force.
            ships: ships(&[0, 0, 0, 1, 2, 3, 0, 0, 0]).into(),
            ..Fleets::default()
        };
        fleets.ships[6].regroup = 2;
        fleets.ships[7].owner = EmpireId(1);
        fleets.ships[8].task_force = Some(TaskForceId(0));
        let before = fleets.clone();
        let form = |f: &mut Fleets, mission, size, rings: &Rings, troops| {
            let (me, star) = (EmpireId(0), StarId(4));
            form_chosen(
                &r,
                f,
                me,
                &d,
                star,
                mission,
                size,
                "Wolf".into(),
                rings,
                troops,
            )
        };
        for (why, mission, size, bad) in [
            ("a rule broken", 0, 0, rings(&[0, 1], &[], &[])),
            ("a ship twice", 0, 1, rings(&[0, 1], &[0], &[3])),
            ("the wrong ring", 0, 1, rings(&[0, 3], &[1], &[2])),
            ("a system ship", 0, 0, rings(&[5], &[], &[])),
            ("a ship still regrouping", 0, 0, rings(&[6], &[], &[])),
            ("another empire's ship", 0, 0, rings(&[7], &[], &[])),
            ("a ship in a task force", 0, 0, rings(&[8], &[], &[])),
            ("no such ship", 0, 0, rings(&[99], &[], &[])),
            ("no such mission", 9, 0, rings(&[0], &[], &[])),
            ("no such size", 0, 9, rings(&[0], &[], &[])),
        ] {
            assert!(
                form(&mut fleets, mission, size, &bad, None).is_err(),
                "{why}"
            );
            assert_eq!(fleets, before, "{why}");
        }
        // An army needs a transport.
        let one = rings(&[0], &[], &[]);
        assert!(form(&mut fleets, 0, 0, &one, Some(1)).is_err());
        let picked = rings(&[2, 0], &[1], &[3]);
        let id = form(&mut fleets, 0, 1, &picked, None).unwrap();
        let tf = &fleets.task_forces[id.0 as usize];
        assert_eq!((&tf.name[..], tf.mission, tf.size), ("Wolf", 0, 1));
        assert_eq!((tf.star, tf.stealth, &tf.rings), (StarId(4), 0, &picked));
        for s in &fleets.ships[..4] {
            assert_eq!((s.task_force, s.star), (Some(id), StarId(4)));
        }
        assert_eq!(free_ships(&fleets, EmpireId(0), &d), [ShipId(4)]);
    }

    #[test]
    fn a_chosen_transport_has_room_for_its_army() {
        let mut r = rules();
        // Missions 3 to 5: only the last is used, for transports.
        for _ in 3..7 {
            r.ships.push(mission_row("", 0, 0, 0));
        }
        r.ships.push(mission_row("Transport", 1, 0, 0));
        r.missions.resize(6, r.missions[1].clone());
        r.missions[5].ships = vec![0, 0, 0, 0, 0, 0, 0, 1];
        let mut d = designs();
        d[0].mission = TRANSPORT_SHIP;
        d[0].troop_capacity = 4;
        let mut fleets = Fleets {
            ships: ships(&[0]).into(),
            ..Fleets::default()
        };
        let one = rings(&[0], &[], &[]);
        let mut form = |troops| {
            let (me, star) = (EmpireId(0), StarId(0));
            form_chosen(
                &r,
                &mut fleets,
                me,
                &d,
                star,
                5,
                0,
                String::new(),
                &one,
                troops,
            )
        };
        assert!(form(Some(5)).is_err());
        // The mission cannot be picked without an army.
        assert!(form(None).is_err());
        assert!(form(Some(4)).is_ok());
    }

    fn task_force(core: Vec<ShipId>, escorts: Vec<ShipId>) -> TaskForce {
        TaskForce {
            id: TaskForceId(0),
            owner: EmpireId(0),
            name: String::new(),
            mission: 0,
            size: 0,
            stealth: 0,
            star: StarId(0),
            rings: Rings {
                core,
                escorts,
                pickets: Vec::new(),
            },
            travel: None,
            route: Vec::new(),
            colonize: None,
            disbanded: false,
            disbanding: false,
            scrapping: false,
            expedition: false,
            duty: None,
            last_star: None,
            blocked: false,
            fresh: true,
            strike_orbit: None,
            landings: 0,
            troops: Vec::new(),
        }
    }

    #[test]
    fn sabotage_destroys_ships_drawn_from_a_task_force() {
        let mut d = designs();
        d[2].colony_pods = 1;
        let mut ships = ships(&[0, 0, 0, 1]);
        for s in &mut ships {
            s.task_force = Some(TaskForceId(0));
        }
        let mut fleets = Fleets {
            ships: ships.into(),
            task_forces: vec![task_force(ids(3), vec![ShipId(3)])].into(),
            combat_timer: None,
            battle_orders: Default::default(),
            listed_twice: Vec::new(),
            seen: Vec::new(),
            places: Default::default(),
            fallen: Vec::new(),
            emptied: Default::default(),
            defended: Default::default(),
        };
        let mut rng = GameRng::new(5);
        // Six draws over four ships: four go, then the rings are empty.
        let n = fleets.destroy_drawn(0, 6, &d, true, |_| (3, None), &mut rng);
        assert_eq!(n, 4);
        assert!(fleets
            .ships
            .iter()
            .all(|s| s.gone && s.task_force.is_none()));
        assert!(fleets.task_forces[0].rings.is_empty());
        assert!(!fleets.task_forces[0].disbanded);

        // A settler with an order: losing the only colony ship ends the
        // task force, and the fighter left goes to wait.
        let mut ships = super::tests::ships(&[2, 0]);
        for s in &mut ships {
            s.task_force = Some(TaskForceId(0));
        }
        let mut fleets = Fleets {
            ships: ships.clone().into(),
            task_forces: vec![task_force(vec![ShipId(0)], vec![ShipId(1)])].into(),
            combat_timer: None,
            battle_orders: Default::default(),
            listed_twice: Vec::new(),
            seen: Vec::new(),
            places: Default::default(),
            fallen: Vec::new(),
            emptied: Default::default(),
            defended: Default::default(),
        };
        let mut drawn = None;
        for seed in 0..50 {
            let mut f = fleets.clone();
            let n = f.destroy_drawn(0, 1, &d, true, |_| (3, None), &mut GameRng::new(seed));
            if f.ships[0].gone {
                assert_eq!(n, 0, "the settler is lost uncounted");
                assert!(f.task_forces[0].disbanded);
                assert_eq!((f.ships[1].task_force, f.ships[1].regroup), (None, 3));
                drawn = Some(seed);
                break;
            }
            assert_eq!(n, 1);
        }
        let seed = drawn.unwrap();
        // A person's task force has no order: it keeps going.
        let n = fleets.destroy_drawn(0, 1, &d, false, |_| (3, None), &mut GameRng::new(seed));
        assert_eq!(n, 1);
        assert!(!fleets.task_forces[0].disbanded);
        assert_eq!(fleets.task_forces[0].rings.escorts, vec![ShipId(1)]);
    }

    #[test]
    fn transports_carry_what_they_have_room_for() {
        use crate::ground::{GroundForce, Trooper};
        let mut d = designs();
        d[1].troop_capacity = 4;
        d[2].troop_capacity = 1;
        let mut fleets = Fleets {
            ships: ships(&[1, 2, 0, 1]).into(),
            task_forces: vec![TaskForce {
                id: TaskForceId(0),
                owner: EmpireId(0),
                name: String::new(),
                mission: 0,
                size: 0,
                stealth: 0,
                star: StarId(0),
                rings: Rings {
                    core: ids(3),
                    escorts: Vec::new(),
                    pickets: vec![ShipId(3)],
                },
                travel: None,
                route: Vec::new(),
                colonize: None,
                disbanded: false,
                disbanding: false,
                scrapping: false,
                expedition: false,
                duty: None,
                last_star: None,
                blocked: false,
                fresh: true,
                strike_orbit: None,
                landings: 0,
                troops: vec![
                    GroundForce {
                        empire: EmpireId(0),
                        units: vec![Trooper::default(); 3],
                        breaking: false,
                        kind: 0,
                        formed: None,
                        fought: false,
                        name: String::new(),
                    },
                    GroundForce {
                        empire: EmpireId(0),
                        units: vec![Trooper::default(); 4],
                        breaking: false,
                        kind: 0,
                        formed: None,
                        fought: false,
                        name: String::new(),
                    },
                ],
            }]
            .into(),
            combat_timer: None,
            battle_orders: Default::default(),
            listed_twice: Vec::new(),
            seen: Vec::new(),
            places: Default::default(),
            fallen: Vec::new(),
            emptied: Default::default(),
            defended: Default::default(),
        };
        assert_eq!(fleets.troop_capacity(0, &d), 9, "the fighter carries none");
        fleets.cap_troops(0, &d);
        assert_eq!(fleets.task_forces[0].troops[1].units.len(), 4);
        // The second lookout is lost: two units too many, from the last
        // force.
        fleets.ships[3].gone = true;
        fleets.cap_troops(0, &d);
        let left: Vec<_> = fleets.task_forces[0]
            .troops
            .iter()
            .map(|f| f.units.len())
            .collect();
        assert_eq!(left, [3, 2]);
        d[1].troop_capacity = 0;
        fleets.cap_troops(0, &d);
        let left: Vec<_> = fleets.task_forces[0]
            .troops
            .iter()
            .map(|f| f.units.len())
            .collect();
        assert_eq!(left, [1, 0], "empty forces stay");
    }

    #[test]
    fn an_empire_uses_its_own_rows_if_it_has_any() {
        let row = |name: &str, species, race| StartRow {
            design: Some(Design {
                data: None,
                name: name.into(),
                kind: HullKind::Star,
                mission: 0,
                warp_speed: Fixed::ZERO,
                colony_pods: 0,
                outpost_pods: 0,
                troop_capacity: 0,
                hull_size: 0,
                bombard: Fixed::ZERO,
                cost: Fixed::ZERO,
                deleted: false,
                obsolete: false,
                combat: Default::default(),
            }),
            count: 1,
            species,
            race,
        };
        let rules = FleetRules {
            start: vec![
                row("A", -1, -1),
                row("B", 3, 1),
                row("C", -1, -1),
                row("D", 3, 2),
            ],
            ..FleetRules::default()
        };
        let names = |species, race| -> Vec<String> {
            rules
                .start_rows(species, race)
                .iter()
                .map(|r| r.design.as_ref().unwrap().name.clone())
                .collect()
        };
        assert_eq!(names(Some(3), Some(1)), ["B"]);
        assert_eq!(names(Some(3), Some(0)), ["A", "C"]);
        assert_eq!(names(None, None), ["A", "C"]);
    }

    #[test]
    fn a_lookout_detachment_is_one_picket() {
        let ships = ships(&[0, 1, 2]);
        let mut pool = ids(3);
        let r = build(
            &rules(),
            ShipOrder::FastestFirst,
            &designs(),
            &ships,
            &mut pool,
            1,
            0,
            (0, 0),
        )
        .unwrap();
        assert_eq!(r.pickets, [ShipId(1)]);
        assert!(r.core.is_empty() && r.escorts.is_empty());
        assert_eq!(pool, [ShipId(0), ShipId(2)]);
    }

    #[test]
    fn a_group_needs_its_escort_and_picket() {
        // Two fighters and a lookout: one fighter as core, one as escort,
        // the lookout as picket.
        let ships = ships(&[0, 0, 1, 2]);
        let mut pool = ids(4);
        let r = build(
            &rules(),
            ShipOrder::FastestFirst,
            &designs(),
            &ships,
            &mut pool,
            0,
            1,
            (0, 0),
        )
        .unwrap();
        assert_eq!(r.core, [ShipId(0)]);
        assert_eq!(r.escorts, [ShipId(1)]);
        assert_eq!(r.pickets, [ShipId(2)]);
        assert_eq!(pool, [ShipId(3)]);
        // Without a lookout there is no picket, so no task force.
        let ships2 = super::tests::ships(&[0, 0, 2]);
        let mut pool = ids(3);
        assert!(build(
            &rules(),
            ShipOrder::FastestFirst,
            &designs(),
            &ships2,
            &mut pool,
            0,
            1,
            (0, 0)
        )
        .is_none());
    }

    #[test]
    fn the_spread_fills_towards_the_largest_size() {
        // Group: 3 to 7 ships. Spread (4, 4) fills to 7, of which
        // 4 x 4 / 4 + 1 = 5 must be mission ships.
        let ships = ships(&[0, 0, 0, 0, 0, 0, 0, 1, 2]);
        let mut pool = ids(9);
        let r = build(
            &rules(),
            ShipOrder::FastestFirst,
            &designs(),
            &ships,
            &mut pool,
            0,
            1,
            (4, 4),
        )
        .unwrap();
        assert_eq!(r.core.len(), 5);
        assert_eq!(r.escorts.len(), 1);
        assert_eq!(r.pickets.len(), 1);
        assert_eq!(r.len(), 7);
        assert_eq!(pool, [ShipId(6), ShipId(8)]);
        // Filling up, any ship that may be core joins, even settlers in a
        // battle force.
        let ships = super::tests::ships(&[0, 0, 1, 2, 2, 2]);
        let mut pool = ids(6);
        let r = build(
            &rules(),
            ShipOrder::FastestFirst,
            &designs(),
            &ships,
            &mut pool,
            0,
            1,
            (4, 0),
        )
        .unwrap();
        assert_eq!(r.core, [ShipId(0), ShipId(3), ShipId(4), ShipId(5)]);
        assert!(pool.is_empty());
    }

    #[test]
    fn system_ships_cannot_join() {
        let ships = ships(&[3]);
        let mut pool = ids(1);
        assert!(build(
            &rules(),
            ShipOrder::FastestFirst,
            &designs(),
            &ships,
            &mut pool,
            0,
            0,
            (0, 0)
        )
        .is_none());
    }

    #[test]
    fn a_ring_holds_twelve_designs() {
        let mut designs = designs();
        for i in 0..13 {
            designs.push(Design {
                data: None,
                name: format!("F{i}"),
                kind: HullKind::Star,
                mission: 0,
                warp_speed: Fixed::ZERO,
                colony_pods: 0,
                outpost_pods: 0,
                troop_capacity: 0,
                hull_size: 0,
                bombard: Fixed::ZERO,
                cost: Fixed::ZERO,
                deleted: false,
                obsolete: false,
                combat: Default::default(),
            });
        }
        let mut rules = rules();
        rules.sizes.push(TaskForceSize {
            name: String::new(),
            min: 13,
            max: 13,
            pickets: 0,
            escorts: 0,
            mission: 13,
        });
        let ships = ships(&(4..17).collect::<Vec<u16>>());
        let mut pool = ids(13);
        // The 13th design finds no core stack and may not be a picket.
        assert!(build(
            &rules,
            ShipOrder::FastestFirst,
            &designs,
            &ships,
            &mut pool,
            0,
            2,
            (0, 0)
        )
        .is_none());
        let same = super::tests::ships(&[0; 13]);
        let mut pool = ids(13);
        let r = build(
            &rules,
            ShipOrder::FastestFirst,
            &designs,
            &same,
            &mut pool,
            0,
            2,
            (0, 0),
        )
        .unwrap();
        assert_eq!(r.core.len(), 13);
    }
}
