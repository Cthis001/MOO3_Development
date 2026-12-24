//! All of the original game's rule tables, parsed.
//!
//! [`RuleSet`] holds every spreadsheet file from `Spreadsheets.mob` in its
//! generic form ([`Spreadsheet`]), so any table can be read today. The
//! submodules add strongly typed views for the tables the simulation uses;
//! [`RuleSet::game_rules`] builds all of them at once.
//!
//! Typed views are added table by table as the simulation needs them.
//! Follow the pattern in [`galaxy`]: one struct per row, `-1` "not set"
//! values turned into `Option`, and an error naming the file, table, row
//! and column when the data does not fit.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x6b0d50: Which terrain and cloud pictures a planet or moon gets.

pub mod ai_tables;
pub mod antarans;
pub mod combat;
pub mod dea;
pub mod diplo_words;
pub mod diplomacy;
pub mod effects;
pub mod events;
pub mod fleet;
pub mod galaxy;
pub mod government;
pub mod ground;
pub mod habitability;
pub mod homeworld;
pub mod interest;
pub mod labour;
pub mod leader;
pub mod masters_notes;
pub mod migration;
pub mod modifier_scale;
pub mod plans;
pub mod population;
pub mod race;
pub mod radio;
pub mod research;
pub mod senate;
pub mod sitrep;
pub mod specials;
pub mod spies;
pub mod star_lane;
pub mod starsheet;
pub mod start;
pub mod tech;

use std::collections::BTreeMap;
use std::io::{Read, Seek};
use std::path::Path;

use crate::error::{DataError, Result};
use crate::mob::MobArchive;
use crate::sheet::Spreadsheet;

pub use ai_tables::{PlacementWeights, PlanetAiValues};
pub use antarans::AntaranRules;
pub use combat::CombatRules;
pub use dea::DeaTables;
pub use diplomacy::DiplomacyRules;
pub use events::{EventRules, PowerRules};
pub use fleet::{Colonists, StartingShips, TaskForceRules};
pub use galaxy::GalaxyConfiguration;
pub use government::GovernmentTables;
pub use ground::GroundRules;
pub use habitability::SpeciesHabitability;
pub use homeworld::Homeworlds;
pub use interest::RateAdjustments;
pub use labour::LabourRules;
pub use leader::{EntourageLeader, LeaderRules};
pub use migration::MigrationTables;
pub use modifier_scale::ModifierScale;
pub use plans::{DevelopmentPlan, DevelopmentPlans};
pub use population::PopulationTables;
pub use race::Race;
pub use research::ResearchTables;
pub use senate::SenateRules;
pub use specials::GalacticSpecials;
pub use spies::SpyRules;
pub use star_lane::StarLaneRules;
pub use starsheet::StarSheet;
pub use start::HomeworldSelection;
pub use tech::TechTree;

/// Every rule spreadsheet, keyed by file name without extension.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RuleSet {
    /// Lower-cased stem -> sheet. A `BTreeMap` so iteration order is fixed.
    sheets: BTreeMap<String, Spreadsheet>,
}

impl RuleSet {
    /// Load every `.txt` file inside `Spreadsheets.mob`.
    pub fn from_archive<R: Read + Seek>(archive: &mut MobArchive<R>) -> Result<Self> {
        let entries: Vec<_> = archive
            .files()
            .filter(|e| e.name.to_ascii_lowercase().ends_with(".txt"))
            .cloned()
            .collect();
        let mut set = Self::default();
        for entry in entries {
            let bytes = archive.read_entry(&entry)?;
            let file_name = entry.name.rsplit(['/', '\\']).next().unwrap_or(&entry.name);
            set.insert(Spreadsheet::parse(file_name, &bytes)?);
        }
        Ok(set)
    }

    /// Open `Spreadsheets.mob` at `path` and load it.
    pub fn from_mob_file(path: impl AsRef<Path>) -> Result<Self> {
        Self::from_archive(&mut MobArchive::open(path)?)
    }

