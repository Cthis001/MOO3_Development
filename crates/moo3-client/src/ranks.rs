//! How a task force's ships stand and fly (`0x530450`, `0x530e10`,
//! `0x528cb0`). Each ring is a circle round the force's middle, evenly
//! spaced. When the wreck of a lost ship has blown apart the rest of its
//! ring get new places, and each ship flies to its own by itself. The
//! battle's rules know only the middle: this is for the picture alone. The
//! notes are in `docs/reverse-engineering/combat-and-columns.md`
//! ("Formations").

use std::f32::consts::{PI, TAU};

/// How fast a ship turns to its place: 3200 of 8192 a second (`0x90c69c`).
const TURN: f32 = TAU * 3200.0 / 8192.0;
/// Seconds between two steps on the way there.
const STEP: f32 = 0.04;
/// This near its place a ship is there.
const THERE: f32 = 0.5;

/// Where the `count` ships in a ring of a task force that has `all` ships
/// stand from its middle: evenly round a circle, the last one at -y,
/// whichever way the task force faces (`0x530450`, from `0x46c410`, which
/// gives all three rings a circle; read out of the running game too). A
/// ship alone is a little off the middle.
pub fn formation(count: usize, ring: usize, all: usize) -> Vec<[f32; 2]> {
    let k = ring as f32;
    if all == 1 {
        return vec![[0.0, -60.0 - 100.0 * k]; count];
    }
    let far = 650.0 * (k + 1.0);
    (1..=count)
        .map(|i| {
            let (s, c) = (i as f32 / count as f32 * TAU).sin_cos();
            [s * far, -c * far]
        })
        .collect()
}

/// Places in the order they come round the middle of their box, from +y by
/// way of -x (`0x539a10`). One right above the middle is the last.
fn round(places: &[[f32; 2]]) -> Vec<usize> {
    const LEVEL: f32 = 0.01;
    let middle = [0, 1].map(|k| {
        let all = places.iter().map(|p| p[k]);
        let least = all.clone().fold(f32::INFINITY, f32::min);
        (least + all.fold(f32::NEG_INFINITY, f32::max)) / 2.0
    });
    let key = |i: usize| {
        let [x, y] = [0, 1].map(|k| places[i][k] - middle[k]);
        let up = y / x.hypot(y).max(LEVEL);
        if x < -LEVEL {
            (false, -up)
        } else {
            (true, up)
        }
    };
    let mut order: Vec<usize> = (0..places.len()).collect();
    order.sort_by(|&a, &b| {
        let (a, b) = (key(a), key(b));
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
    });
    order
}

/// New places for the ships of a ring that stood at `old`, when the task
/// force has `all` ships (`0x530980`): each takes the place that comes as
/// many round as its own did.
fn closed_up(old: &[[f32; 2]], ring: usize, all: usize) -> Vec<[f32; 2]> {
    let new = formation(old.len(), ring, all);
    let mut out = new.clone();
    for (ship, place) in round(old).into_iter().zip(round(&new)) {
        out[ship] = new[place];
    }
    out
}

/// A ship of a task force: its ring, when it is lost and when its wreck
/// has blown apart, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Member {
    pub ring: usize,
    pub lost: Option<(f32, f32)>,
}

/// Where each ship's place is from the middle, from each of these moments
/// on.
pub type Places = Vec<Vec<(f32, [f32; 2])>>;

/// Every ship's places through the battle. A ring is laid out anew when a
/// wreck of its own is gone (`0x533050`), among those not lost by then;
/// wrecks still there count for the size of the force.
pub fn places(force: &[Member]) -> Places {
    let of = |ring: usize| (0..force.len()).filter(move |&i| force[i].ring == ring);
    let mut out: Places = vec![Vec::new(); force.len()];
    for ring in 0..3 {
        let ships: Vec<usize> = of(ring).collect();
        let at = formation(ships.len(), ring, force.len());
        for (i, at) in ships.into_iter().zip(at) {
            out[i].push((0.0, at));
        }
    }
    let gone = |i: usize| force[i].lost.map(|l| l.1);
    let mut wrecks: Vec<(f32, usize)> = force
        .iter()
        .filter_map(|m| Some((m.lost?.1, m.ring)))
        .collect();
    wrecks.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    for (t, ring) in wrecks {
        let all = (0..force.len()).filter(|&i| gone(i).is_none_or(|g| g > t));
        let all = all.count();
        let ships = of(ring).filter(|&i| force[i].lost.is_none_or(|l| l.0 > t));
        let ships: Vec<usize> = ships.filter(|&i| !out[i].is_empty()).collect();
        let old: Vec<[f32; 2]> = ships.iter().map(|&i| place(&out[i], t)).collect();
        for (i, at) in ships.into_iter().zip(closed_up(&old, ring, all)) {
            out[i].push((t, at));
        }
    }
    out
}

/// Where a ship's place is at `t`.
fn place(places: &[(f32, [f32; 2])], t: f32) -> [f32; 2] {
    let n = places.partition_point(|p| p.0 <= t).max(1);
    places.get(n - 1).map_or([0.0; 2], |p| p.1)
}

