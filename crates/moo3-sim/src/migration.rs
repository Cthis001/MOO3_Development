//! People moving between regions and planets (plan 5.9).
//!
//! Two steps of the turn move people, both after the planets have grown.
//! [`spill`] lets a region's growth settle another region of its planet;
//! [`migrate`] moves a share of a region's people to another planet, or
//! another region, that pulls them. See
//! `docs/reverse-engineering/migration.md`.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x6b7100: Migration over every system of an empire.
// - 0x6b7270: Who leaves a planet and how many.
// - 0x67cab0: Migration of the local player's empire: the port plans it for each person.
// - 0x6da020: A region leaves a system's list when nobody owns it.

use moo3_core::{EmpireId, Fixed, GameRng, StarId};
use moo3_data::rules::MigrationTables;

use crate::fleet::Fleets;
use crate::fog::Fog;
use crate::galaxy::Wormhole;
use crate::homeworld::{GrowthTerms, PlanetLists, RaceInfo, RaceRules};
use crate::lanes::Lane;
use crate::modifiers::{Entry, Tag};
use crate::system::{People, PeopleMoves, Planet, Region, StarSystem};

/// What both steps read besides the map.
pub(crate) struct Cx<'a> {
    pub rules: &'a RaceRules,
    pub tables: &'a MigrationTables,
    /// Each empire's race choice and its effects, by slot.
    pub empires: &'a [(u8, &'a [Entry])],
    /// The planets nobody owned when the turn's modifier lists were
    /// built, by star and orbit: one settled since still has those lists
    /// ([`PlanetLists::new`]).
    pub fresh: &'a [(StarId, u8)],
    /// Those of them where nobody lived ([`PlanetLists::bare`]).
    pub bare: &'a [(StarId, u8)],
    /// [`PlanetLists::by_past`]'s.
    pub past: bool,
    /// [`crate::PastRules::crumbs_stay`].
    pub crumbs_stay: bool,
    /// [`crate::PastRules::spills_forget`].
    pub spills_forget: bool,
    /// [`crate::PastRules::conquests_in_battle`].
    pub conquests_in_battle: bool,
}

type Owner<'a> = (RaceInfo<'a>, &'a [Entry]);

impl<'a> Cx<'a> {
    fn empire(&self, id: Option<EmpireId>) -> Option<Owner<'a>> {
        let id = id?;
        let &(choice, effects) = self.empires.get(id.0 as usize)?;
        Some((self.rules.race_for(id, choice)?, effects))
    }
}

/// An empire's own people.
pub fn people_of(info: &RaceInfo<'_>) -> People {
    People {
        species: u8::try_from(info.race.species).unwrap_or(u8::MAX),
        race: info
            .people_race
            .unwrap_or_else(|| u8::try_from(info.race.race).unwrap_or(u8::MAX)),
    }
}

/// A planet changes hands: `from` are its old owner's own people and `to`
/// its new owner's. The original keeps each region's people by name, and
/// neither the loss (`0x6a2c40`) nor the new owner (`0x6bca90`) touches
/// them. The port names only those who are not the owner's own
/// ([`Region::people`]), so the names change here for the people to stay
/// who they were. A new owner takes every region with the planet
/// (`0x693c90`).
pub(crate) fn rename(regions: &mut [Region], from: Option<People>, to: Option<People>) {
    for region in regions {
        let who = living(region, from);
        region.people = who.filter(|_| who != to);
        if to.is_some() {
            region.holder = None;
        }
    }
}

/// Who lives in a region of a planet whose owner's people are `own`.
fn living(region: &Region, own: Option<People>) -> Option<People> {
    if region.population > Fixed::ZERO {
        region.people.or(own)
    } else {
        None
    }
}

/// The people a planet counts as having (planet slot 170, `0x6958a0`,
/// over `0x695b60`): the most numerous; of two as many, those in more
/// regions, then those met first.
pub(crate) fn main_people(regions: &[Region], own: Option<People>) -> Option<People> {
    let mut counts: Vec<(People, Fixed, usize)> = Vec::new();
    for region in regions {
        let Some(who) = living(region, own) else {
            continue;
        };
        match counts.iter_mut().find(|(p, ..)| *p == who) {
            Some((_, n, regions)) => {
                *n += region.population;
                *regions += 1;
            }
            None => counts.push((who, region.population, 1)),
        }
    }
    let mut best: Option<(People, Fixed, usize)> = None;
    for c in counts {
        if best.map_or(true, |b| (b.1, b.2) < (c.1, c.2)) {
            best = Some(c);
        }
    }
    best.map(|(who, ..)| who)
}

/// Region slot 13 (`0x6be030`): change a region's people. Fewer than the
/// least a region keeps are gone, and the region forgets who they were. It
/// stays with whoever holds it unless `free`: nobody owns the planet, or it
/// is played by [`crate::PastRules::conquests_in_battle`].
pub(crate) fn add(region: &mut Region, free: bool, amount: Fixed) {
    region.population += amount;
    if region.population < crate::colonize::min_population() {
        region.population = Fixed::ZERO;
        region.people = None;
        if free {
            region.holder = None;
        }
    }
}

/// Who an unowned planet goes to at the turn's ownership check
/// (`0x69c8b0`): the empire whose regions there hold the most people, if
/// it has at least one unit of them. The original compares hundredths, in
/// 16 bits; of empires level at that, the one met first takes it.
pub fn claimant(regions: &[Region]) -> Option<EmpireId> {
    let mut best: Option<(EmpireId, i64)> = None;
    let mut seen = Vec::new();
    for holder in regions.iter().filter_map(|r| r.holder) {
        if seen.contains(&holder) {
            continue;
        }
        seen.push(holder);
        let held = regions.iter().filter(|r| r.holder == Some(holder));
        let people = held.fold(Fixed::ZERO, |a, r| a + r.population);
        if people < Fixed::ONE {
            continue;
        }
        let score = times(people, 100).trunc() & 0xffff;
        if best.map_or(true, |(_, b)| b < score) {
            best = Some((holder, score));
        }
    }
    best.map(|(e, _)| e)
}

/// People of `who` move into a region (region slots 22 and 13): it is
/// theirs now.
fn arrive(region: &mut Region, free: bool, (who, own): (People, Option<People>), amount: Fixed) {
    region.people = (Some(who) != own).then_some(who);
    add(region, free, amount);
}

/// A planet's lists and what its peoples read from them, worked out as
/// they are asked for.
struct Site<'a> {
    lists: PlanetLists,
    owner: Option<Owner<'a>>,
    /// The owner's own people.
    own: Option<People>,
    terms: Vec<(People, Option<GrowthTerms>)>,
    /// What its regions hold for no species, and that with the moons'
    /// regions counted ([`PlanetLists::empty_limits`]).
    empty: [Option<Vec<Fixed>>; 2],
    pulls: Option<(Fixed, Fixed)>,
    /// Each region's jobs ([`crate::economy::region_jobs`]), once asked
    /// for: nothing is built or lost while people move.
    jobs: Vec<Option<Fixed>>,
}

impl<'a> Site<'a> {
    /// `planet` as its owner reads it, or as `asker` does when it has
    /// none.
    fn new(cx: &Cx<'a>, star: StarId, planet: &Planet, asker: Option<EmpireId>) -> Self {
        let owner = cx.empire(planet.owner);
        let reader = if planet.owner.is_some() {
            owner
        } else {
            cx.empire(asker)
        };
        let mut lists = PlanetLists::new(
            cx.rules,
            planet,
            reader.as_ref().map(|(i, fx)| (i, *fx)),
            cx.fresh.contains(&(star, planet.orbit)),
        )
        .by_past(cx.past);
        if cx.bare.contains(&(star, planet.orbit)) {
            lists = lists.bare();
        }
        Self {
            lists,
            own: owner.as_ref().map(|(i, _)| people_of(i)),
            owner,
            terms: Vec::new(),
            empty: [None, None],
            pulls: None,
            jobs: Vec::new(),
        }
    }

    /// The jobs in region `j` of the planet.
    fn jobs(&mut self, cx: &Cx<'a>, planet: &Planet, j: usize) -> Fixed {
        let Some(region) = planet.body.regions.get(j) else {
            return Fixed::ZERO;
        };
        if self.jobs.len() <= j {
            self.jobs.resize(planet.body.regions.len(), None);
        }
        *self.jobs[j].get_or_insert_with(|| {
            crate::economy::region_jobs(&cx.rules.dea, &cx.rules.research, region)
        })
    }

    /// `planet` as `holder` reads it for a region it holds there: its own
    /// planet, or one nobody owns.
    fn held(cx: &Cx<'a>, star: StarId, planet: &Planet, holder: EmpireId) -> Self {
        let owner = cx.empire(Some(holder));
        Self {
            own: owner.as_ref().map(|(i, _)| people_of(i)),
            owner,
            ..Self::new(cx, star, planet, Some(holder))
        }
    }

    fn living(&self, planet: &Planet, region: usize) -> Option<People> {
        living(planet.body.regions.get(region)?, self.own)
    }