    /// Load every `.txt` file in a folder, e.g. an extracted or modded copy
    /// of the spreadsheets.
    pub fn from_dir(dir: impl AsRef<Path>) -> Result<Self> {
        let dir = dir.as_ref();
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .map_err(|e| DataError::io(dir, e))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| x.eq_ignore_ascii_case("txt"))
            })
            .collect();
        paths.sort(); // read_dir order is platform-dependent
        let mut set = Self::default();
        for path in paths {
            let bytes = std::fs::read(&path).map_err(|e| DataError::io(&path, e))?;
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            set.insert(Spreadsheet::parse(&name, &bytes)?);
        }
        Ok(set)
    }

    /// Add or replace one sheet.
    pub fn insert(&mut self, sheet: Spreadsheet) {
        self.sheets.insert(stem_key(&sheet.name), sheet);
    }

    /// Sheet by file name, with or without `.txt`, ignoring case.
    pub fn sheet(&self, name: &str) -> Option<&Spreadsheet> {
        self.sheets.get(&stem_key(name))
    }

    /// Like [`sheet`](Self::sheet) but an error if missing.
    pub fn require(&self, name: &str) -> Result<&Spreadsheet> {
        self.sheet(name)
            .ok_or_else(|| DataError::rules(name, "rule file is missing"))
    }

    /// All sheets in name order.
    pub fn sheets(&self) -> impl Iterator<Item = &Spreadsheet> {
        self.sheets.values()
    }

    pub fn len(&self) -> usize {
        self.sheets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sheets.is_empty()
    }

    /// Build every typed view.
    pub fn game_rules(&self) -> Result<GameRules> {
        let (events, power) = events::load(self)?;
        let antarans = antarans::load(self);
        let labour = labour::load(self);
        let interest = interest::load(self);
        let placement = ai_tables::load(self);
        let planet_ai = ai_tables::load_planet_values(self);
        Ok(GameRules {
            galaxy_configurations: galaxy::load(self)?,
            star_lanes: star_lane::load(self)?,
            habitability: habitability::load(self)?,
            races: race::load(self)?,
            race_picks: race::picks(self)?,
            tech: tech::load(self)?,
            research: research::load(self)?,
            modifier_scale: modifier_scale::load(self)?,
            starting_ships: fleet::load_start(self)?,
            task_forces: fleet::load_task_forces(self)?,
            colonists: fleet::load_colonists(self)?,
            military_build: fleet::load_military_build(self),
            maintenance: fleet::load_maintenance(self),
            scrap_values: fleet::load_scrap_values(self),
            leaders: leader::load(self)?,
            stars: starsheet::load(self)?,
            homeworlds: homeworld::load(self)?,
            specials: specials::load(self)?,
            planet_specials: specials::planet::load(self)?,
            start: start::load(self)?,
            population: population::load(self)?,
            migration: migration::load(self),
            dea: dea::load(self)?,
            government: government::load(self)?,
            combat: combat::load(self)?,
            ground: ground::load(self)?,
            diplomacy: diplomacy::load(self)?,
            senate: senate::load(self)?,
            spies: spies::load(self)?,
            events,
            antarans,
            labour,
            interest,
            power,
            placement,
            planet_ai,
            development_plans: plans::load(self),
            planet_pictures: PlanetPictures::load(self),
        })
    }
}

fn stem_key(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    lower
        .strip_suffix(".txt")
        .map(str::to_owned)
        .unwrap_or(lower)
}

