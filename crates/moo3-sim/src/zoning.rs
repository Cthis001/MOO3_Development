//! Zoning: a colony's list of area places (colony `+0x70`/`+0x74`, planet
//! slot `0x378`), two for each region. A place names an area kind, the
//! region it is meant for, whether the owner asked for it, and whether
//! the area is still only planned, queued or built. The planet governor
//! zones a place when it queues an area, so the area's region is chosen
//! then and not when it is finished; a person zones places with order 62
//! and the governor builds what they asked for first. See
//! `docs/reverse-engineering/ships-and-task-forces.md`, "Order 62".

use moo3_core::{StableHash, StateHasher};

use crate::shipyard::BuildItem;
use crate::system::Planet;

/// A place with no area planned (state 0).
pub const OPEN: u8 = 0;
/// Its area is in the improvement queue (state 1).
pub const QUEUED: u8 = 1;
/// Its area is built (state 2).
pub const BUILT: u8 = 2;
/// No region (place `+0xc` is `0xff`).
pub const NO_REGION: u8 = 0xff;

/// One place (`0x10` bytes: kind `+0`, asked-for flag `+4`, state `+8`,
/// region `+0xc`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Zone {
    /// The area kind, 1 farm to 7 recreation (spaceports are never
    /// zoned); 0 for none.
    pub kind: u8,
    /// The owner asked for it (order 62 from a person): the governor
    /// builds these first.
    pub asked: bool,
    /// [`OPEN`], [`QUEUED`] or [`BUILT`]; order 62's last action stores
    /// any number.
    pub state: u8,
    /// The region it is for, or [`NO_REGION`].
    pub region: u8,
}

impl Default for Zone {
    fn default() -> Self {
        Self {
            kind: 0,
            asked: false,
            state: OPEN,
            region: NO_REGION,
        }
    }
}

impl StableHash for Zone {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u8(self.kind);
        h.bool(self.asked);
        h.u8(self.state);
        h.u8(self.region);
    }
}

/// Hash a planet's places: only those that are not empty, with their
/// index, so planets nobody zoned hash as before.
pub fn hash(h: &mut StateHasher, zones: &[Zone]) {
    for (i, z) in zones.iter().enumerate() {
        if *z != Zone::default() {
            h.u8(0x7a);
            h.u32(i as u32);
            h.value(z);
        }
    }
}

/// How many places the planet has: two for each region (planet slot
/// `0x55c` doubled).
pub fn places(planet: &Planet) -> usize {
    planet.body.regions.len() * 2
}

/// The planet's places, made up to their number (the original's colony
/// has them all from the start; the port only stores them once one is
/// used).
fn zones_mut(planet: &mut Planet) -> &mut Vec<Zone> {
    let n = places(planet);
    if planet.zones.len() < n {
        planet.zones.resize(n, Zone::default());
    }
    &mut planet.zones
}

/// Place `i`, if it is there. The original's getter (`0x6ae7d0`) lets
/// index `2n` through as well, past the list's end; the port has nothing
/// there.
pub fn get(planet: &Planet, i: usize) -> Zone {
    planet.zones.get(i).copied().unwrap_or_default()
}

/// The area kinds, by code, the owner asked for in places still open: the
/// governor's goals favour them (`0x644c70`).
pub fn asked(planet: &Planet) -> [bool; 9] {
    let mut out = [false; 9];
    for z in &planet.zones {
        if z.asked && z.state == OPEN && z.kind != 0 {
            if let Some(o) = out.get_mut(usize::from(z.kind)) {
                *o = true;
            }
        }
    }
    out
}

/// Order 62, action 0 (planet slot `0x34c`, `0x6adb80`): plan an area of
/// `kind` for `region` at open place `place`. Refused for a kind past 7,
/// a place or region past twice the regions (the original checks the
/// region against the number of places too), or a place that is not
/// open.
pub fn plan(planet: &mut Planet, place: u8, kind: u8, region: u8, asked: bool) -> bool {
    let n = places(planet);
    if kind > 7 || usize::from(place) >= n || usize::from(region) >= n {
        return false;
    }
    let z = &mut zones_mut(planet)[usize::from(place)];
    if z.state != OPEN {
        return false;
    }
    z.kind = kind;
    z.region = region;
    z.asked = asked;
    true
}

/// Whether improvement queue item `item` is the queued area of a place
/// with this kind and region: an area (type 2) of that kind whose
/// placement code is the region's (`0x020000RR`).
fn is_area_of(item: &BuildItem, kind: u8, region: u8) -> bool {
    item.building.is_none() && item.design == u16::from(kind) && item.region == Some(region)
}

