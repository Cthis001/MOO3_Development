//! Starting positions (plan item 3.1), a port of the placement half of the
//! original's `mPopulateGalaxy` (`0x405260`) and its candidate search
//! `0x40fa90`; see `docs/reverse-engineering/galaxy-generation.md`
//! ("Starting positions").
//!
//! The centre star is kept for Orion. Candidate stars are taken nearest
//! the centre first, each at least a set number of lane jumps from the
//! centre and from every earlier candidate. Five candidates become the
//! Antaran X systems; the empires spread over the rest, those that prefer
//! the core taking the inner ones.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x55d1d0: The New Orions' ship limits and first technologies.
// - 0x686ad0: The New Orions' ship limits and first technologies.
// - 0x686af0: The New Orions' ship limits and first technologies.

use moo3_core::{Fixed, GameRng, StarId};
use moo3_data::rules::HomeworldSelection;

use crate::galaxy::Galaxy;

/// Whether an empire starts in the Orion Senate, which also decides
/// where it starts: members among the candidates nearer the centre. The
/// original reads the race's `RaceSenateMember` pick (`_Senate`: 0
/// random, 1 no, 2 yes); every shipped race picks random but the Ithkul,
/// who pick no.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StartPreference {
    /// A coin toss between the two.
    #[default]
    Either,
    /// A member, among the candidates nearer the centre.
    Inner,
    /// Not a member, among the candidates farther out.
    Outer,
}

/// The original's search tries this many separations, one fewer each time.
const SEARCH_TRIES: usize = 4;
/// Candidates that become Antaran X systems.
const ANTARAN_X: usize = 5;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Starts {
    /// The star nearest the centre.
    pub orion: Option<StarId>,
    pub antaran_x: Vec<StarId>,
    /// One per empire, in empire order. `None` when the galaxy ran out of
    /// candidates; the original then leaves that empire in the best
    /// system for its species (not ported yet, needs habitability scoring).
    pub homes: Vec<Option<StarId>>,
    /// One per empire: whether it sits in the Orion Senate (the empires
    /// placed nearer the centre).
    pub members: Vec<bool>,
}

/// Breadth-first marking along lanes from `from`, `jumps` deep
/// (`0x40f910`). With `through_marked`, already marked stars are walked
/// through too (the original does this from candidates, not from the
/// centre).
fn mark_around(
    galaxy: &Galaxy,
    marked: &mut [bool],
    from: usize,
    jumps: i64,
    through_marked: bool,
) {
    let mut level = vec![from];
    for _ in 0..jumps.max(0) {
        let mut next = Vec::new();
        for &s in &level {
            marked[s] = true;
            for t in galaxy.lane_neighbours(StarId(s as u32)) {
                let t = t.0 as usize;
                if !marked[t] || through_marked {
                    next.push(t);
                    marked[t] = true;
                }
            }
        }
        if next.is_empty() {
            break;
        }
        level = next;
    }
}

/// `0x40fa90`: candidate starting stars, nearest the centre first.
fn candidates(galaxy: &Galaxy, separation: i64, min_lanes: i64) -> Vec<usize> {
    let n = galaxy.stars.len();
    let mut marked = vec![false; n];
    if n == 0 {
        return Vec::new();
    }
    marked[0] = true;
    mark_around(galaxy, &mut marked, 0, separation, false);
    let mut out = Vec::new();
    for s in 0..n {
        if marked[s] {
            continue;
        }
        let id = StarId(s as u32);
        // Stars with a wormhole are never used.
        if galaxy.wormholes.iter().any(|w| w.a == id || w.b == id) {
            marked[s] = true;
            continue;
        }
        if galaxy.lane_neighbours(id).count() as i64 >= min_lanes {
            out.push(s);
            mark_around(galaxy, &mut marked, s, separation, true);
        }
    }
    out
}

/// Choose starting stars for `empires` empires.
pub fn place(
    galaxy: &Galaxy,
    prefs: &[StartPreference],
    rules: &HomeworldSelection,
    rng: &mut GameRng,
) -> Starts {
    let mut starts = Starts {
        orion: galaxy.stars.first().map(|s| s.id),
        antaran_x: Vec::new(),
        homes: vec![None; prefs.len()],
        members: vec![false; prefs.len()],
    };
    // The original counts Orion as an empire here.
    let slots = prefs.len() as i64 + 1;
    let wanted = slots + ANTARAN_X as i64;
    let mut separation = rules.min_separation;
    let mut cands = Vec::new();
    for _ in 0..SEARCH_TRIES {
        if cands.len() as i64 >= wanted {
            break;
        }
        cands = candidates(galaxy, separation, rules.min_star_lanes);
        separation = (separation - 1).max(0);
    }

    // Inner-preferring empires first, then the rest, each list shuffled.
    let mut inner = Vec::new();
    let mut outer = Vec::new();
    for (i, p) in prefs.iter().enumerate() {
        let to_inner = match p {
            StartPreference::Inner => true,
            StartPreference::Outer => false,
            StartPreference::Either => rng.range_i64(0, 2) != 0,
        };
        if to_inner {
            starts.members[i] = true;
            inner.push(i);
        } else {
            outer.push(i);
        }
    }
    for _ in 0..wanted / 2 {
        for list in [&mut inner, &mut outer] {
            let len = list.len() as i64;
            let a = rng.range_i64(0, len) as usize;
            let b = rng.range_i64(0, len) as usize;
            if a != b && len > 1 {
                list.swap(a, b);
            }
        }
    }

    // Five candidates, never the first, become Antaran X systems.
    for _ in 0..ANTARAN_X {
        if cands.len() < 2 {
            break;
        }
        let i = rng.range_i64(1, cands.len() as i64) as usize;
        starts.antaran_x.push(StarId(cands.remove(i) as u32));
    }

    // Spread the empires over the candidates left, keeping the outermost
    // `cluster_mod` free when there are enough.
    let left = cands.len() as i64;
    let spread = if rules.cluster_mod + slots < left {
        left - rules.cluster_mod
    } else {
        slots
    };
    for (k, &e) in inner.iter().chain(&outer).enumerate() {
        // The original checks the empire's place in slot order (Orion is
        // slot 0), not its spot, against the candidates left.
        if (e as i64 + 1) >= left {
            continue;
        }
        let spot = Fixed::from_int(k as i64 * spread)
            .checked_div(Fixed::from_int(slots))
            .unwrap_or(Fixed::ZERO)
            .round();
        if let Some(&s) = cands.get(spot as usize) {
            starts.homes[e] = Some(StarId(s as u32));
        }
    }
    starts
}
