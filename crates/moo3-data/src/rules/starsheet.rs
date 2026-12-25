//! `MOO3_Starsheet_EXP.txt`: the tables that drive star and planet
//! generation. How the original uses each one is in
//! `docs/reverse-engineering/star-system-generation.md`.
//!
//! Numbers with a fraction are read straight into [`Fixed`] with the
//! original's own decimal rules, so generation is bit-exact on every
//! machine.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x404030: Reads the star sheet's constants.

use std::collections::BTreeMap;

use moo3_core::Fixed;

use super::{Ctx, RuleSet};
use crate::error::{DataError, Result};
use crate::sheet::Row;

pub const FILE: &str = "MOO3_Starsheet_EXP";

/// A row of running totals: column `i` holds the total weight of every
/// column before it. See [`CumulativeRow::pick`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CumulativeRow {
    /// Column headings, in table order, without the limit column.
    pub headings: Vec<String>,
    pub totals: Vec<i64>,
    /// Rolls are drawn in `0..limit`.
    pub limit: i64,
}

impl CumulativeRow {
    /// The column a roll in `0..limit` lands on, as the original picks it:
    /// walking left from the last column, the first whose total is at most
    /// the roll. `None` if no column qualifies.
    pub fn pick(&self, roll: i64) -> Option<usize> {
        self.totals.iter().rposition(|&t| t <= roll)
    }

    /// The heading [`pick`](Self::pick) lands on.
    pub fn pick_heading(&self, roll: i64) -> Option<&str> {
        self.pick(roll).map(|i| self.headings[i].as_str())
    }
}

/// One spectral code's data across the luminosity classes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spectral {
    /// Stellar temperature in kelvin (row `Stellar Temperature: T`).
    pub temperature: i64,
    /// Absolute luminosity (solar units) per luminosity class.
    pub luminosity: BTreeMap<String, Fixed>,
    /// Solar-mass bounds per luminosity class.
    pub mass_lower: BTreeMap<String, Fixed>,
    pub mass_upper: BTreeMap<String, Fixed>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Orbit {
    pub au: Fixed,
    /// Same distance in solar radii.
    pub rsol: Fixed,
}

/// `StarNames.txt` (table `Starnames`): name lists by star class. Columns
/// are a spectral class and a luminosity class (`G V`); after the `BLANK`
/// column come the special objects (`S NS` neutron stars, `S BH` black
/// holes). Empty cells are kept, since the original draws a row number
/// and skips empty cells.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StarNames {
    pub columns: Vec<String>,
    /// `rows[r][c]`, every row as long as `columns`.
    pub rows: Vec<Vec<String>>,
}

impl StarNames {
    pub const FILE: &'static str = "StarNames";

    pub fn column(&self, heading: &str) -> Option<usize> {
        self.columns.iter().position(|c| c == heading)
    }