/// The way one ship flies (`0x528cb0`): where it is and its heading every
/// `every` seconds until `until`. `middle` says where the task force is and
/// its heading. The ship starts in its place, and then turns toward it and
/// goes by as much as it is off a second.
pub fn flown(
    places: &[(f32, [f32; 2])],
    every: f32,
    until: f32,
    middle: impl Fn(f32) -> ([f32; 2], f32),
) -> Vec<([f32; 2], f32)> {
    let goal = |t: f32| {
        let (at, off) = (middle(t).0, place(places, t));
        [at[0] + off[0], at[1] + off[1]]
    };
    let steps = (every / STEP).round().max(1.0);
    let (mut at, mut heading) = (goal(0.0), middle(0.0).1);
    let mut out = vec![(at, heading)];
    let count = (until.max(0.0) / every).ceil() as usize;
    for i in 0..count {
        let step = every / steps;
        for k in 1..=steps as usize {
            let to = goal(i as f32 * every + (k as f32 - 0.5) * step);
            let off = [to[0] - at[0], to[1] - at[1]];
            let far = off[0].hypot(off[1]);
            if far < THERE {
                continue;
            }
            let turn = ((-off[0]).atan2(off[1]) - heading + PI).rem_euclid(TAU) - PI;
            heading += turn.clamp(-TURN * step, TURN * step);
            let (s, c) = heading.sin_cos();
            let by = far * (1.0 - (-step).exp());
            at = [at[0] - s * by, at[1] + c * by];
        }
        out.push((at, heading));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ships_stand_in_circles() {
        assert_eq!(formation(1, 0, 1), [[0.0, -60.0]]);
        for ring in 0..3 {
            let far = 650.0 * (ring + 1) as f32;
            for count in 1..9 {
                let at = formation(count, ring, 20);
                assert_eq!(at.len(), count);
                assert!(at.iter().all(|p| (p[0].hypot(p[1]) - far).abs() < 1.0));
                let last = at[count - 1];
                assert!(last[0].abs() < 1.0 && last[1] < 0.0);
            }
        }
        // Seven as read out of the running original at Tania.
        let seven = [[508, -405], [634, 145], [282, 586], [-282, 586]];
        for (p, want) in formation(7, 0, 7).iter().zip(seven) {
            assert!(near(*p, want), "{p:?} {want:?}");
        }
    }

    fn near(p: [f32; 2], want: [i32; 2]) -> bool {
        (0..2).all(|k| (p[k] - want[k] as f32).abs() < 2.0)
    }

    /// The first ship lost of our fleet at Tania, in the running original:
    /// the fourth of ten. The others go round to the nine places so.
    #[test]
    fn a_ring_closes_up_as_the_originals() {
        let ten = formation(10, 0, 10);
        let lost: Vec<[f32; 2]> = (0..10).filter(|&i| i != 3).map(|i| ten[i]).collect();
        let want = [
            [418, -498],
            [640, -113],
            [563, 325],
            [222, 611],
            [-222, 611],
            [-563, 325],
            [-640, -113],
            [-418, -498],
            [0, -650],
        ];
        for (p, want) in closed_up(&lost, 0, 9).iter().zip(want) {
            assert!(near(*p, want), "{p:?} {want:?}");
        }
    }

    fn member(ring: usize, lost: Option<f32>) -> Member {
        let lost = lost.map(|t| (t, t + 2.0));
        Member { ring, lost }
    }

    /// Only the ring of the wreck changes, and only when it is gone.
    #[test]
    fn a_ring_is_laid_out_anew_when_a_wreck_is_gone() {
        let force = [
            member(0, None),
            member(0, Some(5.0)),
            member(0, Some(6.0)),
            member(1, None),
        ];
        let p = places(&force);
        let times = |i: usize| p[i].iter().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(times(0), [0.0, 7.0, 8.0]);
        // Lost at 6, it gets no place at 7.
        assert_eq!(times(2), [0.0]);
        assert_eq!(times(3), [0.0]);
        assert!(near(p[0][2].1, [0, -650]));
        // The last of a whole task force goes to the middle.
        let p = places(&[member(0, None), member(0, Some(1.0))]);
        assert_eq!(p[0][1], (3.0, [0.0, -60.0]));
    }

    /// A ship that is off its place turns to it, and is there in a few
    /// seconds; one whose force moves follows a second behind.
    #[test]
    fn ships_fly_to_their_places() {
        let moved = [(0.0, [0.0, 0.0]), (1.0, [400.0, 0.0])];
        let way = flown(&moved, 0.2, 10.0, |_| ([0.0; 2], 0.0));
        assert_eq!(way[5].0, [0.0, 0.0]);
        let ([x, _], heading) = way[8];
        assert!(x > 20.0 && x < 250.0, "{x}");
        // It faces +x.
        assert!((heading.sin() + 1.0).abs() < 0.2, "{heading}");
        assert!((way[50].0[0] - 400.0).abs() < 1.0);
        let still = [(0.0, [0.0, 0.0])];
        let way = flown(&still, 0.2, 10.0, |t| ([0.0, 500.0 * t], 0.0));
        assert!((way[50].0[1] - 4_500.0).abs() < 15.0, "{:?}", way[50]);
    }
}
