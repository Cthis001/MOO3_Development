//! The computer players.
//!
//! The AI runs inside the simulation on every machine, from the state at the
//! start of the turn, and produces the same [`Command`]s a person would.
//! Its orders never cross the network. It must be deterministic: random
//! choices come from `state.rng(streams::AI, empire)`.

use moo3_core::{EmpireId, Fixed, GameRng};

use crate::command::Command;
use crate::state::GameState;

/// This turn's orders for an AI empire. Grows with the systems it can act
/// on (plan 5.x).
pub fn orders(state: &GameState, empire: EmpireId) -> Vec<Command> {
    let mut out = Vec::new();
    let mut rng = state.rng(crate::state::streams::AI, u64::from(empire.0));
    answer_messages(state, empire, &mut rng, &mut out);
    research(state, empire, &mut rng, &mut out);
    out
}

/// Most rounds spent bringing the sliders back to 100 (`0x2711`).
const MAX_ROUNDS: u32 = 10_001;

/// The research ministry (`tAIResearch` slot 10, `0x654ee0`; the sliders
/// are `0x6577a0` and the orders `0x6585a0`). It splits last turn's points
/// with the current sliders, nudges each field and school slider at
/// random toward an even share, brings each school's fields and then the
/// schools back to 100, and orders every new slider (raw, order 58 then
/// 57) and a fresh split of the points (order 93).
///
/// Not ported: the research goal (a lottery over the requests the other
/// ministries make, which pushes the goal's fields up by 10 and can start
/// a project; with no requests there is no goal), the goal's order 19, and
/// the bands that keep a slider within 10 of a person's own slider order
/// this turn (a computer empire gives none).
fn research(state: &GameState, empire: EmpireId, rng: &mut GameRng, out: &mut Vec<Command>) {
    let Some(rules) = state.races.as_ref() else {
        return;
    };
    let Some(e) = state.empire(empire) else {
        return;
    };
    let r = &rules.research;
    if r.schools.is_empty() || e.tech.schools.len() != r.schools.len() {
        return;
    }
    let points = e.research.clamp(0, i64::from(u32::MAX));
    let mut tech = e.tech.clone();
    tech.allocate(r, points, false);
    let mut s = Sliders {
        fields: tech.fields.iter().map(|f| f.slider).collect(),
        schools: tech.schools.iter().map(|s| s.slider).collect(),
        field_school: r.fields.iter().map(|f| f.school).collect(),
        field_target: (0..r.schools.len())
            .map(|k| {
                let n = r.fields.iter().filter(|f| f.school == Some(k)).count();
                Fixed::from_int(100).div_int(n as i64)
            })
            .collect(),
        school_target: Fixed::from_int(100).div_int(r.schools.len() as i64),
    };
    s.nudge(rng);
    s.balance();
    for (f, &v) in r.fields.iter().zip(&s.fields) {
        out.push(Command::SetFieldSlider {
            field: f.id.clone(),
            slider: v,
            raw: true,
        });
    }
    for (k, &v) in r.schools.iter().zip(&s.schools) {
        out.push(Command::SetSchoolSlider {
            school: k.id.clone(),
            slider: v,
            raw: true,
        });
    }
    out.push(Command::SplitResearch {
        points: points as u32,
    });
}

/// The research ministry's working copy of the sliders.
struct Sliders {
    fields: Vec<u8>,
    schools: Vec<u8>,
    field_school: Vec<Option<usize>>,
    /// An even share of each school among its fields: 100 / fields.
    field_target: Vec<Fixed>,
    /// An even share among the schools: 100 / schools.
    school_target: Fixed,
}

