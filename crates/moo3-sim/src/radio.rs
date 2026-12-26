//! The ground battle's radio report: the lines a listener on one side
//! hears once a ground battle is over (`0x599f00`), from the battle's
//! record and `RadioShowTags`.
//!
//! The original builds the report in the ground battle screen
//! (`tGameStateTestGroundCombat_v5`, `0x4e92e0`) for the local player,
//! drawing from the battle's own stream after the battle; the port keeps
//! a copy of that stream in the record ([`GroundRecord::rng`]), so each
//! listener's report is drawn as if it were the only one. See "The radio
//! report" in `docs/reverse-engineering/ground-combat.md`.

use crate::ground::{GroundRecord, CONQUERED, REPULSED};
use moo3_core::rng::GameRng;
use moo3_data::rules::radio::RadioTables;

/// Events the report can mention (`TextByEvents` rows), for the
/// listener (0 to 5) and then the opponent (6 to 11).
const CANNOT_HIT: usize = 0;
const CANNOT_DAMAGE: usize = 1;
const GROSSLY_OUTNUMBERED: usize = 2;
const OUTNUMBERED: usize = 3;
const HOSTILE: usize = 4;
const BATTLEGROUND: usize = 5;
const OPPONENT: usize = 6;
/// The event flags' length: the original clears and searches fourteen,
/// two more than it sets.
const FLAGS: usize = 14;

/// Attacker plans' table rows start at plan 2 (`A_MAS`), defender
/// plans' at plan 25 (`D_MAS`).
const ATTACK_ROW0: i64 = 2;
const DEFEND_ROW0: i64 = 25;

/// The report's line tags, in the order heard, for the listener on the
/// attacking side (`attacker`) or the defending one. A tag names its line
/// of text and its voice; a cell outside its table is
/// [`moo3_data::rules::radio::ERROR`].
pub fn report(record: &GroundRecord, attacker: bool, tables: &RadioTables) -> Vec<String> {
    report_with(record, attacker, tables, &mut record.rng.clone())
}