    fn info(&self, cx: &Cx<'a>, who: People) -> Option<RaceInfo<'a>> {
        if Some(who) == self.own {
            self.owner.map(|o| o.0)
        } else {
            cx.rules.people(who)
        }
    }

    /// What `who` read here: each region's limit for them, their climate
    /// class and whether they starve.
    fn terms(&mut self, cx: &Cx<'a>, planet: &Planet, who: People) -> Option<&GrowthTerms> {
        let at = match self.terms.iter().position(|(p, _)| *p == who) {
            Some(at) => at,
            None => {
                let t = self
                    .info(cx, who)
                    .map(|i| self.lists.terms(&cx.rules.population, planet, &i));
                self.terms.push((who, t));
                self.terms.len() - 1
            }
        };
        self.terms.get(at)?.1.as_ref()
    }

    /// Region slot 15 (`0x6bc420`) for `who` in one region.
    fn limit(&mut self, cx: &Cx<'a>, planet: &Planet, who: People, region: usize) -> Option<Fixed> {
        self.terms(cx, planet, who)?.limits.get(region).copied()
    }

    /// Region slot 15 asked with the region's own species: the limit for
    /// whoever lives there, or an empty region's. One settled since it was
    /// asked while empty still answers as it did then
    /// ([`Region::remembered`]).
    fn own_limit(&mut self, cx: &Cx<'a>, planet: &Planet, region: usize) -> Fixed {
        let remembered = planet.body.regions.get(region).and_then(|r| r.remembered);
        if let Some(limit) = remembered.filter(|_| !cx.crumbs_stay) {
            if self.living(planet, region).is_some() {
                return limit;
            }
        }
        let known = match self.living(planet, region) {
            Some(who) => self.limit(cx, planet, who, region),
            None => None,
        };
        match known {
            Some(limit) => limit,
            None => self.empty_limit(cx, planet, region, cx.crumbs_stay),
        }
    }

    /// What an empty region holds for no species.
    fn empty_limit(&mut self, cx: &Cx<'a>, planet: &Planet, region: usize, moons: bool) -> Fixed {
        let lists = &self.lists;
        self.empty[usize::from(moons)]
            .get_or_insert_with(|| lists.empty_limits(&cx.rules.population, planet, moons))
            .get(region)
            .copied()
            .unwrap_or(Fixed::ZERO)
    }

    /// Weighing a planet's regions for settlers ([`pick_region`]) asks each
    /// what it holds for its own people. An empty one remembers its answer
    /// for no species, and still gives it once somebody moves in.
    fn remember(&mut self, cx: &Cx<'a>, planet: &mut Planet, from: Option<usize>) {
        for j in (0..planet.body.regions.len()).filter(|&j| Some(j) != from) {
            if self.living(planet, j).is_none() {
                let limit = self.empty_limit(cx, planet, j, false);
                planet.body.regions[j].remembered = Some(limit);
            }
        }
    }

    /// The products of the owner's `JobsMult` and `FertMult` multipliers
    /// (1 with no owner).
    fn owner_pulls(&mut self) -> (Fixed, Fixed) {
        let owner = self.owner;
        *self.pulls.get_or_insert_with(|| match owner {
            Some((info, effects)) => {
                let mods = info.modifiers(effects);
                (
                    mods.mul(Tag::new("JobsMult")),
                    mods.mul(Tag::new("FertMult")),
                )
            }
            None => (Fixed::ONE, Fixed::ONE),
        })
    }
}

/// A whole number times a fixed-point value, truncated (`0x6f47f0`, then
/// `0x6f3b30`).
fn scaled(n: i64, by: Fixed) -> i64 {
    (Fixed::from_int(n) * by).trunc()
}

fn times(v: Fixed, n: i64) -> Fixed {
    v * Fixed::from_int(n)
}

/// `0x6b68d0`: how many of a region's people leave for another region
/// of their planet after it grew by `growth`.
///
/// A region that grew by more than 0.02 rolls 0 to 99: above its
/// species' `StayPercentage` plus the owner's `GrowPush` (`grow_push`),
/// the whole growth leaves. One that grew less sends what it holds above
/// three quarters of its limit, in tenths.
fn spill_amount(
    t: &MigrationTables,
    rng: &mut GameRng,
    growth: Fixed,
    population: Fixed,
    limit: Fixed,
    species: u8,
    grow_push: i64,
) -> Fixed {
    let line = Fixed::parse_decimal("0.02").unwrap_or(Fixed::ZERO);
    if growth > line {
        let stay = i64::from(t.stay.get(usize::from(species)).copied().unwrap_or(0)) + grow_push;
        let roll = rng.range_i64(0, 100);
        // The original compares unsigned, so a sum below 0 keeps
        // everyone.
        if stay >= 0 && stay < roll {
            growth
        } else {
            Fixed::ZERO
        }
    } else {
        let tenths = times(population, 10).trunc();
        let share = Fixed::parse_decimal("0.0075").unwrap_or(Fixed::ZERO);
        let natural = scaled(times(limit, 1000).trunc(), share);
        if natural < tenths {
            Fixed::from_int(tenths - natural).div_int(10)
        } else {
            Fixed::ZERO
        }
    }
}

/// The `PopGrowth` jobs multiplier for a number of jobs. The original
/// does not bound the index: past the table's 11 columns it reads the
/// `PopulationMoving` rows' `PctFull` that follow it.
fn jobs_pull(t: &MigrationTables, jobs: i64) -> Fixed {
    match usize::try_from(jobs) {
        Ok(i @ 0..=10) => Fixed::from_int(t.pull[i][0]),
        Ok(i @ 11..=17) => t.moving[i - 11].0,
        _ => Fixed::ZERO,
    }
}

/// `0x6b6aa0`: how strongly a region draws the growth of `who` from
/// another region of its planet. 0 where another people lives.
///
/// The room counted is the limit less **a hundred times** the people
/// there, so only a region holding under a hundredth of its limit draws
/// anyone (`docs/original-bugs.md`). The
/// answer is kept for the turn by species (`cache`), as the original
/// keeps it in the region.
fn spill_weight<'a>(
    cx: &Cx<'a>,
    site: &mut Site<'a>,
    planet: &Planet,
    j: usize,
    who: People,
    cache: &mut Option<(u8, i64)>,
) -> i64 {
    if let Some((species, weight)) = *cache {
        if species == who.species {
            return weight;
        }
    }
    let Some(region) = planet.body.regions.get(j) else {
        return 0;
    };
    if site.living(planet, j).is_some_and(|there| there != who) {
        return 0;
    }
    let t = cx.tables;
    let mut weight = 0;
    if let Some(terms) = site.terms(cx, planet, who) {
        let class = terms.class;
        let cap = terms.limits.get(j).copied().unwrap_or(Fixed::ZERO);
        let [natural, crowded, room] = t.room[usize::from(class.min(7))].map(i64::from);
        let mut n = 0;
        let gap = cap - times(region.population, 100);
        if gap > Fixed::ZERO {
            n = times(gap, 1000).trunc() * room;
            let gap = cap - cap * t.overcrowded();
            if gap > Fixed::ZERO {
                n += times(times(gap, crowded), 1000).trunc();
                let gap = cap - cap * t.natural();
                if gap > Fixed::ZERO {
                    n += times(times(gap, natural), 1000).trunc();
                }
            }
        }
        let jobs = site.jobs(cx, planet, j);
        let fertility =
            crate::economy::fertility_level(&cx.rules.population, region.ecosystem, class);
        let (jobs_mult, fertility_mult) = site.owner_pulls();
        let by_jobs = jobs_pull(t, jobs.trunc()) * jobs_mult;
        let by_fertility = Fixed::from_int(t.pull[fertility.min(10)][1]) * fertility_mult;
        weight = (Fixed::from_int(n) * (by_fertility + by_jobs))
            .round()
            .max(0);
    }
    *cache = Some((who.species, weight));
    weight
}