/// Order 62, action 1 (slot `0x35c`, `0x6ae2a0`): change place `place`'s
/// kind. An open place takes the kind (kind 0 clears its flag and
/// region). A queued place takes it too, and so does its area in the
/// queue (its cost stays the old kind's; when the person asked, the item
/// becomes theirs); kind 0 frees the place and takes the area out of the
/// queue. A built place is refused.
pub fn set_kind(planet: &mut Planet, place: u8, kind: u8, asked: bool) -> bool {
    if kind > 7 || usize::from(place) >= places(planet) {
        return false;
    }
    let z = &mut zones_mut(planet)[usize::from(place)];
    z.asked = asked;
    match z.state {
        OPEN => {
            z.kind = kind;
            if kind == 0 {
                z.asked = false;
                z.region = NO_REGION;
            }
            true
        }
        QUEUED => {
            let (old, region) = (z.kind, z.region);
            z.kind = kind;
            if kind == 0 {
                *z = Zone::default();
            }
            let queue = &mut planet.improvement_queue;
            if let Some(i) = queue.iter().position(|it| is_area_of(it, old, region)) {
                if kind == 0 {
                    queue.remove(i);
                } else {
                    queue[i].design = u16::from(kind);
                    if asked {
                        queue[i].governor = false;
                    }
                }
            }
            true
        }
        BUILT => false,
        _ => true,
    }
}

/// Order 62, action 2 (slot `0x364`, `0x6ae030`): move place `place` to
/// `region`. Refused for an empty or built place, or a place or region
/// past twice the regions. An open place also takes the flag. For a
/// queued place the original looks for its area among the queue's items
/// of type 0 with placement code 1, which an area never is, so the area
/// keeps its region (`docs/original-bugs.md`).
pub fn set_region(planet: &mut Planet, place: u8, region: u8, asked: bool) -> bool {
    let n = places(planet);
    if usize::from(place) >= n || usize::from(region) >= n {
        return false;
    }
    let z = &mut zones_mut(planet)[usize::from(place)];
    if z.kind == 0 || z.state == BUILT {
        return false;
    }
    z.region = region;
    if z.state == OPEN {
        z.asked = asked;
    }
    true
}

/// Order 62, action 3 (slot `0x370`, `0x6ae640`): set place `place`'s
/// state, whatever it is.
pub fn set_state(planet: &mut Planet, place: u8, state: u8) -> bool {
    if usize::from(place) >= places(planet) {
        return false;
    }
    zones_mut(planet)[usize::from(place)].state = state;
    true
}

/// The starting areas as built places (planet slot 210, `0x6adab0`, run
/// once the homeworld's areas are in, `0x4062d0`): for each region, its
/// two general areas in order, from the first place on.
pub fn rebuild(planet: &mut Planet) {
    let built: Vec<Zone> = planet
        .body
        .regions
        .iter()
        .enumerate()
        .flat_map(|(r, region)| {
            region.areas.0[..2].iter().flatten().map(move |k| Zone {
                kind: k.code(),
                asked: false,
                state: BUILT,
                region: r as u8,
            })
        })
        .collect();
    let zones = zones_mut(planet);
    for (z, b) in zones.iter_mut().zip(built) {
        *z = b;
    }
}

/// How many places are planned for region `region` and not yet built
/// (what region slot `0x7c`, `0x6bc6e0`, takes off its two general slots
/// when asked).
pub fn planned_in(zones: &[Zone], region: usize) -> usize {
    zones
        .iter()
        .filter(|z| z.kind != 0 && z.state != BUILT && usize::from(z.region) == region)
        .count()
}

/// The open places the owner asked for, of `kind` (slot `0x380`,
/// `0x6ae880`), by index.
pub fn asked_for(zones: &[Zone], kind: u8) -> Vec<usize> {
    if kind > 7 {
        return Vec::new();
    }
    zones
        .iter()
        .enumerate()
        .filter(|(_, z)| z.asked && z.kind == kind && z.state == OPEN)
        .map(|(i, _)| i)
        .collect()
}

