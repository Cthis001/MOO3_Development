//! How task forces that attack together share out their targets and the places
//! around them (docs/reverse-engineering/combat-and-columns.md, "The places
//! around a target").

// Original functions this module covers (see
// docs/parity/function-verdicts.tsv):
// - 0x54a400: A group's steps, every two and a half seconds or so.
// - 0x546cb0: What it does at one.
// - 0x546c50, 0x548f80, 0x5495b0: Targets shared out among those without.
// - 0x547fb0: A place rolled for every attacker.
// - 0x548d00: Whether both ends of what it is rolled from are open.
// - 0x5490e0, 0x5492c0: Who gets which place.

use std::collections::BTreeMap;

use moo3_core::{Fixed, GameRng};

use super::{best_hold, CombatShip};
use crate::battle_map::{jittered, length, toward, Map, CIRCLE};
use crate::battle_ways::{EVERY_PLAYED, EVERY_UNPLAYED};

/// The quarter behind an enemy that places are rolled in, from its heading,
/// and the wider one for every second place there.
const BEHIND: [i64; 2] = [3072, 5121];
const BEHIND_WIDER: [i64; 2] = [2754, 5463];
/// So much further round it tries next, up to four times.
const FURTHER: i64 = 2049;
const TRIES: u32 = 4;

/// A place at a target: how far from it, and at what angle from the way it
/// faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Place {
    hold: i64,
    angle: i64,
}

/// Task forces that attack together: all those of a side the computer leads,
/// or one a person has sent.
#[derive(Debug, Clone, Default)]
struct Group {
    next: i64,
    steps: u32,
    begun: bool,
    /// The places at each target, in the order they were rolled.
    places: BTreeMap<usize, Vec<Place>>,
}

/// Every group of a battle.
#[derive(Debug, Clone)]
pub(super) struct Groups {
    every: i64,
    sides: [Group; 2],
    led: BTreeMap<usize, Group>,
}

/// The ships of a battle, the piece each is in, and the distance each piece
/// wants from its target.
pub(super) type Fleet<'a> = (&'a [CombatShip], &'a [usize], &'a mut [Option<i64>]);

/// The angle of a place `hold` from piece `e`, from the quarter `n`th there
/// are rolled in (`0x547fb0`). When one end of that has a planet between it
/// and the target, the next quarter round is tried.
fn roll(map: &Map, e: usize, (n, hold): (usize, i64), rng: &mut GameRng) -> i64 {
    let open = |angle: i64| {
        let off = toward(angle, Fixed::from_int(hold)).map(Fixed::trunc);
        map.open_to(e, off)
    };
    let [mut from, mut to] = if n % 2 == 0 { BEHIND } else { BEHIND_WIDER };
    let mut tries = 0;
    // The original goes on for as long as it takes to roll an open place. With
    // both ends open few are not.
    for _ in 0..100 {
        let angle = rng.range_i64(from, to);
        if tries >= TRIES {
            return angle;
        }
        if open(from) && open(to) {
            if open(angle) {
                return angle;
            }
            continue;
        }
        let on = |v: i64| {
            let on = v + FURTHER;
            if on > CIRCLE {
                on - CIRCLE
            } else {
                on
            }
        };
        // One that has gone round the circle leaves all but the quarter
        // between them.
        let (a, b) = (on(from), on(to));
        (from, to) = (a.min(b), a.max(b));
        tries += 1;
    }
    from
}

impl Group {
    /// Roll a place for each of `who` at what it is after.
    fn roll(&mut self, who: &[usize], (ships, of, holds): Fleet, map: &Map, rng: &mut GameRng) {
        for &p in who {
            let Some((e, ..)) = map.pieces[p].after else {
                continue;
            };
            let hold = *holds[p].get_or_insert_with(|| best_hold(ships, of, [p, e]));
            let there = self.places.entry(e).or_default();
            let angle = roll(map, e, (there.len(), hold), rng);
            there.push(Place { hold, angle });
        }
    }

