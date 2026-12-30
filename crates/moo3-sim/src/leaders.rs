//! Leaders (plan 3.11): the entourage, up to four leaders an empire hires
//! by chance, who change its modifiers while they stay; and the empire's
//! ruler, rolled from personality weights.
//!
//! See `docs/reverse-engineering/leaders.md`.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x693690: Planet slot 4: a planet leader's job kind (7, 0x15, 0x17; class 6, HallsofPower).
// - 0x61b190: AI slot 2: order 83 for a job with nobody in it.
// - 0x624120: The military's leader jobs: asks for a leader for each empty one.
// - 0x63ecc0: Making and hiring leaders, their names, ability, luck and jobs.
// - 0x63ef20: Making and hiring leaders, their names, ability, luck and jobs.
// - 0x68ef60: Making and hiring leaders, their names, ability, luck and jobs.
// - 0x68efe0: Making and hiring leaders, their names, ability, luck and jobs.
// - 0x690730: Making and hiring leaders, their names, ability, luck and jobs.
// - 0x690790: Making and hiring leaders, their names, ability, luck and jobs.
// - 0x6908a0: Making and hiring leaders, their names, ability, luck and jobs.
// - 0x691af0: Making and hiring leaders, their names, ability, luck and jobs.

use crate::modifiers::{Combine, Entry};
use crate::reports::{kind, Report, Value};
use moo3_core::{EmpireId, Fixed, GameRng, StableHash, StateHasher};

/// Entourage places an empire has (empire `+0x23c`, four leader jobs).
pub const PLACES: usize = 4;

/// One entourage leader the game offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntourageRule {
    pub name: String,
    /// Its description's string id (`LEADDE52`), as saves name it.
    pub description: String,
    /// Its portrait and its icons with their words' string ids, as
    /// [`moo3_data::rules::leader::EntourageLeader`] has them.
    pub picture: String,
    pub icons: [(String, String); 3],
    /// The race's family and number its name is drawn for; -1 for none.
    pub species: i64,
    pub race: i64,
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
                    picture: l.picture.clone(),
                    icons: l.icons.clone(),
                    species: l.species,
                    race: l.race,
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
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Entourage {
    /// Its row in [`LeaderRules::entourage`].
    pub leader: u16,
    /// Turns it has left (leader `+0x06`, its "luck"); it leaves when this
    /// drops below 0.
    pub luck: i64,
    /// Its name (leader `+0x20`), drawn for its race when it is hired
    /// ([`christen`]). Not hashed: nothing in the rules reads it, and it
    /// follows from what is.
    pub name: String,
}

impl StableHash for Entourage {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.u32(u32::from(self.leader));
        h.i64(self.luck);
        h.str(&self.name);
    }
}

/// Which empires have ever hired each entourage leader (bit `n` for empire
/// `n`, kept on each leader of the original's table): an empire hires a
/// leader at most once.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Hired(pub Vec<u32>);

impl Hired {
    /// `empire` has hired nobody.
    pub fn forget(&mut self, empire: EmpireId) {
        for v in &mut self.0 {
            *v &= !(1u32 << empire.0);
        }
    }
}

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
/// leaves. Gives the leaders who left, for [`died`].
pub fn age(entourage: &mut [Option<Entourage>; PLACES]) -> Vec<Entourage> {
    let mut left = Vec::new();
    for place in entourage.iter_mut().rev() {
        if let Some(e) = place {
            e.luck -= 1;
            if e.luck < 0 {
                left.extend(place.take());
            }
        }
    }
    left
}

/// What an assassin or a random event does (`0x67efd0`): a leader drawn from
/// the entourage (empire slot 322, `0x67c450`) takes each `LeadLuck` of `mods`
/// (its slot 25, `0x68f3c0`), so with its luck gone it leaves as the next turn
/// starts. Gives its name; with nobody to draw from there is no draw.
///
/// `LeadAbil` would change its ability, which nothing reads of an entourage
/// leader and no table asks for.
pub fn struck(
    entourage: &mut [Option<Entourage>; PLACES],
    mods: &[Entry],
    rng: &mut GameRng,
) -> Option<String> {
    let mut there: Vec<&mut Entourage> = entourage.iter_mut().flatten().collect();
    if there.is_empty() {
        return None;
    }
    let leader = there.swap_remove(rng.range_i64(0, there.len() as i64) as usize);
    let luck = crate::modifiers::Tag::new("LeadLuck");
    for m in mods.iter().filter(|m| m.tag == luck) {
        let (v, was) = (m.value, Fixed::from_int(leader.luck));
        leader.luck = match m.op {
            Combine::Set => v.trunc(),
            Combine::Add => leader.luck + v.trunc(),
            Combine::Sub => leader.luck - v.trunc(),
            Combine::Mul => (was * v).trunc(),
            _ => leader.luck,
        };
    }
    Some(leader.name.trim().to_owned())
}