/// Whether the governor may add an area of `kind`, 1 to 7, to the
/// improvement queue (`0x665b60`): any kind while a region has a general
/// slot with nothing built in it or planned for it (planet slot `0x438`,
/// region slot `0x7c`) and fewer areas are built and queued than the
/// planet has places; else only a kind with an open place the owner asked
/// for ([`asked_for`]).
pub fn offered(planet: &Planet, kind: u8) -> bool {
    let areas = |r: &crate::system::Region| r.areas.0[..2].iter().flatten().count();
    let queued = planet
        .improvement_queue
        .iter()
        .filter(|i| i.building.is_none() && i.design != 8)
        .count();
    let stand = |r: &crate::system::Region| {
        let ruins = (0..2).filter(|&s| crate::planet_buildings::ruined(r, s));
        areas(r) - ruins.count()
    };
    let built: usize = planet.body.regions.iter().map(stand).sum();
    let mut regions = planet.body.regions.iter().enumerate();
    let room = regions.any(|(i, r)| areas(r) + planned_in(&planet.zones, i) < 2);
    (room && queued + built < places(planet)) || !asked_for(&planet.zones, kind).is_empty()
}

/// The first place with no kind (slot `0x384`, `0x6ae9f0`).
pub fn free_place(planet: &Planet) -> Option<usize> {
    (0..places(planet)).find(|&i| get(planet, i).kind == 0)
}

/// A finished area of `kind` marks its place built (`0x667200`): for a
/// person's item (`governor` false), first a queued place they asked for
/// of that kind in `region`; then any queued place of that kind, whatever
/// its region. Spaceports have no place.
pub fn mark_built(planet: &mut Planet, kind: u8, governor: bool, region: Option<u8>) {
    if kind == 8 {
        return;
    }
    let n = places(planet);
    let zones = zones_mut(planet);
    if !governor {
        if let Some(z) = zones[..n]
            .iter_mut()
            .find(|z| z.kind == kind && z.state == QUEUED && Some(z.region) == region && z.asked)
        {
            z.state = BUILT;
            return;
        }
    }
    if let Some(z) = zones[..n]
        .iter_mut()
        .find(|z| z.kind == kind && z.state == QUEUED)
    {
        z.state = BUILT;
    }
}

/// An area of `kind` left region `region` (planet slot 213, `0x6adde0`
/// with state 2, from region slot 29): the first place built with that
/// kind for that region is cleared.
pub fn release(planet: &mut Planet, kind: u8, region: usize) {
    if kind > 7 || region >= planet.body.regions.len() {
        return;
    }
    let n = places(planet);
    if let Some(z) = planet
        .zones
        .iter_mut()
        .take(n)
        .find(|z| z.kind == kind && usize::from(z.region) == region && z.state == BUILT)
    {
        *z = Zone::default();
    }
}

/// Takes the items marked to be scrapped out of the planet's queues
/// (`0x6677b0`), an area's place open again.
pub(crate) fn drop_scrapped(p: &mut Planet) {
    p.ship_queue.retain(|i| !i.scrap);
    p.planet_queue.retain(|i| !i.scrap);
    while let Some(k) = p.improvement_queue.iter().position(|i| i.scrap) {
        let item = p.improvement_queue.remove(k);
        unqueue(p, &item);
    }
}

/// An area left the queue unbuilt (`0x667450` from `0x667630` or
/// `0x6675a0` with 2: a person took it out, it could not be built, or
/// the planet left its owner):
/// its place, queued with the item's kind and region and the flag of
/// the item being a person's, goes back to open, keeping its kind and
/// region (slot `0x36c`, `0x6ae580`). A governor's place stays planned
/// but no longer asked for, so it is lost to both the governor and the
/// free places (`docs/original-bugs.md`).
pub fn unqueue(planet: &mut Planet, item: &BuildItem) {
    if item.building.is_some() {
        return;
    }
    let Ok(kind) = u8::try_from(item.design) else {
        return;
    };
    let Some(region) = item.region else {
        return;
    };
    if kind > 7 || usize::from(region) >= planet.body.regions.len() {
        return;
    }
    let n = places(planet);
    let asked = !item.governor;
    if let Some(z) = zones_mut(planet)[..n]
        .iter_mut()
        .find(|z| z.kind == kind && z.region == region && z.state == QUEUED && z.asked == asked)
    {
        z.state = OPEN;
    }
}