/// The growth spill (`0x6b6340`), star by star right after the star's
/// planets have grown (`0x6b6180`, from star slot 62).
///
/// Every region an empire holds, on its own planets and on those nobody
/// owns yet, is asked how much of its people leave ([`spill_amount`]). Then each of those lots draws one of the
/// planet's other regions by [`spill_weight`] times the planet's
/// `mImmgrat` multipliers and moves there: the region is theirs from
/// then on. This is how a new colony's people spread over its planet.
/// Natives nobody rules have no owner and send no one.
///
/// An empty region is asked too, for no species, and remembers the answer: one
/// settled here gives that for its new people until the next turn starts
/// ([`Region::remembered`]).
///
/// `growth` is [`crate::homeworld::grow`]'s; `rng_for` gives each star
/// its own rolls.
pub(crate) fn spill(
    cx: &Cx<'_>,
    systems: &mut [Option<StarSystem>],
    growth: &[Vec<Fixed>],
    mut rng_for: impl FnMut(StarId) -> GameRng,
) {
    let mut flat = 0;
    for (s, system) in systems.iter_mut().enumerate() {
        let Some(system) = system else {
            continue;
        };
        let star = StarId(s as u32);
        let first = flat;
        flat += system.planets.len();
        let holder = |p: &Planet, r: &Region| p.owner.or(r.holder);
        let held = |p: &Planet| p.body.regions.iter().any(|r| holder(p, r).is_some());
        if !system.planets.iter().any(held) {
            continue;
        }
        let mut rng = rng_for(star);
        // Each planet as each empire with regions there reads it, with the
        // empire's `GrowPush`.
        let mut sites: Vec<(usize, EmpireId, Site<'_>, i64)> = Vec::new();
        let mut lots = Vec::new();
        let mut empty = Vec::new();
        for (pi, planet) in system.planets.iter().enumerate() {
            for (ri, region) in planet.body.regions.iter().enumerate() {
                let Some(e) = holder(planet, region) else {
                    continue;
                };
                let at = match sites.iter().position(|x| (x.0, x.1) == (pi, e)) {
                    Some(at) => at,
                    None => {
                        let site = Site::held(cx, star, planet, e);
                        let Some((info, effects)) = site.owner else {
                            continue;
                        };
                        let push = info.modifiers(effects).add(Tag::new("GrowPush"));
                        sites.push((pi, e, site, push.trunc()));
                        sites.len() - 1
                    }
                };
                let (_, _, site, grow_push) = &mut sites[at];
                let Some(who) = site.living(planet, ri) else {
                    // It is asked how full it is like the others
                    // (`0x6b69f4`), and keeps the answer.
                    if !cx.spills_forget {
                        empty.push((pi, ri, site.empty_limit(cx, planet, ri, false)));
                    }
                    continue;
                };
                let Some(limit) = site.limit(cx, planet, who, ri) else {
                    continue;
                };
                let grew = growth
                    .get(first + pi)
                    .and_then(|d| d.get(ri))
                    .copied()
                    .unwrap_or(Fixed::ZERO);
                let amount = spill_amount(
                    cx.tables,
                    &mut rng,
                    grew,
                    region.population,
                    limit,
                    who.species,
                    *grow_push,
                );
                if amount > Fixed::ZERO {
                    lots.push((at, ri, who, amount));
                }
            }
        }
        for (pi, ri, limit) in empty {
            system.planets[pi].body.regions[ri].remembered = Some(limit);
        }
        let mut cache: Vec<Vec<Option<(u8, i64)>>> = system
            .planets
            .iter()
            .map(|p| vec![None; p.body.regions.len()])
            .collect();
        for (at, ri, who, amount) in lots {
            let (pi, e, site, _) = &mut sites[at];
            let (pi, e) = (*pi, *e);
            let planet = &system.planets[pi];
            let immigration = site.lists.chain().mul(Tag::new("mImmgrat"));
            if immigration == Fixed::ZERO {
                continue;
            }
            let mut list = Vec::new();
            let mut total = 0;
            for j in (0..planet.body.regions.len()).filter(|&j| j != ri) {
                let w = spill_weight(cx, site, planet, j, who, &mut cache[pi][j]);
                if w > 0 {
                    let w = scaled(w, immigration);
                    total += w;
                    list.push((w, j));
                }
            }
            if total <= 0 {
                continue;
            }
            let roll = rng.range_i64(0, total);
            let mut sum = 0;
            let to = list.iter().find_map(|&(w, j)| {
                sum += w;
                (sum > roll).then_some(j)
            });
            if let Some(j) = to {
                let planet = &mut system.planets[pi];
                let own = site.own.filter(|_| planet.owner.is_some());
                let regions = &mut planet.body.regions;
                let free = planet.owner.is_none() || cx.conquests_in_battle;
                add(&mut regions[ri], free, -amount);
                arrive(&mut regions[j], free, (who, own), amount);
                if planet.owner.is_none() && regions[j].population > Fixed::ZERO {
                    regions[j].holder = Some(e);
                }
            }
        }
    }
}

/// `0x6b73d0`: how hard a region pushes its people out, against a roll
/// of 1 to 100.
///
/// Unrest pushes (`PushFactor` rows 2 and 3; a subjugated region sends
/// no one), and so does each tenth of a person above the natural limit
/// and above the overcrowding limit (rows 1 and 0). Then, for a region
/// that pushes already or holds more people than it has `jobs`, row 4
/// for each planet the empire has made a migration target, unless the
/// region's own planet is one.
pub fn push_score(
    t: &MigrationTables,
    unrest_state: u8,
    population: Fixed,
    limit: Fixed,
    jobs: Fixed,
    on_target: bool,
    targets: i64,
) -> i64 {
    let push = t.push.map(i64::from);
    let mut score = match unrest_state {
        1..=3 => push[2] * i64::from(unrest_state),
        4 => push[3],
        5 => return 0,
        _ => 0,
    };
    let tenths = times(population, 10).trunc();
    let thousandths = times(limit, 1000).trunc();
    let line = |share: Fixed| (Fixed::from_int(thousandths) * share).div_int(100).trunc();
    let natural = line(t.natural());
    if natural < tenths {
        score += push[1] * (tenths - natural);
        let crowded = line(t.overcrowded());
        if crowded < tenths {
            score += push[0] * (tenths - crowded);
        }
    }
    if (score != 0 || population > jobs) && !on_target {
        score += push[4] * targets;
    }
    score
}

/// The share of a region's people who may move (`PopulationMoving`):
/// the `Eligible` of the first row whose `PctFull` the region is not
/// above, the last row for a region fuller than them all.
pub fn eligible(t: &MigrationTables, population: Fixed, limit: Fixed) -> Option<Fixed> {
    let full = population.checked_div(limit)?;
    let mut row = 0;
    while row <= 5 && full > t.moving[row].0 {
        row += 1;
    }
    Some(t.moving[row].1)
}

/// The most a planet takes in one lot (`PopMisc` `Immigration cap`):
/// its growth this turn times the cap's multiple, or the cap's least,
/// whichever is more, less what has already come this turn.
pub fn arrival_cap(t: &MigrationTables, growth: Fixed, arrived: Fixed) -> Fixed {
    let [least, multiple] = t.misc[4];
    (growth * multiple - arrived)
        .max(least - arrived)
        .max(Fixed::ZERO)
}

/// [`pull_base`]'s answer for a people and an asking empire.
type Known = (People, EmpireId, (i64, i64));

/// Each planet's growth and arrivals this turn (colony `+0x1d8` and
/// `+0x1e0`), by planet in the systems' order.
struct Flows<'a> {
    /// Each star's first planet.
    first: Vec<usize>,
    growth: Vec<Fixed>,
    arrived: Vec<Fixed>,
    /// What does not change while people move: by planet, for a people
    /// and an asking empire, [`pull_base`]'s answer.
    base: Vec<Vec<Known>>,
    /// Nor does this: by planet, how it reads to its owner (`None`) or to
    /// an empire asking about one nobody owns. No list, limit or food
    /// share looks at who lives where.
    sites: Vec<Vec<(Option<EmpireId>, Site<'a>)>>,
}

impl<'a> Flows<'a> {
    /// [`Site::new`] for the planet numbered `at`, made once.
    fn site(
        &mut self,
        cx: &Cx<'a>,
        at: usize,
        star: StarId,
        planet: &Planet,
        asker: EmpireId,
    ) -> &mut Site<'a> {
        let reader = planet.owner.is_none().then_some(asker);
        let sites = &mut self.sites[at];
        let i = match sites.iter().position(|(r, _)| *r == reader) {
            Some(i) => i,
            None => {
                sites.push((reader, Site::new(cx, star, planet, Some(asker))));
                sites.len() - 1
            }
        };
        &mut sites[i].1
    }
}

/// `0x6b7fb0`: how strongly a region pulls migrants of `who`.
///
/// A region with people answers `PushPullRegion` row 0 when they are
/// another people, row 2 when they starve, row 3 in unrest and row 4 in
/// revolt or subjugated (all -999 as shipped, which rules the region
/// out), and row 9 for each tenth above the overcrowding limit. Every
/// region adds row 5 for each free job, and row 7 for each tenth below
/// the natural limit or row 8 for each tenth above it. Rows 11 and 12
/// (a figure of the star's and one of the colony's) are 0 as shipped and
/// are not read here.
fn region_pull<'a>(
    cx: &Cx<'a>,
    site: &mut Site<'a>,
    planet: &Planet,
    j: usize,
    who: People,
) -> i64 {
    let t = cx.tables;
    let rp = t.region_pull.map(i64::from);
    let Some(region) = planet.body.regions.get(j) else {
        return 0;
    };
    let population = region.population;
    let limit = site.own_limit(cx, planet, j);
    let mut score = 0;
    if let Some(there) = site.living(planet, j) {
        if there != who {
            score = rp[0];
        }
        if site
            .terms(cx, planet, there)
            .is_some_and(GrowthTerms::starving)
        {
            score += rp[2];
        }
        match region.unrest_state {
            0 => {}
            1..=3 => score += rp[3],
            _ => score += rp[4],
        }
        if score < -500 {
            return score;
        }
        let crowded = limit * t.overcrowded();
        if population > crowded {
            score += rp[9] * times(population - crowded, 10).trunc();
        }
    }
    let jobs = site.jobs(cx, planet, j);
    if jobs > population {
        score += times(jobs - population, rp[5]).round();
    }
    let over = population - limit * t.natural();
    if over > Fixed::ZERO {
        score += times(times(over, 10), rp[8]).trunc();
    } else {
        score += times(times(over, -10), rp[7]).trunc();
    }
    score
}

