//! The spy tables: `SpyBuilding.txt` (training time and cost, how many
//! recruits can train at once, upkeep), `SpySkills.txt` (which skills a
//! new spy can draw), `SpyMissionDieRolls.txt` and `SpyMissionDieMods.txt`
//! (the dice of every step of a spy's life), the names in
//! `SpyNames.txt`, the missions a spy carries out (`SpyMissions.txt`) and
//! the scandals that follow them (`SpyScandals.txt`). The original loads
//! them in `0x6d08a0`, `0x6d1ba0`, `0x6d0d00`, `0x6d1ac0`, `0x6ced70` and
//! `0x6d14d0`, by position; see
//! `docs/reverse-engineering/spies.md`.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x6d28a0: The last of the spy tables' readers.

use moo3_core::Fixed;

use super::diplomacy::{all_digits, atoi};
use super::RuleSet;
use crate::error::Result;
use crate::sheet::Table;

pub const BUILDING: &str = "SpyBuilding";
pub const SKILLS_FILE: &str = "SpySkills";
pub const ROLLS: &str = "SpyMissionDieRolls";
pub const MODS: &str = "SpyMissionDieMods";
pub const NAMES: &str = "SpyNames";
pub const MISSIONS: &str = "SpyMissions";
pub const SCANDALS: &str = "SpyScandals";

/// Skills a spy can have (`SpySkills` columns), Cipher (0) to Torture (16).
pub const SKILLS: usize = 17;
/// Circles a spy trains in: none (0), then Military to Scientific (1-6).
pub const CIRCLES: usize = 7;
/// The die rows, in the order of [`row`].
pub const ROWS: usize = 12;
/// Upkeep multipliers: on the bench, then in the field at risk none,
/// low, average and high.
pub const STATUSES: usize = 5;

/// The `SpyDieRolls` rows.
pub mod row {
    pub const INSERTION: usize = 0;
    pub const PAPERS: usize = 1;
    pub const FINGERED: usize = 2;
    pub const EVASION: usize = 3;
    pub const CAPTURED: usize = 4;
    pub const SQUEEZED: usize = 5;
    pub const IMPRISONED: usize = 6;
    pub const ESCAPE: usize = 7;
    pub const MISSION: usize = 8;
    pub const EXTRACTION: usize = 9;
    pub const SECRET_POLICE: usize = 10;
    pub const SCANDAL: usize = 11;
}

/// The `MiscMissionRollMods` columns the dice read.
pub mod misc {
    /// Times the spy's cloak.
    pub const CLOAK: usize = 0;
    /// Times the target's oppression, for Unique and Hive governments.
    pub const UNIQUE_HIVE: usize = 1;
    /// For Despotism, Corporate and Unification.
    pub const DESPOTIC: usize = 2;
    /// For every other government.
    pub const OTHER: usize = 3;
    /// Times how fingered the spy is.
    pub const FINGERED: usize = 8;
    /// Times the owner's operation points.
    pub const OPERATIONS: usize = 9;
    /// Times the spy's dagger.
    pub const DAGGER: usize = 10;
}

/// One `BluntInstruments` row of `SpyMissions` (`0x38` bytes,
/// `0x6ce8f0`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MissionRow {
    /// `SpyMissionID` (`+0`, an eight-character tag).
    pub id: String,
    /// `Circle` (`+8`): Military 1, Political 2, Economic 3, Social 4,
    /// Diplomatic 5, Science 6; 0 for anything else.
    pub circle: u8,
    /// `Type` (`+0xc`): 0 for black operations, 1 for blue.
    pub ops: u8,
    /// `LotteryBalls` (`+0x10`).
    pub balls: i64,
    /// `CoverUpRating` and `ScandalFactor` (`+0x14`, `+0x18`).
    pub cover_up: i64,
    pub scandal: i64,
    /// `DaggerUsage` (`+0x1c`): 0 reads `modifiers` as it is, 1 times
    /// the spy's dagger, 2 times a roll of one to the dagger.
    pub dagger: i64,
    /// `SourceSitRepID1` and `TargetSitRepID1` (`+0x20`, `+0x24`): the
    /// reports to the spy's owner and to its target.
    pub source: String,
    pub target: String,
    /// `EventClassID` (`+0x2c`): the effect, as a random event's class.
    pub class: String,
    /// `NumTurn` (`+0x30`, a byte): the turns it acts.
    pub turns: u8,
    /// `Modifiers` (`+0x34`): what the effect reads.
    pub modifiers: String,
}

