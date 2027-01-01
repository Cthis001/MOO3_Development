//! Planetary buildings: technologies built on a planet, in a region or in
//! one economy area. A building is its technology's id; its effects are
//! that technology's own `Tag_Values`. See
//! `docs/reverse-engineering/economy-turn.md`, "Buildings (pass 91)".

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x6641d0: tBuildingBase constructor: a building from its technology.
// - 0x6642a0: Building slot 1: its modifier tags of one key into a list.
// - 0x6643b0: Building slot 2: all its modifier tags into a list.
// - 0x651af0: AI planet slot 19: puts a building of a technology in a region's area.
// - 0x664580: Buildings: places, kinds, what they are worth, or how many an area takes.
// - 0x6676a0: Buildings: places, kinds, what they are worth, or how many an area takes.
// - 0x669940: Buildings: places, kinds, what they are worth, or how many an area takes.
// - 0x66a6f0: Buildings: places, kinds, what they are worth, or how many an area takes.
// - 0x66a9d0: Buildings: places, kinds, what they are worth, or how many an area takes.
// - 0x6a3650: Buildings: places, kinds, what they are worth, or how many an area takes.

use moo3_core::{Fixed, StateHasher};

use moo3_data::rules::PlacementWeights;

use crate::economy::AreaKind;
use crate::modifiers::{Combine, Entry, Modifiers, Tag};
use crate::projects::AppRule;
use crate::research::{Research, ResearchRules};
use crate::system::{Planet, Region};

/// Jobs a building brings (`Employee=`).
pub const EMPLOYEE: Tag = Tag::new("Employee");
/// The buildings every homeworld's government area gets (`0x4062d0`).
pub const IMPERIAL_SEAT: Tag = Tag::new("ImpeSeat");
pub const SYSTEM_SEAT: Tag = Tag::new("SystSeat");

/// The technology `id` names, found the way the original's map finds it.
pub fn rule(rules: &ResearchRules, id: Tag) -> Option<&AppRule> {
    let mut key = id.0;
    key.reverse();
    rules.application(key)
}

/// `0x6645e0`: whether `research` has every field at the level the
/// technology `id` needs. An unknown technology, or one needing a field
/// the empire does not have, does not qualify.
pub fn qualifies(rules: &ResearchRules, research: &Research, id: Tag) -> bool {
    rule(rules, id).is_some_and(|a| {
        a.requires.iter().all(|r| {
            r.field
                .and_then(|f| research.fields.get(f))
                .is_some_and(|f| f.level >= r.level)
        })
    })
}

/// What a building puts on the modifier list it is placed on: all of its
/// technology's own values (`tBuildingBase` slot 2).
pub fn values(rules: &ResearchRules, id: Tag) -> &[Entry] {
    rule(rules, id).map_or(&[], |a| a.values.as_slice())
}

/// `modifiers` with every building in `ids` added.
pub fn with_buildings(rules: &ResearchRules, modifiers: &Modifiers, ids: &[Tag]) -> Modifiers {
    let mut m = modifiers.clone();
    for &id in ids {
        m.0.extend_from_slice(values(rules, id));
    }
    m
}

/// The jobs the buildings in `ids` bring: their `Employee=` values added up
/// (`0x4181f0` adds the `=` entries of a tag).
pub fn jobs(rules: &ResearchRules, ids: &[Tag]) -> Fixed {
    total(rules, ids, EMPLOYEE)
}

/// What the buildings in `ids` cost: their `Cost=` values added up.
pub fn costs(rules: &ResearchRules, ids: &[Tag]) -> Fixed {
    total(rules, ids, Tag::new("Cost"))
}

fn total(rules: &ResearchRules, ids: &[Tag], tag: Tag) -> Fixed {
    ids.iter()
        .flat_map(|&id| values(rules, id))
        .filter(|e| e.tag == tag && e.op == Combine::Set)
        .fold(Fixed::ZERO, |a, e| a + e.value)
}

/// Where a building goes (`0x6515f0`, from its sort tags).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Into an economy area of this kind (a `DEA…` tag).
    Area(AreaKind),
    /// Into a region (`Region`).
    Region,
    /// On the planet (`Planet`).
    Planet,
    /// `FLUBot` and `GCResrv` items (AI planet slot `0x54`), which are not
    /// buildings on a list.
    Special,
}

/// What the building code reads about a technology.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BuildingRule {
    /// `None` when it is no building.
    pub place: Option<Place>,
    /// The `System` and `Imperial` sort tags: an area building with one
    /// goes only into an area with the system or imperial seat (region
    /// slot `0xc8`, `0x6c0290`).
    pub system: bool,
    pub imperial: bool,
    /// The `Planet` sort tag: the cost grows with the planet's size.
    pub planet_tag: bool,
    /// `MinRgPop`: the region needs at least this many people.
    pub min_region_pop: Option<Fixed>,
    /// The first of its sort tags with a special allowance (the list at
    /// `0x9d8e9c`, read by `0x6a3170`): bases, the ship yard and a few
    /// more.
    pub special: Option<Tag>,
}

/// The sort tags `0x6a3170` treats apart.
const SPECIAL_TAGS: [&str; 7] = [
    "GFightBa", "GDirFBas", "GMissBas", "ShipYard", "ReconFig", "SpaSuper", "AntiFlot",
];

/// The `DEA…` sort tags and their area codes (`0x667940`).
const DEA_TAGS: [(&str, u8); 8] = [
    ("DEABioHa", 1),
    ("DEAMine", 2),
    ("DEAManuf", 3),
    ("DEAResea", 4),
    ("DEAGover", 5),
    ("DEAMilit", 6),
    ("DEARecre", 7),
    ("DEASpace", 8),
];

impl BuildingRule {
    /// From a technology's sort tags and own values. The first `DEA…` tag
    /// decides; without one, the first of `Region`, `Planet`, `FLUBot` and
    /// `GCResrv`.
    pub fn new(sort_tags: &[String], values: &[moo3_data::modifier::Modifier]) -> Self {
        let tags: Vec<Tag> = sort_tags.iter().map(|t| Tag::new(t.trim())).collect();
        let area = tags.iter().find_map(|t| {
            DEA_TAGS
                .iter()
                .find(|(n, _)| Tag::new(n) == *t)
                .and_then(|&(_, c)| AreaKind::from_code(i64::from(c)))
        });
        let place = area.map(Place::Area).or_else(|| {
            tags.iter().find_map(|t| match t {
                t if *t == Tag::new("Region") => Some(Place::Region),
                t if *t == Tag::new("Planet") => Some(Place::Planet),
                t if *t == Tag::new("FLUBot") || *t == Tag::new("GCResrv") => Some(Place::Special),
                _ => None,
            })
        });
        let has = |n: &str| tags.contains(&Tag::new(n));
        Self {
            place,
            system: has("System"),
            imperial: has("Imperial"),
            planet_tag: has("Planet"),
            special: tags
                .iter()
                .copied()
                .find(|t| SPECIAL_TAGS.iter().any(|n| Tag::new(n) == *t)),
            min_region_pop: values.iter().find(|m| m.tag.trim() == "MinRgPop").and_then(
                |m| match m.value {
                    moo3_data::modifier::Value::Number(v) => {
                        Some(crate::modifiers::fixed_from_f64(v))
                    }
                    _ => None,
                },
            ),
        }
    }
}

/// Something destroyed on a planet since its last turn began. The original
/// only marks it (building `+0x1c`, area `+0xc`) and clears it away as the
/// planet's next turn starts (`0x6a5760`). It does nothing any more, but until
/// then a planet or region still has the building ([`has`], [`place_code`]),
/// so it is not ordered again, and the area still takes its room and counts
/// for the governor ([`with_ruins`]). A building lost from an area that stands
/// leaves none: the area is asked for one that is not marked (`0x669940`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Ruin {
    /// One of the planet's own buildings.
    Planet(Tag),
    /// A building of the region.
    Region(u8, Tag),
    /// An area of the region, by its kind.
    Area(u8, u8),
    /// A seat of government in the area in this slot of the region, or in one
    /// that is destroyed itself ([`FALLEN`]). It counts until the planet's next
    /// turn ([`with_fallen`]).
    Seat(u8, u8, Tag),
    /// Forced labourers in a destroyed area: the region, the area's kind and how
    /// many.
    Held(u8, u8, u8),
}

/// The slot of a [`Ruin::Seat`] whose area is destroyed too.
pub(crate) const FALLEN: u8 = 0xff;

/// What is left of what is destroyed, by the rules of the turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leaves {
    /// Nothing (version 1.3, and [`crate::PastRules::ruins_go_at_once`]).
    Nothing,
    /// Buildings and areas ([`crate::PastRules::fallen_areas_idle`]).
    Ruins,
    /// Seats of government and an area's labourers too.
    Seats,
}

