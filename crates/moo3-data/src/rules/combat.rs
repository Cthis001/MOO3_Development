//! Space combat rules: ship weapons (`WeaponsTable.txt`), missile warheads
//! (`MissileInfo.txt`), fighter weapons (`fighterweapons.txt`) and the
//! combat constants (`SpaceCombat.txt`).
//!
//! The three weapon tables share twelve stat columns, read by one loader
//! in the original (`0x5a73c0`); see
//! `docs/reverse-engineering/combat-and-columns.md`. Times in
//! `SpaceCombat` are in microseconds of combat time; weapon fire delays
//! are in seconds. All files are optional: without them there is no
//! space combat data.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x4ae450: Reads the weapon, warhead and fighter sheets.

use super::{Ctx, RuleSet};
use crate::error::Result;

pub const WEAPONS_FILE: &str = "WeaponsTable";
pub const MISSILES_FILE: &str = "MissileInfo";
pub const FIGHTER_FILE: &str = "fighterweapons";
pub const COMBAT_FILE: &str = "SpaceCombat";

/// The stats every weapon, warhead and fighter weapon has.
#[derive(Debug, Clone, PartialEq)]
pub struct WeaponStats {
    pub name: String,
    /// Seconds between shots (`FireDlay`).
    pub fire_delay: f64,
    /// Shots each time it fires (`Multfire`).
    pub multifire: f64,
    /// Damage up to `damage_falloff_start`, falling to `far_damage` at
    /// `damage_falloff_end` (`NearDamg`, `FarDamag`, `DmgDisSt`,
    /// `DmgDisEn`).
    pub near_damage: f64,
    pub far_damage: f64,
    pub damage_falloff_start: f64,
    pub damage_falloff_end: f64,
    /// `DmgDelta`: near minus far damage in most rows.
    pub damage_delta: f64,
    /// Chance to hit up to `accuracy_falloff_start`, falling off to
    /// `accuracy_falloff_end` (`MaxAccry`, `AccDisSt`, `AccDisEn`).
    pub max_accuracy: f64,
    pub accuracy_falloff_start: f64,
    pub accuracy_falloff_end: f64,
    /// `SystCost` and `UniSpace`.
    pub cost: f64,
    pub space: f64,
    /// Fraction of the damage that counts against shields (`ShldPen`).
    pub shield_penetration: f64,
    /// `ArmrPier`.
    pub armor_piercing: f64,
}

/// A ship weapon: the stats and where it sits in the tech tree.
#[derive(Debug, Clone, PartialEq)]
pub struct ShipWeapon {
    pub stats: WeaponStats,
    /// `Beam`, `Plasma`, `Particle` or `Mass`.
    pub kind: String,
    /// Tech level it comes with.
    pub level: i64,
    /// Its index (`Weapon#`).
    pub index: i64,
    pub size_fudge: f64,
    /// How its shots look and sound in a battle (`Visual`): an `ID` of
    /// the `SCD_Effects` tables ([`super::effects`]).
    pub visual: i64,
}

/// A missile warhead.
#[derive(Debug, Clone, PartialEq)]
pub struct Warhead {
    pub stats: WeaponStats,
    pub size_mod: f64,
}

/// A fighter weapon, with the columns only fighters have.
#[derive(Debug, Clone, PartialEq)]
pub struct FighterWeapon {
    pub stats: WeaponStats,
    pub max_shrink: f64,
    pub min_factor: f64,
    pub min_size: f64,
    pub shield_damage: f64,
    pub hull_damage_mod: f64,
    pub damage_capacity: f64,
    pub fragility: f64,
    /// How its shots look ([`ShipWeapon::visual`]).
    pub visual: i64,
}

/// A row with a minimum and an optional maximum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub min: f64,
    pub max: Option<f64>,
}

/// `SpaceCombat.txt`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CombatConstants {
    /// `Snapshots`: microseconds a combat snapshot lasts.
    pub snapshot_length: f64,
    /// `Shields`: microseconds for a shield to recharge its rate.
    pub shield_recharge_time: f64,
    /// Fraction of strength at which a collapsed shield comes back on.
    pub shield_turns_back_on: f64,
    /// Fraction of damage beyond the shield that hits its generator.
    pub excess_to_generator: f64,
    /// `Maneuver`: armor save chance against rear hits, and accuracy
    /// against masked and flanking fire.
    pub rear_armor_block: f64,
    pub masking_accuracy: f64,
    pub flanking_accuracy: f64,
    /// `Base Suppression Modifiers`: by effect (`Accuracy`, `Sensor
    /// Radius`, `Speed`), the modifier at each level from unengaged to
    /// stunned.
    pub suppression: Vec<(String, [f64; 4])>,
    /// `Crew Quality Modifiers`, from Recruit to Elite.
    pub crew_quality: Vec<(String, f64)>,
    /// `Base Delays` (think, tracking), in microseconds.
    pub delays: Vec<(String, Range)>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CombatRules {
    pub weapons: Vec<ShipWeapon>,
    pub warheads: Vec<Warhead>,
    pub fighter_weapons: Vec<FighterWeapon>,
    pub constants: CombatConstants,
}