    /// Give each of `who` one of the places at its target. A place is not kept
    /// for the one it was rolled for: they go in the order of how far the sum
    /// of all up to each is from the target, which means nothing. So one may
    /// get the distance that is best for another.
    fn give(&self, who: &[usize], map: &mut Map) {
        let mut given: BTreeMap<usize, Vec<bool>> = BTreeMap::new();
        for &p in who {
            let Some((e, ..)) = map.pieces[p].after else {
                continue;
            };
            let Some(places) = self.places.get(&e) else {
                continue;
            };
            let target = &map.pieces[e];
            let given = given.entry(e).or_insert_with(|| vec![false; places.len()]);
            let mut sum = [Fixed::ZERO; 2];
            let mut best: Option<(Fixed, usize)> = None;
            for (n, place) in places.iter().enumerate() {
                let off = toward(
                    target.raw_heading() + place.angle,
                    Fixed::from_int(place.hold),
                );
                sum = [sum[0] + off[0], sum[1] + off[1]];
                let at = target.exactly();
                let far = length([sum[0] - at[0], sum[1] - at[1]]);
                if !given[n] && best.map_or(true, |(b, _)| far < b) {
                    best = Some((far, n));
                }
            }
            let n = best.map_or(0, |(_, n)| n);
            given[n] = true;
            map.pieces[p].after = Some((e, places[n].hold, places[n].angle));
        }
    }
}

impl Groups {
    pub(super) fn new(played: bool) -> Self {
        Self {
            every: if played { EVERY_PLAYED } else { EVERY_UNPLAYED },
            sides: Default::default(),
            led: BTreeMap::new(),
        }
    }

    /// A person sends piece `p` after piece `e`.
    pub(super) fn send(
        &mut self,
        [p, e]: [usize; 2],
        fleet: Fleet,
        map: &mut Map,
        t: i64,
        rng: &mut GameRng,
    ) {
        let mut group = Group {
            next: t + jittered(self.every, rng),
            steps: 1,
            begun: true,
            places: BTreeMap::new(),
        };
        map.pieces[p].after = Some((e, 0, 0));
        group.roll(&[p], fleet, map, rng);
        group.give(&[p], map);
        self.led.insert(p, group);
    }

    /// What is due at `t` for the ones people have sent.
    pub(super) fn follow(
        &mut self,
        (ships, of, holds): Fleet,
        map: &mut Map,
        t: i64,
        rng: &mut GameRng,
    ) {
        self.led.retain(|&p, _| map.pieces[p].after.is_some());
        for (&p, group) in &mut self.led {
            if group.next > t {
                continue;
            }
            group.next = t + jittered(self.every, rng);
            group.steps += 1;
            if group.steps % 2 == 0 {
                group.places.clear();
                group.roll(&[p], (ships, of, &mut *holds), map, rng);
            }
            group.give(&[p], map);
        }
    }

    /// What is due at `t` for `who`, all those of `side` that the computer
    /// sends to attack, in order. Those whose target is gone, or that never
    /// had one, take from `targets` in turn; the others keep theirs.
    pub(super) fn attack(
        &mut self,
        (side, who): (u8, &[usize]),
        targets: impl Fn(&Map) -> Vec<usize>,
        (ships, of, holds): Fleet,
        map: &mut Map,
        t: i64,
        rng: &mut GameRng,
    ) {
        let group = &mut self.sides[usize::from(side)];
        if group.begun && group.next > t {
            return;
        }
        let first = !std::mem::replace(&mut group.begun, true);
        group.next = t + jittered(self.every, rng);
        group.steps += 1;
        let free = |&p: &usize| map.pieces[p].after.is_none();
        let free: Vec<usize> = who.iter().copied().filter(free).collect();
        let targets = if free.is_empty() {
            Vec::new()
        } else {
            targets(map)
        };
        if !targets.is_empty() {
            for (n, &p) in free.iter().enumerate() {
                map.pieces[p].after = Some((targets[n % targets.len()], 0, 0));
                // The best range against this enemy, not the last.
                holds[p] = None;
            }
            group.roll(&free, (ships, of, holds), map, rng);
            group.give(&free, map);
        } else if group.steps % 2 == 0 && !first {
            group.places.clear();
            group.roll(who, (ships, of, holds), map, rng);
            group.give(who, map);
        } else {
            group.give(who, map);
        }
    }

    /// Piece `e` is gone, and with it the places there.
    pub(super) fn gone(&mut self, e: usize) {
        for group in self.sides.iter_mut().chain(self.led.values_mut()) {
            group.places.remove(&e);
        }
    }
}
