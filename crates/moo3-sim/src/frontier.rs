//! An empire's border and threatened stars (empire `+0x37c` and `+0x36c`)
//! and the other empires' systems met inside them (`+0x38c`), with the
//! marks on the lanes they come from (lane `+0x10` and `+0x14`). They are
//! kept, not worked out afresh: a star enters or leaves a set only when an
//! empire explores a star, gets its first planet at one or loses its last.
//! See `docs/reverse-engineering/ai.md`, "Border and threatened stars".

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x6d5620: Whether a star is on an empire's border or threatened.
// - 0x6d56b0: Whether a star is on an empire's border or threatened.

use std::collections::VecDeque;

use moo3_core::{EmpireId, StarId};

use crate::empire::Empire;
use crate::fog::Fog;
use crate::galaxy::Galaxy;
use crate::trade_stars::Owners;

/// How many stars out a walk may go, its first star included (`10` in
/// every outside call of star slots 39, 40 and 48 to 50).
const REACH: u32 = 10;

fn insert(set: &mut Vec<StarId>, star: usize) {
    let star = StarId(star as u32);
    if let Err(i) = set.binary_search(&star) {
        set.insert(i, star);
    }
}

fn remove(set: &mut Vec<StarId>, star: usize) {
    if let Ok(i) = set.binary_search(&StarId(star as u32)) {
        set.remove(i);
    }
}

/// Lanes and wormholes from each star: (link id, the far star). A
/// wormhole's id follows the lanes'. Off-road links never count (lane slot
/// 15).
fn links_of(g: &Galaxy) -> Vec<Vec<(usize, usize)>> {
    let n = g.stars.len();
    let mut out = vec![Vec::new(); n];
    let lanes = g.lanes.iter().map(|l| (l.from, l.to));
    let holes = g.wormholes.iter().map(|w| (w.a, w.b));
    for (id, (a, b)) in lanes.chain(holes).enumerate() {
        let (a, b) = (a.0 as usize, b.0 as usize);
        if a != b && a < n && b < n {
            out[a].push((id, b));
            out[b].push((id, a));
        }
    }
    out
}

struct Walker<'a> {
    links: Vec<Vec<(usize, usize)>>,
    /// By star, a bit for each empire with a planet of its own there.
    owners: Vec<u64>,
    fog: &'a mut Fog,
    empires: &'a mut [Empire],
}

impl<'a> Walker<'a> {
    fn new(
        galaxy: &Galaxy,
        fog: &'a mut Fog,
        empires: &'a mut [Empire],
        mut owners: Vec<u64>,
    ) -> Self {
        let count = galaxy.lanes.len() + galaxy.wormholes.len();
        fog.enclosed.resize(count, 0);
        fog.clear.resize(count, 0);
        owners.resize(galaxy.stars.len(), 0);
        Walker {
            links: links_of(galaxy),
            owners,
            fog,
            empires,
        }
    }

    fn explored(&self, e: u32, star: usize) -> bool {
        self.fog.is_explored(EmpireId(e), StarId(star as u32))
    }

    fn own(&self, e: u32, star: usize) -> bool {
        self.owners[star] & (1 << e) != 0
    }

    fn foreign(&self, e: u32, star: usize) -> bool {
        self.owners[star] & !(1 << e) != 0
    }

    fn clear(&self, e: u32, lane: usize) -> bool {
        self.fog.clear[lane] & (1 << e) != 0
    }

    /// Lane slot 4, of either end.
    fn known(&self, e: u32, star: usize, far: usize) -> bool {
        self.explored(e, star) || self.explored(e, far)
    }

    /// Star slot 35 (`0x6d5620`): a lane is unknown or not enclosed.
    fn is_border(&self, e: u32, star: usize) -> bool {
        self.links[star]
            .iter()
            .any(|&(l, far)| self.fog.enclosed[l] & (1 << e) == 0 || !self.known(e, star, far))
    }

    /// Star slot 36 (`0x6d56b0`): a lane is unknown, or not enclosed clear
    /// of other empires.
    fn is_threatened(&self, e: u32, star: usize) -> bool {
        self.links[star]
            .iter()
            .any(|&(l, far)| !self.clear(e, l) || !self.known(e, star, far))
    }