impl Leaves {
    /// What the building `id`, destroyed in the area in `slot` of `region`,
    /// leaves.
    pub(crate) fn seat(self, region: usize, slot: usize, id: Tag) -> Option<Ruin> {
        (self == Leaves::Seats && (id == SYSTEM_SEAT || id == IMPERIAL_SEAT)).then_some(Ruin::Seat(
            region as u8,
            slot as u8,
            id,
        ))
    }
}

/// Stand in an area's buildings for a seat that is destroyed: the areas still
/// find it, but it gives none of its values.
pub(crate) const FALLEN_SYSTEM_SEAT: Tag = Tag::new("SystGone");
pub(crate) const FALLEN_IMPERIAL_SEAT: Tag = Tag::new("ImpeGone");

/// `planet` as its empire counts what its government, military and recreation
/// areas give (empire slot 47, `0x678210`): the areas destroyed since its last
/// turn still give theirs, by what stands in them, which is nothing. The
/// original runs them all, marked or not (region slots 86 and 85, `0x6c0000`
/// and `0x6c0040`), and clears the marked away only as the planet's own turn
/// starts. A government area looks for its seats among all its buildings, the
/// destroyed too (`0x66b730`, `0x66bc60`), so a lost seat gives its share once
/// more, at the level of a bare area. `None` when nothing of the kind fell.
pub(crate) fn with_fallen(planet: &Planet) -> Option<Planet> {
    let counts = |r: &Ruin| matches!(r, Ruin::Area(..) | Ruin::Seat(..));
    if !planet.ruins.iter().any(counts) {
        return None;
    }
    let mut out = with_ruins(planet).into_owned();
    for ruin in &planet.ruins {
        match *ruin {
            Ruin::Seat(region, slot, id) => {
                let Some(r) = out.body.regions.get_mut(usize::from(region)) else {
                    continue;
                };
                let governs = |s: &usize| r.areas.0[*s] == Some(AreaKind::Government);
                let slot = match slot {
                    FALLEN => (0..2).filter(governs).find(|&s| ruined(r, s)),
                    s => Some(usize::from(s)).filter(|s| *s < 2 && governs(s)),
                };
                let Some(slot) = slot else { continue };
                r.area_buildings[slot].push(match id {
                    SYSTEM_SEAT => FALLEN_SYSTEM_SEAT,
                    _ => FALLEN_IMPERIAL_SEAT,
                });
            }
            Ruin::Held(region, kind, n) => {
                let Some(r) = out.body.regions.get_mut(usize::from(region)) else {
                    continue;
                };
                let kind = AreaKind::from_code(i64::from(kind));
                let bare = |s: &usize| {
                    ruined(r, *s) && r.areas.0[*s] == kind && r.labourers[*s].is_empty()
                };
                if let Some(slot) = (0..2).find(bare) {
                    let one = crate::labour::Labourer {
                        kind: 0,
                        race: 0,
                        species: 0,
                    };
                    r.labourers[slot] = vec![one; usize::from(n)];
                }
            }
            _ => {}
        }
    }
    Some(out)
}

/// Region `r` of `planet` with the buildings destroyed there since its last
/// turn: the region's list takes every one's values, marked or not (`0x6bff60`).
/// `None` when none fell.
pub(crate) fn with_ruined_buildings(planet: &Planet, r: usize) -> Option<Region> {
    let gone = planet.ruins.iter().filter_map(|x| match *x {
        Ruin::Region(at, id) if usize::from(at) == r => Some(id),
        _ => None,
    });
    let gone: Vec<Tag> = gone.collect();
    let region = planet.body.regions.get(r).filter(|_| !gone.is_empty())?;
    let mut out = region.clone();
    out.buildings.extend(gone);
    Some(out)
}

/// What [`Region::marked`](crate::system::Region) says of an area that
/// [`with_ruins`] put back: nothing can be built in it.
const RUINED: u8 = 0xff;

/// `planet` as its governor sees it: with the areas destroyed since its last
/// turn still in their regions. Their buildings are not put back, as nothing
/// asks for those.
pub(crate) fn with_ruins(planet: &Planet) -> std::borrow::Cow<'_, Planet> {
    let mut out = std::borrow::Cow::Borrowed(planet);
    for ruin in &planet.ruins {
        let Ruin::Area(region, kind) = *ruin else {
            continue;
        };
        let region = usize::from(region);
        let free = planet.body.regions.get(region).is_some();
        let Some(kind) = AreaKind::from_code(i64::from(kind)).filter(|_| free) else {
            continue;
        };
        let r = &mut out.to_mut().body.regions[region];
        if let Some(slot) = r.areas.0[..2].iter().position(Option::is_none) {
            r.areas.0[slot] = Some(kind);
            r.marked[slot] = Some(RUINED);
        }
    }
    out
}

/// Whether the area in `slot` of `region` is one [`with_ruins`] put back.
pub(crate) fn ruined(region: &Region, slot: usize) -> bool {
    region.marked[slot] == Some(RUINED)
}

/// Whether `planet` has the building `id` (planet slot 274, `0x6a33a0`):
/// a seat in one of its areas, else on the planet's own list, where one
/// destroyed since its last turn still is ([`Ruin`]).
pub fn has(planet: &Planet, id: Tag) -> bool {
    if id == SYSTEM_SEAT || id == IMPERIAL_SEAT {
        return planet
            .body
            .regions
            .iter()
            .any(|r| r.area_buildings.iter().any(|a| a.contains(&id)));
    }
    planet.buildings.contains(&id) || planet.ruins.contains(&Ruin::Planet(id))
}

/// `owner` loses `region`: the system and imperial seats in its general
/// areas are destroyed (planet slot 264, `0x6a2eb0`), so a seat never
/// changes hands. What else stands there stays.
pub(crate) fn lose_seats(region: &mut Region) {
    let areas = region.areas.0.iter().zip(&mut region.area_buildings);
    for (_, stand) in areas
        .take(2)
        .filter(|(kind, _)| **kind == Some(AreaKind::Government))
    {
        stand.retain(|b| *b != SYSTEM_SEAT && *b != IMPERIAL_SEAT);
    }
}

/// The largest hull `planet` can build (planet slot `0x334`, `0x695eb0`):
/// 4, plus the `Hull_Bld` of the modules it has.
pub fn max_hull(rules: &ResearchRules, planet: &Planet) -> i64 {
    let modules = planet.buildings.iter().filter_map(|&b| rule(rules, b));
    4 + modules.map(|a| a.hull_bld).sum::<i64>()
}

/// Regions with an area of `kind` in a general slot (planet slot 292,
/// `0x6a41d0`).
pub fn regions_with(planet: &Planet, kind: AreaKind) -> usize {
    planet
        .body
        .regions
        .iter()
        .filter(|r| r.areas.0[..2].contains(&Some(kind)))
        .count()
}

/// How many more of a planet building `planet` may have (planet slot 272,
/// `0x6a3170`): one if it has none, except that a base (`GFightBa`,
/// `GDirFBas`, `GMissBas`) allows one less than the planet's own
/// buildings' `FightBas`, `FireBase` or `MisBase` values, and a ship yard
/// needs none built and a region with a factory area.
pub fn allowance(rules: &ResearchRules, planet: &Planet, a: &AppRule) -> i64 {
    let id = Tag::new(&a.id);
    let sum = |tag: &str| {
        let t = Tag::new(tag);
        planet
            .buildings
            .iter()
            .flat_map(|&b| values(rules, b))
            .filter(|e| e.tag == t)
            .fold(Fixed::ZERO, |acc, e| acc + e.value)
    };
    let base = |tag: &str| 1 - sum(tag).trunc();
    match a.building.special.map(|t| t.0) {
        Some(t) if t == Tag::new("GFightBa").0 => return base("FightBas"),
        Some(t) if t == Tag::new("GDirFBas").0 => return base("FireBase"),
        Some(t) if t == Tag::new("GMissBas").0 => return base("MisBase"),
        Some(t)
            if t == Tag::new("ShipYard").0
                && (sum("ShipYard") != Fixed::ZERO
                    || regions_with(planet, AreaKind::Industry) == 0) =>
        {
            return 0
        }
        _ => {}
    }
    i64::from(!has(planet, id))
}

