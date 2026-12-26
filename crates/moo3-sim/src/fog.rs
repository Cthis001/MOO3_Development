//! Fog of war (plan 3.10): what each empire knows of the galaxy.
//!
//! The original keeps this on the objects themselves, per empire: each
//! star an exploration level (star `+0x5c` vector, `-1` until explored,
//! then 2), each lane two bit sets (lane `+0x08`: one end explored,
//! `+0x0c`: both), and each planet a scan view per empire (planet `+0x154`
//! vector) at one of four levels. The port keeps the stars and lanes here
//! and the planet scans on each [`Planet`]. See
//! `docs/reverse-engineering/fog-of-war.md`.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x67c900: Marks a system seen or a scout's target.
// - 0x4623a0: Scan strengths by range, and which ships a scan shows.
// - 0x686830: Scan strengths by range, and which ships a scan shows.
// - 0x686950: Scan strengths by range, and which ships a scan shows.
// - 0x6d5480: Scan strengths by range, and which ships a scan shows.

use crate::galaxy::Galaxy;
use crate::system::Planet;
use moo3_core::{EmpireId, StableHash, StarId, StateHasher};

/// How much an empire sees of a planet: the class of its scan view.
#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Scan {
    /// `tPlanetScanNoData` (level `-1`): nothing beyond that it is there.
    #[default]
    None,
    /// `tPlanetScanLvl3Data` (level 2): the planet and its regions, from
    /// exploring its system.
    Surface,
    /// `tPlanetScanLvl4Data` (level 3): what its owner sees.
    Full,
}

impl Scan {
    /// The level the original's view returns (view slot 2).
    pub fn level(self) -> i32 {
        match self {
            Scan::None => -1,
            Scan::Surface => 2,
            Scan::Full => 3,
        }
    }

    fn code(self) -> u8 {
        match self {
            Scan::None => 0,
            Scan::Surface => 1,
            Scan::Full => 2,
        }
    }
}

impl StableHash for Scan {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u8(self.code());
    }
}

/// A planet's scan by `empire` (planet slot 353, `0x6983d0`): `None` until
/// something raised it.
pub fn scan(planet: &Planet, empire: EmpireId) -> Scan {
    planet
        .scans
        .get(empire.0 as usize)
        .copied()
        .unwrap_or_default()
}

/// Raise `empire`'s scan of a planet to at least `to` (planet slots 167 and
/// 169: the view is replaced by a better one, never a worse one). Missing
/// entries before it are filled with `None`, as the original pads its
/// vector.
///
/// Both slots first find the planet's specials for `empire` (planet slot
/// 352, `0x697fd0`): slot 169 always, and slot 167, which exploring
/// reaches only through an empty view. What the newly found ones give is
/// returned, for [`crate::specials::reward`].
pub fn raise(
    planet: &mut Planet,
    empire: EmpireId,
    to: Scan,
    star: StarId,
) -> Vec<crate::specials::Found> {
    let i = empire.0 as usize;
    if planet.scans.len() <= i {
        planet.scans.resize(i + 1, Scan::None);
    }
    let found = if to == Scan::Full || planet.scans[i] == Scan::None {
        crate::specials::discover(planet, empire, star)
    } else {
        Vec::new()
    };
    if planet.scans[i] < to {
        planet.scans[i] = to;
    }
    found
}

/// Which empires have explored each star, and how many ends of each lane
/// each has explored. Bit `n` is empire `n` (the original allows 32).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Fog {
    /// One bit set per star (`Galaxy::stars` order).
    pub explored: Vec<u32>,
    /// Per lane (`Galaxy::lanes` order): empires that explored one end,
    /// and empires that explored both.
    pub lanes: Vec<[u32; 2]>,
    /// The same for off-road links (`Galaxy::offroad` order).
    pub offroad: Vec<[u32; 2]>,
    /// By lane, then by wormhole: the empires whose lane leads only to
    /// their own systems and dead ends (`+0x10`), and those for whom it
    /// does so without meeting another empire (`+0x14`). Kept by
    /// [`crate::frontier::update`]; empty until it first runs.
    pub enclosed: Vec<u32>,
    pub clear: Vec<u32>,
    /// The stars explored since [`crate::frontier::update`] last ran;
    /// empty between steps, so not hashed.
    pub news: Vec<(EmpireId, StarId)>,
    /// What specials found since the game last paid them out give, and to
    /// whom ([`crate::specials::reward`]); empty between steps, so not
    /// hashed.
    pub found: Vec<(EmpireId, crate::specials::Found)>,
}

