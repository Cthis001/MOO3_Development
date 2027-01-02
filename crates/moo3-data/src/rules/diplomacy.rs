//! `BaseRelations.txt`: how empires feel about each other before anything
//! happens between them, and the constants that move those feelings each
//! turn; `ForeignRelations.txt`: the messages empires send each other.
//! The original loads both in `0x5bf110`; see
//! `docs/reverse-engineering/diplomacy.md`.
//!
//! The original reads these tables by position (column, then row), not by
//! heading, and takes every digit of a cell, whatever stands between
//! ([`all_digits`]). Five cells of `GovBaseRel` start with an en dash instead
//! of a minus sign, which it passes over, so they count as above 0.

use super::RuleSet;
use crate::error::Result;
use crate::modifier::{parse_one, Modifier};

pub const FILE: &str = "BaseRelations";
pub const FOREIGN_FILE: &str = "ForeignRelations";
/// Kinds of message (`ForeignRelations` rows, `EstablishEmbassy` to
/// `Exhange Items`).
pub const MESSAGE_KINDS: usize = 34;

/// Species families in `SpeciesBaseRel` (the original reads 21 by 21; the
/// sheet has 20, the rest read as 0).
pub const SPECIES: usize = 21;
/// Governments in `GovBaseRel`.
pub const GOVERNMENTS: usize = 11;
/// Bands of the relation bar and of casus belli, `Feud` to `Solidarity`.
pub const BANDS: usize = 17;

/// One kind of message (a `ForeignRelations` row, `0x40` bytes at
/// `0x9d91f4`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MessageRules {
    /// The row heading, e.g. `Declare War`.
    pub name: String,
    /// `CRMinAsk`, `CRMaxAsk`: the relation within which an empire asks.
    pub cr_min_ask: i64,
    pub cr_max_ask: i64,
    /// `CBMinAsk`, `CBMaxAsk`: the casus belli within which it asks.
    pub cb_min_ask: i64,
    pub cb_max_ask: i64,
    /// `AskingCheck`.
    pub asking_check: i64,
    /// `LottryWt`: how likely the AI is to pick this message.
    pub lottery: i64,
    /// `MaxRefuse`, `MaxNoAns`, `MaxStall`, `MaxCounter`: the reply roll's
    /// bands.
    pub max_refuse: i64,
    pub max_no_answer: i64,
    pub max_stall: i64,
    pub max_counter: i64,
    /// `OfferMods`: applied when the message is sent.
    pub offer: Vec<Modifier>,
    /// `ReceiveMods`: applied to the empire that receives it.
    pub receive: Vec<Modifier>,
    /// `AcceptMods`: applied when it is accepted.
    pub accept: Vec<Modifier>,
    /// `OngoingMods`: applied each turn while it is in force.
    pub ongoing: Vec<Modifier>,
}

/// A `TradeAgreementValues` column: `Economic` or `Research`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TradeTerms {
    /// `MinimumMaxValue`: an agreement's size is a multiple of this.
    pub min_max_value: i64,
    pub base: f64,
    pub same_species: f64,
    pub same_series: f64,
    pub share_system: f64,
    pub one_jump_away: f64,
    /// `StartingValue`: how far an agreement starts from paying (-0.1).
    pub starting: f64,
    pub improvement_req: f64,
}