/// The typed rules the simulation reads. Built by [`RuleSet::game_rules`].
#[derive(Debug, Clone, PartialEq)]
pub struct GameRules {
    pub galaxy_configurations: Vec<GalaxyConfiguration>,
    pub star_lanes: StarLaneRules,
    pub habitability: Vec<SpeciesHabitability>,
    pub races: Vec<Race>,
    /// What CUSTOMIZE offers each race ([`race::picks`]).
    pub race_picks: race::RacePicks,
    pub tech: TechTree,
    /// Application project settings (`Research.txt`).
    pub research: ResearchTables,
    /// Which way each modifier tag is better (`Modifiers.txt`).
    pub modifier_scale: ModifierScale,
    /// Each empire's starting ships and task forces (`StartShips.txt`).
    pub starting_ships: StartingShips,
    /// Task force sizes and which ships fit each mission.
    pub task_forces: TaskForceRules,
    /// Population colony and outpost ships land with (`MilitaryAI.txt`).
    pub colonists: Colonists,
    /// What the AI weighs when it orders ships and troops (`MilitaryAI.txt`,
    /// `unrest.txt`).
    pub military_build: fleet::MilitaryBuild,
    /// What units cost a turn ([`fleet::load_maintenance`]).
    pub maintenance: [moo3_core::Fixed; 10],
    /// What scrapped units pay back ([`fleet::load_scrap_values`]).
    pub scrap_values: [moo3_core::Fixed; 10],
    /// Entourage leaders (`LeaderPersonality.txt`).
    pub leaders: LeaderRules,
    /// Star and planet generation tables.
    pub stars: StarSheet,
    /// Starting planets.
    pub homeworlds: Homeworlds,
    /// Galaxy-wide specials (black holes, neutron stars ...).
    pub specials: GalacticSpecials,
    /// Regional and planetary specials.
    pub planet_specials: specials::planet::PlanetSpecials,
    /// How starting stars are chosen.
    pub start: HomeworldSelection,
    /// Population limits and growth.
    pub population: PopulationTables,
    /// People moving between regions and planets (`Population.txt`),
    /// when the rules have it.
    pub migration: Option<MigrationTables>,
    /// Planet economy areas.
    pub dea: DeaTables,
    /// Governments, their tax rates and the viceroy's tax adjustment.
    pub government: GovernmentTables,
    /// Space combat: weapons, warheads, fighter weapons and constants.
    pub combat: CombatRules,
    /// Ground combat: unit stats and formation sizes.
    pub ground: GroundRules,
    /// Starting relations and how they drift (`BaseRelations.txt`).
    pub diplomacy: DiplomacyRules,
    /// The Orion Senate's proposals, laws and votes (`OrionSenate.txt`).
    pub senate: SenateRules,
    /// Spies: training, skills and the dice of their missions.
    pub spies: SpyRules,
    /// Random events (`RandomEvents.txt`).
    pub events: EventRules,
    /// Antaran expeditions' lottery (`Antaran.txt`).
    pub antarans: AntaranRules,
    /// `ForcedLabor.txt`: organic labourers.
    pub labour: LabourRules,
    /// `InterestRateAdjust.txt`: the timed game's interest rate moves.
    pub interest: RateAdjustments,
    /// What counts toward an empire's power (`PowerGraph.txt`).
    pub power: PowerRules,
    /// Where the AI puts new economy areas (`AITables.txt`).
    pub placement: PlacementWeights,
    /// The pictures planets are drawn with (`terrainmaps.txt`).
    pub planet_pictures: Option<PlanetPictures>,
    /// The planet governor's values (`AIPlanet.txt`).
    pub planet_ai: PlanetAiValues,
    /// Development plans for planet classifications
    /// (`DevelopmentPlans.txt`).
    pub development_plans: DevelopmentPlans,
}

/// `-1` is the tables' "not set" marker.
pub(crate) fn opt(v: i64) -> Option<i64> {
    (v != -1).then_some(v)
}

/// Helpers shared by the typed loaders: fetch a cell and convert it,
/// producing an error that says exactly where the data is wrong.
pub(crate) struct Ctx<'a> {
    pub file: &'a str,
    pub table: &'a crate::sheet::Table,
}

impl<'a> Ctx<'a> {
    pub fn new(set: &'a RuleSet, file: &'a str, table: &str) -> Result<Self> {
        Ok(Self {
            file,
            table: set.require(file)?.require(table)?,
        })
    }

    fn bad(&self, row: &crate::sheet::Row, column: &str, what: &str, got: &str) -> DataError {
        DataError::rules(
            self.file,
            format!(
                "table {}, row {:?} (line {}), column {column}: expected {what}, got {got:?}",
                self.table.name, row.key, row.line
            ),
        )
    }

    pub fn str(&self, row: &'a crate::sheet::Row, column: &str) -> Result<&'a str> {
        Ok(self.table.require_cell(self.file, row, column)?.as_str())
    }

    /// Text cell that may be empty.
    pub fn str_or_empty(&self, row: &'a crate::sheet::Row, column: &str) -> &'a str {
        self.table
            .column(column)
            .and_then(|i| row.cell(i))
            .map_or("", |c| c.as_str())
    }

    pub fn f64(&self, row: &'a crate::sheet::Row, column: &str) -> Result<f64> {
        let c = self.table.require_cell(self.file, row, column)?;
        c.as_f64()
            .ok_or_else(|| self.bad(row, column, "a number", c.as_str()))
    }

    pub fn i64(&self, row: &'a crate::sheet::Row, column: &str) -> Result<i64> {
        let c = self.table.require_cell(self.file, row, column)?;
        c.as_i64()
            .ok_or_else(|| self.bad(row, column, "an integer", c.as_str()))
    }

    /// Fixed-length integer list such as `"150,45,25"`.
    pub fn ints<const N: usize>(
        &self,
        row: &'a crate::sheet::Row,
        column: &str,
    ) -> Result<[i64; N]> {
        let c = self.table.require_cell(self.file, row, column)?;
        c.as_i64_list()
            .and_then(|v| <[i64; N]>::try_from(v).ok())
            .ok_or_else(|| {
                self.bad(
                    row,
                    column,
                    &format!("{N} comma-separated integers"),
                    c.as_str(),
                )
            })
    }

    /// Modifier list; `None` or empty means no modifiers.
    pub fn modifiers(
        &self,
        row: &'a crate::sheet::Row,
        column: &str,
    ) -> Result<Vec<crate::modifier::Modifier>> {
        let s = self.str_or_empty(row, column);
        if s.is_empty() || s == "None" {
            return Ok(Vec::new());
        }
        crate::modifier::parse_list(s).map_err(|e| self.bad(row, column, "modifiers", &e.item))
    }
}

impl Ctx<'_> {
    /// The row heading as an integer (tables keyed by level or index).
    pub fn key_i64(&self, row: &crate::sheet::Row) -> Result<i64> {
        crate::sheet::Cell(&row.key)
            .as_i64()
            .ok_or_else(|| self.bad(row, "(row heading)", "an integer", &row.key))
    }
}

/// The pictures of a kind of climate, a table of kinds and one of files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ClimateMaps {
    /// The highest temperature index and atmosphere of each step.
    warmth: Vec<i64>,
    air: Vec<i64>,
    /// `[air][warmth]`, a column of `files`.
    kinds: Vec<Vec<String>>,
    columns: Vec<String>,
    files: Vec<Vec<String>>,
}

