//! Leaders (plan 3.11): the entourage, up to four leaders an empire hires
//! by chance, who change its modifiers while they stay; and the empire's
//! ruler, rolled from personality weights.
//!
//! See `docs/reverse-engineering/leaders.md`.

use crate::modifiers::Entry;
use moo3_core::{EmpireId, Fixed, GameRng, StableHash, StateHasher};

/// Entourage places an empire has (empire `+0x23c`, four leader jobs).
pub const PLACES: usize = 4;

/// One entourage leader the game offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntourageRule {
    pub name: String,
    /// Its description's string id (`LEADDE52`), as saves name it.
    pub description: String,
    pub modifiers: Vec<Entry>,
    pub min_luck: i64,
    pub max_luck: i64,
}

use moo3_data::rules::leader::{TraitRow, ABILITY_COLUMNS, TRAIT_COLUMNS};

/// The entourage tables and the personality weights.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LeaderRules {
    /// The chance of hiring in a turn by places taken, as the original
    /// compares it: `round(chance × 1000)` against a roll in `0..1000`.
    pub hire_per_mille: [i64; PLACES],
    pub entourage: Vec<EntourageRule>,
    pub kind: Vec<TraitRow<TRAIT_COLUMNS>>,
    pub nature: Vec<TraitRow<TRAIT_COLUMNS>>,
    pub priority: Vec<TraitRow<TRAIT_COLUMNS>>,
    pub style: Vec<TraitRow<TRAIT_COLUMNS>>,
    pub ability: Vec<TraitRow<ABILITY_COLUMNS>>,
    pub clout: Vec<TraitRow<ABILITY_COLUMNS>>,
}

impl LeaderRules {
    pub fn from_data(d: &moo3_data::rules::LeaderRules) -> Self {
        let mut hire_per_mille = [0; PLACES];
        for (out, p) in hire_per_mille.iter_mut().zip(d.hire_chance) {
            *out = (crate::modifiers::fixed_from_f64(p) * Fixed::from_int(1000)).round();
        }
        Self {
            hire_per_mille,
            entourage: d
                .entourage
                .iter()
                .map(|l| EntourageRule {
                    name: l.name.clone(),
                    description: l.description.clone(),
                    modifiers: l.modifiers.iter().filter_map(Entry::from_data).collect(),
                    min_luck: l.min_luck,
                    max_luck: l.max_luck,
                })
                .collect(),
            kind: d.kind.clone(),
            nature: d.nature.clone(),
            priority: d.priority.clone(),
            style: d.style.clone(),
            ability: d.ability.clone(),
            clout: d.clout.clone(),
        }
    }
}

/// A leader in an empire's entourage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entourage {
    /// Its row in [`LeaderRules::entourage`].
    pub leader: u16,
    /// Turns it has left (leader `+0x06`, its "luck"); it leaves when this
    /// drops below 0.
    pub luck: i64,
}

impl StableHash for Entourage {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u32(u32::from(self.leader));
        h.i64(self.luck);
    }
}

/// Which empires have ever hired each entourage leader (bit `n` for empire
/// `n`, kept on each leader of the original's table): an empire hires a
/// leader at most once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hired(pub Vec<u32>);

impl StableHash for Hired {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u64(self.0.len() as u64);
        for v in &self.0 {
            h.u32(*v);
        }
    }
}

/// The modifiers an entourage gives (each leader's slot 24, `0x68e9e0`).
pub fn modifiers(rules: &LeaderRules, entourage: &[Option<Entourage>; PLACES]) -> Vec<Entry> {
    entourage
        .iter()
        .flatten()
        .filter_map(|e| rules.entourage.get(usize::from(e.leader)))
        .flat_map(|r| r.modifiers.iter().copied())
        .collect()
}

/// Start of an empire's turn (slot 44): each entourage leader's job
/// (`0x68f970`) ages it a turn (`0x68e800`), and one whose luck runs out
/// leaves.
pub fn age(entourage: &mut [Option<Entourage>; PLACES]) {
    for place in entourage.iter_mut().rev() {
        if let Some(e) = place {
            e.luck -= 1;
            if e.luck < 0 {
                *place = None;
            }
        }
    }
}