/// Where a new area of `kind` goes when it is queued (`0x64b5e0`; the
/// governor's spaceports go straight to `0x6517e0`): with open places
/// the owner asked for of that kind, the best of their regions
/// ([`crate::improvements::pick_place`] with the list; the first such
/// place when none suits, keeping its region), whose place is then
/// queued; otherwise the best region counting planned places, which the
/// first free place is planned and queued for. Returns the region and
/// whether an asked-for place was used (the item is then the person's,
/// entry `+0x20` 0). `None` when there is no region or no free place:
/// nothing is queued.
pub(crate) fn queue_area(
    planet: &mut Planet,
    kind: crate::economy::AreaKind,
    sites: &crate::homeworld::AreaSites,
    placement: &moo3_data::rules::PlacementWeights,
) -> Option<(u8, bool)> {
    let pick = |zones: &[Zone], asked: Option<&[u8]>| {
        crate::improvements::pick_place(
            placement,
            kind,
            &sites.regions,
            sites.spaceports,
            sites.farms_reach,
            zones,
            asked,
        )
    };
    let code = kind.code();
    if code > 7 {
        // Spaceports are never zoned.
        return pick(&planet.zones, None).map(|(r, _)| (r as u8, false));
    }
    let asked = asked_for(&planet.zones, code);
    if asked.is_empty() {
        let (region, _) = pick(&planet.zones, None)?;
        let place = free_place(planet)? as u8;
        set_kind(planet, place, code, false);
        set_region(planet, place, region as u8, false);
        set_state(planet, place, QUEUED);
        return Some((region as u8, false));
    }
    let regions: Vec<u8> = asked.iter().map(|&i| get(planet, i).region).collect();
    let (region, at) = match pick(&planet.zones, Some(&regions)) {
        Some((r, at)) => (Some(r as u8), at.unwrap_or(0)),
        None => (None, 0),
    };
    let place = asked[at];
    set_state(planet, place as u8, QUEUED);
    Some((region.unwrap_or(regions[at]), true))
}