    pub fn load(set: &RuleSet) -> Result<StarNames> {
        let cx = Ctx::new(set, Self::FILE, "Starnames")?;
        let columns = cx.table.columns.clone();
        let rows = cx
            .table
            .rows
            .iter()
            .map(|r| {
                (0..columns.len())
                    .map(|i| r.cell(i).map_or(String::new(), |c| c.as_str().to_owned()))
                    .collect()
            })
            .collect();
        Ok(StarNames { columns, rows })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarSheet {
    /// `LuminClassProb`.
    pub luminosity_class: CumulativeRow,
    /// `Previous Class` and `Next Class` of each luminosity class.
    pub neighbour_classes: BTreeMap<String, (String, String)>,
    /// `SpectralClassFromLuminClassProbCum`, by luminosity class.
    pub spectral_class: BTreeMap<String, CumulativeRow>,
    /// `SpectralSubclassProbCum`, by spectral class.
    pub subclass: BTreeMap<String, CumulativeRow>,
    /// By spectral code such as `G2`.
    pub spectral: BTreeMap<String, Spectral>,
    /// `NumPlanetProb`.
    pub planet_count: CumulativeRow,
    /// `OrbitRadius`, orbit 1 first.
    pub orbits: Vec<Orbit>,
    /// `PlanetSizeProbCum`: (star mass heading, row), lightest first.
    pub planet_size: Vec<(Fixed, CumulativeRow)>,
    /// `PlanetMineralRichness`, by row position (star age in billions of
    /// years).
    pub mineral_richness: Vec<CumulativeRow>,
    /// `PlanetBioDiversity`, same layout.
    pub biodiversity: Vec<CumulativeRow>,
    /// `PlanetAtmosFactor`: row `size - 1`, 13 columns.
    pub atmosphere_factor: Vec<Vec<i64>>,
    /// `PlanetAlbedoProb`; headings are the albedo values.
    pub albedo: CumulativeRow,
    /// Albedo values parsed from [`albedo`](Self::albedo)'s headings.
    pub albedo_values: Vec<Fixed>,
    /// `PlanetGreenhouseFactor`, by row position (`atmosphere / 10 - 1`).
    pub greenhouse: Vec<i64>,
    /// `MoonSizeProbCum`, by planet size; headings are the moon's size
    /// relative to the planet. Rolls are in `0..1000`.
    pub moon_size: BTreeMap<i64, CumulativeRow>,
    /// `MoonSlots`, by relative size.
    pub moon_slots: BTreeMap<i64, i64>,
    /// `PlanetEcosystemDensity`: `(density, weight per biodiversity 0..=4)`,
    /// densest first (+2 very dense to -2 very sparse).
    pub ecosystem_density: Vec<(i8, Vec<i64>)>,
    /// `Constants`.
    pub k_sb: Fixed,
    pub k_ir: Fixed,
    pub region_divisor: i64,
    /// `StarNames.txt`; empty when the file is missing.
    pub names: StarNames,
}

impl StarSheet {
    /// The `PlanetSizeProbCum` row the original uses for a star of this
    /// mass: the heaviest heading below the mass. `None` if the mass is not
    /// above any heading.
    pub fn planet_size_row(&self, mass: Fixed) -> Option<&CumulativeRow> {
        self.planet_size
            .iter()
            .rev()
            .find(|(m, _)| mass > *m)
            .map(|(_, r)| r)
    }
}

fn bad(cx: &Ctx<'_>, what: String) -> DataError {
    DataError::rules(cx.file, format!("table {}: {what}", cx.table.name))
}

fn fixed(cx: &Ctx<'_>, row: &Row, i: usize) -> Result<Fixed> {
    let s = row.cell(i).map_or("", |c| c.as_str());
    Fixed::parse_decimal(s).ok_or_else(|| {
        bad(
            cx,
            format!(
                "row {:?} (line {}), column {}: expected a number, got {s:?}",
                row.key,
                row.line,
                i + 1
            ),
        )
    })
}

fn int(cx: &Ctx<'_>, row: &Row, i: usize) -> Result<i64> {
    let s = row.cell(i).map_or("", |c| c.as_str());
    s.parse().map_err(|_| {
        bad(
            cx,
            format!(
                "row {:?} (line {}), column {}: expected an integer, got {s:?}",
                row.key,
                row.line,
                i + 1
            ),
        )
    })
}

fn column(cx: &Ctx<'_>, heading: &str) -> Result<usize> {
    cx.table
        .column(heading)
        .ok_or_else(|| bad(cx, format!("no column {heading:?}")))
}

fn row<'a>(cx: &Ctx<'a>, key: &str) -> Result<&'a Row> {
    cx.table
        .row(key)
        .ok_or_else(|| bad(cx, format!("no row {key:?}")))
}

/// A cumulative row whose limit is the column `limit` (or a fixed limit
/// when `limit` is `None`, for tables without one).
fn cumulative(
    cx: &Ctx<'_>,
    row: &Row,
    limit: Option<&str>,
    fixed_limit: i64,
) -> Result<CumulativeRow> {
    let end = match limit {
        Some(h) => column(cx, h)?,
        None => cx.table.columns.len(),
    };
    let totals = (0..end)
        .map(|i| int(cx, row, i))
        .collect::<Result<Vec<_>>>()?;
    let limit = match limit {
        Some(_) => int(cx, row, end)?,
        None => fixed_limit,
    };
    Ok(CumulativeRow {
        headings: cx.table.columns[..end].to_vec(),
        totals,
        limit,
    })
}

fn table<'a>(set: &'a RuleSet, name: &str) -> Result<Ctx<'a>> {
    Ctx::new(set, FILE, name)
}