/// Both draws keep the entries of at least a fifth of the largest weight,
/// each with its weight as it is (`0x6b7610`, a list of `0x420090(1)`).
fn share() -> Fixed {
    Fixed::from_ratio(1, 5).unwrap_or(Fixed::ZERO)
}

/// `0x6b8390`: the region of a planet that migrants of `who` move to,
/// drawn by [`region_pull`] among those that pull at all; never the one
/// they leave (`from`, when it is on this planet).
fn pick_region<'a>(
    cx: &Cx<'a>,
    site: &mut Site<'a>,
    planet: &Planet,
    from: Option<usize>,
    who: People,
    rng: &mut GameRng,
) -> Option<usize> {
    let list: Vec<(usize, i64)> = (0..planet.body.regions.len())
        .filter(|&j| Some(j) != from)
        .filter_map(|j| {
            let w = region_pull(cx, site, planet, j, who);
            (w > 0).then_some((j, w))
        })
        .collect();
    crate::ground::top_pick(&list, share(), rng)
}

/// The part of [`planet_pull`] that stays the same while people move:
/// `PushPullPlanet` rows 1 to 3 by the migrants' climate class there
/// (below 4, below 6, worse), rows 9 to 11 by how the gravity suits
/// them, and row 7 for each person the planet could hold; and the
/// planet's `mImmgrat` multipliers, truncated.
fn pull_base<'a>(cx: &Cx<'a>, site: &mut Site<'a>, planet: &Planet, who: People) -> (i64, i64) {
    let pp = cx.tables.planet_pull.map(i64::from);
    let immigration = site.lists.chain().mul(Tag::new("mImmgrat")).trunc();
    let gravity = site.info(cx, who).map(|i| i.gravity);
    let Some(terms) = site.terms(cx, planet, who) else {
        return (0, immigration);
    };
    let mut score = match terms.class {
        0..=3 => pp[1],
        4..=5 => pp[2],
        _ => pp[3],
    };
    // The efficiency the gravity leaves them (`0x6692e0`), in eighths.
    let dea = &cx.rules.dea;
    let level = dea.gravity_effects[usize::from(planet.body.gravity.min(4))]
        [usize::from(gravity.unwrap_or(2).min(4))];
    let eighths = times(crate::economy::gravity_penalty(dea, usize::from(level)), 8);
    score += if eighths >= Fixed::from_int(7) {
        pp[9]
    } else if eighths <= Fixed::from_int(5) {
        pp[11]
    } else {
        pp[10]
    };
    if pp[7] != 0 {
        let room = terms.limits.iter().fold(Fixed::ZERO, |a, &l| a + l);
        score += pp[7] * room.trunc();
    }
    (score, immigration)
}

/// The species that eats others.
const ITHKUL: u8 = 5;

/// Whether the Ithkul can feed on a people: its `FoodVal` is above 0
/// (`0x6cadb0`), and it is not one of the machines past the race table's
/// species (22 on).
fn edible(rules: &RaceRules, who: People) -> bool {
    let worth = |i: RaceInfo<'_>| i.race.food_value.unwrap_or(0.0) > 0.0;
    who.species < 22 && rules.people(who).is_some_and(worth)
}

/// How many regions of a planet hold people like `who`, by species and by
/// race, given who lives in each; `None` when there is no room, every
/// region being another people's. For the Ithkul the first counts the
/// regions of peoples they can eat too, and not those of their own race.
fn alike(
    live: impl Iterator<Item = Option<People>>,
    who: People,
    edible: impl Fn(People) -> bool,
) -> Option<(i64, i64)> {
    let (mut species, mut race, mut hosts, mut room) = (0, 0, 0, false);
    for people in live {
        match people {
            Some(p) if p.species == who.species => {
                species += 1;
                if p.race == who.race {
                    race += 1;
                    room = true;
                }
            }
            Some(p) if who.species == ITHKUL && edible(p) => hosts += 1,
            Some(_) => {}
            None => room = true,
        }
    }
    if who.species == ITHKUL {
        species += hosts - race;
    }
    room.then_some((species, race))
}

/// `0x6b7b50`: how strongly a planet pulls migrants of `who`, who are
/// `asker`'s and `jumps` lanes away.
///
/// A planet struck in the last few turns ([`crate::classes::Standing::struck`])
/// or destroyed is out (-999), and so is one that has already taken more
/// than its cap this turn. `PushPullPlanet` row 0 counts for each jump, then
/// [`pull_base`]. On a planet with people, row 4 counts for each region
/// of the migrants' species and row 5 for each of their own race (for the
/// Ithkul, row 4 counts the regions of [`edible`] peoples too); with
/// no region of their own people and none empty, the planet is out. Row
/// 8 is for a planet the empire made a migration target. The whole is
/// multiplied by the planet's `mImmgrat`.
#[allow(clippy::too_many_arguments)]
fn planet_pull<'a>(
    cx: &Cx<'a>,
    flows: &mut Flows<'a>,
    at: usize,
    star: StarId,
    planet: &Planet,
    who: People,
    asker: EmpireId,
    jumps: u8,
) -> i64 {
    let t = cx.tables;
    let pp = t.planet_pull.map(i64::from);
    let [least, multiple] = t.misc[4];
    let arrived = flows.arrived[at];
    let mut score = 0;
    let struck = planet.standing.struck != 0 || planet.body.destroyed;
    if struck || arrived > least && arrived > flows.growth[at] * multiple {
        score = -999;
    }
    score += pp[0] * i64::from(jumps);
    if score < -500 {
        return score;
    }
    let known = flows.base[at]
        .iter()
        .find(|(p, e, _)| *p == who && *e == asker)
        .map(|b| b.2);
    let (base, immigration) = match known {
        Some(b) => b,
        None => {
            let b = pull_base(cx, flows.site(cx, at, star, planet, asker), planet, who);
            flows.base[at].push((who, asker, b));
            b
        }
    };
    score += base;
    let regions = &planet.body.regions;
    if regions.iter().any(|r| r.population > Fixed::ZERO) {
        let own = cx.empire(planet.owner).map(|(i, _)| people_of(&i));
        let live = regions.iter().map(|r| living(r, own));
        match alike(live, who, |p| edible(cx.rules, p)) {
            None => score = -999,
            Some((species, race)) => score += pp[4] * species + pp[5] * race,
        }
    }
    if targeted(planet, asker) {
        score += pp[8];
    }
    score * immigration
}

/// Planet slot 143 (`0x693a10`): whether `empire` made the planet a
/// migration target.
pub fn targeted(planet: &Planet, empire: EmpireId) -> bool {
    empire.0 < 32 && planet.migration_targets & (1 << empire.0) != 0
}

/// What [`jumps`] reads of the map.
pub struct Ways<'a> {
    pub lanes: &'a [Lane],
    /// Wormholes are links like lanes; none until network protocol 73
    /// ([`crate::state::PastRules::migrants_stop_at_old_systems`]).
    pub wormholes: &'a [Wormhole],
    pub fog: &'a Fog,
    pub fleets: &'a Fleets,
    /// By star, a bit for each empire that has or had planets there
    /// ([`crate::Empire::systems`], [`old_systems`]). `None` until network
    /// protocol 73: only an empire with a planet of its own is there.
    pub had: Option<&'a [u32]>,
}

/// [`Ways::had`] of the empires still alive.
pub fn old_systems(empires: &[crate::Empire], stars: usize) -> Vec<u32> {
    let mut out = vec![0; stars];
    for e in empires.iter().filter(|e| e.alive && e.id.0 < 32) {
        for star in &e.systems {
            if let Some(mask) = out.get_mut(star.0 as usize) {
                *mask |= 1 << e.id.0;
            }
        }
    }
    out
}

