//! Star lanes (plan item 3.1), a port of the original's
//! `0x40dca0` and its lane check `0x40ab60`; see
//! `docs/reverse-engineering/galaxy-generation.md` ("Star lanes").
//!
//! Lanes grow outward from the star nearest the centre: each round, every
//! star reached last round tries to link to its nearest neighbours, with a
//! chance that falls as the stars gain lanes. Stars left without lanes get
//! a second chance with a longer reach.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x6d3ec0: Route search with the empire's own limits.

use moo3_core::{Fixed, GameRng, StableHash, StarId, StateHasher};
use moo3_data::rules::galaxy::{GalaxyConfiguration, OffroadLanes};

use crate::galaxy::{Star, StarKind};

/// The original's `Starlane_Descript`, `Chance_Descript` and `Distances`
/// (5th value) from a star-lane preset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneConfig {
    pub max_lanes_per_star: u32,
    pub max_distance: i64,
    /// Lanes are tried to this many nearest stars.
    pub nearest_stars: u32,
    pub die_size: i64,
    pub base_chance: i64,
    pub deduction_per_lane: i64,
    /// A lane may not pass within this distance (per axis) of another star.
    pub min_lane_separation: i64,
    /// Same, around black holes (the shape row's second `Specials` value,
    /// 4 in the shipped data; 0 turns the check off).
    pub black_hole_clearance: i64,
    /// The game's varied-lanes setting: gives each lane a random level.
    pub varied: bool,
}

impl Default for LaneConfig {
    /// The original's "Medium Star Lanes, Few".
    fn default() -> Self {
        Self {
            max_lanes_per_star: 3,
            max_distance: 60,
            nearest_stars: 4,
            die_size: 200,
            base_chance: 150,
            deduction_per_lane: 40,
            min_lane_separation: 6,
            black_hole_clearance: 0,
            varied: false,
        }
    }
}

impl LaneConfig {
    /// From one of the original's star-lane rows (`H` to `N`). `None` when
    /// the row has no lane settings.
    pub fn from_original(row: &GalaxyConfiguration) -> Option<Self> {
        let lanes = row.lanes?;
        let chance = row.lane_chance?;
        Some(Self {
            max_lanes_per_star: u32::try_from(lanes.max_lanes_per_star.clamp(0, 255)).ok()?,
            max_distance: lanes.max_distance.max(0),
            nearest_stars: u32::try_from(chance.nearest_stars.max(0)).ok()?,
            die_size: chance.die_size.max(0),
            base_chance: chance.base_chance,
            deduction_per_lane: chance.deduction_per_lane,
            min_lane_separation: row.distances.min_lane_separation.unwrap_or(0).max(0),
            black_hole_clearance: 0,
            varied: false,
        })
    }
}

/// A lane between two stars. Lanes are two-way; `from` is the star that
/// made it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Lane {
    pub from: StarId,
    pub to: StarId,
    /// Rolled in `0..5` per lane when the game's varied-lanes setting is
    /// on (`0x40e880`), else 0. What it changes is not mapped yet.
    pub level: u8,
}

impl StableHash for Lane {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.value(&self.from);
        h.value(&self.to);
        h.u8(self.level);
    }
}

type Segment = [Fixed; 4];

/// `0x745170`: do two segments cross? Bounding boxes must overlap
/// strictly, then the lines' meeting point must lie in both boxes. Like the
/// original this counts two segments meeting at a shared end as crossing
/// when their boxes overlap, and treats parallel lines as meeting at x = 0.
fn crosses(a: Segment, b: Segment) -> bool {
    let bbox = |s: Segment| {
        (
            s[0].min(s[2]),
            s[1].min(s[3]),
            s[0].max(s[2]),
            s[1].max(s[3]),
        )
    };
    let (ax0, ay0, ax1, ay1) = bbox(a);
    let (bx0, by0, bx1, by1) = bbox(b);
    if !(ax0 < bx1 && ay0 < by1 && ax1 > bx0 && ay1 > by0) {
        return false;
    }
    let z = Fixed::ZERO;
    let slope = |s: Segment| {
        let dx = s[2] - s[0];
        if dx != z {
            (s[3] - s[1]).checked_div(dx).unwrap_or(z)
        } else {
            z
        }
    };
    let (ma, mb) = (slope(a), slope(b));
    let ca = a[1] - ma * a[0];
    let cb = b[1] - mb * b[0];
    let x = if a[2] - a[0] == z {
        a[0]
    } else if b[2] - b[0] == z {
        b[0]
    } else if ma - mb != z {
        (cb - ca).checked_div(ma - mb).unwrap_or(z)
    } else {
        z
    };
    let y = if a[3] - a[1] == z {
        a[1]
    } else if b[3] - b[1] == z {
        b[1]
    } else if ma != z {
        ma * x + ca
    } else {
        mb * x + cb
    };
    !(x < ax0 || x > ax1 || y < ay0 || y > ay1 || x < bx0 || x > bx1 || y < by0 || y > by1)
}