/// What a building costs and the turns it takes (`0x664a70`, any other
/// type): its `Cost`, times the square root of the planet's regions when
/// it has the `Planet` tag, plus the `mBuildAU` additions, times the
/// multipliers, each step at least 0, truncated; 0 falls back to the
/// `Cost` rounded. `MinTurn`, else 1. The multipliers hold the Heavy Foot
/// of Government too, as for ships.
pub fn cost(a: &AppRule, regions: usize, add: Fixed, mul: Fixed) -> (i64, i64) {
    let base = a.cost.unwrap_or(Fixed::ZERO);
    let mut v = base.max(Fixed::ZERO);
    if a.building.planet_tag {
        v = (v * Fixed::from_int(regions as i64).sqrt()).max(Fixed::ZERO);
    }
    v = (v + add).max(Fixed::ZERO);
    v = (v * mul).max(Fixed::ZERO);
    let cost = if v <= Fixed::ZERO {
        base.round()
    } else {
        v.trunc()
    };
    let turns = a.min_turns.map_or(1, |t| t.trunc());
    (cost, turns)
}

/// Whether `region` can take the area building `id` in area `slot`
/// (`0x6c0290` for one area): an area of the building's kind, not
/// destroyed, without one already, in a region with its `MinRgPop`; a
/// `System` or `Imperial` building also needs that seat there.
fn area_takes(b: &BuildingRule, id: Tag, kind: AreaKind, region: &Region, slot: usize) -> bool {
    if b.min_region_pop.is_some_and(|m| region.population < m) {
        return false;
    }
    if region.areas.0.get(slot).copied().flatten() != Some(kind) || ruined(region, slot) {
        return false;
    }
    let have = &region.area_buildings[slot];
    if have.contains(&id) {
        return false;
    }
    if b.system {
        have.contains(&SYSTEM_SEAT)
    } else if b.imperial {
        have.contains(&IMPERIAL_SEAT)
    } else {
        true
    }
}

/// Where a new building goes, as a placement code (`0x6515f0`): byte 3 is
/// 1 for an area (byte 2 its kind, byte 1 the area slot, byte 0 the
/// region), 2 for a region (byte 0), 3 for the planet, 4 for the special
/// items. 0 when there is no place for it.
///
/// An area building goes to the area of its kind in the region whose
/// score for that kind ([`crate::improvements::score`]) is best above
/// -10000, the first on a tie (`0x64f7d0`). A region building goes to the
/// last region that has none, looking from the first and stopping at the
/// first without one that lacks its `MinRgPop` (`0x64f6c0`).
pub fn place_code(
    a: &AppRule,
    planet: &Planet,
    weights: &PlacementWeights,
    facts: &[crate::improvements::RegionFacts],
) -> u32 {
    let id = Tag::new(&a.id);
    let b = &a.building;
    match b.place {
        Some(Place::Area(kind)) => {
            let mut best = Fixed::from_int(-10000);
            let mut code = 0;
            for (r, region) in planet.body.regions.iter().enumerate() {
                if !region.held_by(planet.owner) {
                    continue;
                }
                for slot in 0..3 {
                    if !area_takes(b, id, kind, region, slot) {
                        continue;
                    }
                    let Some(f) = facts.get(r) else { continue };
                    let s = crate::improvements::placement_score(weights, kind, f);
                    if s > best {
                        best = s;
                        code = 0x0100_0000
                            | u32::from(kind.code()) << 16
                            | (slot as u32) << 8
                            | (r as u32 & 0xff);
                    }
                }
            }
            code
        }
        Some(Place::Region) => {
            let mut code = 0;
            for (r, region) in planet.body.regions.iter().enumerate() {
                let ruin = Ruin::Region(r as u8, id);
                if region.buildings.contains(&id) || planet.ruins.contains(&ruin) {
                    continue;
                }
                if b.min_region_pop.is_some_and(|m| region.population < m) {
                    return code;
                }
                code = 0x0200_0000 | (r as u32 & 0xff);
            }
            code
        }
        Some(Place::Planet) => 0x0300_0000,
        Some(Place::Special) => 0x0400_0000,
        None => 0,
    }
}

/// Put a finished building on `planet` (AI planet slot 3, `0x651f90`):
/// an area building into the area its code names, or, when that area can
/// no longer take it, where [`place_code`] now says; a region building
/// into its region unless one is there already; a planet building on the
/// planet. Returns false when it was lost.
pub fn finish(
    a: &AppRule,
    code: u32,
    planet: &mut Planet,
    weights: &PlacementWeights,
    facts: &[crate::improvements::RegionFacts],
) -> bool {
    let id = Tag::new(&a.id);
    let b = &a.building;
    let region = (code & 0xff) as usize;
    match code >> 24 {
        1 => {
            let into = |code: u32, planet: &mut Planet| {
                let (r, slot) = ((code & 0xff) as usize, ((code >> 8) & 0xff) as usize);
                let kind = AreaKind::from_code(i64::from((code >> 16) & 0xff));
                match (kind, planet.body.regions.get_mut(r)) {
                    (Some(kind), Some(region)) if area_takes(b, id, kind, region, slot) => {
                        region.area_buildings[slot].push(id);
                        true
                    }
                    _ => false,
                }
            };
            if into(code, planet) {
                return true;
            }
            let again = place_code(a, planet, weights, facts);
            again >> 24 == 1 && into(again, planet)
        }
        2 => match planet.body.regions.get_mut(region) {
            Some(r) if !r.buildings.contains(&id) => {
                r.buildings.push(id);
                true
            }
            _ => false,
        },
        3 => {
            planet.buildings.push(id);
            true
        }
        _ => false,
    }
}

/// A queue's items without the buildings that have no place any more; one
/// whose area or region is taken gets another place (`0x64ba60`). A
/// building for an area stays while an area of its kind is queued before
/// it, though never one at the head of the queue, which the original does
/// not look at (`docs/original-bugs.md`, row 124).
pub(crate) fn keep_placed(
    rules: &ResearchRules,
    planet: &Planet,
    weights: &PlacementWeights,
    facts: &dyn Fn() -> Vec<crate::improvements::RegionFacts>,
    items: Vec<crate::shipyard::BuildItem>,
) -> Vec<crate::shipyard::BuildItem> {
    let mut kept: Vec<crate::shipyard::BuildItem> = Vec::with_capacity(items.len());
    for mut item in items {
        let Some((id, code)) = item.building else {
            kept.push(item);
            continue;
        };
        let Some(a) = rule(rules, id) else {
            kept.push(item);
            continue;
        };
        let r = planet.body.regions.get((code & 0xff) as usize);
        let fits = match (code >> 24, r) {
            (1, Some(r)) => {
                let kind = AreaKind::from_code(i64::from((code >> 16) & 0xff));
                let slot = ((code >> 8) & 0xff) as usize;
                kind.is_some_and(|k| area_takes(&a.building, id, k, r, slot))
            }
            (2, Some(r)) => {
                let few = a.building.min_region_pop.is_some_and(|m| r.population < m);
                !few && !r.buildings.contains(&id)
            }
            (3, _) => allowance(rules, planet, a) >= 1,
            _ => true,
        };
        if !fits {
            let again = match code >> 24 {
                3 => 0,
                _ => place_code(a, planet, weights, &facts()),
            };
            let kind = ((code >> 16) & 0xff) as u16;
            let coming = |i: &crate::shipyard::BuildItem| {
                i.building.is_none() && !i.troop && i.design == kind
            };
            if again != 0 {
                item.building = Some((id, again));
            } else if code >> 24 != 1 || !kept.iter().skip(1).any(coming) {
                continue;
            }
        }
        kept.push(item);
    }
    kept
}

/// Hash a list of buildings.
pub(crate) fn hash(h: &mut StateHasher, ids: &[Tag]) {
    h.u64(ids.len() as u64);
    for id in ids {
        h.bytes(&id.0);
    }
}

/// A planet's three build queues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Queue {
    /// Colony `+0x18`: ships, ground units and security buildings.
    Military,
    /// Colony `+0x34`: planet-wide buildings.
    Planetary,
    /// Colony `+0x50`: economy areas and their buildings.
    Improvements,
}

/// The queue a building is ordered in, by its `ApplicationsClasses` type
/// (`0x666720`): `PlanSecu` and `SystSecu` the military queue (the
/// governor's queue 0), `PlanPlan` the planetary queue (1), `PlanEcon`,
/// `SystEcon` and `SystSoci` the improvement queue (2); any other none.
pub fn queue_of(app: &AppRule) -> Option<Queue> {
    match app.class.trim() {
        "PlanSecu" | "SystSecu" => Some(Queue::Military),
        "PlanPlan" => Some(Queue::Planetary),
        "PlanEcon" | "SystEcon" | "SystSoci" => Some(Queue::Improvements),
        _ => None,
    }
}

/// Where a planet stands for the rules of what its queues take: whether
/// it is its system's main planet, the empire's capital, and in the
/// capital's system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rank {
    pub main: bool,
    pub capital: bool,
    pub capital_system: bool,
}