/// End of an empire's turn (slot 335, `0x673250`): with a free place, a
/// chance by places taken to hire a leader ([`hire`]).
pub fn maybe_hire(
    rules: &LeaderRules,
    hired: &mut Hired,
    empire: EmpireId,
    entourage: &mut [Option<Entourage>; PLACES],
    rng: &mut GameRng,
) {
    let taken = entourage.iter().flatten().count();
    let Some(&chance) = rules.hire_per_mille.get(taken) else {
        return;
    };
    if rng.range_i64(0, 1000) >= chance {
        return;
    }
    hire(rules, hired, empire, entourage, rng);
}

/// Hire an entourage leader (slot 342, `0x673340`): one the empire has
/// not had, into the first free place.
pub fn hire(
    rules: &LeaderRules,
    hired: &mut Hired,
    empire: EmpireId,
    entourage: &mut [Option<Entourage>; PLACES],
    rng: &mut GameRng,
) {
    let Some(index) = pick_unhired(rules, hired, empire, rng) else {
        return;
    };
    // The first free place (`0x673340` walks them from the last).
    let Some(place) = entourage.iter_mut().find(|p| p.is_none()) else {
        return;
    };
    let r = &rules.entourage[index];
    *place = Some(Entourage {
        leader: index as u16,
        luck: rng.range_i64(r.min_luck, r.max_luck),
    });
}

/// Pick an entourage leader the empire has not had (`0x691da0`): a roll
/// among the ones left, then mark it hired. The original rolls its luck
/// here too and drops it; that roll is kept so the draws match.
fn pick_unhired(
    rules: &LeaderRules,
    hired: &mut Hired,
    empire: EmpireId,
    rng: &mut GameRng,
) -> Option<usize> {
    let bit = 1u32.checked_shl(empire.0)?;
    if hired.0.len() < rules.entourage.len() {
        hired.0.resize(rules.entourage.len(), 0);
    }
    let free: Vec<usize> = (0..rules.entourage.len())
        .filter(|&i| hired.0[i] & bit == 0)
        .collect();
    if free.is_empty() {
        return None;
    }
    let i = free[rng.range_i64(0, free.len() as i64) as usize];
    hired.0[i] |= bit;
    let r = &rules.entourage[i];
    rng.range_i64(r.min_luck, r.max_luck);
    Some(i)
}

/// Which ability table a job reads (`0x68fb70`, from the job's class).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    Admin = 0,
    HallsOfPower = 1,
    Diplomatic = 2,
    Military = 3,
}

/// What a leader's weights are read by (`0x6916b0`): the job's kind and
/// its empire's species family (empire `+0x80`), government (`+0x90`) and
/// oppression (`+0x200`). The social state is always the first column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Context {
    pub job: JobKind,
    pub species: usize,
    pub government: usize,
    pub oppression: usize,
}

const SOCIAL_STATE: usize = 0;

fn at<const N: usize>(row: &TraitRow<N>, i: usize) -> i64 {
    row.weights.get(i).map_or(0, |&v| i64::from(v))
}

/// A personality option's weight (`0x691620`), at least 1.
fn trait_weight(row: &TraitRow<TRAIT_COLUMNS>, cx: &Context) -> i64 {
    (at(row, cx.species)
        + at(row, 20 + cx.government)
        + at(row, 31 + SOCIAL_STATE)
        + at(row, 38 + cx.oppression))
    .max(1)
}

/// An ability or clout level's weight (`0x691660`), at least 1.
fn ability_weight(row: &TraitRow<ABILITY_COLUMNS>, cx: &Context) -> i64 {
    (at(row, 0)
        + at(row, 1 + cx.job as usize * 11 + cx.government)
        + at(row, 45 + SOCIAL_STATE)
        + at(row, 52 + cx.oppression))
    .max(1)
}

/// Roll `1..=total` and take the option it lands in (`0x690390`).
fn pick(weights: &[i64], rng: &mut GameRng) -> u8 {
    let total: i64 = weights.iter().sum();
    let roll = rng.range_i64(1, total + 1);
    let mut upto = 1;
    for (i, w) in weights.iter().enumerate() {
        upto += w;
        if roll < upto {
            return i as u8;
        }
    }
    0
}