/// Does the segment pass through the square of half-size `r` around `p`
/// (tested along the square's two diagonals, as the original does)?
fn near(seg: Segment, p: (Fixed, Fixed), r: i64) -> bool {
    let r = Fixed::from_int(r);
    let (x, y) = p;
    crosses(seg, [x - r, y - r, x + r, y + r]) || crosses(seg, [x - r, y + r, x + r, y - r])
}

struct Net<'a> {
    stars: &'a [Star],
    config: &'a LaneConfig,
    /// Lanes each star made, and lanes made to it.
    outgoing: Vec<Vec<usize>>,
    incoming: Vec<Vec<usize>>,
    lanes: Vec<Lane>,
}

impl Net<'_> {
    fn count(&self, i: usize) -> usize {
        self.outgoing[i].len() + self.incoming[i].len()
    }

    fn special(&self, i: usize) -> bool {
        self.stars[i].kind != StarKind::Normal
    }

    fn xy(&self, i: usize) -> (Fixed, Fixed) {
        let p = self.stars[i].position;
        (p.x, p.y)
    }

    /// `0x40b890`: stars closer than `reach` (in 3D, height included),
    /// nearest first.
    fn neighbours(&self, i: usize, reach: i64) -> Vec<usize> {
        let s = &self.stars[i];
        let reach = Fixed::from_int(reach);
        let reach2 = reach * reach;
        let mut v: Vec<(Fixed, usize)> = self
            .stars
            .iter()
            .enumerate()
            .filter(|&(j, _)| j != i)
            .filter_map(|(j, t)| {
                let dz = s.height - t.height;
                let d2 = s.position.distance_squared(t.position) + dz * dz;
                (d2 < reach2).then_some((d2, j))
            })
            .collect();
        v.sort();
        v.into_iter().map(|(_, j)| j).collect()
    }

    fn linked(&self, a: usize, b: usize) -> bool {
        self.incoming[a].contains(&b) || self.outgoing[a].contains(&b)
    }

    /// `0x40ab60`: may a lane run from `a` to `b`?
    fn allowed(&self, a: usize, b: usize) -> bool {
        let (ax, ay) = self.xy(a);
        let (bx, by) = self.xy(b);
        let seg = [ax, ay, bx, by];
        for k in 0..self.stars.len() {
            if k == a || k == b {
                continue;
            }
            for (slot, &t) in self.outgoing[k].iter().enumerate() {
                // The original skips by lane slot number, not by star: a
                // quirk kept for fidelity.
                if slot == a || slot == b {
                    continue;
                }
                let (kx, ky) = self.xy(k);
                let (tx, ty) = self.xy(t);
                if crosses(seg, [kx, ky, tx, ty]) {
                    return false;
                }
            }
            let sep = self.config.min_lane_separation;
            if sep > 0 && near(seg, self.xy(k), sep) {
                return false;
            }
        }
        let clearance = self.config.black_hole_clearance;
        !self
            .stars
            .iter()
            .enumerate()
            .filter(|(_, s)| s.kind == StarKind::BlackHole)
            .any(|(k, _)| near(seg, self.xy(k), clearance))
    }

    fn link(&mut self, a: usize, b: usize) {
        self.outgoing[a].push(b);
        self.incoming[b].push(a);
        self.lanes.push(Lane {
            from: self.stars[a].id,
            to: self.stars[b].id,
            level: 0,
        });
    }
}

/// Lay lanes over a galaxy's stars (nearest-the-centre first, as
/// [`Galaxy::generate`](crate::Galaxy::generate) orders them).
pub fn place(stars: &[Star], config: &LaneConfig, rng: &mut GameRng) -> Vec<Lane> {
    let n = stars.len();
    let mut net = Net {
        stars,
        config,
        outgoing: vec![Vec::new(); n],
        incoming: vec![Vec::new(); n],
        lanes: Vec::new(),
    };
    if n == 0 || net.special(0) {
        return net.lanes;
    }
    let base = config.clone();
    let (mut max_lanes, mut reach, mut nearest) = (
        base.max_lanes_per_star as usize,
        base.max_distance,
        base.nearest_stars as usize,
    );
    let mut current = vec![0usize];
    let mut next = Vec::new();
    let mut retries = 0;
    loop {
        for &s in &current {
            if net.special(s) || net.count(s) >= max_lanes {
                continue;
            }
            for &t in net.neighbours(s, reach).iter().take(nearest) {
                if net.count(s) >= max_lanes {
                    break;
                }
                if net.special(t) || net.count(t) >= max_lanes {
                    continue;
                }
                let busiest = net.count(s).max(net.count(t)) as i64;
                let chance = base.base_chance - busiest * base.deduction_per_lane;
                if chance <= 0 || rng.range_i64(0, base.die_size) >= chance {
                    continue;
                }
                if !net.linked(s, t) && net.allowed(s, t) {
                    net.link(s, t);
                    next.push(t);
                }
            }
        }
        current.clear();
        if !next.is_empty() {
            // Progress: back to the preset's settings for the next round.
            max_lanes = base.max_lanes_per_star as usize;
            reach = base.max_distance;
            nearest = base.nearest_stars as usize;
            std::mem::swap(&mut current, &mut next);
            continue;
        }
        retries += 1;
        if retries > 200 {
            break;
        }
        // Stars left without lanes try to join a star that has some.
        let mut normal = 0;
        let mut orphans = 0;
        for z in 0..n {
            if net.special(z) {
                continue;
            }
            normal += 1;
            if net.count(z) != 0 {
                continue;
            }
            orphans += 1;
            for t in net.neighbours(z, reach) {
                if !current.is_empty() {
                    break;
                }
                if net.special(t) {
                    continue;
                }
                let has = net.count(t) > 0;
                if rng.range_i64(0, 5) < 2 && has && net.allowed(z, t) {
                    net.link(z, t);
                    current.push(z);
                }
            }
        }
        if orphans == 0 {
            break;
        }
        if current.is_empty() {
            reach += 15;
        }
        if orphans == normal {
            // Not even the centre has a lane yet: reach further.
            nearest += 1;
            reach += 5;
            current.push(0);
        }
    }
    if config.varied {
        // 0x40e880 walks each star's own lanes in star order.
        let mut order: Vec<usize> = (0..net.lanes.len()).collect();
        order.sort_by_key(|&i| net.lanes[i].from);
        for i in order {
            net.lanes[i].level = rng.range_i64(0, 5) as u8;
        }
    }
    net.lanes
}

