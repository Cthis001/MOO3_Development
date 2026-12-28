//! Which shots of a space battle are shown (`0x470a30`, `0x53cd00`). The
//! original does not draw every gun's. All the shots that the ships of one
//! design in a ring of a task force fire at those of one design in another at
//! one moment, and that look and do the same, are counted. A few stand for
//! them all, and those go off one by one over two seconds, each between ships
//! of the two rings, of any design, picked at random. The
//! notes are in `docs/reverse-engineering/combat-and-columns.md` ("The
//! shots").

use std::collections::BTreeMap;

use moo3_core::GameRng;
use moo3_sim::film::{struck, ActorKind, Film, Happening};

/// Seconds a volley's shots are spread over (`0x90d100`).
const SPREAD: f32 = 2.0;
/// Seconds a ship and a fighter are still there once lost: the least they
/// take to go.
const SHIP_GOES: f32 = 1.0;
const FIGHTER_GOES: f32 = 0.15;

/// A shot as it is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fired {
    /// Seconds into the battle.
    pub at: f32,
    pub from: usize,
    pub to: usize,
    pub visual: u16,
    /// What it does ([`struck`]).
    pub struck: u8,
}

/// Those that fire and are hit as one, by their side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    /// A ring of a task force.
    Ring(u8, usize, u8),
    /// The fighters launched from a task force or planet at one time.
    Wing(u8, usize, i64),
    Planet(usize),
}

fn group(film: &Film, i: usize) -> Option<Group> {
    let a = film.actors.get(i)?;
    Some(match a.kind {
        ActorKind::Ship { ring, .. } => Group::Ring(a.side, a.piece, ring),
        ActorKind::Fighter { from, at, .. } => {
            let home = film.actors.get(from).map_or(a.piece, |f| f.piece);
            Group::Wing(a.side, home, at)
        }
        ActorKind::Planet { .. } => Group::Planet(i),
    })
}

/// What sets a ship or fighter apart in its [`Group`] when shots are
/// counted, as the first eight bytes of the original's stack do: its design,
/// or for a fighter whether it is the first of its bay's.
fn stack(film: &Film, i: usize) -> Option<(u32, u16)> {
    Some(match film.actors.get(i)?.kind {
        ActorKind::Ship { owner, design, .. } => (owner.0, design),
        ActorKind::Fighter { first, .. } => (0, u16::from(first)),
        ActorKind::Planet { .. } => (0, 0),
    })
}

/// How many are shown for `count` shots: all when they ended a ship or
/// fighter.
fn shown(count: u32, last: bool) -> f32 {
    match count {
        0 => 1.0,
        _ if last => count as f32,
        1..=50 => (count / 10 + 1) as f32,
        51..=200 => ((count - 50) / 40 + 6) as f32,
        _ => 10.0 + ((count - 200) as f32).ln(),
    }
}