/// Whether an empire hears of a leader whose luck ran out: not of one struck
/// down, of whom it has heard (`0x68e836`: a luck below -5).
pub fn tells_of_end(leader: &Entourage) -> bool {
    leader.luck >= -5
}

/// Names a leader just hired (`0x691b40`, through `0x640030`): a name of
/// the race its row gives. The original draws it from the leaders' own
/// random stream (`0x95f908`), not the game's, so `rng` is one of its own.
/// With no name lists it goes by its row's name.
pub fn christen(
    rules: &LeaderRules,
    names: &crate::names::NameRules,
    leader: &mut Entourage,
    rng: &mut GameRng,
) {
    if let Some(r) = rules.entourage.get(usize::from(leader.leader)) {
        leader.name = names.entourage(r.species, r.race, rng);
        if leader.name.is_empty() {
            leader.name = r.name.clone();
        }
    }
}

/// What an empire is told of a leader who joined it (`0x673340`, whether
/// its turn's end or an event hired them): the leader, as a link.
pub fn joined(empire: EmpireId, leader: &Entourage) -> Report {
    told(empire, kind::ENTOURAGE_LEADER, leader)
}

/// What an empire is told of a leader whose luck ran out (`0x68e800`).
pub fn died(empire: EmpireId, leader: &Entourage) -> Report {
    told(empire, kind::LEADER_DIED, leader)
}

fn told(empire: EmpireId, kind: &str, leader: &Entourage) -> Report {
    Report::new(empire, kind).value1(Value::Leader(leader.name.trim().to_owned()))
}

/// End of an empire's turn (slot 335, `0x673250`): with a free place, a
/// chance by places taken to hire a leader ([`hire`]). Gives who joined.
pub fn maybe_hire<'e>(
    rules: &LeaderRules,
    hired: &mut Hired,
    empire: EmpireId,
    entourage: &'e mut [Option<Entourage>; PLACES],
    rng: &mut GameRng,
) -> Option<&'e mut Entourage> {
    let taken = entourage.iter().flatten().count();
    let &chance = rules.hire_per_mille.get(taken)?;
    if rng.range_i64(0, 1000) >= chance {
        return None;
    }
    hire(rules, hired, empire, entourage, rng)
}

/// Hire an entourage leader (slot 342, `0x673340`): one the empire has
/// not had, into the first free place. Gives who joined, for [`christen`]
/// and [`joined`]; with no leader left or no free place the original tells
/// nothing.
pub fn hire<'e>(
    rules: &LeaderRules,
    hired: &mut Hired,
    empire: EmpireId,
    entourage: &'e mut [Option<Entourage>; PLACES],
    rng: &mut GameRng,
) -> Option<&'e mut Entourage> {
    let index = pick_unhired(rules, hired, empire, rng)?;
    // The first free place (`0x673340` walks them from the last).
    let place = entourage.iter_mut().find(|p| p.is_none())?;
    let r = &rules.entourage[index];
    Some(place.insert(Entourage {
        leader: index as u16,
        luck: rng.range_i64(r.min_luck, r.max_luck),
        name: r.name.clone(),
    }))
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

/// The table a ruler's job (kind `0x2c`, class 0) reads. In the shipped
/// rules `AbilityModGovAdmin`, `…HallsofPower` and `…Diplomatic` hold the
/// same numbers.
pub const RULER_JOB: JobKind = JobKind::Admin;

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
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

/// Each job kind's class (`0x929798`, by kind `0x00` to `0x2e`), which
/// the job's id keeps in bits 23 to 25 (`0x68fbe0`).
const CLASS: [u8; 47] = [
    3, 5, 4, 2, 3, 2, 2, 6, 5, 5, 5, 4, 4, 3, 3, 3, 3, 3, 2, 2, 2, 6, 6, 6, 5, 5, 4, 4, 4, 4, 4, 3,
    3, 2, 6, 6, 5, 4, 2, 6, 1, 1, 1, 0, 0, 0, 0,
];

/// The ability table a job of `kind` reads (`0x68fb70` on its class):
/// classes 0 to 3 Admin, 4 Diplomatic, 5 Military, 6 HallsofPower.
/// `None` past the table (class 7 would give a fifth table the rules do
/// not have; no kind has it).
pub fn job_kind(kind: u8) -> Option<JobKind> {
    match CLASS.get(usize::from(kind))? {
        0..=3 => Some(JobKind::Admin),
        4 => Some(JobKind::Diplomatic),
        5 => Some(JobKind::Military),
        6 => Some(JobKind::HallsOfPower),
        _ => None,
    }
}