impl Rank {
    /// `me`'s planet at `orbit` of `star`.
    pub fn of(state: &crate::GameState, me: moo3_core::EmpireId, star: usize, orbit: u8) -> Rank {
        let system = state.galaxy.systems.get(star).and_then(Option::as_ref);
        let main = system.and_then(|s| crate::ai::main_planet(state.empire(me)?, star, s));
        let capital = state.empire(me).and_then(|e| e.home.zip(e.capital));
        Rank {
            main: main == Some(orbit),
            capital: capital.is_some_and(|(s, o)| (s.0 as usize, o) == (star, orbit)),
            capital_system: capital.is_some_and(|(s, _)| s.0 as usize == star),
        }
    }
}

/// Whether the queue `queue` of `planet`, as it stands, takes one more of
/// the building `a` (`0x666020`, which leaves the rest out of the list of
/// what can be built). `placed` says whether the planet has a place for it.
///
/// * It belongs in that queue ([`queue_of`]).
/// * The improvement and planetary queues hold none of it, and for the
///   planetary one the planet has none ([`has`]).
/// * A `System` building is for the system's main planet, an `Imperial`
///   one for the capital.
/// * One with a special tag or for the planet needs more of an
///   [`allowance`] than the queue holds of it.
/// * With a government area on the planet, a system seat is not for the
///   capital's system but on the capital, and the imperial seat is for a
///   main planet with the system seat.
pub fn takes(
    rules: &ResearchRules,
    planet: &Planet,
    queue: Queue,
    rank: Rank,
    a: &AppRule,
    placed: impl FnOnce(&AppRule) -> bool,
) -> bool {
    let b = &a.building;
    if queue_of(a) != Some(queue) || !(rank.main || !b.system) || !(rank.capital || !b.imperial) {
        return false;
    }
    let id = Tag::new(&a.id);
    let items = match queue {
        Queue::Military => &planet.ship_queue,
        Queue::Planetary => &planet.planet_queue,
        Queue::Improvements => &planet.improvement_queue,
    };
    let of_it = items.iter().filter(|i| i.building.map(|b| b.0) == Some(id));
    let queued = of_it.count() as i64;
    if queue != Queue::Military && queued > 0 || queue == Queue::Planetary && has(planet, id) {
        return false;
    }
    let governed = || regions_with(planet, AreaKind::Government) > 0;
    let room = match b.place {
        _ if b.special.is_some() => allowance(rules, planet, a) > queued,
        Some(Place::Planet) => allowance(rules, planet, a) > queued,
        Some(Place::Area(_)) if id == SYSTEM_SEAT => {
            !governed() || !rank.capital_system || rank.capital
        }
        Some(Place::Area(_)) if id == IMPERIAL_SEAT => {
            !governed() || (rank.main && has(planet, SYSTEM_SEAT))
        }
        Some(Place::Area(_) | Place::Region) => true,
        Some(Place::Special) | None => false,
    };
    room && placed(a)
}

/// What a region's own specials and buildings put on its list, for the
/// people there: how many it holds and how they grow (region slot 41,
/// `0x6c0160`). The Residential Metroplex (`MaxPop` +1) and Mass Vertical
/// Urbanization (+2) work this way. As shipped no unrest state has an
/// entry that growth or the limit reads, so those are left out.
pub fn region_list(research: &ResearchRules, region: &Region) -> Modifiers {
    let mut own = crate::specials::region_effects(region);
    for &b in &region.buildings {
        own.extend_from_slice(values(research, b));
    }
    Modifiers(own)
}

/// Works out a region's ecosystem again (`0x6bd500`, from region slot 78):
/// its own plus its buildings' `EcoSystm` (+1 each from the Bioorganic
/// Monitoring Station, the Regional Weather Controller, the Moisture
/// Regulators and the Bioregeneration Enhancers), at most 2. A destroyed
/// planet's region has none to raise. Every region in 71 of the
/// original's autosaves holds this sum.
pub fn refresh_ecosystem(research: &ResearchRules, region: &mut Region) {
    let natural = region.ecosystem - region.eco_raised;
    if natural < -2 {
        return;
    }
    let tag = Tag::new("EcoSystm");
    let entries = region.buildings.iter().flat_map(|&b| values(research, b));
    let raise = entries
        .filter(|e| e.tag == tag)
        .fold(Fixed::ZERO, |a, e| a + e.value)
        .trunc();
    let now = (i64::from(natural) + raise).clamp(-2, 2) as i8;
    region.eco_new += now - region.ecosystem;
    region.ecosystem = now;
    region.eco_raised = now - natural;
}

/// A region's modifier list (region slot 87, `0x6bff60`, rebuilt each
/// turn at region `+0x70`, which every region lookup reads): `base` (the
/// planet's and the empire's), then its specials' effects that stay in
/// the region ([`crate::specials::region_effects`]), every value of the
/// region's own buildings (building slot 2, working or not), then its
/// unrest state's modifiers (`0x686580`). `None` when it adds nothing to
/// `base`.
pub fn region_modifiers(
    research: &ResearchRules,
    region: &Region,
    base: &Modifiers,
    state: Option<&Modifiers>,
) -> Option<Modifiers> {
    let state = state.filter(|m| !m.0.is_empty());
    let specials = crate::specials::region_effects(region);
    if region.buildings.is_empty() && state.is_none() && specials.is_empty() {
        return None;
    }
    // Room for all of it at once: this list is made many thousands of
    // times a turn.
    let buildings = region.buildings.iter().map(|&b| values(research, b));
    let own: usize = buildings.clone().map(<[Entry]>::len).sum();
    let state = state.map_or(&[][..], |s| s.0.as_slice());
    let mut m = Vec::with_capacity(base.0.len() + specials.len() + own + state.len());
    m.extend_from_slice(&base.0);
    m.extend(specials);
    buildings.for_each(|b| m.extend_from_slice(b));
    m.extend_from_slice(state);
    let m = Modifiers(m);
    Some(m)
}

/// A building's value for `tag` as a whole number (`tBuildingBase` slot
/// 0 with a default of 0, then `fx_to_int`).
fn whole(rules: &ResearchRules, id: Tag, tag: &str) -> i64 {
    let t = Tag::new(tag);
    values(rules, id)
        .iter()
        .rev()
        .find(|e| e.tag == t)
        .map_or(0, |e| e.value.trunc())
}

/// Where a collateral damage target sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spot {
    Planet(usize),
    Region(usize),
    Area(usize, usize),
}

