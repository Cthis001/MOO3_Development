//! How a computer empire orders ships and troops: the military ministry's
//! build step (`0x6297a0`, `0x62a360`). See `docs/reverse-engineering/ai.md`,
//! "Ordering ships and troops".

use moo3_core::{Fixed, GameRng};
use moo3_data::rules::fleet::MilitaryBuild;

use crate::fleet::{Design, HullKind};

/// Ship missions (`MissionShips` columns, design `+0x48`).
pub mod mission {
    pub const LRSS: u32 = 0;
    pub const PLANET_DESTROYER: u32 = 2;
    /// The last of the seven warship missions is 6 (`Recon`).
    pub const WARSHIPS: u32 = 7;
    pub const TRANSPORT: u32 = 7;
    pub const COLONY: u32 = 8;
    /// Counters run over missions 0 to 9.
    pub const COUNT: usize = 10;
}

/// What the draw can pick (`0x62a360`'s keys 0, 1, 2 and 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Colony,
    Transport,
    Military,
    Grunts,
}

/// One thing the empire orders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    /// A ship of the empire's design at this index.
    Ship(u16),
    /// A ground unit of this type.
    Troop(usize),
}

/// The empire's ships and troops as the build step counts them (empire
/// `+0x3c8` to `+0x550`, cleared by slot 111, counted by slot 112 and as
/// items are picked).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Counts {
    /// Ships not in a task force (the reserve), by mission.
    pub reserve: [i64; mission::COUNT],
    /// Ships picked this turn, by mission (`+0x518`).
    pub queued: [i64; mission::COUNT],
    /// Ships in task forces, by mission (`+0x540`).
    pub deployed: [i64; mission::COUNT],
    /// Ground units in the empire's pool, by type, and those picked this
    /// turn (`+0x400`, `+0x42c`, `+0x458`).
    pub troops: [i64; crate::ground::unit::COUNT],
    /// Ground units other empires stand against: one more than the
    /// empires it has met without a treaty or is at war with.
    pub fronts: i64,
    /// Ground units its task forces can carry (empire slot `0x78`).
    pub transport_capacity: i64,
    /// The New Orions: they order no colony ships or transports
    /// (`0x62ca00` and `0x62cc60` return 0 for them), only warships and
    /// ground units.
    pub new_orions: bool,
}

impl Counts {
    fn warships(a: &[i64; mission::COUNT]) -> i64 {
        a[..mission::WARSHIPS as usize].iter().sum()
    }
    fn troop_total(&self) -> i64 {
        self.troops.iter().sum()
    }
}

/// The urgency of filling a reserve at `ratio` of its wanted size
/// (`0x686660`): the table row for the first of 10%, 20%, ... 100%, 120%,
/// 150% it is under, else the last.
pub fn urgency(b: &MilitaryBuild, ratio: Fixed) -> i64 {
    const AT: [i64; 12] = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 120, 150];
    let pct = ratio * Fixed::from_int(100);
    let i = AT
        .iter()
        .position(|&a| pct < Fixed::from_int(a))
        .unwrap_or(AT.len());
    b.urgency[i]
}

fn share(have: i64, of: i64) -> Fixed {
    if of == 0 {
        Fixed::from_int(9999)
    } else {
        Fixed::from_int(have)
            .checked_div(Fixed::from_int(of))
            .unwrap_or(Fixed::ZERO)
    }
}

