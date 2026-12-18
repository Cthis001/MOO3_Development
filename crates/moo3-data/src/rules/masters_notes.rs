//! The Master's notes (`MastersNotes.txt`): the tutorial boxes a screen
//! opens the first time it is shown, each with its screen, its box's
//! size and place, the turn it waits for and the note its NEXT button
//! goes to.
//!
//! The original reads the file when a game starts (`0x4ed920`): a row
//! is note `row + 1`. Its `ScreenID`, `WSize`, `Hpos` and `Vpos` cells
//! are matched against fixed words. A cell that matches none, or is
//! missing, keeps the value of the row before, because the original
//! fills the same record for every row and sets it up only once. The
//! first row starts from `MinTurn` 9999 and next note 0. A second pass
//! turns `NextNoteID` into the note whose row it names, and leaves 0
//! when no row has that name. See
//! `docs/reverse-engineering/masters-notes.md`.

use super::RuleSet;

pub const NOTES_FILE: &str = "MastersNotes";

/// The screens, by the number the original gives each (`0x4ed920`'s
/// chain of compares; the screens pass these numbers to `0x4ed8a0`).
pub const SCREENS: [&str; 32] = [
    "kMNGalaxyMap",
    "kMNGalaxyMap_TaskForce",
    "kMNSystemScreen_Survey",
    "kMNSystemScreen_Forces",
    "kMNPlanetScreen",
    "kMNSitRep",
    "kMNPlanetsScreen_Info",
    "kMNPlanetsScreen_Loc",
    "kMNEncyclopedia",
    "kMNTechnology_Research",
    "kMNTechnology_Matrix",
    "kMNFinance_Budget",
    "kMNFinance_Ledger",
    "kMNEmpire_Policies",
    "kMNEmpire_DevPlans",
    "kMNPersonnel_Leaders",
    "kMNPersonnel_Espionage",
    "kMNForeign_Diplomacy",
    "kMNForeign_Senate",
    "kMNForeign_Matrix",
    "kMNShipyards_Design",
    "kMNShipyards_Fleets",
    "kMNVictory_Overview",
    "kMNVictory_Conditions",
    "kMNSpaceCombatScheduler",
    "kMNBombardmentScheduler",
    "kMNGroundCombatScheduler",
    "kMNSpaceCombat",
    "kMNBombardment",
    "kMNGroundCombat",
    "kMNTaskForceCreation",
    "kMNArmyCreation",
];

/// One note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// The row's name (`GMap1`), which also names its text in
    /// `wsMastersNotes.txt` (`MH_`, `MP_` and `MT_` before it).
    pub key: String,
    /// The note's number: its row, counted from 1.
    pub number: u32,
    /// The screen it belongs to, an index of [`SCREENS`].
    pub screen: u8,
    /// The box's size: 0 small, 1 middle, 2 large (`S`, `M`, `L`).
    pub size: u8,
    /// Where it stands across: 0 left, 1 centre, 2 right (`L`, `C`, `R`).
    pub across: u8,
    /// And down: 0 top, 1 centre, 2 bottom (`T`, `C`, `B`).
    pub down: u8,
    /// The first turn it may show on.
    pub min_turn: i64,
    /// The note NEXT goes to, 0 for none (the button says CLOSE).
    pub next: u32,
}

/// The notes in the file's order; none without the file or its table.
pub fn load(set: &RuleSet) -> Vec<Note> {
    let Some(table) = set.sheet(NOTES_FILE).and_then(|s| s.table("MastersNotes")) else {
        return Vec::new();
    };
    // One record for every row, set up once (`0x4ed670`).
    let mut screen = 0u8;
    let (mut size, mut across, mut down) = (0u8, 0u8, 0u8);
    let mut min_turn = 9999i64;
    let pick = |cell: Option<&String>, words: &[&str]| {
        let cell = cell?.as_str();
        words.iter().position(|w| *w == cell).map(|i| i as u8)
    };
    let mut notes: Vec<Note> = Vec::with_capacity(table.rows.len());
    for (i, row) in table.rows.iter().enumerate() {
        if let Some(s) = pick(row.cells.get(1), &SCREENS) {
            screen = s;
        }
        if let Some(s) = pick(row.cells.get(2), &["S", "M", "L"]) {
            size = s;
        }
        if let Some(s) = pick(row.cells.get(3), &["L", "C", "R"]) {
            across = s;
        }
        if let Some(s) = pick(row.cells.get(4), &["T", "C", "B"]) {
            down = s;
        }
        if let Some(c) = row.cells.get(5) {
            // `str_to_int`: what is not a number reads as 0.
            min_turn = crate::sheet::parse_number(c).map_or(0, |n| n as i64);
        }
        notes.push(Note {
            key: row.key.clone(),
            number: i as u32 + 1,
            screen,
            size,
            across,
            down,
            min_turn,
            next: 0,
        });
    }
    for (i, row) in table.rows.iter().enumerate() {
        let Some(name) = row.cells.get(7) else {
            continue;
        };
        if let Some(k) = table.rows.iter().position(|r| r.key == *name) {
            notes[i].next = k as u32 + 1;
        }
    }
    notes
}