/// One `SpyDieRolls` row: the die, and the highest roll of each outcome.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DieRow {
    pub size: i64,
    pub outcomes: Vec<i64>,
}

impl DieRow {
    /// `0x6d26c0`: the first outcome whose highest roll is at least `v`;
    /// `None` (the original's 255) above them all.
    pub fn outcome(&self, v: i64) -> Option<usize> {
        self.outcomes.iter().position(|&t| v <= t)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpyRules {
    /// `SpyTimeCost`: turns and AU to train any spy.
    pub time: i64,
    pub cost: i64,
    /// `SpyTimeCostbySpecialty1`: what each circle adds, by circle.
    pub circle_time: [i64; CIRCLES],
    pub circle_cost: [i64; CIRCLES],
    /// The dearest and the cheapest spy to train (`+0x44`, `+0x48`): the
    /// cost plus the dearest or cheapest circle's (`0x6d08a0`, from 0 and
    /// from the largest 32-bit number).
    pub most_cost: i64,
    pub least_cost: i64,
    /// `MaxSpiesPerBurner`: recruits training at once, before `SpyTotal`.
    pub max_training: i64,
    /// `SpyDefaults`: a new spy's loyalty.
    pub loyalty: i64,
    /// `SpyDefaults`: spies on the bench that count as one point of
    /// oppression against enemy spies (0 is read as 1).
    pub reserve_per_oppression: i64,
    /// `SpyCostByStatus`: upkeep as a share of the spy's cost.
    pub upkeep: [Fixed; STATUSES],
    /// `SpySkillAssignmentByMission`: every spy's lottery balls per skill.
    pub skill_balls: [i64; SKILLS],
    /// `SpySkillAssignmentByCircle`: the balls a circle adds, by skill
    /// then circle (circle 0 adds none).
    pub circle_balls: [[i64; CIRCLES]; SKILLS],
    /// `SpyDieRolls`, by [`row`].
    pub dice: Vec<DieRow>,
    /// `SpySavingRolls`: the die, then what Old School, Charming and
    /// Seductive add.
    pub saving_die: i64,
    pub saving: [i64; 3],
    /// `SpyMissionRollMods`: what each skill adds to each roll.
    pub skill_mods: [[i64; ROWS]; SKILLS],
    /// `MiscMissionRollMods` by column then row, read as the original reads
    /// whole numbers: `-1.5` is -15 ([`all_digits`]).
    pub misc: Vec<[i64; ROWS]>,
    /// The same with the fractions cut, as games until protocol 127 had it.
    pub misc_cut: Vec<[i64; ROWS]>,
    /// The same as written, for games of version 1.3: `-1.5` is -1.5.
    pub misc_exact: Vec<[Fixed; ROWS]>,
    /// `SpyPanicMods`: oppression multipliers for the three groups of
    /// governments, then the luck and the loyalty the roll is taken from.
    pub panic: [Fixed; 5],
    /// `OperativeNames`: how many names there are.
    pub names: i64,
    /// The names, in order: the sheet's own column, which differs from the
    /// strings file on 18 rows.
    pub name_texts: Vec<String>,
    /// `ActivityOpportunityMods`: Normal, Restricted, Very Restricted
    /// and Nil, which scale a mission's balls.
    pub activity: [Fixed; 4],
    /// `BluntInstruments`, in order.
    pub missions: Vec<MissionRow>,
    /// `Scandal Attribution Press Mods` (`+0x5dc`): what the owner's press
    /// freedom adds to the attribution roll, Free to Banned.
    pub attribution_press: [i64; PRESS],
    /// `SpyScandals.txt`.
    pub scandals: Scandals,
    /// `CompCivSpyMod` (`+0x108`, two rows of 25 whole numbers): what a
    /// leader's type (columns 0 to 8) and nature (columns 9 to 16) add to
    /// the offensive (row 0) or defensive (row 1) spy edge.
    pub leader_mods: [Vec<i64>; 2],
}

impl SpyRules {
    /// `0x6d2390` and `0x6d23c0`: a leader's type and nature in the
    /// offensive (0) or defensive (1) row; a type past 8 or a nature past
    /// 7 counts 0.
    pub fn leader_mod(&self, row: usize, kind: u8, nature: u8) -> i64 {
        let at = |col: usize| self.leader_mods[row].get(col).copied().unwrap_or(0);
        let k = if kind > 8 { 0 } else { at(usize::from(kind)) };
        let n = if nature > 7 {
            0
        } else {
            at(9 + usize::from(nature))
        };
        k + n
    }
}

/// Press freedom levels (empire `+0x20c`): Free (0) to Banned (5).
pub const PRESS: usize = 6;
/// Fallout levels: Slight (0) to Major (4).
pub const LEVELS: usize = 5;
/// `Attribution Lottery` rows: Dead to Rights (0) to Blame Shifted (5).
pub const CERTAINTIES: usize = 6;

/// One `Political Fallout` row (`+0x4e0` on).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Fallout {
    /// `Max Die Roll`: the highest total of this level.
    pub max: i64,
    /// `Faction Die Size` and `Faction Mod` (a byte and a word).
    pub faction_die: i64,
    pub faction_mod: i64,
    /// `Unrest Die Size` and `Unrest Mod` (a byte and a word).
    pub unrest_die: i64,
    pub unrest_mod: i64,
}

/// One `Diplomatic Fallout` row (`+0x530` on, by column).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DiplomaticFallout {
    pub casus_belli_die: i64,
    pub casus_belli_dice: i64,
    pub relation_die: i64,
    pub relation_dice: i64,
    /// `Offended Core Reaction`.
    pub core: i64,
}