/// [`report`], drawing from `rng` (the battle's stream as the record
/// left it), which is left where the report leaves it: where the
/// original goes on to draw a captured technology ([`capture`]).
pub fn report_with(
    record: &GroundRecord,
    attacker: bool,
    tables: &RadioTables,
    rng: &mut GameRng,
) -> Vec<String> {
    let mut roll = |lo: i64, hi: i64| rng.range_i64(lo, hi);
    let mut out: Vec<String> = Vec::new();
    // The two sides as the listener sees them.
    let (me, them) = if attacker { (0, 1) } else { (1, 0) };
    // The listener's result: the attacker's, or its negative.
    let mine = if attacker {
        record.result
    } else {
        -record.result
    };
    // A stalemate heard by the attacker takes the losing columns.
    let held = mine == 0 && attacker;
    let plan_row = |side: usize| {
        let first = if side == 0 { ATTACK_ROW0 } else { DEFEND_ROW0 };
        i64::try_from(record.plans[side]).unwrap_or(i64::MAX) - first
    };
    // Introduction: a roll of six, the listener's side's column.
    let row = roll(0, 6);
    out.push(tables.intro.get(row, i64::from(!attacker)).to_owned());
    // The listener's plan: one of two winning lines, or losing ones.
    let col = roll(0, 2) + if held { 2 } else { 0 };
    out.push(tables.listener_plan.get(plan_row(me), col).to_owned());
    // The opponent's plan: win or lose, no roll.
    let col = i64::from(!held);
    out.push(tables.opponent_plan.get(plan_row(them), col).to_owned());
    // What happened, by the attacker's side (`a`) and the defender's
    // (`d`); a flag goes to the listener's row or the opponent's.
    let mut flags = [false; FLAGS];
    let mut count = 0i64;
    let mut set = |flags: &mut [bool; FLAGS], event: usize, side_is_attacker: bool| {
        let theirs = side_is_attacker != attacker;
        flags[event + if theirs { OPPONENT } else { 0 }] = true;
        count += 1;
    };
    let [a, d] = record.tallies;
    // Shots at a side that mostly miss (`0.95`, `0x914340`), against those
    // the side itself fired (original bug 192).
    if f64::from(a.missed) > f64::from(a.fired) * 0.95 {
        set(&mut flags, CANNOT_HIT, true);
    }
    if f64::from(d.missed) > f64::from(d.fired) * 0.95 {
        set(&mut flags, CANNOT_HIT, false);
    }
    // Hits that armor mostly stopped.
    let landed = |t: crate::ground::Tally| f64::from(t.fired.wrapping_sub(t.missed));
    if f64::from(a.stopped) > landed(a) * 0.95 {
        set(&mut flags, CANNOT_DAMAGE, true);
    }
    if f64::from(d.stopped) > landed(d) * 0.95 {
        set(&mut flags, CANNOT_DAMAGE, false);
    }
    // Strengths, three times over (`0x914348`) and then twice
    // (`0x914350`). The original compares them the wrong way round, so
    // these hold for any battle of near-equal sides (original bug 73).
    let [sa, sd] = record.strength.map(|s| s as f64);
    if sa < sd * 3.0 {
        set(&mut flags, GROSSLY_OUTNUMBERED, true);
    }
    if sa * 3.0 > sd {
        set(&mut flags, GROSSLY_OUTNUMBERED, false);
    }
    // The milder check is skipped when the listener's grossly
    // outnumbered flag is set, or the opponent's outnumbered flag (the
    // original's slip for its grossly outnumbered one).
    if !flags[GROSSLY_OUTNUMBERED] && !flags[OPPONENT + OUTNUMBERED] {
        if sa < sd * 2.0 {
            set(&mut flags, OUTNUMBERED, true);
        }
        if sa * 2.0 > sd {
            set(&mut flags, OUTNUMBERED, false);
        }
    }
    // A planet that suits one side's species and not the other's.
    let [ra, rd] = record.rating.map(|r| r - 2);
    if ra >= 4 && rd < 4 {
        set(&mut flags, HOSTILE, true);
    }
    if ra < 4 && rd >= 4 {
        set(&mut flags, HOSTILE, false);
    }
    // The battleground's terrain cell for each side's species, read as an
    // unsigned short.
    let [ba, bd] = record.battleground.map(|v| u32::from(v as i16 as u16) > 1);
    if !ba && bd {
        set(&mut flags, BATTLEGROUND, true);
    }
    if ba && !bd {
        set(&mut flags, BATTLEGROUND, false);
    }
    let mut unit_line = roll(0, 6) > 2;
    // Up to two events, drawn among those set. The one drawn stays set,
    // so it can be drawn again.
    let mut picked = 0;
    while count >= 1 && picked < 2 {
        let mut r = roll(0, count);
        for (i, &on) in flags.iter().enumerate() {
            if on {
                r -= 1;
            }
            if r < 0 {
                picked += 1;
                count -= 1;
                let (row, col) = if i < OPPONENT {
                    (i, roll(0, 3))
                } else {
                    (i - OPPONENT, roll(3, 6))
                };
                let row = i64::try_from(row).unwrap_or(i64::MAX);
                out.push(tables.events.get(row, col).to_owned());
                break;
            }
        }
    }
    // Lines about the troops make up the rest, by unit type and species
    // in turn. The unit type is always the first row (infantry), and the
    // species the defender's (original bug 74).
    while picked < 2 {
        if unit_line {
            let col = roll(0, 3) + if held { 3 } else { 0 };
            out.push(tables.by_unit_type.get(0, col).to_owned());
        } else {
            let species = i64::try_from(record.species[1]).unwrap_or(i64::MAX);
            let col = roll(0, 2) + if held { 2 } else { 0 };
            out.push(tables.by_species.get(species, col).to_owned());
        }
        unit_line = !unit_line;
        picked += 1;
    }
    // Won or drawn, by a roll of six.
    let row = roll(0, 6);
    let col = if mine == 0 { 2 } else { 0 };
    out.push(tables.win_lose_draw.get(row, col).to_owned());
    // How it ended. A campaign's end has three lines for each side; a
    // battle that moved the line is told as ground gained, whichever way
    // it moved (original bug 75).
    let (row, col) = if record.result == CONQUERED {
        (4, roll(0, 3) + if attacker { 0 } else { 3 })
    } else if record.result == REPULSED {
        (3, roll(0, 3) + if attacker { 0 } else { 3 })
    } else if mine != 0 {
        (0, roll(0, 3))
    } else {
        (1, roll(0, 6))
    };
    out.push(tables.results.get(row, col).to_owned());
    out
}

