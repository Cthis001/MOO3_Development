//! Planet classifications and development plans (plan 5.10).
//!
//! Every colony has two classifications (colony `+0x10` and `+0x14`, the
//! `PLCLS` list of `wsEnumsPlanetary`). The planet turn sets them each
//! turn (`0x6a65b0`, planet slot `0x49c` = `0x6a6620`), except one a
//! player gave a class of their own (31 and up), which stays. A player can
//! also set either one (orders 23 and 24).
//!
//! An empire keeps a list of development plans by classification (empire
//! `+0x214`, order 45): up to three plans for each class, the first
//! weighing 1, the second 0.7 and the third 0.3 (`PlanGravities`). When
//! a planet's governor sets up its goals (`0x643c80`), the plans of
//! "All Planets" and of the planet's two classes add each plan's goal
//! values times the slot's weight squared (`0x643d30` multiplies by the
//! weight twice). See `docs/reverse-engineering/planet-governor.md`,
//! "Classifications and development plans".

use moo3_core::Fixed;
use moo3_data::rules::DevelopmentPlans;

use crate::governor::Goals;
use crate::modifiers::Tag;
use moo3_core::{StableHash, StateHasher};

/// No class yet.
pub const NO_CLASS: u8 = 0;
/// "All Planets": a development plan's key that every planet uses
/// (`0x922e7c`).
pub const ALL_PLANETS: u8 = 1;
pub const FRONTIER: u8 = 2;
pub const SECONDARY: u8 = 3;
pub const PRIMARY: u8 = 4;
pub const CORE: u8 = 5;
pub const RED_RING: u8 = 6;
pub const YELLOW_RING: u8 = 7;
pub const GREEN_RING: u8 = 8;
pub const PARADISE: u8 = 9;
pub const SWEET_SPOT: u8 = 10;
pub const MINERAL_POOR: u8 = 11;
pub const MINERAL_RICH: u8 = 12;
pub const LOW_BIODIVERSITY: u8 = 13;
pub const HIGH_BIODIVERSITY: u8 = 14;
pub const SMALL: u8 = 15;
pub const LARGE: u8 = 16;
pub const NEW: u8 = 23;
pub const NEWLY_CONQUERED: u8 = 24;
pub const NEWLY_ACQUIRED: u8 = 25;
pub const UNREST: u8 = 27;
pub const BESIEGED: u8 = 28;
pub const STARVING: u8 = 29;
/// The first of the five classes a player names (31 to 35): the turn
/// never changes a class from these.
pub const PLAYER_DEFINED: u8 = 31;
/// The last class a player can give (Player Defined 5).
pub const LAST_CLASS: u8 = 35;

/// How long a planet counts as new, newly conquered or newly acquired.
const NEW_TURNS: i32 = 15;

/// A colony's classifications and when its owner took it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Standing {
    /// Colony `+0x10` and `+0x14`.
    pub classes: [u8; 2],
    /// The turn the planet was settled, conquered or broke away in a revolt
    /// (colony `+0x78`), counted as the original counts (from 1, so one more
    /// than the port's turn number after the turn it happened in). A planet
    /// given away keeps it.
    pub since: u16,
    /// Colony `+0x7a`: the planet was acquired. Nothing in the original's
    /// turn sets it; a save can.
    pub acquired: bool,
    /// Colony `+0x7b`: the planet was conquered (the ownership check found
    /// all its regions another empire's, `0x69c8b0`).
    pub conquered: bool,
    /// Planet `+0x78` while above 0: turns since it was last struck, from
    /// [`STRUCK`] down, one a turn while an empire owns the planet (original
    /// bug 219). While 2 or more its people are not too few to
    /// keep it ([`crate::breakaway::few_people`]).
    pub struck: u8,
    /// The planet's value ([`crate::planet_value`]) as its last planet turn
    /// worked it out (planet `+0x168`), which the rings round its pictures
    /// show. A planet nobody owns has no planet turn, so a lost one keeps
    /// what it had; one never owned has 0, as has a destroyed one. Only for
    /// looking at: the turn works the value out anew where it needs it, so
    /// this is not hashed.
    pub value: u32,
    /// The planet was conquered in the turn just played. The original works
    /// out the planet's own unrest state (planet `+0x14c`) before it hands
    /// the planet over and its regions settle, so until the next turn the
    /// planet still counts as Subjugated ([`crate::system::Planet::worst_unrest`]),
    /// and its system's product (`+0x34`) is still without it. For looking at,
    /// and in the turn it happens for telling a conquest from a gift. Each
    /// turn clears it first, so it is not hashed.
    #[serde(default)]
    pub just_fallen: bool,
}