fn stats(cx: &Ctx<'_>, row: &crate::sheet::Row) -> Result<WeaponStats> {
    Ok(WeaponStats {
        name: row.key.trim().to_owned(),
        fire_delay: cx.f64(row, "FireDlay")?,
        multifire: cx.f64(row, "Multfire")?,
        near_damage: cx.f64(row, "NearDamg")?,
        far_damage: cx.f64(row, "FarDamag")?,
        damage_falloff_start: cx.f64(row, "DmgDisSt")?,
        damage_falloff_end: cx.f64(row, "DmgDisEn")?,
        damage_delta: cx.f64(row, "DmgDelta")?,
        max_accuracy: cx.f64(row, "MaxAccry")?,
        accuracy_falloff_start: cx.f64(row, "AccDisSt")?,
        accuracy_falloff_end: cx.f64(row, "AccDisEn")?,
        cost: cx.f64(row, "SystCost")?,
        space: cx.f64(row, "UniSpace")?,
        shield_penetration: cx.f64(row, "ShldPen")?,
        armor_piercing: cx.f64(row, "ArmrPier")?,
    })
}

/// A table's rows, or none if the file is missing.
fn rows<'a, T>(
    set: &'a RuleSet,
    file: &'a str,
    table: &str,
    each: impl Fn(&Ctx<'a>, &'a crate::sheet::Row) -> Result<T>,
) -> Result<Vec<T>> {
    if set.sheet(file).is_none() {
        return Ok(Vec::new());
    }
    let cx = Ctx::new(set, file, table)?;
    cx.table.rows.iter().map(|row| each(&cx, row)).collect()
}

fn value(set: &RuleSet, table: &str, row: &str) -> Result<f64> {
    let cx = Ctx::new(set, COMBAT_FILE, table)?;
    let r = cx.table.row(row).ok_or_else(|| {
        crate::error::DataError::rules(COMBAT_FILE, format!("table {table}: no row {row:?}"))
    })?;
    cx.f64(r, "value")
}

fn constants(set: &RuleSet) -> Result<CombatConstants> {
    if set.sheet(COMBAT_FILE).is_none() {
        return Ok(CombatConstants::default());
    }
    let suppression = {
        let cx = Ctx::new(set, COMBAT_FILE, "Base Suppression Modifiers")?;
        let levels = ["Unengaged", "Lightly Engaged", "Under Fire", "Stunned"];
        cx.table
            .rows
            .iter()
            .map(|row| {
                let mut v = [0.0; 4];
                for (slot, level) in v.iter_mut().zip(levels) {
                    *slot = cx.f64(row, level)?;
                }
                Ok((row.key.trim().to_owned(), v))
            })
            .collect::<Result<_>>()?
    };
    let crew_quality = {
        let cx = Ctx::new(set, COMBAT_FILE, "Crew Quality Modifiers")?;
        cx.table
            .rows
            .iter()
            .map(|row| Ok((row.key.trim().to_owned(), cx.f64(row, "value")?)))
            .collect::<Result<_>>()?
    };
    let delays = {
        let cx = Ctx::new(set, COMBAT_FILE, "Base Delays")?;
        let max_col = cx.table.column("maximum");
        cx.table
            .rows
            .iter()
            .map(|row| {
                let max = max_col.and_then(|c| row.cell(c)).and_then(|c| c.as_f64());
                Ok((
                    row.key.trim().to_owned(),
                    Range {
                        min: cx.f64(row, "minimum")?,
                        max,
                    },
                ))
            })
            .collect::<Result<_>>()?
    };
    Ok(CombatConstants {
        snapshot_length: value(set, "Snapshots", "Snapshot Length")?,
        shield_recharge_time: value(
            set,
            "Shields",
            "Time for shield to recharge specified amount",
        )?,
        shield_turns_back_on: value(set, "Shields", "% Strength Shield Turns Back On")?,
        excess_to_generator: value(
            set,
            "Shields",
            "% Of Excess Shield Dam Applied To Generator",
        )?,
        rear_armor_block: value(
            set,
            "Maneuver",
            "Modification to Chance Armor Blocks Rear Hit",
        )?,
        masking_accuracy: value(
            set,
            "Maneuver",
            "Modification to Accuracy from Masking Fires",
        )?,
        flanking_accuracy: value(
            set,
            "Maneuver",
            "Modification to Accuracy from Flanking Fires",
        )?,
        suppression,
        crew_quality,
        delays,
    })
}

pub fn load(set: &RuleSet) -> Result<CombatRules> {
    Ok(CombatRules {
        weapons: rows(set, WEAPONS_FILE, "Weapon Basic Information", |cx, row| {
            Ok(ShipWeapon {
                stats: stats(cx, row)?,
                kind: cx.str_or_empty(row, "Type").trim().to_owned(),
                level: cx.i64(row, "Level")?,
                index: cx.i64(row, "Weapon#")?,
                size_fudge: cx.f64(row, "SizeFudge")?,
                visual: cx.i64(row, "Visual")?,
            })
        })?,
        warheads: rows(set, MISSILES_FILE, "Warheads", |cx, row| {
            Ok(Warhead {
                stats: stats(cx, row)?,
                size_mod: cx.f64(row, "SizeMod")?,
            })
        })?,
        fighter_weapons: rows(set, FIGHTER_FILE, "Weapons", |cx, row| {
            Ok(FighterWeapon {
                stats: stats(cx, row)?,
                max_shrink: cx.f64(row, "MaxShrnk")?,
                min_factor: cx.f64(row, "MinFactr")?,
                min_size: cx.f64(row, "MinimSiz")?,
                shield_damage: cx.f64(row, "ShieldDmg")?,
                hull_damage_mod: cx.f64(row, "HullDMod")?,
                damage_capacity: cx.f64(row, "DamagCap")?,
                fragility: cx.f64(row, "Fragilty")?,
                visual: cx.i64(row, "Visual").unwrap_or(0),
            })
        })?,
        constants: constants(set)?,
    })
}