impl StableHash for Fog {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u64(self.explored.len() as u64);
        for v in &self.explored {
            h.u32(*v);
        }
        for list in [&self.lanes, &self.offroad] {
            h.u64(list.len() as u64);
            for [a, b] in list {
                h.u32(*a);
                h.u32(*b);
            }
        }
        // Games without a mark hash as before.
        for (code, list) in [(0x10, &self.enclosed), (0x14, &self.clear)] {
            if list.iter().any(|&v| v != 0) {
                h.u8(code);
                for v in list {
                    h.u32(*v);
                }
            }
        }
    }
}

fn bit(empire: EmpireId) -> Option<u32> {
    (empire.0 < 32).then(|| 1u32 << empire.0)
}

impl Fog {
    /// Nothing is explored by `empire` any more.
    pub fn forget(&mut self, empire: EmpireId) {
        let Some(b) = bit(empire) else {
            return;
        };
        let lanes = self.lanes.iter_mut().chain(&mut self.offroad).flatten();
        let marks = self.enclosed.iter_mut().chain(&mut self.clear);
        for v in self.explored.iter_mut().chain(lanes).chain(marks) {
            *v &= !b;
        }
        self.found.retain(|f| f.0 != empire);
        self.news.retain(|n| n.0 != empire);
    }

    /// Nothing explored yet.
    pub fn new(galaxy: &Galaxy) -> Self {
        Self {
            explored: vec![0; galaxy.stars.len()],
            lanes: vec![[0; 2]; galaxy.lanes.len()],
            offroad: vec![[0; 2]; galaxy.offroad.len()],
            enclosed: Vec::new(),
            clear: Vec::new(),
            news: Vec::new(),
            found: Vec::new(),
        }
    }

    /// Whether `empire` has explored a star (star slot 51 at 2).
    pub fn is_explored(&self, empire: EmpireId, star: StarId) -> bool {
        let (Some(b), Some(v)) = (bit(empire), self.explored.get(star.0 as usize)) else {
            return false;
        };
        v & b != 0
    }

    /// Whether `empire` knows a lane: it has explored either end (lane
    /// slot 4).
    pub fn knows_lane(&self, empire: EmpireId, lane: usize) -> bool {
        bit(empire).is_some_and(|b| self.lanes.get(lane).is_some_and(|l| l[0] & b != 0))
    }

    /// Whether `empire` has explored both ends of a lane (lane slot 6).
    pub fn knows_whole_lane(&self, empire: EmpireId, lane: usize) -> bool {
        bit(empire).is_some_and(|b| self.lanes.get(lane).is_some_and(|l| l[1] & b != 0))
    }

    /// Explore a system for `empire` (star slot 52, `0x6d7070`): the star
    /// is explored once; each planet there gets at least a surface scan
    /// (planet slot 168, `0x698200`), and each lane from the star counts
    /// one more explored end (lane slots 5 and 7). Returns whether it was
    /// new to the empire.
    pub fn explore(&mut self, galaxy: &mut Galaxy, empire: EmpireId, star: StarId) -> bool {
        let Some(b) = bit(empire) else { return false };
        let Some(v) = self.explored.get_mut(star.0 as usize) else {
            return false;
        };
        if *v & b != 0 {
            return false;
        }
        *v |= b;
        self.news.push((empire, star));
        if let Some(Some(system)) = galaxy.systems.get_mut(star.0 as usize) {
            for p in &mut system.planets {
                for e in raise(p, empire, Scan::Surface, star) {
                    self.found.push((empire, e));
                }
            }
        }
        for (lanes, known) in [
            (&galaxy.lanes, &mut self.lanes),
            (&galaxy.offroad, &mut self.offroad),
        ] {
            for (lane, k) in lanes.iter().zip(known.iter_mut()) {
                if lane.from == star || lane.to == star {
                    if k[0] & b == 0 {
                        k[0] |= b;
                    } else {
                        k[1] |= b;
                    }
                }
            }
        }
        true
    }

    /// Two empires share what they explored (`0x403f80` with 1, an
    /// intelligence agreement's turn): each star only one of them has
    /// explored is explored by the other, with no report.
    pub fn share(&mut self, galaxy: &mut Galaxy, a: EmpireId, b: EmpireId) {
        for s in 0..self.explored.len() {
            let star = StarId(s as u32);
            match (self.is_explored(a, star), self.is_explored(b, star)) {
                (false, true) => self.explore(galaxy, a, star),
                (true, false) => self.explore(galaxy, b, star),
                _ => false,
            };
        }
    }