/// What any collateral damage sets [`Standing::struck`] to (`0x6af100`,
/// from the region's damage step `0x6c0620`).
pub const STRUCK: u8 = 5;

impl Standing {
    /// A planet with a new owner (`0x69c8b0`): settled from nobody, broken
    /// away in a revolt, or conquered. One given away does not come here.
    pub fn taken(&mut self, now: u16, conquered: bool) {
        self.since = now;
        self.acquired = false;
        self.conquered = conquered;
    }

    /// The owner lost it: the marks go (the lost planet's path of
    /// `0x69c8b0`), the turn stays.
    pub fn lost(&mut self) {
        self.acquired = false;
        self.conquered = false;
        self.just_fallen = false;
    }

    /// `0x6a65b0`: the turn's classes, each written unless it or the one
    /// there is a player's own.
    pub fn set(&mut self, new: [u8; 2]) {
        for (have, c) in self.classes.iter_mut().zip(new) {
            if c < PLAYER_DEFINED && *have < PLAYER_DEFINED {
                *have = c;
            }
        }
    }

    fn recent(&self, now: u16) -> bool {
        i32::from(now) - i32::from(self.since) < NEW_TURNS
    }
}

impl StableHash for Standing {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u8(self.classes[0]);
        h.u8(self.classes[1]);
        h.u32(u32::from(self.since));
        h.bool(self.acquired);
        h.bool(self.conquered);
        // Hashed only when set, so other games hash as before.
        if self.struck > 0 {
            h.u8(self.struck);
        }
    }
}

/// What the classifier (`0x6a6620`) reads about a planet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Facts {
    /// The classes it has now.
    pub standing: Standing,
    /// The original's turn number now.
    pub now: u16,
    /// It is its owner's capital (empire slot 85).
    pub capital: bool,
    /// Its worst region is in revolt (planet slot `0x2c4`, `+0x14c`, is 3
    /// or 4).
    pub revolt: bool,
    /// Its food ratio (planet slot `0x3fc` with 0, see
    /// [`crate::governor::Supply::ratio`]).
    pub food: Fixed,
    /// It is in its owner's capital system (slot `0x4b4`, `0x6a62c0`).
    pub capital_system: bool,
    /// It is on a border (slot `0x538`, [`crate::capital::border`]).
    pub border: bool,
    /// Its value (`+0x168`, [`crate::planet_value`]).
    pub value: u32,
    /// Its minerals and biodiversity levels (body slots `0x6c` and
    /// `0x64`).
    pub minerals: u8,
    pub biodiversity: u8,
    /// Its regions (`+0xfc`).
    pub size: u8,
    /// The climate class (0 Paradise to 7) for the species with the most
    /// people there (slot `0x2a8`, body slot `0x5c`).
    pub climate: u8,
}

/// Secondary below 451, Primary below 667, then Core unless on a border;
/// Frontier first (slot `0x4b0`, `0x6a6420`): on a border, outside the
/// capital's system and worth at most 250.
fn tier(f: &Facts) -> u8 {
    if f.border && !f.capital_system && f.value <= 250 {
        FRONTIER
    } else if f.value < 451 {
        SECONDARY
    } else if f.value < 667 || f.border {
        PRIMARY
    } else {
        CORE
    }
}

