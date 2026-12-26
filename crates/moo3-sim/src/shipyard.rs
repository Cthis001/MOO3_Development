//! A planet's ship queue (plan 3.9): what an order to build ships costs,
//! how build points move the queue along, and what a finished item makes.
//!
//! The ship queue is the colony's queue 1 (colony `+0x34`), paid from
//! spending category 2. See `docs/reverse-engineering/ships-and-task-forces.md`.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x665b60: A technology's queue list: adds the areas (case 2).
// - 0x667300: Finished queue items leave the queue, or an item is moved in it.
// - 0x6ac820: Finished queue items leave the queue, or an item is moved in it.

use moo3_core::{Fixed, StableHash, StateHasher};

/// Most ships one queue item builds (`0x666e70` treats 0 or more than 10
/// as 1).
pub const MAX_BATCH: u8 = 10;

/// One item in a ship queue (a `0x28`-byte queue entry).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BuildItem {
    /// Index into the owner's designs (entry id, type 1).
    pub design: u16,
    /// Ships to build, 1 to 10 (for ships the high half of entry
    /// `+0x24`).
    pub count: u8,
    /// Build points needed (entry `+0x10`).
    pub cost: i64,
    /// Turns it takes at least (entry `+0x14`); 1 for ships.
    pub min_turns: i64,
    /// Turns it has had points (entry `+0x18`).
    pub turns: i64,
    /// Build points put in (entry `+0x1c` low).
    pub progress: i64,
    /// A building: its technology and placement code (see
    /// `crate::planet_buildings::place_code`); `design` is then unused.
    pub building: Option<(crate::modifiers::Tag, u32)>,
    /// Ground units (in the military queue with the ships): `design` is
    /// the unit type.
    pub troop: bool,
    /// The planet's own governor ordered it (entry `+0x20`, who placed
    /// the order: a planet's governor gives its planet, a person 0). The
    /// governor keeps at most two of its own in the improvement queue,
    /// and ranks the others 500 higher.
    pub governor: bool,
    /// An economy area's region (placement code `0x020000RR`, entry
    /// `+0x24`), chosen when it is queued (see [`crate::zoning`]).
    pub region: Option<u8>,
    /// The owner has it marked to be scrapped (entry `+0x30`, see
    /// `Command::ScrapBuild`): it goes once the turn's orders are in, so
    /// no item keeps it from one turn to the next.
    pub scrap: bool,
}

impl StableHash for BuildItem {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u32(u32::from(self.design));
        h.u8(self.count);
        h.i64(self.cost);
        h.i64(self.min_turns);
        h.i64(self.turns);
        h.i64(self.progress);
        if let Some((t, code)) = self.building {
            h.bytes(&t.0);
            h.u32(code);
        }
        if self.troop {
            h.u8(b'T');
        }
        if self.governor {
            h.u8(b'G');
        }
        if let Some(r) = self.region {
            h.u8(b'R');
            h.u8(r);
        }
        if self.scrap {
            h.u8(b'S');
        }
    }
}

impl BuildItem {
    /// A new item for `count` ships of a design whose cost is
    /// `design_cost` (`0x665140`, `0x664a70`). `build_add` and `build_mul`
    /// are the owner's `mBuildAU` modifiers.
    pub fn new(
        design: u16,
        count: u8,
        design_cost: Fixed,
        build_add: Fixed,
        build_mul: Fixed,
    ) -> Self {
        let count = if count == 0 || count > MAX_BATCH {
            1
        } else {
            count
        };
        Self {
            design,
            count,
            cost: batch_cost(ship_cost(design_cost, build_add, build_mul), count),
            min_turns: 1,
            turns: 0,
            progress: 0,
            building: None,
            troop: false,
            governor: false,
            region: None,
            scrap: false,
        }
    }
}

/// One ship's cost (`0x664a70`, type 1): the design's cost plus the
/// `mBuildAU` additions, times its multipliers, each step at least 0, then
/// truncated. A result of 0 falls back to the design's cost, rounded.
/// The planet's `+0x28`, the Heavy Foot of Government, comes after the
/// multipliers; [`crate::Empire::effects`] makes it one of them.
pub fn ship_cost(design_cost: Fixed, add: Fixed, mul: Fixed) -> i64 {
    let v = (design_cost.max(Fixed::ZERO) + add).max(Fixed::ZERO) * mul;
    let v = v.max(Fixed::ZERO);
    if v == Fixed::ZERO {
        design_cost.round()
    } else {
        v.trunc()
    }
}