impl Sliders {
    /// Move a field's slider by `delta` (`0x658130`). Unless `force`d it
    /// stays between a third of its school's even share and twice it.
    /// Returns how far it moved.
    fn move_field(&mut self, i: usize, delta: i8, force: bool) -> i32 {
        let Some(school) = self.field_school[i] else {
            return 0;
        };
        let old = self.fields[i] as i8;
        let mut v = old.wrapping_add(delta);
        if !force {
            let t = self.field_target[school];
            let lo = i32::from(t.div_int(3).trunc() as u8);
            let hi = i32::from((t.raw().wrapping_mul(2) >> 16) as u8);
            let at_least = if lo <= i32::from(v) { i32::from(v) } else { lo };
            v = if i32::from(at_least as i8) <= hi {
                at_least as i8
            } else {
                hi as u8 as i8
            };
        }
        if v < 0 {
            v = 0;
        }
        self.fields[i] = v as u8;
        i32::from(v.wrapping_sub(old))
    }

    /// Move a school's slider by `delta` (`0x6582c0`). Unless `force`d it
    /// stays between 10 and twice the even share; the bounds are compared
    /// unsigned, so a slider pushed below 0 jumps to the top.
    fn move_school(&mut self, k: usize, delta: i8, force: bool) -> i32 {
        let old = self.schools[k] as i8;
        let mut v = (i32::from(old) + i32::from(delta)) as u32;
        if !force {
            let hi = (self.school_target.raw().wrapping_mul(2) >> 16) as i32 as u32;
            let at_least = v.max(10);
            v = at_least.min(hi);
        }
        if (v as i32) < 0 {
            v = 0;
        }
        self.schools[k] = v as u8;
        i32::from((v as u8 as i8).wrapping_sub(old))
    }

    /// Each field, then each school, has a 40% chance of a nudge of 1 to
    /// 11 less 8, 6 or 3, as its slider is above, at or below its even
    /// share.
    fn nudge(&mut self, rng: &mut GameRng) {
        for i in 0..self.fields.len() {
            if rng.range_i64(1, 101) <= 60 {
                continue;
            }
            let roll = rng.range_i64(1, 12) as i32;
            let delta = match self.field_school[i] {
                None => roll - 6,
                Some(k) => {
                    let t = i32::from(self.field_target[k].trunc() as u8);
                    lean(roll, t, i32::from(self.fields[i] as i8))
                }
            };
            if delta != 0 {
                self.move_field(i, delta as i8, false);
            }
        }
        for k in 0..self.schools.len() {
            if rng.range_i64(1, 101) <= 60 {
                continue;
            }
            let roll = rng.range_i64(1, 12) as i32;
            let t = i32::from(self.school_target.trunc() as u8);
            let delta = lean(roll, t, i32::from(self.schools[k] as i8));
            if delta != 0 {
                self.move_school(k, delta as i8, false);
            }
        }
    }

    /// Bring each school's fields, then the schools, back to 100, one
    /// point at a time from the first; a round where nothing moves lifts
    /// the bounds.
    fn balance(&mut self) {
        let mut rounds = 0;
        let mut school_sum = 0;
        for k in 0..self.schools.len() {
            let members: Vec<usize> = (0..self.fields.len())
                .filter(|&i| self.field_school[i] == Some(k))
                .collect();
            let sum: i32 = members.iter().map(|&i| i32::from(self.fields[i])).sum();
            if sum != 100 {
                rebalance(100 - sum, &mut rounds, &members, |i, step, force| {
                    self.move_field(i, step, force)
                });
            }
            school_sum += i32::from(self.schools[k]);
        }
        if school_sum != 100 {
            let all: Vec<usize> = (0..self.schools.len()).collect();
            let mut rounds = 0;
            rebalance(100 - school_sum, &mut rounds, &all, |k, step, force| {
                self.move_school(k, step, force)
            });
        }
    }
}

/// The nudge for a slider against its even share `t`.
fn lean(roll: i32, t: i32, slider: i32) -> i32 {
    if t < slider {
        roll - 8
    } else if t == slider {
        roll - 6
    } else {
        roll - 3
    }
}