/// A `DeclareWarChecks` row: when the AI may declare war.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WarCheck {
    pub cb_min: i64,
    pub cb_max: i64,
    pub asking_check: i64,
    /// `FailMods`: applied when the check fails.
    pub fail: Vec<Modifier>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiplomacyRules {
    /// Not from the tables: an earlier build's rule, on only while a saved
    /// turn of its day is played again (`moo3_sim::PastRules`).
    pub gifts_cost_giver: bool,
    /// Another: a gift is done once read, and nobody can answer it.
    pub gifts_take_no_answer: bool,
    /// Another: `Increase Sanctions to Embargo` rolls the modifiers of its own
    /// row, not those of `Impose Embargo`. On in version 1.3 too.
    pub raised_sanctions_own_row: bool,
    /// Another: a war that lapses leaves its declaration held.
    pub ended_wars_stay_declared: bool,
    /// Not from the tables either: a rule of version 1.3, on only in a game of
    /// it. What a demand asks for sours the relation as it is read.
    pub demands_sour: bool,
    /// Another of 1.3: what sanctions, an embargo and an open border do to trade goes
    /// by what is in force between two empires (`moo3_sim::diplomacy::Relation::trade_share`).
    pub sanctions_act: bool,
    /// Another of version 1.3: a gift is handed over once and only when it is
    /// accepted, with what a counter-offer to it asks for.
    pub gifts_need_a_yes: bool,
    /// `SpeciesBaseRel`, `[column][row]`: the relation an empire of the
    /// column's species family starts with towards one of the row's.
    pub species: Vec<[i64; SPECIES]>,
    /// `GovBaseRel`, `[column][row]` by government, as the original reads it:
    /// a cell that starts with an en dash is above 0.
    pub government: [[i64; GOVERNMENTS]; GOVERNMENTS],
    /// The same with such a cell as 0, as earlier builds read it.
    pub government_cut: [[i64; GOVERNMENTS]; GOVERNMENTS],
    /// `RelationBar`: lowest relation of each band.
    pub relation_bar: [i64; BANDS],
    /// `CasusBelli`: lowest casus belli of each band.
    pub casus_belli: [i64; BANDS],
    /// `RelationsGravitation`: how far a value drifts, by a roll of 1 to 10.
    pub gravitation: [i64; 10],
    /// `LapseParams` `PreLapse`: turns of war before it can lapse.
    pub pre_lapse: i64,
    /// `LapseParams` `PostLapse`: the war counter after a lapse.
    pub post_lapse: i64,
    /// `ForeignRelations`, one per kind of message.
    pub messages: Vec<MessageRules>,
    /// `OathBreaker`: `Standard`, then `Justified`. Applied every turn to
    /// an empire that declared war, by how it did.
    pub oath_breaker: [Vec<Modifier>; 2],
    /// `ForeignRelations` `MoralOutrage`, by row (`EndEnforcedPeace`,
    /// `CulturalGenocide`, ...): `NonSenate`, `Senate`, `SenateBanned`.
    pub moral_outrage: Vec<[Vec<Modifier>; 3]>,
    /// `DeclareWarChecks`: `Goaded` to `MeansWarCount`.
    pub war_checks: Vec<WarCheck>,
    /// `EmphasisModifiers` `BaseValue`: `Beg` to `Demand`. All 0 with
    /// the shipped file, whose table has no column.
    pub emphasis: [i64; 7],
    /// `MinTradeAmt`: what a computer empire gives in an exchange, in
    /// percent of what it asks for, by the relation's band.
    pub min_trade: [i64; BANDS],
    /// `MissedByModifier` `CRmult`: how much of the emphasis counts, by
    /// how far the reply roll missed it (0 to 6).
    pub missed_by: [f64; 7],
    /// `EmphasisModifiers` and `MissedByModifier` as their sheet means them,
    /// whatever line the heading stands on: what version 1.3 reads.
    pub tone: [i64; 7],
    pub tone_missed: [f64; 7],
    /// `WarLossValues` `Factor`: `Troops`, `Hull Size`, `Population`,
    /// `Univalue`, `Planets`, `VictimMult`, `EnemyOfEnemyMult`.
    pub war_loss: [f64; 7],
    /// `WarLossValues` `MeansWar`: the first five rows.
    pub war_loss_means_war: [f64; 5],
    /// `TradeAgreementValues`: economic, then research.
    pub trade: [TradeTerms; 2],
    /// `SenateSanctions` (`+0x8e0`, by column): for `Sanctions`,
    /// `IncreaseSanctions`, `Embargo`, `EndTradeAgreements` and
    /// `DissolveTreaties`, the `AskingCheck` and `LottryWt` the AI uses
    /// against an empire the senate punishes, `Voting` then `Lottery`,
    /// `Non-Voting` then `NVLottery`.
    pub senate_sanctions: [[i64; 5]; 4],
    /// `TradePronounce` `CRmin`: the least relation to promise the end of
    /// an embargo in favour of sanctions, of an embargo, of sanctions and
    /// of tribute. (`CRmax` is never read.)
    pub promise_relation: [i64; 4],
    /// `Trade3rdPartyPronounce`: promises about a third empire, by kind of
    /// message from `Impose Sanctions` (6) to `Declare War` (14).
    pub third_party: Vec<ThirdPartyPromise>,
}