/// `SpyScandals.txt` (`0x6d14d0`). A table with the wrong number of rows
/// or too few columns is left empty.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scandals {
    /// `Cover Up Formula` (`+0x4a0`): the internal security ability
    /// multiplier, the government offices ability divider, the big leader
    /// ability divider, the double agent adder and the total multiplier.
    pub cover_up: [Fixed; 5],
    /// `Cover Up By Press Freedom` (`+0x4c8`), Free to Banned.
    pub press: [i64; PRESS],
    /// `Political Fallout`'s `DieSize` row (a byte, `+0x4e0`).
    pub die: i64,
    /// The levels' rows of `Political Fallout`.
    pub fallout: [Fallout; LEVELS],
    /// `Attribution Lottery` (`+0x594`): balls for rightly accused, a known
    /// enemy accused and none accused, by certainty; an empty cell is 5.
    pub attribution: [[i64; 3]; CERTAINTIES],
    /// `Diplomatic Fallout`, by level.
    pub diplomatic: [DiplomaticFallout; LEVELS],
    /// `Additional Political Fallout` (`+0x5f4`, `+0x608`): the social
    /// state hit and the government legitimacy die, by level.
    pub social: [i64; LEVELS],
    pub legitimacy_die: [i64; LEVELS],
}

impl SpyRules {
    /// `0x6d2670`: the die of a row.
    pub fn die(&self, row: usize) -> i64 {
        self.dice.get(row).map_or(0, |r| r.size)
    }

    /// `0x6d26c0`.
    pub fn outcome(&self, row: usize, v: i64) -> Option<usize> {
        self.dice.get(row).and_then(|r| r.outcome(v))
    }

    /// `0x6d27d0`: a `MiscMissionRollMods` cell.
    pub fn misc(&self, column: usize, row: usize) -> i64 {
        self.misc
            .get(column)
            .and_then(|c| c.get(row))
            .copied()
            .unwrap_or(0)
    }

    /// `0x6d2720`: what `skill` adds to a roll.
    pub fn skill_mod(&self, skill: usize, row: usize) -> i64 {
        self.skill_mods
            .get(skill)
            .and_then(|r| r.get(row))
            .copied()
            .unwrap_or(0)
    }