    /// Slots 48 and 49 take a star out of the sets it no longer belongs in.
    fn settle(&mut self, e: u32, star: usize) {
        let (threatened, border) = (self.is_threatened(e, star), self.is_border(e, star));
        if let Some(m) = self.empires.get_mut(e as usize) {
            if !threatened {
                remove(&mut m.threatened_stars, star);
            }
            if !border {
                remove(&mut m.border_stars, star);
            }
        }
    }

    /// Star slot 44 (`0x6d6370`): does every way on from `star` reach one
    /// of the empire's systems, a dead end or a star already on the way?
    /// The second value says whether another empire's system was met. It
    /// stops at the first way that does not; the original walks on, which
    /// changes nothing that is read.
    fn walk(&self, e: u32, star: usize, depth: u32, path: &mut Vec<usize>) -> (bool, bool) {
        if !self.explored(e, star) {
            return (false, false);
        }
        let mut met = self.foreign(e, star);
        if self.own(e, star) {
            return (true, met);
        }
        if depth == 0 {
            return (false, met);
        }
        path.push(star);
        let mut reached = true;
        for &(lane, far) in &self.links[star] {
            if self.clear(e, lane) || path.contains(&far) {
                continue;
            }
            let (r, m) = self.walk(e, far, depth - 1, path);
            met |= m;
            if !r {
                reached = false;
                break;
            }
        }
        path.pop();
        (reached, met)
    }

    /// Mark one of an empire's lanes as its walk came out.
    fn judge_lane(&mut self, e: u32, star: usize, lane: usize, far: usize) {
        if self.clear(e, lane) {
            return;
        }
        match self.walk(e, far, REACH - 1, &mut vec![star]) {
            (true, false) => self.mark_clear(e, star, Some(lane), REACH, &mut Vec::new()),
            (true, true) => self.mark_enclosed(e, star, lane),
            _ => {}
        }
    }

    /// Star slot 48 (`0x6d69d0`) from a system of the empire's along one
    /// lane.
    fn judge(&mut self, e: u32, star: usize, lane: usize, far: usize) {
        self.judge_lane(e, star, lane, far);
        self.settle(e, star);
    }

    /// Star slot 49 (`0x6d6c70`): everything out to the empire's systems is
    /// enclosed with no other empire inside.
    fn mark_clear(
        &mut self,
        e: u32,
        star: usize,
        only: Option<usize>,
        depth: u32,
        path: &mut Vec<usize>,
    ) {
        if !self.explored(e, star) {
            return;
        }
        if depth != REACH && self.own(e, star) {
            self.settle(e, star);
            return;
        }
        path.push(star);
        for (lane, far) in self.links[star].clone() {
            if only.is_some_and(|o| o != lane) || self.clear(e, lane) {
                continue;
            }
            self.fog.clear[lane] |= 1 << e;
            self.fog.enclosed[lane] |= 1 << e;
            if depth > 1 && !path.contains(&far) {
                self.mark_clear(e, far, None, depth - 1, path);
            }
        }
        path.pop();
    }

    /// The stars a walk that turns back at the empire's own systems and at
    /// stars it has not explored passes through, from `start` (by one lane
    /// only when `only` names it), nearest first. `step` is told each star
    /// and, for a star walked on from, each lane there.
    fn spread(
        &mut self,
        e: u32,
        start: usize,
        only: Option<usize>,
        mut step: impl FnMut(&mut Self, usize, Option<(usize, usize)>) -> bool,
    ) {
        let mut seen = vec![false; self.links.len()];
        seen[start] = true;
        let mut queue = VecDeque::from([(start, REACH)]);
        while let Some((star, depth)) = queue.pop_front() {
            if !self.explored(e, star) {
                continue;
            }
            step(self, star, None);
            if depth != REACH && self.own(e, star) {
                continue;
            }
            for (lane, far) in self.links[star].clone() {
                if depth == REACH && only.is_some_and(|o| o != lane) {
                    continue;
                }
                if step(self, star, Some((lane, far))) && depth > 1 && !seen[far] {
                    seen[far] = true;
                    queue.push_back((far, depth - 1));
                }
            }
        }
    }