/// Sum of `n` rolls of 1 to `sides` (`0x690350`).
fn dice(n: u32, sides: i64, rng: &mut GameRng) -> i64 {
    (0..n).map(|_| rng.range_i64(1, sides + 1)).sum()
}

/// An empire's ruler (`tLeaderMain`, in the empire's job of kind `0x2c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ruler {
    /// Names, from [`crate::names`].
    pub name: crate::names::LeaderName,
    /// Row of `PersType` (`+0x8c`).
    pub kind: u8,
    /// Row of `PersNature` (`+0x90`).
    pub nature: u8,
    /// Row of `PersPriority` (`+0x94`).
    pub priority: u8,
    /// Row of `Style` (`+0x08`).
    pub style: u8,
    /// Ability level 0 to 10 (`+0x04`, `LeadAbil`).
    pub ability: u8,
    /// `+0x9d` (`LeadAmbi`).
    pub ambition: i64,
    /// `+0x9e` (`LeadLoya`).
    pub loyalty: i64,
    /// `+0x06` (`LeadLuck`); a ruler does not age.
    pub luck: i64,
    /// `+0x9c` (`LeadPers`).
    pub persuasion: i64,
}

impl StableHash for Ruler {
    fn stable_hash(&self, h: &mut StateHasher) {
        self.name.stable_hash(h);
        for v in [
            self.kind,
            self.nature,
            self.priority,
            self.style,
            self.ability,
        ] {
            h.u32(u32::from(v));
        }
        for v in [self.ambition, self.loyalty, self.luck, self.persuasion] {
            h.i64(v);
        }
    }
}

/// Roll a ruler (`0x6908f0`). The original reseeds the leader stream from
/// the order's three seeds; the port starts a stream from them.
///
/// Between the clout roll and the four stats the original draws the
/// leader's names (see [`crate::names`]); with no name lists there are no
/// draws there. `race` is the race's family and number in it.
pub fn roll_ruler(
    rules: &LeaderRules,
    names: &crate::names::NameRules,
    race: (i64, i64),
    cx: &Context,
    seeds: [u8; 3],
) -> Ruler {
    let mut rng = GameRng::stream(
        u64::from(u32::from_le_bytes([seeds[0], seeds[1], seeds[2], 0])),
        &[streams::RULER],
    );
    let traits = |rows: &[TraitRow<TRAIT_COLUMNS>]| -> Vec<i64> {
        rows.iter().map(|r| trait_weight(r, cx)).collect()
    };
    let levels = |rows: &[TraitRow<ABILITY_COLUMNS>]| -> Vec<i64> {
        rows.iter().map(|r| ability_weight(r, cx)).collect()
    };
    let kind = pick(&traits(&rules.kind), &mut rng);
    let nature = pick(&traits(&rules.nature), &mut rng);
    let priority = pick(&traits(&rules.priority), &mut rng);
    let style = pick(&traits(&rules.style), &mut rng);
    let ability = pick(&levels(&rules.ability), &mut rng);
    // Clout is rolled and dropped.
    pick(&levels(&rules.clout), &mut rng);
    let name = names.leader(race.0, race.1, &mut rng);
    Ruler {
        name,
        kind,
        nature,
        priority,
        style,
        ability,
        ambition: dice(5, 20, &mut rng),
        loyalty: dice(5, 20, &mut rng),
        luck: dice(5, 20, &mut rng),
        persuasion: dice(5, 20, &mut rng),
    }
}

/// A plain leader (`tLeaderFB`, `0x6907f0`) for any other job: the
/// ability level with the highest weight (the first on a tie) and luck 50,
/// with no roll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlainLeader {
    pub ability: u8,
    pub luck: i64,
}

impl StableHash for PlainLeader {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u32(u32::from(self.ability));
        h.i64(self.luck);
    }
}

pub fn plain_leader(rules: &LeaderRules, cx: &Context) -> PlainLeader {
    let mut ability = 0;
    let mut best = 0;
    for (i, r) in rules.ability.iter().enumerate() {
        let w = ability_weight(r, cx);
        if best < w {
            ability = i as u8;
            best = w;
        }
    }
    PlainLeader { ability, luck: 50 }
}