    /// `0x6d2260`: turns and AU to train a spy of `circle`.
    pub fn training(&self, circle: usize) -> (i64, i64) {
        let c = circle.min(CIRCLES - 1);
        (
            self.time + self.circle_time[c],
            self.cost + self.circle_cost[c],
        )
    }
}

fn text(table: &Table, column: usize, row: usize) -> &str {
    table
        .rows
        .get(row)
        .and_then(|r| r.cells.get(column))
        .map_or("", String::as_str)
}

fn int(table: Option<&Table>, column: usize, row: usize) -> i64 {
    table.map_or(0, |t| atoi(text(t, column, row)))
}

fn decimal(table: Option<&Table>, column: usize, row: usize) -> Fixed {
    table
        .and_then(|t| Fixed::parse_decimal(text(t, column, row).trim()))
        .unwrap_or(Fixed::ZERO)
}

/// The files are optional: without them nobody can train spies.
pub fn load(set: &RuleSet) -> Result<SpyRules> {
    let mut s = SpyRules::default();
    if let Some(sheet) = set.sheet(BUILDING) {
        let t = sheet.table("SpyTimeCost");
        let (mut most, mut least) = (0i32, i32::MAX);
        if t.is_some() {
            s.time = int(t, 0, 0);
            s.cost = int(t, 1, 0);
            most = most.max(s.cost as i32);
            least = least.min(s.cost as i32);
        }
        let t = sheet.table("SpyDefaults");
        s.loyalty = int(t, 0, 0);
        s.reserve_per_oppression = int(t, 1, 0);
        let t = sheet.table("SpyTimeCostbySpecialty1");
        for c in 0..CIRCLES {
            s.circle_time[c] = int(t, 0, c);
            s.circle_cost[c] = int(t, 1, c);
        }
        if t.is_some() {
            let costs = s.circle_cost.map(|c| c as i32);
            most = most.wrapping_add(costs.iter().copied().fold(0, i32::max));
            least = least.wrapping_add(costs.iter().copied().fold(i32::MAX, i32::min));
        }
        s.most_cost = i64::from(most);
        s.least_cost = i64::from(least);
        s.max_training = int(sheet.table("MaxSpiesPerBurner"), 0, 0);
        let t = sheet.table("SpyCostByStatus");
        for (i, u) in s.upkeep.iter_mut().enumerate() {
            *u = decimal(t, 0, i);
        }
    }
    if s.reserve_per_oppression == 0 {
        s.reserve_per_oppression = 1;
    }
    if let Some(sheet) = set.sheet(SKILLS_FILE) {
        let t = sheet.table("SpySkillAssignmentByCircle");
        for (skill, balls) in s.circle_balls.iter_mut().enumerate() {
            for (c, b) in balls.iter_mut().enumerate().skip(1) {
                *b = int(t, skill, c - 1);
            }
        }
        let t = sheet.table("SpySkillAssignmentByMission");
        for (skill, b) in s.skill_balls.iter_mut().enumerate() {
            *b = int(t, skill, 0);
        }
    }
    if let Some(sheet) = set.sheet(ROLLS) {
        if let Some(t) = sheet.table("SpyDieRolls") {
            s.dice = (0..ROWS)
                .map(|row| {
                    let n = usize::try_from(atoi(text(t, 1, row))).unwrap_or(0);
                    DieRow {
                        size: atoi(text(t, 0, row)),
                        outcomes: (0..n).map(|i| atoi(text(t, 2 + i, row))).collect(),
                    }
                })
                .collect();
        }
        let t = sheet.table("SpySavingRolls");
        s.saving_die = int(t, 0, 0);
        for (i, v) in s.saving.iter_mut().enumerate() {
            *v = int(t, 0, i + 1);
        }
    }
    if let Some(sheet) = set.sheet(MODS) {
        let t = sheet.table("SpyMissionRollMods");
        for (skill, mods) in s.skill_mods.iter_mut().enumerate() {
            for (row, m) in mods.iter_mut().enumerate() {
                *m = int(t, skill, row);
            }
        }
        if let Some(t) = sheet.table("MiscMissionRollMods") {
            let columns = t.rows.iter().map(|r| r.cells.len()).max().unwrap_or(0);
            let read = |number: fn(&str) -> i64| {
                (0..columns)
                    .map(|c| std::array::from_fn(|row| number(text(t, c, row))))
                    .collect()
            };
            s.misc = read(all_digits);
            s.misc_cut = read(atoi);
            s.misc_exact = (0..columns)
                .map(|c| std::array::from_fn(|row| decimal(Some(t), c, row)))
                .collect();
        }
        let t = sheet.table("SpyPanicMods");
        for (i, p) in s.panic.iter_mut().enumerate() {
            *p = decimal(t, i, 0);
        }
        if let Some(t) = sheet.table("CompCivSpyMod") {
            let n = columns(t);
            for (row, mods) in s.leader_mods.iter_mut().enumerate() {
                *mods = (0..n).map(|c| atoi(text(t, c, row))).collect();
            }
        }
    }
    if let Some(t) = set.sheet(NAMES).and_then(|s| s.table("OperativeNames")) {
        let stray = t.text_after_row_headings.then(|| "No Name".to_owned());
        let names = (0..t.rows.len()).map(|row| text(t, 0, row).trim().to_owned());
        s.name_texts = stray.into_iter().chain(names).collect();
        s.names = i64::try_from(s.name_texts.len()).unwrap_or(0);
    }
    if let Some(sheet) = set.sheet(MISSIONS) {
        load_missions(&mut s, sheet);
    }
    if let Some(t) = set
        .sheet(MODS)
        .and_then(|s| s.table("Scandal Attribution Press Mods"))
    {
        for (i, p) in s.attribution_press.iter_mut().enumerate() {
            *p = atoi(text(t, i, 0));
        }
    }
    if let Some(sheet) = set.sheet(SCANDALS) {
        s.scandals = load_scandals(sheet);
    }
    Ok(s)
}