/// The draw's weight of each category (`0x62ce00`, `0x62ca00`,
/// `0x62cc60`, `0x62cad0`); `level` is the empire's war footing (empire
/// `+0x14c`, 0 to 4). Weights at 0 or below are left out.
pub fn weights(b: &MilitaryBuild, c: &Counts, level: usize) -> Vec<(Category, i64)> {
    let hundred = |u: i64, m: Fixed| (Fixed::from_int(u * 100) * m).round();
    let mut out = Vec::new();
    // Grunts: 40 units for each front.
    let grunts = hundred(
        urgency(b, share(c.troop_total(), c.fronts * 40)),
        b.balance[3],
    );
    if grunts > 0 {
        out.push((Category::Grunts, grunts));
    }
    // Colony ships: up to 11 of them, wherever they are.
    let colony = mission::COLONY as usize;
    let have = c.reserve[colony] + c.queued[colony] + c.deployed[colony];
    let w = hundred(11 - have, b.balance[1]).max(0);
    if w > 0 && !c.new_orions {
        out.push((Category::Colony, w));
    }
    // Transports: room for four fifths of the troops.
    let need = (Fixed::from_int(c.troop_total() * 4).div_int(5)).max(Fixed::ONE);
    let r = Fixed::from_int(c.transport_capacity)
        .checked_div(need)
        .unwrap_or(Fixed::ZERO);
    let mut u = if r < Fixed::ONE { urgency(b, r) } else { 0 };
    if u > 1 {
        u -= 1;
    }
    let w = hundred(u, b.balance[2]);
    if w > 0 && !c.new_orions {
        out.push((Category::Transport, w));
    }
    // Warships: the reserve against the deployed ships.
    let pct = b.reserve_size.get(level).copied().unwrap_or(Fixed::ZERO);
    let want =
        crate::projects::ceil(Fixed::from_int(Counts::warships(&c.deployed)) * pct.div_int(100));
    let have = Counts::warships(&c.reserve) + Counts::warships(&c.queued);
    let u = urgency(b, share(have, want)).max(level as i64 + 2);
    let w = hundred(u, b.balance[0]) * 2;
    if w > 0 {
        out.push((Category::Military, w));
    }
    out
}

/// The hull sizes the empire tries for a mission (`0x62b550`), from the
/// largest it can build: 0, 3, 4 the upper third; 1, 5, 6 the upper half;
/// 2 the largest; 7 (transports) a quarter to a half. `None` for others.
pub fn hull_range(m: u32, max: i64) -> Option<(i64, i64)> {
    let ceil = |n: i64, d: i64| crate::projects::ceil(Fixed::from_int(n).div_int(d));
    match m {
        0 | 3 | 4 => Some((ceil(2 * max, 3) + 1, max)),
        1 | 5 | 6 => Some((ceil(max, 2), max)),
        2 => Some((max, max)),
        7 => Some((ceil(max, 4), ceil(max, 2))),
        _ => None,
    }
}

/// The design of `mission` and `kind` nearest `size` (empire slot
/// `0x3f4`, `0x67d1c0`), last first: one of that size at once, else the
/// largest smaller, else the smallest larger.
pub fn design_near(designs: &[Design], m: u32, kind: HullKind, size: i64) -> Option<u16> {
    let mut best: Option<(usize, i64)> = None;
    for (i, d) in designs.iter().enumerate().rev() {
        if d.deleted || d.obsolete || d.mission != m || d.kind != kind {
            continue;
        }
        let s = d.hull_size;
        if size < 1 || s == size {
            return u16::try_from(i).ok();
        }
        let take = match best {
            None => true,
            Some((_, b)) if s < size => s > b || b > size,
            Some((_, b)) => b > size && b > s,
        };
        if take {
            best = Some((i, s));
        }
    }
    best.and_then(|(i, _)| u16::try_from(i).ok())
}

/// A starship design for `mission` (`0x62b400`): a hull size drawn evenly
/// from [`hull_range`], then [`design_near`]. Missions without a range
/// (colony ships) take any size: the last such design.
pub fn pick_design(designs: &[Design], m: u32, max_hull: i64, rng: &mut GameRng) -> Option<u16> {
    let size = match hull_range(m, max_hull) {
        Some((lo, hi)) => {
            let sizes: Vec<(i64, i64)> = (lo..=hi).map(|s| (s, 1)).collect();
            crate::ground::weighted_pick(&sizes, floor(), rng).unwrap_or(-1)
        }
        None => -1,
    };
    design_near(designs, m, HullKind::Star, size)
}

fn floor() -> Fixed {
    Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO)
}