/// The resource classes, in order; `None` when none fits (the climate is
/// asked only for the second class). The planet's focus (slot `0x548`)
/// would come first, but `tPlanet`'s answers 0, none.
fn resource(f: &Facts, climate: bool) -> Option<u8> {
    Some(if f.minerals >= 3 {
        MINERAL_RICH
    } else if f.biodiversity >= 3 {
        HIGH_BIODIVERSITY
    } else if f.size < 4 {
        SMALL
    } else if f.size >= 10 {
        LARGE
    } else if f.minerals < 2 {
        MINERAL_POOR
    } else if f.biodiversity < 2 {
        LOW_BIODIVERSITY
    } else if climate {
        match f.climate {
            0 => PARADISE,
            1 => SWEET_SPOT,
            2 | 3 => GREEN_RING,
            4 | 5 => YELLOW_RING,
            6 | 7 => RED_RING,
            _ => return None,
        }
    } else {
        return None;
    })
}

/// `0x6a6620`: the planet's two classes this turn.
pub fn classify(f: &Facts) -> [u8; 2] {
    let s = &f.standing;
    let recent = s.recent(f.now);
    let new = !f.capital && recent && !s.conquered && !s.acquired;
    let conquered = recent && s.conquered;
    let acquired = recent && s.acquired;
    // The size class it has, which the first class does not go below.
    let had = s
        .classes
        .iter()
        .copied()
        .find(|c| (FRONTIER..=CORE).contains(c))
        .unwrap_or(NO_CLASS);
    let half = Fixed::from_raw(Fixed::ONE.raw() / 2);
    let mut lower = false;
    let mut first = if f.food < half {
        STARVING
    } else if f.revolt {
        UNREST
    } else if new {
        NEW
    } else if conquered {
        NEWLY_CONQUERED
    } else if acquired {
        NEWLY_ACQUIRED
    } else if f.capital_system {
        CORE
    } else {
        let t = tier(f);
        lower = t < had;
        t
    };
    if first == NO_CLASS || lower {
        first = resource(f, false).unwrap_or(first);
    }
    let mut second = match first {
        // A besieged colony (slot `0x4e4`, colony `+0x200`) would be 28,
        // but nothing sets that mark.
        STARVING => {
            if f.revolt {
                UNREST
            } else {
                NO_CLASS
            }
        }
        UNREST => {
            if new {
                NEW
            } else if conquered {
                NEWLY_CONQUERED
            } else if acquired {
                NEWLY_ACQUIRED
            } else {
                tier(f)
            }
        }
        NEW..=NEWLY_ACQUIRED => tier(f),
        _ => resource(f, true).unwrap_or(NO_CLASS),
    };
    if second == NO_CLASS || (second == first && !(FRONTIER..=CORE).contains(&first)) {
        second = tier(f);
    }
    [first, second]
}

/// An empire's development plans (empire `+0x214`): for each class, up to
/// three plans by `Type_ID` (empty slots are `None`).
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Plans(pub Vec<(u8, [Option<Tag>; 3])>);

impl Plans {
    /// Order 45: put `plan` in a class's slot, or clear the slot.
    pub fn set(&mut self, class: u8, slot: usize, plan: Option<Tag>) {
        let Some(slot) = (slot < 3).then_some(slot) else {
            return;
        };
        match self.0.iter_mut().find(|(c, _)| *c == class) {
            Some((_, slots)) => slots[slot] = plan,
            None => {
                // `0x671110` clears through the same find-or-insert.
                let mut slots = [None; 3];
                slots[slot] = plan;
                let at = self.0.partition_point(|(c, _)| *c < class);
                self.0.insert(at, (class, slots));
            }
        }
    }

    pub fn of(&self, class: u8) -> Option<&[Option<Tag>; 3]> {
        self.0.iter().find(|(c, _)| *c == class).map(|(_, s)| s)
    }

