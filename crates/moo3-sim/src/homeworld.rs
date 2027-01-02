//! Each empire's race, its homeworld at the starting star, and population
//! growth each turn (plan item 3.5). See
//! `docs/reverse-engineering/population.md`.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x676580: SpcePort modifier above 0: the Space Port area may be built.

use std::sync::Arc;

use moo3_core::{EmpireId, Fixed, GameRng, StarId};
use moo3_data::rules::dea::DeaTables;
use moo3_data::rules::government::GovernmentTables;
use moo3_data::rules::homeworld::{HomeworldKind, Homeworlds};
use moo3_data::rules::population::PopulationTables;
use moo3_data::rules::race::Race;
use moo3_data::rules::starsheet::StarSheet;
use moo3_data::rules::{GameRules, SpeciesHabitability};

use crate::economy::{BaseValues, Conditions, Context, Local, Species};
use crate::government::{
    empire_taxes, planet_taxes, planet_unrest, system_taxes, tags as unrest_tags, tax_unrest,
    update_unrest, viceroy_rate, Collection, TaxRates,
};
use crate::modifiers::{Combine, Entry, Modifiers, Tag};
use crate::population::{
    climate_class, ecosystem_mult, growth, moon_share, planet_share, region_limit, CapModifiers,
    Growth, GrowthModifiers, Lifestyle,
};
use crate::system::{Body, HomeworldSpecies, People, Planet, Region, StarSystem};

/// The rules for races and their planets that the simulation reads during
/// a game.
#[derive(Debug, Clone, PartialEq)]
pub struct RaceRules {
    pub races: Vec<Race>,
    /// What CUSTOMIZE offers each race.
    pub picks: moo3_data::rules::race::RacePicks,
    /// The races players changed with CUSTOMIZE, one per empire.
    pub custom: Vec<CustomRace>,
    /// This game's peoples: whose are whose.
    pub peoples: Peoples,
    pub habitability: Vec<SpeciesHabitability>,
    pub homeworlds: Homeworlds,
    pub population: PopulationTables,
    /// People moving between regions and planets (`Population.txt`),
    /// when the rules have it.
    pub migration: Option<moo3_data::rules::MigrationTables>,
    /// The pictures planets are drawn with (`terrainmaps.txt`).
    pub planet_pictures: Option<moo3_data::rules::PlanetPictures>,
    /// 0 (easiest) to 4; picks the block of homeworld templates.
    pub difficulty: usize,
    /// Smallest planet a homeworld replaces (`HomeworldSelection`).
    pub min_homeworld_size: u8,
    /// A homeworld site's worth must be above this, by species
    /// (`IdealValues`, see [`best_system`]).
    pub ideal_values: [i64; 8],
    /// Economy area tables (`DEATables`).
    pub dea: DeaTables,
    pub base_values: BaseValues,
    /// Governments and taxes (`GovernModifiers`).
    pub government: GovernmentTables,
    /// `UnrestEffects` as modifier lists, by unrest state.
    pub state_mods: Vec<Modifiers>,
    /// Schools and fields of study (`TechTables`).
    pub research: crate::research::ResearchRules,
    /// Entourage leaders (`LeaderPersonality`).
    pub leaders: crate::leaders::LeaderRules,
    /// Ground combat tables.
    pub ground: moo3_data::rules::GroundRules,
    /// Starting relations and their drift (`BaseRelations`).
    pub diplomacy: moo3_data::rules::DiplomacyRules,
    /// The Orion Senate (`OrionSenate`).
    pub senate: moo3_data::rules::SenateRules,
    pub spies: moo3_data::rules::SpyRules,
    pub events: moo3_data::rules::EventRules,
    pub power: moo3_data::rules::PowerRules,
    pub antarans: moo3_data::rules::AntaranRules,
    /// Forced labour (`ForcedLabor.txt`).
    pub labour: moo3_data::rules::LabourRules,
    /// Where new economy areas go (`AITables`).
    pub placement: moo3_data::rules::PlacementWeights,
    /// The planet governor's values (`AIPlanet`).
    pub planet_ai: moo3_data::rules::PlanetAiValues,
    /// Development plans for planet classes (`DevelopmentPlans`).
    pub development_plans: moo3_data::rules::DevelopmentPlans,
    /// What the AI weighs when it orders ships and troops.
    pub military_build: moo3_data::rules::fleet::MilitaryBuild,
    /// Leader names, learned from `wsLeaderNames.txt`; empty without it.
    pub names: crate::names::NameRules,
    /// The timed game's interest rate moves (`InterestRateAdjust`).
    pub interest: moo3_data::rules::RateAdjustments,
    /// What found event specials start (`Specials.txt`'s `EffectTable`).
    pub special_events: Vec<moo3_data::rules::specials::planet::EffectRow>,
    /// The share of a building's price pulling it down pays back
    /// (`CostandValue` `ScrapVal`, row 0).
    pub scrap_value: Fixed,
    /// An earlier build's rule, set while a turn of its day is played again
    /// ([`crate::PastRules::moons_share_specials`]).
    pub moons_share_specials: bool,
    /// Another: the tables the original misreads are as their files have them
    /// ([`Self::read_tables`]).
    pub tables_by_file: bool,
    /// Whether a special on a planet nobody owns counts once, as in version 1.3, and not
    /// twice ([`crate::specials::copies`]). The game keeps it in step with its version
    /// ([`crate::GameState::counts_once`]).
    pub specials_once: bool,
}

// The race table's food columns are `f64`, but nothing compares them in a
// way that could be NaN: the rules are loaded once and only read.
impl Eq for RaceRules {}

impl RaceRules {
    pub fn new(rules: &GameRules, difficulty: usize) -> Arc<Self> {
        Arc::new(Self::build(rules, difficulty))
    }

    /// As [`Self::new`], with the leader name lists (`wsLeaderNames.txt`).
    pub fn with_names(
        rules: &GameRules,
        difficulty: usize,
        names: &moo3_data::strings::StringTable,
    ) -> Arc<Self> {
        Arc::new(Self {
            names: crate::names::NameRules::learn(names),
            ..Self::build(rules, difficulty)
        })
    }

    fn build(rules: &GameRules, difficulty: usize) -> Self {
        let mut research = crate::research::ResearchRules::new(
            &rules.tech,
            &rules.research,
            &rules.modifier_scale,
        );
        research.name_stats(&rules.tech, &rules.combat);
        Self {
            races: rules.races.clone(),
            picks: rules.race_picks.clone(),
            custom: Vec::new(),
            peoples: Peoples::default(),
            habitability: rules.habitability.clone(),
            homeworlds: rules.homeworlds.clone(),
            population: rules.population.clone(),
            migration: rules.migration.clone(),
            planet_pictures: rules.planet_pictures.clone(),
            difficulty: difficulty.min(4),
            min_homeworld_size: rules.start.min_homeworld_size.clamp(0, 12) as u8,
            ideal_values: rules.start.ideal_planet,
            dea: rules.dea.clone(),
            base_values: BaseValues::new(&rules.dea),
            government: rules.government.clone(),
            state_mods: rules
                .government
                .unrest_effects
                .iter()
                .map(|l| Modifiers(l.iter().filter_map(Entry::from_data).collect()))
                .collect(),
            research,
            leaders: crate::leaders::LeaderRules::from_data(&rules.leaders),
            ground: rules.ground.clone(),
            diplomacy: rules.diplomacy.clone(),
            senate: rules.senate.clone(),
            spies: rules.spies.clone(),
            events: rules.events.clone(),
            power: rules.power.clone(),
            antarans: rules.antarans,
            labour: rules.labour,
            placement: rules.placement,
            planet_ai: rules.planet_ai.clone(),
            development_plans: rules.development_plans.clone(),
            military_build: rules.military_build.clone(),
            names: crate::names::NameRules::default(),
            interest: rules.interest,
            special_events: rules.planet_specials.effects.clone(),
            scrap_value: rules.scrap_values[0],
            moons_share_specials: false,
            tables_by_file: false,
            specials_once: false,
        }
    }

    /// Have the governments' starting relations, the pull of a region on
    /// people who move and the chance of a mobilization center as the original
    /// reads them, or as earlier builds did ([`crate::PastRules::tables_by_file`]).
    pub fn read_tables(&mut self, by_file: bool) {
        if self.tables_by_file == by_file {
            return;
        }
        self.tables_by_file = by_file;
        let d = &mut self.diplomacy;
        std::mem::swap(&mut d.government, &mut d.government_cut);
        if let Some(m) = self.migration.as_mut() {
            std::mem::swap(&mut m.pull, &mut m.pull_cut);
        }
        let b = &mut self.military_build;
        std::mem::swap(&mut b.deployment_center, &mut b.deployment_by_file);
    }

    /// The race choice for a species family and its race number (as the
    /// original's race tags give them, `RACE7002` being species 7, race
    /// 2), or [`crate::empire::ELDER_RACE`] for the New Orions'.
    pub fn choice_for(&self, species: i64, race: i64) -> Option<u8> {
        if species == crate::empire::ELDER_SPECIES && race == 0 {
            return Some(crate::empire::ELDER_RACE);
        }
        let r = self
            .races
            .iter()
            .find(|r| r.species == species && r.race == race)?;
        let group = r.ui_species?;
        let nth = self
            .races
            .iter()
            .filter(|x| x.ui_species == Some(group))
            .position(|x| std::ptr::eq(x, r))?;
        let choice = i64::from(crate::empire::SPECIES_GROUPS) * nth as i64 + group;
        u8::try_from(choice).ok()
    }

    /// The row in [`Self::races`] of a race choice.
    fn index(&self, choice: u8) -> Option<usize> {
        if choice == crate::empire::ELDER_RACE {
            return self
                .races
                .iter()
                .position(|r| r.species == crate::empire::ELDER_SPECIES && r.race == 0);
        }
        let group = i64::from(choice % crate::empire::SPECIES_GROUPS);
        let nth = usize::from(choice / crate::empire::SPECIES_GROUPS);
        Some(
            self.races
                .iter()
                .enumerate()
                .filter(|(_, r)| r.ui_species == Some(group))
                .nth(nth)?
                .0,
        )
    }

    /// The race of a race choice ([`crate::empire::race_choice`]), or the
    /// New Orions' for [`crate::empire::ELDER_RACE`].
    pub fn race(&self, choice: u8) -> Option<RaceInfo<'_>> {
        let index = self.index(choice)?;
        let series = self.government.race_series.get(index).copied().flatten();
        self.info(&self.races[index], series)
    }

    /// The species and race of the race table's row `name`, as a cause of
    /// unrest is called after a region's people.
    pub fn row_named(&self, name: &str) -> Option<(i64, i64)> {
        let row = self.races.iter().find(|r| r.name == name)?;
        Some((row.species, row.race))
    }

    /// The rules of a people wherever it lives: its row of the race table,
    /// or for the people of an empire changed with CUSTOMIZE its picks
    /// ([`CustomRace::people`]). An empire's number ([`Peoples`]) stands for
    /// the race it started with.
    pub fn people(&self, people: crate::system::People) -> Option<RaceInfo<'_>> {
        if let Some(c) = self.custom.iter().find(|c| c.people() == people) {
            return self.custom_info(c);
        }
        if let Some(choice) = self.peoples.choice(people.race) {
            let info = self.race(choice)?;
            return Some(RaceInfo {
                people_race: Some(people.race),
                ..info
            });
        }
        let race = self
            .races
            .iter()
            .find(|r| r.species == i64::from(people.species) && r.race == i64::from(people.race))?;
        self.info(race, None)
    }

    /// An empire's race: its own picks if a player changed them with
    /// CUSTOMIZE, otherwise its race choice's. An empire that broke away
    /// has its people's ([`Peoples`]).
    pub fn race_for(&self, empire: EmpireId, choice: u8) -> Option<RaceInfo<'_>> {
        let kin = self.peoples.kin(empire);
        match self.custom.iter().find(|c| c.empire == kin) {
            Some(c) => self.custom_info(c),
            None => Some(RaceInfo {
                people_race: self.peoples.number(kin),
                ..self.race(choice)?
            }),
        }
    }

    /// `people` by the race table's own number, as one race's peoples were
    /// all named until network protocol 44. A race changed with CUSTOMIZE
    /// keeps its number.
    pub fn by_table(&self, people: People) -> People {
        if self.custom.iter().any(|c| c.people() == people) {
            return people;
        }
        let started = self.peoples.started(people.race);
        let race = started.and_then(|(_, choice)| self.race(choice));
        People {
            race: race
                .and_then(|i| u8::try_from(i.race.race).ok())
                .unwrap_or(people.race),
            ..people
        }
    }

    /// A race choice's own Orion Senate pick.
    pub fn start(&self, choice: u8) -> crate::start::StartPreference {
        self.race(choice).map_or_else(Default::default, |i| {
            crate::start::StartPreference::of(i.race)
        })
    }

    /// A race choice's own picks, as RESET ALL PICKS sets them
    /// (`0x426a90`): in each one-of pick the first option that costs the
    /// race nothing, and in the special attributes every one that does.
    pub fn default_picks(&self, choice: u8) -> Option<Vec<u32>> {
        let race = &self.races[self.index(choice)?];
        let key = (race.species, race.race);
        self.picks
            .tables
            .iter()
            .map(|t| {
                let costs = t.costs(key)?;
                let free = costs.iter().enumerate().filter(|(_, c)| **c == Some(0));
                Some(if t.checkbox {
                    free.fold(0, |bits, (i, _)| bits | 1 << i)
                } else {
                    free.map(|(i, _)| i as u32).next().unwrap_or(0)
                })
            })
            .collect()
    }

    /// What the race's picks spend of its points; `Err` if any pick is
    /// not one the race may take.
    pub fn spent(&self, choice: u8, picks: &[u32]) -> Result<i64, PickError> {
        let race = &self.races[self.index(choice).ok_or(PickError::NoRace)?];
        let key = (race.species, race.race);
        if picks.len() != self.picks.tables.len() {
            return Err(PickError::Count);
        }
        let mut spent = 0;
        for (table, (t, &pick)) in self.picks.tables.iter().zip(picks).enumerate() {
            let costs = t.costs(key).ok_or(PickError::NoRace)?;
            let chosen: Vec<usize> = if t.checkbox {
                (0..32).filter(|i| pick & (1 << i) != 0).collect()
            } else {
                vec![pick as usize]
            };
            for i in chosen {
                spent += costs
                    .get(i)
                    .copied()
                    .flatten()
                    .ok_or(PickError::Option { table })?;
            }
        }
        Ok(spent)
    }

    /// A race choice changed by `picks` (one per pick table: the option
    /// taken, or the special attributes' options as bits). CONFIRM takes
    /// them only when they spend no more than the race's points
    /// (`0x4258c0`). The race's picks become the options' modifiers, and
    /// its government series is the one picked (`_GSeries`).
    pub fn customised(&self, choice: u8, picks: &[u32]) -> Result<CustomPicks, PickError> {
        let race = &self.races[self.index(choice).ok_or(PickError::NoRace)?];
        let spent = self.spent(choice, picks)?;
        let points = self.picks.points((race.species, race.race));
        if spent > points {
            return Err(PickError::Points { spent, points });
        }
        let mut out = race.clone();
        out.picks.clear();
        out.creativity.clear();
        let mut series = None;
        let mut senate = 0;
        let mut homeworld = [None; 2];
        for (t, &pick) in self.picks.tables.iter().zip(picks) {
            for (i, option) in t.options.iter().enumerate() {
                let taken = if t.checkbox {
                    i < 32 && pick & (1 << i) != 0
                } else {
                    i == pick as usize
                };
                if !taken {
                    continue;
                }
                for m in &option.modifiers {
                    let v = match m.value {
                        moo3_data::modifier::Value::Number(v) => v as i64,
                        moo3_data::modifier::Value::Range(a, _) => a as i64,
                    };
                    match m.tag.as_str() {
                        "_GSeries" => series = u8::try_from(v).ok(),
                        "_Senate" => senate = v,
                        "_PMine" => homeworld[0] = u8::try_from(v).ok(),
                        "_BioD" => homeworld[1] = u8::try_from(v).ok(),
                        _ => {}
                    }
                }
                out.picks.extend(option.modifiers.iter().cloned());
                if t.table == "RaceCreativity" {
                    out.creativity.extend(option.modifiers.iter().cloned());
                }
            }
        }
        Ok(CustomPicks {
            race: out,
            series,
            start: crate::start::StartPreference::from_pick(senate),
            homeworld,
        })
    }

    fn custom_info<'a>(&'a self, c: &'a CustomRace) -> Option<RaceInfo<'a>> {
        Some(RaceInfo {
            people_race: Some(c.people().race),
            ..self.info(&c.race, c.series)?
        })
    }

    /// What the simulation knows of a race and its government series.
    fn info<'a>(&'a self, race: &'a Race, series: Option<u8>) -> Option<RaceInfo<'a>> {
        let habitability = self
            .habitability
            .iter()
            .find(|h| h.species == race.species)?;
        let gravity = usize::try_from(race.species)
            .ok()
            .and_then(|i| self.population.preferred_gravity.get(i))
            .copied()
            .unwrap_or(2);
        Some(RaceInfo {
            race,
            habitability,
            lifestyle: Lifestyle::from_environ(race.environment),
            gravity,
            series,
            people_race: None,
        })
    }
}

/// Whose people are whose. The original gives every empire of a new game a
/// race record of its own, numbered by its slot plus 4 (`0x6cb3a0`), so two
/// empires that start with one race are two peoples. An empire that breaks
/// away keeps its people's number (`0x4adbf0`): it is one people with the
/// empire they came from, and with every other such.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Peoples {
    /// The empires the game started with and their race choices. A number
    /// stays good when its empire is long dead.
    pub starters: Vec<(EmpireId, u8)>,
    /// The empires that broke away, and whose people theirs are
    /// ([`crate::Empire::kin`]).
    pub(crate) kin: Vec<(EmpireId, EmpireId)>,
    /// Peoples go by the race table's numbers, all of one race the same, as
    /// until network protocol 44 ([`crate::PastRules::peoples_by_race`]).
    pub(crate) by_table: bool,
}

impl Peoples {
    /// The first number of an empire (`0x6cb3a0`); those below are rows of
    /// the race table.
    const FIRST: u8 = 4;

    /// Whose people `empire`'s are: its own, unless it broke away.
    pub fn kin(&self, empire: EmpireId) -> EmpireId {
        let of = self.kin.iter().find(|k| k.0 == empire);
        of.map_or(empire, |k| k.1)
    }

    /// Takes down whose people the empires' are.
    pub(crate) fn follow(&mut self, empires: &[crate::Empire]) {
        let others = empires.iter().filter(|e| e.kin != e.id);
        self.kin = others.map(|e| (e.id, e.kin)).collect();
    }

    /// The number of the people `empire` started with, where the game
    /// knows it.
    fn number(&self, empire: EmpireId) -> Option<u8> {
        let known = !self.by_table && self.starters.iter().any(|s| s.0 == empire);
        known.then(|| u8::try_from(empire.0).map_or(u8::MAX, |id| id.saturating_add(Self::FIRST)))
    }

    /// The empire that started with the people of `number`, and its race
    /// choice.
    pub(crate) fn started(&self, number: u8) -> Option<(EmpireId, u8)> {
        let id = EmpireId(u32::from(number.checked_sub(Self::FIRST)?));
        self.starters.iter().find(|s| s.0 == id).copied()
    }

    /// The race choice of the people of `number`.
    fn choice(&self, number: u8) -> Option<u8> {
        let started = self.started(number).filter(|_| !self.by_table);
        started.map(|s| s.1)
    }

    /// Whether peoples go by the race table's numbers.
    pub fn by_table(&self) -> bool {
        self.by_table
    }
}

/// A race a player changed with CUSTOMIZE, for one empire.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomRace {
    pub empire: EmpireId,
    pub race: Race,
    /// The government series picked (`_GSeries`).
    pub series: Option<u8>,
    /// The homeworld's minerals and biodiversity picked
    /// ([`CustomPicks::homeworld`]).
    pub homeworld: [Option<u8>; 2],
}

impl CustomRace {
    /// Its people, apart from any other empire's of the race. The original
    /// numbers every player's own race record by the player's slot plus 4
    /// (`0x6cb3a0`), so its picks go wherever its people do ([`Peoples`]).
    pub fn people(&self) -> People {
        People {
            species: u8::try_from(self.race.species).unwrap_or(u8::MAX),
            race: u8::try_from(self.empire.0 + 4).unwrap_or(u8::MAX),
        }
    }
}

/// What a race's picks make of it ([`RaceRules::customised`]).
#[derive(Debug, Clone, PartialEq)]
pub struct CustomPicks {
    pub race: Race,
    pub series: Option<u8>,
    /// Where the empire starts, by its Orion Senate pick (`_Senate`: 0
    /// either, 1 not a member, 2 a member).
    pub start: crate::start::StartPreference,
    /// Its homeworld's minerals and biodiversity (`_PMine` and `_BioD`,
    /// race record `+6` and `+7`), which take the place of the template's
    /// (`0x4106b0`).
    pub homeworld: [Option<u8>; 2],
}

/// Why a race's picks were refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickError {
    /// No such race choice, or a pick table has no row for it.
    NoRace,
    /// Not one pick for each pick table.
    Count,
    /// A pick names an option the table does not have or the race may not
    /// take (`X`).
    Option { table: usize },
    /// The picks spend more than the race's points.
    Points { spent: i64, points: i64 },
}

/// What the simulation needs to know about one race.
#[derive(Debug, Clone, Copy)]
pub struct RaceInfo<'a> {
    pub race: &'a Race,
    pub habitability: &'a SpeciesHabitability,
    pub lifestyle: Lifestyle,
    /// Preferred gravity, 0 to 4.
    pub gravity: u8,
    /// Government series the race starts in (see
    /// [`GovernmentTables::race_series`]).
    pub series: Option<u8>,
    /// What its people go by, when that is not its race's number
    /// ([`CustomRace::people`]).
    pub people_race: Option<u8>,
}

