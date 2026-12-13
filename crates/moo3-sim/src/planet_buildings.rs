//! Planetary buildings: technologies built on a planet, in a region or in
//! one economy area. A building is its technology's id; its effects are
//! that technology's own `Tag_Values`. See
//! `docs/reverse-engineering/economy-turn.md`, "Buildings (pass 91)".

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
    let mut key = [0u8; 8];
    key[..4].copy_from_slice(&id.0[4..]);
    key[4..].copy_from_slice(&id.0[..4]);
    rules
        .applications
        .binary_search_by_key(&key, |a| crate::research::map_key(&a.id))
        .ok()
        .and_then(|i| rules.applications.get(i))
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
    ids.iter()
        .flat_map(|&id| values(rules, id))
        .filter(|e| e.tag == EMPLOYEE && e.op == Combine::Set)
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
}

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

/// What a building costs and the turns it takes (`0x664a70`, any other
/// type): its `Cost`, times the square root of the planet's regions when
/// it has the `Planet` tag, plus the `mBuildAU` additions, times the
/// multipliers, each step at least 0, truncated; 0 falls back to the
/// `Cost` rounded. `MinTurn`, else 1. (The third factor is taken as 1, as
/// for ships.)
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
    if region.areas.0.get(slot).copied().flatten() != Some(kind) {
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
                for slot in 0..3 {
                    if !area_takes(b, id, kind, region, slot) {
                        continue;
                    }
                    let Some(f) = facts.get(r) else { continue };
                    let s = crate::improvements::score(weights, kind, f);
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
                if region.buildings.contains(&id) {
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

/// Hash a list of buildings.
pub(crate) fn hash(h: &mut StateHasher, ids: &[Tag]) {
    h.u64(ids.len() as u64);
    for id in ids {
        h.bytes(&id.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::Requirement;

    fn app(id: &str, level: u8, values: Vec<Entry>) -> AppRule {
        AppRule {
            id: id.into(),
            keep: false,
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

    fn region(areas: [Option<AreaKind>; 3], people: i64) -> Region {
        Region {
            terrain: 0,
            ecosystem: 0,
            population: Fixed::from_int(people),
            areas: crate::economy::Areas(areas),
            unrest: Fixed::ZERO,
            unrest_state: 0,
            buildings: Vec::new(),
            area_buildings: Default::default(),
        }
    }

    fn planet(regions: Vec<Region>) -> Planet {
        Planet {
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
                regions,
            },
            year: Fixed::ONE,
            moons: Vec::new(),
            owner: None,
            economy: Default::default(),
            tax_rate: Fixed::ZERO,
            budget: Default::default(),
            outpost: None,
            improvement_queue: Vec::new(),
            ship_queue: Vec::new(),
            troop_queue: Vec::new(),
            scans: Vec::new(),
            troops: Vec::new(),
            event_effects: Vec::new(),
            buildings: Vec::new(),
        }
    }

    fn facts(food: &[i64]) -> Vec<crate::improvements::RegionFacts> {
        food.iter()
            .map(|&f| crate::improvements::RegionFacts {
                population: Fixed::ZERO,
                max_population: Fixed::from_int(4),
                food: Fixed::from_int(f),
                minerals: Fixed::ZERO,
                unrest: Fixed::ZERO,
                areas: Default::default(),
                mods: Modifiers::default(),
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
}