impl ClimateMaps {
    fn load(sheet: &Spreadsheet, maps: &str, files: &str) -> Option<ClimateMaps> {
        let (maps, files) = (sheet.table(maps)?, sheet.table(files)?);
        Some(ClimateMaps {
            warmth: maps.columns.iter().map(|c| step(c)).collect(),
            air: maps.rows.iter().map(|r| step(&r.key)).collect(),
            kinds: maps.rows.iter().map(|r| r.cells.clone()).collect(),
            columns: files.columns.clone(),
            files: files.rows.iter().map(|r| r.cells.clone()).collect(),
        })
    }

    /// The picture in row `number` of the files for a climate's kind
    /// (`0x6b0e60`).
    fn pick(&self, climate: [i64; 2], number: usize) -> Option<&str> {
        let [warmth, air] = self.cell(climate);
        let kind = self.kinds.get(air)?.get(warmth)?.trim();
        let column = self.columns.iter().position(|c| c.trim() == kind)?;
        let row = self.files.get(number % self.files.len().max(1))?;
        row.get(column).map(|s| s.trim())
    }

    /// Where a climate is in the table of kinds: for each of the two, the
    /// first step that is not below it, else the last.
    fn cell(&self, [warmth, air]: [i64; 2]) -> [usize; 2] {
        [
            climate_step(&self.warmth, warmth),
            climate_step(&self.air, air),
        ]
    }

    /// The picture a planet gets when its climate goes from `old` to `new`
    /// (`0x6b0e60`): none, so it keeps its own, when both are in one cell.
    /// `die(n)` rolls in `0..n`.
    fn roll(
        &self,
        old: [i64; 2],
        new: [i64; 2],
        die: &mut dyn FnMut(usize) -> usize,
    ) -> Option<&str> {
        // The original does not clamp an old climate past the last step, so
        // it always rolls from one. No climate is that far out.
        if self.cell(old) == self.cell(new) {
            return None;
        }
        self.pick(new, die(self.files.len()))
    }
}

fn step(s: &str) -> i64 {
    s.trim().parse().unwrap_or(i64::MAX)
}

/// Which pictures each planet has (`terrainmaps.txt`): its surface and the
/// clouds over it, each a kind by the planet's climate and one of that
/// kind's pictures.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlanetPictures {
    surface: ClimateMaps,
    clouds: Option<ClimateMaps>,
    /// `PlanetType`: its own steps, and the type (an entry of the string
    /// list `PLTYP`) by `[air][warmth]`.
    type_warmth: Vec<i64>,
    type_air: Vec<i64>,
    types: Vec<Vec<String>>,
}

impl PlanetPictures {
    pub fn load(rules: &RuleSet) -> Option<PlanetPictures> {
        let sheet = rules.sheet("terrainmaps")?;
        let types = sheet.table("PlanetType");
        Some(PlanetPictures {
            type_warmth: types
                .map_or_else(Vec::new, |t| t.columns.iter().map(|c| step(c)).collect()),
            type_air: types
                .map_or_else(Vec::new, |t| t.rows.iter().map(|r| step(&r.key)).collect()),
            types: types.map_or_else(Vec::new, |t| {
                t.rows.iter().map(|r| r.cells.clone()).collect()
            }),
            surface: ClimateMaps::load(sheet, "TerrainMaps", "TerrainFiles")?,
            clouds: ClimateMaps::load(sheet, "AtmosphereMaps", "AtmosphereFiles"),
        })
    }