/// The check an area in the improvement queue gets each turn it is
/// reached (`0x64b7a0`; the governor runs the same check over its whole
/// queue first, `0x64ba60`): when its region can no longer take it, it
/// asks for another region (`0x6517e0`), leaving its place as it was.
/// False when there is none: it leaves the queue.
pub(crate) fn recheck(
    item: &mut BuildItem,
    zones: &[Zone],
    sites: &crate::homeworld::AreaSites,
    placement: &moo3_data::rules::PlacementWeights,
) -> bool {
    if item.building.is_some() || item.troop {
        return true;
    }
    let Some(kind) = crate::economy::AreaKind::from_code(i64::from(item.design)) else {
        return true;
    };
    if let Some(r) = item.region {
        if crate::improvements::fits(kind, &sites.regions, r, sites.spaceports, sites.farms_reach) {
            return true;
        }
    }
    match crate::improvements::pick_place(
        placement,
        kind,
        &sites.regions,
        sites.spaceports,
        sites.farms_reach,
        zones,
        None,
    ) {
        Some((r, _)) => {
            item.region = Some(r as u8);
            true
        }
        None => false,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::economy::{AreaKind, Areas};

    pub(crate) fn planet(regions: usize) -> Planet {
        use crate::system::{Body, Region};
        use moo3_core::Fixed;
        let region = Region {
            holder: None,
            terrain: 0,
            ecosystem: 0,
            population: Fixed::ZERO,
            people: None,
            areas: Areas::default(),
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
        };
        Planet {
            migration_targets: 0,
            condemned: Vec::new(),
            ruins: Vec::new(),
            leader: None,
            name: String::new(),
            moves: Default::default(),
            unrest_causes: Vec::new(),
            standing: Default::default(),
            zones: Vec::new(),
            orbit: 3,
            variant: 0,
            body: Body {
                size: regions as u8,
                minerals: 0,
                biodiversity: 0,
                gravity: 0,
                atmosphere: 50,
                temperature: Fixed::ZERO,
                temperature_index: 0,
                look: None,
                terraformed: None,
                destroyed: false,
                regions: vec![region; regions],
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

    fn area(kind: u8, region: u8, governor: bool) -> BuildItem {
        BuildItem {
            design: u16::from(kind),
            count: 1,
            cost: 100,
            min_turns: 2,
            turns: 0,
            progress: 0,
            building: None,
            troop: false,
            governor,
            region: Some(region),
            scrap: false,
        }
    }

    /// `0x665b60`: new areas while a region has a general slot nothing is
    /// built in or planned for, and fewer are built and queued than there
    /// are places; past that only the kinds the owner asked for.
    #[test]
    fn areas_are_offered_while_one_can_be_placed() {
        use crate::economy::AreaKind::{Farm, Mine};
        let mut p = planet(2);
        assert!(offered(&p, 3));
        p.body.regions[0].areas.0 = [Some(Farm), Some(Mine), None];
        p.body.regions[1].areas.0 = [Some(Farm), None, None];
        assert!(offered(&p, 3), "one slot left");
        // A place planned for that slot and left open takes it, though no
        // area is built or queued there.
        let mut lost = p.clone();
        assert!(plan(&mut lost, 3, 7, 1, false));
        assert!(!offered(&lost, 3) && !offered(&lost, 7));
        // The owner's own open places are offered still, their kind only.
        zones_mut(&mut lost)[3].asked = true;
        assert!(offered(&lost, 7) && !offered(&lost, 3));
        // A queued area counts against the places.
        p.improvement_queue.push(area(3, 1, true));
        assert!(!offered(&p, 3));
    }

    #[test]
    fn planning_needs_an_open_place() {
        let mut p = planet(3);
        assert_eq!(places(&p), 6);
        assert!(plan(&mut p, 0, 3, 1, true));
        assert_eq!(
            get(&p, 0),
            Zone {
                kind: 3,
                asked: true,
                state: OPEN,
                region: 1
            }
        );
        assert!(!plan(&mut p, 6, 3, 1, true), "past the places");
        assert!(!plan(&mut p, 1, 8, 1, true), "spaceports are not zoned");
        // The region is checked against the places, not the regions.
        assert!(plan(&mut p, 1, 2, 5, true));
        assert!(set_state(&mut p, 0, QUEUED));
        assert!(!plan(&mut p, 0, 4, 1, true));
        assert_eq!(asked_for(&p.zones, 2), vec![1]);
        assert_eq!(free_place(&p), Some(2));
        assert_eq!(planned_in(&p.zones, 1), 1);
    }

    #[test]
    fn a_new_kind_follows_into_the_queue() {
        let mut p = planet(2);
        assert!(plan(&mut p, 0, 3, 1, false));
        assert!(set_state(&mut p, 0, QUEUED));
        p.improvement_queue.push(area(3, 1, true));
        assert!(set_kind(&mut p, 0, 4, true));
        assert_eq!(p.improvement_queue[0].design, 4);
        assert!(!p.improvement_queue[0].governor, "the person's now");
        assert!(set_kind(&mut p, 0, 0, true));
        assert!(p.improvement_queue.is_empty());
        assert_eq!(get(&p, 0), Zone::default());
    }

    #[test]
    fn a_new_region_does_not_follow_into_the_queue() {
        let mut p = planet(2);
        assert!(plan(&mut p, 0, 3, 1, false));
        assert!(set_state(&mut p, 0, QUEUED));
        p.improvement_queue.push(area(3, 1, true));
        assert!(set_region(&mut p, 0, 0, true));
        assert_eq!(get(&p, 0).region, 0);
        assert!(!get(&p, 0).asked, "a queued place keeps its flag");
        assert_eq!(p.improvement_queue[0].region, Some(1));
        assert!(!set_region(&mut p, 2, 0, true), "nothing planned there");
    }

    #[test]
    fn finishing_and_taking_out() {
        let mut p = planet(2);
        assert!(plan(&mut p, 0, 3, 1, true));
        assert!(set_state(&mut p, 0, QUEUED));
        assert!(plan(&mut p, 1, 3, 0, false));
        assert!(set_state(&mut p, 1, QUEUED));
        // A governor's item takes the first queued place of its kind.
        mark_built(&mut p, 3, true, Some(0));
        assert_eq!(get(&p, 0).state, BUILT);
        assert_eq!(get(&p, 1).state, QUEUED);
        unqueue(&mut p, &area(3, 0, true));
        assert_eq!(
            get(&p, 1),
            Zone {
                kind: 3,
                asked: false,
                state: OPEN,
                region: 0
            }
        );
        assert_eq!(free_place(&p), Some(2), "the place stays taken");
        assert!(asked_for(&p.zones, 3).is_empty());
    }

    #[test]
    fn starting_areas_fill_the_first_places() {
        let mut p = planet(2);
        p.body.regions[0].areas.add(1);
        p.body.regions[0].areas.add(8);
        p.body.regions[1].areas.add(2);
        p.body.regions[1].areas.add(3);
        rebuild(&mut p);
        let kinds: Vec<_> = p
            .zones
            .iter()
            .map(|z| (z.kind, z.region, z.state))
            .collect();
        assert_eq!(
            kinds,
            vec![
                (1, 0, BUILT),
                (2, 1, BUILT),
                (3, 1, BUILT),
                (0, NO_REGION, OPEN)
            ]
        );
        let _ = AreaKind::Farm;
    }
}