fn columns(t: &Table) -> usize {
    t.rows.iter().map(|r| r.cells.len()).max().unwrap_or(0)
}

/// `0x6d14d0`. The dice sizes are kept in bytes.
fn load_scandals(sheet: &crate::sheet::Spreadsheet) -> Scandals {
    let mut s = Scandals::default();
    let byte = |v: i64| i64::from(v as i8);
    if let Some(t) = sheet
        .table("Cover Up Formula")
        .filter(|t| t.rows.len() == 5)
    {
        for (i, c) in s.cover_up.iter_mut().enumerate() {
            *c = decimal(Some(t), 0, i);
        }
    }
    if let Some(t) = sheet
        .table("Cover Up By Press Freedom")
        .filter(|t| t.rows.len() == PRESS)
    {
        for (i, p) in s.press.iter_mut().enumerate() {
            *p = atoi(text(t, 0, i));
        }
    }
    if let Some(t) = sheet
        .table("Political Fallout")
        .filter(|t| t.rows.len() == LEVELS + 1 && columns(t) >= 7)
    {
        s.die = byte(atoi(text(t, 0, 0)));
        for (i, f) in s.fallout.iter_mut().enumerate() {
            let c = |col| atoi(text(t, col, i + 1));
            *f = Fallout {
                max: c(0),
                faction_die: byte(c(1)),
                faction_mod: c(2),
                unrest_die: byte(c(3)),
                unrest_mod: c(4),
            };
        }
    }
    if let Some(t) = sheet
        .table("Attribution Lottery")
        .filter(|t| t.rows.len() == CERTAINTIES && columns(t) >= 3)
    {
        for (row, balls) in s.attribution.iter_mut().enumerate() {
            for (col, b) in balls.iter_mut().enumerate() {
                let cell = text(t, col, row);
                *b = if cell.is_empty() { 5 } else { atoi(cell) };
            }
        }
    }
    if let Some(t) = sheet
        .table("Diplomatic Fallout")
        .filter(|t| t.rows.len() == LEVELS && columns(t) >= 5)
    {
        for (i, d) in s.diplomatic.iter_mut().enumerate() {
            let c = |col| atoi(text(t, col, i));
            *d = DiplomaticFallout {
                casus_belli_die: c(0),
                casus_belli_dice: c(1),
                relation_die: c(2),
                relation_dice: c(3),
                core: c(4),
            };
        }
    }
    if let Some(t) = sheet
        .table("Additional Political Fallout")
        .filter(|t| t.rows.len() == LEVELS && columns(t) >= 2)
    {
        for i in 0..LEVELS {
            s.social[i] = atoi(text(t, 0, i));
            s.legitimacy_die[i] = atoi(text(t, 1, i));
        }
    }
    s
}