/// `0x6b85b0`: how many links each star is from `from` for `empire`'s
/// migrants, `None` for a star they cannot reach.
///
/// The way goes along star lanes and through wormholes the empire knows
/// (never off-road), to stars it has explored, through systems of its own
/// and through systems that are nobody's and where no other empire's task
/// force is. A system is an empire's (star slot 29) not only by a planet:
/// people of its on a planet nobody owns, or a planet it had there once,
/// are enough. Three things are the original's own: the empire in slot 0
/// reaches no star but its own, star 0 is never reached, and only the
/// first 256 stars count
/// (`docs/original-bugs.md`). The empire's own
/// blockaded system starts no walk and lets none through
/// ([`crate::blockade`]).
pub fn jumps(
    ways: &Ways<'_>,
    systems: &[Option<StarSystem>],
    from: StarId,
    empire: EmpireId,
) -> Vec<Option<u8>> {
    let stars = systems.len().min(256);
    let mut out = vec![None; stars];
    let Some(start) = out.get_mut(from.0 as usize) else {
        return out;
    };
    *start = Some(0);
    if empire.0 == 0 || crate::blockade::blockaded(systems, from.0 as usize, empire) {
        return out;
    }
    let (fog, fleets) = (ways.fog, ways.fleets);
    // Whether the empire has a system there that is open, and whether
    // anyone has one.
    let holders = |s: usize| {
        let (mut mine, mut any) = (false, false);
        let mut there = |e: EmpireId| {
            any = true;
            mine |= e == empire;
        };
        if let Some(system) = systems.get(s).and_then(Option::as_ref) {
            let planets = &system.planets;
            planets.iter().filter_map(|p| p.owner).for_each(&mut there);
            if ways.had.is_some() {
                let loose = planets.iter().filter(|p| p.owner.is_none());
                let regions = loose.flat_map(|p| &p.body.regions);
                regions.filter_map(|r| r.holder).for_each(&mut there);
                let old = system.old_claims.iter().map(|c| c.empire);
                old.for_each(&mut there);
            }
        }
        let had = ways.had.and_then(|h| h.get(s)).copied().unwrap_or(0);
        any |= had != 0;
        mine |= empire.0 < 32 && had & (1 << empire.0) != 0;
        (mine && !crate::blockade::blockaded(systems, s, empire), any)
    };
    let lanes = ways.lanes.iter().enumerate();
    let lanes = lanes.map(|(i, l)| (l.from, l.to, fog.knows_lane(empire, i)));
    let holes = ways.wormholes.iter().map(|w| {
        let known = fog.is_explored(empire, w.a) || fog.is_explored(empire, w.b);
        (w.a, w.b, known)
    });
    let links: Vec<(StarId, StarId)> = lanes
        .chain(holes)
        .filter(|l| l.2)
        .map(|l| (l.0, l.1))
        .collect();
    let mut queue = vec![from.0 as usize];
    let mut next = 0;
    while let Some(&s) = queue.get(next) {
        next += 1;
        let Some(here) = out.get(s).copied().flatten() else {
            continue;
        };
        for &(a, b) in &links {
            let other = if a.0 as usize == s {
                b
            } else if b.0 as usize == s {
                a
            } else {
                continue;
            };
            let o = other.0 as usize;
            if o == 0 || o >= stars || out[o].is_some() || !fog.is_explored(empire, other) {
                continue;
            }
            let (mine, any) = holders(o);
            let open = mine
                || (!any
                    && !fleets.task_forces.iter().any(|t| {
                        !t.disbanded
                            && !t.expedition
                            && t.travel.is_none()
                            && t.star == other
                            && t.owner != empire
                    }));
            if open {
                out[o] = Some(here.saturating_add(1));
                queue.push(o);
            }
        }
    }
    out
}

/// How full a planet is, as the choice of migration targets reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Crowding {
    /// The average over all the planet's regions of people over limit
    /// (planet slot 19 asked for figure 9, `0x698d70` and `0x6be100`):
    /// each region by its own people's limit, an empty one counting 0.
    pub fill: Fixed,
    /// The planet's limit for its first people (planet slots 170 and
    /// 171, `0x6958a0` and `0x698ed0`).
    pub limit: Fixed,
}

/// The line between a planet that draws settlers and one that is full
/// enough: three quarters, a constant in the exe (`0x92a21d`).
fn target_line() -> Fixed {
    Fixed::from_raw(Fixed::ONE.raw() / 4 * 3)
}

