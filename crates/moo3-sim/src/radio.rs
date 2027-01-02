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

use crate::ground::{unit, GroundRecord, CONQUERED, REPULSED};
use moo3_core::rng::GameRng;
use moo3_data::rules::ground::PLANS;
use moo3_data::rules::radio::{RadioTables, Tags, ERROR};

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

/// The plans' rows in the sheet by name, for the plans' codes
/// ([`moo3_data::rules::ground::PLANS`]) without their side's letter.
const PLAN_ROWS: [(&str, &str); 22] = [
    ("MAS", "Massed Assault"),
    ("VE", "Vertical Env"),
    ("PA", "Pronged Attack"),
    ("SW", "Sweep"),
    ("PR", "Probe"),
    ("HAR", "Harass"),
    ("EC", "Echelon"),
    ("AT", "Attrition"),
    ("FL", "Flank"),
    ("MAN", "Maneuver"),
    ("LR", "Limited Resistance"),
    ("FE", "Feint"),
    ("RUS", "Ruse"),
    ("SUP", "Surprise"),
    ("TR", "Trap"),
    ("DIV", "Divide"),
    ("SL", "Single Line"),
    ("SD", "Spread Defense"),
    ("FOR", "Fortify"),
    ("RET", "Retreat"),
    ("FW", "Fighting Withdraw"),
    ("AM", "Ambush"),
];

/// The unit types' rows in the sheet by name. It has none for militia.
const UNIT_ROWS: [Option<&str>; unit::COUNT] = [
    Some("Infantry"),
    Some("SpaceMarine"),
    Some("Mobile"),
    Some("Armor"),
    Some("Battleoids"),
    None,
    Some("PsyOps"),
    Some("Commandos"),
    Some("Hackers"),
    Some("CommandCenter"),
    Some("Magazine"),
];

/// A cell without a line: the sheet's word for a silent one.
const BLANK: &str = "BLANK";

/// The report of a game of version 1.3, which tells what happened
/// (original bugs 73, 74, 75 and 192, plan row 10.23). It draws from its own
/// copy of the battle's stream; the capture goes on from the original's
/// ([`report_with`]) in both versions.
pub fn report_v13(record: &GroundRecord, attacker: bool, tables: &RadioTables) -> Vec<String> {
    let mut rng = record.rng.clone();
    let mut roll = |lo: i64, hi: i64| rng.range_i64(lo, hi);
    let mut out: Vec<String> = Vec::new();
    let (me, them) = if attacker { (0, 1) } else { (1, 0) };
    let mine = if attacker {
        record.result
    } else {
        -record.result
    };
    // An attacker who moved nothing has lost, and a defender who held has not.
    let lost = mine < 0 || (mine == 0 && attacker);
    out.push(
        tables
            .intro
            .get(roll(0, 6), i64::from(!attacker))
            .to_owned(),
    );
    // The plans, each by its name.
    let col = roll(0, 2) + if lost { 2 } else { 0 };
    if let Some(row) = plan_row(&tables.listener_plan, record.plans[me]) {
        out.push(tables.listener_plan.get(row, col).to_owned());
    }
    if let Some(row) = plan_row(&tables.opponent_plan, record.plans[them]) {
        let col = i64::from(!lost);
        out.push(tables.opponent_plan.get(row, col).to_owned());
    }
    let events = events_v13(record, attacker);
    // Up to two events, and the troops for the rest, as in the original, whose
    // draw can tell of the same event twice.
    let units_first = roll(0, 6) > 2;
    let mut told = 0;
    while told < 2 && told < events.len() {
        let left = i64::try_from(events.len() - told).unwrap_or(1);
        let Some(&(row, theirs)) = usize::try_from(roll(0, left))
            .ok()
            .and_then(|i| events.get(i))
        else {
            break;
        };
        let col = roll(0, 3) + if theirs { 3 } else { 0 };
        out.push(tables.events.get(row, col).to_owned());
        told += 1;
    }
    let col = roll(0, 3) + if lost { 3 } else { 0 };
    let units = unit_line(record, me, &tables.by_unit_type, col);
    let species = i64::try_from(record.species[me]).unwrap_or(i64::MAX);
    let col = roll(0, 2) + if lost { 2 } else { 0 };
    let species = Some(tables.by_species.get(species, col)).filter(|t| speaks(t));
    let troops = if units_first {
        [units, species]
    } else {
        [species, units]
    };
    let troops = troops.into_iter().flatten().take(2 - told);
    out.extend(troops.map(str::to_owned));
    let col = match mine {
        0 => 2,
        _ => i64::from(lost),
    };
    out.push(tables.win_lose_draw.get(roll(0, 6), col).to_owned());
    // How it ended: a campaign's end has three lines for each side, and so
    // has ground that changed hands.
    let (row, col) = match record.result {
        CONQUERED => (4, roll(0, 3) + if attacker { 0 } else { 3 }),
        REPULSED => (3, roll(0, 3) + if attacker { 0 } else { 3 }),
        0 => (1, roll(0, 6)),
        _ => (0, roll(0, 3) + if lost { 3 } else { 0 }),
    };
    out.push(tables.results.get(row, col).to_owned());
    out
}

