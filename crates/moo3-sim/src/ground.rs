//! Ground forces (plan 5.2). So far: which troops an empire builds.
//!
//! See `docs/reverse-engineering/ground-combat.md`.

use moo3_core::Fixed;

use crate::modifiers::fixed_from_f64;

/// Unit types by the original's index (`0x58d7d0`).
pub mod unit {
    pub const INFANTRY: usize = 0;
    pub const MARINE: usize = 1;
    pub const MOBILE: usize = 2;
    pub const ARMOR: usize = 3;
    pub const BATTLEOID: usize = 4;
    pub const MILITIA: usize = 5;
    pub const PSYOPS: usize = 6;
    pub const COMMANDO: usize = 7;
    pub const HACKER: usize = 8;
    pub const COMMAND_CENTER: usize = 9;
    pub const MAGAZINE: usize = 10;
    pub const COUNT: usize = 11;
}

/// The technology (`Type_ID`) that lets an empire build each unit type,
/// as `0x67cbf0` asks for it. Militia need none.
pub const UNIT_TECH: [Option<&str>; unit::COUNT] = [
    Some("Infantry"),
    Some("SpcMarin"),
    Some("Mobile"),
    Some("Armor"),
    Some("Battloid"),
    None,
    Some("Psyops"),
    Some("Commando"),
    Some("Hackers"),
    Some("ComCntr"),
    Some("Magazine"),
];

/// The share of new troops of each type an AI empire builds
/// (`tEmpire` `0x67cbf0`). Of the line units it uses only the best it
/// knows: battleoids, else armor, else marines and mobile infantry (either
/// or both), else infantry. Every support unit it knows is added. Each
/// share is the type's `TroopRatios` value over the sum; all zero when
/// nothing is known.
pub fn troop_mix(
    ratios: &[f64; unit::COUNT],
    knows: impl Fn(usize) -> bool,
) -> [Fixed; unit::COUNT] {
    let mut want = [0i64; unit::COUNT];
    let mut take = |u: usize| want[u] = fixed_from_f64(ratios[u]).trunc();
    if knows(unit::BATTLEOID) {
        take(unit::BATTLEOID);
    } else if knows(unit::ARMOR) {
        take(unit::ARMOR);
    } else if knows(unit::MARINE) || knows(unit::MOBILE) {
        for u in [unit::MARINE, unit::MOBILE] {
            if knows(u) {
                take(u);
            }
        }
    } else if knows(unit::INFANTRY) {
        take(unit::INFANTRY);
    }
    for u in [
        unit::COMMAND_CENTER,
        unit::MAGAZINE,
        unit::COMMANDO,
        unit::HACKER,
        unit::PSYOPS,
    ] {
        if knows(u) {
            take(u);
        }
    }
    let total: i64 = want.iter().sum();
    let mut out = [Fixed::ZERO; unit::COUNT];
    if total == 0 {
        return out;
    }
    for (o, w) in out.iter_mut().zip(want) {
        *o = Fixed::from_int(w)
            .checked_div(Fixed::from_int(total))
            .unwrap_or(Fixed::ZERO);
    }
    out
}

/// Whether an empire's research knows the unit type's technology.
pub fn knows_unit(
    rules: &crate::research::ResearchRules,
    research: &crate::research::Research,
    u: usize,
) -> bool {
    UNIT_TECH[u].is_some_and(|id| research.knows(rules, id))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATIOS: [f64; unit::COUNT] = [10.0, 20.0, 30.0, 40.0, 50.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0];

    fn half() -> Fixed {
        Fixed::from_ratio(1, 2).unwrap()
    }

    #[test]
    fn only_the_best_line_unit() {
        let mix = troop_mix(&RATIOS, |u| u <= unit::ARMOR);
        // Armor beats marines, mobile and infantry.
        assert_eq!(mix[unit::ARMOR], Fixed::ONE);
        assert_eq!(mix[unit::INFANTRY], Fixed::ZERO);
    }

    #[test]
    fn marines_and_mobile_together() {
        let mix = troop_mix(&RATIOS, |u| u <= unit::MOBILE);
        assert_eq!(mix[unit::MARINE], Fixed::from_ratio(2, 5).unwrap());
        assert_eq!(mix[unit::MOBILE], Fixed::from_ratio(3, 5).unwrap());
        assert_eq!(mix[unit::INFANTRY], Fixed::ZERO);
    }

    #[test]
    fn support_units_add_to_the_line() {
        let mix = troop_mix(&RATIOS, |u| u == unit::INFANTRY || u == unit::MAGAZINE);
        assert_eq!(mix[unit::INFANTRY], Fixed::from_ratio(2, 3).unwrap());
        assert_eq!(mix[unit::MAGAZINE], Fixed::from_ratio(1, 3).unwrap());
        let mix = troop_mix(&[1.0; unit::COUNT], |u| {
            u == unit::MARINE || u == unit::HACKER
        });
        assert_eq!((mix[unit::MARINE], mix[unit::HACKER]), (half(), half()));
    }

    #[test]
    fn nothing_known_builds_nothing() {
        assert!(troop_mix(&RATIOS, |_| false)
            .iter()
            .all(|&s| s == Fixed::ZERO));
    }
}