/// What each region holds of the people living in it (region slot 15 with
/// the region's slot 20, its own people), as damage to a region asks
/// (`0x6c0620`). `owner` is the planet's owner, if any. An empty region
/// counts 1: it has no one to lose.
pub(crate) fn rooms(
    rules: &RaceRules,
    planet: &Planet,
    owner: Option<(&RaceInfo<'_>, &[Entry])>,
) -> Vec<Fixed> {
    let lists = PlanetLists::new(rules, planet, owner, false);
    let own = owner.map(|o| people_of(o.0));
    let mut known: Vec<(People, Vec<Fixed>)> = Vec::new();
    let mut out = Vec::with_capacity(planet.body.regions.len());
    for (i, region) in planet.body.regions.iter().enumerate() {
        let Some(who) = living(region, own) else {
            out.push(Fixed::ONE);
            continue;
        };
        if !known.iter().any(|(p, _)| *p == who) {
            let info = match owner {
                Some((info, _)) if Some(who) == own => Some(*info),
                _ => rules.people(who),
            };
            let limits = info.map_or_else(Vec::new, |i| {
                lists.terms(&rules.population, planet, &i).limits
            });
            known.push((who, limits));
        }
        let limits = known.iter().find(|(p, _)| *p == who);
        out.push(
            limits
                .and_then(|(_, l)| l.get(i))
                .copied()
                .unwrap_or(Fixed::ONE),
        );
    }
    out
}

/// [`Crowding`] for `owner`'s planet. `fresh` is
/// [`PlanetLists::new`]'s.
pub(crate) fn crowding(
    rules: &RaceRules,
    planet: &Planet,
    owner: (&RaceInfo<'_>, &[Entry]),
    fresh: bool,
) -> Crowding {
    crowding_for(rules, planet, owner, fresh, None, true, None)
}

/// [`crowding`] with the empty regions' limit that of the `asked` people
/// (planet slot 171's species), or of the planet's main people. Until the
/// lived-in regions' limits are `remembered` they go by the `asked` people
/// too, as in [`room`]. `visitor` is the technologies of an empire that
/// asks about another's planet: they count in the moons' shares of what the
/// `asked` people could hold, the owner's in the rest.
pub(crate) fn crowding_for(
    rules: &RaceRules,
    planet: &Planet,
    owner: (&RaceInfo<'_>, &[Entry]),
    fresh: bool,
    asked: Option<People>,
    remembered: bool,
    visitor: Option<&[Entry]>,
) -> Crowding {
    let lists = PlanetLists::new(rules, planet, Some(owner), fresh);
    let visited = visitor
        .map(|effects| PlanetLists::new(rules, planet, Some(owner), fresh).asked_by(effects));
    let own = people_of(owner.0);
    let mut known: Vec<((People, bool), Vec<Fixed>)> = Vec::new();
    let mut limits_of = |who: People, lived_in: bool| -> Vec<Fixed> {
        let key = (who, lived_in);
        if let Some((_, l)) = known.iter().find(|(k, _)| *k == key) {
            return l.clone();
        }
        let info = if who == own {
            Some(*owner.0)
        } else {
            rules.people(who)
        };
        let lists = visited.as_ref().filter(|_| !lived_in).unwrap_or(&lists);
        let l = info.map_or_else(Vec::new, |i| {
            lists.terms(&rules.population, planet, &i).limits
        });
        known.push((key, l.clone()));
        l
    };
    let mut fill = Fixed::ZERO;
    let mut limit = Fixed::ZERO;
    let main = asked.or_else(|| main_people(&planet.body.regions, Some(own)));
    for (i, region) in planet.body.regions.iter().enumerate() {
        let here = living(region, Some(own));
        let first = here.filter(|_| remembered || asked.is_none());
        let Some(who) = first.or(main) else {
            continue;
        };
        let kept = region.remembered.filter(|_| first.is_some());
        let most = kept.unwrap_or_else(|| {
            let limits = limits_of(who, first.is_some());
            limits.get(i).copied().unwrap_or(Fixed::ZERO)
        });
        limit += most;
        if here.is_some() {
            fill += region.population.checked_div(most).unwrap_or(Fixed::ZERO);
        }
    }
    let regions = i64::try_from(planet.body.regions.len()).unwrap_or(0);
    Crowding {
        fill: if regions > 0 {
            fill.div_int(regions)
        } else {
            Fixed::ZERO
        },
        limit,
    }
}

/// An empire's race and technologies, looked up.
type Lookup<'a> = dyn Fn(EmpireId) -> Option<(RaceInfo<'a>, Vec<Entry>)> + 'a;

/// The most people a planet with no empire for an owner could hold (planet
/// slot `0x2ac`, `0x698ed0`), each region for the `who` people. `asker` is
/// the technologies of the empire asked for: the planets list gives the
/// viewer (`0x4cbc60`), SURVEY the planet's owner, so none (`0x48ea50`).
/// What of them counts is [`PlanetLists::terms`]'s.
///
/// `remembered` says which regions the original remembers a limit of
/// (`0x6bc420`, region `+0xa0`, not saved): one with people then holds what
/// those people's limit was for the empire that holds the region, which
/// `held` looks up. The others go by `who`.
pub(crate) fn room<'a>(
    rules: &'a RaceRules,
    planet: &Planet,
    who: (People, RaceInfo<'a>),
    asker: &[Entry],
    (remembered, held): (&dyn Fn(&Region) -> bool, &Lookup<'a>),
) -> Fixed {
    let limits = |info: &RaceInfo<'_>, effects: &[Entry]| {
        let lists = PlanetLists::new(rules, planet, Some((info, effects)), false);
        lists.terms(&rules.population, planet, info).limits
    };
    let asked = limits(&who.1, asker);
    let regions = planet.body.regions.iter().enumerate();
    let each = regions.map(|(i, region)| {
        let lives = living(region, None).filter(|_| remembered(region));
        let own = lives.and_then(|people| {
            if region.remembered.is_some() {
                return region.remembered;
            }
            let holder = region.holder.and_then(held);
            let info = match &holder {
                Some((info, _)) if people_of(info) == people => *info,
                _ => rules.people(people)?,
            };
            let effects = holder.as_ref().map_or(&[][..], |(_, fx)| fx);
            limits(&info, effects).get(i).copied()
        });
        own.or(asked.get(i).copied()).unwrap_or(Fixed::ZERO)
    });
    each.fold(Fixed::ZERO, |a, l| a + l)
}

/// Planet slot 144 (`0x693a30`) for a planet the asker owns: it may be
/// made a migration target while it is under three quarters full on
/// average. The planets screen's Set Migration asks this before it
/// turns a mark on or off. For a planet nobody owns see
/// [`holds_region`].
pub fn may_target(c: &Crowding) -> bool {
    c.fill < target_line()
}

/// Planet slot 144 for a planet nobody owns: an empire that holds a
/// region there may make it a migration target. A computer player's
/// systems make every such planet one (`tAISystem` slot 18, `0x65ca10`,
/// over the system's list `+0x70` of those regions).
pub fn holds_region(planet: &Planet, empire: EmpireId) -> bool {
    planet.owner.is_none() && planet.body.regions.iter().any(|r| r.holder == Some(empire))
}

/// The turn's ownership check (`0x69c8b0`): an owned planet over three
/// quarters full on average stops being a migration target, for every
/// empire at once.
pub fn outgrown(c: &Crowding) -> bool {
    c.fill > target_line()
}

/// What a computer player's planet governor does about its planet's own
/// mark (`0x644c70`, for a planet with people): `Some(true)` to set it,
/// `Some(false)` to clear it.
///
/// A planet that is not a target becomes one while it has more jobs
/// than people or holds under a quarter of its limit. One that is a
/// target stops once it has fewer jobs than people and holds over a
/// quarter of its limit.
pub fn governor_target(on: bool, population: Fixed, jobs: Fixed, limit: Fixed) -> Option<bool> {
    let people = times(population, 4);
    if !on {
        (jobs > population || people < limit).then_some(true)
    } else {
        (jobs < population && people > limit).then_some(false)
    }
}

/// Where one lot of migrants goes.
struct Lot {
    star: usize,
    planet: usize,
    region: usize,
    who: People,
    owner: EmpireId,
    amount: Fixed,
    /// Whether they may leave their planet: the product of the `mEmigrat`
    /// multipliers on their region's lists is not 0.
    abroad: bool,
}

/// `0x6b76b0`: move one lot of migrants.
///
/// A lot of more than one unit that may leave its planet goes in
/// about-unit pieces (the lot over itself rounded). Each piece draws a
/// planet among those within reach by [`planet_pull`] (the list is made
/// once for the lot; [`share`]) and then a region on it ([`pick_region`]; a planet with
/// no region for them leaves the list). A lot that may not leave draws a
/// region of its own planet. The piece moves only up to the planet's
/// [`arrival_cap`], and the rest of it stays: the lot is still counted
/// down by the whole piece
/// (`docs/original-bugs.md`). A lot ends
/// when less than a quarter of a piece is left, or nowhere pulls.
///
/// A region of a planet nobody owns that takes people is their empire's
/// ([`Region::holder`]); the planet follows at the next ownership check
/// ([`claimant`]).
fn place<'a>(
    cx: &Cx<'a>,
    systems: &mut [Option<StarSystem>],
    flows: &mut Flows<'a>,
    reach: &[Option<u8>],
    lot: &Lot,
    rng: &mut GameRng,
) {
    let mut left = lot.amount;
    let mut piece = lot.amount;
    if lot.abroad && lot.amount > Fixed::ONE {
        let pieces = lot.amount.round();
        if pieces > 0 {
            piece = lot.amount.div_int(pieces);
        }
    }
    let home = (lot.star, lot.planet);
    let mut list: Vec<((usize, usize), i64)> = Vec::new();
    while left > Fixed::ZERO {
        piece = piece.min(left);
        let to = if lot.abroad {
            if list.is_empty() {
                for (s, d) in reach.iter().enumerate() {
                    let (Some(d), Some(system)) = (*d, systems.get(s).and_then(Option::as_ref))
                    else {
                        continue;
                    };
                    for (p, planet) in system.planets.iter().enumerate() {
                        let at = flows.first[s] + p;
                        let star = StarId(s as u32);
                        let w = planet_pull(cx, flows, at, star, planet, lot.who, lot.owner, d);
                        if w > 0 {
                            list.push(((s, p), w));
                        }
                    }
                }
            }
            let mut found = None;
            while found.is_none() && !list.is_empty() {
                let Some((s, p)) = crate::ground::top_pick(&list, share(), rng) else {
                    break;
                };
                let planet = systems
                    .get_mut(s)
                    .and_then(Option::as_mut)
                    .and_then(|sys| sys.planets.get_mut(p));
                let from = ((s, p) == home).then_some(lot.region);
                let region = planet.and_then(|planet| {
                    let at = flows.first[s] + p;
                    let site = flows.site(cx, at, StarId(s as u32), planet, lot.owner);
                    let region = pick_region(cx, site, planet, from, lot.who, rng);
                    site.remember(cx, planet, from);
                    region
                });
                match region {
                    Some(r) => found = Some((s, p, r)),
                    // Each planet is on the list once.
                    None => list.retain(|e| e.0 != (s, p)),
                }
            }
            found
        } else {
            systems
                .get_mut(lot.star)
                .and_then(Option::as_mut)
                .and_then(|sys| sys.planets.get_mut(lot.planet))
                .and_then(|planet| {
                    let star = StarId(lot.star as u32);
                    let at = flows.first[lot.star] + lot.planet;
                    let site = flows.site(cx, at, star, planet, lot.owner);
                    let from = Some(lot.region);
                    let region = pick_region(cx, site, planet, from, lot.who, rng);
                    site.remember(cx, planet, from);
                    region
                })
                .map(|r| (lot.star, lot.planet, r))
        };
        let Some((s, p, r)) = to else {
            break;
        };
        let at = flows.first[s] + p;
        let cap = arrival_cap(cx.tables, flows.growth[at], flows.arrived[at]);
        let moved = piece.min(cap);
        if moved > Fixed::ZERO {
            let source = systems
                .get_mut(lot.star)
                .and_then(Option::as_mut)
                .and_then(|sys| sys.planets.get_mut(lot.planet))
                .and_then(|planet| {
                    let free = planet.owner.is_none() || cx.conquests_in_battle;
                    Some((planet.body.regions.get_mut(lot.region)?, free))
                });
            if let Some((source, free)) = source {
                add(source, free, -moved);
            }
            let planet = systems
                .get_mut(s)
                .and_then(Option::as_mut)
                .and_then(|sys| sys.planets.get_mut(p));
            if let Some(planet) = planet {
                let own = cx.empire(planet.owner).map(|(i, _)| people_of(&i));
                let free = planet.owner.is_none() || cx.conquests_in_battle;
                if let Some(region) = planet.body.regions.get_mut(r) {
                    arrive(region, free, (lot.who, own), moved);
                    if planet.owner.is_none() && region.population > Fixed::ZERO {
                        region.holder = Some(lot.owner);
                    }
                }
            }
            if (s, p) != home {
                flows.arrived[at] += moved;
                // Both planets' figures for the turn (`0x6b76b0`).
                let mut note = |(s, p): (usize, usize), f: fn(&mut PeopleMoves) -> &mut Fixed| {
                    let system = systems.get_mut(s).and_then(Option::as_mut);
                    if let Some(planet) = system.and_then(|sys| sys.planets.get_mut(p)) {
                        *f(&mut planet.moves) += moved;
                    }
                };
                note((s, p), |m| &mut m.arrived);
                note(home, |m| &mut m.left);
            }
        }
        left -= piece;
        if left < piece.div_int(4) {
            left = Fixed::ZERO;
        }
    }
}

/// What [`migrate`] needs of the map besides the systems.
pub(crate) struct Map<'a> {
    pub ways: Ways<'a>,
    /// Each empire's systems and its planets there, by slot, in the order
    /// it gained them ([`walk_order`]).
    pub orders: &'a [Vec<(StarId, Vec<u8>)>],
}

/// The order the original goes through an empire's systems (empire slot
/// 182, `0x6763d0`) and its planets in each (`0x6b5080`): its own lists,
/// so the order it gained them. `systems` is every system it has or had
/// planets in ([`crate::Empire::systems`]) and `held` those with planets
/// now ([`crate::GameState::planet_order`]). A system without planets
/// stays, for the regions the empire may hold on planets nobody owns.
pub(crate) fn walk_order(
    systems: &[StarId],
    held: Vec<(StarId, Vec<u8>)>,
) -> Vec<(StarId, Vec<u8>)> {
    let lost = |s: &&StarId| !held.iter().any(|(star, _)| star == *s);
    let mut out: Vec<_> = systems
        .iter()
        .filter(lost)
        .map(|&star| (star, Vec::new()))
        .collect();
    out.extend(held);
    // Stable: systems newer than the list stay last, as they were gained.
    out.sort_by_key(|(star, _)| systems.iter().position(|s| s == star).unwrap_or(usize::MAX));
    out
}