/// `count` ships together (`0x665140`): the cost times the count, less
/// `count` percent of that.
pub fn batch_cost(cost: i64, count: u8) -> i64 {
    let n = i64::from(count);
    if n <= 1 {
        return cost;
    }
    let total = cost * n;
    total - total * n / 100
}

/// The build points a queue still needs (`0x6653f0`).
pub fn points_left(queue: &[BuildItem]) -> i64 {
    queue.iter().map(|i| i.cost - i.progress).sum()
}

/// The turns the item at `place` of a queue still takes at `points` a
/// turn (`0x665430`, `0x6651a0`): what it needs over the points, rounded
/// up, or the turns it must still wait if that is more; `None` with no
/// points.
pub fn turns_left(queue: &[BuildItem], place: usize, points: i64) -> Option<i64> {
    let i = queue.get(place).filter(|_| points > 0)?;
    let need = (i.cost - i.progress).max(0);
    let by_points = need / points + i64::from(need % points != 0);
    Some(by_points.max(i.min_turns - i.turns))
}

/// Put `points` into a queue, front first (`0x665470`), and return the
/// items that finished. Each item reached gets a turn; it takes what it
/// still needs, less a point for each turn it must still wait, and
/// finishes once it has had its turns and its cost. The loop stops when
/// the points run out.
pub fn progress(queue: &mut Vec<BuildItem>, points: i64) -> Vec<BuildItem> {
    progress_checked(queue, points, |_| true).0
}

/// [`progress`] with points the empire's military grants bought
/// (`0x665470` with its last argument 0): it does not count as a turn of
/// building, except for an item that costs nothing.
pub(crate) fn progress_granted(queue: &mut Vec<BuildItem>, points: i64) -> Vec<BuildItem> {
    put_points(queue, points, 0, |_| true).0
}

/// [`progress`], with `check` asked first about each item reached (the
/// improvement queue's areas, `0x64b7a0`): an item it refuses leaves the
/// queue unbuilt, and is returned second.
pub fn progress_checked(
    queue: &mut Vec<BuildItem>,
    points: i64,
    check: impl FnMut(&mut BuildItem) -> bool,
) -> (Vec<BuildItem>, Vec<BuildItem>) {
    put_points(queue, points, 1, check)
}

/// `0x665470`: each item that takes points has had `turn` turns more.
fn put_points(
    queue: &mut Vec<BuildItem>,
    points: i64,
    turn: i64,
    mut check: impl FnMut(&mut BuildItem) -> bool,
) -> (Vec<BuildItem>, Vec<BuildItem>) {
    let mut left = points.min(i64::from(i32::MAX));
    let mut done = Vec::new();
    let mut dropped = Vec::new();
    let mut i = 0;
    while i < queue.len() && left > 0 {
        if !check(&mut queue[i]) {
            dropped.push(queue.remove(i));
            continue;
        }
        let item = &mut queue[i];
        if item.cost == 0 {
            item.turns += 1;
        } else if item.progress < item.cost {
            item.turns += turn;
            let mut want = (item.cost - item.progress).max(1);
            want = (want - (item.min_turns - item.turns).max(0)).max(0);
            let given = left.min(want).max(0);
            item.progress = (item.progress + given).min(item.cost);
            left -= given;
        }
        if item.turns >= item.min_turns && item.progress >= item.cost {
            done.push(queue.remove(i));
        } else {
            i += 1;
        }
    }
    (done, dropped)
}

/// The order 61 a repeating queue sends for an item it finished
/// (`0x665470`): the same design or unit type and count, at the end of
/// the queue (`0x6669f0` for ships, `0x6667e0` for the rest). Buildings
/// do not come back: only the military queue repeats, and the port keeps
/// none there.
pub fn repeat(item: &BuildItem, star: usize, orbit: u8) -> Option<crate::Command> {
    let star = moo3_core::StarId(star as u32);
    if item.building.is_some() {
        return None;
    }
    Some(if item.troop {
        crate::Command::RecruitTroops {
            star,
            orbit,
            kind: u8::try_from(item.design).ok()?,
            count: item.count,
        }
    } else {
        crate::Command::BuildShips {
            star,
            orbit,
            design: item.design,
            count: item.count,
        }
    })
}

/// Take ships of the designs `which` picks out of a military queue
/// (`0x6a9430`): of its first three items, those nothing was put into yet.
/// With `started` the others of those three are marked to be scrapped.
pub fn drop_ships(items: &mut Vec<BuildItem>, which: impl Fn(u16) -> bool, started: bool) {
    let mut place = 0;
    items.retain_mut(|item| {
        place += 1;
        let ship = !item.troop && item.building.is_none() && item.region.is_none();
        if place > 3 || !ship || !which(item.design) {
            return true;
        }
        item.scrap |= started && item.progress != 0;
        item.progress != 0
    });
}

