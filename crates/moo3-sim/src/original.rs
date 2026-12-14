//! A game from one of the original's saves (plan 7.5, stage 5 of
//! `docs/design/save-import.md`): what `moo3_data::gam` reads, turned
//! into the port's state.
//!
//! This part builds the map: the stars with their positions, kinds,
//! names and classes, the lanes, off-road links and wormholes, and each
//! star's planets and moons with their regions. Who holds what comes
//! later.

use moo3_core::{Fixed, StarId, Vec2};
use moo3_data::gam::galaxy as gam;

use crate::economy::{AreaKind, Areas, Ledger};
use crate::galaxy::{Galaxy, Star, StarKind, Wormhole};
use crate::lanes::Lane;
use crate::modifiers::Tag;
use crate::system::{Body, Planet, Region, StarInfo, StarSystem};

/// A tag as the save keeps it: 8 bytes, last letter first.
pub fn tag(v: u64) -> Tag {
    let mut b = v.to_be_bytes();
    b.reverse();
    Tag(b)
}

fn fixed(raw: i64) -> Fixed {
    Fixed::from_raw(raw)
}

/// A region (`0x6104b0`): terrain at `+0x28`, the ecosystem at `+0x2c`,
/// unrest at `+0x1c` and `+0x20`, buildings (the units at `+0x5c`) and
/// the economic activities in their slots. Population waits for the
/// colonies.
fn region(r: &gam::Region) -> Region {
    let mut areas = Areas::default();
    let mut area_buildings: [Vec<Tag>; 3] = Default::default();
    for (i, a) in r.activities.iter().enumerate() {
        if let Some(a) = a {
            areas.0[i] = AreaKind::from_code(i64::from(a.kind));
            area_buildings[i] = a.units.iter().map(|u| tag(u.tag)).collect();
        }
    }
    Region {
        terrain: r.field_28,
        // A 4-byte number, -2 to 2.
        ecosystem: (r.field_2c[0] as i32).clamp(-2, 2) as i8,
        population: Fixed::ZERO,
        areas,
        unrest: fixed(r.field_20),
        unrest_state: r.field_18[2],
        buildings: r.units.iter().map(|u| tag(u.tag)).collect(),
        area_buildings,
        labourers: Default::default(),
    }
}

/// Whether a terraformed climate differs from the planet's own.
fn terraformed(b: &gam::Body) -> Option<[Fixed; 2]> {
    let own = [
        Fixed::from_int(i64::from(b.field_18[1])),
        Fixed::from_int(i64::from(b.field_18[2])),
    ];
    let now = [fixed(b.field_20[0]), fixed(b.field_20[1])];
    (now != own).then_some(now)
}

/// What planets and moons share (`0x609340`, the body at planet
/// `+0x60`): the temperature index (`+0x79`), atmosphere (`+0x7a`), the
/// terraformed climate (`+0x80`, `+0x88`), minerals (`+0x90`), gravity
/// (`+0x94`) and biodiversity (`+0x98`). The size is the number of
/// regions. The save has no temperature in kelvin, so it is the one the
/// index stands for.
fn body(b: &gam::Body, regions: Vec<Region>) -> Body {
    let index = i64::from(b.field_18[1]);
    Body {
        size: regions.len().clamp(1, 12) as u8,
        minerals: b.field_30[0].min(4),
        biodiversity: b.field_30[2].min(4),
        gravity: b.field_30[1].min(4),
        atmosphere: b.field_18[2],
        temperature: crate::system::kelvin_for_index(index),
        temperature_index: b.field_18[1],
        terraformed: terraformed(b),
        regions,
    }
}

/// A moon: its body, then each region's terrain and ecosystem
/// (`0x607760`).
fn moon(m: &gam::Moon) -> Body {
    let regions = m
        .field_a4
        .iter()
        .map(|&(terrain, eco)| Region {
            terrain,
            ecosystem: (eco as i32).clamp(-2, 2) as i8,
            population: Fixed::ZERO,
            areas: Areas::default(),
            unrest: Fixed::ZERO,
            unrest_state: 0,
            buildings: Vec::new(),
            area_buildings: Default::default(),
            labourers: Default::default(),
        })
        .collect();
    body(&m.body, regions)
}