    /// Star slot 50 (`0x6d6e50`): the same as slot 49 with another empire
    /// inside. The other empires' systems on the way are noted.
    fn mark_enclosed(&mut self, e: u32, start: usize, only: usize) {
        let mut reached = Vec::new();
        self.spread(e, start, Some(only), |w, star, lane| {
            if let Some((lane, _)) = lane {
                w.fog.enclosed[lane] |= 1 << e;
            } else if w.own(e, star) {
                if star != start {
                    reached.push(star);
                }
            } else if w.foreign(e, star) {
                if let Some(m) = w.empires.get_mut(e as usize) {
                    insert(&mut m.met_stars, star);
                }
            }
            true
        });
        for star in reached {
            if !self.is_border(e, star) {
                if let Some(m) = self.empires.get_mut(e as usize) {
                    remove(&mut m.border_stars, star);
                }
            }
        }
    }

    /// Star slot 39 (`0x6d5a40`): another empire came near, so the
    /// empire's lanes around `start` are no longer clear. The empire's
    /// systems it passes are added to the threatened ones when their lanes
    /// say they are not: that is `start` itself, read before its lanes
    /// change. The systems at the far ends are read after, so this never
    /// adds them.
    fn unclear(&mut self, e: u32, start: usize, only: Option<usize>) {
        if e >= 32 {
            return;
        }
        self.spread(e, start, only, |w, star, lane| {
            if let Some((lane, _)) = lane {
                w.fog.clear[lane] &= !(1 << e);
            } else if w.own(e, star) && !w.is_threatened(e, star) {
                if let Some(m) = w.empires.get_mut(e as usize) {
                    insert(&mut m.threatened_stars, star);
                }
            }
            true
        });
    }

    /// Star slot 40 (`0x6d5d80`): the empire's systems that lanes not yet
    /// clear lead to from `start` have those lanes judged again.
    fn look_again(&mut self, e: u32, start: usize) {
        let mut ends = Vec::new();
        self.spread(e, start, None, |w, star, lane| {
            let Some((lane, far)) = lane else { return true };
            if w.clear(e, lane) {
                return false;
            }
            if far != start && w.own(e, far) {
                ends.push((far, lane, star));
            }
            true
        });
        for (star, lane, far) in ends {
            self.judge(e, star, lane, far);
        }
    }

    /// Star slots 44 and 47 with slot 38's flag: every other empire within
    /// reach of the new system has its lanes there unmarked, along the way
    /// the walk came. Past a star the empire has not explored the walk goes
    /// on over lanes of any kind.
    fn tell_others(&mut self, e: u32, start: usize) {
        let mut seen = vec![[false; 2]; self.links.len()];
        seen[start] = [true; 2];
        let first = self.links[start].clone();
        let mut queue: VecDeque<_> = first
            .into_iter()
            .filter(|&(lane, _)| !self.clear(e, lane))
            .map(|(lane, far)| (far, lane, REACH - 1, false))
            .collect();
        while let Some((star, came, depth, wild)) = queue.pop_front() {
            let wild = wild || !self.explored(e, star);
            for o in (0..32).filter(|&o| o != e) {
                if self.own(o, star) {
                    self.unclear(o, star, Some(came));
                }
            }
            if self.own(e, star)
                || depth == 0
                || std::mem::replace(&mut seen[star][usize::from(wild)], true)
            {
                continue;
            }
            for (lane, far) in self.links[star].clone() {
                if lane != came && far != start && (wild || !self.clear(e, lane)) {
                    queue.push_back((far, lane, depth - 1, wild));
                }
            }
        }
    }

    /// Star slot 38 (`0x6d5860`): the empire's first planet at a star.
    fn gained(&mut self, e: u32, star: usize) {
        for o in (0..32).filter(|&o| o != e) {
            if self.own(o, star) {
                self.unclear(o, star, None);
            }
        }
        self.tell_others(e, star);
        for (lane, far) in self.links[star].clone() {
            self.judge_lane(e, star, lane, far);
        }
        let (threatened, border) = (self.is_threatened(e, star), self.is_border(e, star));
        if let Some(m) = self.empires.get_mut(e as usize) {
            if threatened {
                insert(&mut m.threatened_stars, star);
            }
            if border {
                insert(&mut m.border_stars, star);
            }
        }
    }
}