/// `0x6ced70`: the activity multipliers (exactly four columns, else
/// nothing loads), then each `BluntInstruments` row.
fn load_missions(s: &mut SpyRules, sheet: &crate::sheet::Spreadsheet) {
    s.activity = [Fixed::ONE; 4];
    let Some(t) = sheet.table("ActivityOpportunityMods") else {
        return;
    };
    if t.rows.first().map_or(0, |r| r.cells.len()) != 4 {
        return;
    }
    for (i, a) in s.activity.iter_mut().enumerate() {
        *a = decimal(Some(t), i, 0);
    }
    let Some(t) = sheet.table("BluntInstruments") else {
        return;
    };
    let circle = |c: &str| match c.trim() {
        "Military" => 1,
        "Political" => 2,
        "Economic" => 3,
        "Social" => 4,
        "Diplomatic" => 5,
        "Science" => 6,
        _ => 0,
    };
    s.missions = (0..t.rows.len())
        .map(|r| {
            let c = |col| text(t, col, r).trim().to_string();
            MissionRow {
                id: c(0),
                circle: circle(text(t, 1, r)),
                ops: u8::from(text(t, 2, r).trim() == "Blue"),
                balls: atoi(text(t, 3, r)),
                cover_up: atoi(text(t, 4, r)),
                scandal: atoi(text(t, 5, r)),
                dagger: atoi(text(t, 6, r)),
                source: c(7),
                target: c(8),
                class: c(9),
                turns: atoi(text(t, 10, r)) as u8,
                modifiers: c(11),
            }
        })
        .collect();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::Spreadsheet;

    #[test]
    fn tables_read_by_position() {
        let building = "TableStart\tSpyTimeCost\n\
            ColumnHeadingsStart\tTime\tCost\nRowHeadingsStart\nAny\t2\t50\nTableEnd\n\
            TableStart\tSpyDefaults\n\
            ColumnHeadingsStart\tLoyalty\tReserve\nRowHeadingsStart\nAny\t90\t0\nTableEnd\n\
            TableStart\tSpyTimeCostbySpecialty1\n\
            ColumnHeadingsStart\tTime\tCost\nRowHeadingsStart\nNone\t0\t0\nA\t1\t10\nB\t2\t20\nTableEnd\n\
            TableStart\tMaxSpiesPerBurner\n\
            ColumnHeadingsStart\tMax\nRowHeadingsStart\nValue\t3\nTableEnd\n\
            TableStart\tSpyCostByStatus\n\
            ColumnHeadingsStart\tS\nRowHeadingsStart\nBench\t0.5\nField\t0.25\nTableEnd\n";
        let rolls = "TableStart\tSpyDieRolls\n\
            ColumnHeadingsStart\tDice\tOutcomes\tO1\tO2\tO3\n\
            RowHeadingsStart\nInsertion\t20\t3\t5\t10\t999\nTableEnd\n\
            TableStart\tSpySavingRolls\n\
            ColumnHeadingsStart\tInfo\nRowHeadingsStart\nDie\t50\nA\t1\nB\t2\nC\t3\nTableEnd\n";
        let mods = "TableStart\tSpyMissionRollMods\n\
            ColumnHeadingsStart\tA\tB\nRowHeadingsStart\nInsertion\t4\t5\nPapers\t6\t7\nTableEnd\n\
            TableStart\tMiscMissionRollMods\n\
            ColumnHeadingsStart\tA\tB\nRowHeadingsStart\nInsertion\t2\t-1.5\nTableEnd\n\
            TableStart\tSpyPanicMods\n\
            ColumnHeadingsStart\tA\tB\tC\tD\tE\nRowHeadingsStart\nX\t2\t1.5\t1\t15\t60\nTableEnd\n\
            TableStart\tCompCivSpyMod\n\
            ColumnHeadingsStart\tA\tB\nRowHeadingsStart\n\
            Offensive\t1\t-1\t0\t0\t0\t0\t0\t0\t0\t2\nDefensive\t3\nTableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(BUILDING, building).unwrap());
        set.insert(Spreadsheet::parse_str(ROLLS, rolls).unwrap());
        set.insert(Spreadsheet::parse_str(MODS, mods).unwrap());
        let s = load(&set).unwrap();
        assert_eq!((s.time, s.cost, s.loyalty), (2, 50, 90));
        assert_eq!(s.reserve_per_oppression, 1);
        assert_eq!(s.training(2), (4, 70));
        assert_eq!((s.most_cost, s.least_cost), (70, 50));
        assert_eq!(s.training(9), (2, 50));
        assert_eq!(s.max_training, 3);
        assert_eq!(s.upkeep[1], Fixed::from_ratio(1, 4).unwrap());
        assert_eq!(s.die(row::INSERTION), 20);
        assert_eq!(s.outcome(row::INSERTION, 5), Some(0));
        assert_eq!(s.outcome(row::INSERTION, 6), Some(1));
        assert_eq!(s.leader_mod(0, 0, 0), 3);
        assert_eq!(s.leader_mod(0, 1, 9), -1);
        assert_eq!(s.leader_mod(1, 0, 0), 3);
        assert_eq!(s.outcome(row::INSERTION, 1000), None);
        assert_eq!((s.saving_die, s.saving), (50, [1, 2, 3]));
        assert_eq!(s.skill_mod(1, row::PAPERS), 7);
        assert_eq!(s.misc(1, row::INSERTION), -15);
        assert_eq!(s.misc_cut[1][row::INSERTION], -1);
        assert_eq!(
            s.misc_exact[1][row::INSERTION],
            Fixed::from_ratio(-3, 2).unwrap()
        );
        assert_eq!(s.panic[1], Fixed::from_ratio(3, 2).unwrap());
        assert!(s.missions.is_empty());
    }

    #[test]
    fn missions_read_by_position() {
        let missions = "TableStart\tActivityOpportunityMods\n\
            ColumnHeadingsStart\tN\tR\tV\tX\nRowHeadingsStart\nM\t1\t0.5\t0.25\t0\nTableEnd\n\
            TableStart\tBluntInstruments\n\
            ColumnHeadingsStart\tId\tCircle\tType\tBalls\tCover\tScandal\tDagger\tS\tT\tClass\tTurns\tMods\n\
            RowHeadingsStart\n\
            Sneak\tSPYMIS90\tScience\tBlue\t40\t5\t6\t2\tSneakS\tSneakT\tEvResSab\t3\t1\n\
            Odd\tSPYMIS91\tNowhere\tBlack\t7\t0\t0\t0\tOddS\tOddT\tEvEmpMod\t1\tMdUnrest+=5\n\
            TableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(MISSIONS, missions).unwrap());
        let s = load(&set).unwrap();
        assert_eq!(s.activity[1], Fixed::from_ratio(1, 2).unwrap());
        assert_eq!(s.activity[3], Fixed::ZERO);
        let m = &s.missions;
        assert_eq!(m.len(), 2);
        assert_eq!(
            (m[0].id.as_str(), m[0].circle, m[0].ops),
            ("SPYMIS90", 6, 1)
        );
        assert_eq!(
            (m[0].balls, m[0].cover_up, m[0].scandal, m[0].dagger),
            (40, 5, 6, 2)
        );
        assert_eq!(
            (m[0].source.as_str(), m[0].target.as_str()),
            ("SneakS", "SneakT")
        );
        assert_eq!(
            (m[0].class.as_str(), m[0].turns, m[0].modifiers.as_str()),
            ("EvResSab", 3, "1")
        );
        assert_eq!(
            (m[1].circle, m[1].ops, m[1].modifiers.as_str()),
            (0, 0, "MdUnrest+=5")
        );
    }

    #[test]
    fn a_comment_beside_the_row_headings_is_the_first_name() {
        let load_names = |note: &str| {
            let sheet = format!(
                "TableStart\tOperativeNames\nColumnHeadingsStart\tUnicodeTag\n\
                 RowHeadingsStart{note}\nopnmachi\tAchilles\nopnmactv\tActive\nTableEnd\n"
            );
            let mut set = RuleSet::default();
            set.insert(Spreadsheet::parse_str(NAMES, &sheet).unwrap());
            load(&set).unwrap()
        };
        // As the shipped sheet has it.
        let s = load_names("\t\t\t\"I used OPNM\"");
        assert_eq!(s.name_texts, ["No Name", "Achilles", "Active"]);
        assert_eq!(s.names, 3);
        assert_eq!(load_names("\t\t").name_texts, ["Achilles", "Active"]);
    }

    #[test]
    fn scandals_read_by_position() {
        let scandals = "TableStart\tCover Up Formula\n\
            ColumnHeadingsStart\tMods\nRowHeadingsStart\n\
            A\t1\nB\t2\nC\t3\nD\t10\nE\t2.5\nTableEnd\n\
            TableStart\tCover Up By Press Freedom\n\
            ColumnHeadingsStart\tMods\nRowHeadingsStart\n\
            A\t0\nB\t1\nC\t2\nD\t3\nE\t4\nF\t9\nTableEnd\n\
            TableStart\tPolitical Fallout\n\
            ColumnHeadingsStart\tMax\tFD\tFM\tUD\tUM\tCD\tCC\nRowHeadingsStart\n\
            DieSize\t30\t0\t0\t0\t0\t0\t0\n\
            L1\t5\t2\t-1\t0\t0\t0\t0\nL2\t10\t2\t-1\t0\t0\t0\t0\n\
            L3\t15\t3\t1\t4\t1\t0\t0\nL4\t20\t3\t2\t4\t2\t0\t0\n\
            L5\t999\t300\t3\t8\t3\t0\t0\nTableEnd\n\
            TableStart\tAttribution Lottery\n\
            ColumnHeadingsStart\tR\tK\tN\nRowHeadingsStart\n\
            A\t100\t1\t1\nB\t90\t2\t2\nC\t80\t3\t3\n\
            D\t70\t4\t4\nE\t60\t5\nF\t1\t50\t1\nTableEnd\n\
            TableStart\tDiplomatic Fallout\n\
            ColumnHeadingsStart\tA\tB\tC\tD\tE\nRowHeadingsStart\n\
            L1\t10\t1\t0\t0\t0\nL2\t10\t2\t6\t1\t0\nL3\t10\t3\t6\t2\t-1\n\
            L4\t10\t4\t6\t3\t-2\nL5\t10\t5\t6\t4\t3\nTableEnd\n\
            TableStart\tAdditional Political Fallout\n\
            ColumnHeadingsStart\tS\tG\nRowHeadingsStart\n\
            L1\t-1\t0\nL2\t-2\t0\nL3\t-3\t5\nL4\t-4\t6\nL5\t-5\t7\nTableEnd\n";
        let mods = "TableStart\tScandal Attribution Press Mods\n\
            ColumnHeadingsStart\tA\tB\tC\tD\tE\tF\nRowHeadingsStart\n\
            Mods\t-4\t-2\t0\t1\t2\t4\nTableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(SCANDALS, scandals).unwrap());
        set.insert(Spreadsheet::parse_str(MODS, mods).unwrap());
        let s = load(&set).unwrap();
        assert_eq!(s.attribution_press, [-4, -2, 0, 1, 2, 4]);
        let c = &s.scandals;
        assert_eq!(c.cover_up[4], Fixed::from_ratio(5, 2).unwrap());
        assert_eq!(c.press[5], 9);
        assert_eq!(c.die, 30);
        assert_eq!(
            c.fallout[2],
            Fallout {
                max: 15,
                faction_die: 3,
                faction_mod: 1,
                unrest_die: 4,
                unrest_mod: 1
            }
        );
        // Dice sizes are bytes.
        assert_eq!(c.fallout[4].faction_die, 44);
        assert_eq!(c.attribution[0], [100, 1, 1]);
        assert_eq!(c.attribution[4], [60, 5, 5], "an empty cell is 5");
        assert_eq!(c.diplomatic[4].core, 3);
        assert_eq!(c.diplomatic[1].relation_die, 6);
        assert_eq!((c.social[2], c.legitimacy_die[2]), (-3, 5));
    }
}