impl RaceInfo<'_> {
    /// What a region of `planet` holds for this race at most (region slot
    /// 15, `0x6bc420`).
    pub fn limit(&self, tables: &PopulationTables, planet: &Planet) -> Fixed {
        self.limit_with(tables, planet, &Modifiers::default())
    }

    /// The limit with the `MaxPop` modifiers (add sums and multipliers)
    /// and the `MnMaxPop` add sums of `mods`, and the moons' climate
    /// classes shifted by the `TFormRin` level in them (empire slot
    /// `0x358`). Both read the same list here; a turn gives the
    /// moons the empire's own only ([`RaceInfo::region_limits`]).
    pub fn limit_with(
        &self,
        tables: &PopulationTables,
        planet: &Planet,
        mods: &Modifiers,
    ) -> Fixed {
        region_limit(
            tables,
            &planet.body,
            &planet.moons,
            self.habitability,
            self.lifestyle,
            CapModifiers::of(mods),
        )
    }

    /// What each region of `planet` holds for this race (region slot 15,
    /// `0x6bc420`): [`RaceInfo::limit_with`], with two things from the
    /// region's own list. On an owned planet the planet's own figure is
    /// scaled by the region's ecosystem (region slot 85, `0x6c0040`,
    /// which only an empire's planets run, adds it as a `MaxPop`
    /// multiplier); and the `MaxPop` entries of the region's own specials
    /// and buildings count ([`crate::planet_buildings::region_list`]).
    /// `mods` is what the planet's own figure reads, `asker` what the moons'
    /// shares do: the asking empire's own lists only (`0x6b1e30`), without
    /// what is on the planet.
    pub fn region_limits(
        &self,
        rules: &RaceRules,
        planet: &Planet,
        mods: &Modifiers,
        asker: &Modifiers,
    ) -> Vec<Fixed> {
        let moons = match rules.moons_share_specials {
            true => mods,
            false => asker,
        };
        let lists = region_lists(rules, planet);
        let owned = planet.owner.is_some();
        let copies = crate::specials::copies(owned, rules.specials_once);
        self.region_limits_as(
            &rules.population,
            planet,
            (mods, moons),
            &lists,
            (owned, copies),
        )
    }

    /// [`RaceInfo::region_limits`] with the regions' own `lists` as they
    /// were built for a planet that was `owned` or not. The lists are built
    /// before the turn's colony ships land, so on the turn a planet is
    /// settled its regions still have an unowned planet's lists: no
    /// ecosystem scaling, and its specials in `copies`
    /// ([`crate::specials::copies`]). The planet's own figure reads the
    /// first modifiers, its moons' shares the second
    /// ([`PlanetLists::terms`]).
    pub fn region_limits_as(
        &self,
        tables: &PopulationTables,
        planet: &Planet,
        (mods, moons): (&Modifiers, &Modifiers),
        lists: &[Modifiers],
        (owned, copies): (bool, usize),
    ) -> Vec<Fixed> {
        let max_pop = Tag::new("MaxPop");
        let (base, moons) = (CapModifiers::of(mods), CapModifiers::of(moons));
        let moons = planet.moons.iter().fold(Fixed::ZERO, |a, m| {
            a + moon_share(
                tables,
                m,
                planet.body.size,
                self.habitability,
                self.lifestyle,
                moons,
            )
        });
        planet
            .body
            .regions
            .iter()
            .zip(lists)
            .map(|(r, own)| {
                let mut caps = base;
                for _ in 0..copies {
                    caps.max_pop += own.add(max_pop);
                    caps.max_pop_mult = caps.max_pop_mult * own.mul(max_pop);
                }
                if owned {
                    caps.max_pop_mult =
                        caps.max_pop_mult * ecosystem_mult(tables, r.listed_ecosystem());
                }
                planet_share(
                    tables,
                    &planet.body,
                    self.habitability,
                    self.lifestyle,
                    caps,
                ) + moons
            })
            .collect()
    }

    /// The race's own modifiers, those of its default picks (mining,
    /// manufacturing, research and the rest, which `0x6c9410` applies to
    /// a premade race) and `effects` (its empire's technologies).
    pub fn modifiers(&self, effects: &[Entry]) -> Modifiers {
        let race = self.race.modifiers.iter().chain(&self.race.picks);
        // Room for all of it at once, and for what a planet's own
        // buildings add: this list is made many thousands of times a turn.
        let room = self.race.modifiers.len() + self.race.picks.len() + effects.len() + 32;
        let mut m = Vec::with_capacity(room);
        m.extend(race.filter_map(Entry::from_data));
        m.extend_from_slice(effects);
        Modifiers(m)
    }
}

/// Where a homeworld goes when the original's search (`0x406180`) finds
/// no system: the planet, sized for a homeworld, where the race could live
/// best; any planet if none is that size; orbit 3 in an empty system. The
/// original's own behaviour then is not traced.
fn homeworld_orbit(rules: &RaceRules, info: &RaceInfo<'_>, system: &StarSystem) -> u8 {
    let lo = rules.min_homeworld_size;
    let best = |sized: bool| {
        let mut best: Option<(Fixed, u8)> = None;
        for p in &system.planets {
            let size = p.body.size;
            if sized && !(lo..=lo.saturating_add(3)).contains(&size) {
                continue;
            }
            let v = info.limit(&rules.population, p);
            if best.map_or(true, |(b, _)| v > b) {
                best = Some((v, p.orbit));
            }
        }
        best.map(|(_, o)| o)
    };
    best(true).or_else(|| best(false)).unwrap_or(3)
}

/// The original's fixed-point to int (`0x6f3bb0`): truncate toward zero,
/// then add 1 when any fraction bit is set. Ceiling for positive values;
/// a negative value with a fraction comes out one high (-1.5 gives 0).
pub(crate) fn to_int_up(v: Fixed) -> i64 {
    let raw = v.raw();
    raw / 65536 + i64::from(raw & 0xffff != 0)
}

/// A planet's worth as a homeworld site (planet slot `0x264`,
/// `0x6a81e0`, mode 2): 0 when someone owns it or no region is free for
/// the empire's people (empty and nobody's or the empire's, or already
/// holding its own species and race); else its base value (planet slot
/// `0x260`) under the empire's modifiers, as an int. Mode 2 sees the planet
/// perfectly and skips the AI's situation factors.
pub(crate) fn site_worth(
    rules: &RaceRules,
    info: &RaceInfo<'_>,
    mods: &Modifiers,
    empire: EmpireId,
    planet: &Planet,
) -> i64 {
    if planet.owner.is_some() {
        return 0;
    }
    let own = crate::migration::people_of(info);
    let free = planet.body.regions.iter().any(|r| {
        (r.population <= Fixed::ZERO && r.holder.map_or(true, |h| h == empire))
            || r.people == Some(own)
    });
    if !free {
        return 0;
    }
    let (regions, gravity) = colony_regions(rules, info, mods, planet);
    to_int_up(crate::settling::base_value(
        &regions,
        gravity,
        &rules.population.growth_rate,
    ))
}

/// One system's total and its best planet's orbit and size for an empire
/// (`0x405ff0`). A system where an empire already has a presence scores 0
/// (star slot `0x6c`: its list of empires' systems is not empty), as do
/// black holes and neutron stars (no system here). Every planet adds its
/// [`site_worth`]; the best is the highest worth strictly above `ideal`
/// (`IdealValues`). The total counts only when a planet is at least
/// `MinHomeworldSize`. Moons are not in the system's planet list, so the
/// original's moon test (`0x406160`) never matters here.
pub(crate) fn score_system(
    rules: &RaceRules,
    info: &RaceInfo<'_>,
    mods: &Modifiers,
    empire: EmpireId,
    system: &StarSystem,
    ideal: i64,
) -> (i64, Option<(u8, u8)>) {
    if system.planets.iter().any(|p| p.owner.is_some()) {
        return (0, None);
    }
    let mut total = 0i64;
    let mut best_worth = ideal;
    let mut best = None;
    let mut sized = false;
    for p in &system.planets {
        let w = site_worth(rules, info, mods, empire, p);
        total = total.saturating_add(w);
        if w > best_worth {
            best_worth = w;
            best = Some((p.orbit, p.body.size));
        }
        sized |= p.body.size >= rules.min_homeworld_size;
    }
    (if sized { total } else { 0 }, best)
}

/// The system with the highest total for an empire (`0x406180`), the
/// first on a tie, among those whose best planet is from
/// `MinHomeworldSize` to 3 above; its star and the best planet's orbit.
/// `None` when no system scores above 0.
pub(crate) fn best_system(
    rules: &RaceRules,
    info: &RaceInfo<'_>,
    mods: &Modifiers,
    empire: EmpireId,
    systems: &[Option<StarSystem>],
) -> Option<(usize, u8)> {
    let lo = rules.min_homeworld_size;
    // By the species' position in the table; row 0 past the eighth.
    let row = usize::try_from(info.race.species)
        .ok()
        .filter(|&s| s < rules.ideal_values.len())
        .unwrap_or(0);
    let ideal = rules.ideal_values[row];
    let mut top = 0i64;
    let mut found = None;
    for (star, system) in systems.iter().enumerate() {
        let Some(system) = system else { continue };
        let (total, best) = score_system(rules, info, mods, empire, system, ideal);
        let Some((orbit, size)) = best else { continue };
        if total > top && (lo..=lo.saturating_add(3)).contains(&size) {
            top = total;
            found = Some((star, orbit));
        }
    }
    found
}

/// Swap the systems at two stars (`0x40ff40`): the star itself (its name,
/// class and kind) and its planets move; the position and the lanes stay
/// with the place. Nebulae are kept with the place too (not traced).
pub(crate) fn swap_systems(galaxy: &mut crate::galaxy::Galaxy, a: usize, b: usize) {
    if a == b || a >= galaxy.systems.len() || b >= galaxy.systems.len() {
        return;
    }
    galaxy.systems.swap(a, b);
    if a < galaxy.names.len() && b < galaxy.names.len() {
        galaxy.names.swap(a, b);
    }
    if a < galaxy.stars.len() && b < galaxy.stars.len() {
        let kind = galaxy.stars[a].kind;
        galaxy.stars[a].kind = galaxy.stars[b].kind;
        galaxy.stars[b].kind = kind;
    }
}

/// One empire's seat for [`place_homeworlds`]: its id, race choice,
/// starting star (if it got one) and modifiers at game start.
pub(crate) struct Seat<'a> {
    pub(crate) id: EmpireId,
    pub(crate) race: u8,
    pub(crate) start: Option<StarId>,
    pub(crate) effects: &'a [Entry],
}

/// Build each empire's homeworld (`0x405260`), slot order, the New Orions
/// first: find the best system in the galaxy for its race
/// ([`best_system`]), build the homeworld there in place of the best
/// planet (a template row for the race's species family at the game's
/// difficulty, drawn at random, then the planet, `0x4106b0`, and its
/// moons), then swap that system to the empire's starting star
/// ([`swap_systems`]). An empire with no starting star keeps the system
/// where it was found. Orion's star is then named "Orion". The planet
/// replaced goes with its specials (`0x410b10`); an Antaran X on it lets
/// its artifact go (`0x6c5f60`). Returns each empire's home star.
///
/// The New Orions' home gets its buildings by `own`, what they knew before
/// `0x40a780` gave them their technologies, everyone else's by `first`,
/// what they know after: `0x405260` calls it between the two. Without `own`
/// every home goes by `first`, as before network protocol 58.
pub(crate) fn place_homeworlds(
    rules: &RaceRules,
    sheet: &StarSheet,
    galaxy: &mut crate::galaxy::Galaxy,
    seats: &[Seat<'_>],
    [own, first]: [Option<&crate::research::Research>; 2],
    artifacts: &mut crate::antarans::Antarans,
    seed: u64,
) -> Vec<Option<StarId>> {
    let mut homes = Vec::with_capacity(seats.len());
    for seat in seats {
        let id = seat.id;
        let Some(info) = rules.race(seat.race) else {
            homes.push(seat.start);
            continue;
        };
        let mods = info.modifiers(seat.effects);
        let found = best_system(rules, &info, &mods, id, &galaxy.systems);
        let (at, orbit) = match (found, seat.start) {
            (Some((star, orbit)), _) => (star, Some(orbit)),
            (None, Some(start)) => (start.0 as usize, None),
            (None, None) => {
                homes.push(None);
                continue;
            }
        };
        let species = info.habitability.species;
        let templates = rules
            .homeworlds
            .for_difficulty(HomeworldKind::for_species(species), rules.difficulty);
        let Some(Some(system)) = galaxy.systems.get_mut(at) else {
            homes.push(seat.start);
            continue;
        };
        if templates.is_empty() {
            homes.push(seat.start);
            continue;
        }
        let mut rng = GameRng::stream(
            seed,
            &[0, crate::state::streams::GALAXY, 3, u64::from(id.0)],
        );
        let mut template = templates[rng.range_i64(0, templates.len() as i64) as usize].clone();
        let custom = rules.custom.iter().find(|c| c.empire == id);
        let [minerals, biodiversity] = custom.map_or([None; 2], |c| c.homeworld);
        if let Some(m) = minerals.filter(|&m| m < 6) {
            template.minerals = i64::from(m);
        }
        if let Some(b) = biodiversity.filter(|&b| b < 5) {
            template.biodiversity = i64::from(b);
        }
        let orbit = orbit.unwrap_or_else(|| homeworld_orbit(rules, &info, system));
        let mut planet = Planet::homeworld(
            &template,
            HomeworldSpecies {
                habitability: info.habitability,
                gravity: info.gravity,
            },
            rules.homeworlds.moon(species),
            orbit,
            &mut rng,
        );
        planet.owner = Some(id);
        if let (Some(b), Some(research)) = (
            rules
                .homeworlds
                .buildings(HomeworldKind::for_species(species)),
            own.filter(|_| id == crate::empire::NEW_ORIONS).or(first),
        ) {
            add_home_buildings(&rules.research, research, b, &mut planet, own.is_none());
        }
        let old = system.place_homeworld(sheet, planet);
        let mut lost = old.iter().flat_map(|p| &p.body.regions);
        // The first region with one (planet slot 344, `0x693e50`).
        if let Some(k) = lost.find_map(|r| crate::specials::antaran_x(&r.specials)) {
            artifacts.release(usize::from(k));
        }
        let home = match seat.start {
            Some(start) => {
                swap_systems(galaxy, at, start.0 as usize);
                start
            }
            None => StarId(at as u32),
        };
        if id == crate::empire::NEW_ORIONS {
            if let Some(name) = galaxy.names.get_mut(home.0 as usize) {
                *name = ORION.to_owned();
            }
        }
        homes.push(Some(home));
    }
    homes
}

/// The name Orion's star takes once its system is in place (`0x405260`).
pub const ORION: &str = "Orion";

/// The homeworld's starting buildings (`0x40a540`): the table's planet
/// buildings (kept in the original's map order, each once), its region
/// buildings in every region, and each area kind's buildings in every area
/// of that kind. Only buildings whose field levels `research` has are
/// built; the original checks the first empire's research (record 0, the
/// New Orions) for every homeworld, as it is when that home is made. No
/// empire has the Antaran field, so a building that needs it is left out
/// but with `antaran`, as before network protocol 58.
fn add_home_buildings(
    rules: &crate::research::ResearchRules,
    research: &crate::research::Research,
    table: &moo3_data::rules::homeworld::HomeBuildings,
    planet: &mut Planet,
    antaran: bool,
) {
    use crate::planet_buildings::{qualifies, rule};
    let ok = |id: &String| {
        let t = Tag::new(id);
        let held = || rule(rules, t).is_some_and(|a| a.requires.iter().all(|r| !r.antaran));
        (qualifies(rules, research, t) && (antaran || held())).then_some(t)
    };
    let mut on_planet: Vec<(Tag, [u8; 8])> = table
        .planet
        .iter()
        .filter_map(|id| ok(id).map(|t| (t, crate::research::map_key(id))))
        .collect();
    on_planet.sort_by_key(|&(_, k)| k);
    on_planet.dedup_by_key(|&mut (_, k)| k);
    planet
        .buildings
        .extend(on_planet.into_iter().map(|(t, _)| t));
    for region in &mut planet.body.regions {
        region.buildings.extend(table.region.iter().filter_map(ok));
        for slot in 0..3 {
            let Some(kind) = region.areas.0[slot] else {
                continue;
            };
            let list = usize::from(kind.code())
                .checked_sub(1)
                .and_then(|i| table.areas.get(i));
            if let Some(list) = list {
                region.area_buildings[slot].extend(list.iter().filter_map(ok));
            }
        }
    }
}

/// What one people's growth on a planet reads besides the region
/// (`0x6bccc0`): each region's limit and the climate class for them, how
/// well they are fed, and the modifiers.
pub(crate) struct GrowthTerms {
    pub(crate) limits: Vec<Fixed>,
    pub(crate) class: u8,
    food: Fixed,
    /// `mPopGrow` when fed, `StrvRate` when starving.
    tag: Tag,
    modifiers: GrowthModifiers,
}

impl GrowthTerms {
    fn new(
        tables: &PopulationTables,
        planet: &Planet,
        info: &RaceInfo<'_>,
        (mods, moons, growth): (&Modifiers, &Modifiers, &Modifiers),
        lists: &[Modifiers],
        built: (bool, usize),
    ) -> Self {
        let food = crate::economy::food_share(
            &planet.economy,
            share(info.race.bio_food),
            share(info.race.mineral_food),
        );
        // `0x6bccc0` reads `mPopGrow` when fed and `StrvRate` when starving.
        let tag = Tag::new(if food < Fixed::from_ratio(1, 2).unwrap_or(Fixed::ZERO) {
            "StrvRate"
        } else {
            "mPopGrow"
        });
        Self {
            limits: info.region_limits_as(tables, planet, (mods, moons), lists, built),
            class: climate_class(tables, &planet.body, info.habitability),
            food,
            tag,
            modifiers: GrowthModifiers {
                mult: growth.mul(tag),
                add: growth.add(tag),
            },
        }
    }

    /// Whether these people are starving here: growth then sets the
    /// region's flag (`+0x88`).
    pub(crate) fn starving(&self) -> bool {
        self.tag == Tag::new("StrvRate")
    }

    /// The modifiers for one region: the planet's with the region's own
    /// `own` list, `copies` times.
    fn modifiers(&self, own: &Modifiers, copies: usize) -> GrowthModifiers {
        let mut m = self.modifiers;
        for _ in 0..copies {
            m.mult = m.mult * own.mul(self.tag);
            m.add += own.add(self.tag);
        }
        m
    }
}

/// Each region's own list ([`crate::planet_buildings::region_list`]).
fn region_lists(rules: &RaceRules, planet: &Planet) -> Vec<Modifiers> {
    let regions = planet.body.regions.iter();
    regions
        .map(|r| crate::planet_buildings::region_list(&rules.research, r))
        .collect()
}

/// The modifier lists a planet's regions answer from, as the turn built
/// them (`0x4ac140`, at the start of ageing).
pub(crate) struct PlanetLists {
    /// What every people here reads after its own race's modifiers: the
    /// asking empire's technologies, then the planet's own list.
    chain: Modifiers,
    /// How many of the chain's first entries are the asking empire's.
    asker: usize,
    /// Each region's own list, once.
    regions: Vec<Modifiers>,
    /// How many times the planet's specials are on its lists
    /// ([`crate::specials::copies`]).
    pub(crate) copies: usize,
    /// Whether the lists were built for an owned planet.
    owned: bool,
    /// Whether the asker's `MaxPop` and `MnMaxPop` count in the planet's own
    /// figure, not in its moons' shares alone ([`PlanetLists::terms`]).
    whole: bool,
    /// Whether the planet's own list counts in its moons' shares too
    /// ([`RaceRules::moons_share_specials`]).
    moons_share: bool,
    /// The asking empire's technologies for the moons' shares, where it is
    /// not the empire at the head of the chain ([`PlanetLists::asked_by`]).
    visitor: Option<Vec<Entry>>,
}

impl PlanetLists {
    /// The lists of `planet` as `asker` reads them: its owner, or the
    /// empire asking about a planet nobody owns. `fresh` marks a planet
    /// settled since the lists were built: its lists are still an
    /// unowned planet's, with its specials twice (but in version 1.3) and no
    /// ecosystem scaling, though the new owner's own lists already count.
    pub(crate) fn new(
        rules: &RaceRules,
        planet: &Planet,
        asker: Option<(&RaceInfo<'_>, &[Entry])>,
        fresh: bool,
    ) -> Self {
        let owned = planet.owner.is_some() && !fresh;
        let copies = crate::specials::copies(owned, rules.specials_once);
        let mut chain: Vec<Entry> = Vec::new();
        if let Some((_, effects)) = asker {
            chain.extend_from_slice(effects);
        }
        let asker = chain.len();
        chain.extend_from_slice(&planet.event_effects);
        for _ in 0..copies {
            chain.extend(crate::specials::planet_effects(planet));
        }
        for &id in &planet.buildings {
            chain.extend_from_slice(crate::planet_buildings::values(&rules.research, id));
        }
        Self {
            chain: Modifiers(chain),
            asker,
            regions: region_lists(rules, planet),
            copies,
            owned,
            whole: planet.owner.is_some(),
            moons_share: rules.moons_share_specials,
            visitor: None,
        }
    }

    /// The lists of an owned planet as another empire asks about it: the
    /// moons' shares count the technologies of the empire that asks
    /// (`0x6b1e30`), the planet's own figure its owner's.
    pub(crate) fn asked_by(mut self, effects: &[Entry]) -> Self {
        self.visitor = Some(effects.to_vec());
        self
    }

    /// The lists by the rule until network protocol 35, if `past`
    /// ([`crate::state::PastRules::holders_limits_whole`]).
    pub(crate) fn by_past(mut self, past: bool) -> Self {
        self.whole |= past;
        self
    }

    /// The lists of a planet nobody had settled when they were built: it
    /// has no colony record (`+0x15c`) until the ownership check makes one
    /// (`0x6923c0`), and without it planet slot 46 (`0x6a1f20`) leaves the
    /// planet's own list out. The regions' lists still count.
    pub(crate) fn bare(mut self) -> Self {
        self.chain.0.truncate(self.asker);
        self
    }

    /// The row of modifiers `info`'s people bring (`0x6cab60`).
    fn row(&self, info: &RaceInfo<'_>) -> Modifiers {
        Modifiers(people_row(info))
    }

    /// The planet's chain: its own list and its reader's.
    pub(crate) fn chain(&self) -> &Modifiers {
        &self.chain
    }

    /// The product of a tag's multipliers on a region's whole chain
    /// (region slot 41, `0x6c0160`): its people's own race row, the
    /// region's own list and the planet's chain.
    pub(crate) fn region_mul(&self, info: &RaceInfo<'_>, region: usize, tag: Tag) -> Fixed {
        let race = self.row(info);
        let own = self
            .regions
            .get(region)
            .map_or(Fixed::ONE, |own| own.mul(tag));
        (0..self.copies).fold(race.mul(tag) * self.chain.mul(tag), |a, _| a * own)
    }

    /// The chain as the planet's own figure reads it.
    fn own_chain(&self) -> impl Iterator<Item = Entry> + '_ {
        let left_out = [Tag::new("MaxPop"), Tag::new("MnMaxPop")];
        let entries = self.chain.0.iter().enumerate();
        entries
            .filter(move |(i, e)| self.whole || *i >= self.asker || !left_out.contains(&e.tag))
            .map(|(_, e)| *e)
    }

    /// What `info`'s people read here. What is on the planet itself, such as
    /// its caves' `MaxPop`, counts in its own figure and not in the moons'
    /// shares: they read the asking empire's lists only (`0x6b1e30`, which
    /// asks the empire's slot `0xb8`). On a planet nobody owns the asking
    /// empire's technologies count for the moons' shares of the limit
    /// (`0x6b1e30`), but its `MaxPop` and `MnMaxPop` not for the planet's own
    /// figure (`0x6bc420` adds them for the Guardian's planets only, and
    /// `0x698f60` reads the owner's `MnMaxPop`), nor any of them for how
    /// fast people grow, which only reads the planet's own chain.
    pub(crate) fn terms(
        &self,
        tables: &PopulationTables,
        planet: &Planet,
        info: &RaceInfo<'_>,
    ) -> GrowthTerms {
        let mut mods = self.row(info);
        match &self.visitor {
            Some(effects) => {
                mods.0.extend_from_slice(effects);
            }
            None => mods.0.extend_from_slice(&self.chain.0[..self.asker]),
        }
        if self.moons_share {
            mods.0.extend_from_slice(&self.chain.0[self.asker..]);
        }
        let mut own = self.row(info);
        own.0.extend(self.own_chain());
        let mut growth = self.row(info);
        let from = if self.owned { 0 } else { self.asker };
        growth.0.extend_from_slice(&self.chain.0[from..]);
        GrowthTerms::new(
            tables,
            planet,
            info,
            (&own, &mods, &growth),
            &self.regions,
            (self.owned, self.copies),
        )
    }

    /// What each region holds when asked for no species, as an empty
    /// region is ([`crate::population::empty_limit`]), with the same
    /// lists as [`RaceInfo::region_limits_as`]. A moon's share is 0 for no
    /// species (`0x6b1e30`); `moons_count` is the rule until network
    /// protocol 65, which added the moons' regions.
    pub(crate) fn empty_limits(
        &self,
        tables: &PopulationTables,
        planet: &Planet,
        moons_count: bool,
    ) -> Vec<Fixed> {
        let counted = if moons_count { &planet.moons[..] } else { &[] };
        let max_pop = Tag::new("MaxPop");
        let whole = CapModifiers::of(&self.chain);
        let base = CapModifiers::of(&Modifiers(self.own_chain().collect()));
        planet
            .body
            .regions
            .iter()
            .zip(&self.regions)
            .map(|(r, own)| {
                let (mut caps, mut moons) = (base, whole);
                for _ in 0..self.copies {
                    caps.max_pop += own.add(max_pop);
                    caps.max_pop_mult = caps.max_pop_mult * own.mul(max_pop);
                    moons.max_pop += own.add(max_pop);
                }
                if self.owned {
                    caps.max_pop_mult =
                        caps.max_pop_mult * ecosystem_mult(tables, r.listed_ecosystem());
                }
                crate::population::empty_limit(tables, &planet.body, counted, (caps, moons))
            })
            .collect()
    }
}

/// A planet as one empire (or nobody) reads it, for [`grow`].
struct Asker<'a> {
    lists: PlanetLists,
    /// The empire's own race.
    own: Option<RaceInfo<'a>>,
    /// What each people here reads, as they are met.
    terms: Vec<(People, Option<GrowthTerms>)>,
}