/// A row of `Trade3rdPartyPronounce`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThirdPartyPromise {
    /// The least and most relation between the promiser and the third
    /// empire, the empire it promises to and the third, and the two of
    /// them.
    pub relation: [[i64; 2]; 3],
    /// `ModsCiv1Civ2`: on the promiser's relation with the other.
    pub between: Vec<Modifier>,
    /// `ModsCiv3Civ1`: on the third empire's relation with the empire the
    /// promise was made to.
    pub third: Vec<Modifier>,
}

impl Default for DiplomacyRules {
    fn default() -> Self {
        Self {
            gifts_cost_giver: false,
            gifts_take_no_answer: false,
            raised_sanctions_own_row: false,
            ended_wars_stay_declared: false,
            demands_sour: false,
            sanctions_act: false,
            gifts_need_a_yes: false,
            species: vec![[0; SPECIES]; SPECIES],
            government: [[0; GOVERNMENTS]; GOVERNMENTS],
            government_cut: [[0; GOVERNMENTS]; GOVERNMENTS],
            relation_bar: [0; BANDS],
            casus_belli: [0; BANDS],
            gravitation: [0; 10],
            pre_lapse: 0,
            post_lapse: 0,
            messages: vec![MessageRules::default(); MESSAGE_KINDS],
            oath_breaker: [Vec::new(), Vec::new()],
            moral_outrage: Vec::new(),
            war_checks: vec![WarCheck::default(); 6],
            emphasis: [0; 7],
            min_trade: [0; BANDS],
            missed_by: [0.0; 7],
            tone: [0; 7],
            tone_missed: [0.0; 7],
            war_loss: [0.0; 7],
            war_loss_means_war: [0.0; 5],
            trade: Default::default(),
            senate_sanctions: [[0; 5]; 4],
            promise_relation: [0; 4],
            third_party: Vec::new(),
        }
    }
}

/// C `atoi`: leading blanks, an optional sign, then digits; anything else
/// stops the number, and no digits at all is 0.
pub fn atoi(s: &str) -> i64 {
    let s = s.trim_start();
    let (neg, rest) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let mut v: i64 = 0;
    for b in rest.bytes() {
        if !b.is_ascii_digit() {
            break;
        }
        v = v.saturating_mul(10).saturating_add(i64::from(b - b'0'));
    }
    if neg {
        -v
    } else {
        v
    }
}

/// A whole number as the original reads one (`0x6e70c0`): leading blanks, a
/// sign, then every digit there is. Any other character is passed over
/// rather than ending the number, so `-1.5` is -15 and `0.5` is 5.
pub fn all_digits(s: &str) -> i64 {
    let s = s.trim_start_matches(' ');
    let v = s.bytes().filter(u8::is_ascii_digit).fold(0i32, |v, b| {
        v.wrapping_mul(10).wrapping_add(i32::from(b - b'0'))
    });
    i64::from(if s.starts_with('-') {
        v.wrapping_neg()
    } else {
        v
    })
}

/// Cell at `column`, `row` by position, read with [`atoi`].
fn cell(table: &crate::sheet::Table, column: usize, row: usize) -> i64 {
    table
        .rows
        .get(row)
        .and_then(|r| r.cells.get(column))
        .map_or(0, |c| atoi(c))
}

/// A modifier list cell. As in the original (`0x418960`), an item that
/// does not parse is skipped and the rest kept.
pub fn modifiers(cell: &str) -> Vec<Modifier> {
    cell.split(',')
        .map(str::trim)
        .filter(|i| !i.is_empty())
        .filter_map(|i| parse_one(i).ok())
        .collect()
}

fn text(table: &crate::sheet::Table, column: usize, row: usize) -> &str {
    table
        .rows
        .get(row)
        .and_then(|r| r.cells.get(column))
        .map_or("", String::as_str)
}