/// `0x410190`: off-road links, extra short hops for ships that leave the
/// lanes, added after the lanes. Three passes, each counting a star's lanes
/// and links (as they stood when the pass reached it) against its limit:
///
/// 1. every star links to its nearest neighbours within the short range;
/// 2. every star links to its neighbours within the medium range, farthest
///    first;
/// 3. stars farther from the centre star than the long range link to their
///    neighbours within it, farthest first, each with a 1-in-3 chance.
///
/// Black holes and neutron stars get none, and no two stars get a second
/// link. In the original, pass 2 records the wrong star as the link's
/// start (the loop counter of pass 1); this port records the right one.
pub fn place_offroad(
    stars: &[Star],
    lanes: &[Lane],
    config: &OffroadLanes,
    rng: &mut GameRng,
) -> Vec<Lane> {
    let n = stars.len();
    let lane_config = LaneConfig::default();
    let mut net = Net {
        stars,
        config: &lane_config,
        outgoing: vec![Vec::new(); n],
        incoming: vec![Vec::new(); n],
        lanes: Vec::new(),
    };
    for l in lanes {
        let (a, b) = (l.from.0 as usize, l.to.0 as usize);
        net.outgoing[a].push(b);
        net.incoming[b].push(a);
    }
    let limit = |v: i64| usize::try_from(v.max(0)).unwrap_or(0);
    let try_link = |net: &mut Net, s: usize, t: usize| {
        if !net.special(s) && !net.linked(s, t) && !net.special(t) {
            net.link(s, t);
        }
    };
    for s in 0..n {
        let have = net.count(s);
        let near = net.neighbours(s, config.short_distance);
        let max = limit(config.short_max_per_star);
        for &t in near.iter().take(max.saturating_sub(have)) {
            try_link(&mut net, s, t);
        }
    }
    for s in 0..n {
        let have = net.count(s);
        let near = net.neighbours(s, config.medium_distance);
        let max = limit(config.medium_max_per_star);
        for &t in near.iter().rev().take(max.saturating_sub(have)) {
            try_link(&mut net, s, t);
        }
    }
    if n > 0 {
        let long = Fixed::from_int(config.long_distance);
        let max = limit(config.long_max_per_star);
        let far: Vec<usize> = (1..n)
            .filter(|&j| {
                let dz = stars[0].height - stars[j].height;
                stars[0].position.distance_squared(stars[j].position) + dz * dz > long * long
            })
            .collect();
        for s in far {
            let have = net.count(s);
            let near = net.neighbours(s, config.long_distance);
            for &t in near.iter().rev().take(max.saturating_sub(have)) {
                if rng.range_i64(0, 3) == 0 {
                    try_link(&mut net, s, t);
                }
            }
        }
    }
    net.lanes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fx(v: i64) -> Fixed {
        Fixed::from_int(v)
    }

    #[test]
    fn crossing_segments() {
        assert!(crosses(
            [fx(0), fx(0), fx(10), fx(10)],
            [fx(0), fx(10), fx(10), fx(0)]
        ));
        assert!(!crosses(
            [fx(0), fx(0), fx(10), fx(10)],
            [fx(20), fx(0), fx(30), fx(10)]
        ));
        // Vertical against horizontal.
        assert!(crosses(
            [fx(5), fx(0), fx(5), fx(10)],
            [fx(0), fx(5), fx(10), fx(5)]
        ));
        // Boxes that only touch do not count.
        assert!(!crosses(
            [fx(0), fx(0), fx(5), fx(5)],
            [fx(5), fx(5), fx(10), fx(0)]
        ));
    }
}
