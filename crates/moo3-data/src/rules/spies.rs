//! The spy tables: `SpyBuilding.txt` (training time and cost, how many
//! recruits can train at once, upkeep), `SpySkills.txt` (which skills a
//! new spy can draw), `SpyMissionDieRolls.txt` and `SpyMissionDieMods.txt`
//! (the dice of every step of a spy's life), the names in
//! `SpyNames.txt` and the missions a spy carries out (`SpyMissions.txt`).
//! The original loads them in `0x6d08a0`, `0x6d1ba0`, `0x6d0d00`,
//! `0x6d1ac0` and `0x6ced70`, by position; see
//! `docs/reverse-engineering/spies.md`.

use moo3_core::Fixed;

use super::diplomacy::atoi;
use super::RuleSet;
use crate::error::Result;
use crate::sheet::Table;

pub const BUILDING: &str = "SpyBuilding";
pub const SKILLS_FILE: &str = "SpySkills";
pub const ROLLS: &str = "SpyMissionDieRolls";
pub const MODS: &str = "SpyMissionDieMods";
pub const NAMES: &str = "SpyNames";
pub const MISSIONS: &str = "SpyMissions";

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
    /// `MiscMissionRollMods` by column then row, read as whole numbers
    /// (the original's `atoi` drops fractions).
    pub misc: Vec<[i64; ROWS]>,
    /// `SpyPanicMods`: oppression multipliers for the three groups of
    /// governments, then the luck and the loyalty the roll is taken from.
    pub panic: [Fixed; 5],
    /// `OperativeNames`: how many names there are.
    pub names: i64,
    /// `ActivityOpportunityMods`: Normal, Restricted, Very Restricted
    /// and Nil, which scale a mission's balls.
    pub activity: [Fixed; 4],
    /// `BluntInstruments`, in order.
    pub missions: Vec<MissionRow>,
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
        s.time = int(t, 0, 0);
        s.cost = int(t, 1, 0);
        let t = sheet.table("SpyDefaults");
        s.loyalty = int(t, 0, 0);
        s.reserve_per_oppression = int(t, 1, 0);
        let t = sheet.table("SpyTimeCostbySpecialty1");
        for c in 0..CIRCLES {
            s.circle_time[c] = int(t, 0, c);
            s.circle_cost[c] = int(t, 1, c);
        }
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
            s.misc = (0..columns)
                .map(|c| {
                    let mut col = [0; ROWS];
                    for (row, v) in col.iter_mut().enumerate() {
                        *v = atoi(text(t, c, row));
                    }
                    col
                })
                .collect();
        }
        let t = sheet.table("SpyPanicMods");
        for (i, p) in s.panic.iter_mut().enumerate() {
            *p = decimal(t, i, 0);
        }
    }
    if let Some(t) = set.sheet(NAMES).and_then(|s| s.table("OperativeNames")) {
        s.names = i64::try_from(t.rows.len()).unwrap_or(0);
    }
    if let Some(sheet) = set.sheet(MISSIONS) {
        load_missions(&mut s, sheet);
    }
    Ok(s)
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
            ColumnHeadingsStart\tA\tB\tC\tD\tE\nRowHeadingsStart\nX\t2\t1.5\t1\t15\t60\nTableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(BUILDING, building).unwrap());
        set.insert(Spreadsheet::parse_str(ROLLS, rolls).unwrap());
        set.insert(Spreadsheet::parse_str(MODS, mods).unwrap());
        let s = load(&set).unwrap();
        assert_eq!((s.time, s.cost, s.loyalty), (2, 50, 90));
        assert_eq!(s.reserve_per_oppression, 1);
        assert_eq!(s.training(2), (4, 70));
        assert_eq!(s.training(9), (2, 50));
        assert_eq!(s.max_training, 3);
        assert_eq!(s.upkeep[1], Fixed::from_ratio(1, 4).unwrap());
        assert_eq!(s.die(row::INSERTION), 20);
        assert_eq!(s.outcome(row::INSERTION, 5), Some(0));
        assert_eq!(s.outcome(row::INSERTION, 6), Some(1));
        assert_eq!(s.outcome(row::INSERTION, 1000), None);
        assert_eq!((s.saving_die, s.saving), (50, [1, 2, 3]));
        assert_eq!(s.skill_mod(1, row::PAPERS), 7);
        assert_eq!(s.misc(1, row::INSERTION), -1);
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
}