/// The chance of a capture is the planet's value in thousandths.
const CAPTURE_ODDS: i64 = 1000;

/// Whether a conquering attacker captures a technology, and which
/// (`0x595cd0`, called by `0x599f00` after the report's last line when
/// the attacker took the planet). `rng` is the battle's stream after the
/// report; `value` the planet's value (`+0x168`, from slot `0x458`);
/// `known` the technologies, by application, the defender knows and the
/// attacker does not (`0x55be80` state 3 with an allowance of 5 for
/// each, the attacker's taken out).
///
/// A roll of `[0, 1000)` above the value captures nothing. Otherwise one
/// of `known` is drawn from a squared list, each with weight 1 (floor 0.2
/// of the average, [`crate::ground::weighted_pick`]): an even draw, the
/// last added first.
pub fn capture(value: u32, known: &[usize], rng: &mut GameRng) -> Option<usize> {
    if rng.range_i64(0, CAPTURE_ODDS) > i64::from(value) {
        return None;
    }
    let entries: Vec<(usize, i64)> = known.iter().map(|&i| (i, 1)).collect();
    let floor = moo3_core::Fixed::from_ratio(1, 5).unwrap_or(moo3_core::Fixed::ZERO);
    crate::ground::weighted_pick(&entries, floor, rng)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::ground::Tally;
    use moo3_data::rules::radio::{Tags, ERROR};

    /// A table whose every cell names its table, row and column.
    fn tags(name: &str, rows: usize, columns: usize) -> Tags {
        Tags {
            columns,
            rows: (0..rows)
                .map(|r| (0..columns).map(|c| format!("{name}{r}.{c}")).collect())
                .collect(),
        }
    }

    fn tables() -> RadioTables {
        RadioTables {
            intro: tags("I", 6, 2),
            win_lose_draw: tags("W", 6, 3),
            by_unit_type: tags("U", 10, 6),
            by_species: tags("S", 15, 4),
            listener_plan: tags("L", 22, 4),
            opponent_plan: tags("O", 22, 2),
            events: tags("E", 6, 6),
            results: tags("R", 5, 6),
        }
    }

    /// Two even sides on a planet that suits both, the attacker gaining
    /// ground with Massed Assault (2) against Pronged Attack (26).
    pub(crate) fn even() -> GroundRecord {
        let tally = Tally {
            fired: 100,
            missed: 50,
            stopped: 10,
            wounded: 40,
            killed: 5,
        };
        GroundRecord {
            star: moo3_core::StarId(1),
            orbit: 2,
            empires: [moo3_core::EmpireId(1), moo3_core::EmpireId(2)],
            plans: [2, 26],
            result: 2,
            tallies: [tally; 2],
            strength: [100, 100],
            rating: [3, 3],
            battleground: [1, 1],
            region: 0,
            terrain: 10,
            field: 7,
            attacker_first: true,
            special: Default::default(),
            species: [0, 3],
            forces: Vec::new(),
            holders: Vec::new(),
            turns: 0,
            before: Default::default(),
            after: Default::default(),
            ordered: [false; 2],
            person: true,
            value: 0,
            rng: GameRng::new(7),
        }
    }

    #[test]
    fn a_capture_needs_a_roll_within_the_planets_value() {
        let known = [4, 9, 12];
        // A worthless planet gives a capture only on a roll of 0.
        let mut takes = 0;
        for seed in 0..200 {
            let mut rng = GameRng::new(seed);
            let mut same = GameRng::new(seed);
            let got = capture(0, &known, &mut rng);
            let roll = same.range_i64(0, CAPTURE_ODDS);
            assert_eq!(got.is_some(), roll == 0);
            takes += usize::from(got.is_some());
        }
        assert!(takes < 5);
        // A planet worth 1000 always gives one, of those on the list.
        for seed in 0..50 {
            let got = capture(1000, &known, &mut GameRng::new(seed));
            assert!(got.is_some_and(|t| known.contains(&t)));
        }
        // Nothing to take, nothing taken.
        assert_eq!(capture(1000, &[], &mut GameRng::new(1)), None);
    }

    #[test]
    fn the_capture_draw_is_even() {
        let known = [4, 9, 12];
        let mut seen = [0; 3];
        for seed in 0..600 {
            let t = capture(999, &known, &mut GameRng::new(seed)).unwrap();
            seen[known.iter().position(|&k| k == t).unwrap()] += 1;
        }
        assert!(seen.iter().all(|&n| n > 150), "{seen:?}");
    }

    fn table_of(tag: &str) -> char {
        tag.chars().next().unwrap_or(' ')
    }

    #[test]
    fn a_report_runs_from_the_introduction_to_the_end() {
        let r = report(&even(), true, &tables());
        // Introduction, two plans, two lines, win or draw, the end.
        let order: String = r.iter().map(|t| table_of(t)).collect();
        assert_eq!(r.len(), 7, "{r:?}");
        assert_eq!(&order[..3], "ILO");
        assert_eq!(&order[5..], "WR");
        // The attacker's column, its plan's row (Massed Assault, row 0)
        // with a winning column, and the defender's (Pronged Attack,
        // row 1) with its losing one.
        assert!(r[0].ends_with(".0"), "{r:?}");
        assert!(r[1].starts_with("L0.") && (r[1].ends_with(".0") || r[1].ends_with(".1")));
        assert_eq!(r[2], "O1.1");
        // Even sides set both outnumbered flags (original bug 73), so
        // the two middle lines are events.
        assert_eq!(&order[3..5], "EE", "{r:?}");
        // Ground gained: the first row of results, a listener's column.
        assert!(r[6].starts_with("R0.") && !r[6].ends_with(".3"), "{r:?}");
        // The same battle, the same report.
        assert_eq!(report(&even(), true, &tables()), r);
    }

    #[test]
    fn the_defender_hears_its_own_side() {
        let r = report(&even(), false, &tables());
        assert!(r[0].ends_with(".1"), "{r:?}");
        assert!(r[1].starts_with("L1."));
        // The defender lost ground: its listener's lines, not stalemate.
        assert_eq!(r[2], "O0.1");
        assert!(r[6].starts_with("R0."), "{r:?}");
    }

    #[test]
    fn conquest_and_stalemate_have_their_own_endings() {
        let mut b = even();
        b.result = CONQUERED;
        let end = |b: &GroundRecord, attacker| report(b, attacker, &tables()).pop();
        let won = end(&b, true).unwrap_or_default();
        assert!(won.starts_with("R4.") && *won < *"R4.3", "{won}");
        let lost = end(&b, false).unwrap_or_default();
        assert!(lost.starts_with("R4.") && *lost >= *"R4.3", "{lost}");
        b.result = REPULSED;
        assert!(end(&b, true).unwrap_or_default().starts_with("R3."));
        b.result = 0;
        let r = report(&b, true, &tables());
        assert!(r[r.len() - 1].starts_with("R1."), "{r:?}");
        // A stalemate's draw line, and the attacker's losing plan lines.
        assert!(r[r.len() - 2].ends_with(".2"), "{r:?}");
        assert!(r[1].ends_with(".2") || r[1].ends_with(".3"), "{r:?}");
        assert_eq!(r[2], "O1.0");
    }

    #[test]
    fn with_no_events_the_troops_are_talked_about() {
        let mut b = even();
        // Sides of no strength set no event: any other pair sets at
        // least one outnumbered flag.
        b.strength = [0, 0];
        let r = report(&b, true, &tables());
        let middle: String = r[3..5].iter().map(|t| table_of(t)).collect();
        assert!(middle == "US" || middle == "SU", "{r:?}");
        // The unit type line is always infantry's, the species the
        // defender's.
        for t in &r[3..5] {
            assert!(t.starts_with("U0.") || t.starts_with("S3."), "{t}");
        }
    }

    #[test]
    fn a_plan_off_the_table_is_an_error() {
        let mut b = even();
        // Massed Force (0) is two rows before the table's first.
        b.plans[0] = 0;
        let r = report(&b, true, &tables());
        assert_eq!(r[1], ERROR);
        // No tables, all errors, and still a whole report.
        let r = report(&b, true, &RadioTables::default());
        assert!(r.iter().all(|t| t == ERROR), "{r:?}");
    }
}