/// Step the sliders in `items` by one point at a time until `diff` is
/// made up, turning back if it overshoots. The round count is shared by
/// every call that passes the same `rounds`.
fn rebalance(
    diff: i32,
    rounds: &mut u32,
    items: &[usize],
    mut step_one: impl FnMut(usize, i8, bool) -> i32,
) {
    let mut step: i8 = if diff > 0 { 1 } else { -1 };
    let mut force = false;
    let mut left = diff;
    loop {
        if left == 0 {
            break;
        }
        let mut moved = false;
        for &i in items {
            if left == 0 {
                break;
            }
            let c = step_one(i, step, force);
            left -= c;
            moved |= c != 0;
            if diff >= 1 && left < 0 {
                step = -1;
            } else if diff < 0 && left > 0 {
                step = 1;
            }
        }
        if !moved {
            force = true;
        }
        *rounds += 1;
        if *rounds >= MAX_ROUNDS {
            break;
        }
    }
}

/// Answer the proposals read last turn (`0x620a70`, part of the AI's
/// diplomacy turn `0x6210b0`): each gets the reply roll
/// ([`reply_roll`](crate::diplomacy::reply_roll)). A counter-offer needs
/// exchange items, which are not ported, so it becomes no order at all
/// (and so no answer). Not ported: accepting at once a treaty or trade
/// agreement of the kind the AI itself proposed, and the chance to turn a
/// refusal into acceptance (or the reverse) by the two empires' ranks.
fn answer_messages(state: &GameState, empire: EmpireId, rng: &mut GameRng, out: &mut Vec<Command>) {
    use crate::diplomacy::{is_pronouncement, reply_roll, status};
    let Some(rules) = state.races.as_ref() else {
        return;
    };
    for r in &state.diplomacy.relations {
        let Some(side) = r.side(empire) else {
            continue;
        };
        let other = if r.empires.0 == empire {
            r.empires.1
        } else {
            r.empires.0
        };
        for (index, m) in side.read.iter().enumerate() {
            if m.from != other || is_pronouncement(m.kind) {
                continue;
            }
            let (answer, emphasis) = reply_roll(&rules.diplomacy, r, m, rng);
            if answer == status::COUNTER {
                continue;
            }
            out.push(Command::ReplyMessage {
                to: other,
                index: index as u32,
                status: answer,
                emphasis,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three schools; the middle one has two fields.
    fn sliders(fields: &[u8], schools: &[u8]) -> Sliders {
        Sliders {
            fields: fields.to_vec(),
            schools: schools.to_vec(),
            field_school: vec![Some(0), Some(1), Some(1), Some(2)],
            field_target: vec![
                Fixed::from_int(100),
                Fixed::from_int(100).div_int(2),
                Fixed::from_int(100),
            ],
            school_target: Fixed::from_int(100).div_int(3),
        }
    }

    #[test]
    fn moves_stay_within_the_bounds() {
        let mut s = sliders(&[100, 50, 50, 100], &[34, 33, 33]);
        // A third of 50 is 16, twice it 100.
        assert_eq!(s.move_field(1, -40, false), -34);
        assert_eq!(s.fields[1], 16);
        assert_eq!(s.move_field(1, -40, true), -16);
        assert_eq!(s.fields[1], 0);
        // Schools: at least 10, at most twice 33.33, that is 66.
        assert_eq!(s.move_school(0, 40, false), 32);
        assert_eq!(s.schools[0], 66);
        assert_eq!(s.move_school(1, -30, false), -23);
        // Below 0, compared unsigned: the top.
        s.schools[2] = 3;
        assert_eq!(s.move_school(2, -5, false), 63);
        s.schools[2] = 3;
        assert_eq!(s.move_school(2, -5, true), -3);
    }

    #[test]
    fn every_turn_adds_back_up_to_100() {
        for seed in 0..50 {
            let mut rng = GameRng::stream(seed, &[1]);
            let mut s = sliders(&[0, 0, 0, 0], &[10, 10, 10]);
            s.nudge(&mut rng);
            s.balance();
            assert_eq!(s.fields[0], 100);
            assert_eq!(u32::from(s.fields[1]) + u32::from(s.fields[2]), 100);
            assert_eq!(s.fields[3], 100);
            let schools: u32 = s.schools.iter().map(|&v| u32::from(v)).sum();
            assert_eq!(schools, 100, "seed {seed}: {:?}", s.schools);
        }
    }
}
