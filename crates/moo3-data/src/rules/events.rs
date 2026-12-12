//! Random events (`RandomEvents.txt`, loaded by `0x6ba4c0`) and the power
//! graph's weights (`PowerGraph.txt`, `0x6b9ed0`). See
//! `docs/reverse-engineering/random-events.md`.

use moo3_core::Fixed;

use super::diplomacy::atoi;
use super::RuleSet;
use crate::error::Result;
use crate::sheet::Table;

pub const EVENTS: &str = "RandomEvents";
pub const POWER: &str = "PowerGraph";

/// One row of the `RandomEvents` table that loaded (a row with a bad or
/// missing `Good`, `Deck`, `Duration`, `LotteryBalls` or `Class` cell is
/// left out, as the original does).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventRow {
    pub name: String,
    /// The `Sitrep` column.
    pub sitrep: String,
    /// `Good`: whether it is good luck (`+0`).
    pub good: bool,
    /// `Deck`, 0 to 2 (`+4`; never read).
    pub deck: u8,
    /// `Duration` as `NdS`: N dice (`+8`) of S sides (`+0xc`).
    pub dice: i64,
    pub sides: i64,
    /// `LotteryBalls` (`+0x10`).
    pub balls: i64,
    /// `Class`, the kind of effect, such as `EvEmpMod` (`+0x18`).
    pub class: String,
    /// `Modifiers`, with quotes and spaces taken out (`+0x20`).
    pub modifiers: String,
}

/// The events and how often they come.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EventRules {
    pub rows: Vec<EventRow>,
    /// `Frequency`: turns per event per empire, by the game's setting.
    pub frequency: Vec<i64>,
    /// `Misc` `pGraphMult` (`0x92c2a0`, 5 unless the table says).
    pub pgraph_mult: i64,
    /// `Misc` `IFPMult` (`0x92c2a4`; read, never used).
    pub ifp_mult: i64,
}

impl EventRules {
    /// `0x6bb040`: the chance of an event per empire per turn is one in
    /// this many, from the game's setting (0 to 2, 1 by default); 5 when
    /// the table has no such row.
    pub fn turns_per_event(&self, setting: u8) -> i64 {
        self.frequency
            .get(usize::from(setting))
            .copied()
            .unwrap_or(5)
    }
}

/// `PowerGraph.txt`: what each thing counts for in an empire's power.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerRules {
    /// `PowerGraphMods`: `RacePopMult`, `SpeciesPopMult`, `NonRacePopMult`,
    /// `TreasuryDiv` (`0x97ee50`).
    pub mods: [Fixed; 4],
    /// `UnitValues`, the `Own` column: hull sizes, then the ground unit
    /// types, planet shields and bases (`0x9c5f08`).
    pub units: [Fixed; 9],
}

impl Default for PowerRules {
    /// A missing cell reads as 1.
    fn default() -> Self {
        Self {
            mods: [Fixed::ONE; 4],
            units: [Fixed::ONE; 9],
        }
    }
}

fn cell(table: &Table, column: usize, row: usize) -> Option<&str> {
    table
        .rows
        .get(row)
        .and_then(|r| r.cells.get(column))
        .map(String::as_str)
        .filter(|s| !s.trim().is_empty())
}

/// `0x6e6210`: a whole number, or nothing.
fn strict(s: &str) -> Option<i64> {
    s.trim().parse().ok()
}

/// Quotes and spaces taken out (`0x6e6090`).
fn bare(s: &str) -> String {
    s.chars().filter(|&c| c != '"' && c != ' ').collect()
}

fn row(t: &Table, i: usize, col: &dyn Fn(&str) -> Option<usize>) -> Option<EventRow> {
    let get = |name: &str| col(name).and_then(|c| cell(t, c, i));
    let good = strict(get("Good")?).filter(|v| *v == 0 || *v == 1)?;
    let deck = strict(get("Deck")?).filter(|v| (0..=2).contains(v))?;
    let duration = get("Duration")?;
    let (n, s) = duration.split_once('d').unwrap_or((duration, ""));
    let balls = strict(get("LotteryBalls")?)?;
    let class = get("Class")?.trim().to_string();
    Some(EventRow {
        name: t.rows[i].key.clone(),
        sitrep: get("Sitrep").unwrap_or("").trim().to_string(),
        good: good == 1,
        deck: deck as u8,
        dice: atoi(n),
        sides: atoi(s),
        balls,
        class,
        modifiers: get("Modifiers").map(bare).unwrap_or_default(),
    })
}