/// A table whose rows are spectral or luminosity classes and whose columns
/// are spectral codes: returns `code -> class -> value`.
fn by_code(cx: &Ctx<'_>, skip_rows: &[&str]) -> Result<BTreeMap<String, BTreeMap<String, Fixed>>> {
    let mut out: BTreeMap<String, BTreeMap<String, Fixed>> = BTreeMap::new();
    for r in cx
        .table
        .rows
        .iter()
        .filter(|r| !skip_rows.contains(&r.key.as_str()))
    {
        for (i, code) in cx.table.columns.iter().enumerate() {
            // Blank cells are combinations the table does not cover.
            if r.cell(i).is_none() {
                continue;
            }
            out.entry(code.clone())
                .or_default()
                .insert(r.key.clone(), fixed(cx, r, i)?);
        }
    }
    Ok(out)
}

const TEMPERATURE_ROW: &str = "Stellar Temperature: T";
const LOG_TEMPERATURE_ROW: &str = "Log(T)";

pub fn load(set: &RuleSet) -> Result<StarSheet> {
    // Luminosity class and its neighbours.
    let cx = table(set, "LuminClassProb")?;
    let luminosity_class = cumulative(&cx, row(&cx, "Cumulative Probability")?, Some("Limit"), 0)?;
    let prev = row(&cx, "Previous Class")?;
    let next = row(&cx, "Next Class")?;
    let neighbour_classes = luminosity_class
        .headings
        .iter()
        .enumerate()
        .map(|(i, class)| {
            let p = prev.cell(i).map_or("", |c| c.as_str()).to_owned();
            let n = next.cell(i).map_or("", |c| c.as_str()).to_owned();
            (class.clone(), (p, n))
        })
        .collect();

    let cx = table(set, "SpectralClassFromLuminClassProbCum")?;
    let spectral_class = cx
        .table
        .rows
        .iter()
        .map(|r| Ok((r.key.clone(), cumulative(&cx, r, Some("Cum. Prob."), 0)?)))
        .collect::<Result<_>>()?;

    let cx = table(set, "SpectralSubclassProbCum")?;
    let subclass = cx
        .table
        .rows
        .iter()
        .map(|r| Ok((r.key.clone(), cumulative(&cx, r, Some("Limit"), 0)?)))
        .collect::<Result<_>>()?;

    // Per spectral code: temperature, luminosity and mass bounds.
    let cx = table(set, "AbsLuminFromLuminClassAndSpectralClass")?;
    let temps = row(&cx, TEMPERATURE_ROW)?;
    let mut lum = by_code(&cx, &[TEMPERATURE_ROW, LOG_TEMPERATURE_ROW])?;
    let temps: Vec<(String, i64)> = cx
        .table
        .columns
        .iter()
        .enumerate()
        .map(|(i, code)| Ok((code.clone(), int(&cx, temps, i)?)))
        .collect::<Result<_>>()?;
    let mut lower = by_code(
        &table(set, "SolarMassFromLuminSpecClassLowerBound")?,
        &[TEMPERATURE_ROW, LOG_TEMPERATURE_ROW],
    )?;
    let mut upper = by_code(
        &table(set, "SolarMassFromLuminSpecClassUpperBound")?,
        &[TEMPERATURE_ROW, LOG_TEMPERATURE_ROW],
    )?;
    let spectral = temps
        .into_iter()
        .map(|(code, temperature)| {
            let s = Spectral {
                temperature,
                luminosity: lum.remove(&code).unwrap_or_default(),
                mass_lower: lower.remove(&code).unwrap_or_default(),
                mass_upper: upper.remove(&code).unwrap_or_default(),
            };
            (code, s)
        })
        .collect();

    let cx = table(set, "NumPlanetProb")?;
    let planet_count = cumulative(&cx, row(&cx, "Cumulative Probability")?, Some("Limit"), 0)?;

    let cx = table(set, "OrbitRadius")?;
    let (au, rsol) = (column(&cx, "AU")?, column(&cx, "Rsol")?);
    let orbits = cx
        .table
        .rows
        .iter()
        .map(|r| {
            Ok(Orbit {
                au: fixed(&cx, r, au)?,
                rsol: fixed(&cx, r, rsol)?,
            })
        })
        .collect::<Result<_>>()?;

    let cx = table(set, "PlanetSizeProbCum")?;
    let planet_size = cx
        .table
        .rows
        .iter()
        .map(|r| {
            let mass = Fixed::parse_decimal(&r.key)
                .ok_or_else(|| bad(&cx, format!("row heading {:?} is not a mass", r.key)))?;
            Ok((mass, cumulative(&cx, r, Some("Cum. Prob."), 0)?))
        })
        .collect::<Result<_>>()?;

    let by_position = |name: &str| -> Result<Vec<CumulativeRow>> {
        let cx = table(set, name)?;
        cx.table
            .rows
            .iter()
            .map(|r| cumulative(&cx, r, Some("Limit"), 0))
            .collect()
    };
    let mineral_richness = by_position("PlanetMineralRichness")?;
    let biodiversity = by_position("PlanetBioDiversity")?;

    let cx = table(set, "PlanetAtmosFactor")?;
    let atmosphere_factor = cx
        .table
        .rows
        .iter()
        .map(|r| {
            (0..cx.table.columns.len())
                .map(|i| int(&cx, r, i))
                .collect()
        })
        .collect::<Result<_>>()?;

    let cx = table(set, "PlanetAlbedoProb")?;
    let albedo = cumulative(&cx, row(&cx, "Cumulative Probability")?, Some("Limit"), 0)?;
    let albedo_values = albedo
        .headings
        .iter()
        .map(|h| {
            Fixed::parse_decimal(h)
                .ok_or_else(|| bad(&cx, format!("heading {h:?} is not an albedo")))
        })
        .collect::<Result<_>>()?;

    let cx = table(set, "PlanetGreenhouseFactor")?;
    let greenhouse = cx
        .table
        .rows
        .iter()
        .map(|r| int(&cx, r, 0))
        .collect::<Result<_>>()?;

    let cx = table(set, "MoonSizeProbCum")?;
    let moon_size = cx
        .table
        .rows
        .iter()
        .map(|r| Ok((cx.key_i64(r)?, cumulative(&cx, r, None, 1000)?)))
        .collect::<Result<_>>()?;
    let cx = table(set, "MoonSlots")?;
    let moon_slots = cx
        .table
        .rows
        .iter()
        .map(|r| Ok((cx.key_i64(r)?, int(&cx, r, 0)?)))
        .collect::<Result<_>>()?;

    let cx = table(set, "PlanetEcosystemDensity")?;
    let ecosystem_density = ["very dense", "dense", "average", "sparse", "very sparse"]
        .iter()
        .zip([2i8, 1, 0, -1, -2])
        .map(|(key, density)| {
            let r = row(&cx, key)?;
            let w = (0..cx.table.columns.len())
                .map(|i| int(&cx, r, i))
                .collect::<Result<_>>()?;
            Ok((density, w))
        })
        .collect::<Result<_>>()?;

    let cx = table(set, "Constants")?;
    let k_sb = fixed(&cx, row(&cx, "k_SB")?, 0)?;
    let k_ir = fixed(&cx, row(&cx, "k_IR")?, 0)?;
    let region_divisor = int(&cx, row(&cx, "Region_Divisor")?, 0)?;

    Ok(StarSheet {
        luminosity_class,
        neighbour_classes,
        spectral_class,
        subclass,
        spectral,
        planet_count,
        orbits,
        planet_size,
        mineral_richness,
        biodiversity,
        atmosphere_factor,
        albedo,
        albedo_values,
        greenhouse,
        moon_size,
        moon_slots,
        ecosystem_density,
        k_sb,
        k_ir,
        region_divisor,
        names: StarNames::load(set).unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cumulative_pick_matches_the_original() {
        // LuminClassProb: Ia+ 0, Ia 0, Ib 2, ... V 36, VI 81 (limit 81).
        let r = CumulativeRow {
            headings: ["Ia+", "Ia", "Ib", "II", "III", "IV", "V", "VI"]
                .map(String::from)
                .to_vec(),
            totals: vec![0, 0, 2, 6, 13, 23, 36, 81],
            limit: 81,
        };
        assert_eq!(r.pick_heading(0), Some("Ia"));
        assert_eq!(r.pick_heading(1), Some("Ia"));
        assert_eq!(r.pick_heading(2), Some("Ib"));
        assert_eq!(r.pick_heading(36), Some("V"));
        assert_eq!(r.pick_heading(80), Some("V"));
        // Every roll lands somewhere and Ia+ and VI never come up.
        for roll in 0..r.limit {
            let h = r.pick_heading(roll).unwrap();
            assert!(h != "Ia+" && h != "VI");
        }
        let none = CumulativeRow {
            headings: vec!["a".into()],
            totals: vec![5],
            limit: 10,
        };
        assert_eq!(none.pick(4), None);
    }
}
