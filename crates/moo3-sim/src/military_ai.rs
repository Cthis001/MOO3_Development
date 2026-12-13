//! The military AI's war plans (plan 5.8): the border policy a computer
//! empire keeps towards every other empire (`0x6378f0`). See
//! `docs/reverse-engineering/ai.md`, "Border policy".

use moo3_core::rng::GameRng;
use moo3_core::EmpireId;
use moo3_data::rules::fleet::MilitaryBuild;

use crate::diplomacy::Diplomacy;

/// A weight that keeps an entry out of the draw.
const NEVER: i64 = -5000;

/// What the military changes about its border policy towards `other`
/// this turn (`0x6378f0`, for a computer empire): the stance to note
/// (order 31) and the new policy (order 32).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PolicyChange {
    pub note_stance: Option<u8>,
    pub policy: Option<u8>,
}

/// `0x6378f0` for one other empire. Without a record the policy is "none"
/// already, so nothing changes. When the stance differs from the one the
/// military last saw, it notes the stance and starts again from the
/// stance's `DefaultBorderPolicy`. Then a draw between keeping, raising
/// and lowering the policy (`BorderPolicyModificationPref`), raising
/// only up to the default and lowering only from it, none of it under
/// enforced peace beyond a quiet front, and moved by this empire's
/// casus belli band against the other: the lower the band, the likelier
/// a rise.
pub fn border_policy(
    rules: &MilitaryBuild,
    casus_belli_bars: &[i64],
    diplomacy: &Diplomacy,
    me: EmpireId,
    other: EmpireId,
    rng: &mut GameRng,
) -> PolicyChange {
    let mut out = PolicyChange::default();
    let Some(r) = diplomacy.relation(me, other) else {
        return out;
    };
    let Some(side) = r.side(me) else {
        return out;
    };
    let stance = r.stance.code();
    let default = rules.border_policy[usize::from(stance)];
    let current = i64::from(side.border_policy);
    let mut policy = current;
    if i16::from(stance) != i16::from(side.seen_stance) {
        out.note_stance = Some(stance);
        policy = default;
    }
    let mut keep = rules.border_shift[0];
    let (mut raise, mut lower) = match policy.cmp(&default) {
        std::cmp::Ordering::Less => (rules.border_shift[1], NEVER),
        std::cmp::Ordering::Equal => (rules.border_shift[1], rules.border_shift[2]),
        std::cmp::Ordering::Greater => (NEVER, rules.border_shift[2]),
    };
    if stance == 0 {
        if policy >= 2 {
            keep = NEVER;
            raise = NEVER;
        } else if policy == 1 {
            raise = NEVER;
        }
    }
    let b = crate::foreign_ai::band(casus_belli_bars, side.casus_belli) as i64;
    match policy {
        0 => {
            raise += 8 - b;
            lower = NEVER;
        }
        1 => {
            raise += 6 - b;
            lower += b - 12;
        }
        2 => {
            raise += 2 - b;
            lower += b - 10;
        }
        3 => {
            raise = NEVER;
            lower += b - 8;
        }
        _ => {}
    }
    let list: Vec<(u8, i64)> = [(0, keep), (1, raise), (2, lower)]
        .into_iter()
        .filter(|&(_, w)| w > 0)
        .collect();
    match crate::senate_ai::draw(&list, rng) {
        Some(1) => policy += 1,
        Some(2) => policy -= 1,
        _ => {}
    }
    if policy != current {
        out.policy = u8::try_from(policy).ok();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diplomacy::{Relation, Side, Stance};
    use moo3_core::Fixed;

    fn rules() -> MilitaryBuild {
        MilitaryBuild {
            border_policy: [1, 0, 1, 2],
            border_shift: [8, 7, 3],
            ..Default::default()
        }
    }

    fn diplomacy(stance: Stance, seen: i8, policy: u8, casus_belli: i32) -> Diplomacy {
        let side = Side {
            seen_stance: seen,
            border_policy: policy,
            casus_belli,
            ..Side::default()
        };
        let mut d = Diplomacy::default();
        d.relations.push(Relation {
            empires: (EmpireId(1), EmpireId(2)),
            stance,
            contact: 1,
            relation: 0,
            base: 0,
            change: 0,
            war_turns: 0,
            peace_turns: 0,
            sides: [side, Side::default()],
            war_declaration: None,
            peace: None,
            treaty: None,
            pronouncements: Vec::new(),
            trade: Vec::new(),
            trade_mult: Fixed::ONE,
        });
        d
    }

    // Seventeen bands; a casus belli of 0 falls in band 8.
    const BARS: [i64; 17] = [
        -175, -150, -125, -100, -75, -50, -25, -1, 0, 25, 50, 75, 100, 125, 150, 175, 200,
    ];

    #[test]
    fn a_new_stance_starts_from_the_default() {
        let d = diplomacy(Stance::War, 2, 0, 0);
        let mut rng = GameRng::new(1);
        let c = border_policy(&rules(), &BARS, &d, EmpireId(1), EmpireId(2), &mut rng);
        assert_eq!(c.note_stance, Some(3));
        // From total war: keep 8, raise 7 + 2 - 8, lower 3 + 8 - 10, so
        // mostly it stays at 2, ordered over the 0 it had.
        assert!(matches!(c.policy, Some(1..=3)), "{c:?}");
        // No record: nothing.
        let c = border_policy(&rules(), &BARS, &d, EmpireId(1), EmpireId(3), &mut rng);
        assert_eq!(c, PolicyChange::default());
    }

    #[test]
    fn enforced_peace_holds_a_quiet_or_defensive_front() {
        let mut rng = GameRng::new(2);
        for _ in 0..50 {
            // Defensive under enforced peace: keep or lower, never raise.
            let d = diplomacy(Stance::EnforcedPeace, 0, 1, 0);
            let c = border_policy(&rules(), &BARS, &d, EmpireId(1), EmpireId(2), &mut rng);
            assert_eq!(c.note_stance, None);
            assert!(matches!(c.policy, None | Some(0)), "{c:?}");
        }
        // Total war under enforced peace can only come down.
        let d = diplomacy(Stance::EnforcedPeace, 0, 2, 0);
        let c = border_policy(&rules(), &BARS, &d, EmpireId(1), EmpireId(2), &mut rng);
        assert_eq!(c.policy, Some(1));
    }

    #[test]
    fn a_low_casus_belli_raises_the_policy() {
        let mut rng = GameRng::new(3);
        let mut up = [0; 2];
        for (i, cb) in [-200, 200].into_iter().enumerate() {
            for _ in 0..200 {
                let d = diplomacy(Stance::Neutral, 2, 1, cb);
                let c = border_policy(&rules(), &BARS, &d, EmpireId(1), EmpireId(2), &mut rng);
                if c.policy == Some(2) {
                    up[i] += 1;
                }
            }
        }
        // Band 0: raise at 13 against keep 8; band 16: raise never.
        assert!(up[0] > 100, "{up:?}");
        assert_eq!(up[1], 0);
    }
}