/// One turn of migration (`0x6b7000`, after every star's turn).
///
/// Empire by empire in slot order, system by system and planet by planet
/// in the order the empire gained them ([`walk_order`]), every region of
/// the empire's planets rolls 1 to 100 against its
/// [`push_score`]. When the score is higher, the [`eligible`] share of
/// its people leave as one lot ([`place`]). The order matters: a planet
/// takes only so many people a turn ([`arrival_cap`]), so the oldest
/// systems fill the best planets and the lots of the newest colonies
/// mostly find them full and stay home.
///
/// In each system the regions it holds on planets nobody owns come after
/// those of its own planets (`0x6b7100`).
///
/// Returns the planets that took people from another planet, by star
/// and orbit, with how many: the turn's reports name those an empire
/// made its target.
pub(crate) fn migrate(
    cx: &Cx<'_>,
    map: &Map<'_>,
    systems: &mut [Option<StarSystem>],
    growth: &[Vec<Fixed>],
    rng: &mut GameRng,
) -> Vec<(StarId, u8, Fixed)> {
    let mut first = Vec::with_capacity(systems.len());
    let mut count = 0;
    for system in systems.iter() {
        first.push(count);
        count += system.as_ref().map_or(0, |s| s.planets.len());
    }
    let mut flows = Flows {
        first,
        growth: (0..count)
            .map(|i| {
                growth
                    .get(i)
                    .map_or(Fixed::ZERO, |d| d.iter().fold(Fixed::ZERO, |a, &g| a + g))
            })
            .collect(),
        arrived: vec![Fixed::ZERO; count],
        base: vec![Vec::new(); count],
        sites: (0..count).map(|_| Vec::new()).collect(),
    };
    let emigrate = Tag::new("mEmigrat");
    for e in 0..cx.empires.len().min(32) {
        let owner = EmpireId(e as u32);
        if cx.empire(Some(owner)).is_none() {
            continue;
        }
        let planets = || systems.iter().flatten().flat_map(|s| &s.planets);
        if !planets().any(|p| p.owner == Some(owner) || holds_region(p, owner)) {
            continue;
        }
        let targets = planets().filter(|p| targeted(p, owner)).count() as i64;
        let known = map.orders.get(e).map_or(&[][..], Vec::as_slice);
        let newer = (0..systems.len()).filter(|&s| !known.iter().any(|(k, _)| k.0 as usize == s));
        let walk = known
            .iter()
            .map(|(star, orbits)| (star.0 as usize, orbits.as_slice()))
            .chain(newer.map(|s| (s, &[][..])));
        for (s, orbits) in walk {
            if s >= systems.len() {
                continue;
            }
            let of = |mine: fn(&Planet, EmpireId) -> bool| {
                let system = systems[s].iter();
                let planets = system.flat_map(|sys| sys.planets.iter().enumerate());
                planets.filter(move |(_, p)| mine(p, owner)).map(|(i, _)| i)
            };
            let mut held: Vec<usize> = of(|p, e| p.owner == Some(e)).collect();
            held.sort_by_key(|&i| {
                let orbit = systems[s].as_ref().map(|sys| sys.planets[i].orbit);
                let at = orbits.iter().position(|o| Some(*o) == orbit);
                at.unwrap_or(usize::MAX)
            });
            held.extend(of(|p, e| p.owner.is_none() && holds_region(p, e)));
            if held.is_empty() {
                continue;
            }
            let star = StarId(s as u32);
            let reach = jumps(&map.ways, systems, star, owner);
            for p in held {
                let Some(planet) = systems[s].as_ref().and_then(|sys| sys.planets.get(p)) else {
                    continue;
                };
                let mut site = Site::held(cx, star, planet, owner);
                for r in 0..planet.body.regions.len() {
                    let Some(planet) = systems[s].as_ref().and_then(|sys| sys.planets.get(p))
                    else {
                        break;
                    };
                    let Some(region) = planet.body.regions.get(r) else {
                        break;
                    };
                    if planet.owner.or(region.holder) != Some(owner) {
                        continue;
                    }
                    let Some(who) = site.living(planet, r) else {
                        continue;
                    };
                    let Some(limit) = site.limit(cx, planet, who, r) else {
                        continue;
                    };
                    let jobs =
                        crate::economy::region_jobs(&cx.rules.dea, &cx.rules.research, region);
                    let score = push_score(
                        cx.tables,
                        region.unrest_state,
                        region.population,
                        limit,
                        jobs,
                        targeted(planet, owner),
                        targets,
                    );
                    if score <= rng.range_i64(1, 101) {
                        continue;
                    }
                    let Some(share) = eligible(cx.tables, region.population, limit) else {
                        continue;
                    };
                    let abroad = site.info(cx, who).map_or(true, |info| {
                        site.lists.region_mul(&info, r, emigrate) != Fixed::ZERO
                    });
                    let lot = Lot {
                        star: s,
                        planet: p,
                        region: r,
                        who,
                        owner,
                        amount: region.population * share,
                        abroad,
                    };
                    place(cx, systems, &mut flows, &reach, &lot, rng);
                }
            }
        }
    }
    let mut out = Vec::new();
    for (s, system) in systems.iter().enumerate() {
        for (p, planet) in system.iter().flat_map(|s| s.planets.iter().enumerate()) {
            let arrived = flows.arrived[flows.first[s] + p];
            if arrived > Fixed::ZERO {
                out.push((StarId(s as u32), planet.orbit, arrived));
            }
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    #[test]
    fn a_new_planet_goes_to_the_empire_with_the_most_people() {
        use super::{claimant, EmpireId, Fixed};
        let region = |empire: Option<u32>, hundredths| super::Region {
            holder: empire.map(EmpireId),
            population: Fixed::from_int(hundredths).div_int(100),
            ..crate::planet_buildings::tests::region([None; 3], 0)
        };
        // Less than one unit is not enough, nor are natives.
        assert_eq!(claimant(&[region(Some(2), 99), region(None, 500)]), None);
        assert_eq!(claimant(&[region(Some(2), 100)]), Some(EmpireId(2)));
        // An empire's regions count together.
        let both = [
            region(Some(3), 120),
            region(Some(2), 70),
            region(Some(2), 70),
        ];
        assert_eq!(claimant(&both), Some(EmpireId(2)));
        // The first met wins a draw.
        let draw = [region(Some(3), 200), region(Some(2), 200)];
        assert_eq!(claimant(&draw), Some(EmpireId(3)));
    }

    #[test]
    fn migrants_leave_the_oldest_systems_first() {
        use super::{walk_order, StarId};
        // Star 21 was gained first, then 25, 10 and 2; 25 has no planet
        // of the empire any more, and 7 and 4 are too new for the list.
        let systems = [21, 25, 10, 2].map(StarId);
        let held = [
            (10, vec![6, 4, 5, 2]),
            (7, vec![1]),
            (21, vec![3, 1]),
            (2, vec![4]),
            (4, vec![2]),
        ];
        let held = held.map(|(s, o)| (StarId(s), o)).to_vec();
        let order: Vec<_> = walk_order(&systems, held)
            .into_iter()
            .map(|(s, orbits)| (s.0, orbits))
            .collect();
        let expected = [
            (21, vec![3, 1]),
            (25, vec![]),
            (10, vec![6, 4, 5, 2]),
            (2, vec![4]),
            (7, vec![1]),
            (4, vec![2]),
        ];
        assert_eq!(order, expected);
    }

    #[test]
    fn people_stay_who_they_are_when_a_planet_changes_hands() {
        use super::{rename, Fixed, People, Region};
        let who = |species| Some(People { species, race: 1 });
        let region = |population, people| Region {
            holder: None,
            terrain: 0,
            ecosystem: 0,
            population: Fixed::from_int(population),
            people,
            areas: Default::default(),
            unrest: Fixed::ZERO,
            unrest_state: 0,
            buildings: Vec::new(),
            area_buildings: Default::default(),
            labourers: Default::default(),
            eco_raised: 0,
            eco_new: 0,
            infrastructure: Fixed::ONE,
            remembered: None,
            kept: Default::default(),
            specials: Vec::new(),
            marked: Default::default(),
        };
        // The old owner's own, the new owner's, natives, and no one.
        let mut r = [
            region(3, None),
            region(2, who(5)),
            region(1, who(11)),
            region(0, None),
        ];
        let names = |r: &[Region]| r.iter().map(|r| r.people).collect::<Vec<_>>();
        rename(&mut r, who(4), who(5));
        assert_eq!(names(&r), [who(4), None, who(11), None]);
        // Nobody's planet names everyone, and the first owner takes back
        // its own.
        rename(&mut r, who(5), None);
        assert_eq!(names(&r), [who(4), who(5), who(11), None]);
        rename(&mut r, None, who(4));
        assert_eq!(names(&r), [None, who(5), who(11), None]);
    }

    #[test]
    fn the_ithkul_count_the_regions_of_those_they_can_eat() {
        let who = |species, race| Some(People { species, race });
        let meat = |p: People| p.species != 9;
        // Own race, own species, food, no food, nobody.
        let live = [who(5, 1), who(5, 2), who(3, 1), who(9, 1), None];
        let at = |w: Option<People>| alike(live.into_iter(), w.unwrap(), meat);
        assert_eq!(at(who(5, 1)), Some((2, 1)));
        assert_eq!(at(who(3, 1)), Some((1, 1)));
        assert_eq!(at(who(3, 2)), Some((1, 0)));
        // Other peoples everywhere leave no room.
        let full = [who(9, 1), who(3, 1)].into_iter();
        assert_eq!(alike(full, who(5, 1).unwrap(), meat), None);
    }

    use super::*;

    fn f(text: &str) -> Fixed {
        Fixed::parse_decimal(text).unwrap()
    }

    /// Made-up tables: nothing here is the game's.
    pub(crate) fn tables() -> MigrationTables {
        let mut stay = [0; moo3_data::rules::migration::SPECIES];
        stay[1] = 40;
        stay[2] = 100;
        MigrationTables {
            stay,
            room: [[3, 2, 1]; 8],
            moving: [
                (f("0.125"), f("1")),
                (f("0.25"), f("0.5")),
                (f("0.5"), f("0.25")),
                (f("1"), f("0.125")),
                (f("1"), f("0.125")),
                (f("1"), f("0.125")),
                (f("1"), f("0.0625")),
            ],
            pull: [[2, 3]; 11],
            pull_cut: [[2, 3]; 11],
            misc: [
                [Fixed::ZERO; 2],
                [Fixed::ZERO; 2],
                [Fixed::ZERO; 2],
                [f("0.5"), f("0.75")],
                [f("0.25"), f("4")],
            ],
            push: [7, 3, 11, 30, 20],
            planet_pull: [0; 12],
            region_pull: [0; 13],
        }
    }

    #[test]
    fn growth_leaves_on_a_roll_or_when_the_region_is_crowded() {
        let t = tables();
        let mut rng = GameRng::new(7);
        let grew = f("0.5");
        let two = Fixed::from_int(2);
        // Species 2 always stays (100 is above every roll); a sum below 0
        // keeps everyone too.
        for _ in 0..200 {
            let none = spill_amount(&t, &mut rng, grew, two, two, 2, 0);
            assert_eq!(none, Fixed::ZERO);
            let none = spill_amount(&t, &mut rng, grew, two, two, 1, -41);
            assert_eq!(none, Fixed::ZERO);
        }
        // Species 1 stays at 40: rolls 41 to 99 send the whole growth.
        let gone = (0..1000)
            .filter(|_| spill_amount(&t, &mut rng, grew, two, two, 1, 0) == grew)
            .count();
        assert!((520..660).contains(&gone), "{gone}");
        // `GrowPush` adds to the stay.
        let gone = (0..1000)
            .filter(|_| spill_amount(&t, &mut rng, grew, two, two, 1, 50) == grew)
            .count();
        assert!((50..140).contains(&gone), "{gone}");
        // Little growth: no roll. Three units where the limit is 2: 30
        // tenths, the line at 2000 x 0.0075 = 14, so 1.6 leave.
        let mut quiet = GameRng::new(1);
        let slow = f("0.01");
        let out = spill_amount(&t, &mut quiet, slow, Fixed::from_int(3), two, 1, 0);
        assert_eq!(out, f("1.6"));
        let out = spill_amount(&t, &mut quiet, slow, Fixed::ONE, two, 1, 0);
        assert_eq!(out, Fixed::ZERO);
        assert_eq!(quiet.next_u64(), GameRng::new(1).next_u64());
    }

    #[test]
    fn jobs_past_the_table_read_the_next_one() {
        let t = tables();
        assert_eq!(jobs_pull(&t, 0), Fixed::from_int(2));
        assert_eq!(jobs_pull(&t, 10), Fixed::from_int(2));
        assert_eq!(jobs_pull(&t, 11), f("0.125"));
        assert_eq!(jobs_pull(&t, 13), f("0.5"));
        assert_eq!(jobs_pull(&t, 18), Fixed::ZERO);
        assert_eq!(jobs_pull(&t, -1), Fixed::ZERO);
    }

    #[test]
    fn unrest_crowding_and_targets_push() {
        let t = tables();
        let score = |state, pop: &str, jobs: &str, on_target, targets| {
            push_score(
                &t,
                state,
                f(pop),
                Fixed::from_int(4),
                f(jobs),
                on_target,
                targets,
            )
        };
        // Content, under the natural limit (half of 4), with work: nothing.
        assert_eq!(score(0, "1", "1", false, 3), 0);
        // More people than jobs: the empire's 3 targets pull at 20 each,
        // unless the planet is one.
        assert_eq!(score(0, "1", "0.5", false, 3), 60);
        assert_eq!(score(0, "1", "0.5", true, 3), 0);
        // Unrest: 11 a state, 30 in revolt, and nobody leaves a
        // subjugated region.
        assert_eq!(score(2, "1", "1", true, 0), 22);
        assert_eq!(score(3, "1", "1", false, 1), 53);
        assert_eq!(score(4, "1", "1", true, 0), 30);
        assert_eq!(score(5, "3.9", "0", false, 9), 0);
        // 2.5 units: 25 tenths against a natural line of 20: 5 x 3.
        assert_eq!(score(0, "2.5", "9", true, 0), 15);
        // 3.5 units: 15 over the natural line, 5 over the crowded one
        // (30): 15 x 3 + 5 x 7.
        assert_eq!(score(0, "3.5", "9", true, 0), 80);
        assert_eq!(score(1, "3.5", "9", false, 2), 80 + 11 + 40);
    }

    #[test]
    fn the_share_that_moves_and_the_cap_on_arrivals() {
        let t = tables();
        let limit = Fixed::from_int(8);
        let share = |pop: &str| eligible(&t, f(pop), limit).unwrap();
        // An eighth full or less: everyone may go.
        assert_eq!(share("1"), Fixed::ONE);
        assert_eq!(share("1.5"), f("0.5"));
        assert_eq!(share("4"), f("0.25"));
        assert_eq!(share("8"), f("0.125"));
        // Fuller than every row: the last row.
        assert_eq!(share("9"), f("0.0625"));
        assert_eq!(eligible(&t, Fixed::ONE, Fixed::ZERO), None);
        // A planet takes its growth x 4, or a quarter of a unit if that
        // is more, less what came already.
        let cap = |grew: &str, came: &str| arrival_cap(&t, f(grew), f(came));
        assert_eq!(cap("0", "0"), f("0.25"));
        assert_eq!(cap("0.5", "0"), Fixed::from_int(2));
        assert_eq!(cap("0.5", "1.5"), f("0.5"));
        assert_eq!(cap("0.01", "0.125"), f("0.125"));
        assert_eq!(cap("0.5", "3"), Fixed::ZERO);
    }

    #[test]
    fn a_governor_turns_its_planets_mark_on_and_off() {
        let say =
            |on, pop: &str, jobs: &str| governor_target(on, f(pop), f(jobs), Fixed::from_int(8));
        // Off: spare jobs, or under a quarter of the limit of 8.
        assert_eq!(say(false, "3", "4"), Some(true));
        assert_eq!(say(false, "1.5", "0"), Some(true));
        assert_eq!(say(false, "2", "2"), None);
        assert_eq!(say(false, "3", "2"), None);
        // On: only a planet with neither stops.
        assert_eq!(say(true, "3", "2"), Some(false));
        assert_eq!(say(true, "3", "3"), None);
        assert_eq!(say(true, "3", "4"), None);
        assert_eq!(say(true, "2", "1"), None);
    }

    #[test]
    fn three_quarters_full_is_the_line() {
        let at = |fill: &str| Crowding {
            fill: f(fill),
            limit: Fixed::ONE,
        };
        assert!(may_target(&at("0.5")) && !outgrown(&at("0.5")));
        assert!(!may_target(&at("0.75")) && !outgrown(&at("0.75")));
        assert!(!may_target(&at("1")) && outgrown(&at("1")));
    }

    #[test]
    fn the_most_numerous_people_speak_for_a_planet() {
        let who = |species| Some(People { species, race: 0 });
        let empty = crate::planet_buildings::tests::region([None; 3], 0);
        let mut regions = vec![empty; 4];
        assert_eq!(main_people(&regions, who(1)), None);
        let set = [(None, "2"), (who(9), "1.5"), (who(9), "1"), (who(7), "0")];
        for (r, (people, n)) in regions.iter_mut().zip(set) {
            r.people = people;
            r.population = f(n);
        }
        assert_eq!(main_people(&regions, who(1)), who(9));
        // As many people: those in more regions.
        regions[0].population = f("2.5");
        assert_eq!(main_people(&regions, who(1)), who(9));
        regions[0].population = f("3");
        assert_eq!(main_people(&regions, who(1)), who(1));
    }
}