/// `ForeignRelations.txt`. Its main table is read by column heading and
/// row position; the small tables by position.
fn load_foreign(set: &RuleSet, d: &mut DiplomacyRules) {
    let Some(sheet) = set.sheet(FOREIGN_FILE) else {
        return;
    };
    if let Some(t) = sheet.table("ForeignRelations") {
        let col = |h: &str| t.column(h);
        let num = |h: &str, row: usize| col(h).map_or(0, |c| cell(t, c, row));
        let list =
            |h: &str, row: usize| col(h).map_or_else(Vec::new, |c| modifiers(text(t, c, row)));
        for (row, m) in d.messages.iter_mut().enumerate() {
            *m = MessageRules {
                name: t.rows.get(row).map_or_else(String::new, |r| r.key.clone()),
                cr_min_ask: num("CRMinAsk", row),
                cr_max_ask: num("CRMaxAsk", row),
                cb_min_ask: num("CBMinAsk", row),
                cb_max_ask: num("CBMaxAsk", row),
                asking_check: num("AskingCheck", row),
                lottery: num("LottryWt", row),
                max_refuse: num("MaxRefuse", row),
                max_no_answer: num("MaxNoAns", row),
                max_stall: num("MaxStall", row),
                max_counter: num("MaxCounter", row),
                offer: list("OfferMods", row),
                receive: list("ReceiveMods", row),
                accept: list("AcceptMods", row),
                ongoing: list("OngoingMods", row),
            };
        }
    }
    if let Some(t) = sheet.table("OathBreaker") {
        d.oath_breaker = [modifiers(text(t, 0, 0)), modifiers(text(t, 1, 0))];
    }
    if let Some(t) = sheet.table("MoralOutrage") {
        d.moral_outrage = (0..t.rows.len())
            .map(|row| {
                [
                    modifiers(text(t, 0, row)),
                    modifiers(text(t, 1, row)),
                    modifiers(text(t, 2, row)),
                ]
            })
            .collect();
    }
    if let Some(t) = sheet.table("DeclareWarChecks") {
        for (row, w) in d.war_checks.iter_mut().enumerate() {
            *w = WarCheck {
                cb_min: cell(t, 0, row),
                cb_max: cell(t, 1, row),
                asking_check: cell(t, 2, row),
                fail: modifiers(text(t, 3, row)),
            };
        }
    }
    if let Some(t) = sheet.table("SenateSanctions") {
        for (col, c) in d.senate_sanctions.iter_mut().enumerate() {
            for (row, v) in c.iter_mut().enumerate() {
                *v = cell(t, col, row);
            }
        }
    }
    if let Some(t) = sheet.table("TradePronounce") {
        for (row, v) in d.promise_relation.iter_mut().enumerate() {
            *v = cell(t, 0, row);
        }
    }
    if let Some(t) = sheet.table("Trade3rdPartyPronounce") {
        let row = |row| ThirdPartyPromise {
            relation: [0, 2, 4].map(|c| [cell(t, c, row), cell(t, c + 1, row)]),
            between: modifiers(text(t, 6, row)),
            third: modifiers(text(t, 7, row)),
        };
        d.third_party = (0..t.rows.len()).map(row).collect();
    }
    // These two have their column's heading on the `RowHeadingsStart` line,
    // so to the original's reader (`0x6f5670`) they have no columns and no
    // cell of them is found (`0x6f63b0`): all stays 0, and how an offer is
    // worded never counts. Version 1.3 reads them all the same.
    if let Some(t) = sheet.table("EmphasisModifiers") {
        for (row, v) in d.tone.iter_mut().enumerate() {
            *v = cell(t, 0, row);
        }
    }
    if let Some(t) = sheet.table("MissedByModifier") {
        for (row, v) in d.tone_missed.iter_mut().enumerate() {
            *v = crate::sheet::parse_number(text(t, 0, row)).unwrap_or(0.0);
        }
    }
    let filled = |name| sheet.table(name).filter(|t| !t.columns.is_empty());
    if let Some(t) = filled("EmphasisModifiers") {
        for (row, v) in d.emphasis.iter_mut().enumerate() {
            *v = cell(t, 0, row);
        }
    }
    if let Some(t) = sheet.table("MinTradeAmt") {
        for (row, v) in d.min_trade.iter_mut().enumerate() {
            *v = cell(t, 0, row);
        }
    }
    if let Some(t) = sheet.table("TradeAgreementValues") {
        for (c, terms) in d.trade.iter_mut().enumerate() {
            let n = |r: usize| crate::sheet::parse_number(text(t, c, r)).unwrap_or(0.0);
            *terms = TradeTerms {
                min_max_value: cell(t, c, 0),
                base: n(1),
                same_species: n(2),
                same_series: n(3),
                share_system: n(4),
                one_jump_away: n(5),
                starting: n(6),
                improvement_req: n(7),
            };
        }
    }
    if let Some(t) = filled("MissedByModifier") {
        for (row, v) in d.missed_by.iter_mut().enumerate() {
            *v = crate::sheet::parse_number(text(t, 0, row)).unwrap_or(0.0);
        }
    }
}