/// The share of each warship mission the empire wants (empire slot
/// `0x55c`, `0x67cf80`): the `ShipRatios` of the missions it has a
/// starship design for, over their sum; with none, a seventh each.
pub fn warship_mix(b: &MilitaryBuild, designs: &[Design]) -> [Fixed; 7] {
    let has = |m: u32| {
        designs
            .iter()
            .any(|d| !d.deleted && !d.obsolete && d.mission == m && d.kind == HullKind::Star)
    };
    let mut want = [0i64; 7];
    for (m, w) in want.iter_mut().enumerate() {
        if has(m as u32) {
            *w = b.ship_ratios[m];
        }
    }
    let sum: i64 = want.iter().sum();
    let mut out = [Fixed::ONE.div_int(7); 7];
    if sum > 0 {
        for (o, w) in out.iter_mut().zip(want) {
            *o = Fixed::from_int(w)
                .checked_div(Fixed::from_int(sum))
                .unwrap_or(Fixed::ZERO);
        }
    }
    out
}

/// A warship design (`0x62bb80`): each mission whose share of the reserve
/// and this turn's picks is under its wanted share gets `ceil((want -
/// has) × 10 + 2)`; one is drawn (and left out if no design comes of it).
/// Long-range ships try a planet destroyer first.
pub fn pick_warship(
    b: &MilitaryBuild,
    c: &Counts,
    designs: &[Design],
    max_hull: i64,
    rng: &mut GameRng,
) -> Option<u16> {
    let want = warship_mix(b, designs);
    let total = Counts::warships(&c.reserve) + Counts::warships(&c.queued);
    let mut entries = Vec::new();
    for (m, w) in want.iter().enumerate() {
        let have = if total == 0 {
            Fixed::ZERO
        } else {
            share(c.reserve[m] + c.queued[m], total)
        };
        let v = crate::projects::ceil((*w - have) * Fixed::from_int(10) + Fixed::from_int(2));
        if v > 0 {
            entries.push((m as u32, v));
        }
    }
    while let Some(m) = crate::ground::weighted_pick(&entries, floor(), rng) {
        entries.retain(|&(x, _)| x != m);
        if m == mission::LRSS {
            if let Some(d) = pick_design(designs, mission::PLANET_DESTROYER, max_hull, rng) {
                return Some(d);
            }
        }
        if let Some(d) = pick_design(designs, m, max_hull, rng) {
            return Some(d);
        }
    }
    None
}