/// Whether a cell has a line.
fn speaks(tag: &str) -> bool {
    !tag.is_empty() && tag != BLANK && tag != ERROR
}

/// A plan's row, by its name; `None` for one the sheet has no row for.
fn plan_row(table: &Tags, plan: usize) -> Option<i64> {
    let (_, code) = PLANS.get(plan)?.split_once('_')?;
    let (_, name) = PLAN_ROWS.iter().find(|p| p.0 == code)?;
    table.row(name)
}

/// The line on side `me`'s most numerous type of unit that has one; of as
/// many the stronger, then the earlier.
fn unit_line<'a>(record: &GroundRecord, me: usize, table: &'a Tags, col: i64) -> Option<&'a str> {
    let kinds = &record.before[me].kinds;
    let mut order: Vec<usize> = (0..kinds.len()).filter(|&k| kinds[k].0 > 0).collect();
    order.sort_by_key(|&k| std::cmp::Reverse(kinds[k]));
    order.into_iter().find_map(|k| {
        let row = table.row(UNIT_ROWS[k]?)?;
        Some(table.get(row, col)).filter(|t| speaks(t))
    })
}

/// What can be told of a battle in version 1.3: each event's row, and whether
/// it is said of the listener's opponent.
fn events_v13(record: &GroundRecord, attacker: bool) -> Vec<(i64, bool)> {
    let mut out = Vec::new();
    // Each event of the listener's side, then of the opponent's.
    for theirs in [false, true] {
        let side = usize::from(attacker == theirs);
        let foe = 1 - side;
        // The side's own shots: what missed or was stopped is on the record of
        // the side they were fired at.
        let fired = f64::from(record.tallies[side].fired);
        let at = record.tallies[foe];
        let hit = fired - f64::from(at.missed);
        let [own, other] = [side, foe].map(|i| record.before[i].strength);
        let many = |times: i64| other > 0 && other >= own.saturating_mul(times);
        // A planet and a battleground as the original has them.
        let harsh = |i: usize| record.rating[i] - 2 >= 4;
        let poor = |i: usize| u32::from(record.battleground[i] as i16 as u16) > 1;
        let set = [
            (CANNOT_HIT, f64::from(at.missed) > fired * 0.95),
            (CANNOT_DAMAGE, f64::from(at.stopped) > hit * 0.95),
            (GROSSLY_OUTNUMBERED, many(3)),
            (OUTNUMBERED, many(2) && !many(3)),
            (HOSTILE, harsh(side) && !harsh(foe)),
            (BATTLEGROUND, !poor(side) && poor(foe)),
        ];
        for (event, _) in set.into_iter().filter(|e| e.1) {
            out.extend(i64::try_from(event).ok().map(|row| (row, theirs)));
        }
    }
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

    /// A table whose every cell names its table, row and column.
    fn tags(name: &str, rows: usize, columns: usize) -> Tags {
        Tags {
            columns,
            rows: (0..rows)
                .map(|r| (0..columns).map(|c| format!("{name}{r}.{c}")).collect())
                .collect(),
            keys: Vec::new(),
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

    /// The tables with the sheet's row names, the species' lines blank.
    fn named() -> RadioTables {
        let mut t = tables();
        let plans: Vec<String> = PLAN_ROWS.iter().map(|p| p.1.to_owned()).collect();
        t.listener_plan.keys = plans.clone();
        t.opponent_plan.keys = plans;
        t.by_unit_type.keys = UNIT_ROWS.iter().flatten().map(|&u| u.into()).collect();
        for cell in t.by_species.rows.iter_mut().flatten() {
            *cell = BLANK.into();
        }
        t
    }

    /// [`even`] with the strengths the sides came with and the kinds of
    /// units `[attacker, defender]` had.
    fn came(strength: [i64; 2], kinds: [&[(usize, usize, i64)]; 2]) -> GroundRecord {
        let mut b = even();
        for side in 0..2 {
            b.before[side].strength = strength[side];
            for &(kind, n, worth) in kinds[side] {
                b.before[side].kinds[kind] = (n, worth);
            }
        }
        b
    }

    /// Every line heard of `table` over many dice, without its roll.
    fn heard(b: &GroundRecord, attacker: bool, table: char) -> Vec<(i64, i64)> {
        let t = named();
        let mut all = std::collections::BTreeSet::new();
        for seed in 0..200 {
            let mut b = b.clone();
            b.rng = GameRng::new(seed);
            for tag in report_v13(&b, attacker, &t) {
                assert_ne!(tag, ERROR);
                if let Some(at) = tag.strip_prefix(table) {
                    let (row, col) = at.split_once('.').unwrap();
                    all.insert((row.parse().unwrap(), col.parse().unwrap()));
                }
            }
        }
        all.into_iter().collect()
    }

    fn columns(row: i64, of: std::ops::Range<i64>) -> Vec<(i64, i64)> {
        of.map(|c| (row, c)).collect()
    }

    #[test]
    fn who_lost_hears_losing_lines_in_1_3() {
        // The result, who listens, and whether they lost.
        for (result, attacker, lost) in [
            (2, true, false),
            (2, false, true),
            (-2, true, true),
            (-2, false, false),
            (0, true, true),
            (0, false, false),
            (CONQUERED, true, false),
            (CONQUERED, false, true),
            (REPULSED, true, true),
            (REPULSED, false, false),
        ] {
            let units: &[(usize, usize, i64)] = &[(unit::ARMOR, 3, 30)];
            let mut b = came([100, 100], [units; 2]);
            b.result = result;
            let of = (result, attacker);
            let plan = heard(&b, attacker, 'L');
            let at = i64::from(lost) * 2;
            // Massed Assault against Pronged Attack.
            let row = if attacker { 0 } else { 2 };
            assert_eq!(plan, columns(row, at..at + 2), "{of:?}");
            let other = heard(&b, attacker, 'O');
            assert_eq!(other, [(2 - row, i64::from(!lost))], "{of:?}");
            let at = i64::from(lost) * 3;
            assert_eq!(heard(&b, attacker, 'U'), columns(3, at..at + 3), "{of:?}");
            let end = heard(&b, attacker, 'R');
            let side = if attacker { 0 } else { 3 };
            let want = match result {
                CONQUERED => columns(4, side..side + 3),
                REPULSED => columns(3, side..side + 3),
                0 => columns(1, 0..6),
                _ => columns(0, at..at + 3),
            };
            assert_eq!(end, want, "{of:?}");
            let col = match (result, lost) {
                (0, _) => 2,
                (_, lost) => i64::from(lost),
            };
            assert!(heard(&b, attacker, 'W').iter().all(|w| w.1 == col));
            // The original tells every loser of land that it gained some.
            if result.abs() == 2 {
                let end = report(&b, attacker, &named()).pop().unwrap();
                assert!(end.starts_with("R0.") && *end < *"R0.3", "{end}");
            }
        }
    }

    #[test]
    fn outnumbered_goes_by_the_strengths_that_came_in_1_3() {
        for (strength, want) in [
            ([100, 100], None),
            ([0, 0], None),
            ([100, 199], None),
            ([100, 200], Some((OUTNUMBERED, true))),
            ([100, 299], Some((OUTNUMBERED, true))),
            ([100, 300], Some((GROSSLY_OUTNUMBERED, true))),
            ([0, 5], Some((GROSSLY_OUTNUMBERED, true))),
            ([250, 100], Some((OUTNUMBERED, false))),
            ([900, 100], Some((GROSSLY_OUTNUMBERED, false))),
        ] {
            let mut b = came(strength, [&[]; 2]);
            // What is left says nothing of who was outnumbered.
            b.strength = [1, 900];
            for attacker in [true, false] {
                let want = want.map_or(Vec::new(), |(row, side)| {
                    let at = if side == attacker { 0 } else { 3 };
                    columns(row as i64, at..at + 3)
                });
                assert_eq!(heard(&b, attacker, 'E'), want, "{strength:?} {attacker}");
            }
            // The original always has one, by what is left.
            let old = report(&b, true, &named());
            assert!(old.iter().any(|t| t.starts_with("E2.")), "{old:?}");
        }
    }

    #[test]
    fn misses_are_said_of_the_side_that_fired_in_1_3() {
        let tally = |fired, missed, stopped| Tally {
            fired,
            missed,
            stopped,
            wounded: 0,
            killed: 0,
        };
        // The attacker's 100 shots, of which 96 miss the defender, who fires
        // 10 and misses with 5.
        let mut b = came([1, 1], [&[]; 2]);
        b.tallies = [tally(100, 5, 0), tally(10, 96, 0)];
        assert_eq!(heard(&b, true, 'E'), columns(CANNOT_HIT as i64, 0..3));
        assert_eq!(heard(&b, false, 'E'), columns(CANNOT_HIT as i64, 3..6));
        // 95 of 100 is not enough.
        b.tallies[1].missed = 95;
        assert!(heard(&b, true, 'E').is_empty());
        // Half hit, and armor stops nearly all of them.
        b.tallies = [tally(100, 5, 1), tally(10, 50, 48)];
        assert_eq!(heard(&b, true, 'E'), columns(CANNOT_DAMAGE as i64, 0..3));
        assert_eq!(heard(&b, false, 'E'), columns(CANNOT_DAMAGE as i64, 3..6));
        // Nobody fired: nothing to tell.
        b.tallies = [Tally::default(); 2];
        assert!(heard(&b, true, 'E').is_empty());
    }

    #[test]
    fn the_planet_is_said_of_the_right_side_in_1_3() {
        let mut b = came([1, 1], [&[]; 2]);
        b.rating = [6, 3];
        assert_eq!(heard(&b, true, 'E'), columns(HOSTILE as i64, 0..3));
        assert_eq!(heard(&b, false, 'E'), columns(HOSTILE as i64, 3..6));
        b.rating = [3, 3];
        b.battleground = [4, 1];
        assert_eq!(heard(&b, false, 'E'), columns(BATTLEGROUND as i64, 0..3));
        assert_eq!(heard(&b, true, 'E'), columns(BATTLEGROUND as i64, 3..6));
    }

    #[test]
    fn a_plan_is_found_by_its_name_in_1_3() {
        use moo3_data::rules::ground::{ATTACK_PLANS, PLANS};
        for (plan, code) in PLANS.iter().enumerate() {
            let attacker = plan < ATTACK_PLANS;
            let mut b = even();
            b.plans[usize::from(!attacker)] = plan;
            let name = code.split_once('_').unwrap().1;
            let row = PLAN_ROWS.iter().position(|p| p.0 == name);
            let want = row.map(|r| r as i64);
            // Massed Force and Surrender have no line.
            assert_eq!(want.is_none(), ["MF", "S"].contains(&name));
            let rows = |table| {
                let mine = attacker == (table == 'L');
                let mut all: Vec<_> = heard(&b, mine, table).iter().map(|l| l.0).collect();
                all.dedup();
                all
            };
            let want: Vec<i64> = want.into_iter().collect();
            assert_eq!(rows('L'), want, "{code}");
            assert_eq!(rows('O'), want, "{code}");
        }
    }

    #[test]
    fn the_troops_told_of_are_the_listeners_most_numerous_in_1_3() {
        let units = |kinds: &[(usize, usize, i64)]| {
            let b = came([1, 1], [kinds, &[(unit::HACKER, 50, 5)]]);
            let mut rows: Vec<_> = heard(&b, true, 'U').iter().map(|u| u.0).collect();
            rows.dedup();
            // One line of them at most.
            for seed in 0..50 {
                let mut b = b.clone();
                b.rng = GameRng::new(seed);
                let r = report_v13(&b, true, &named());
                assert!(r.iter().filter(|t| t.starts_with('U')).count() < 2);
                assert!(r.iter().all(|t| t != BLANK && !t.starts_with('S')), "{r:?}");
            }
            rows
        };
        assert_eq!(units(&[(unit::INFANTRY, 2, 90), (unit::ARMOR, 3, 9)]), [3]);
        // As many: the stronger, then the earlier.
        assert_eq!(units(&[(unit::INFANTRY, 3, 8), (unit::ARMOR, 3, 9)]), [3]);
        assert_eq!(units(&[(unit::MARINE, 3, 9), (unit::ARMOR, 3, 9)]), [1]);
        // Militia have no line, so the next speak; alone, nobody does.
        assert_eq!(units(&[(unit::MILITIA, 9, 9), (unit::MAGAZINE, 1, 1)]), [9]);
        assert!(units(&[(unit::MILITIA, 9, 9)]).is_empty());
        assert!(units(&[]).is_empty());
        // With a line for the species, it is the listener's.
        let mut b = came([1, 1], [&[]; 2]);
        b.species = [4, 7];
        let t = RadioTables {
            by_species: tags("S", 15, 4),
            ..named()
        };
        for (attacker, row) in [(true, "S4."), (false, "S7.")] {
            let r = report_v13(&b, attacker, &t);
            assert!(r.iter().any(|t| t.starts_with(row)), "{r:?}");
        }
    }

    /// The report leaves the record's stream alone, and the capture goes on
    /// from the original's.
    #[test]
    fn the_report_of_1_3_moves_no_dice() {
        let b = even();
        let was = b.clone();
        report_v13(&b, true, &named());
        assert_eq!(b, was);
    }
}