fn planet(p: &gam::Planet) -> Planet {
    Planet {
        // `+0x6d`: the planet's orbit (a moon has its planet's orbit at
        // `+0x6c` and its own slot here).
        orbit: p.body.field_0c[1],
        variant: p.body.field_3c,
        body: body(&p.body, p.regions.iter().map(region).collect()),
        year: fixed(p.body.field_10),
        moons: p.moons.iter().map(moon).collect(),
        owner: None,
        economy: Ledger::default(),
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
    }
}

/// A star's class and figures (`+0x80` temperature, `+0x88` luminosity,
/// `+0x90` mass, `+0x98` radius, `+0xa0` age, `+0x55` the first orbit).
/// The save keeps the spectral letter without its subclass.
fn system(s: &gam::Star) -> StarSystem {
    StarSystem {
        star: StarInfo {
            luminosity_class: s.class[0].clone(),
            spectral: s.class[1].clone(),
            temperature: i64::from(s.field_80),
            luminosity: fixed(s.field_88[0]),
            mass: fixed(s.field_88[1]),
            radius: fixed(s.field_88[2]),
            first_orbit: s.field_54[1],
            age: i64::from(s.field_a0),
        },
        planets: s.planets.iter().map(planet).collect(),
    }
}

/// The map from the galaxy section. Stars keep the save's order, which is
/// their id. Each lane is listed under one of its stars (taken once if
/// under both); `L` lanes become
/// lanes, `O` off-road links and `H` wormholes (their byte is the
/// length, 4 to 8 in the samples; whether one is two-way is not traced). The save's lane levels are not traced, so every lane is
/// level 0. `orion` is the New Orions' star, from the players section.
pub fn galaxy(g: &gam::Galaxy, orion: Option<StarId>) -> Galaxy {
    let mut out = Galaxy {
        orion,
        ..Galaxy::default()
    };
    let mut seen = std::collections::BTreeSet::new();
    for (i, s) in g.stars.iter().enumerate() {
        let id = StarId(i as u32);
        out.stars.push(Star {
            id,
            position: Vec2 {
                x: fixed(s.position[0]),
                y: fixed(s.position[1]),
            },
            height: fixed(s.position[2]),
            kind: match s.kind {
                'B' => StarKind::BlackHole,
                'N' => StarKind::NeutronStar,
                _ => StarKind::Normal,
            },
        });
        out.names.push(s.name.clone());
        out.systems.push((s.kind == 'S').then(|| system(s)));
        for l in s.lanes.iter().flatten() {
            // A lane listed under both its stars is taken once.
            let key = (l.kind, l.ends.0.min(l.ends.1), l.ends.0.max(l.ends.1));
            if !seen.insert(key) {
                continue;
            }
            let (from, to) = (StarId(u32::from(l.ends.0)), StarId(u32::from(l.ends.1)));
            match l.kind {
                'H' => out.wormholes.push(Wormhole {
                    a: from,
                    b: to,
                    // Where the save keeps it is not traced.
                    two_way: false,
                    length: l.field_28.unwrap_or(0),
                }),
                'O' => out.offroad.push(Lane { from, to, level: 0 }),
                _ => out.lanes.push(Lane { from, to, level: 0 }),
            }
        }
    }
    out
}

/// The New Orions' star: the first system of the empire in slot 0.
pub fn new_orions_star(players: &[moo3_data::gam::players::Player]) -> Option<StarId> {
    let p = players.iter().find(|p| p.slot == 0)?;
    p.empire
        .sectors
        .iter()
        .flat_map(|(_, s)| &s.systems)
        .map(|&(_, star, _)| StarId(u32::from(star)))
        .next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_reads_first_letter_first() {
        assert_eq!(tag(u64::from_be_bytes(*b"taeSepmI")), Tag::new("ImpeSeat"));
    }
}
