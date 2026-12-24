//! `HomeWorldDefault.txt`: the planets empires start on. How the original
//! uses it is in `docs/reverse-engineering/star-system-generation.md`
//! ("Homeworlds").

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x4116c0: Reads the default homeworld and the ground combat sheet for a new game.

use super::{Ctx, RuleSet};
use crate::error::{DataError, Result};
use crate::sheet::Row;

pub const FILE: &str = "HomeWorldDefault";

/// Which homeworld tables a species family uses (`0x410c90`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HomeworldKind {
    Standard,
    Geodic,
    Cybernetik,
    Elder,
}

impl HomeworldKind {
    pub const ALL: [HomeworldKind; 4] = [
        HomeworldKind::Standard,
        HomeworldKind::Geodic,
        HomeworldKind::Cybernetik,
        HomeworldKind::Elder,
    ];

    /// The tables for a species family (`habitability.txt` row): 2 Geodic,
    /// 3 Cybernetik, 19 Elder civilizations, the rest Standard.
    pub fn for_species(species: i64) -> HomeworldKind {
        match species {
            2 => HomeworldKind::Geodic,
            3 => HomeworldKind::Cybernetik,
            19 => HomeworldKind::Elder,
            _ => HomeworldKind::Standard,
        }
    }

    /// Its `…HomeWorldBuildings` table.
    pub fn buildings_table(self) -> &'static str {
        match self {
            HomeworldKind::Standard => "StandardHomeWorldBuildings",
            HomeworldKind::Geodic => "GeodicHomeWorldBuildings",
            HomeworldKind::Cybernetik => "CybernetikHomeWorldBuildings",
            HomeworldKind::Elder => "ElderHomeWorldBuildings",
        }
    }

    pub fn table(self) -> &'static str {
        match self {
            HomeworldKind::Standard => "StandardHomeWorlds",
            HomeworldKind::Geodic => "GeodicHomeWorlds",
            HomeworldKind::Cybernetik => "CybernetikHomeWorlds",
            HomeworldKind::Elder => "ElderHomeWorlds",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeRegion {
    pub terrain: i64,
    /// Ecosystem density, -2 (very sparse) to 2 (very dense).
    pub ecosystem: i64,
    /// Read by the original but not used when it builds the planet.
    pub fertility: i64,
    /// Starting population in this region.
    pub population: i64,
    /// Starting DEA levels.
    pub deas: [i64; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeworldTemplate {
    /// Difficulty level, 0 to 4 (the original ignores this column and uses
    /// row position; see [`Homeworlds::template`]).
    pub difficulty: i64,
    /// Planet size and number of regions.
    pub regions: Vec<HomeRegion>,
    /// `None` (`-1` or `0` in the data): use the species' gravity.
    pub gravity: Option<i64>,
    pub biodiversity: i64,
    pub minerals: i64,
    pub hab_ring: i64,
    /// Elder homeworlds only.
    pub tech: Option<(i64, i64)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeMoon {
    pub count: i64,
    pub gravity: i64,
    pub biodiversity: i64,
    pub minerals: i64,
    pub atmosphere: i64,
    /// Temperature index (compared with `Temp_factor`).
    pub temperature: i64,
    /// (terrain, ecosystem density) per region.
    pub regions: Vec<(i64, i64)>,
}

/// The buildings a homeworld starts with (`…HomeWorldBuildings`), as
/// technology ids in table order. Empty cells are left out.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HomeBuildings {
    /// `Planetary Buildings`: on the planet.
    pub planet: Vec<String>,
    /// `Region`: in every region.
    pub region: Vec<String>,
    /// In every economy area of a kind, by area code 1 to 8 (farm, mine,
    /// industry, research, government, military, recreation, spaceport) at
    /// index `code - 1`.
    pub areas: [Vec<String>; 8],
}

/// The area columns of `…HomeWorldBuildings`, by area code - 1.
const AREA_COLUMNS: [&str; 8] = [
    "FarmDEA",
    "MineDEA",
    "FactoryDEA",
    "ResearchDEA",
    "GovernmentDEA",
    "MilitaryDEA",
    "RecreationDEA",
    "Spaceport",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Homeworlds {
    /// Templates per kind, in table order.
    pub templates: Vec<(HomeworldKind, Vec<HomeworldTemplate>)>,
    /// Starting buildings per kind.
    pub buildings: Vec<(HomeworldKind, HomeBuildings)>,
    /// `StandardHomeWorldMoons`, by row position = species family.
    pub moons: Vec<HomeMoon>,
}

impl Homeworlds {
    pub fn templates(&self, kind: HomeworldKind) -> &[HomeworldTemplate] {
        self.templates
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or(&[], |(_, t)| t.as_slice())
    }

    /// The rows a difficulty level picks from, as the original slices the
    /// table: `rows / 5` rows per level, level 0 first.
    pub fn for_difficulty(&self, kind: HomeworldKind, difficulty: usize) -> &[HomeworldTemplate] {
        let all = self.templates(kind);
        let per = all.len() / 5;
        let start = (difficulty.min(4) * per).min(all.len());
        &all[start..(start + per).min(all.len())]
    }

    /// The buildings a homeworld of `kind` starts with.
    pub fn buildings(&self, kind: HomeworldKind) -> Option<&HomeBuildings> {
        self.buildings
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, b)| b)
    }

    pub fn moon(&self, species: i64) -> Option<&HomeMoon> {
        usize::try_from(species)
            .ok()
            .and_then(|i| self.moons.get(i))
    }
}

fn region(cx: &Ctx<'_>, row: &Row, n: usize) -> Result<HomeRegion> {
    let col = |s: &str| cx.i64(row, &format!("R{n}{s}"));
    Ok(HomeRegion {
        terrain: col("Terrain")?,
        ecosystem: col("EcoDensity")?,
        fertility: col("Fertility")?,
        population: col("Pop")?,
        deas: [col("DEA1")?, col("DEA2")?, col("DEA3")?],
    })
}

fn template(cx: &Ctx<'_>, row: &Row, elder: bool) -> Result<HomeworldTemplate> {
    let n = cx.i64(row, "NumRegions")?;
    let n = usize::try_from(n)
        .ok()
        .filter(|&n| (1..=12).contains(&n))
        .ok_or_else(|| {
            DataError::rules(
                cx.file,
                format!(
                    "table {}, line {}: NumRegions {n} is not 1 to 12",
                    cx.table.name, row.line
                ),
            )
        })?;
    let gravity = cx.i64(row, "Gravity")?;
    Ok(HomeworldTemplate {
        difficulty: cx.i64(row, "Difficulty")?,
        regions: (1..=n).map(|i| region(cx, row, i)).collect::<Result<_>>()?,
        gravity: (gravity >= 1).then_some(gravity),
        biodiversity: cx.i64(row, "Biodiversity")?,
        minerals: cx.i64(row, "Minerals")?,
        hab_ring: cx.i64(row, "HabRing")?,
        tech: if elder {
            Some((cx.i64(row, "MinTech")?, cx.i64(row, "MaxTech")?))
        } else {
            None
        },
    })
}

pub fn load(set: &RuleSet) -> Result<Homeworlds> {
    let templates = HomeworldKind::ALL
        .iter()
        .map(|&kind| {
            let cx = Ctx::new(set, FILE, kind.table())?;
            let elder = kind == HomeworldKind::Elder;
            let rows = cx
                .table
                .rows
                .iter()
                .map(|r| template(&cx, r, elder))
                .collect::<Result<Vec<_>>>()?;
            Ok((kind, rows))
        })
        .collect::<Result<_>>()?;
    let cx = Ctx::new(set, FILE, "StandardHomeWorldMoons")?;
    let moons = cx
        .table
        .rows
        .iter()
        .map(|r| {
            let n = cx.i64(r, "NumRegions")?.clamp(0, 12);
            let regions = (1..=n)
                .map(|i| {
                    Ok((
                        cx.i64(r, &format!("R{i}Terrain"))?,
                        cx.i64(r, &format!("R{i}EcoDensity"))?,
                    ))
                })
                .collect::<Result<_>>()?;
            Ok(HomeMoon {
                count: cx.i64(r, "NumMoons")?,
                gravity: cx.i64(r, "Gravity")?,
                biodiversity: cx.i64(r, "Biodiversity")?,
                minerals: cx.i64(r, "Minerals")?,
                atmosphere: cx.i64(r, "Atmos")?,
                temperature: cx.i64(r, "Temp")?,
                regions,
            })
        })
        .collect::<Result<_>>()?;
    let buildings = HomeworldKind::ALL
        .iter()
        .map(|&kind| {
            let cx = Ctx::new(set, FILE, kind.buildings_table())?;
            let mut b = HomeBuildings::default();
            let push = |list: &mut Vec<String>, row: &Row, column: &str| {
                let id = cx.str_or_empty(row, column).trim();
                if !id.is_empty() {
                    list.push(id.to_owned());
                }
            };
            for row in &cx.table.rows {
                push(&mut b.planet, row, "Planetary Buildings");
                push(&mut b.region, row, "Region");
                for (list, column) in b.areas.iter_mut().zip(AREA_COLUMNS) {
                    push(list, row, column);
                }
            }
            Ok((kind, b))
        })
        .collect::<Result<_>>()?;
    Ok(Homeworlds {
        templates,
        buildings,
        moons,
    })
}