/// The empire's next item (`0x62a360`), counted into `c`. `None` when
/// nothing can be ordered.
#[allow(clippy::too_many_arguments)]
pub fn next_item(
    b: &MilitaryBuild,
    c: &mut Counts,
    level: usize,
    designs: &[Design],
    max_hull: i64,
    troop_mix: &[Fixed; crate::ground::unit::COUNT],
    can_raise: &dyn Fn(usize) -> bool,
    rng: &mut GameRng,
) -> Option<Item> {
    let mut entries = weights(b, c, level);
    // This list has its "squared" flag cleared, unlike the missions'.
    while let Some(cat) = crate::ground::plain_pick(&entries, floor(), rng) {
        entries.retain(|&(x, _)| x != cat);
        let design = match cat {
            Category::Colony => pick_design(designs, mission::COLONY, max_hull, rng),
            Category::Transport => pick_design(designs, mission::TRANSPORT, max_hull, rng),
            Category::Military => pick_warship(b, c, designs, max_hull, rng),
            Category::Grunts => {
                let Some(u) = crate::ground::pick_troop(troop_mix, &c.troops, can_raise, rng)
                else {
                    continue;
                };
                c.troops[u] += 1;
                return Some(Item::Troop(u));
            }
        };
        if let Some(d) = design {
            if let Some(m) = designs.get(usize::from(d)).map(|d| d.mission as usize) {
                if m < mission::COUNT {
                    c.queued[m] += 1;
                }
            }
            return Some(Item::Ship(d));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> MilitaryBuild {
        MilitaryBuild {
            urgency: [9, 8, 7, 6, 5, 5, 4, 4, 3, 3, 2, 1, 1],
            ship_ratios: [1, 1, 0, 0, 0, 0, 2, 0],
            balance: [Fixed::ONE; 4],
            reserve_size: [
                Fixed::from_int(10),
                Fixed::from_int(20),
                Fixed::from_int(50),
                Fixed::from_int(80),
                Fixed::from_int(100),
            ],
            ..Default::default()
        }
    }

    fn design(m: u32, size: i64) -> Design {
        Design {
            data: None,
            name: String::new(),
            kind: HullKind::Star,
            mission: m,
            warp_speed: Fixed::ZERO,
            colony_pods: 0,
            outpost_pods: 0,
            troop_capacity: 0,
            hull_size: size,
            bombard: Fixed::ZERO,
            cost: Fixed::ZERO,
            deleted: false,
            obsolete: false,
            combat: Default::default(),
        }
    }

    #[test]
    fn urgency_by_fill() {
        let b = rules();
        assert_eq!(urgency(&b, Fixed::ZERO), 9);
        assert_eq!(urgency(&b, Fixed::from_ratio(1, 8).unwrap()), 8);
        assert_eq!(urgency(&b, Fixed::from_ratio(11, 10).unwrap()), 2);
        assert_eq!(urgency(&b, Fixed::from_int(2)), 1);
    }

    #[test]
    fn hull_ranges() {
        assert_eq!(hull_range(0, 6), Some((5, 6)));
        assert_eq!(hull_range(1, 5), Some((3, 5)));
        assert_eq!(hull_range(2, 4), Some((4, 4)));
        assert_eq!(hull_range(7, 6), Some((2, 3)));
        assert_eq!(hull_range(8, 6), None);
    }

    #[test]
    fn nearest_design() {
        let ds = [design(8, 2), design(8, 5), design(8, 3), design(0, 4)];
        assert_eq!(design_near(&ds, 8, HullKind::Star, 3), Some(2));
        // Smaller beats larger; the largest smaller.
        assert_eq!(design_near(&ds, 8, HullKind::Star, 4), Some(2));
        // Only larger: the smallest.
        assert_eq!(design_near(&ds, 8, HullKind::Star, 1), Some(0));
        assert_eq!(design_near(&ds, 0, HullKind::Star, 6), Some(3));
        assert_eq!(design_near(&ds, 6, HullKind::Star, 3), None);
    }

    #[test]
    fn category_weights() {
        let b = rules();
        let mut c = Counts {
            fronts: 1,
            ..Counts::default()
        };
        // No troops, no colony ships, no ships at all.
        let w = weights(&b, &c, 0);
        assert!(w.contains(&(Category::Grunts, 900)));
        assert!(w.contains(&(Category::Colony, 1100)));
        // No room for troops: under 10% of the (least) need, 9 less one.
        assert!(w.contains(&(Category::Transport, 800)));
        // Nothing deployed wants no reserve: share 9999, last row (1),
        // raised to level + 2.
        assert!(w.contains(&(Category::Military, 400)));
        c.deployed[0] = 20;
        c.reserve[0] = 1;
        // Want ceil(20 × 10%) = 2, have 1: 50% -> 5, × 100 × 2.
        assert!(weights(&b, &c, 0).contains(&(Category::Military, 1000)));
        c.reserve[mission::COLONY as usize] = 12;
        assert!(!weights(&b, &c, 0)
            .iter()
            .any(|&(k, _)| k == Category::Colony));
    }

    #[test]
    fn warship_shares() {
        let b = rules();
        let ds = [design(0, 4), design(6, 4)];
        let mix = warship_mix(&b, &ds);
        assert_eq!(mix[0], Fixed::from_ratio(1, 3).unwrap());
        assert_eq!(mix[6], Fixed::from_ratio(2, 3).unwrap());
        assert_eq!(mix[1], Fixed::ZERO);
        assert_eq!(warship_mix(&b, &[])[3], Fixed::ONE.div_int(7));
    }
}