/// The tables are optional: without them there are no random events.
pub fn load(set: &RuleSet) -> Result<(EventRules, PowerRules)> {
    let mut ev = EventRules {
        pgraph_mult: 5,
        ifp_mult: 5,
        ..Default::default()
    };
    if let Some(sheet) = set.sheet(EVENTS) {
        if let Some(t) = sheet.table("RandomEvents") {
            let col = |name: &str| t.columns.iter().position(|c| c.trim() == name);
            ev.rows = (0..t.rows.len()).filter_map(|i| row(t, i, &col)).collect();
        }
        if let Some(t) = sheet.table("Frequency") {
            ev.frequency = (0..t.rows.len())
                .map(|i| cell(t, 0, i).and_then(strict).unwrap_or(0))
                .collect();
        }
        if let Some(t) = sheet.table("Misc") {
            for r in &t.rows {
                let v = r.cells.first().and_then(|c| strict(c));
                match (r.key.trim(), v) {
                    ("pGraphMult", Some(v)) => ev.pgraph_mult = v,
                    ("IFPMult", Some(v)) => ev.ifp_mult = v,
                    _ => {}
                }
            }
        }
    }
    let mut power = PowerRules::default();
    if let Some(sheet) = set.sheet(POWER) {
        let fixed = |t: &Table, c: usize, r: usize| {
            cell(t, c, r)
                .and_then(|s| Fixed::parse_decimal(s.trim()))
                .unwrap_or(Fixed::ONE)
        };
        if let Some(t) = sheet.table("PowerGraphMods") {
            for (i, m) in power.mods.iter_mut().enumerate() {
                *m = fixed(t, 0, i);
            }
        }
        if let Some(t) = sheet.table("UnitValues") {
            for (i, u) in power.units.iter_mut().enumerate() {
                *u = fixed(t, 0, i);
            }
        }
    }
    Ok((ev, power))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::Spreadsheet;

    #[test]
    fn rows_that_do_not_read_are_left_out() {
        let events = "TableStart\tMisc\nColumnHeadingsStart\tData\nRowHeadingsStart\n\
            pGraphMult\t7\nTableEnd\n\
            TableStart\tFrequency\nColumnHeadingsStart\tTurns\nRowHeadingsStart\n\
            A\t20\nB\t10\nTableEnd\n\
            TableStart\tRandomEvents\n\
            ColumnHeadingsStart\tSitrep\tGood\tDeck\tDuration\tLotteryBalls\tClass\tModifiers\n\
            RowHeadingsStart\n\
            One\tOne\t1\t0\t2d6\t17\tEvEmpMod\tTTperPop *=1.1\n\
            Bad\tBad\t3\t0\t1d1\t17\tEvEmpMod\t1\n\
            Two\tTwo\t0\t0\t1d1\t5\tEvCollat\t\"60,1\"\n\
            TableEnd\n";
        let power = "TableStart\tPowerGraphMods\nColumnHeadingsStart\tMod\nRowHeadingsStart\n\
            A\t4\nB\t2\nC\t1\nD\t100\nTableEnd\n\
            TableStart\tUnitValues\nColumnHeadingsStart\tOwn\tAlly\nRowHeadingsStart\n\
            Hull\t1\t0.4\nInf\t1.5\t0\nTableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(EVENTS, events).unwrap());
        set.insert(Spreadsheet::parse_str(POWER, power).unwrap());
        let (ev, pw) = load(&set).unwrap();
        assert_eq!(ev.rows.len(), 2);
        assert_eq!(ev.rows[0].modifiers, "TTperPop*=1.1");
        assert_eq!((ev.rows[0].dice, ev.rows[0].sides), (2, 6));
        assert_eq!(ev.rows[1].modifiers, "60,1");
        assert!(!ev.rows[1].good);
        assert_eq!((ev.pgraph_mult, ev.ifp_mult), (7, 5));
        assert_eq!(ev.turns_per_event(1), 10);
        assert_eq!(ev.turns_per_event(2), 5);
        assert_eq!(pw.mods[3], Fixed::from_int(100));
        assert_eq!(pw.units[1], Fixed::from_ratio(3, 2).unwrap());
        assert_eq!(pw.units[2], Fixed::ONE);
    }
}