/// One turn of population growth on every planet with people
/// (`0x6bccc0` per region, from planet slot 358, `0x699150`, which each
/// star runs for all its planets, owned or not), fed by the share of
/// food needs last turn's economy met. `empires` is each empire's race
/// and its technologies' effects, by slot.
///
/// Each region grows by its own people's rules: the owner's, or those of
/// the other people living there ([`crate::system::Region::others`]),
/// such as natives. Their limit, climate class and food weights are
/// their own species' and race's. The modifiers are the region's own
/// list, the people's own race's (region slot 41, `0x6c0160`) and the
/// planet's chain: the planet's list and its owner's. On a planet nobody
/// owns no economy runs, so its people count as fed, and its specials
/// count twice, but in version 1.3 ([`crate::specials::copies`]). So do those of a planet
/// settled this turn (`fresh`, by star and orbit): the colony ships land
/// before growth, after the turn's lists were built
/// ([`PlanetLists::new`]). There a region's limit counts the technologies
/// of the empire that holds the region (`+0x8`) in the moons' shares, its
/// growth rate does not ([`PlanetLists::terms`]). One where nobody lived either (`bare`) does
/// not read its own list ([`PlanetLists::bare`]).
///
/// Returns each region's change, planet by planet in the systems' order,
/// for [`apply_growth`], and how many starved on each planet where some did
/// ([`crate::TurnReport::starved`]). `past` is [`PlanetLists::by_past`]'s.
pub(crate) fn grow(
    rules: &RaceRules,
    systems: &[Option<StarSystem>],
    empires: &[(u8, &[Entry])],
    fresh: &[(moo3_core::StarId, u8)],
    bare: &[(moo3_core::StarId, u8)],
    past: bool,
) -> (Vec<Vec<Fixed>>, crate::state::Starved) {
    let tables = &rules.population;
    let mut out = Vec::new();
    let mut starved = Vec::new();
    let planets = systems.iter().enumerate().flat_map(|(i, s)| {
        s.iter()
            .flat_map(|s| &s.planets)
            .map(move |p| (moo3_core::StarId(i as u32), p))
    });
    for (star, planet) in planets {
        out.push(Vec::new());
        let owner = planet
            .owner
            .and_then(|o| Some((o, empires.get(o.0 as usize)?)))
            .and_then(|(o, &(c, fx))| rules.race_for(o, c).map(|i| (i, fx)));
        if owner.is_none() && planet.body.regions.iter().all(|r| r.others().is_none()) {
            continue;
        }
        // The planet as its owner reads it or, when nobody owns it, as the
        // empire that holds each region does.
        let fresh = fresh.contains(&(star, planet.orbit));
        let bare = bare.contains(&(star, planet.orbit));
        let mut askers: Vec<(Option<EmpireId>, Asker<'_>)> = Vec::new();
        let mut deltas = Vec::new();
        let mut gone = Fixed::ZERO;
        for (i, region) in planet.body.regions.iter().enumerate() {
            let holder = planet.owner.or(region.holder);
            let at = match askers.iter().position(|(e, _)| *e == holder) {
                Some(at) => at,
                None => {
                    let who = holder
                        .and_then(|o| Some((o, empires.get(o.0 as usize)?)))
                        .and_then(|(o, &(c, fx))| rules.race_for(o, c).map(|i| (i, fx)));
                    let read = who.as_ref().map(|(i, fx)| (i, *fx));
                    let mut lists = PlanetLists::new(rules, planet, read, fresh).by_past(past);
                    if bare {
                        lists = lists.bare();
                    }
                    askers.push((
                        holder,
                        Asker {
                            lists,
                            own: who.map(|(i, _)| i),
                            terms: Vec::new(),
                        },
                    ));
                    askers.len() - 1
                }
            };
            let asker = &mut askers[at].1;
            let me = asker.own.as_ref().map(crate::migration::people_of);
            // On a planet nobody owns every region names its people.
            let people = region.others().or(me.filter(|_| owner.is_some()));
            let at = people.map(|people| {
                let known = asker.terms.iter().position(|(p, _)| *p == people);
                known.unwrap_or_else(|| {
                    let info = if Some(people) == me {
                        asker.own
                    } else {
                        rules.people(people)
                    };
                    let terms = info.map(|i| asker.lists.terms(tables, planet, &i));
                    asker.terms.push((people, terms));
                    asker.terms.len() - 1
                })
            });
            let lists = &asker.lists;
            let t = at.and_then(|at| asker.terms[at].1.as_ref());
            let grown = t.map_or_else(Growth::default, |t| {
                growth(
                    tables,
                    region.population,
                    t.limits.get(i).copied().unwrap_or(Fixed::ZERO),
                    t.class,
                    region.ecosystem,
                    t.food,
                    t.modifiers(&lists.regions[i], lists.copies),
                )
            });
            if grown.starving && grown.delta < Fixed::ZERO {
                gone -= grown.delta;
            }
            deltas.push(grown.delta);
        }
        if gone > Fixed::ZERO {
            starved.push((star, planet.orbit, gone));
        }
        if let Some(last) = out.last_mut() {
            *last = deltas;
        }
    }
    (out, starved)
}

/// Adds [`grow`]'s changes to the regions through region slot 13
/// (`0x6bccc0`, [`crate::migration::add`]): one left with next to no one is
/// empty and forgets whose people they were. `crumbs_stay` is
/// [`crate::PastRules::crumbs_stay`], `freed`
/// [`crate::PastRules::conquests_in_battle`].
pub(crate) fn apply_growth(
    systems: &mut [Option<StarSystem>],
    deltas: &[Vec<Fixed>],
    crumbs_stay: bool,
    freed: bool,
) {
    let planets = systems.iter_mut().flatten().flat_map(|s| &mut s.planets);
    for (planet, deltas) in planets.zip(deltas) {
        let free = freed || planet.owner.is_none();
        for (region, &d) in planet.body.regions.iter_mut().zip(deltas) {
            if !crumbs_stay && region.population > Fixed::ZERO {
                crate::migration::add(region, free, d);
                continue;
            }
            region.population = (region.population + d).max(Fixed::ZERO);
            if region.population == Fixed::ZERO {
                region.people = None;
                if free {
                    region.holder = None;
                }
            }
        }
    }
}

/// A percentage from the race table as a share.
fn share(v: Option<f64>) -> Fixed {
    Fixed::from_raw((v.unwrap_or(0.0) * 65536.0) as i64).div_int(100)
}

/// The economy's view of a race on `planet`.
fn species_of(info: &RaceInfo<'_>, tables: &PopulationTables, planet: &Planet) -> Species {
    Species {
        family: info.race.species,
        mine_family: info.race.species,
        class: climate_class(tables, &planet.body, info.habitability),
        gravity: info.gravity,
        bio_food: share(info.race.bio_food),
        mineral_food: share(info.race.mineral_food),
    }
}

/// The row of modifiers a people brings wherever it lives (`0x6cab60`),
/// its race's picks on it: every empire's race is a record of its own
/// with them (`0x4adaf0`), and natives' races have none.
fn people_row(info: &RaceInfo<'_>) -> Vec<Entry> {
    info.modifiers(&[]).0
}

/// Who lives in each region of a planet the race `info` owns, where it is
/// not that race ([`crate::economy::Local`]): another people, or nobody.
/// Empty when every region is the owner's own people's.
pub(crate) fn locals(
    rules: &RaceRules,
    info: &RaceInfo<'_>,
    planet: &Planet,
) -> Vec<Option<Local>> {
    let own = |r: &Region| r.population > Fixed::ZERO && r.people.is_none();
    if planet.body.regions.iter().all(own) {
        return Vec::new();
    }
    let tables = &rules.population;
    // The head of [`RaceInfo::modifiers`].
    let owner_row = info.modifiers(&[]).0.len();
    let me = crate::migration::people_of(info);
    let race = |who: Option<People>| match who {
        Some(p) if p != me => rules.people(p).unwrap_or(*info),
        _ => *info,
    };
    let main = crate::migration::main_people(&planet.body.regions, Some(me));
    let local = |r: &Region| {
        let here = r.others();
        let people = race(here.or(main));
        let mut species = species_of(&people, tables, planet);
        let mut row = Vec::new();
        if here.is_some() {
            row = people_row(&people);
        } else {
            species.mine_family = -1;
        }
        Local {
            species,
            row,
            owner_row,
        }
    };
    let regions = planet.body.regions.iter();
    regions.map(|r| (!own(r)).then(|| local(r))).collect()
}

/// Where economy areas could go on a planet: what the region score reads
/// about each region, and the planet-wide checks.
pub(crate) struct AreaSites {
    pub regions: Vec<crate::improvements::RegionFacts>,
    /// The owner's `SpcePort` (empire slot `0x360`).
    /// People a region needs for a spaceport; `None` when the empire
    /// cannot build one.
    pub spaceports: Option<Fixed>,
    /// What one fully staffed factory would make here.
    pub factory: Fixed,
    /// A region with room for an area and fertility above 7, and one with
    /// room and minerals above 3.
    pub lush: bool,
    pub rich: bool,
    /// The planet's climate class for its owner's race.
    pub climate: u8,
    /// Gravity levels between the planet and what the race likes.
    pub gravity: u8,
    /// What finishing its terraforming costs and the money estimate, when
    /// it can go on.
    pub terraform: Option<(Fixed, Fixed)>,
}

/// Who counts as living in a region of a planet whose owner's people are
/// `me`: in an empty one `main`, the planet's most numerous (region slot
/// `0x60`, `0x6bf9c0`).
fn living_in(r: &crate::system::Region, me: People, main: Option<People>) -> Option<People> {
    r.others().or(if r.population > Fixed::ZERO {
        Some(me)
    } else {
        main
    })
}

/// Earlier builds' rules for what a region is good for.
#[derive(Debug, Clone, Copy, Default)]
pub struct SiteRules {
    /// [`crate::PastRules::owners_judge_sites`].
    pub owners_judge: bool,
    /// [`crate::PastRules::owners_farm`].
    pub owners_farm: bool,
}

impl SiteRules {
    pub fn of(past: &crate::PastRules) -> Self {
        SiteRules {
            owners_judge: past.owners_judge_sites,
            owners_farm: past.owners_farm,
        }
    }
}

/// [`AreaSites`] for `planet`, owned by a race `info` with `mods`. A
/// region's modifiers are the owner's with its unrest state's effects.
///
/// What a farm and a mine would give goes by the people of the region, in an
/// empty one by the planet's most numerous (region slot `0x60`, `0x6bf9c0`).
/// The owner's race row counts for both all the same, and the people's row
/// counts on top of it for the farm only (`0x66b166`, `0x66afdb`): where the
/// owner's own people live, theirs counts twice. Whether farms reach the
/// planet's climate goes by the same people, with the owner's `BioHRing`
/// (`0x6c04e0`, region slots `0xd8` and `0x5c`). `past` holds earlier
/// builds' rules.
pub(crate) fn area_sites(
    rules: &RaceRules,
    info: &RaceInfo<'_>,
    mods: &Modifiers,
    planet: &Planet,
    past: SiteRules,
) -> AreaSites {
    let tables = &rules.population;
    let asker = without_planet(rules, mods, planet);
    let limits = info.region_limits(rules, planet, mods, &asker);
    let spaceport = Tag::new("SpcePort");
    let spaceports = mods
        .level(spaceport)
        .unwrap_or_else(|| mods.add(spaceport))
        .trunc()
        > 0;
    let needed = rules.dea.population_req[crate::economy::AreaKind::Spaceport as usize - 1][1];
    let spaceports = spaceports.then_some(needed);
    let cx = Context {
        dea: &rules.dea,
        base: &rules.base_values,
        population: tables,
        species: species_of(info, tables, planet),
        mods,
        state_mods: &rules.state_mods,
        conditions: Conditions::default(),
        research: &rules.research,
        locals: &[],
    };
    let me = crate::migration::people_of(info);
    let main = crate::migration::main_people(&planet.body.regions, Some(me));
    let regions = planet
        .body
        .regions
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let m = crate::planet_buildings::region_modifiers(
                &rules.research,
                r,
                mods,
                rules.state_mods.get(usize::from(r.unrest_state)),
            )
            .unwrap_or_else(|| mods.clone());
            let here = Context { mods: &m, ..cx };
            let there = living_in(r, me, main);
            let theirs = there.filter(|&p| p != me).and_then(|p| rules.people(p));
            let people = theirs.unwrap_or(*info);
            let species = species_of(&people, tables, planet);
            let farms = crate::economy::farms_reach(&if past.owners_farm {
                cx
            } else {
                Context { species, ..cx }
            });
            let (food, minerals) = if past.owners_judge {
                crate::economy::potentials(&here, planet, r)
            } else {
                let here = Context { species, ..here };
                let food = if there.is_some() {
                    let row = people_row(&people);
                    let mut farm = Vec::with_capacity(m.0.len() + row.len());
                    farm.extend_from_slice(&m.0);
                    farm.extend(row);
                    let farm = Context {
                        mods: &Modifiers(farm),
                        ..here
                    };
                    crate::economy::farm_potential(&farm, planet, r)
                } else {
                    crate::economy::farm_potential(&here, planet, r)
                };
                (food, crate::economy::mine_potential(&here, planet, r))
            };
            crate::improvements::RegionFacts {
                taken: !r.held_by(planet.owner),
                farms,
                population: r.population,
                max_population: limits.get(i).copied().unwrap_or(Fixed::ZERO),
                food,
                minerals,
                unrest: r.unrest,
                areas: r.areas,
                mods: m,
                sums: Default::default(),
                scores: Default::default(),
            }
        })
        .collect();
    let terraform = terraform_of(rules, info, mods, planet);
    let terraform = terraform.possible(&planet.body).then(|| {
        (
            terraform.to_finish(&planet.body),
            terraform.estimate(&planet.body),
        )
    });
    let any = |f: &dyn Fn(&crate::system::Region) -> bool| {
        let room = |r: &&crate::system::Region| r.areas.0[..2].iter().any(Option::is_none);
        planet.body.regions.iter().filter(room).any(f)
    };
    AreaSites {
        regions,
        lush: any(&|r| crate::economy::fertility(&cx, r) > 7),
        rich: any(&|r| crate::economy::mineral_level(&cx, planet, r) > 3),
        climate: cx.species.class,
        gravity: planet.body.gravity.abs_diff(cx.species.gravity),
        terraform,
        spaceports,
        factory: crate::economy::capacity(&cx, crate::economy::AreaKind::Industry, Fixed::ONE),
    }
}

/// What the colony value (`0x6c1ea0`, region slot `0xfc`) reads about each
/// region of a planet for a race: its population limit, its fertility
/// level, and the food and minerals a full farm and mine would give.
pub(crate) struct ColonyRegion {
    pub limit: Fixed,
    pub fertility: usize,
    pub food: Fixed,
    pub minerals: Fixed,
}

/// Each region's [`ColonyRegion`] and the planet's gravity efficiency for
/// the race (`0x6692e0`), with the race's and its empire's modifiers.
pub(crate) fn colony_regions(
    rules: &RaceRules,
    info: &RaceInfo<'_>,
    mods: &Modifiers,
    planet: &Planet,
) -> (Vec<ColonyRegion>, Fixed) {
    let tables = &rules.population;
    let limits = info.region_limits(rules, planet, mods, mods);
    let cx = Context {
        dea: &rules.dea,
        base: &rules.base_values,
        population: tables,
        species: species_of(info, tables, planet),
        mods,
        state_mods: &rules.state_mods,
        conditions: Conditions::default(),
        research: &rules.research,
        locals: &[],
    };
    let regions = planet
        .body
        .regions
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let (food, minerals) = crate::economy::potentials(&cx, planet, r);
            ColonyRegion {
                limit: limits.get(i).copied().unwrap_or(Fixed::ZERO),
                fertility: crate::economy::fertility(&cx, r),
                food,
                minerals,
            }
        })
        .collect();
    (regions, crate::economy::gravity_efficiency(&cx, planet))
}

/// Put finished economy areas into `planet`'s regions (`0x651f90`, then
/// `0x6517e0`): each goes where [`crate::improvements::pick_region`]
/// says, or is lost when no region takes it. True when a system seat was
/// among them: the planet is then its system's main one
/// ([`crate::system::set_main`]).
fn place_areas(
    rules: &RaceRules,
    info: &RaceInfo<'_>,
    mods: &Modifiers,
    planet: &mut Planet,
    items: &[crate::shipyard::BuildItem],
    past: SiteRules,
) -> bool {
    let mut seated = false;
    for item in items {
        if let Some((tech, code)) = item.building {
            if let Some(a) = crate::planet_buildings::rule(&rules.research, tech) {
                let sites = area_sites(rules, info, mods, planet, past);
                let stands = crate::planet_buildings::finish(
                    a,
                    code,
                    planet,
                    &rules.placement,
                    &sites.regions,
                );
                seated |= stands && tech == crate::planet_buildings::SYSTEM_SEAT;
            }
            continue;
        }
        let Some(kind) = crate::economy::AreaKind::from_code(i64::from(item.design)) else {
            continue;
        };
        // The region it was queued for, when it still has room there
        // (AI planet slot 20, region slot 28); else the best region,
        // counting planned places (`0x6517e0`). Its place is then built
        // (`0x667200`).
        let code = i64::from(kind.code());
        let mut placed = item
            .region
            .and_then(|r| planet.body.regions.get_mut(usize::from(r)))
            .is_some_and(|r| r.areas.add(code));
        if !placed {
            let sites = area_sites(rules, info, mods, planet, past);
            if let Some((i, _)) = crate::improvements::pick_place(
                &rules.placement,
                kind,
                &sites.regions,
                sites.spaceports,
                &planet.zones,
                None,
            ) {
                placed = planet.body.regions[i].areas.add(code);
            }
        }
        if placed {
            crate::zoning::mark_built(planet, kind.code(), item.governor, item.region);
        }
    }
    seated
}