    /// Owners see their planets in full and have explored their systems
    /// (what a planet does when it changes hands, around `0x69d8b8`), and
    /// so has whoever holds a region, an outpost's too, which leaves its
    /// planet unowned (`0x6bcb82`, where a region changes hands; the
    /// star's list of who is there does the same, `0x6d786c`). Returns the
    /// owners and the systems new to them.
    pub fn claim_owned(&mut self, galaxy: &mut Galaxy) -> Vec<(EmpireId, StarId)> {
        let mut claims = Vec::new();
        for (i, system) in galaxy.systems.iter_mut().enumerate() {
            let Some(system) = system else { continue };
            for p in &mut system.planets {
                if let Some(owner) = p.owner {
                    if scan(p, owner) < Scan::Full {
                        claims.push((owner, StarId(i as u32)));
                        for e in raise(p, owner, Scan::Full, StarId(i as u32)) {
                            self.found.push((owner, e));
                        }
                    }
                }
                for holder in p.body.regions.iter().filter_map(|r| r.holder) {
                    claims.push((holder, StarId(i as u32)));
                }
            }
        }
        claims.retain(|&(owner, star)| self.explore(galaxy, owner, star));
        claims
    }

    /// The end-of-turn star pass (star slot 62, `0x6d4bf0`, run for every
    /// star by `0x403a10`): a task force in a system explores it for its
    /// owner, with the flag that tells it (returned: the owners and the
    /// systems new to them).
    pub fn explore_with_task_forces(
        &mut self,
        galaxy: &mut Galaxy,
        fleets: &crate::fleet::Fleets,
    ) -> Vec<(EmpireId, StarId)> {
        let present: Vec<(EmpireId, StarId)> = fleets
            .task_forces
            .iter()
            // Not one just out of a lost battle (`+0x2c`, `0x6d4d0c`).
            .filter(|t| t.active() && t.travel.is_none() && !t.blocked)
            .map(|t| (t.owner, t.star))
            .collect();
        let mut new = Vec::new();
        for (owner, star) in present {
            if self.explore(galaxy, owner, star) {
                new.push((owner, star));
            }
        }
        new
    }
}

/// What an empire may read of a planet through its scan view (the view
/// classes override the planet's reads; see `fog-of-war.md`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlanetView<'a> {
    pub scan: Scan,
    /// Shown at every level (view slots 3 to 7).
    pub orbit: u8,
    pub year: moo3_core::Fixed,
    /// From a surface scan up (view slots 8 to 13 and 16; an empty view
    /// answers `-1`).
    pub surface: Option<Surface>,
    /// Only at level 3 (view slots 14, 15 and 20 to 23; empty and surface
    /// views answer `-1`).
    pub full: Option<Full<'a>>,
}

/// A planet as a surface scan shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    pub size: u8,
    pub owner: Option<EmpireId>,
    pub minerals: u8,
    pub biodiversity: u8,
    pub gravity: u8,
    /// The planet type comes from these two (view slot 10, `PlanetType`).
    pub atmosphere: u8,
    pub temperature_index: u8,
    pub regions: Vec<SurfaceRegion>,
}

/// A region as a surface scan shows it (the region views are not traced
/// yet; the port shows only what the map draws from).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceRegion {
    pub terrain: u8,
    pub ecosystem: i8,
}

/// What only a level 3 scan shows: the exact climate figures and the
/// colony.
#[derive(Debug, Clone, PartialEq)]
pub struct Full<'a> {
    pub temperature: moo3_core::Fixed,
    pub planet: &'a Planet,
}

/// `empire`'s view of a planet (planet slot 353, then the view's reads).
pub fn view(planet: &Planet, empire: EmpireId) -> PlanetView<'_> {
    let s = scan(planet, empire);
    let b = &planet.body;
    PlanetView {
        scan: s,
        orbit: planet.orbit,
        year: planet.year,
        surface: (s >= Scan::Surface).then(|| Surface {
            size: b.size,
            owner: planet.owner,
            minerals: b.minerals,
            biodiversity: b.biodiversity,
            gravity: b.gravity,
            atmosphere: b.atmosphere,
            temperature_index: b.temperature_index,
            regions: b
                .regions
                .iter()
                .map(|r| SurfaceRegion {
                    terrain: r.terrain,
                    ecosystem: r.ecosystem,
                })
                .collect(),
        }),
        full: (s >= Scan::Full).then_some(Full {
            temperature: b.temperature,
            planet,
        }),
    }
}