/// The shots to show, in the order they go off. `ends` is when each actor
/// is gone and whether it got away.
pub fn fired(film: &Film, ends: &[Option<(f32, bool)>]) -> Vec<Fired> {
    let mut members: BTreeMap<Group, Vec<usize>> = BTreeMap::new();
    for i in 0..film.actors.len() {
        if let Some(g) = group(film, i) {
            members.entry(g).or_default().push(i);
        }
    }
    let end = |i: usize| ends.get(i).copied().flatten();
    // One of a group that is there at `at`, or else one that is just going.
    let one = |g: Group, at: f32, rng: &mut GameRng| {
        let all = members.get(&g).map_or(&[][..], Vec::as_slice);
        let there: Vec<usize> = (all.iter().copied())
            .filter(|&i| end(i).is_none_or(|e| at < e.0))
            .collect();
        let goes = match g {
            Group::Wing(..) => FIGHTER_GOES,
            _ => SHIP_GOES,
        };
        let going = |&i: &usize| end(i).is_some_and(|e| !e.1 && at < e.0 + goes);
        let of: Vec<usize> = if there.is_empty() {
            all.iter().copied().filter(going).collect()
        } else {
            there
        };
        (!of.is_empty()).then(|| of[rng.below(of.len() as u64) as usize])
    };
    let mut out = Vec::new();
    for moment in film.events.chunk_by(|a, b| a.0 == b.0) {
        let mut volleys: BTreeMap<_, u32> = BTreeMap::new();
        for &(_, what) in moment {
            let Happening::Shot {
                from,
                to,
                visual,
                struck,
                by,
                count,
            } = what
            else {
                continue;
            };
            let (Some(a), Some(b)) = (group(film, from), group(film, to)) else {
                continue;
            };
            // What misses a planet hits its shield.
            let struck = match b {
                Group::Planet(_) if struck == struck::MISS => struck::SHIELD,
                _ => struck,
            };
            let stacks = (stack(film, from), stack(film, to));
            let what = (visual, by, struck);
            *volleys.entry((a, b, stacks, what)).or_default() += count;
        }
        let t = moment[0].0;
        for (n, ((a, b, _, (visual, _, struck)), count)) in volleys.into_iter().enumerate() {
            // Its own dice, so a battle looks the same each time it is shown.
            let mut rng = GameRng::new(((t as u64) << 16 | n as u64) ^ 0x53cd_0000);
            let shots = shown(count, struck & struck::LAST != 0);
            let every = SPREAD / shots;
            // They all start late by a part of the time between two.
            let late = rng.below((every * 100.0).round().max(1.0) as u64) as f32 / 100.0;
            for k in 0..shots.ceil() as u32 {
                let at = t as f32 / 100.0 + late + k as f32 * every;
                let ships = (one(a, at, &mut rng), one(b, at, &mut rng));
                if let (Some(from), Some(to)) = ships {
                    out.push(Fired {
                        at,
                        from,
                        to,
                        visual,
                        struck,
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use moo3_core::EmpireId;
    use moo3_sim::battle_orders::Party;
    use moo3_sim::film::Actor;

    #[test]
    fn a_few_stand_for_many() {
        let few = [1, 9, 10, 50, 51, 90, 200, 201, 400].map(|n| shown(n, false));
        assert_eq!(
            few,
            [1.0, 1.0, 2.0, 6.0, 6.0, 7.0, 9.0, 10.0, 10.0 + 200f32.ln()]
        );
        assert_eq!(shown(37, true), 37.0);
    }

    fn actor(side: u8, ring: u8) -> Actor {
        Actor {
            side,
            piece: usize::from(side),
            party: Party::Planet(0),
            kind: ActorKind::Ship {
                owner: EmpireId(u32::from(side)),
                design: 0,
                ring,
            },
        }
    }

    /// Three ships of a ring fire at once at two of another's.
    fn film() -> Film {
        let shot = |from, to, struck, count| Happening::Shot {
            from,
            to,
            visual: 101,
            struck,
            by: 5,
            count,
        };
        Film {
            actors: [(0, 0), (0, 0), (0, 0), (1, 0), (1, 0), (1, 1)]
                .map(|(side, ring)| actor(side, ring))
                .into(),
            events: vec![
                (500, shot(0, 3, struck::HULL, 20)),
                (500, shot(1, 4, struck::HULL, 15)),
                (500, shot(2, 4, struck::MISS, 3)),
            ],
            ..Film::default()
        }
    }

    #[test]
    fn a_volley_goes_off_over_two_seconds_from_ship_to_ship() {
        let film = film();
        let shots = fired(&film, &[None; 6]);
        let hits: Vec<&Fired> = shots.iter().filter(|s| s.struck != struck::MISS).collect();
        // 35 hits are shown as four, half a second apart, and the misses as
        // one.
        assert_eq!((hits.len(), shots.len()), (4, 5));
        assert!((5.0..5.5).contains(&hits[0].at), "{shots:?}");
        assert!(hits
            .windows(2)
            .all(|w| (w[1].at - w[0].at - 0.5).abs() < 0.001));
        assert!(shots.iter().all(|s| s.from < 3 && (3..5).contains(&s.to)));
        assert_eq!(shots, fired(&film, &[None; 6]));
    }

    #[test]
    fn each_design_hit_or_firing_shows_its_own() {
        let mut film = film();
        // The same 35 hits, but the two ships hit are of two designs: 20
        // are shown as three and 15 as two, still from any ship to any.
        if let ActorKind::Ship { design, .. } = &mut film.actors[4].kind {
            *design = 1;
        }
        let hits = |film: &Film| {
            let shots = fired(film, &[None; 6]);
            shots.iter().filter(|s| s.struck == struck::HULL).count()
        };
        assert_eq!(hits(&film), 5);
        // And so do two that fire.
        film.actors[4].kind = film.actors[3].kind;
        if let ActorKind::Ship { design, .. } = &mut film.actors[1].kind {
            *design = 1;
        }
        assert_eq!(hits(&film), 5);
    }

    #[test]
    fn the_first_fighter_of_a_bay_shows_its_own() {
        let mut film = film();
        let hits = |film: &Film| {
            let shots = fired(film, &[None; 6]);
            shots.iter().filter(|s| s.struck == struck::HULL).count()
        };
        for (i, first) in [(3, false), (4, false)] {
            film.actors[i].kind = ActorKind::Fighter {
                from: 5,
                at: 100,
                first,
            };
        }
        assert_eq!(hits(&film), 4);
        film.actors[3].kind = ActorKind::Fighter {
            from: 5,
            at: 100,
            first: true,
        };
        assert_eq!(hits(&film), 5);
    }

    #[test]
    fn nothing_is_shown_at_ships_that_are_gone() {
        let film = film();
        let mut ends = [None; 6];
        ends[3] = Some((5.0, false));
        assert!(fired(&film, &ends).iter().all(|s| s.to == 4));
        // The ring's last goes at the same time: it is hit while it goes.
        ends[4] = Some((5.0, false));
        assert!(fired(&film, &ends).iter().all(|s| s.at < 6.0));
        // The shooters got away.
        ends = [None; 6];
        ends[..3].fill(Some((5.0, true)));
        assert!(fired(&film, &ends).is_empty());
    }

    #[test]
    fn a_miss_at_a_planet_shows_on_its_shield() {
        let mut film = film();
        film.actors[4].kind = ActorKind::Planet {
            owner: EmpireId(1),
            index: 0,
        };
        let shots = fired(&film, &[None; 6]);
        assert!(shots.iter().all(|s| s.struck != struck::MISS));
        assert!(shots.iter().any(|s| s.struck == struck::SHIELD));
    }
}