/// The buildings and areas part of a region's collateral damage (region
/// slot 64, `0x6c0620`), aimed at `class` (` CollatCl`; a bombardment
/// aims at 0) with `strength` rolls. Returns how many things it
/// destroyed.
///
/// The targets, in order: the planet's buildings, weighing their
/// ` CollatSz`; the region's own buildings and those of its two general
/// areas, weighing ` CollatSz` x the planet's regions; a target of the
/// aimed class weighs twice as much. Each standing area (all three)
/// adds 100 x regions to the total, which is at least 1000 x regions
/// (no rolls when it is 0). `strength` rolls of `[0, total)`, sorted,
/// walk the targets by their running weight: each roll landing on a
/// standing target destroys it on a `[0, 100)` roll under its
/// ` CollatDs`. Then each general area (running weight + 100 x regions)
/// whose buildings are all gone takes the rolls landing on it, each
/// destroying it, with its buildings, one time in ten.
///
/// The original marks what it destroys and removes it at the planet's
/// next turn (region slot 65, `0x6c12c0`, which moves the second general
/// area into the first slot when the first goes); here it goes at once.
///
/// Whatever it destroys, the planet counts as struck
/// ([`crate::classes::Standing::struck`]). `ruins` is whether what falls
/// leaves a [`Ruin`], and of which kinds.
pub fn collateral(
    rules: &ResearchRules,
    planet: &mut Planet,
    region: usize,
    class: i64,
    strength: u32,
    ruins: Leaves,
    rng: &mut moo3_core::GameRng,
) -> u32 {
    let regions = planet.body.regions.len() as i64;
    if region < planet.body.regions.len() {
        planet.standing.struck = crate::classes::STRUCK;
    }
    let Some(r) = planet.body.regions.get(region) else {
        return 0;
    };
    let weight = |id: Tag, scale: i64| {
        let w = whole(rules, id, "CollatSz") * scale;
        if whole(rules, id, "CollatCl") == class {
            w * 2
        } else {
            w
        }
    };
    let mut targets: Vec<(Spot, Tag, i64)> = Vec::new();
    let mut total = 0i64;
    for (i, &b) in planet.buildings.iter().enumerate() {
        total += weight(b, 1);
        targets.push((Spot::Planet(i), b, total));
    }
    for (i, &b) in r.buildings.iter().enumerate() {
        total += weight(b, regions);
        targets.push((Spot::Region(i), b, total));
    }
    for slot in 0..2 {
        if r.areas.0[slot].is_none() {
            continue;
        }
        for (i, &b) in r.area_buildings[slot].iter().enumerate() {
            total += weight(b, regions);
            targets.push((Spot::Area(slot, i), b, total));
        }
    }
    let standing = r.areas.0.iter().filter(|a| a.is_some()).count() as i64;
    total += standing * 100 * regions;
    if total == 0 {
        return 0;
    }
    let total = total.max(1000 * regions);
    let mut rolls: Vec<i64> = (0..strength).map(|_| rng.range_i64(0, total)).collect();
    rolls.sort_unstable();
    let mut gone = vec![false; targets.len()];
    let mut destroyed = 0u32;
    let mut u = 0usize;
    let mut running = 0i64;
    for (k, &(_, id, w)) in targets.iter().enumerate() {
        running = w;
        let chance = whole(rules, id, "CollatDs");
        while u < rolls.len() && rolls[u] <= w {
            if !gone[k] && rng.range_i64(0, 100) < chance {
                gone[k] = true;
                destroyed += 1;
            }
            u += 1;
        }
    }
    let leaves = ruins;
    let ruins = leaves != Leaves::Nothing;
    let mut areas_gone = [false; 2];
    for (slot, area_gone) in areas_gone.iter_mut().enumerate() {
        if r.areas.0[slot].is_none() {
            continue;
        }
        running += 100 * regions;
        let bare = targets
            .iter()
            .zip(&gone)
            .all(|(t, &g)| !matches!(t.0, Spot::Area(s, _) if s == slot) || g);
        if !bare {
            continue;
        }
        while u < rolls.len() && rolls[u] <= running {
            if !*area_gone && rng.range_i64(0, 100) < 10 {
                *area_gone = true;
                destroyed += 1;
            }
            u += 1;
        }
    }
    // Remove what was destroyed, last first so the indices hold.
    for (k, &(spot, ..)) in targets.iter().enumerate().rev() {
        if !gone[k] {
            continue;
        }
        match spot {
            Spot::Planet(i) => {
                let id = planet.buildings.remove(i);
                planet.ruins.extend(ruins.then_some(Ruin::Planet(id)));
            }
            Spot::Region(i) => {
                let id = planet.body.regions[region].buildings.remove(i);
                let ruin = Ruin::Region(region as u8, id);
                planet.ruins.extend(ruins.then_some(ruin));
            }
            Spot::Area(s, i) => {
                let id = planet.body.regions[region].area_buildings[s].remove(i);
                planet.ruins.extend(leaves.seat(region, s, id));
            }
        }
    }
    for slot in (0..2).rev() {
        if areas_gone[slot] {
            let kind = planet.body.regions[region].areas.0[slot];
            let ruin = kind.map(|k| Ruin::Area(region as u8, k.code()));
            planet.ruins.extend(ruin.filter(|_| ruins));
            if leaves == Leaves::Seats {
                let held = planet.body.regions[region].labourers[slot].len();
                let held = u8::try_from(held).unwrap_or(u8::MAX);
                let kind = kind.filter(|_| held > 0);
                let held = kind.map(|k| Ruin::Held(region as u8, k.code(), held));
                planet.ruins.extend(held);
                // Its seats go with it, and a second area takes its slot.
                for r in &mut planet.ruins {
                    match r {
                        Ruin::Seat(at, s, _) if usize::from(*at) != region || *s == FALLEN => {}
                        Ruin::Seat(_, s, _) if usize::from(*s) == slot => *s = FALLEN,
                        Ruin::Seat(_, s, _) if usize::from(*s) > slot => *s -= 1,
                        _ => {}
                    }
                }
            }
            remove_area(planet, region, slot);
        }
    }
    destroyed
}

/// Remove an economy area with its buildings and labourers (region slot
/// 65, `0x6c12c0`). When the first goes, the second takes its slot.
pub(crate) fn drop_area(r: &mut Region, slot: usize) {
    r.areas.0[slot] = None;
    r.area_buildings[slot].clear();
    r.labourers[slot].clear();
    r.marked[slot] = None;
    r.kept[slot] = Default::default();
    if slot == 0 {
        r.areas.0[0] = r.areas.0[1].take();
        r.area_buildings[0] = std::mem::take(&mut r.area_buildings[1]);
        r.labourers[0] = std::mem::take(&mut r.labourers[1]);
        r.marked[0] = r.marked[1].take();
        r.kept[0] = std::mem::take(&mut r.kept[1]);
    }
}