/// The kinds of the empire's six home jobs (`0x9262e0`, empire `+0x254`,
/// slot 173): government offices, research, statistics, budget,
/// commerce, societal relations.
pub const MINISTRY_JOBS: [u8; 6] = [0x26, 0x21, 0x14, 0x12, 0x05, 0x03];
/// The kinds of the intelligence office's seven jobs (`0x9287e8`, office
/// `+0x68`, empire slot 174): internal security, the spy office, the
/// censor, security's second, two more of the spy office's, personnel.
pub const OFFICE_JOBS: [u8; 7] = [0x20, 0x1f, 0x11, 0x10, 0x0f, 0x0d, 0x04];
/// The kinds of the military's three jobs (empire `+0x260`, slot 176).
pub const MILITARY_JOBS: [u8; 3] = [0x25, 0x1b, 0x1c];
/// The territorial administration's job (empire `+0x24c`, slot 172).
pub const TERRITORIAL_JOB: u8 = 0x27;

/// The empire's other jobs (`0x6714a0`), each with the plain leader its
/// ministry orders when it finds nobody there (order 83, AI slot 2):
/// tAIMilitary slot 1 the military's, tAITerritorialAdministration slot
/// 1 the territorial one, administration slot 1 (`0x65e4f0`) the first
/// home job and its ministries the rest (research 1, statistics 2,
/// budget 3, commerce 4, societal relations 5; security office jobs 0
/// and 3, its censor 2 and personnel 6; intelligence `0x6230a0` 1, 4
/// and 5).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Jobs {
    pub ministries: [Option<PlainLeader>; 6],
    pub office: [Option<PlainLeader>; 7],
    pub military: [Option<PlainLeader>; 3],
    pub territorial: Option<PlainLeader>,
}