/// The files are optional: without them every value is 0.
pub fn load(set: &RuleSet) -> Result<DiplomacyRules> {
    let mut d = DiplomacyRules::default();
    load_foreign(set, &mut d);
    let Some(sheet) = set.sheet(FILE) else {
        return Ok(d);
    };
    if let Some(t) = sheet.table("SpeciesBaseRel") {
        for (c, col) in d.species.iter_mut().enumerate() {
            for (r, v) in col.iter_mut().enumerate() {
                *v = cell(t, c, r);
            }
        }
    }
    if let Some(t) = sheet.table("GovBaseRel") {
        for c in 0..GOVERNMENTS {
            for r in 0..GOVERNMENTS {
                d.government[c][r] = all_digits(text(t, c, r));
                d.government_cut[c][r] = cell(t, c, r);
            }
        }
    }
    if let Some(t) = sheet.table("RelationBar") {
        for (r, v) in d.relation_bar.iter_mut().enumerate() {
            *v = cell(t, 0, r);
        }
    }
    if let Some(t) = sheet.table("CasusBelli") {
        for (r, v) in d.casus_belli.iter_mut().enumerate() {
            *v = cell(t, 0, r);
        }
    }
    if let Some(t) = sheet.table("RelationsGravitation") {
        for (r, v) in d.gravitation.iter_mut().enumerate() {
            *v = cell(t, 0, r);
        }
    }
    if let Some(t) = sheet.table("LapseParams") {
        d.pre_lapse = cell(t, 0, 0);
        d.post_lapse = cell(t, 0, 1);
    }
    if let Some(t) = sheet.table("WarLossValues") {
        let number = |c: usize, r: usize| crate::sheet::parse_number(text(t, c, r)).unwrap_or(0.0);
        for (r, v) in d.war_loss.iter_mut().enumerate() {
            *v = number(0, r);
        }
        for (r, v) in d.war_loss_means_war.iter_mut().enumerate() {
            *v = number(1, r);
        }
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::Spreadsheet;

    #[test]
    fn atoi_reads_like_c() {
        assert_eq!(atoi("+4"), 4);
        assert_eq!(atoi("-12"), -12);
        assert_eq!(atoi(" 7x"), 7);
        assert_eq!(atoi("\u{2013}5"), 0);
        assert_eq!(atoi(""), 0);
        let read = ["-1.5", "0.5", " +12", "7x", "", "-", "\u{2013}5"].map(all_digits);
        assert_eq!(read, [-15, 5, 12, 7, 0, 0, 5]);
    }

    #[test]
    fn an_en_dash_in_the_governments_table_is_no_minus() {
        let text = "TableStart\tGovBaseRel\n\
                    ColumnHeadingsStart\tA\tB\n\
                    RowHeadingsStart\n\
                    A\t-8\t\u{2013}2\n\
                    B\t+4\t\u{2013}5\n\
                    TableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(FILE, text).unwrap());
        let d = load(&set).unwrap();
        assert_eq!(d.government[0][..2], [-8, 4]);
        assert_eq!(d.government[1][..2], [2, 5]);
        assert_eq!(d.government_cut[0][..2], [-8, 4]);
        assert_eq!(d.government_cut[1][..2], [0, 0]);
    }

    #[test]
    fn tables_read_by_position() {
        let text = "TableStart\tSpeciesBaseRel\n\
                    ColumnHeadingsStart\tA\tB\n\
                    RowHeadingsStart\n\
                    A\t1\t2\n\
                    B\t3\t4\n\
                    TableEnd\n\
                    TableStart\tLapseParams\n\
                    ColumnHeadingsStart\tValue\n\
                    RowHeadingsStart\n\
                    PreLapse\t4\n\
                    PostLapse\t5\n\
                    TableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(FILE, text).unwrap());
        let d = load(&set).unwrap();
        // Column A, row B.
        assert_eq!(d.species[0][1], 3);
        assert_eq!(d.species[1][0], 2);
        assert_eq!(d.species[20][20], 0);
        assert_eq!((d.pre_lapse, d.post_lapse), (4, 5));
    }

    /// A table whose headings stand on the `RowHeadingsStart` line has no
    /// columns to the original's reader, so no cell of it is ever found.
    #[test]
    fn a_table_without_column_headings_gives_nothing() {
        let read = |columns: &str, rows: &str| {
            let table = |name: &str, first: &str| {
                format!(
                    "TableStart\t{name}\nColumnHeadingsStart\t{columns}\n\
                     RowHeadingsStart\t{rows}\nA\t{first}\nB\t3\nTableEnd\n"
                )
            };
            let text = table("EmphasisModifiers", "60") + &table("MissedByModifier", "0.5");
            let mut set = RuleSet::default();
            set.insert(Spreadsheet::parse_str(FOREIGN_FILE, &text).unwrap());
            let d = load(&set).unwrap();
            // Version 1.3 reads them wherever the heading stands.
            assert_eq!((d.tone[0], d.tone[1]), (60, 3));
            assert_eq!((d.tone_missed[0], d.tone_missed[1]), (0.5, 3.0));
            (d.emphasis, d.missed_by)
        };
        assert_eq!(read("", "Value"), ([0; 7], [0.0; 7]));
        let (emphasis, missed_by) = read("Value", "");
        assert_eq!((emphasis[0], emphasis[1]), (60, 3));
        assert_eq!((missed_by[0], missed_by[1]), (0.5, 3.0));
    }

    #[test]
    fn messages_read_by_heading() {
        let text = "TableStart\tForeignRelations\n\
                    ColumnHeadingsStart\tUnicode\tCRMinAsk\tOfferMods\tReceiveMods\n\
                    RowHeadingsStart\n\
                    Hello\tDPHello\t-5\t\"DiploPts+=(-3:2), MeansWar+=1, bad\"\tCRDipGone+=-30\n\
                    TableEnd\n\
                    TableStart\tOathBreaker\n\
                    ColumnHeadingsStart\tStandard\tJustified\n\
                    RowHeadingsStart\n\
                    Penalty\tBaseCore+=-5\tBaseCore+=-3\n\
                    TableEnd\n\
                    TableStart\tMoralOutrage\n\
                    ColumnHeadingsStart\tNonSenate\tSenate\tSenateBanned\n\
                    RowHeadingsStart\n\
                    EndPeace\tCRDipGon+=-4\tCRDipGon+=-6\tCRDipGon+=-6\n\
                    Genocide\tCRDipGon+=-1\t\"CRTreaty+=-2,CRDipGon+=-2\"\tCRDipGon+=-3\n\
                    TableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(FOREIGN_FILE, text).unwrap());
        let d = load(&set).unwrap();
        let m = &d.messages[0];
        assert_eq!(m.name, "Hello");
        assert_eq!(m.cr_min_ask, -5);
        assert_eq!(m.offer.len(), 2);
        assert_eq!(m.receive[0].tag, "CRDipGone");
        assert_eq!(d.messages[1], MessageRules::default());
        assert_eq!(d.oath_breaker[1].len(), 1);
        assert_eq!(d.moral_outrage.len(), 2);
        assert_eq!(d.moral_outrage[1][1].len(), 2);
    }
}