    /// The surface a planet has (`kept`), whatever its climate is now
    /// (`0x48e3b0`); without one, its climate's and its number's.
    pub fn pick<'a>(
        &'a self,
        climate: [i64; 2],
        number: usize,
        kept: Option<&'a str>,
    ) -> Option<&'a str> {
        kept.or_else(|| self.surface.pick(climate, number))
    }

    /// The clouds over it in the same way, `None` when it has none (`x`).
    pub fn clouds<'a>(
        &'a self,
        climate: [i64; 2],
        number: usize,
        kept: Option<&'a str>,
    ) -> Option<&'a str> {
        let name = kept.or_else(|| self.clouds.as_ref()?.pick(climate, number))?;
        (name != "x").then_some(name)
    }

    /// The new surface and clouds of a planet whose climate goes from
    /// `old` to `new` (`0x6b0d50`), each `None` when it keeps its own.
    /// `die(n)` rolls in `0..n`, for the surface first.
    pub fn roll(
        &self,
        old: [i64; 2],
        new: [i64; 2],
        die: &mut dyn FnMut(usize) -> usize,
    ) -> [Option<&str>; 2] {
        let surface = self.surface.roll(old, new, die);
        [
            surface,
            self.clouds.as_ref().and_then(|c| c.roll(old, new, die)),
        ]
    }

    /// The type of a climate (body slot 5, `0x6b1040`), as an entry of
    /// `PLTYP`: 4 is Terra Approxima.
    pub fn planet_type(&self, warmth: i64, air: i64) -> Option<usize> {
        let row = self.types.get(climate_step(&self.type_air, air))?;
        let cell = row.get(climate_step(&self.type_warmth, warmth))?;
        cell.trim().parse().ok()
    }
}

/// The first of `steps` that is not below `v`, else the last.
fn climate_step(steps: &[i64], v: i64) -> usize {
    let found = steps.iter().position(|&s| v <= s);
    found.unwrap_or(steps.len().saturating_sub(1))
}

/// The player colours (`PlayerColors.txt`, table `PlayerColors`): red,
/// green and blue, 0 to 31 each, by row. Empty when the sheet is missing.
pub fn player_colours(rules: &RuleSet) -> Vec<[u8; 3]> {
    let Some(t) = rules
        .sheet("PlayerColors")
        .and_then(|s| s.table("PlayerColors"))
    else {
        return Vec::new();
    };
    t.rows
        .iter()
        .map(|r| {
            let c = |i: usize| {
                r.cells
                    .get(i)
                    .and_then(|v| v.trim().parse::<u8>().ok())
                    .unwrap_or(0)
            };
            [c(0), c(1), c(2)]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_planet_keeps_its_picture_until_its_climate_changes_cell() {
        let words = |w: &[&str]| w.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let maps = ClimateMaps {
            warmth: vec![32, 100],
            air: vec![120],
            kinds: vec![words(&["1", "2"])],
            columns: words(&["1", "2"]),
            files: vec![words(&["Ice1", "x"]), words(&["Ice2", "Red2"])],
        };
        let pictures = PlanetPictures {
            surface: maps.clone(),
            clouds: Some(maps),
            ..PlanetPictures::default()
        };
        assert_eq!(pictures.pick([20, 50], 2, None), Some("Ice1"));
        assert_eq!(pictures.pick([20, 50], 2, Some("Ice2")), Some("Ice2"));
        // Its own is drawn whatever the climate is now.
        assert_eq!(pictures.pick([80, 50], 1, Some("Ice2")), Some("Ice2"));
        assert_eq!(pictures.clouds([80, 50], 0, None), None);
        assert_eq!(pictures.clouds([20, 50], 0, Some("x")), None);
        assert_eq!(pictures.clouds([80, 50], 0, Some("Red2")), Some("Red2"));
        // Rolled for each, the surface first, when the cell changes.
        let mut rolls = vec![0, 1];
        let mut die = |n: usize| {
            assert_eq!(n, 2);
            rolls.pop().unwrap()
        };
        assert_eq!(pictures.roll([32, 50], [31, 9], &mut die), [None, None]);
        assert_eq!(
            pictures.roll([32, 50], [33, 50], &mut die),
            [Some("Red2"), Some("x")]
        );
        assert!(rolls.is_empty());
    }
}