impl Jobs {
    /// Every job with its kind.
    fn places(&mut self) -> impl Iterator<Item = (u8, &mut Option<PlainLeader>)> {
        MINISTRY_JOBS
            .iter()
            .zip(&mut self.ministries)
            .chain(OFFICE_JOBS.iter().zip(&mut self.office))
            .chain(MILITARY_JOBS.iter().zip(&mut self.military))
            .chain(std::iter::once((&TERRITORIAL_JOB, &mut self.territorial)))
            .map(|(&k, l)| (k, l))
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Puts a plain leader in every empty job, each read by its own
    /// kind's table. Nothing is rolled.
    pub fn fill(&mut self, rules: &LeaderRules, cx: impl Fn(JobKind) -> Context) {
        for (kind, place) in self.places() {
            if place.is_none() {
                let job = job_kind(kind).unwrap_or(JobKind::Admin);
                *place = Some(plain_leader(rules, &cx(job)));
            }
        }
    }

    /// The internal security leader (office job 0, `0x20`).
    pub fn internal_security(&self) -> Option<&PlainLeader> {
        self.office[0].as_ref()
    }

    /// The spy office's leader (office job 1, `0x1f`).
    pub fn spy_office(&self) -> Option<&PlainLeader> {
        self.office[1].as_ref()
    }

    /// The government offices leader (home job 0, `0x26`).
    pub fn government_offices(&self) -> Option<&PlainLeader> {
        self.ministries[0].as_ref()
    }

    /// The ability of the research leader (home job 1, `0x21`), 0 with none.
    pub fn research_ability(&self) -> u8 {
        self.ministries[1].map_or(0, |l| l.ability)
    }
}

impl StableHash for Jobs {
    fn stable_hash(&self, h: &mut StateHasher) {
        let places = self
            .ministries
            .iter()
            .chain(&self.office)
            .chain(&self.military)
            .chain(std::iter::once(&self.territorial));
        for place in places {
            match place {
                Some(l) => {
                    h.bool(true);
                    h.value(l);
                }
                None => h.bool(false),
            }
        }
    }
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
                    picture: String::new(),
                    icons: Default::default(),
                    species: 0,
                    race: 0,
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
    fn a_leader_struck_down_leaves_unreported() {
        let mut places: [Option<Entourage>; PLACES] = Default::default();
        let mut rng = GameRng::new(3);
        let hit = |op, v| Entry {
            tag: crate::modifiers::Tag::new("LeadLuck"),
            op,
            value: Fixed::from_int(v),
        };
        let kill = [hit(Combine::Add, -125)];
        assert_eq!(struck(&mut places, &kill, &mut rng), None);
        assert_eq!(rng, GameRng::new(3), "nobody to draw");
        for (i, name) in [(1, "Ann"), (3, "Bo ")] {
            places[i] = Some(Entourage {
                leader: i as u16,
                luck: 60,
                name: name.into(),
            });
        }
        let name = struck(&mut places, &kill, &mut rng).unwrap();
        let left = age(&mut places);
        assert_eq!(left.len(), 1);
        assert_eq!((left[0].name.trim(), left[0].luck), (name.as_str(), -66));
        assert!(!tells_of_end(&left[0]));
        // One with more luck than the blow takes stays; one who runs out of it
        // turn by turn is told of.
        let other = places.iter_mut().flatten().next().unwrap();
        other.luck = 101;
        struck(&mut places, &[hit(Combine::Sub, 100)], &mut rng).unwrap();
        assert!(age(&mut places).is_empty());
        assert!(tells_of_end(&age(&mut places)[0]));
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
    fn jobs_read_their_kinds_tables() {
        assert_eq!(job_kind(0x2b), Some(JobKind::Admin));
        for k in MINISTRY_JOBS.iter().chain(&OFFICE_JOBS) {
            assert_eq!(job_kind(*k), Some(JobKind::Admin), "{k:#x}");
        }
        for k in MILITARY_JOBS {
            assert_eq!(job_kind(k), Some(JobKind::Diplomatic), "{k:#x}");
        }
        assert_eq!(job_kind(TERRITORIAL_JOB), Some(JobKind::HallsOfPower));
        assert_eq!(job_kind(1), Some(JobKind::Military));
        assert_eq!(job_kind(47), None);
    }

    #[test]
    fn every_empty_job_gets_its_plain_leader() {
        let mut r = rules();
        // Admin (columns 1..) favours level 2, HallsofPower (12..) level
        // 4, Diplomatic (23..) level 6.
        r.ability = (0..11)
            .map(|i| match i {
                2 => row(&[(1, 9)]),
                4 => row(&[(12, 9)]),
                6 => row(&[(23, 9)]),
                _ => row(&[]),
            })
            .collect();
        let cx = |job| Context {
            job,
            species: 0,
            government: 0,
            oppression: 0,
        };
        let mut jobs = Jobs::default();
        assert!(jobs.is_empty());
        let kept = PlainLeader {
            ability: 9,
            luck: 7,
        };
        jobs.office[3] = Some(kept);
        jobs.fill(&r, cx);
        let ability = |l: &Option<PlainLeader>| l.map(|l| l.ability);
        assert!(jobs.ministries.iter().all(|l| ability(l) == Some(2)));
        assert_eq!(jobs.office[3], Some(kept));
        assert_eq!(ability(&jobs.office[0]), Some(2));
        assert!(jobs.military.iter().all(|l| ability(l) == Some(6)));
        assert_eq!(ability(&jobs.territorial), Some(4));
        assert_eq!(jobs.internal_security().map(|l| l.luck), Some(50));
        assert_eq!(jobs.spy_office(), jobs.office[1].as_ref());
        assert_eq!(jobs.government_offices(), jobs.ministries[0].as_ref());
    }

    #[test]
    fn hires_up_to_the_chances_and_never_twice() {
        let r = rules();
        let mut hired = Hired::default();
        let mut e: [Option<Entourage>; PLACES] = Default::default();
        let mut rng = GameRng::new(7);
        let mut joined_us = Vec::new();
        for _ in 0..5 {
            let who = maybe_hire(&r, &mut hired, EmpireId(1), &mut e, &mut rng);
            joined_us.extend(who.map(|x| x.clone()));
        }
        // Everyone who joined is given, once, and the empire is told by
        // name.
        let places: Vec<_> = e.iter().flatten().cloned().collect();
        assert_eq!(joined_us, places);
        let told = joined(EmpireId(1), &joined_us[0]);
        assert_eq!(
            (told.empire, told.kind.as_str()),
            (EmpireId(1), "EntourageLeader")
        );
        let name = r.entourage[usize::from(joined_us[0].leader)].name.clone();
        assert_eq!(told.value1, Some(Value::Leader(name)));
        // The fourth place has no chance.
        assert_eq!(e.iter().flatten().count(), 3);
        let mut ids: Vec<_> = e.iter().flatten().map(|x| x.leader).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 3);
        assert!(e.iter().flatten().all(|x| x.luck == 2));
        assert_eq!(hired.0.iter().filter(|&&b| b & 2 != 0).count(), 3);
        // Leaders leave once their luck drops below 0.
        assert!(age(&mut e).is_empty());
        assert!(age(&mut e).is_empty());
        assert_eq!(e.iter().flatten().count(), 3);
        let left = age(&mut e);
        assert_eq!(e.iter().flatten().count(), 0);
        assert_eq!(died(EmpireId(1), &left[0]).kind, "LeaderDied");
        let mut left: Vec<_> = left.iter().map(|x| x.leader).collect();
        left.sort_unstable();
        assert_eq!(left, ids);
        // Only two leaders are left for this empire.
        for _ in 0..5 {
            maybe_hire(&r, &mut hired, EmpireId(1), &mut e, &mut rng);
        }
        assert_eq!(e.iter().flatten().count(), 2);
    }
}