/// Star slot 37 (`0x6d5740`): the empire knows every lane and wormhole of the
/// star, and each is enclosed, so it leads only to its own systems.
pub fn inside(g: &Galaxy, fog: &Fog, me: EmpireId, star: StarId) -> bool {
    let lanes = g.lanes.iter().map(|l| (l.from, l.to));
    let holes = g.wormholes.iter().map(|w| (w.a, w.b));
    let mut links = lanes.chain(holes).enumerate();
    links.all(|(id, (a, b))| {
        let enclosed = fog.enclosed.get(id).is_some_and(|m| m & (1 << me.0) != 0);
        (a != star && b != star)
            || a == b
            || enclosed && (fog.is_explored(me, a) || fog.is_explored(me, b))
    })
}

/// The homes of a new game. The function that makes one (`0x4062d0`) ends
/// with star slot 38, one empire after another, so each home is a border and
/// a threatened star from the first turn, and an empire sees the homes made
/// before its own. The homes must be explored.
pub fn new_homes(galaxy: &Galaxy, fog: &mut Fog, empires: &mut [Empire]) {
    let homes: Vec<(u32, usize)> = empires
        .iter()
        .filter_map(|e| Some((e.id.0, e.home?.0 as usize)))
        .filter(|&(e, star)| e < 32 && star < galaxy.stars.len())
        .collect();
    // Nothing was near when they were explored.
    fog.news
        .retain(|&(e, star)| !homes.contains(&(e.0, star.0 as usize)));
    let mut w = Walker::new(galaxy, fog, empires, Vec::new());
    for (e, star) in homes {
        w.owners[star] |= 1 << e;
        w.gained(e, star);
    }
}