/// What the economy turn needs to know about each empire, by slot.
#[derive(Debug, Clone, Copy)]
pub(crate) struct EmpireEconomy<'a> {
    pub id: EmpireId,
    pub race: u8,
    pub government: u8,
    pub taxes: TaxRates,
    /// The empire's oppression setting.
    pub oppression: i64,
    /// Its slave oppression (`+0x204`), for its forced labourers.
    pub slave_oppression: i64,
    /// What it set aside for its planets' military queues (budget item 1).
    pub military_grants: i64,
    /// What its known technologies give it.
    pub effects: &'a [Entry],
    /// Those of them its leaders and its events give, which are causes of
    /// unrest by name ([`crate::government::Causes::source`]).
    pub sources: [(&'static str, &'a [Entry]); 2],
    pub tech: &'a crate::research::Research,
    /// Its systems and planets in the order it gained them.
    pub holdings: &'a crate::sharing::Holdings,
    /// The person's orders its AI keeps, which hold the viceroy back
    /// ([`crate::government::KeptOrder`]).
    pub kept_orders: &'a [crate::government::KeptOrder],
    /// Its viceroys have set this turn's tax rates already, as a person's
    /// do when their turn opens ([`run_viceroys`]).
    pub viceroys_ran: bool,
    /// [`crate::PastRules::conquests_in_battle`].
    pub conquests_in_battle: bool,
    /// [`crate::PastRules::fallen_areas_idle`].
    pub fallen_areas_idle: bool,
    /// [`crate::PastRules::areas_counted_again`].
    pub areas_counted_again: bool,
    /// [`crate::PastRules::factors_after_battles`].
    pub factors_after_battles: bool,
    /// An earlier build's rule ([`crate::PastRules::before_prompt_footing`]).
    pub owners_work_moons: bool,
    /// Others.
    pub sites: SiteRules,
}

/// The modifiers a planet's economy starts from: the race's and the
/// empire's, the planet's events, then its buildings.
fn planet_modifiers(
    info: &RaceInfo<'_>,
    rules: &RaceRules,
    effects: &[Entry],
    planet: &Planet,
) -> Modifiers {
    let mut mods = info.modifiers(effects);
    mods.0.extend_from_slice(&planet.event_effects);
    mods.0.extend(crate::specials::planet_effects(planet));
    // The planet's buildings are on its own list (planet slot 48).
    for &id in &planet.buildings {
        mods.0
            .extend_from_slice(crate::planet_buildings::values(&rules.research, id));
    }
    mods
}

/// What the moons' shares of the limit read of [`planet_modifiers`]: only
/// what is not on the planet itself.
fn without_planet(rules: &RaceRules, mods: &Modifiers, planet: &Planet) -> Modifiers {
    let read = ["MaxPop", "MnMaxPop", "TFormRin"].map(Tag::new);
    let mut left: Vec<Entry> = mods
        .0
        .iter()
        .filter(|e| read.contains(&e.tag))
        .copied()
        .collect();
    let specials = crate::specials::planet_effects(planet);
    let buildings = planet.buildings.iter();
    let buildings = buildings.flat_map(|&id| crate::planet_buildings::values(&rules.research, id));
    for own in planet
        .event_effects
        .iter()
        .chain(&specials)
        .chain(buildings)
    {
        if let Some(at) = left.iter().rposition(|e| e == own) {
            left.remove(at);
        }
    }
    Modifiers(left)
}

/// An owned planet's modifiers as they stand, for what reads them outside
/// the economy turn; none without rules or an owner. The government areas'
/// pushes, which only the turn works out, are not among them.
pub fn own_modifiers(state: &crate::GameState, planet: &Planet) -> Modifiers {
    let owner = planet.owner.and_then(|o| state.empire(o));
    let (Some(rules), Some(e)) = (state.races.as_deref(), owner) else {
        return Modifiers::default();
    };
    rules
        .race_for(e.id, e.race)
        .map(|info| planet_modifiers(&info, rules, &e.effects(), planet))
        .unwrap_or_default()
}

/// What the empires' planets go by as things stand.
fn economies<'a>(state: &'a crate::GameState, effects: &'a [Vec<Entry>]) -> Vec<EmpireEconomy<'a>> {
    state
        .empires
        .iter()
        .zip(effects)
        .map(|(e, fx)| EmpireEconomy {
            id: e.id,
            race: e.race,
            government: e.government,
            taxes: e.taxes,
            oppression: e.oppression,
            slave_oppression: e.slave_oppression,
            effects: fx,
            sources: e.unrest_sources(),
            tech: &e.tech,
            holdings: &e.holdings,
            kept_orders: &e.kept_orders,
            viceroys_ran: false,
            conquests_in_battle: state.past.conquests_in_battle,
            fallen_areas_idle: state.past.fallen_areas_idle,
            areas_counted_again: state.past.areas_counted_again,
            factors_after_battles: state.past.factors_after_battles,
            owners_work_moons: state.past.before_prompt_footing,
            sites: SiteRules::of(&state.past),
            military_grants: 0,
        })
        .collect()
}

/// Works out what every government, military and recreation area gives, for
/// a game just loaded: the original fills its lists again then (`0x4ac6c0`),
/// and the areas keep the new figures ([`Region::kept`]).
pub(crate) fn refresh_government_figures(state: &mut crate::GameState) {
    let Some(rules) = state.races.clone() else {
        return;
    };
    let effects: Vec<_> = state.empires.iter().map(|e| e.effects()).collect();
    let mut systems = state.galaxy.systems.clone();
    push_areas(
        &rules,
        &mut systems,
        &Links::new(&state.galaxy),
        &economies(state, &effects),
        &FreshAreas::new(),
        Factors::new(),
        Some(state.areas_counted()),
    );
    for (to, from) in regions_of(&mut state.galaxy.systems).zip(regions_of(&mut systems)) {
        to.kept = from.kept;
    }
}

/// Every owned planet's modifiers as they stand, with what the government
/// areas push now, by star and place in its system (empty for the rest).
/// Only the systems `wanted` picks are worked out, and only their areas
/// push.
fn standing_modifiers(
    state: &crate::GameState,
    wanted: impl Fn(usize, &StarSystem) -> bool,
) -> Vec<Vec<Modifiers>> {
    let Some(rules) = state.races.as_deref() else {
        return Vec::new();
    };
    let effects: Vec<_> = state.empires.iter().map(|e| e.effects()).collect();
    let economies = economies(state, &effects);
    // The areas store each region's infrastructure, so on a copy.
    let mut systems: Vec<Option<StarSystem>> = state
        .galaxy
        .systems
        .iter()
        .enumerate()
        .map(|(star, s)| s.as_ref().filter(|s| wanted(star, s)).cloned())
        .collect();
    let links = Links::new(&state.galaxy);
    let pushed = push_areas(
        rules,
        &mut systems,
        &links,
        &economies,
        &FreshAreas::new(),
        Factors::new(),
        Some(state.areas_counted()),
    );
    let mut out: Vec<Vec<Modifiers>> = systems
        .iter()
        .map(|s| vec![Modifiers::default(); s.as_ref().map_or(0, |s| s.planets.len())])
        .collect();
    for (star, s) in systems.iter().enumerate() {
        for (i, p, _, e, info) in owned_planets(rules, s.as_ref(), &economies) {
            let mut mods = planet_modifiers(&info, rules, e.effects, p);
            mods.0.extend_from_slice(&pushed.planets[star][i]);
            out[star][i] = mods;
        }
    }
    out
}

/// The tax a planet would collect as things stand, which its screen shows
/// as Tax Income (planet slot `0x2dc`, `0x69d930`): its own at its rate
/// and, where it collects for its system, the system's (`0x6da4c0`).
/// `planet.budget.income` is what it did collect last turn.
///
/// The screen reads the lists as the last turn filled them, so the rates
/// are those the turn collected at. Loading one of the original's saves
/// fills them again (`0x4ac6c0`), and a planet with a new owner has none
/// yet: then they are worked out as things stand.
pub fn tax_income(state: &crate::GameState, star: usize, planet: &Planet) -> i64 {
    let empire = planet.owner.and_then(|o| state.empire(o));
    let rate = empire.map_or(Fixed::ZERO, |e| e.taxes.system);
    tax_income_at(state, star, planet, rate)
}

/// [`tax_income`] with `system_rate` as the owner's system rate, which the
/// player may have ordered this turn.
pub fn tax_income_at(
    state: &crate::GameState,
    star: usize,
    planet: &Planet,
    system_rate: Fixed,
) -> i64 {
    let system = state.galaxy.systems.get(star).and_then(Option::as_ref);
    let place = |s: &StarSystem| s.planets.iter().position(|p| p.orbit == planet.orbit);
    let Some((system, index)) = system.and_then(|s| Some((s, place(s)?))) else {
        return 0;
    };
    let Some(empire) = planet.owner.and_then(|o| state.empire(o)) else {
        return 0;
    };
    let kept = planet.budget.collected_at;
    let kept = kept.filter(|k| Some(k.owner) == planet.owner);
    let rates = kept.map(|k| k.rates).or_else(|| {
        // What reaches its tax: its own system's areas and those that hold
        // the empire's seat, wherever they are.
        let all = standing_modifiers(state, |at, s| {
            let mut held = s.planets.iter().filter(|p| p.owner == planet.owner);
            at == star || held.any(crate::gov_areas::holds_the_seat)
        });
        all.get(star)?.get(index).map(Collection::of)
    });
    let Some(rates) = rates else {
        return 0;
    };
    let l = &planet.economy;
    let own = planet_taxes(l.gross_product, l.trade, planet.tax_rate, rates);
    if crate::system::collects(system, empire.id, star as u32, &empire.holdings) != Some(index) {
        return own;
    }
    // The system's product is the last turn's sum (`+0x34`), from before a
    // planet conquered in that turn was handed over. In 1.3 that planet counts.
    let counts = |p: &Planet| !state.edition.is_original() || !p.standing.just_fallen;
    let summed = |p: &&Planet| p.owner == planet.owner && counts(p);
    let (product, trade) = system
        .planets
        .iter()
        .filter(summed)
        .fold((0, 0), |(g, t), p| {
            (g + p.economy.gross_product, t + p.economy.trade)
        });
    own + system_taxes(product, trade, system_rate, rates)
}

/// The AU that would finish terraforming the planet, rounded up (planet
/// slot `0x1e8`).
pub(crate) fn to_terraform(state: &crate::GameState, planet: &Planet) -> i64 {
    let owner = planet.owner.and_then(|o| state.empire(o));
    let (Some(rules), Some(e)) = (state.races.as_deref(), owner) else {
        return 0;
    };
    let Some(info) = rules.race_for(e.id, e.race) else {
        return 0;
    };
    let mods = own_modifiers(state, planet);
    let t = terraform_of(rules, &info, &mods, planet);
    crate::projects::ceil(t.to_finish(&planet.body)).max(0)
}

/// Works out what a loaded planet's clean-up costs. The original works it
/// out from the planet's figures each time it asks (`0x6a0ba0`), so its
/// save has no price; the port keeps the turn's.
pub(crate) fn price_clean_up(state: &mut crate::GameState) {
    let Some(rules) = state.races.clone() else {
        return;
    };
    let mut systems = std::mem::take(&mut state.galaxy.systems);
    let planets = systems.iter_mut().flatten().flat_map(|s| &mut s.planets);
    for p in planets.filter(|p| p.owner.is_some()) {
        let mods = own_modifiers(state, p);
        let budget = &mut p.budget;
        budget
            .pollution
            .refresh(&p.economy, &rules.base_values, &mods);
    }
    state.galaxy.systems = systems;
}

/// Works out what raises unrest on a loaded game's planets. The original
/// asks each region as its screen opens (planet slot `0x2c0`, `0x6997f0`)
/// and saves none of it; the port keeps what the turn found
/// ([`produce`]), so a loaded game takes it from the state as it stands.
/// Piracy is no cause then: the lists loading fills (`0x4ac140`) have none
/// until the next turn weighs it (`0x6da8d0`).
pub(crate) fn find_unrest_causes(state: &mut crate::GameState) {
    let Some(rules) = state.races.clone() else {
        return;
    };
    let gov = &rules.government;
    let all = standing_modifiers(state, |_, _| true);
    let mut systems = std::mem::take(&mut state.galaxy.systems);
    for (star, s) in systems.iter_mut().enumerate() {
        for (index, planet) in s.iter_mut().flat_map(|s| &mut s.planets).enumerate() {
            let Some(e) = planet.owner.and_then(|o| state.empire(o)) else {
                continue;
            };
            let Some(info) = rules.race_for(e.id, e.race) else {
                continue;
            };
            let Some(mods) = all.get(star).and_then(|s| s.get(index)) else {
                continue;
            };
            let mut causes = crate::government::Causes::default();
            let rate = planet.tax_rate + e.taxes.system + e.taxes.empire;
            let taxed = tax_unrest(gov, e.government, rate);
            if let Some((Combine::Add, v)) = taxed {
                // The list has it twice, as in the turn.
                causes.everywhere.push(("HighTax", v + v));
            }
            for (name, effects) in e.unrest_sources() {
                causes.source(name, effects);
            }
            causes.source("EvPltMod", &planet.event_effects);
            let locals = locals(&rules, &info, planet);
            let own = species_of(&info, &rules.population, planet);
            for (i, region) in planet.body.regions.iter().enumerate() {
                if region.population <= Fixed::ZERO {
                    continue;
                }
                let local = locals.get(i).and_then(Option::as_ref);
                let people = local.map_or(own, |l| l.species);
                let mut m = crate::planet_buildings::region_modifiers(
                    &rules.research,
                    region,
                    mods,
                    rules.state_mods.get(usize::from(region.unrest_state)),
                )
                .unwrap_or_else(|| mods.clone());
                if let Some(l) = local {
                    m = l.swap(&m);
                }
                for (op, v) in taxed.into_iter().chain(taxed) {
                    m.push(unrest_tags::UNREST, op, v);
                }
                causes.region();
                causes.of_region(
                    gov,
                    region
                        .others()
                        .and_then(|p| rules.people(p))
                        .unwrap_or(info),
                    crate::economy::food_share(
                        &planet.economy,
                        people.bio_food,
                        people.mineral_food,
                    ),
                    (people.family, e.government, e.oppression),
                    &mut m,
                );
            }
            planet.unrest_causes = causes.sorted();
        }
    }
    state.galaxy.systems = systems;
}

/// What a planet of `empire` adds up for one tag, over the race, the
/// empire, the planet's events and specials and its buildings.
pub(crate) fn planet_tag(
    state: &crate::GameState,
    empire: EmpireId,
    planet: &Planet,
    tag: Tag,
) -> Fixed {
    let (Some(rules), Some(e)) = (state.races.as_deref(), state.empire(empire)) else {
        return Fixed::ZERO;
    };
    rules.race_for(e.id, e.race).map_or(Fixed::ZERO, |info| {
        planet_modifiers(&info, rules, &e.effects(), planet).add(tag)
    })
}

/// The economy context for a race's planet with `mods`.
fn planet_context<'a>(
    rules: &'a RaceRules,
    info: &RaceInfo<'_>,
    planet: &Planet,
    mods: &'a Modifiers,
    locals: &'a [Option<Local>],
) -> Context<'a> {
    Context {
        dea: &rules.dea,
        base: &rules.base_values,
        population: &rules.population,
        species: species_of(info, &rules.population, planet),
        mods,
        state_mods: &rules.state_mods,
        conditions: Conditions::default(),
        research: &rules.research,
        locals,
    }
}

/// What the planet screen says of one region (`PREGINFO`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionFigures {
    /// Its people, or the owner's own in an empty one.
    pub people: People,
    /// The planet's climate class for them, 0 the best.
    pub class: u8,
    pub limit: Fixed,
    /// Growth a turn, as a share.
    pub growth: Fixed,
    pub mining: Fixed,
    pub farming: Fixed,
    pub fertility: usize,
    /// Whether farms can work here, for those who live here
    /// ([`crate::improvements::RegionFacts::farms`]).
    pub farms_reach: bool,
}

/// What a planet's areas work under, with last turn's figures.
fn working_conditions(
    rules: &RaceRules,
    e: &crate::empire::Empire,
    planet: &Planet,
    rate: Fixed,
) -> Conditions {
    Conditions {
        tax_rate: rate,
        slave_oppression: e.slave_oppression,
        colony_factor: crate::economy::working_factor(&rules.dea, &rules.research, planet, rate),
        pollution_factor: planet.budget.pollution.output_factor(),
        ..Conditions::default()
    }
}

/// How far a planet's jobs were filled last turn, or are now when it has
/// had no turn yet.
fn last_staffing(rules: &RaceRules, planet: &Planet) -> Fixed {
    match planet.economy.staffing {
        s if s > Fixed::ZERO => s,
        _ => crate::economy::planet_staffing(&rules.dea, &rules.research, planet).2,
    }
}

/// The farms and mines on an owned planet, for the governor's scrapping
/// ([`crate::governor::scrap`]), by region and slot. `estimate` is
/// [`crate::PastRules::scraps_by_estimate`].
pub(crate) fn food_and_mineral_areas(
    rules: &RaceRules,
    e: &crate::empire::Empire,
    planet: &Planet,
    estimate: bool,
) -> Vec<crate::governor::Producer> {
    use crate::economy::AreaKind;
    let Some(info) = rules.race_for(e.id, e.race) else {
        return Vec::new();
    };
    let mods = planet_modifiers(&info, rules, &e.effects(), planet);
    let locals = locals(rules, &info, planet);
    let rate = planet.tax_rate + e.taxes.system + e.taxes.empire;
    let mut cx = planet_context(rules, &info, planet, &mods, &locals);
    cx.conditions = working_conditions(rules, e, planet, rate);
    let staffing = last_staffing(rules, planet);
    let mut out = Vec::new();
    for (i, region) in planet.body.regions.iter().enumerate() {
        for (slot, kind) in region.areas.0[..2].iter().enumerate() {
            let Some(kind @ (AreaKind::Farm | AreaKind::Mine)) = *kind else {
                continue;
            };
            let made = if estimate {
                crate::economy::area_makes(&cx, planet, (i, region), slot, staffing)
            } else {
                region.kept[slot].made
            };
            let (yields, fertility, minerals) = cx.in_area(region, i, slot, |cx| {
                let f = crate::economy::fertility(cx, region);
                (
                    crate::economy::farm_base(cx, f, region.terrain),
                    f,
                    crate::economy::mineral_level(cx, planet, region),
                )
            });
            out.push(crate::governor::Producer {
                region: i,
                slot,
                kind,
                made,
                yields,
                fertility,
                minerals,
            });
        }
    }
    out
}

/// Every region's [`RegionFigures`] on an owned planet; empty without
/// rules or an owner.
pub fn region_figures(state: &crate::GameState, planet: &Planet) -> Vec<RegionFigures> {
    let (Some(rules), Some(e)) = (
        state.races.as_deref(),
        planet.owner.and_then(|o| state.empire(o)),
    ) else {
        return Vec::new();
    };
    let Some(info) = rules.race_for(e.id, e.race) else {
        return Vec::new();
    };
    let effects = e.effects();
    let mods = planet_modifiers(&info, rules, &effects, planet);
    let locals = locals(rules, &info, planet);
    let rate = planet.tax_rate + e.taxes.system + e.taxes.empire;
    let mut cx = planet_context(rules, &info, planet, &mods, &locals);
    cx.conditions = working_conditions(rules, e, planet, rate);
    let regions = &planet.body.regions;
    let (mut lists_own, me) = (Vec::new(), crate::migration::people_of(&info));
    lists_own.extend(info.race.picks.iter().filter_map(Entry::from_data));
    let lists = PlanetLists::new(rules, planet, Some((&info, &effects)), false);
    let main = crate::migration::main_people(regions, Some(me));
    let mut out = Vec::new();
    for (i, region) in regions.iter().enumerate() {
        let people = region.others().unwrap_or(me);
        let who = if people == me {
            info
        } else {
            rules.people(people).unwrap_or(info)
        };
        let terms = lists.terms(&rules.population, planet, &who);
        let limit = terms.limits.get(i).copied().unwrap_or(Fixed::ZERO);
        let grown = growth(
            &rules.population,
            region.population,
            limit,
            terms.class,
            region.ecosystem,
            terms.food,
            terms.modifiers(&lists.regions[i], lists.copies),
        );
        let (mining, farming) = crate::economy::region_rates(&cx, planet, region, &lists_own);
        let farmers = living_in(region, me, main).filter(|&p| p != me);
        let farmers = farmers.and_then(|p| rules.people(p)).unwrap_or(info);
        let species = species_of(&farmers, &rules.population, planet);
        out.push(RegionFigures {
            people,
            class: terms.class,
            limit,
            growth: grown.rate,
            mining,
            farming,
            fertility: crate::economy::fertility_level(
                &rules.population,
                region.ecosystem,
                terms.class,
            ),
            farms_reach: crate::economy::farms_reach(&Context { species, ..cx }),
        });
    }
    out
}

/// The modifier lists government areas push onto, by star (and planet).
struct GovernmentLists {
    own: Vec<Vec<Vec<Entry>>>,
    /// Each empire's side of a system (its `tSystemImp`).
    by_owner: Vec<Vec<(u32, Entry)>>,
    empire: Vec<Vec<Entry>>,
    regions: RegionLists,
    /// How many areas of each calming kind share an empire's side of a
    /// system, by star, owner and kind.
    sharing: std::collections::BTreeMap<(usize, u32, usize), crate::gov_areas::Sharing>,
}

/// What areas pushed onto single regions, by star, planet and region.
type RegionLists = std::collections::BTreeMap<(usize, usize, usize), Vec<Entry>>;

/// What [`government_areas`] gives each planet's lookups, by star and
/// planet, and each region's.
struct AreaLists {
    planets: Vec<Vec<Vec<Entry>>>,
    regions: RegionLists,
    /// The colony factor of every planet with a government area.
    factors: Factors,
}

/// What joins the systems, by how far an area's push goes along it.
pub(crate) struct Links {
    /// Star lanes and wormholes: military and recreation areas skip a link
    /// whose slot 15 says it is off-road (`0x66d8ea`, `0x66e866`).
    roads: Vec<(usize, usize)>,
    /// Off-road links: the capital's push takes every link of its system
    /// (`0x66bb4c`, `0x66c63a`).
    offroad: Vec<(usize, usize)>,
}