/// Seeds for a ruler order: three rolls of 1 to 255 on the AI's stream
/// (`0x61e120`, order 82).
pub fn ruler_seeds(rng: &mut GameRng) -> [u8; 3] {
    [0; 3].map(|_: u8| rng.range_i64(1, 256) as u8)
}

mod streams {
    pub const RULER: u64 = 0x5255_4c45;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> LeaderRules {
        LeaderRules {
            hire_per_mille: [1000, 1000, 1000, 0],
            entourage: (0..5)
                .map(|i| EntourageRule {
                    name: format!("L{i}"),
                    description: String::new(),
                    modifiers: Vec::new(),
                    min_luck: 2,
                    max_luck: 3,
                })
                .collect(),
            ..Default::default()
        }
    }

    fn row<const N: usize>(w: &[(usize, i8)]) -> TraitRow<N> {
        let mut weights = [0; N];
        for &(i, v) in w {
            weights[i] = v;
        }
        TraitRow {
            name: String::new(),
            weights,
        }
    }

    #[test]
    fn weights_read_species_government_and_oppression() {
        let cx = Context {
            job: JobKind::Diplomatic,
            species: 2,
            government: 3,
            oppression: 4,
        };
        let r = row::<TRAIT_COLUMNS>(&[(2, 5), (23, 2), (31, 1), (42, -1), (0, 9)]);
        assert_eq!(trait_weight(&r, &cx), 7);
        assert_eq!(trait_weight(&row(&[(2, -5)]), &cx), 1);
        let a = row::<ABILITY_COLUMNS>(&[(0, 2), (1 + 22 + 3, 4), (45, 1), (56, 1), (4, 9)]);
        assert_eq!(ability_weight(&a, &cx), 8);
    }

    #[test]
    fn picks_land_by_weight() {
        let mut rng = GameRng::new(3);
        let mut counts = [0; 3];
        for _ in 0..3000 {
            counts[usize::from(pick(&[1, 0, 2], &mut rng))] += 1;
        }
        assert_eq!(counts[1], 0);
        assert!(counts[2] > counts[0] * 3 / 2, "{counts:?}");
    }

    #[test]
    fn rulers_come_from_their_seeds() {
        let mut r = rules();
        r.ability = (0..11)
            .map(|i| row(&[(0, if i == 6 { 9 } else { 1 })]))
            .collect();
        let cx = Context {
            job: JobKind::Diplomatic,
            species: 0,
            government: 0,
            oppression: 0,
        };
        let a = roll_ruler(&r, &Default::default(), (0, 0), &cx, [1, 2, 3]);
        assert_eq!(
            a,
            roll_ruler(&r, &Default::default(), (0, 0), &cx, [1, 2, 3])
        );
        assert!((5..=100).contains(&a.luck));
        assert_eq!(
            plain_leader(&r, &cx),
            PlainLeader {
                ability: 6,
                luck: 50
            }
        );
    }

    #[test]
    fn hires_up_to_the_chances_and_never_twice() {
        let r = rules();
        let mut hired = Hired::default();
        let mut e = [None; PLACES];
        let mut rng = GameRng::new(7);
        for _ in 0..5 {
            maybe_hire(&r, &mut hired, EmpireId(1), &mut e, &mut rng);
        }
        // The fourth place has no chance.
        assert_eq!(e.iter().flatten().count(), 3);
        let mut ids: Vec<_> = e.iter().flatten().map(|x| x.leader).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 3);
        assert!(e.iter().flatten().all(|x| x.luck == 2));
        assert_eq!(hired.0.iter().filter(|&&b| b & 2 != 0).count(), 3);
        // Leaders leave once their luck drops below 0.
        age(&mut e);
        age(&mut e);
        assert_eq!(e.iter().flatten().count(), 3);
        age(&mut e);
        assert_eq!(e.iter().flatten().count(), 0);
        // Only two leaders are left for this empire.
        for _ in 0..5 {
            maybe_hire(&r, &mut hired, EmpireId(1), &mut e, &mut rng);
        }
        assert_eq!(e.iter().flatten().count(), 2);
    }
}