/// Bring the sets and marks up to date after a step of the turn: the stars
/// explored in it (star slot 52 ends with slot 40), then each star where an
/// empire lost its last planet (system slot 6, slot 41) or got its first
/// (system slot 74, slot 38). `before`, `now` and `known` are as for
/// [`crate::trade_stars::note_shared`]: a new empire's home star does not
/// count.
pub fn update(
    galaxy: &Galaxy,
    fog: &mut Fog,
    empires: &mut [Empire],
    before: &Owners,
    now: &Owners,
    known: usize,
) {
    let news = std::mem::take(&mut fog.news);
    if news.is_empty() && before == now {
        return;
    }
    let mask = |o: &Vec<Option<EmpireId>>| {
        let ids = o.iter().flatten().filter(|o| o.0 < 64);
        ids.fold(0u64, |m, o| m | 1 << o.0)
    };
    let owners = now.iter().map(mask).collect();
    let mut w = Walker::new(galaxy, fog, empires, owners);
    for (e, star) in news {
        if e.0 < 32 && (star.0 as usize) < w.links.len() {
            w.look_again(e.0, star.0 as usize);
        }
    }
    for (star, (was, is)) in before.iter().zip(now).enumerate() {
        if was == is || star >= w.links.len() {
            continue;
        }
        let (was, is) = (mask(was), mask(is));
        for e in (0..32).filter(|e| was & !is & (1 << e) != 0) {
            w.look_again(e, star);
        }
        for e in (0..32).filter(|e| is & !was & (1 << e) != 0) {
            let born = e as usize >= known;
            let home = w.empires.get(e as usize).and_then(|m| m.home);
            if !(born && home == Some(StarId(star as u32))) {
                w.gained(e, star);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::empire::Controller;
    use crate::galaxy::Star;
    use crate::lanes::Lane;

    const A: Option<EmpireId> = Some(EmpireId(0));
    const B: Option<EmpireId> = Some(EmpireId(1));

    struct Map {
        galaxy: Galaxy,
        fog: Fog,
        empires: Vec<Empire>,
        owners: Owners,
    }

    impl Map {
        /// `n` stars, all explored by both empires but those in `dark`.
        fn new(n: u32, lanes: &[(u32, u32)], dark: &[u32]) -> Map {
            let mut galaxy = Galaxy::default();
            for i in 0..n {
                galaxy.stars.push(Star {
                    id: StarId(i),
                    position: Default::default(),
                    height: Default::default(),
                    kind: crate::galaxy::StarKind::Normal,
                });
                galaxy.systems.push(None);
            }
            for &(a, b) in lanes {
                galaxy.lanes.push(Lane {
                    from: StarId(a),
                    to: StarId(b),
                    level: 0,
                });
            }
            let mut fog = Fog::new(&galaxy);
            for e in 0..2 {
                for s in (0..n).filter(|s| !dark.contains(s)) {
                    fog.explore(&mut galaxy, EmpireId(e), StarId(s));
                }
            }
            fog.news.clear();
            let make = |i| Empire::new(EmpireId(i), String::new(), Controller::Ai, 0, None);
            Map {
                galaxy,
                fog,
                empires: (0..2).map(make).collect(),
                owners: vec![Vec::new(); n as usize],
            }
        }

        fn update(&mut self, before: &Owners) {
            let (g, e) = (&self.galaxy, &mut self.empires);
            update(g, &mut self.fog, e, before, &self.owners, 2);
        }

        fn own(&mut self, star: usize, owner: Option<EmpireId>) {
            let before = self.owners.clone();
            self.owners[star] = vec![owner];
            self.update(&before);
        }

        fn sets(&self, e: usize) -> (Vec<u32>, Vec<u32>) {
            let list = |s: &[StarId]| s.iter().map(|s| s.0).collect();
            let e = &self.empires[e];
            (list(&e.border_stars), list(&e.threatened_stars))
        }
    }

    #[test]
    fn a_long_way_out_is_a_border() {
        // 0 - 1 - 2 ... - 12: the way on from 2 is longer than the walk.
        let lanes: Vec<(u32, u32)> = (0..12).map(|i| (i, i + 1)).collect();
        let mut m = Map::new(13, &lanes, &[]);
        m.own(0, A);
        assert_eq!(m.sets(0), (vec![0], vec![0]));
        // The lane between them closes, and 0 has no other.
        m.own(2, A);
        assert_eq!(m.sets(0), (vec![2], vec![2]));
    }

    /// To a colony ship a star counts as inside its empire only when its
    /// lanes lead to the empire's own systems, not as soon as they are known
    /// (network protocol 123).
    #[test]
    fn a_known_star_with_an_open_way_out_is_not_inside_for_settlers() {
        // 0 - 1 - 2 ... - 12, every star explored.
        let lanes: Vec<(u32, u32)> = (0..12).map(|i| (i, i + 1)).collect();
        let mut m = Map::new(13, &lanes, &[]);
        m.own(0, A);
        let interior = |m: &Map, by_older_rule: bool| {
            let me = EmpireId(0);
            let stars = (0..13).map(StarId);
            let inside: Vec<bool> = stars.map(|s| inside(&m.galaxy, &m.fog, me, s)).collect();
            let map = crate::settling::Map {
                systems: &m.galaxy.systems,
                links: &crate::settling::links(&m.galaxy, &Default::default()),
                fog: &m.fog,
                diplomacy: &Default::default(),
                home: None,
                inside: (!by_older_rule).then_some(inside.as_slice()),
                unexplored: crate::settling::Unexplored::Never,
            };
            map.report(&vec![Vec::new(); 13], me, 1).interior
        };
        assert!(!interior(&m, false));
        assert!(interior(&m, true));
        // A colony at 2 closes the way.
        m.own(2, A);
        assert!(interior(&m, false));
    }

    /// Beside a star it has not explored a computer empire shuns a planet when
    /// it has met the empire whose number is the colony's place there, not the
    /// colony's owner (network protocol 126). In 1.3 by its owner.
    #[test]
    fn a_colony_at_an_unexplored_neighbour_counts_by_its_place() {
        use crate::settling::Unexplored::{ByOwner, ByPlace, Never};
        let mut m = Map::new(3, &[(0, 1), (1, 2)], &[2]);
        let me = EmpireId(1);
        let mut present = vec![Vec::new(); 3];
        present[2] = vec![(EmpireId(3), true)];
        let near = |m: &Map, met: Option<u32>, present: &crate::settling::Present, unexplored| {
            use crate::diplomacy::{Diplomacy, Relation, Stance};
            let mut diplomacy = Diplomacy::default();
            diplomacy.relations.extend(met.map(|other| Relation {
                empires: (EmpireId(other.min(1)), EmpireId(other.max(1))),
                stance: Stance::Neutral,
                contact: 1,
                relation: 0,
                base: 0,
                change: 0,
                war_turns: 0,
                peace_turns: 0,
                sides: Default::default(),
                war_declaration: None,
                peace: None,
                treaty: None,
                pronouncements: Vec::new(),
                trade: Vec::new(),
                trade_mult: moo3_core::Fixed::ONE,
            }));
            let map = crate::settling::Map {
                systems: &m.galaxy.systems,
                links: &crate::settling::links(&m.galaxy, &Default::default()),
                fog: &m.fog,
                diplomacy: &diplomacy,
                home: None,
                inside: None,
                unexplored,
            };
            map.report(present, me, 1).enemy_near
        };
        // It is the first there, so empire 0 is asked about, not empire 3.
        assert!(near(&m, Some(0), &present, ByPlace));
        assert!(!near(&m, Some(3), &present, ByPlace));
        assert!(!near(&m, None, &present, ByPlace));
        assert!(!near(&m, Some(0), &present, Never), "the older rule");
        // In 1.3 its owner is.
        assert!(near(&m, Some(3), &present, ByOwner));
        assert!(!near(&m, Some(0), &present, ByOwner));
        assert!(!near(&m, None, &present, ByOwner));
        // An outpost does not count, and an explored star needs no contact.
        present[2][0].1 = false;
        assert!(!near(&m, Some(0), &present, ByPlace));
        assert!(!near(&m, Some(3), &present, ByOwner));
        present[2][0].1 = true;
        m.fog.explore(&mut m.galaxy, me, StarId(2));
        assert!(near(&m, None, &present, ByPlace));
        assert!(near(&m, None, &present, ByOwner));
    }

    #[test]
    fn a_neighbour_inside_threatens() {
        // 0 - 1 - 2 and 1 - 3, both dead ends.
        let mut m = Map::new(4, &[(0, 1), (1, 2), (1, 3)], &[]);
        m.own(0, A);
        assert_eq!(m.sets(0), (vec![], vec![]));
        // The neighbour comes to 2: both are threatened, neither open.
        m.own(2, B);
        assert_eq!(m.sets(0), (vec![], vec![0]));
        assert_eq!(m.sets(1), (vec![], vec![2]));
        assert_eq!(m.empires[1].met_stars, [StarId(0)]);
        m.own(3, A);
        assert_eq!(m.sets(0), (vec![], vec![0, 3]));
        // Nothing takes them out while the neighbour is there, nor when it
        // has gone, until the lanes are looked at again.
        m.own(2, None);
        assert_eq!(m.sets(0), (vec![], vec![0, 3]));
    }

    #[test]
    fn a_new_games_homes_are_borders_and_threatened() {
        // 0 - 1 - 2, each empire at an end with only its home explored.
        let mut m = Map::new(3, &[(0, 1), (1, 2)], &[0, 1, 2]);
        for (e, star) in [(0, 0), (1, 2)] {
            m.fog.explore(&mut m.galaxy, EmpireId(e), StarId(star));
            m.empires[e as usize].home = Some(StarId(star));
        }
        new_homes(&m.galaxy, &mut m.fog, &mut m.empires);
        assert_eq!(m.sets(0), (vec![0], vec![0]));
        assert_eq!(m.sets(1), (vec![2], vec![2]));
        assert_eq!((&m.fog.clear, &m.fog.enclosed), (&vec![0; 2], &vec![0; 2]));
        assert!(m.fog.news.is_empty());
    }

    #[test]
    fn exploring_closes_a_border() {
        let mut m = Map::new(2, &[(0, 1)], &[1]);
        m.own(0, A);
        assert_eq!(m.sets(0), (vec![0], vec![0]));
        let before = m.owners.clone();
        m.fog.explore(&mut m.galaxy, EmpireId(0), StarId(1));
        m.update(&before);
        assert_eq!(m.sets(0), (vec![], vec![]), "a dead end");
    }

    #[test]
    fn a_shared_system_is_threatened() {
        let mut m = Map::new(2, &[(0, 1)], &[]);
        m.own(0, A);
        let before = m.owners.clone();
        m.owners[0].push(B);
        m.update(&before);
        assert_eq!(m.sets(0).1, [0], "read before its lanes change");
    }
}