/// Region slot 29 (`0x6bc8e0`): remove the area in `slot` of `region`
/// ([`drop_area`]); an area other than a spaceport first frees the built
/// place zoned for it (planet slot 213, `0x6adde0`,
/// [`crate::zoning::release`]).
pub(crate) fn remove_area(planet: &mut Planet, region: usize, slot: usize) {
    let Some(r) = planet.body.regions.get(region) else {
        return;
    };
    let Some(kind) = r.areas.0.get(slot).copied().flatten() else {
        return;
    };
    if kind != AreaKind::Spaceport {
        crate::zoning::release(planet, kind.code(), region);
    }
    drop_area(&mut planet.body.regions[region], slot);
    crate::demolition::area_gone(planet, region, slot);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::projects::Requirement;

    pub(crate) fn app(id: &str, level: u8, values: Vec<Entry>) -> AppRule {
        AppRule {
            gear: Default::default(),
            named: Vec::new(),
            weapon: None,
            id: id.into(),
            keep: false,
            hidden: false,
            antaran_x: false,
            requires: vec![Requirement {
                field: Some(0),
                antaran: false,
                level,
            }],
            effects: Vec::new(),
            cost: None,
            min_turns: None,
            hull_bld: 0,
            class: String::new(),
            values,
            building: BuildingRule::default(),
        }
    }

    fn entry(tag: &str, op: Combine, v: i64) -> Entry {
        Entry {
            tag: Tag::new(tag),
            op,
            value: Fixed::from_int(v),
        }
    }

    fn rules() -> ResearchRules {
        let mut apps = vec![
            app(
                "Farm",
                1,
                vec![
                    entry("Employee", Combine::Set, 2),
                    entry("BioHaCap", Combine::Add, 5),
                ],
            ),
            app(
                "Seat",
                3,
                vec![
                    entry("Employee", Combine::Set, 1),
                    entry("Employee", Combine::Add, 7),
                ],
            ),
        ];
        apps.sort_by_key(|a| crate::research::map_key(&a.id));
        ResearchRules {
            fields: vec![crate::research::FieldRule {
                id: "Const".into(),
                school: None,
                multiplier: Fixed::ONE,
                base: Fixed::ONE,
            }],
            applications: apps,
            ..ResearchRules::default()
        }
    }

    #[test]
    fn buildings_are_found_by_id() {
        let r = rules();
        assert_eq!(
            rule(&r, Tag::new("Seat")).map(|a| a.id.as_str()),
            Some("Seat")
        );
        assert!(rule(&r, Tag::new("Nothing")).is_none());
        assert!(values(&r, Tag::new("Nothing")).is_empty());
    }

    #[test]
    fn a_building_needs_its_field_levels() {
        let r = rules();
        let mut research = Research::new(&r);
        research.fields[0].level = 2;
        assert!(qualifies(&r, &research, Tag::new("Farm")));
        assert!(!qualifies(&r, &research, Tag::new("Seat")));
        assert!(!qualifies(&r, &research, Tag::new("Nothing")));
        research.fields.clear();
        assert!(!qualifies(&r, &research, Tag::new("Farm")), "no such field");
    }

    #[test]
    fn jobs_add_the_set_employee_values() {
        let r = rules();
        let ids = [Tag::new("Farm"), Tag::new("Seat"), Tag::new("Nothing")];
        assert_eq!(
            jobs(&r, &ids),
            Fixed::from_int(3),
            "the `+=` 7 is not a job"
        );
        let m = with_buildings(&r, &Modifiers::default(), &ids);
        assert_eq!(m.add(Tag::new("BioHaCap")), Fixed::from_int(5));
    }

    fn tags(t: &[&str]) -> Vec<String> {
        t.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn sort_tags_say_where_a_building_goes() {
        let min = moo3_data::modifier::Modifier {
            tag: "MinRgPop".into(),
            op: moo3_data::modifier::Op::Set,
            value: moo3_data::modifier::Value::Number(6.0),
        };
        let b = BuildingRule::new(&tags(&["System", "DEAGover", "Govt"]), &[min]);
        assert_eq!(b.place, Some(Place::Area(AreaKind::Government)));
        assert!(b.system && !b.imperial && !b.planet_tag);
        assert_eq!(b.min_region_pop, Some(Fixed::from_int(6)));
        // A `DEA…` tag wins over `Planet` wherever it is.
        let b = BuildingRule::new(&tags(&["Planet", "DEAMine"]), &[]);
        assert_eq!(b.place, Some(Place::Area(AreaKind::Mine)));
        assert!(b.planet_tag);
        let b = BuildingRule::new(&tags(&["Region", "Planet"]), &[]);
        assert_eq!(b.place, Some(Place::Region));
        let b = BuildingRule::new(&tags(&["GFightBa", "Planet", "KEEPTHIS"]), &[]);
        assert_eq!(b.place, Some(Place::Planet));
        assert_eq!(
            BuildingRule::new(&tags(&["FLUBot", "Military"]), &[]).place,
            Some(Place::Special)
        );
        assert_eq!(BuildingRule::new(&tags(&["Ship"]), &[]).place, None);
    }

    #[test]
    fn ecology_buildings_raise_a_regions_ecosystem_to_two_at_most() {
        let station = |id| app(id, 1, vec![entry("EcoSystm", Combine::Add, 1)]);
        let mut applications = vec![station("EcoA"), station("EcoB")];
        applications.sort_by_key(|a| crate::research::map_key(&a.id));
        let rules = ResearchRules {
            applications,
            ..ResearchRules::default()
        };
        let mut r = region([None; 3], 0);
        r.ecosystem = 1;
        r.buildings = vec![Tag::new("EcoA"), Tag::new("EcoB")];
        refresh_ecosystem(&rules, &mut r);
        assert_eq!((r.ecosystem, r.eco_raised), (2, 1));
        // Doing it again changes nothing, and losing them takes it back.
        refresh_ecosystem(&rules, &mut r);
        assert_eq!((r.ecosystem, r.eco_raised), (2, 1));
        r.buildings.clear();
        refresh_ecosystem(&rules, &mut r);
        assert_eq!((r.ecosystem, r.eco_raised), (1, 0));
        // What it holds follows once the next turn's lists are built.
        r.buildings = vec![Tag::new("EcoA")];
        refresh_ecosystem(&rules, &mut r);
        assert_eq!((r.ecosystem, r.listed_ecosystem()), (2, 1));
        r.eco_new = 0;
        refresh_ecosystem(&rules, &mut r);
        assert_eq!(r.listed_ecosystem(), 2);
        // Nothing grows on a destroyed planet.
        r.buildings = vec![Tag::new("EcoA")];
        r.ecosystem = crate::destroy::NO_ECOSYSTEM;
        refresh_ecosystem(&rules, &mut r);
        assert_eq!(r.ecosystem, crate::destroy::NO_ECOSYSTEM);
    }

    #[test]
    fn planet_buildings_cost_more_on_bigger_planets() {
        let mut a = app("Base", 1, Vec::new());
        a.cost = Some(Fixed::from_int(100));
        a.min_turns = Some(Fixed::from_int(3));
        let one = Fixed::ONE;
        assert_eq!(cost(&a, 9, Fixed::ZERO, one), (100, 3));
        a.building.planet_tag = true;
        // 100 × sqrt(9), plus 20, times 1.5.
        let half = Fixed::from_ratio(3, 2).unwrap();
        assert_eq!(cost(&a, 9, Fixed::from_int(20), half), (480, 3));
        // Nothing left: the cost itself, rounded.
        assert_eq!(cost(&a, 9, Fixed::from_int(-1000), one), (100, 3));
        a.min_turns = None;
        assert_eq!(cost(&a, 4, Fixed::ZERO, one).1, 1);
    }

    pub(crate) fn region(areas: [Option<AreaKind>; 3], people: i64) -> Region {
        Region {
            holder: None,
            terrain: 0,
            ecosystem: 0,
            population: Fixed::from_int(people),
            people: None,
            areas: crate::economy::Areas(areas),
            unrest: Fixed::ZERO,
            unrest_state: 0,
            buildings: Vec::new(),
            area_buildings: Default::default(),
            labourers: Default::default(),
            eco_raised: 0,
            eco_new: 0,
            infrastructure: Fixed::ONE,
            remembered: None,
            kept: Default::default(),
            specials: Vec::new(),
            marked: Default::default(),
        }
    }

    pub(crate) fn planet(regions: Vec<Region>) -> Planet {
        Planet {
            migration_targets: 0,
            condemned: Vec::new(),
            ruins: Vec::new(),
            leader: None,
            name: String::new(),
            moves: Default::default(),
            unrest_causes: Vec::new(),
            zones: Vec::new(),
            standing: Default::default(),
            orbit: 1,
            variant: 0,
            body: crate::system::Body {
                size: regions.len() as u8,
                minerals: 0,
                biodiversity: 0,
                gravity: 0,
                atmosphere: 50,
                temperature: Fixed::ZERO,
                temperature_index: 0,
                look: None,
                terraformed: None,
                destroyed: false,
                regions,
            },
            year: Fixed::ONE,
            moons: Vec::new(),
            moon_slots: Vec::new(),
            owner: None,
            economy: Default::default(),
            tax_rate: Fixed::ZERO,
            budget: Default::default(),
            outpost: None,
            improvement_queue: Vec::new(),
            ship_queue: Vec::new(),
            planet_queue: Vec::new(),
            scans: Vec::new(),
            troops: Vec::new(),
            event_effects: Vec::new(),
            labourers: Vec::new(),
            buildings: Vec::new(),
            specials: Vec::new(),
            viceroy_off: false,
            repeat: false,
        }
    }

    fn facts(food: &[i64]) -> Vec<crate::improvements::RegionFacts> {
        food.iter()
            .map(|&f| crate::improvements::RegionFacts {
                taken: false,
                farms: true,
                population: Fixed::ZERO,
                max_population: Fixed::from_int(4),
                food: Fixed::from_int(f),
                minerals: Fixed::ZERO,
                unrest: Fixed::ZERO,
                areas: Default::default(),
                mods: Modifiers::default(),
                sums: Default::default(),
                scores: Default::default(),
            })
            .collect()
    }

    const W: PlacementWeights = PlacementWeights {
        base: 100,
        increment: 10,
    };

    #[test]
    fn area_buildings_go_to_the_best_region_for_their_kind() {
        use AreaKind::{Farm, Mine};
        let mut a = app("Soil", 1, Vec::new());
        a.building.place = Some(Place::Area(Farm));
        let mut p = planet(vec![
            region([Some(Mine), None, None], 0),
            region([Some(Farm), Some(Farm), None], 0),
            region([Some(Farm), None, None], 0),
        ]);
        // Region 2 grows more food; its farm is in slot 0.
        let f = facts(&[9, 2, 3]);
        let code = place_code(&a, &p, &W, &f);
        assert_eq!(code, 0x0101_0002);
        assert!(finish(&a, code, &mut p, &W, &f));
        assert_eq!(p.body.regions[2].area_buildings[0], vec![Tag::new("Soil")]);
        // That farm has one now: the next goes to region 1's first farm,
        // and an item still aimed at region 2 is placed again.
        assert_eq!(place_code(&a, &p, &W, &f), 0x0101_0001);
        assert!(finish(&a, code, &mut p, &W, &f));
        assert_eq!(p.body.regions[1].area_buildings[0], vec![Tag::new("Soil")]);
        assert!(finish(&a, code, &mut p, &W, &f));
        assert_eq!(p.body.regions[1].area_buildings[1], vec![Tag::new("Soil")]);
        assert_eq!(place_code(&a, &p, &W, &f), 0, "every farm has one");
        assert!(!finish(&a, code, &mut p, &W, &f));
    }

    #[test]
    fn queued_buildings_with_no_place_left_go() {
        use AreaKind::Farm;
        let item = |building, design| crate::shipyard::BuildItem {
            design,
            count: 1,
            cost: 10,
            min_turns: 1,
            turns: 0,
            progress: 0,
            building,
            troop: false,
            governor: false,
            region: None,
            scrap: false,
        };
        let mut r = rules();
        let soil = Tag::new("Farm");
        let hall = Tag::new("Seat");
        for a in &mut r.applications {
            a.building.place = Some(match a.id.as_str() {
                "Farm" => Place::Area(Farm),
                _ => Place::Planet,
            });
        }
        let farm = [Some(Farm), None, None];
        let mut p = planet(vec![region(farm, 0), region(farm, 0)]);
        let f = facts(&[1, 2]);
        let keep = |p: &Planet, items: &[crate::shipyard::BuildItem]| {
            keep_placed(&r, p, &W, &|| f.clone(), items.to_vec())
        };
        let queue = [
            item(Some((soil, 0x0101_0001)), 0),
            item(Some((hall, 0x0300_0000)), 0),
        ];
        assert_eq!(keep(&p, &queue), queue, "both still fit");
        // The planet's own building came another way, and region 1's farm
        // has its soil: that one goes to region 0 instead.
        p.buildings.push(hall);
        p.body.regions[1].area_buildings[0].push(soil);
        let kept = keep(&p, &queue);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].building, Some((soil, 0x0101_0000)));
        // No farm left without one: it goes, unless a farm is queued
        // before it, and one at the head of the queue does not count.
        p.body.regions[0].area_buildings[0].push(soil);
        assert!(keep(&p, &queue).is_empty());
        let area = item(None, Farm.code().into());
        let first = [area.clone(), queue[0].clone()];
        assert_eq!(keep(&p, &first), first[..1]);
        let second = [area.clone(), area, queue[0].clone()];
        assert_eq!(keep(&p, &second), second);
    }

    #[test]
    fn a_queue_takes_what_the_original_lists() {
        let item = |id: Tag| crate::shipyard::BuildItem {
            design: 0,
            count: 1,
            cost: 10,
            min_turns: 1,
            turns: 0,
            progress: 0,
            building: Some((id, 0x0300_0000)),
            troop: false,
            governor: false,
            region: None,
            scrap: false,
        };
        let r = rules();
        let building = |id: &str, class: &str, place| {
            let mut a = app(id, 1, Vec::new());
            a.class = class.into();
            a.building.place = Some(place);
            a
        };
        let main = Rank {
            main: true,
            ..Rank::default()
        };
        let capital = Rank {
            main: true,
            capital: true,
            capital_system: true,
        };
        let ok = |p: &Planet, q, rank, a: &AppRule| takes(&r, p, q, rank, a, |_| true);
        use Queue::{Military, Planetary};

        // A planet's own building: once, built or queued, in its queue.
        let mass = building("MassSynt", "PlanPlan", Place::Planet);
        let id = Tag::new("MassSynt");
        let mut p = planet(vec![region([None, None, None], 0)]);
        assert!(ok(&p, Planetary, main, &mass));
        assert!(!ok(&p, Military, main, &mass));
        assert!(
            !takes(&r, &p, Planetary, main, &mass, |_| false),
            "no place"
        );
        p.planet_queue.push(item(id));
        assert!(!ok(&p, Planetary, main, &mass), "queued");
        p.planet_queue.clear();
        p.buildings.push(id);
        assert!(!ok(&p, Planetary, main, &mass), "built");

        // The same of a module in the military queue.
        let module = building("AutoAssm", "PlanSecu", Place::Planet);
        assert!(ok(&p, Military, main, &module));
        p.ship_queue.push(item(Tag::new("AutoAssm")));
        assert!(!ok(&p, Military, main, &module));

        // System and Imperial ones go by where the planet stands.
        let mut college = building("SystUniv", "PlanPlan", Place::Planet);
        college.building.system = true;
        assert!(ok(&p, Planetary, main, &college));
        assert!(!ok(&p, Planetary, Rank::default(), &college));
        college.building = BuildingRule {
            imperial: true,
            system: false,
            ..college.building
        };
        assert!(!ok(&p, Planetary, main, &college));
        assert!(ok(&p, Planetary, capital, &college));

        // The seats, with a government area.
        let gov = Place::Area(AreaKind::Government);
        let system = building("SystSeat", "PlanPlan", gov);
        let mut imperial = building("ImpeSeat", "PlanPlan", gov);
        imperial.building.system = true;
        let area = [Some(AreaKind::Government), None, None];
        let mut p = planet(vec![region(area, 0)]);
        let beside = Rank {
            capital_system: true,
            ..Rank::default()
        };
        assert!(ok(&p, Planetary, main, &system));
        assert!(ok(&p, Planetary, capital, &system));
        assert!(!ok(&p, Planetary, beside, &system));
        assert!(!ok(&p, Planetary, main, &imperial), "no system seat");
        p.body.regions[0].area_buildings[0].push(SYSTEM_SEAT);
        assert!(!ok(&p, Planetary, main, &system), "it has one");
        assert!(ok(&p, Planetary, main, &imperial));
        assert!(!ok(&p, Planetary, Rank::default(), &imperial));
    }

    #[test]
    fn seat_buildings_need_the_seat() {
        let mut a = app("Univ", 1, Vec::new());
        a.building.place = Some(Place::Area(AreaKind::Government));
        a.building.system = true;
        let gov = [Some(AreaKind::Government), None, None];
        let mut p = planet(vec![region(gov, 0), region(gov, 0)]);
        let f = facts(&[0, 0]);
        assert_eq!(place_code(&a, &p, &W, &f), 0);
        p.body.regions[1].area_buildings[0].push(SYSTEM_SEAT);
        assert_eq!(place_code(&a, &p, &W, &f), 0x0105_0001);
    }

    #[test]
    fn region_buildings_take_the_last_free_region() {
        let mut a = app("Weather", 1, Vec::new());
        a.building.place = Some(Place::Region);
        a.building.min_region_pop = Some(Fixed::from_int(5));
        let mut p = planet(vec![
            region([None; 3], 6),
            region([None; 3], 7),
            region([None; 3], 2),
            region([None; 3], 9),
        ]);
        let f = facts(&[0; 4]);
        // Region 2 is short of people, so the search stops there.
        assert_eq!(place_code(&a, &p, &W, &f), 0x0200_0001);
        p.body.regions[2].population = Fixed::from_int(5);
        let code = place_code(&a, &p, &W, &f);
        assert_eq!(code, 0x0200_0003);
        assert!(finish(&a, code, &mut p, &W, &f));
        assert!(!finish(&a, code, &mut p, &W, &f), "one per region");
        assert_eq!(place_code(&a, &p, &W, &f), 0x0200_0002);
        a.building.place = Some(Place::Planet);
        assert_eq!(place_code(&a, &p, &W, &f), 0x0300_0000);
        assert!(finish(&a, 0x0300_0000, &mut p, &W, &f));
        assert_eq!(p.buildings, vec![Tag::new("Weather")]);
    }

    #[test]
    fn a_planet_may_have_one_of_each_and_bases_by_their_values() {
        let mut lab = app("Lab", 1, Vec::new());
        lab.building.place = Some(Place::Planet);
        let mut base = app("MisBase1", 1, vec![entry("MisBase", Combine::Set, 1)]);
        base.building = BuildingRule::new(&["GMissBas".into(), "Planet".into()], &[]);
        let mut yard = app("ShipYard", 1, vec![entry("ShipYard", Combine::Set, 1)]);
        yard.building = BuildingRule::new(&["ShipYard".into(), "Planet".into()], &[]);
        assert_eq!(base.building.special, Some(Tag::new("GMissBas")));
        let mut apps = vec![lab.clone(), base.clone(), yard.clone()];
        apps.sort_by_key(|a| crate::research::map_key(&a.id));
        let rules = ResearchRules {
            applications: apps,
            ..ResearchRules::default()
        };
        let mut p = planet(vec![region([None; 3], 6)]);
        assert_eq!(allowance(&rules, &p, &lab), 1);
        assert_eq!(allowance(&rules, &p, &base), 1);
        // A ship yard needs a factory area.
        assert_eq!(allowance(&rules, &p, &yard), 0);
        p.body.regions[0].areas.0[0] = Some(AreaKind::Industry);
        assert_eq!(allowance(&rules, &p, &yard), 1);
        p.buildings = vec![Tag::new("Lab"), Tag::new("MisBase1"), Tag::new("ShipYard")];
        assert_eq!(allowance(&rules, &p, &lab), 0);
        assert_eq!(allowance(&rules, &p, &base), 0);
        assert_eq!(allowance(&rules, &p, &yard), 0);
        // Seats are found in the areas.
        assert!(!has(&p, SYSTEM_SEAT));
        p.body.regions[0].area_buildings[1].push(SYSTEM_SEAT);
        assert!(has(&p, SYSTEM_SEAT));
    }

    /// What was destroyed still counts until the planet's next turn: a
    /// building is not ordered again, and an area keeps its room but takes
    /// nothing new.
    #[test]
    fn ruins_count_until_the_next_turn() {
        let rule = |id: &str, place| {
            let mut a = app(id, 1, Vec::new());
            a.building.place = Some(place);
            a
        };
        let lab = rule("Lab", Place::Planet);
        let shed = rule("Shed", Place::Region);
        let farm = rule("Silo", Place::Area(AreaKind::Farm));
        let rules = ResearchRules::default();
        let general = [Some(AreaKind::Mine), None, None];
        let mut p = planet(vec![region(general, 6)]);
        let f = facts(&[1]);
        assert_eq!(allowance(&rules, &p, &lab), 1);
        assert_ne!(place_code(&shed, &p, &W, &f), 0);
        p.ruins = vec![
            Ruin::Planet(Tag::new("Lab")),
            Ruin::Region(0, Tag::new("Shed")),
            Ruin::Area(0, AreaKind::Farm.code()),
        ];
        assert_eq!(allowance(&rules, &p, &lab), 0);
        assert_eq!(place_code(&shed, &p, &W, &f), 0);
        let seen = with_ruins(&p);
        let areas = seen.body.regions[0].areas.0;
        assert_eq!(areas, [Some(AreaKind::Mine), Some(AreaKind::Farm), None]);
        assert!(ruined(&seen.body.regions[0], 1) && !ruined(&seen.body.regions[0], 0));
        assert_eq!(place_code(&farm, &seen, &W, &f), 0);
        // The planet itself is as it was, and a standing farm takes one.
        assert_eq!(p.body.regions[0].areas.0, general);
        p.body.regions[0].areas.0[1] = Some(AreaKind::Farm);
        assert_ne!(place_code(&farm, &p, &W, &f), 0);
    }

    /// A government area destroyed with its seats, and a region building, still
    /// count as the empires' areas do, but give nothing of what stood in them.
    #[test]
    fn what_fell_gives_its_share_once_more() {
        let general = [Some(AreaKind::Mine), None, None];
        let mut p = planet(vec![region(general, 6)]);
        assert!(with_fallen(&p).is_none());
        p.ruins = vec![Ruin::Region(0, Tag::new("Shed"))];
        assert!(with_fallen(&p).is_none(), "no area fell");
        let seen = with_ruined_buildings(&p, 0).unwrap();
        assert_eq!(seen.buildings, [Tag::new("Shed")]);
        assert!(p.body.regions[0].buildings.is_empty());
        assert!(with_ruined_buildings(&p, 1).is_none());
        let government = AreaKind::Government;
        p.ruins = vec![
            Ruin::Area(0, government.code()),
            Ruin::Seat(0, FALLEN, SYSTEM_SEAT),
            Ruin::Held(0, government.code(), 2),
        ];
        let seen = with_fallen(&p).unwrap();
        let r = &seen.body.regions[0];
        assert_eq!(r.areas.0, [Some(AreaKind::Mine), Some(government), None]);
        assert_eq!(r.area_buildings[1], [FALLEN_SYSTEM_SEAT]);
        assert_eq!(r.labourers[1].len(), 2);
        // A seat lost from an area that stands is the only thing put back.
        p.body.regions[0].areas.0[1] = Some(government);
        p.ruins = vec![Ruin::Seat(0, 1, IMPERIAL_SEAT)];
        let seen = with_fallen(&p).unwrap();
        assert_eq!(seen.body.regions[0].areas.0, p.body.regions[0].areas.0);
        assert_eq!(
            seen.body.regions[0].area_buildings[1],
            [FALLEN_IMPERIAL_SEAT]
        );
        assert!(crate::gov_areas::holds_the_seat(&seen));
        assert!(!crate::gov_areas::holds_the_seat(&p));
    }

    fn collat_rules(size: i64, chance: i64) -> ResearchRules {
        let mut apps = vec![
            app(
                "Bunker",
                1,
                vec![
                    entry("CollatSz", Combine::Set, size),
                    entry("CollatDs", Combine::Set, chance),
                ],
            ),
            app("Shed", 1, Vec::new()),
        ];
        apps.sort_by_key(|a| crate::research::map_key(&a.id));
        ResearchRules {
            applications: apps,
            ..ResearchRules::default()
        }
    }

    #[test]
    fn collateral_damage_destroys_what_it_hits() {
        let mut p = planet(vec![region([None; 3], 5)]);
        p.body.regions[0].buildings = vec![Tag::new("Bunker"), Tag::new("Shed")];
        // One region: the bunker weighs the whole floor of 1000, so every
        // roll lands on it, and its ` CollatDs` of 100 always destroys it.
        let r = collat_rules(1000, 100);
        let mut rng = moo3_core::GameRng::new(4);
        assert_eq!(collateral(&r, &mut p, 0, 3, 1, Leaves::Seats, &mut rng), 1);
        assert_eq!(p.body.regions[0].buildings, vec![Tag::new("Shed")]);
        assert_eq!(p.ruins, [Ruin::Region(0, Tag::new("Bunker"))]);
        // A chance of 0 never destroys; a building without ` CollatSz` is
        // never a target, and nothing to aim at means no rolls.
        let mut p = planet(vec![region([None; 3], 5)]);
        p.body.regions[0].buildings = vec![Tag::new("Bunker"), Tag::new("Shed")];
        let r = collat_rules(1000, 0);
        assert_eq!(collateral(&r, &mut p, 0, 3, 50, Leaves::Seats, &mut rng), 0);
        assert_eq!(p.body.regions[0].buildings.len(), 2);
        let r = collat_rules(0, 100);
        let before = rng.clone();
        assert_eq!(collateral(&r, &mut p, 0, 3, 50, Leaves::Seats, &mut rng), 0);
        assert_eq!(rng, before, "no targets, no rolls");
        assert_eq!(
            collateral(&r, &mut p, 7, 3, 50, Leaves::Seats, &mut rng),
            0,
            "no region"
        );
    }

    #[test]
    fn a_revolt_wrecks_its_region() {
        use crate::government::{revolt, REVOLT};
        let mut p = planet(vec![region([None; 3], 5), region([None; 3], 5)]);
        p.body.regions[0].buildings = vec![Tag::new("Bunker"), Tag::new("Shed")];
        let r = collat_rules(1000, 100);
        let max = Fixed::from_int(10);
        let mut rng = moo3_core::GameRng::new(11);
        // Content, or in revolt with nobody there: no dice.
        let before = rng.clone();
        assert_eq!(revolt(&r, &mut p, 0, max, Leaves::Seats, &mut rng), 0);
        p.body.regions[1].unrest_state = REVOLT;
        p.body.regions[1].population = Fixed::ZERO;
        assert_eq!(revolt(&r, &mut p, 1, max, Leaves::Seats, &mut rng), 0);
        assert_eq!(rng, before, "no revolt, no rolls");
        // In revolt: two dice of [1, 51) make the strength, then the
        // region's collateral damage at class 2 (the bunker, the only
        // target, is hit by every roll and always falls), then its people.
        p.body.regions[0].unrest_state = REVOLT;
        let mut dice = rng.clone();
        let strength = dice.range_i64(1, 51) + dice.range_i64(1, 51);
        assert!((2..=100).contains(&strength));
        assert_eq!(revolt(&r, &mut p, 0, max, Leaves::Seats, &mut rng), 1);
        assert_eq!(p.body.regions[0].buildings, vec![Tag::new("Shed")]);
        let left = crate::ground::bombard_population(Fixed::from_int(5), max, strength as u32);
        assert_eq!(p.body.regions[0].population, left);
        assert_eq!(p.body.regions[1].population, Fixed::ZERO);
    }

    #[test]
    fn bare_areas_fall_one_time_in_ten() {
        let mut p = planet(vec![region(
            [Some(AreaKind::Farm), Some(AreaKind::Mine), None],
            5,
        )]);
        p.body.regions[0].area_buildings[1] = vec![Tag::new("Bunker")];
        // The bunker (weight 0 here, so only rolls of 0 land on it, and a
        // chance of 0) stands, so the mine area is safe; the farm comes
        // first, takes about a tenth of 2000 rolls (its 100 of the 1000)
        // and falls, the mine moving into the first slot.
        let r = collat_rules(0, 0);
        let mut rng = moo3_core::GameRng::new(9);
        assert_eq!(
            collateral(&r, &mut p, 0, 0, 2000, Leaves::Seats, &mut rng),
            1
        );
        let reg = &p.body.regions[0];
        assert_eq!(reg.areas.0, [Some(AreaKind::Mine), None, None]);
        assert_eq!(reg.area_buildings[0], vec![Tag::new("Bunker")]);
        assert!(reg.area_buildings[1].is_empty());
    }

    #[test]
    fn region_buildings_join_the_region_list() {
        let r = rules();
        let base = Modifiers(vec![entry("BioHaCap", Combine::Add, 1)]);
        let mut reg = region([None; 3], 5);
        assert!(region_modifiers(&r, &reg, &base, None).is_none());
        let unrest = Modifiers(vec![entry("BioHaCap", Combine::Add, 10)]);
        let m = region_modifiers(&r, &reg, &base, Some(&unrest)).unwrap();
        assert_eq!(m.add(Tag::new("BioHaCap")), Fixed::from_int(11));
        reg.buildings.push(Tag::new("Farm"));
        let m = region_modifiers(&r, &reg, &base, Some(&Modifiers::default())).unwrap();
        assert_eq!(m.add(Tag::new("BioHaCap")), Fixed::from_int(6));
        assert_eq!(jobs(&r, &reg.buildings), Fixed::from_int(2));
    }
}