impl Links {
    pub(crate) fn new(galaxy: &crate::galaxy::Galaxy) -> Self {
        let ends = |a: moo3_core::StarId, b: moo3_core::StarId| (a.0 as usize, b.0 as usize);
        let holes = galaxy.wormholes.iter().map(|w| ends(w.a, w.b));
        let lanes = galaxy.lanes.iter().map(|l| ends(l.from, l.to));
        Self {
            roads: lanes.chain(holes).collect(),
            offroad: galaxy.offroad.iter().map(|l| ends(l.from, l.to)).collect(),
        }
    }

    /// The systems a lane or wormhole from `star`.
    fn by_road(&self, star: usize) -> impl Iterator<Item = usize> + '_ {
        far_ends(&self.roads, star)
    }

    /// The systems one link of any kind from `star`.
    fn all(&self, star: usize) -> impl Iterator<Item = usize> + '_ {
        self.by_road(star).chain(far_ends(&self.offroad, star))
    }
}

fn far_ends(links: &[(usize, usize)], star: usize) -> impl Iterator<Item = usize> + '_ {
    links.iter().filter_map(move |&(a, b)| match star {
        s if s == a => Some(b),
        s if s == b => Some(a),
        _ => None,
    })
}

impl GovernmentLists {
    fn keep(
        &mut self,
        dea: &moo3_data::rules::dea::DeaTables,
        links: &Links,
        star: usize,
        i: usize,
        owner: u32,
        p: crate::gov_areas::Pushes,
    ) {
        self.own[star][i].extend(p.planet);
        self.by_owner[star].extend(p.system.into_iter().map(|e| (owner, e)));
        for (r, e) in p.regions {
            self.regions.entry((star, i, r)).or_default().push(e);
        }
        for other in links.all(star) {
            if let Some(l) = self.by_owner.get_mut(other) {
                l.extend(p.next_systems.iter().map(|&e| (owner, e)));
            }
        }
        for other in links.by_road(star) {
            let Some(l) = self.by_owner.get_mut(other) else {
                continue;
            };
            for &(kind, v) in &p.far {
                let n = self.sharing.get(&(other, owner, kind as usize));
                let n = n.map_or(0, |n| n.far);
                l.push((owner, crate::gov_areas::far_calm(dea, kind, v, n)));
            }
        }
        if let Some(l) = self.empire.get_mut(owner as usize) {
            l.extend(p.empire);
        }
    }

    /// What a planet's lookups read from these: its own list, its
    /// owner's side of its system, its owner's.
    fn read(&self, star: usize, i: usize, owner: u32) -> Vec<Entry> {
        let mut l = self.own[star][i].clone();
        l.extend(
            self.by_owner[star]
                .iter()
                .filter(|(o, _)| *o == owner)
                .map(|(_, e)| *e),
        );
        if let Some(e) = self.empire.get(owner as usize) {
            l.extend_from_slice(e);
        }
        l
    }
}

/// The owned planets of a star with their owner and race.
fn owned_planets<'a, 'r>(
    rules: &'r RaceRules,
    system: Option<&'a StarSystem>,
    empires: &'a [EmpireEconomy<'a>],
) -> impl Iterator<Item = (usize, &'a Planet, u32, &'a EmpireEconomy<'a>, RaceInfo<'r>)> + 'a
where
    'r: 'a,
{
    system.into_iter().flat_map(move |s| {
        s.planets.iter().enumerate().filter_map(move |(i, p)| {
            let o = p.owner?.0;
            let e = empires.get(o as usize)?;
            let info = rules.race_for(e.id, e.race)?;
            Some((i, p, o, e, info))
        })
    })
}

/// The areas finished this turn, by star, planet, region and area slot:
/// their staffing (area `+0x28`) is still 0 (see
/// [`crate::gov_areas::Staffing`]).
pub(crate) type FreshAreas = std::collections::BTreeSet<(usize, usize, usize, usize)>;

/// The colony factors read so far in a turn (colony `+0x1f8`), by star and place
/// in its system. The first read works one out and the turn keeps it
/// ([`crate::economy::planet_factor`]).
type Factors = std::collections::BTreeMap<(usize, usize), Fixed>;

/// Every area on every planet, with its kind.
fn all_areas(
    systems: &[Option<StarSystem>],
) -> std::collections::BTreeSet<(usize, usize, usize, usize, usize)> {
    let mut out = std::collections::BTreeSet::new();
    for (star, s) in systems.iter().enumerate() {
        for (i, p) in s.iter().flat_map(|s| s.planets.iter().enumerate()) {
            for (r, region) in p.body.regions.iter().enumerate() {
                for (slot, kind) in region.areas.0.iter().enumerate() {
                    if let Some(kind) = kind {
                        out.insert((star, i, r, slot, *kind as usize));
                    }
                }
            }
        }
    }
    out
}

/// What every owned planet's government areas push this turn
/// (`crate::gov_areas`): for each star, then each of its planets, the
/// entries its lookups read on top of [`planet_modifiers`] (its own list,
/// its system's, and its owner's). As empire slot 47 does: every planet's
/// slot 48 (the areas' slot 5), then every planet's slot 47 (each
/// region's infrastructure, stored on the region, then the areas' slot
/// 4).
///
/// `stood` is who laboured before this turn's forced labour: slot 47 runs
/// for every empire (`0x4ac140`) before any empire's turn gives and takes
/// labourers (`0x6838d0`).
fn government_areas(
    rules: &RaceRules,
    systems: &mut [Option<StarSystem>],
    links: &Links,
    empires: &[EmpireEconomy<'_>],
    stood: &Labourers,
    fresh: &FreshAreas,
    read: Factors,
) -> AreaLists {
    let now = labourers(systems);
    set_labourers(systems, stood);
    let lists = push_areas(rules, systems, links, empires, fresh, read, None);
    set_labourers(systems, &now);
    lists
}

/// Every region's labourers, by planet in the order of the map.
pub(crate) type Labourers = Vec<[Vec<crate::labour::Labourer>; 3]>;

fn regions_of(systems: &mut [Option<StarSystem>]) -> impl Iterator<Item = &mut Region> {
    let planets = systems.iter_mut().flatten().flat_map(|s| &mut s.planets);
    planets.flat_map(|p| &mut p.body.regions)
}

pub(crate) fn labourers(systems: &[Option<StarSystem>]) -> Labourers {
    let planets = systems.iter().flatten().flat_map(|s| &s.planets);
    let regions = planets.flat_map(|p| &p.body.regions);
    regions.map(|r| r.labourers.clone()).collect()
}

fn set_labourers(systems: &mut [Option<StarSystem>], to: &Labourers) {
    for (region, l) in regions_of(systems).zip(to) {
        region.labourers.clone_from(l);
    }
}

/// Has the areas of a planet keep what they give.
fn keep_figures(
    systems: &mut [Option<StarSystem>],
    star: usize,
    planet: usize,
    kept: &[(usize, usize, crate::gov_areas::Kept)],
) {
    use crate::gov_areas::Kept;
    let system = systems.get_mut(star).and_then(Option::as_mut);
    let Some(planet) = system.and_then(|s| s.planets.get_mut(planet)) else {
        return;
    };
    for &(region, slot, v) in kept {
        // One that is destroyed itself keeps nothing.
        let region = planet.body.regions.get_mut(region);
        let region = region.filter(|r| r.areas.0[slot].is_some());
        let Some(figures) = region.and_then(|r| r.kept.get_mut(slot)) else {
            continue;
        };
        match v {
            Kept::Infrastructure(v) => figures.infrastructure = v,
            Kept::Calm(v) => figures.calm = v,
        }
    }
}

fn push_areas(
    rules: &RaceRules,
    systems: &mut [Option<StarSystem>],
    links: &Links,
    empires: &[EmpireEconomy<'_>],
    fresh: &FreshAreas,
    mut factors: Factors,
    standing: Option<usize>,
) -> AreaLists {
    let counted = standing.unwrap_or(1);
    use crate::gov_areas::{
        count, infrastructure, infrastructure_pushes, military_pushes, recreation_pushes, sharing,
        unrest_and_tax_pushes, Sharing, CALMING,
    };
    let mut lists = GovernmentLists {
        own: systems
            .iter()
            .map(|s| {
                s.as_ref()
                    .map_or(Vec::new(), |s| vec![Vec::new(); s.planets.len()])
            })
            .collect(),
        by_owner: vec![Vec::new(); systems.len()],
        empire: vec![Vec::new(); empires.len()],
        regions: RegionLists::new(),
        sharing: std::collections::BTreeMap::new(),
    };
    // The areas keep last turn's staffing (slot 31 runs later); a planet
    // with no turn behind it takes its own.
    let staffing = |p: &Planet| match p.economy.staffing {
        s if s > Fixed::ZERO => s,
        _ => crate::economy::planet_staffing(&rules.dea, &rules.research, p).2,
    };
    let has = |p: &Planet, kind: crate::economy::AreaKind| {
        let mut areas = p.body.regions.iter().flat_map(|r| &r.areas.0);
        areas.any(|a| *a == Some(kind))
    };
    // The planets where something fell since their last turn, as they are counted.
    let mut fallen = std::collections::BTreeMap::new();
    for (star, s) in systems.iter().enumerate() {
        for (i, p, _, e, _) in owned_planets(rules, s.as_ref(), empires) {
            if e.fallen_areas_idle {
                continue;
            }
            if let Some(p) = crate::planet_buildings::with_fallen(p) {
                fallen.insert((star, i), p);
            }
        }
    }
    // How many military and recreation areas share each planet's and each
    // system's calming (the areas' slot 3).
    let mut shared = std::collections::BTreeMap::new();
    for (star, s) in systems.iter().enumerate() {
        for (i, p, o, e, info) in owned_planets(rules, s.as_ref(), empires) {
            let p = fallen.get(&(star, i)).unwrap_or(p);
            for kind in CALMING.into_iter().filter(|&k| has(p, k)) {
                let mods = planet_modifiers(&info, rules, e.effects, p);
                let locals = locals(rules, &info, p);
                let mut cx = planet_context(rules, &info, p, &mods, &locals);
                cx.conditions.slave_oppression = e.slave_oppression;
                let own = staffing(p);
                let at = |r: usize, slot: usize| match fresh.contains(&(star, i, r, slot)) {
                    true => Fixed::ZERO,
                    false => own,
                };
                let n = sharing(&cx, p, &at, kind);
                shared.insert((star, i, kind as usize), n.planet);
                let mut add = |at: usize, system: usize| {
                    let to: &mut Sharing = lists.sharing.entry((at, o, kind as usize)).or_default();
                    to.system += system;
                    to.far += n.far;
                };
                add(star, n.system);
                for other in links.by_road(star) {
                    add(other, 0);
                }
            }
        }
    }
    let mut pushes = Vec::new();
    for (star, s) in systems.iter().enumerate() {
        for (i, p, o, e, info) in owned_planets(rules, s.as_ref(), empires) {
            let p = fallen.get(&(star, i)).unwrap_or(p);
            if count(p) > 0 {
                let mods = planet_modifiers(&info, rules, e.effects, p);
                let locals = locals(rules, &info, p);
                let mut cx = planet_context(rules, &info, p, &mods, &locals);
                cx.conditions.colony_factor = match standing {
                    Some(_) => crate::economy::standing_factor(p),
                    None => *factors
                        .entry((star, i))
                        .or_insert_with(|| crate::economy::planet_factor(p)),
                };
                cx.conditions.slave_oppression = e.slave_oppression;
                pushes.push((star, i, o, infrastructure_pushes(&cx, p, counted)));
            }
        }
    }
    for (star, i, o, p) in pushes.drain(..) {
        keep_figures(systems, star, i, &p.kept);
        lists.keep(&rules.dea, links, star, i, o, p);
    }
    let mut regions = Vec::new();
    for (star, s) in systems.iter().enumerate() {
        for (i, p, o, e, info) in owned_planets(rules, s.as_ref(), empires) {
            let mut mods = planet_modifiers(&info, rules, e.effects, p);
            mods.0.extend(lists.read(star, i, o));
            for (r, region) in p.body.regions.iter().enumerate() {
                let ruin = crate::planet_buildings::with_ruined_buildings(p, r);
                let region = match &ruin {
                    Some(ruin) if !e.fallen_areas_idle => ruin,
                    _ => region,
                };
                let m = crate::planet_buildings::region_modifiers(
                    &rules.research,
                    region,
                    &mods,
                    rules.state_mods.get(usize::from(region.unrest_state)),
                );
                regions.push((star, i, r, infrastructure(m.as_ref().unwrap_or(&mods))));
            }
        }
    }
    for (star, i, r, x) in regions {
        let counted = fallen.get_mut(&(star, i));
        if let Some(region) = counted.and_then(|p| p.body.regions.get_mut(r)) {
            region.infrastructure = x;
        }
        if let Some(region) = systems[star]
            .as_mut()
            .and_then(|s| s.planets.get_mut(i))
            .and_then(|p| p.body.regions.get_mut(r))
        {
            region.infrastructure = x;
        }
    }
    for (star, s) in systems.iter().enumerate() {
        for (i, p, o, e, info) in owned_planets(rules, s.as_ref(), empires) {
            let p = fallen.get(&(star, i)).unwrap_or(p);
            if count(p) == 0 && !CALMING.iter().any(|&k| has(p, k)) {
                continue;
            }
            let mut mods = planet_modifiers(&info, rules, e.effects, p);
            mods.0.extend(lists.read(star, i, o));
            let planet_staffing = staffing(p);
            let staffing = |r: usize, slot: usize| match fresh.contains(&(star, i, r, slot)) {
                true => Fixed::ZERO,
                false => planet_staffing,
            };
            let staffing: crate::gov_areas::Staffing<'_> = &staffing;
            let govmod = |row: usize| {
                let row = rules.government.governmod.get(row);
                row.and_then(|r| r.get(usize::from(e.government)))
                    .copied()
                    .unwrap_or(Fixed::ONE)
            };
            let n = |kind: crate::economy::AreaKind| {
                let mut n = lists
                    .sharing
                    .get(&(star, o, kind as usize))
                    .copied()
                    .unwrap_or_default();
                n.planet = shared
                    .get(&(star, i, kind as usize))
                    .copied()
                    .unwrap_or_default();
                n
            };
            let locals = locals(rules, &info, p);
            let mut cx = planet_context(rules, &info, p, &mods, &locals);
            cx.conditions.slave_oppression = e.slave_oppression;
            let mut out = unrest_and_tax_pushes(&cx, p, staffing, govmod(1), counted);
            let [military, recreation] = CALMING;
            out.extend(military_pushes(&cx, p, staffing, govmod(2), n(military)));
            out.extend(recreation_pushes(&cx, p, staffing, n(recreation)));
            pushes.push((star, i, o, out));
        }
    }
    for (star, i, o, p) in pushes {
        keep_figures(systems, star, i, &p.kept);
        lists.keep(&rules.dea, links, star, i, o, p);
    }
    let mut out: Vec<Vec<Vec<Entry>>> = lists
        .own
        .iter()
        .map(|s| vec![Vec::new(); s.len()])
        .collect();
    for (star, s) in systems.iter().enumerate() {
        for (i, p, o, _, info) in owned_planets(rules, s.as_ref(), empires) {
            out[star][i] = lists.read(star, i, o);
            // Then the planet's moons (planet slot 47, after the regions'
            // slot 85).
            let level = empires.get(o as usize).map_or(0, |e| {
                crate::terraform::level(&planet_modifiers(&info, rules, e.effects, p))
            });
            // Whoever is most of the planet (planet slot 170) works it and
            // its moons.
            let old = empires.get(o as usize).is_some_and(|e| e.owners_work_moons);
            let me = crate::migration::people_of(&info);
            let main = crate::migration::main_people(&p.body.regions, Some(me));
            let main = main.filter(|&p| p != me && !old);
            let main = main.and_then(|p| rules.people(p)).unwrap_or(info);
            let bonus = moon_effects(rules, &main, level, p, &out[star][i]);
            out[star][i].extend(bonus);
        }
    }
    AreaLists {
        planets: out,
        regions: lists.regions,
        factors,
    }
}

/// What `planet`'s moons give it for the race most of its people are of,
/// `info` (planet slot 47; see
/// [`crate::economy::moon_bonus`]), judged against the planet's own
/// modifiers: its events, its buildings and `pushed` (what government
/// areas pushed onto it), not its owner's. The owner's terraforming
/// `level` (empire slot `0x358`) brings a moon's climate that much nearer.
pub fn moon_effects(
    rules: &RaceRules,
    info: &RaceInfo<'_>,
    level: u8,
    planet: &Planet,
    pushed: &[Entry],
) -> Vec<Entry> {
    let mut own = Modifiers(planet.event_effects.clone());
    own.0.extend(crate::specials::planet_effects(planet));
    for &id in &planet.buildings {
        own.0
            .extend_from_slice(crate::planet_buildings::values(&rules.research, id));
    }
    own.0.extend_from_slice(pushed);
    let moons: Vec<(&Body, u8)> = planet
        .moons
        .iter()
        .map(|m| {
            let class = crate::population::climate_class(&rules.population, m, info.habitability);
            (m, class.saturating_sub(level).max(1))
        })
        .collect();
    let cx = planet_context(rules, info, planet, &own, &[]);
    // An empire's picks are part of its people's row.
    crate::economy::moon_bonus(&cx, planet, &moons, &info.modifiers(&[]).0)
}

/// What forced labour (`crate::labour`) fills each region's two general
/// areas up to: their capacity without the labourers' bonus, with the
/// staffing the planet has now.
pub(crate) fn labour_capacity(
    rules: &RaceRules,
    race: u8,
    effects: &[Entry],
    planet: &Planet,
) -> Vec<[Fixed; 2]> {
    let Some(info) = rules.race(race) else {
        return vec![[Fixed::ZERO; 2]; planet.body.regions.len()];
    };
    let tables = &rules.population;
    let mods = planet_modifiers(&info, rules, effects, planet);
    let locals = locals(rules, &info, planet);
    let cx = Context {
        dea: &rules.dea,
        base: &rules.base_values,
        population: tables,
        species: species_of(&info, tables, planet),
        mods: &mods,
        state_mods: &rules.state_mods,
        conditions: Conditions::default(),
        research: &rules.research,
        locals: &locals,
    };
    let (_, _, staffing) = crate::economy::planet_staffing(&rules.dea, &rules.research, planet);
    planet
        .body
        .regions
        .iter()
        .enumerate()
        .map(|(i, region)| {
            let m = crate::planet_buildings::region_modifiers(
                &rules.research,
                region,
                &mods,
                rules.state_mods.get(usize::from(region.unrest_state)),
            );
            let rcx = match &m {
                Some(m) => Context { mods: m, ..cx },
                None => cx,
            };
            [0, 1].map(|slot| crate::economy::area_capacity(&rcx, region, i, slot, staffing))
        })
        .collect()
}

/// What an empire's planets brought in this turn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct EmpireIncome {
    /// Tax at the empire rate, for the treasury.
    pub taxes: i64,
    /// The gross product and the trade the tax is on.
    pub worked: (i64, i64),
    /// Research points the planets bought.
    pub research: i64,
    /// The points the planets bought in each price tier, and their
    /// research capacity after this turn's production (empire `+0x11c`
    /// and `+0x118`), for the empire's additional research.
    pub research_tiers: [i64; crate::spending::TIERS],
    pub research_capacity: Fixed,
    /// Ship queue items finished this turn, with the star and the orbit of
    /// the planet they were built at, and the people aboard
    /// ([`crate::fleet::Ship::people`]).
    pub built: Vec<(
        moo3_core::StarId,
        u8,
        crate::shipyard::BuildItem,
        Option<People>,
    )>,
    /// Every queue item finished this turn, for its report: the planet's
    /// star and orbit, the item, and whether the military queue made it.
    pub finished: Vec<(moo3_core::StarId, u8, crate::shipyard::BuildItem, bool)>,
    /// The same for what the military grants finished, in the order they
    /// did.
    pub granted: Vec<(moo3_core::StarId, u8, crate::shipyard::BuildItem, bool)>,
    /// Ground units finished this turn (`0x667110`), for the empire's
    /// pool.
    pub recruits: Vec<crate::ground::Trooper>,
    /// Ships its planets scrapped ([`crate::scrapping`]), by index.
    pub scrapped_ships: Vec<usize>,
    /// Planets that scrapped something, by star and orbit, with the
    /// spending category it was kept up from.
    pub scrapped: Vec<(moo3_core::StarId, u8, usize)>,
    /// What its planets' gifts brought this turn ([`crate::gifts`]), for
    /// the treasury.
    pub gifts: i64,
    /// What the military grants did not spend, back in the treasury.
    pub grants_left: i64,
    /// The gifts its planets will send next turn, for the ledger.
    pub planned_gifts: i64,
    /// What repeating military queues order again (`0x665470` posts order
    /// 61 for each item finished), in the order they finished.
    pub repeats: Vec<crate::Command>,
    /// Planets whose revolts destroyed something this turn, by star and
    /// orbit, with how many buildings and areas went.
    pub revolts: Vec<(moo3_core::StarId, u8, u32)>,
}

/// The ability of the leader in a planet's job (kinds `0x7`, `0x15` and
/// `0x17`, all of class 6): the planet's AI, which a person's planets
/// have too, fills it with a plain leader on its first turn (`0x6524b0`)
/// and he stays ([`Planet::leader`]), whatever the government becomes.
fn planet_leader(
    rules: &RaceRules,
    info: &crate::homeworld::RaceInfo<'_>,
    empire: &EmpireEconomy<'_>,
) -> u8 {
    let cx = crate::leaders::Context {
        job: crate::leaders::JobKind::HallsOfPower,
        species: usize::try_from(info.race.species).unwrap_or(0),
        government: usize::from(empire.government),
        oppression: usize::try_from(empire.oppression.clamp(0, 10)).unwrap_or(0),
    };
    crate::leaders::plain_leader(&rules.leaders, &cx).ability
}

/// Has a planet's areas keep what they made.
fn keep_made(planet: &mut Planet, kept: Vec<[crate::economy::AreaFigures; 3]>) {
    for (region, kept) in planet.body.regions.iter_mut().zip(kept) {
        region.kept = kept;
    }
}

/// `planet`'s spaceports as `empire`'s star lists them, under a total tax
/// rate of `tax_rate`.
fn planet_ports(
    rules: &RaceRules,
    info: &RaceInfo<'_>,
    empire: moo3_core::EmpireId,
    mods: &Modifiers,
    tax_rate: Fixed,
    planet: &Planet,
) -> Vec<crate::spaceports::Port> {
    let port = Some(crate::economy::AreaKind::Spaceport);
    let mut areas = planet.body.regions.iter().flat_map(|r| &r.areas.0);
    if !areas.any(|&a| a == port) {
        return Vec::new();
    }
    let locals = locals(rules, info, planet);
    let mut cx = planet_context(rules, info, planet, mods, &locals);
    cx.conditions.tax_rate = tax_rate;
    let own = crate::migration::people_of(info);
    crate::economy::ports(&cx, planet)
        .into_iter()
        .map(|(region, worth, range)| {
            let people = planet.body.regions.get(region);
            let people = people.filter(|r| r.population > Fixed::ZERO);
            crate::spaceports::Port {
                empire,
                species: people.map_or(u8::MAX, |r| r.people.unwrap_or(own).species),
                worth,
                range,
            }
        })
        .collect()
}

/// A planet between its production and its industry, which waits for the
/// empire to share its goods.
struct Working {
    /// Where it is: its star and its place among the star's planets.
    star: usize,
    index: usize,
    /// Its owner's place among the empires.
    slot: usize,
    species: Species,
    mods: Modifiers,
    locals: Vec<Option<Local>>,
    conditions: Conditions,
}

impl Working {
    fn context<'a>(&'a self, rules: &'a RaceRules) -> Context<'a> {
        Context {
            dea: &rules.dea,
            base: &rules.base_values,
            population: &rules.population,
            species: self.species,
            mods: &self.mods,
            state_mods: &rules.state_mods,
            conditions: self.conditions,
            research: &rules.research,
            locals: &self.locals,
        }
    }
}

/// What the regions in each empire's system lists research, by its place in
/// `empires`.
///
/// An empire's research capacity (`+0x118`) is summed over its systems, and a
/// system (`tSystemImp` slot 21, `0x6db070`) adds the regions it lists
/// (`+0x70`) to its planets: the empire's own on planets nobody owns, and
/// those it lost without their coming off the list
/// ([`crate::system::OldClaim`]), which count for it whoever they work for
/// now. Each region works out what it makes by its planet's owner or, with
/// none, by who holds it.
fn listed_research(
    rules: &RaceRules,
    systems: &[Option<StarSystem>],
    empires: &[EmpireEconomy<'_>],
    working: &[Working],
) -> Vec<Fixed> {
    let mut sums = vec![Fixed::ZERO; empires.len()];
    for (star, system) in systems.iter().enumerate() {
        let Some(system) = system else { continue };
        for (holder, index, region) in system.listed_regions() {
            let Some(slot) = empires.iter().position(|e| e.id == holder) else {
                continue;
            };
            let planet = &system.planets[index];
            let worked = working
                .iter()
                .find(|w| (w.star, w.index) == (star, index))
                .map(|w| crate::economy::region_research(&w.context(rules), planet, region));
            sums[slot] += worked
                .or_else(|| unowned_research(rules, empires, planet, region))
                .unwrap_or(Fixed::ZERO);
        }
    }
    sums
}

/// What a region of a planet nobody owns researches, as whoever holds it
/// reads it; natives have no empire's modifiers.
fn unowned_research(
    rules: &RaceRules,
    empires: &[EmpireEconomy<'_>],
    planet: &Planet,
    region: usize,
) -> Option<Fixed> {
    let here = planet.body.regions.get(region)?;
    let holder = here
        .holder
        .and_then(|h| empires.iter().find(|e| e.id == h))
        .and_then(|e| Some((e, rules.race_for(e.id, e.race)?)));
    let (info, mods) = match holder {
        Some((e, info)) => (info, planet_modifiers(&info, rules, e.effects, planet)),
        None => (rules.people(here.others()?)?, Modifiers::default()),
    };
    let locals = match holder {
        Some(_) => locals(rules, &info, planet),
        None => Vec::new(),
    };
    let context = Context {
        dea: &rules.dea,
        base: &rules.base_values,
        population: &rules.population,
        species: species_of(&info, &rules.population, planet),
        mods: &mods,
        state_mods: &rules.state_mods,
        conditions: Conditions {
            colony_factor: planet.economy.factor,
            pollution_factor: planet.budget.pollution.output_factor(),
            ..Conditions::default()
        },
        research: &rules.research,
        locals: &locals,
    };
    Some(crate::economy::region_research(&context, planet, region))
}

/// What else a turn of [`produce`] reads.
pub(crate) struct TurnFacts<'a> {
    /// The regions' unrest is settled before their planets work, an earlier
    /// build's rule ([`crate::PastRules::unrest_before_work`]).
    pub unrest_first: bool,
    /// The regions an empire's systems list besides its planets add no
    /// research, an earlier build's rule
    /// ([`crate::PastRules::listed_regions_idle`]).
    pub listed_idle: bool,
    pub spending: SpendingFacts<'a>,
    /// What the planets did with their budgets before the turn's battles
    /// ([`spend`]). Without it they spend here first: as a game is made, and
    /// by an earlier build's rule ([`crate::PastRules::spends_after_battles`]).
    pub spent: Option<Spent>,
    /// The planets taken in this turn's ground battles
    /// ([`crate::ground::Ground::fallen`]).
    pub fallen: &'a [(moo3_core::StarId, u8)],
    /// The star lanes, off-road links and wormholes, which spaceports trade
    /// along: all of a star's links (`+0x48`), by their slot 16, the far end.
    /// No wormholes by an earlier build's rule
    /// ([`crate::PastRules::wormholes_untraded`]).
    pub lanes: &'a [crate::lanes::Lane],
    pub offroad: &'a [crate::lanes::Lane],
    pub wormholes: &'a [crate::galaxy::Wormhole],
    /// The blockades that end once the ports have traded
    /// ([`crate::blockade::lifted`]).
    pub lifted: &'a [(moo3_core::StarId, moo3_core::EmpireId)],
    /// The trade multiplier between two empires.
    pub relation: &'a dyn Fn(moo3_core::EmpireId, moo3_core::EmpireId) -> Fixed,
    /// Each empire's piracy by star ([`crate::piracy::piracy`]); empty
    /// on the first turn, when the original adds none.
    pub piracy: &'a [(moo3_core::EmpireId, usize, Fixed)],
    /// What a finished queue item of an empire's design adds to its
    /// system's guard ([`crate::piracy::built_guard`]).
    pub built_guard: &'a dyn Fn(moo3_core::EmpireId, &crate::shipyard::BuildItem) -> i64,
}

/// What the planets' spending reads ([`spend`]).
#[derive(Clone, Copy)]
pub(crate) struct SpendingFacts<'a> {
    /// The buildings' maintenance rate.
    pub building_rate: Fixed,
    /// Who laboured before this turn's forced labour.
    pub stood: &'a Labourers,
    pub garrisons: &'a crate::fleet::Garrisons,
    /// A game is being made.
    pub opening: bool,
    /// An earlier build's rule: a system's old main planet keeps its seat
    /// ([`crate::state::PastRules`]).
    pub old_main_keeps: bool,
    /// Recruits have their race's ground combat picks
    /// ([`crate::GameState::ground_picks_count`]).
    pub ground_picks: bool,
}

/// What came of the planets' spending ([`spend`]), for the ageing step of
/// the same turn.
pub(crate) struct Spent {
    /// By empire slot.
    pub income: Vec<EmpireIncome>,
    /// The areas just finished.
    fresh: FreshAreas,
    /// The colony factors the spending read.
    factors: Factors,
    /// What forced labour reads of each planet, as it was before anything
    /// was finished.
    pub labour: Vec<(Held, crate::labour::Facts)>,
}

/// A planet's star, orbit and owner.
pub(crate) type Held = (usize, u8, Option<moo3_core::EmpireId>);

/// Every owned planet spends its budget and its queues finish what they can
/// ([`spend_budgets`]).
pub(crate) fn spend(
    rules: &RaceRules,
    systems: &mut [Option<StarSystem>],
    links: &Links,
    empires: &[EmpireEconomy<'_>],
    facts: &SpendingFacts<'_>,
    rng: &mut GameRng,
) -> Spent {
    let mut income = vec![EmpireIncome::default(); empires.len()];
    let before = all_areas(systems);
    let factors = spend_budgets(rules, systems, links, empires, facts, &mut income, rng);
    let fresh = all_areas(systems)
        .difference(&before)
        .map(|&(star, i, r, slot, _)| (star, i, r, slot))
        .collect();
    Spent {
        factors,
        income,
        fresh,
        labour: Vec::new(),
    }
}

/// How the planet's terraforming stands with `mods`, the owner's, for the
/// people with the most there (planet slot `0x2a8`).
pub(crate) fn terraform_of<'a>(
    rules: &'a RaceRules,
    info: &RaceInfo<'a>,
    mods: &Modifiers,
    planet: &Planet,
) -> crate::terraform::Terraform<'a> {
    let own = crate::migration::people_of(info);
    let most = crate::migration::main_people(&planet.body.regions, Some(own));
    let theirs = most.filter(|&p| p != own).and_then(|p| rules.people(p));
    crate::terraform::Terraform::new(
        &rules.population.terraform,
        &rules.population,
        theirs.map_or(info.habitability, |i| i.habitability),
        mods,
        planet.body.regions.len(),
    )
}