    /// `0x643c80`: what the plans add to a planet's goals, for "All
    /// Planets" and then each of its classes.
    pub fn add_goals(&self, rules: &DevelopmentPlans, classes: [u8; 2], g: &mut Goals) {
        for class in [ALL_PLANETS, classes[0], classes[1]] {
            let Some(slots) = self.of(class) else {
                continue;
            };
            for (slot, w) in slots.iter().zip(rules.weights) {
                let Some(plan) =
                    slot.and_then(|t| rules.plans.iter().find(|p| Tag::new(&p.id) == t))
                else {
                    continue;
                };
                for (tag, v) in &plan.goals {
                    g.add(Tag::new(tag), *v * w * w);
                }
            }
        }
    }
}

impl StableHash for Plans {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u32(self.0.len() as u32);
        for (class, slots) in &self.0 {
            h.u8(*class);
            for s in slots {
                match s {
                    Some(t) => {
                        h.bool(true);
                        h.bytes(&t.0);
                    }
                    None => h.bool(false),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts {
            now: 30,
            food: Fixed::ONE,
            value: 500,
            minerals: 2,
            biodiversity: 2,
            size: 6,
            climate: 1,
            ..Facts::default()
        }
    }

    #[test]
    fn a_homeworld_is_core_and_its_climate() {
        let f = Facts {
            capital: true,
            capital_system: true,
            ..facts()
        };
        assert_eq!(classify(&f), [CORE, SWEET_SPOT]);
    }

    #[test]
    fn a_new_colony_on_a_border_is_new_and_frontier() {
        let f = Facts {
            standing: Standing {
                since: 20,
                ..Standing::default()
            },
            border: true,
            value: 200,
            ..facts()
        };
        assert_eq!(classify(&f), [NEW, FRONTIER]);
        // Fifteen turns on it is no longer new.
        let f = Facts { now: 35, ..f };
        assert_eq!(classify(&f), [FRONTIER, SWEET_SPOT]);
    }

    #[test]
    fn a_starving_planet_falls_back_to_its_size_class() {
        let f = Facts {
            food: Fixed::from_raw(Fixed::ONE.raw() / 4),
            value: 100,
            ..facts()
        };
        assert_eq!(classify(&f), [STARVING, SECONDARY]);
    }

    #[test]
    fn a_planet_does_not_fall_a_size_class() {
        let f = Facts {
            standing: Standing {
                classes: [PRIMARY, MINERAL_RICH],
                ..Standing::default()
            },
            value: 300,
            minerals: 4,
            ..facts()
        };
        // Secondary now, below Primary: the resource class comes first,
        // and the second differs from it.
        assert_eq!(classify(&f), [MINERAL_RICH, SECONDARY]);
    }

    #[test]
    fn a_players_class_stays() {
        let mut s = Standing {
            classes: [PLAYER_DEFINED, SECONDARY],
            ..Standing::default()
        };
        s.set([CORE, MINERAL_RICH]);
        assert_eq!(s.classes, [PLAYER_DEFINED, MINERAL_RICH]);
    }

    #[test]
    fn plans_add_their_goals_by_the_weight_squared() {
        let rules = DevelopmentPlans {
            plans: vec![moo3_data::rules::DevelopmentPlan {
                id: "PlanMine".into(),
                name: "TADPMine".into(),
                goals: vec![("MineEff".into(), Fixed::from_int(100))],
            }],
            weights: [
                Fixed::ONE,
                Fixed::parse_decimal("0.7").unwrap(),
                Fixed::parse_decimal("0.3").unwrap(),
            ],
        };
        let mut plans = Plans::default();
        plans.set(ALL_PLANETS, 0, Some(Tag::new("PlanMine")));
        plans.set(CORE, 1, Some(Tag::new("PlanMine")));
        let goals = |classes| {
            let mut g = Goals::default();
            plans.add_goals(&rules, classes, &mut g);
            g.get(Tag::new("MineEff"))
        };
        let g = goals([CORE, SWEET_SPOT]);
        // 100 + 100 x 0.7 x 0.7, about 149.
        let w = rules.weights[1];
        let hundred = Fixed::from_int(100);
        assert_eq!(g, hundred + hundred * w * w);
        assert_eq!(g.round(), 149);
        assert_eq!(goals([FRONTIER, SMALL]), hundred);
    }
}