/// Order 61's move (`0x6673a0`): item `from` goes before the item found
/// `to` steps from the front (one more when moving back), walking the
/// queue's ring list, whose end mark counts as a step. A move onto itself
/// or the item after it changes nothing.
pub fn move_item<T>(items: &mut Vec<T>, from: usize, to: usize) {
    let n = items.len();
    if from >= n {
        return;
    }
    let mut at = to % (n + 1);
    if from < to {
        at = (at + 1) % (n + 1);
    }
    if at == from || at == from + 1 {
        return;
    }
    let item = items.remove(from);
    let at = if at > from { at - 1 } else { at };
    items.insert(at, item);
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_move_puts_an_item_at_the_place_asked() {
        let mut q = vec![0, 1, 2, 3, 4];
        super::move_item(&mut q, 3, 0);
        assert_eq!(q, [3, 0, 1, 2, 4]);
        super::move_item(&mut q, 0, 2);
        assert_eq!(q, [0, 1, 3, 2, 4]);
        super::move_item(&mut q, 1, 1);
        assert_eq!(q, [0, 1, 3, 2, 4]);
        // Past the end of a short queue the walk wraps through the end mark.
        let mut q = vec![0, 1];
        super::move_item(&mut q, 0, 2);
        assert_eq!(q, [0, 1]);
        super::move_item(&mut q, 0, 1);
        assert_eq!(q, [1, 0]);
    }

    use super::*;

    #[test]
    fn costs() {
        let c = Fixed::from_int(100);
        assert_eq!(ship_cost(c, Fixed::ZERO, Fixed::ONE), 100);
        assert_eq!(
            ship_cost(c, Fixed::from_int(20), Fixed::from_ratio(1, 2).unwrap()),
            60
        );
        // A multiplier of 0 falls back to the design's own cost.
        assert_eq!(ship_cost(c, Fixed::ZERO, Fixed::ZERO), 100);
        // Three ships: 300 less 3%.
        assert_eq!(batch_cost(100, 3), 291);
        assert_eq!(batch_cost(100, 1), 100);
        let item = BuildItem::new(4, 0, c, Fixed::ZERO, Fixed::ONE);
        assert_eq!((item.count, item.cost, item.min_turns), (1, 100, 1));
        assert_eq!(BuildItem::new(4, 11, c, Fixed::ZERO, Fixed::ONE).count, 1);
    }

    #[test]
    fn points_fill_the_queue_from_the_front() {
        let item = |cost| BuildItem {
            design: 0,
            count: 1,
            cost,
            min_turns: 1,
            turns: 0,
            progress: 0,
            building: None,
            troop: false,
            governor: false,
            region: None,
            scrap: false,
        };
        let mut q = vec![item(50), item(30), item(40)];
        let done = progress(&mut q, 70);
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].cost, 50);
        assert_eq!((q[0].progress, q[0].turns), (20, 1));
        assert_eq!((q[1].progress, q[1].turns), (0, 0), "not reached");
        let done = progress(&mut q, 100);
        assert_eq!(done.len(), 2);
        assert!(q.is_empty());
        assert!(progress(&mut q, 10).is_empty());
    }

    #[test]
    fn an_item_waits_for_its_turns() {
        let mut q = vec![BuildItem {
            design: 0,
            count: 1,
            cost: 10,
            min_turns: 3,
            turns: 0,
            progress: 0,
            building: None,
            troop: false,
            governor: false,
            region: None,
            scrap: false,
        }];
        // Turn 1: keeps back a point for each of the 2 turns still to go.
        assert!(progress(&mut q, 100).is_empty());
        assert_eq!(q[0].progress, 8);
        assert!(progress(&mut q, 100).is_empty());
        assert_eq!(q[0].progress, 9);
        assert_eq!(progress(&mut q, 100).len(), 1);
    }

    #[test]
    fn an_item_takes_its_points_or_its_turns() {
        let mut i = BuildItem::new(0, 1, Fixed::from_int(100), Fixed::ZERO, Fixed::ONE);
        i.progress = 10;
        i.min_turns = 1;
        let q = [i];
        assert_eq!(turns_left(&q, 0, 0), None);
        assert_eq!(turns_left(&q, 1, 30), None);
        assert_eq!(turns_left(&q, 0, 30), Some(3));
        assert_eq!(turns_left(&q, 0, 31), Some(3));
        assert_eq!(turns_left(&q, 0, 500), Some(1));
        let mut slow = q[0].clone();
        slow.min_turns = 8;
        slow.turns = 2;
        assert_eq!(turns_left(&[slow], 0, 500), Some(6));
    }
}