/// Takes the buildings with no place any more out of the planetary and
/// improvement queues and finds others theirs again (`0x64ba60`, run by the
/// planet's AI over the improvement queue, and with the viceroy on over the
/// planetary one). The areas are checked as the queue reaches them
/// ([`crate::zoning::recheck`]).
fn check_queues(
    rules: &RaceRules,
    info: &RaceInfo<'_>,
    mods: &Modifiers,
    planet: &mut Planet,
    past: SiteRules,
) {
    for planetary in [false, true] {
        if planetary && planet.viceroy_off {
            continue;
        }
        let items = match planetary {
            true => std::mem::take(&mut planet.planet_queue),
            false => std::mem::take(&mut planet.improvement_queue),
        };
        let kept = crate::planet_buildings::keep_placed(
            &rules.research,
            planet,
            &rules.placement,
            &|| area_sites(rules, info, mods, planet, past).regions,
            items,
        );
        match planetary {
            true => planet.planet_queue = kept,
            false => planet.improvement_queue = kept,
        }
    }
}

/// The hulls a planet pays for: its orbitals, and all of its owner's
/// system ships at the star when it is the main planet there.
fn hulls_of(
    garrisons: &crate::fleet::Garrisons,
    (star, owner): (usize, moo3_core::EmpireId),
    planet: &Planet,
) -> Vec<crate::fleet::Hull> {
    let main = planet.budget.collects_for == Some(owner);
    let here = garrisons.get(&(star as u32, owner)).into_iter().flatten();
    here.filter(|h| match h.orbit.filter(|_| h.orbital) {
        Some(orbit) => orbit == planet.orbit,
        None => main,
    })
    .copied()
    .collect()
}

/// Work out what a planet pays to clean up its pollution and to keep up
/// what it has. Returns what clearing its specials costs.
fn refresh_upkeep(
    rules: &RaceRules,
    info: &RaceInfo<'_>,
    mods: &Modifiers,
    turn: &SpendingFacts<'_>,
    at: (usize, moo3_core::EmpireId),
    planet: &mut Planet,
) -> i64 {
    let hulls = hulls_of(turn.garrisons, at, planet);
    let ships: i64 = hulls.iter().map(|h| h.upkeep.trunc()).sum();
    let clearing = crate::specials::elimination_cost(planet);
    let terraform = terraform_of(rules, info, mods, planet);
    let climate = terraform.estimate(&planet.body) + Fixed::from_int(clearing);
    let ledger = &planet.economy;
    planet
        .budget
        .pollution
        .refresh(ledger, &rules.base_values, mods);
    planet.budget.upkeep = crate::upkeep::planet_upkeep(
        turn.building_rate,
        &rules.dea.base_cost,
        &rules.research,
        planet,
        mods,
        ships,
        climate.trunc(),
    );
    clearing
}

/// `MoneyTransferInefficiency` row 0 (`0x686ba0(0)`).
fn gift_loss(rules: &RaceRules) -> Fixed {
    rules
        .government
        .transfer_loss
        .first()
        .copied()
        .unwrap_or(Fixed::ZERO)
}

