//! What a space battle asks of each side's research (`tCombatResultsForPlayer`,
//! `0x46e320` and slot 11 `0x468970`; see `ai.md`, "Research requests from
//! space battles"). After a battle each side's best known combat stats
//! are set against each empire on the other side; where that empire lags,
//! its research ministry is asked to raise the stat, harder the further
//! behind it is. The ministry reads the requests on its next turn.

use crate::designer::Catalog;
use crate::modifiers::Tag;
use moo3_core::Fixed;
use moo3_data::ships::Item;

/// One request to an empire's research ministry (`0x18` bytes: the stat's
/// tag at `+0`, the research job at `+0xc`, the weight at `+0x10`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResearchRequest {
    /// The stat to raise.
    pub tag: Tag,
    /// Its weight in the research goal lottery.
    pub weight: i64,
}

/// The tag each stat's request names, by the stat's place in
/// [`combat_stats`] (`0x469d31`'s switch). The armour and shield stats are
/// the other way round from their tags: a lag in armour asks for shield
/// strength and a lag in shields for armour ([`crate`]'s bug 28).
pub const STAT_TAGS: [&str; 4] = ["AccDisEn", "NearDamg", "  ShdStr", "ArmorVal"];

/// A request's weight by how far behind the empire is (`0x469cf2`'s
/// switch), level 0 to 3.
pub const WEIGHTS: [i64; 4] = [50, 300, 700, 1000];

/// The ratios (the other side's best over the empire's own) above which
/// the level is 3, 2, 1 and 0 (`0x8fd3e7`: "1.7", "1.4", "1.1", "0.9").
fn bands() -> [Fixed; 4] {
    let r = |n: i64| Fixed::from_ratio(n, 10).unwrap_or(Fixed::ZERO);
    [r(17), r(14), r(11), r(9)]
}

/// An empire's best known combat stats (`0x46d990`), over the parts of
/// the technologies it knows, each at least 0: a weapon's accuracy
/// falloff end (`+0x68`, `AccDisEn`) and near damage (`+0x70`,
/// `NearDamg`), an armour class's `ArmorVal` (`+0x38`) and a shield's
/// strength (`+0x58`, `  ShdStr`), the technology's own, before any
/// generator size.
pub fn combat_stats(catalog: &Catalog) -> [Fixed; 4] {
    let fx = |v: moo3_data::ships::Fixed| Fixed::from_raw(v.raw());
    let mut best = [Fixed::ZERO; 4];
    let mut raise = |k: usize, v: Fixed| {
        if best[k] < v {
            best[k] = v;
        }
    };
    for c in &catalog.weapons {
        if let Item::Weapon(w) = &c.item {
            let s = w.stats();
            raise(0, fx(s.accuracy_falloff_end));
            raise(1, fx(s.near_damage));
        }
    }
    for c in &catalog.armors {
        if let Item::ArmorClass { values, .. } = &c.item {
            raise(2, fx(values[0]));
        }
    }
    for c in &catalog.shields {
        if let Item::Shield { values, .. } = &c.item {
            raise(3, fx(values[1]));
        }
    }
    best
}

/// The requests an empire with stats `theirs` gets from a battle against
/// a side whose best stats are `best` (`0x46e320`), stat by stat: the
/// ratio `best / theirs` above 1.7 gives level 3, above 1.4 level 2,
/// above 1.1 level 1, above 0.9 level 0, else none; a stat the empire
/// lacks altogether gives level 3 when the other side has any of it.
pub fn requests(best: [Fixed; 4], theirs: [Fixed; 4]) -> Vec<ResearchRequest> {
    let bands = bands();
    let mut out = Vec::new();
    for k in 0..4 {
        let level = if theirs[k] == Fixed::ZERO {
            (best[k] > Fixed::ZERO).then_some(3)
        } else {
            let r = best[k].checked_div(theirs[k]).unwrap_or(Fixed::ZERO);
            bands.iter().position(|b| r > *b).map(|i| 3 - i)
        };
        if let Some(l) = level {
            out.push(ResearchRequest {
                tag: Tag::new(STAT_TAGS[k]),
                weight: WEIGHTS[l],
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(n: i64, d: i64) -> Fixed {
        Fixed::from_ratio(n, d).unwrap_or(Fixed::ZERO)
    }

    #[test]
    fn a_lag_asks_harder_the_further_behind() {
        let one = Fixed::ONE;
        let best = [f(18, 10), f(15, 10), f(12, 10), one];
        let theirs = [one, one, one, one];
        let got = requests(best, theirs);
        let tags: Vec<Tag> = got.iter().map(|r| r.tag).collect();
        let weights: Vec<i64> = got.iter().map(|r| r.weight).collect();
        // Even stats still ask at level 0; armour asks for shields.
        assert_eq!(
            tags,
            vec![
                Tag::new("AccDisEn"),
                Tag::new("NearDamg"),
                Tag::new("  ShdStr"),
                Tag::new("ArmorVal")
            ]
        );
        assert_eq!(weights, vec![1000, 700, 300, 50]);
        // Ahead by more than 0.9: nothing; exactly at a band: the lower.
        let got = requests([f(9, 10), f(17, 10), one, one], [one; 4]);
        assert_eq!(
            got.iter().map(|r| r.weight).collect::<Vec<_>>(),
            vec![700, 50, 50]
        );
    }

    #[test]
    fn a_stat_the_empire_lacks_asks_at_the_top() {
        let z = Fixed::ZERO;
        let got = requests([Fixed::ONE, z, z, z], [z; 4]);
        assert_eq!(
            got,
            vec![ResearchRequest {
                tag: Tag::new("AccDisEn"),
                weight: 1000
            }]
        );
    }
}