/// Each owned planet works out the gift it will send next (empire slot
/// 26 at the end of slot 77, planet slot 26), and its empire's ledger
/// sums what will arrive.
fn plan_gifts(
    rules: &RaceRules,
    systems: &mut [Option<StarSystem>],
    empires: &[EmpireEconomy<'_>],
    income: &mut [EmpireIncome],
    government: &AreaLists,
) {
    let factor = rules.planet_ai.get("Gift2Emp").round();
    let loss = gift_loss(rules);
    for (star, s) in systems.iter_mut().enumerate() {
        for (index, planet) in s.iter_mut().flat_map(|s| s.planets.iter_mut()).enumerate() {
            let Some((slot, empire)) = planet
                .owner
                .map(|o| o.0 as usize)
                .and_then(|i| empires.get(i).map(|e| (i, e)))
            else {
                continue;
            };
            let Some(info) = rules.race_for(empire.id, empire.race) else {
                continue;
            };
            let mut mods = planet_modifiers(&info, rules, empire.effects, planet);
            if let Some(extra) = government.planets.get(star).and_then(|s| s.get(index)) {
                mods.0.extend_from_slice(extra);
            }
            let level = |tag: &str| {
                usize::try_from(mods.add(crate::modifiers::Tag::new(tag)).round()).unwrap_or(0)
            };
            let terraform = terraform_of(rules, &info, &mods, planet).to_finish(&planet.body);
            let gift = crate::gifts::plan(
                planet,
                &crate::gifts::Facts {
                    factor,
                    research_prices: &rules.dea.overdrive_research,
                    research_level: level("OverRsch"),
                    build_prices: &rules.dea.overdrive_production,
                    build_level: level("OverProd"),
                    terraform,
                },
            );
            planet.budget.gift = gift;
            income[slot].planned_gifts += crate::gifts::received(planet.budget.transfer(), loss);
        }
    }
}

/// Every owned planet spends its budget and its queues finish what they
/// can: planet slot 45, at the end of the empires' slot 78, in the step
/// after the orders (`0x4ac530`). It reads last turn's figures and the
/// modifiers as they stood before anything was finished.
fn spend_budgets(
    rules: &RaceRules,
    systems: &mut [Option<StarSystem>],
    links: &Links,
    empires: &[EmpireEconomy<'_>],
    turn: &SpendingFacts<'_>,
    income: &mut [EmpireIncome],
    rng: &mut GameRng,
) -> Factors {
    let &SpendingFacts {
        building_rate,
        opening,
        ..
    } = turn;
    let government = government_areas(
        rules,
        systems,
        links,
        empires,
        turn.stood,
        &FreshAreas::new(),
        Factors::new(),
    );
    let mut granted: Vec<Vec<_>> = empires.iter().map(|_| Vec::new()).collect();
    // The planets that finish a system seat.
    let mut seated = Vec::new();
    let spots: Vec<(usize, usize)> = systems
        .iter()
        .enumerate()
        .flat_map(|(i, s)| {
            s.iter()
                .flat_map(move |s| (0..s.planets.len()).map(move |j| (i, j)))
        })
        .collect();
    for (star, index) in spots {
        let Some(planet) = planet_at(systems, (star, index)) else {
            continue;
        };
        let Some((slot, empire)) = planet
            .owner
            .map(|o| o.0 as usize)
            .and_then(|i| empires.get(i).map(|e| (i, e)))
        else {
            continue;
        };
        let Some(info) = rules.race_for(empire.id, empire.race) else {
            continue;
        };
        let mut mods = planet_modifiers(&info, rules, empire.effects, planet);
        if let Some(extra) = government.planets.get(star).and_then(|s| s.get(index)) {
            mods.0.extend_from_slice(extra);
        }
        // The price level is slot 368: the
        // `OverRsch` research achievements, rounded.
        let level = |tag: &str| {
            usize::try_from(mods.add(crate::modifiers::Tag::new(tag)).round()).unwrap_or(0)
        };
        let leader = match planet.leader {
            Some((e, ability)) if e == empire.id => ability,
            _ => planet_leader(rules, &info, empire),
        };
        planet.leader = Some((empire.id, leader));
        // The governor's look over the queues (`0x64ba60`).
        check_queues(rules, &info, &mods, planet, empire.sites);
        let terraform = terraform_of(rules, &info, &mods, planet);
        let clearing = refresh_upkeep(rules, &info, &mods, turn, (star, empire.id), planet);
        let hulls = hulls_of(turn.garrisons, (star, empire.id), planet);
        // What the money cannot keep up may go (slot 322), before any is
        // spent; this turn's upkeep stays as it was. Not while a game is
        // made: the original only ages the galaxy then (`0x4ac190`), and
        // planets spend in the step before that (empire slot 78).
        let money = if opening {
            i64::MAX / 2
        } else {
            crate::spending::available(&planet.budget, planet.economy.gross_product)
        };
        // A marked area is pulled down (`0x6a4580`); what it pays back
        // reaches the balance after the budget is split.
        let (paid_back, _) = crate::demolition::turn(
            planet,
            &crate::demolition::Facts {
                owner: empire.id,
                base_cost: &rules.dea.base_cost,
                jobs: std::array::from_fn(|i| {
                    crate::economy::AreaKind::from_code(i as i64 + 1)
                        .map_or(Fixed::ZERO, |k| crate::economy::jobs(&rules.dea, k))
                }),
                research: &rules.research,
                scrap_value: rules.scrap_value,
                mods: &mods,
                state_mods: &rules.state_mods,
            },
        );
        let gone = crate::scrapping::scrap(
            &crate::scrapping::Costs {
                rate: building_rate * mods.mul(crate::upkeep::MAINTENANCE),
                base_cost: &rules.dea.base_cost,
                research: &rules.research,
                leader: i64::from(leader),
            },
            planet,
            &planet.budget.upkeep.clone(),
            money,
            &hulls,
            rng,
        );
        income[slot].scrapped_ships.extend(gone.ships);
        for (category, _) in gone.categories.iter().enumerate().filter(|(_, &any)| any) {
            let at = (moo3_core::StarId(star as u32), planet.orbit, category);
            income[slot].scrapped.push(at);
        }
        // The clean-up allowance and price for the empire's military
        // grants, as they stand before the planet pays for its own. The
        // allowance is taken once the building is known.
        let before = planet.budget.pollution;
        let factor = before.factor();
        let bought = crate::spending::spend(
            &mut planet.budget,
            planet.economy.gross_product,
            &crate::spending::Capacity {
                research: planet.economy.research.trunc(),
                research_prices: &rules.dea.overdrive_research,
                research_level: level("OverRsch"),
                industry: planet.economy.industry.trunc(),
                build_prices: &rules.dea.overdrive_production,
                build_level: level("OverProd"),
                needs: [
                    &planet.ship_queue,
                    &planet.planet_queue,
                    &planet.improvement_queue,
                ]
                .map(|q| crate::shipyard::points_left(q)),
                regions: planet.body.regions.len(),
                terraform_cap: crate::projects::ceil(terraform.to_finish(&planet.body)),
                terraform_upkeep: terraform.upkeep(&planet.body).trunc(),
                clearing,
            },
        );
        let free = before.allowance(bought.building, planet.economy.pollution_absorbed);
        planet.budget.balance = planet.budget.balance.saturating_add(paid_back);
        // The gift goes to the empire (slots 185 and 294), less what is
        // lost on the way.
        income[slot].gifts += crate::gifts::received(bought.sent, gift_loss(rules));
        // What was left paid toward clearing the planet's terraform
        // specials (slots 374 and 328).
        if bought.clearing > 0 {
            crate::specials::pay_elimination(planet, bought.clearing);
        }
        // Then terraforming (`0x69c4f6` on): upkeep, and category 4. A
        // new climate class may wipe out specials (slot 329).
        // The original rolls a new picture on the turn's own dice; these
        // are apart, so that a picture changes nothing else.
        let mut dice = None;
        let (number, orbit) = (planet.variant, u64::from(planet.orbit));
        let (spent, changed) =
            terraform.turn(&mut planet.body, bought.terraform, &mut |body, old| {
                let Some(pictures) = &rules.planet_pictures else {
                    return;
                };
                let dice = dice.get_or_insert_with(|| {
                    GameRng::stream(rng.branch().next_u64(), &[star as u64, orbit])
                });
                crate::terraform::repaint(pictures, body, old, number, dice);
            });
        if changed {
            crate::specials::terraform_survival(planet, rng);
        }
        planet.budget.balance = planet.budget.balance.saturating_sub(spent);
        income[slot].research += bought.research;
        for (sum, t) in income[slot]
            .research_tiers
            .iter_mut()
            .zip(bought.research_tiers)
        {
            *sum += t;
        }
        // The improvement queue takes its points; a finished area goes to
        // the region that suits it best (AI planet slot 3, `0x651f90`).
        // The three queues take their points (`0x665470`) in the
        // original's order: military, planetary, improvements.
        let mut done = Vec::new();
        let here = moo3_core::StarId(star as u32);
        for item in crate::shipyard::progress(&mut planet.ship_queue, bought.military_points) {
            done.extend(military_item(
                rules,
                info,
                (here, planet),
                item,
                turn.ground_picks,
                &mut income[slot],
            ));
        }
        let defences = done.len();
        done.extend(crate::shipyard::progress(
            &mut planet.planet_queue,
            bought.planetary_points,
        ));
        // An area destroyed since the last turn still takes its room.
        let seen = crate::planet_buildings::with_ruins(planet);
        let sites = area_sites(rules, &info, &mods, &seen, empire.sites);
        drop(seen);
        let zones = planet.zones.clone();
        let (built, dropped) = crate::shipyard::progress_checked(
            &mut planet.improvement_queue,
            bought.improvement_points,
            |item| crate::zoning::recheck(item, &zones, &sites, &rules.placement),
        );
        for item in &dropped {
            crate::zoning::unqueue(planet, item);
        }
        done.extend(built);
        // The military queue's buildings, told above, come first in `done`.
        let told = done[defences..].iter().cloned();
        let told = told.map(|item| (here, planet.orbit, item, false));
        income[slot].finished.extend(told);
        let seat = place_areas(rules, &info, &mods, planet, &done, empire.sites);
        // What is still to build is listed for the empire's military
        // grants.
        let industry = planet.economy.industry.trunc();
        if empire.military_grants > 0 && !planet.ship_queue.is_empty() && industry > 0 {
            let mut room = bought.build_tiers.map(|sold| industry - sold);
            if bought.building != 0 {
                room[crate::spending::TIERS - 1] = i64::from(i32::MAX);
            }
            let site = crate::military_grants::Site {
                industry,
                free,
                factor,
                room,
                ..Default::default()
            };
            granted[slot].push(((star, index), mods, site));
        }
        if seat && turn.old_main_keeps {
            seated.push((star, index));
        } else if seat {
            let pushed = government.planets.get(star);
            move_main(rules, empire, &info, pushed, systems, (star, index));
        }
    }
    for ((slot, empire), mut sites) in empires.iter().enumerate().zip(granted) {
        // In the order the empire gained its planets (`0x69be90` is called
        // so); planets of one industry keep it.
        sites.sort_by_key(|((star, index), ..)| {
            let planets = systems[*star].as_ref().map(|s| &s.planets);
            let orbit = planets.and_then(|p| p.get(*index)).map(|p| p.orbit);
            crate::sharing::place(empire.holdings, *star as u32, orbit.unwrap_or(u8::MAX))
        });
        let Some(info) = rules.race_for(empire.id, empire.race) else {
            continue;
        };
        let level = info
            .modifiers(empire.effects)
            .add(crate::modifiers::Tag::new("OverProd"))
            .round();
        let (places, mut sites): (Vec<_>, Vec<_>) = sites
            .into_iter()
            .map(|(at, mods, site)| ((at, mods), site))
            .unzip();
        for ((at, _), site) in places.iter().zip(&mut sites) {
            if let Some(p) = planet_at(systems, *at) {
                site.queue = std::mem::take(&mut p.ship_queue);
            }
        }
        let (left, finishing) = crate::military_grants::spend(
            &rules.dea.overdrive_production,
            usize::try_from(level).unwrap_or(0),
            &mut sites,
            empire.military_grants,
            rng,
        );
        income[slot].grants_left = left;
        let own = income[slot].finished.len();
        let mut told: Vec<std::collections::VecDeque<_>> = Vec::new();
        for ((at, mods), site) in places.into_iter().zip(sites) {
            told.push(Default::default());
            let Some(planet) = planet_at(systems, at) else {
                continue;
            };
            planet.ship_queue = site.queue;
            let here = moo3_core::StarId(at.0 as u32);
            let mut done = Vec::new();
            for item in site.done {
                done.extend(military_item(
                    rules,
                    info,
                    (here, planet),
                    item,
                    turn.ground_picks,
                    &mut income[slot],
                ));
            }
            if place_areas(rules, &info, &mods, planet, &done, empire.sites) {
                if turn.old_main_keeps {
                    seated.push(at);
                } else {
                    let pushed = government.planets.get(at.0);
                    move_main(rules, empire, &info, pushed, systems, at);
                }
            }
            if let Some(told) = told.last_mut() {
                told.extend(income[slot].finished.drain(own..));
            }
        }
        let finishing = finishing.into_iter();
        let granted = finishing.filter_map(|site| told.get_mut(site)?.pop_front());
        income[slot].granted.extend(granted);
    }
    for (star, index) in seated {
        if let Some(system) = systems.get_mut(star).and_then(Option::as_mut) {
            crate::system::set_main(system, index);
        }
    }
    government.factors
}

/// A system seat was finished on the planet `at`: it is its system's main
/// one from now on, and the old one gives up its seat and `System`
/// buildings (system slot 14, `0x6d9d30`). `pushed` are the modifiers the
/// government areas push to the system's planets.
fn move_main(
    rules: &RaceRules,
    empire: &EmpireEconomy<'_>,
    info: &RaceInfo<'_>,
    pushed: Option<&Vec<Vec<Entry>>>,
    systems: &mut [Option<StarSystem>],
    (star, index): (usize, usize),
) {
    let Some(system) = systems.get_mut(star).and_then(Option::as_mut) else {
        return;
    };
    let old = crate::system::collects(system, empire.id, star as u32, empire.holdings);
    if old == Some(index) {
        return;
    }
    if let Some((i, planet)) = old.and_then(|i| Some((i, system.planets.get_mut(i)?))) {
        let mut mods = planet_modifiers(info, rules, empire.effects, planet);
        mods.0
            .extend_from_slice(pushed.and_then(|p| p.get(i)).map_or(&[], |p| p));
        let apps = rules.research.applications.iter().zip(&empire.tech.apps);
        let known: Vec<_> = apps
            .filter(|(rule, app)| {
                let done =
                    |p: &crate::projects::Project| p.state == crate::projects::state::COMPLETE;
                rule.building.system && app.project.as_ref().is_some_and(done)
            })
            .map(|(rule, _)| crate::modifiers::Tag::new(&rule.id))
            .collect();
        let paid = crate::demolition::give_up_seat(
            planet,
            &crate::demolition::Facts {
                owner: empire.id,
                base_cost: &rules.dea.base_cost,
                jobs: [Fixed::ZERO; 8],
                research: &rules.research,
                scrap_value: rules.scrap_value,
                mods: &mods,
                state_mods: &rules.state_mods,
            },
            &known,
        );
        planet.budget.balance = planet.budget.balance.saturating_add(paid);
    }
    crate::system::set_main(system, index);
}

fn planet_at(
    systems: &mut [Option<StarSystem>],
    (star, index): (usize, usize),
) -> Option<&mut Planet> {
    systems.get_mut(star)?.as_mut()?.planets.get_mut(index)
}

/// What a finished item of a planet's military queue does: ships and
/// ground units are told to the empire, and a building is handed back to
/// be placed.
fn military_item(
    rules: &RaceRules,
    info: RaceInfo<'_>,
    (here, planet): (moo3_core::StarId, &Planet),
    item: crate::shipyard::BuildItem,
    ground_picks: bool,
    income: &mut EmpireIncome,
) -> Option<crate::shipyard::BuildItem> {
    let told = (here, planet.orbit, item.clone(), true);
    income.finished.push(told);
    if planet.repeat {
        let again = crate::shipyard::repeat(&item, here.0 as usize, planet.orbit);
        income.repeats.extend(again);
    }
    let me = crate::migration::people_of(&info);
    let who = crate::migration::main_people(&planet.body.regions, Some(me));
    if item.troop {
        let people = match who {
            Some(p) if p != me => rules.people(p),
            Some(_) => Some(info),
            None => None,
        };
        income.recruits.extend(crate::ground::recruits(
            &item,
            people.as_ref(),
            ground_picks,
        ));
    } else if item.building.is_some() {
        return Some(item);
    } else {
        // The planet's main people crew it (`0x666e50`).
        let crew = who.filter(|&p| p != me);
        income.built.push((here, planet.orbit, item, crew));
    }
    None
}

/// The viceroy of one planet sets its tax rate (`0x6436d0`). A planet with
/// its viceroy off keeps its rate (planet slot 241).
fn run_viceroy(
    gov: &moo3_data::rules::government::GovernmentTables,
    government: u8,
    taxes: &TaxRates,
    kept: &[crate::government::KeptOrder],
    star: usize,
    planet: &mut Planet,
) {
    if planet.viceroy_off {
        return;
    }
    let rate = viceroy_rate(
        gov,
        government,
        taxes,
        planet.tax_rate,
        planet_unrest(&planet.body.regions).trunc(),
        crate::government::kept_step(kept, moo3_core::StarId(star as u32), planet.orbit),
    );
    // An order only when the rate changes (order 4).
    if rate != (planet.tax_rate * Fixed::from_int(1000)).trunc() {
        planet.tax_rate = Fixed::from_int(rate).div_int(1000);
    }
}

/// The viceroys of a person's planets, as their turn opens: the original
/// runs the person's own AI player then (`0x4ac4b0`), so its screens show
/// the new rates at once. A computer's run with the turn ([`produce`]).
pub(crate) fn run_viceroys(
    rules: &RaceRules,
    systems: &mut [Option<StarSystem>],
    e: &crate::empire::Empire,
) {
    for (star, system) in systems.iter_mut().enumerate() {
        for planet in system.iter_mut().flat_map(|s| &mut s.planets) {
            let race = rules.race_for(e.id, e.race);
            if planet.owner == Some(e.id) && race.is_some() {
                run_viceroy(
                    &rules.government,
                    e.government,
                    &e.taxes,
                    &e.kept_orders,
                    star,
                    planet,
                );
            }
        }
    }
}

/// What a planet's regions are restless about this turn, by the modifier
/// lists the ageing step filled before the planets worked. Its unrest is
/// settled from it once the planet's people have grown ([`unrest_turn`]).
pub(crate) struct Restless {
    pub star: usize,
    /// The planet's place in its system's list.
    pub index: usize,
    pub owner: EmpireId,
    race: u8,
    government: u8,
    oppression: i64,
    causes: crate::government::Causes,
    /// Each region's list, and what feeds the people there.
    lists: Vec<(Modifiers, Species)>,
    /// What Harvesters did to single regions, by the region's index.
    harvesters: Vec<(usize, Fixed)>,
}

/// One planet's unrest (planet slot 359, `0x699630`), the last thing in its
/// turn with its star (slot 358, `0x699150`): after the empires' planets have
/// worked and paid their taxes, and after its people have grown. So a region
/// works a turn in the state the turn before left it in. Each region answers
/// for its own people: what feeds them, how much oppression they expect, and
/// their race's modifiers. Returns how many buildings and areas its revolts
/// pulled down; `ruins` is [`crate::planet_buildings::collateral`]'s.
pub(crate) fn unrest_turn(
    rules: &RaceRules,
    restless: Restless,
    effects: &[Entry],
    planet: &mut Planet,
    fallen: bool,
    ruins: crate::planet_buildings::Leaves,
    dice: &mut GameRng,
) -> u32 {
    let gov = &rules.government;
    let Some(info) = rules.race_for(restless.owner, restless.race) else {
        return 0;
    };
    let mut causes = restless.causes;
    let mut wrecked = 0u32;
    for (i, (mut m, people)) in restless.lists.into_iter().enumerate() {
        let Some(region) = planet.body.regions.get_mut(i) else {
            break;
        };
        let who = region
            .others()
            .and_then(|p| rules.people(p))
            .unwrap_or(info);
        for &(_, v) in restless.harvesters.iter().filter(|(r, _)| *r == i) {
            m.push(unrest_tags::UNREST, Combine::Add, v);
            // Harvesters are angry with no one to eat, all others afraid.
            let hungry = who.race.species == i64::from(crate::harvesters::HARVESTERS);
            causes.add(if hungry { "NoHarvFd" } else { "HarvEat" }, v);
        }
        if region.population > Fixed::ZERO {
            causes.region();
            let food =
                crate::economy::food_share(&planet.economy, people.bio_food, people.mineral_food);
            let oppressed = (people.family, restless.government, restless.oppression);
            causes.of_region(gov, who, food, oppressed, &mut m);
        }
        // One just taken is Subjugated until the ownership check
        // settles it at Unrest2, and nothing is rolled for it.
        if !fallen {
            update_unrest(gov, region, &m, dice);
        }
        // A region in revolt wrecks what is around it (`0x6be950`),
        // before the next region's unrest is worked out.
        if region.population > Fixed::ZERO && region.unrest_state == crate::government::REVOLT {
            let max = crate::migration::rooms(rules, planet, Some((&info, effects)))
                .get(i)
                .copied()
                .unwrap_or(Fixed::ONE);
            wrecked += crate::government::revolt(&rules.research, planet, i, max, ruins, dice);
        }
    }
    planet.unrest_causes = causes.sorted();
    wrecked
}

/// One turn of every owned planet's economy (see `crate::economy`): the
/// planet spends its budget (buying research) if it has not yet, the viceroy sets the
/// planet's tax rate, each region's unrest is updated, the planet
/// produces, the empire shares food and minerals, and each planet's
/// industry runs and it raises taxes for itself and the empire. Returns each
/// empire's income, by slot. The modifiers so far are the race's own, its
/// known technologies' effects, unrest and the unrest states' effects.
/// Unrest rolls on the turn's shared dice (`0x6864d0`), the rest on `rng`.
pub(crate) fn produce(
    rules: &RaceRules,
    systems: &mut [Option<StarSystem>],
    links: &Links,
    empires: &[EmpireEconomy<'_>],
    calmed: &[(moo3_core::StarId, u8, Fixed)],
    mut turn: TurnFacts<'_>,
    (rng, shared): (&mut GameRng, &mut GameRng),
) -> (Vec<EmpireIncome>, Vec<Restless>) {
    let tables = &rules.population;
    let mut restless = Vec::new();
    // Each empire's gross product and trade.
    let mut gross = vec![(0i64, 0i64); empires.len()];
    let mut working = Vec::new();
    let mut ports = Vec::new();
    let trade_rates = crate::spaceports::Rates::new(&rules.dea);
    let mut piracy = turn.piracy.to_vec();
    let Spent {
        mut income,
        fresh,
        factors,
        ..
    } = match turn.spent.take() {
        Some(spent) => spent,
        None => {
            let unguarded = crate::piracy::planet_guards(&rules.research, systems);
            let spent = spend(rules, systems, links, empires, &turn.spending, rng);
            // Ships just finished guard their systems against piracy already,
            // and so do shields and bases.
            let guarded = crate::piracy::planet_guards(&rules.research, systems);
            for (who, star, left) in &mut piracy {
                let of =
                    |g: &crate::piracy::Guards| g.get(&(*who, *star)).copied().unwrap_or_default();
                *left -= of(&guarded) - of(&unguarded);
            }
            for (e, got) in empires.iter().zip(&spent.income) {
                for (star, _, item, _) in &got.built {
                    let guard = (turn.built_guard)(e.id, item);
                    if let Some(entry) = piracy
                        .iter_mut()
                        .find(|(o, s, _)| *o == e.id && *s == star.0 as usize)
                    {
                        entry.2 -= Fixed::from_int(guard);
                    }
                }
            }
            spent
        }
    };
    income.resize_with(empires.len(), EmpireIncome::default);
    // The ageing step (`0x4ac190`) fills every modifier list afresh, so
    // what was just finished counts from here on.
    let late = empires.iter().any(|e| e.factors_after_battles);
    let read = if late { Factors::new() } else { factors };
    let stood = turn.spending.stood;
    let government = government_areas(rules, systems, links, empires, stood, &fresh, read);
    let planets = systems.iter_mut().enumerate().flat_map(|(i, s)| {
        s.iter_mut().flat_map(move |s| {
            s.planets
                .iter_mut()
                .enumerate()
                .map(move |(j, p)| (i, j, p))
        })
    });
    for (star, index, planet) in planets {
        let Some((slot, empire)) = planet
            .owner
            .map(|o| o.0 as usize)
            .and_then(|i| empires.get(i).map(|e| (i, e)))
        else {
            continue;
        };
        let Some(info) = rules.race_for(empire.id, empire.race) else {
            continue;
        };
        let mut mods = planet_modifiers(&info, rules, empire.effects, planet);
        if let Some(extra) = government.planets.get(star).and_then(|s| s.get(index)) {
            mods.0.extend_from_slice(extra);
        }
        // The figures the orders read count what was just finished. The
        // taxes of the turn before are gone by now and this turn's are still
        // to come (`0x6b5010` in slot 44, `0x699100`), so clearing specials
        // counts at most a twentieth of the last grant.
        let taxes = planet.budget.income;
        if !empire.owners_work_moons {
            planet.budget.income = 0;
        }
        refresh_upkeep(
            rules,
            &info,
            &mods,
            &turn.spending,
            (star, empire.id),
            planet,
        );
        planet.budget.income = taxes;
        let gov = &rules.government;
        // No one gives orders while a game is made.
        if !turn.spending.opening && !empire.viceroys_ran {
            run_viceroy(
                gov,
                empire.government,
                &empire.taxes,
                empire.kept_orders,
                star,
                planet,
            );
        }
        let total_rate = planet.tax_rate + empire.taxes.system + empire.taxes.empire;
        // Spaceports (their slot 33, with the planet's staffing) count
        // this turn's taxes, and the people before anyone is eaten.
        let mine = planet_ports(rules, &info, empire.id, &mods, total_rate, planet);
        let commuters: i64 = mine
            .iter()
            .map(|p| (p.worth * trade_rates.commuter).trunc())
            .sum();
        if !mine.is_empty() {
            ports.push(((star, index), mine));
        }
        // Harvesters feed first (planet slot 21).
        let worth = |p| {
            let info = rules.people(p).unwrap_or(info);
            Fixed::from_raw((info.race.food_value.unwrap_or(0.0) * 65536.0) as i64)
        };
        let meal = crate::harvesters::feed(
            &mut planet.body.regions,
            crate::migration::people_of(&info),
            empire.conquests_in_battle,
            &gov.unrest_bad,
            worth,
        );
        let locals = locals(rules, &info, planet);
        let own = species_of(&info, tables, planet);
        // Planet slot 48: unrest from taxes on the planet.
        let mut planet_mods = mods.clone();
        let mut causes = crate::government::Causes::default();
        if let Some((op, v)) = tax_unrest(gov, empire.government, total_rate) {
            // The original fills this list twice a turn (with the orders,
            // `0x4ac530`, and as the turn ages) and empties the other
            // lists in between, but not this one (colony `+0x258`).
            planet_mods.push(unrest_tags::UNREST, op, v);
            planet_mods.push(unrest_tags::UNREST, op, v);
            if op == Combine::Add {
                causes.everywhere.push(("HighTax", v + v));
            }
        }
        // Piracy on the empire's side of the system (system slot 17).
        if let Some(v) = piracy
            .iter()
            .find(|&&(e, s, _)| e == empire.id && s == star)
            .and_then(|&(_, _, p)| crate::piracy::unrest(&gov.unrest_bad, p))
        {
            planet_mods.push(unrest_tags::UNREST, Combine::Add, v);
            causes.everywhere.push(("Piracy", v));
        }
        for (name, effects) in empire.sources {
            causes.source(name, effects);
        }
        causes.source("EvPltMod", &planet.event_effects);
        // What the budget's unrest item bought (empire `+0x8dc`).
        for (_, _, v) in calmed
            .iter()
            .filter(|(s, orbit, _)| s.0 as usize == star && *orbit == planet.orbit)
        {
            planet_mods.push(unrest_tags::UNREST, Combine::Sub, *v);
        }
        // Each region's list as the ageing step fills it (`0x6bff60`), with
        // the state it is in now.
        let lists = planet.body.regions.iter().enumerate().map(|(i, region)| {
            let local = locals.get(i).and_then(Option::as_ref);
            let mut m = crate::planet_buildings::region_modifiers(
                &rules.research,
                region,
                &planet_mods,
                rules.state_mods.get(usize::from(region.unrest_state)),
            )
            .unwrap_or_else(|| planet_mods.clone());
            if let Some(l) = local {
                m = l.swap(&m);
            }
            if let Some(extra) = government.regions.get(&(star, index, i)) {
                m.0.extend_from_slice(extra);
            }
            let people = local.map_or(own, |l| l.species);
            (m, people)
        });
        let unrest = Restless {
            star,
            index,
            owner: empire.id,
            race: empire.race,
            government: empire.government,
            oppression: empire.oppression,
            causes,
            lists: lists.collect(),
            harvesters: meal.unrest.clone(),
        };
        if turn.unrest_first {
            let fallen = turn
                .fallen
                .contains(&(moo3_core::StarId(star as u32), planet.orbit));
            // No build with this rule left ruins.
            let none = crate::planet_buildings::Leaves::Nothing;
            let fx = empire.effects;
            let wrecked = unrest_turn(rules, unrest, fx, planet, fallen, none, shared);
            // The planet tells its owner how much its revolts pulled down
            // (`0x699630`, `RevoltDestroyBuildings`).
            if wrecked > 0 {
                let at = (moo3_core::StarId(star as u32), planet.orbit, wrecked);
                income[slot].revolts.push(at);
            }
        } else {
            restless.push(unrest);
        }
        let work = Working {
            star,
            index,
            slot,
            species: own,
            mods,
            locals,
            conditions: Conditions {
                // Planet slot 40: the planet's rate plus its parents'.
                tax_rate: total_rate,
                slave_oppression: empire.slave_oppression,
                colony_factor: match government.factors.get(&(star, index)) {
                    Some(&read) if !late => read,
                    _ => crate::economy::working_factor(
                        &rules.dea,
                        &rules.research,
                        planet,
                        total_rate,
                    ),
                },
                pollution_factor: planet.budget.pollution.output_factor(),
                ..Conditions::default()
            },
        };
        let mut kept: Vec<_> = planet.body.regions.iter().map(|r| r.kept).collect();
        planet.economy =
            crate::economy::planet_ledger(&work.context(rules), planet, &meal, &mut kept);
        keep_made(planet, kept);
        planet.economy.factor = work.conditions.colony_factor;
        // Local travel pays into the planet's goods (slot 29, `0x66f280`).
        planet.economy.au += commuters;
        let pollution = &mut planet.budget.pollution;
        pollution.refresh(&planet.economy, &rules.base_values, &work.mods);
        income[slot].research_capacity += planet.economy.research;
        working.push(work);
    }
    if !turn.listed_idle {
        for (sum, listed) in income
            .iter_mut()
            .zip(listed_research(rules, systems, empires, &working))
        {
            sum.research_capacity += listed;
        }
    }
    // Ports trade before any planet's goods are shared or taxed.
    let mut trade_links = vec![Vec::new(); systems.len()];
    let lanes = turn.lanes.iter().chain(turn.offroad);
    let lanes = lanes.map(|l| (l.from, l.to));
    let holes = turn.wormholes.iter().map(|w| (w.a, w.b));
    for (a, b) in lanes.chain(holes) {
        let (a, b) = (a.0 as usize, b.0 as usize);
        if a < trade_links.len() && b < trade_links.len() {
            trade_links[a].push(b);
            trade_links[b].push(a);
        }
    }
    let (places, ports): (Vec<_>, Vec<_>) =
        ports.into_iter().map(|(at, p)| (at, (at.0, p))).unzip();
    let traded = crate::spaceports::trade(
        &trade_rates,
        &trade_links,
        &ports,
        turn.relation,
        &|star, e| crate::blockade::blockaded(systems, star, e),
    );
    // Then each system's turn sees whether a foe is still there.
    crate::blockade::lift(systems, turn.lifted);
    let traded = places.into_iter().zip(&ports).zip(traded);
    for (((star, index), (_, ports)), (income, shares)) in traded {
        let system = systems.get_mut(star).and_then(Option::as_mut);
        if let Some(planet) = system.and_then(|s| s.planets.get_mut(index)) {
            planet.economy.trade = income;
            // Each port keeps its local travel and its share (`0x66f3a0`).
            let port = Some(crate::economy::AreaKind::Spaceport);
            let regions = planet.body.regions.iter_mut();
            let kept = regions.flat_map(|r| r.areas.0.iter().zip(&mut r.kept));
            let kept = kept.filter(|(area, _)| **area == port).map(|(_, k)| k);
            for ((kept, p), share) in kept.zip(ports).zip(shares) {
                let local = Fixed::from_int((p.worth * trade_rates.commuter).trunc());
                kept.made = local + share;
            }
        }
    }
    // Each empire's planets share food and minerals (empire slot 77,
    // after every planet's turn).
    let owners: Vec<_> = empires.iter().map(|e| (e.id, e.holdings)).collect();
    crate::sharing::share(systems, &owners);
    let mut by_system = std::collections::BTreeMap::new();
    // Then industry works with what each planet has now, and the planet's
    // gross product is taxed (empire slots 42, 22 and 41).
    for work in &working {
        let system = systems.get_mut(work.star).and_then(Option::as_mut);
        let Some(planet) = system.and_then(|s| s.planets.get_mut(work.index)) else {
            continue;
        };
        let mut ledger = planet.economy;
        let mut kept: Vec<_> = planet.body.regions.iter().map(|r| r.kept).collect();
        crate::economy::planet_industry(&work.context(rules), planet, &mut ledger, &mut kept);
        keep_made(planet, kept);
        planet.economy = ledger;
        let (product, trade) = (ledger.gross_product, ledger.trade);
        let rates = Collection::of(&work.mods);
        let own = planet_taxes(product, trade, planet.tax_rate, rates);
        planet.budget.collected_at = planet
            .owner
            .map(|owner| crate::spending::CollectedAt { owner, rates });
        planet.budget.receive_grants();
        planet.budget.income = own;
        planet.budget.balance = planet.budget.balance.saturating_add(own);
        let system = by_system.entry((work.star, work.slot)).or_insert((0, 0));
        for sum in [&mut gross[work.slot], system] {
            sum.0 += product;
            sum.1 += trade;
        }
    }
    // Each system's own tax goes to one of its planets.
    for work in &working {
        let Some(system) = systems.get_mut(work.star).and_then(Option::as_mut) else {
            continue;
        };
        let Some(empire) = empires.get(work.slot) else {
            continue;
        };
        let Some(&(product, trade)) = by_system.get(&(work.star, work.slot)) else {
            continue;
        };
        if crate::system::collector(system, empire.id, work.star as u32, empire.holdings)
            != Some(work.index)
        {
            continue;
        }
        let rates = Collection::of(&work.mods);
        let tax = system_taxes(product, trade, empire.taxes.system, rates);
        if let Some(planet) = system.planets.get_mut(work.index) {
            planet.budget.income = planet.budget.income.saturating_add(tax);
            planet.budget.balance = planet.budget.balance.saturating_add(tax);
        }
    }
    for ((i, (product, trade)), e) in income.iter_mut().zip(gross).zip(empires) {
        i.taxes = empire_taxes(product, trade, e.taxes.empire);
        i.worked = (product, trade);
    }
    // The gifts go by the lists the turn worked with, and the regions keep the
    // infrastructure they had.
    let again = empires.iter().any(|e| e.areas_counted_again);
    let government = match again {
        true => {
            let read = Factors::new();
            government_areas(rules, systems, links, empires, stood, &fresh, read)
        }
        false => government,
    };
    plan_gifts(rules, systems, empires, &mut income, &government);
    (income, restless)
}

#[cfg(test)]
mod tests {

    /// A region growth leaves with under 0.0008 people is empty (`0x6be030`):
    /// the settlers of Alzirr I on the turn-200 KLACKON save die out so.
    #[test]
    fn growth_empties_a_region_with_next_to_no_one() {
        let settled = |people: &str| Region {
            population: Fixed::parse_decimal(people).unwrap(),
            people: Some(People {
                species: 7,
                race: 13,
            }),
            holder: Some(EmpireId(9)),
            ..crate::planet_buildings::tests::region([None; 3], 0)
        };
        let left = |crumbs_stay| {
            let mut planet = crate::planet_buildings::tests::planet(Vec::new());
            planet.owner = None;
            planet.body.regions = vec![settled("0.0074"), settled("0.0151")];
            let mut systems = vec![Some(StarSystem {
                blockaded: Vec::new(),
                old_claims: Vec::new(),
                star: crate::system::StarInfo {
                    luminosity_class: "V".into(),
                    spectral: "G2".into(),
                    temperature: 5800,
                    luminosity: Fixed::ONE,
                    mass: Fixed::ONE,
                    radius: Fixed::ONE,
                    first_orbit: 1,
                    age: 1000,
                },
                planets: vec![planet],
            })];
            let shrink = Fixed::parse_decimal("-0.0073").unwrap();
            apply_growth(&mut systems, &[vec![shrink; 2]], crumbs_stay, false);
            let regions = &systems[0].as_ref().unwrap().planets[0].body.regions;
            [0, 1].map(|i| (regions[i].population > Fixed::ZERO, regions[i].holder))
        };
        let me = Some(EmpireId(9));
        assert_eq!(left(false), [(false, None), (true, me)]);
        assert_eq!(left(true), [(true, me), (true, me)]);
    }

    /// Each planet pays for its own orbitals, the main one for the system
    /// ships and for an orbital at no known planet.
    #[test]
    fn each_planet_pays_for_its_own_orbitals() {
        let me = moo3_core::EmpireId(1);
        let hull = |ship, orbital, orbit| crate::fleet::Hull {
            ship,
            orbital,
            orbit,
            upkeep: Fixed::ONE,
        };
        let hulls = vec![
            hull(0, true, Some(1)),
            hull(1, true, Some(3)),
            hull(2, false, None),
            hull(3, true, None),
        ];
        let garrisons = crate::fleet::Garrisons::from([((5, me), hulls)]);
        let mut p = crate::planet_buildings::tests::planet(Vec::new());
        let ships = |p: &Planet, star| -> Vec<usize> {
            let paid = hulls_of(&garrisons, (star, me), p);
            paid.iter().map(|h| h.ship).collect()
        };
        assert_eq!(ships(&p, 5), [0]);
        p.budget.collects_for = Some(me);
        assert_eq!(ships(&p, 5), [0, 2, 3]);
        p.orbit = 3;
        assert_eq!(ships(&p, 5), [1, 2, 3]);
        assert!(ships(&p, 6).is_empty());
    }

    /// A planet is terraformed for the most numerous people on it, not for
    /// its owner's (planet slot `0x2a8`).
    #[test]
    fn terraforming_suits_the_most_numerous_people() {
        let Some(install) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let g = install.unwrap().rules().unwrap().game_rules().unwrap();
        let rules = RaceRules::new(&g, 2);
        let own = rules.race(0).unwrap();
        let other = (1..16)
            .filter_map(|i| rules.race(i))
            .find(|r| r.race.species != own.race.species)
            .unwrap();
        let rings = crate::terraform::tags::RINGS;
        let known = rules.research.applications.iter();
        let effects: Vec<_> = known
            .flat_map(|a| a.effects.iter().filter(|e| e.tag == rings).copied())
            .collect();
        let mods = own.modifiers(&effects);
        let region = crate::planet_buildings::tests::region;
        let regions = (0..4).map(|_| region([None; 3], 3)).collect();
        let mut p = crate::planet_buildings::tests::planet(regions);
        p.body.temperature_index = 90;
        let made_for = |i: &RaceInfo<'_>, p: &Planet| {
            crate::terraform::Terraform::new(
                &rules.population.terraform,
                &rules.population,
                i.habitability,
                &mods,
                4,
            )
            .to_finish(&p.body)
        };
        let now = |p: &Planet| terraform_of(&rules, &own, &mods, p).to_finish(&p.body);
        assert_ne!(made_for(&own, &p), made_for(&other, &p));
        assert_eq!(now(&p), made_for(&own, &p));
        let theirs = crate::migration::people_of(&other);
        for r in &mut p.body.regions[..3] {
            r.people = Some(theirs);
        }
        assert_eq!(now(&p), made_for(&other, &p));
    }

    /// The governor judges a farm by what it made on its last turn (area
    /// `+0x40`, `0x643e30`), not by what it would make now.
    #[test]
    fn a_farm_is_judged_by_what_it_made() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../moo3-data/tests/fixtures/spreadsheets");
        let rules = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
        let g = rules.game_rules().unwrap();
        let config = crate::GalaxyConfig {
            star_count: 12,
            systems: Some(std::sync::Arc::new(g.stars.clone())),
            races: Some(RaceRules::new(&g, 2)),
            ..crate::GalaxyConfig::default()
        };
        let setup = crate::EmpireSetup {
            name: "One".into(),
            controller: crate::Controller::Human,
            start: Default::default(),
            race: 0,
            banner: Default::default(),
            picks: None,
        };
        let s = crate::GameState::with_empires(3, &config, &[setup]);
        let e = &s.empires[1];
        let mut region =
            crate::planet_buildings::tests::region([Some(AreaKind::Farm), None, None], 3);
        region.kept[0].made = Fixed::from_int(77);
        let p = crate::planet_buildings::tests::planet(vec![region]);
        let made = |estimate| {
            let rules = s.races.as_deref().unwrap();
            food_and_mineral_areas(rules, e, &p, estimate)[0].made
        };
        assert_eq!(made(false), Fixed::from_int(77));
        assert_ne!(made(true), Fixed::from_int(77));
    }

    /// A new game's homeworlds are staffed before their first turn, and the
    /// New Orions' home has the buildings they could build before they were
    /// given their technologies: the figures of the original's own first
    /// autosaves. Until network protocol 57 nobody worked there yet, and
    /// the home had every building.
    #[test]
    fn a_new_game_opens_with_its_homeworlds_staffed() {
        use crate::state::PastRules;
        let Some(install) = moo3_data::Install::from_env() else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let g = install.unwrap().rules().unwrap().game_rules().unwrap();
        let config = crate::GalaxyConfig {
            star_count: 12,
            systems: Some(std::sync::Arc::new(g.stars.clone())),
            races: Some(RaceRules::new(&g, 0)),
            ..crate::GalaxyConfig::default()
        };
        // Klackon, whose people all start with the same government's taxes.
        let setup = crate::EmpireSetup {
            name: "One".into(),
            controller: crate::Controller::Human,
            start: Default::default(),
            race: 6,
            banner: Default::default(),
            picks: None,
        };
        let home = |past, empire: u32| {
            let setups = std::slice::from_ref(&setup);
            let s = crate::GameState::with_empires_by(3, &config, setups, past);
            let mut all = s.galaxy.systems.iter().flatten().flat_map(|s| &s.planets);
            let home = all.find(|p| p.owner == Some(EmpireId(empire)));
            home.unwrap().clone()
        };
        let areas = |p: &Planet| -> usize {
            let all = p.body.regions.iter().flat_map(|r| &r.area_buildings);
            all.map(Vec::len).sum()
        };
        let now = PastRules::default();
        let mut all = PastRules::ALL.into_iter();
        let before = all.find(|p| p.starts_unstaffed).unwrap();
        let factor = |past, empire| home(past, empire).economy.factor.to_f64();
        assert_eq!(factor(now, 1), 1.1125335693359375);
        assert_eq!(factor(now, 0), 1.2459564208984375);
        assert_eq!(factor(before, 1), 1.0);
        // The two seats of government.
        assert_eq!(areas(&home(now, 0)), 2);
        assert!(areas(&home(before, 0)) > 2);
    }

    /// Farms can work in a region whose people the climate suits, whoever
    /// owns the planet, and in an empty one if it suits most of the planet's
    /// people (`0x6c04e0`). Until network protocol 122 it was the owner's
    /// race alone that counted.
    #[test]
    fn farms_reach_the_climate_for_those_who_live_in_the_region() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../moo3-data/tests/fixtures/spreadsheets");
        let set = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
        let mut rules = (*RaceRules::new(&set.game_rules().unwrap(), 2)).clone();
        let guest = People {
            species: 1,
            race: 0,
        };
        let region = |n| crate::planet_buildings::tests::region([None; 3], n);
        // The owner's people, then others, then nobody.
        let mut p = crate::planet_buildings::tests::planet(vec![region(2), region(3), region(0)]);
        p.body.regions[1].people = Some(guest);
        // The climate suits the others and is the worst for the owner.
        let [t, a] = crate::population::climate(&p.body).map(Fixed::trunc);
        let mut like = rules.habitability[0].clone();
        like.species = 1;
        (like.temperature_factor, like.atmosphere_factor) = (t, a);
        rules.habitability[0].temperature_factor = if t > 50 { 0 } else { 100 };
        rules.habitability[0].atmosphere_factor = if a > 50 { 0 } else { 100 };
        rules.habitability.retain(|h| h.species != 1);
        rules.habitability.push(like);
        let farms = |p: &Planet, owners_farm| {
            let info = rules.race(0).unwrap();
            let past = SiteRules {
                owners_farm,
                ..Default::default()
            };
            let sites = area_sites(&rules, &info, &info.modifiers(&[]), p, past);
            sites.regions.iter().map(|r| r.farms).collect::<Vec<_>>()
        };
        assert_eq!(farms(&p, false), [false, true, true]);
        assert_eq!(farms(&p, true), [false; 3]);
        // The owner's own are the most.
        p.body.regions[0].population = Fixed::from_int(4);
        assert_eq!(farms(&p, false), [false, true, false]);
    }

    /// What a farm and a mine would give in a region goes by who lives
    /// there, and in an empty one by who is most of the planet
    /// (`0x6bf9c0`). The owner's race row counts for both whoever lives
    /// there; the people's counts on top for the farm alone (`0x66b0c0`,
    /// `0x66e080`). Until network protocol 50 it was all the owner's.
    #[test]
    fn a_region_is_judged_for_farm_and_mine_by_who_lives_there() {
        use moo3_data::modifier::{Modifier, Op, Value};
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../moo3-data/tests/fixtures/spreadsheets");
        let set = moo3_data::rules::RuleSet::from_dir(&dir).unwrap();
        let mut rules = (*RaceRules::new(&set.game_rules().unwrap(), 2)).clone();
        let row = |farm, mine| {
            [("BioHaCap", farm), ("MineCap", mine)].map(|(tag, by): (&str, f64)| Modifier {
                tag: tag.to_string(),
                op: Op::Mul,
                value: Value::Number(by),
            })
        };
        let mut like = rules.habitability[0].clone();
        like.species = 1;
        rules.habitability.retain(|h| h.species != 1);
        rules.habitability.push(like);
        rules.races[0].modifiers = row(2.0, 3.0).to_vec();
        rules.races[1].modifiers = row(5.0, 7.0).to_vec();
        rules.population.preferred_gravity[..2].fill(0);
        let skills = std::mem::take(&mut rules.dea.mineral_terrain);
        let guest = People {
            species: 1,
            race: 0,
        };
        // The owner's people, then others, then nobody.
        let region = |n| crate::planet_buildings::tests::region([None; 3], n);
        let mut p = crate::planet_buildings::tests::planet(vec![region(2), region(3), region(0)]);
        p.body.regions[1].people = Some(guest);
        let judged = |rules: &RaceRules, owners_judge| {
            let info = rules.race(0).unwrap();
            let past = SiteRules {
                owners_judge,
                ..Default::default()
            };
            let sites = area_sites(rules, &info, &info.modifiers(&[]), &p, past);
            let of = |r: &crate::improvements::RegionFacts| (r.food, r.minerals);
            sites.regions.iter().map(of).collect::<Vec<_>>()
        };
        let times = |(f, m): (Fixed, Fixed), n| (f * Fixed::from_int(n), m);
        let before = judged(&rules, true);
        let one = before[0];
        assert!(one.0 > Fixed::ZERO && one.1 > Fixed::ZERO, "{one:?}");
        assert_eq!(before, [one; 3]);
        let now = judged(&rules, false);
        assert_eq!(now, [times(one, 2), times(one, 5), times(one, 5)]);
        // Their own skill with the terrain, better than the owner's, counts.
        let mut skilled = rules.clone();
        skilled.dea.mineral_terrain = skills;
        let more = judged(&skilled, false);
        assert_eq!(more[0], now[0]);
        assert!(more[1].1 > now[1].1 && more[2].1 > now[2].1, "{more:?}");
        // They work as heavy as their own kind likes it.
        rules.population.preferred_gravity[1] = 4;
        assert_eq!(judged(&rules, true), before);
        let heavy = judged(&rules, false);
        assert_eq!(heavy[0], now[0]);
        for (h, n) in heavy[1..].iter().zip(&now[1..]) {
            assert!(h.0 < n.0 && h.1 < n.1, "{h:?} {n:?}");
        }
    }

    #[test]
    fn to_int_up_is_the_originals_rounding() {
        let f = |n: i64, d: i64| Fixed::from_ratio(n, d).unwrap();
        assert_eq!(to_int_up(Fixed::from_int(7)), 7);
        assert_eq!(to_int_up(f(29, 4)), 8);
        assert_eq!(to_int_up(f(-3, 2)), 0, "a negative fraction is one high");
        assert_eq!(to_int_up(Fixed::from_int(-2)), -2);
    }
    use super::*;
    use crate::economy::{AreaKind, Areas};
    use crate::modifiers::{Combine, Entry};
    use crate::projects::{AppRule, Requirement};
    use crate::research::{FieldRule, Research, ResearchRules};
    use crate::system::{Body, Region};
    use moo3_data::rules::homeworld::HomeBuildings;

    fn app(id: &str, level: u8, jobs: i64) -> AppRule {
        AppRule {
            gear: Default::default(),
            named: Vec::new(),
            weapon: None,
            id: id.into(),
            keep: false,
            hidden: false,
            antaran_x: false,
            requires: vec![Requirement {
                field: Some(0),
                antaran: false,
                level,
            }],
            effects: Vec::new(),
            cost: None,
            min_turns: None,
            hull_bld: 0,
            class: String::new(),
            values: vec![Entry {
                tag: crate::planet_buildings::EMPLOYEE,
                op: Combine::Set,
                value: Fixed::from_int(jobs),
            }],
            building: Default::default(),
        }
    }

    fn research_rules() -> ResearchRules {
        let mut applications = vec![
            app("PlanB", 1, 1),
            app("PlanA", 1, 2),
            app("RegA", 1, 0),
            app("FarmA", 1, 4),
            app("Later", 5, 8),
        ];
        applications.sort_by_key(|a| crate::research::map_key(&a.id));
        ResearchRules {
            fields: vec![FieldRule {
                id: "Const".into(),
                school: None,
                multiplier: Fixed::ONE,
                base: Fixed::ONE,
            }],
            applications,
            ..ResearchRules::default()
        }
    }

    fn planet(areas: [Areas; 2]) -> Planet {
        let region = |areas| Region {
            holder: None,
            terrain: 0,
            ecosystem: 0,
            population: Fixed::ZERO,
            people: None,
            areas,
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
        let [a, b] = areas;
        Planet {
            migration_targets: 0,
            condemned: Vec::new(),
            ruins: Vec::new(),
            leader: None,
            name: String::new(),
            moves: Default::default(),
            unrest_causes: Vec::new(),
            zones: Vec::new(),
            standing: Default::default(),
            orbit: 3,
            variant: 0,
            body: Body {
                size: 2,
                minerals: 0,
                biodiversity: 0,
                gravity: 0,
                atmosphere: 50,
                temperature: Fixed::ZERO,
                temperature_index: 0,
                look: None,
                terraformed: None,
                destroyed: false,
                regions: vec![region(a), region(b)],
            },
            year: Fixed::ONE,
            moons: Vec::new(),
            moon_slots: Vec::new(),
            owner: None,
            economy: Default::default(),
            tax_rate: Fixed::ZERO,
            budget: Default::default(),
            outpost: None,
            improvement_queue: Vec::new(),
            ship_queue: Vec::new(),
            planet_queue: Vec::new(),
            scans: Vec::new(),
            troops: Vec::new(),
            event_effects: Vec::new(),
            labourers: Vec::new(),
            buildings: Vec::new(),
            specials: Vec::new(),
            viceroy_off: false,
            repeat: false,
        }
    }

    #[test]
    fn homeworlds_get_their_tables_buildings() {
        let rules = research_rules();
        let research = Research::new(&rules);
        let mut table = HomeBuildings {
            planet: vec![
                "PlanB".into(),
                "PlanA".into(),
                "PlanB".into(),
                "Later".into(),
            ],
            region: vec!["RegA".into(), "Nothing".into()],
            ..HomeBuildings::default()
        };
        table.areas[0] = vec!["FarmA".into(), "Later".into()];
        let mut p = planet([
            Areas([Some(AreaKind::Farm), None, Some(AreaKind::Spaceport)]),
            Areas([Some(AreaKind::Mine), Some(AreaKind::Farm), None]),
        ]);
        add_home_buildings(&rules, &research, &table, &mut p, false);
        // Map order, each once, and only what the field levels allow.
        assert_eq!(p.buildings, vec![Tag::new("PlanA"), Tag::new("PlanB")]);
        for r in &p.body.regions {
            assert_eq!(r.buildings, vec![Tag::new("RegA")]);
        }
        let farm = vec![Tag::new("FarmA")];
        assert_eq!(p.body.regions[0].area_buildings[0], farm);
        assert!(p.body.regions[0].area_buildings[2].is_empty());
        assert!(p.body.regions[1].area_buildings[0].is_empty());
        assert_eq!(p.body.regions[1].area_buildings[1], farm);

        // Jobs the planet's buildings bring (2 + 1), and a farm's (4).
        use crate::planet_buildings::jobs;
        assert_eq!(jobs(&rules, &p.buildings), Fixed::from_int(3));
        assert_eq!(jobs(&rules, &farm), Fixed::from_int(4));
    }
}
