//! `OrionSenate.txt`: what the Orion Senate's proposals and laws do, the
//! punishments it can vote for and how many votes each member has. The
//! original loads it in `0x5c52a0`, by column position; see
//! `docs/reverse-engineering/senate.md`.

use super::diplomacy::{atoi, modifiers};
use super::RuleSet;
use crate::error::Result;
use crate::modifier::Modifier;

pub const FILE: &str = "OrionSenate";
/// Punishments the senate can vote for (`Punishment Lottery` rows).
pub const PUNISHMENTS: usize = 7;

/// An `OrionProposals` row (`0x48` bytes at senate `+0x18`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProposalRules {
    /// `ID`, e.g. `OSPFLMBR`.
    pub id: String,
    /// The row heading, e.g. `Senate Membership`.
    pub name: String,
    /// `Title`: the string its name is written from, with `%empire%` for
    /// the empire it is about (`0x5c3b50`), e.g. `OSPDITTL`.
    pub title: String,
    /// `Proposal Name` (`+0x10`): the string PROPOSE NEW BILL lists it by
    /// (`0x43a8f0`), e.g. `OSPCMPNM`, "Praise".
    pub proposal_name: String,
    /// `Closing` and `Proposal`: the strings the senate's screen describes
    /// it with (`0x5c43e0`, `0x5c4510`), e.g. `OSPDICLS` and `OSPDIPRP`.
    pub closing: String,
    pub proposal: String,
    /// `Summary` (`+0x28`): the string PROPOSE NEW BILL describes it with
    /// (`0x43a1e0`), e.g. `OSPCMSUM`.
    pub summary: String,
    /// `Start Sitrep` (`+0x30`): the report kind posted when it passes
    /// (`0x5c4240`), e.g. `OSPFMSRP`. None of them has a `ReportType`
    /// row.
    pub start_sitrep: String,
    /// `ProposeMods`: the target's view of the empire that proposes it.
    pub propose: Vec<Modifier>,
    /// `SecondMods`: the target's view of the empire that seconds it.
    pub second: Vec<Modifier>,
    /// `VoteMods`: the target's view of each empire that votes for it.
    pub vote_for: Vec<Modifier>,
    /// `VoteAgainst`: the target's view of each empire that votes
    /// against it.
    pub vote_against: Vec<Modifier>,
}

/// An `Orion Senate Laws` row (`0x48` bytes at senate `+0x0c`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LawRules {
    /// `ID`, e.g. `SenLaw01`.
    pub id: String,
    pub name: String,
    /// `Title`, `Closing` and `Proposal`: the strings its name and its
    /// description come from, e.g. `LW05TITL`, `LW05CLS` and `LW05PROP`.
    pub title: String,
    pub closing: String,
    pub proposal: String,
    /// `Summary` (`+0x28`) and `Law Description` (`+0x38`): the strings
    /// the law's own panel shows (`0x438220`), e.g. `LW05SUM` and
    /// `LQ05LAW`. The game has no strings for the descriptions.
    pub summary: String,
    pub description: String,
    /// `Start Sitrep` (`+0x30`): the report kind posted when it passes
    /// (`0x5c4240`), e.g. `LW01SSIT`.
    pub start_sitrep: String,
    /// `Duration`: turns the law lasts; -1 rolls the dice.
    pub duration: i64,
    /// `Duration Dice`, `Duration Die Size`: that many rolls of 1 to the
    /// size, summed.
    pub dice: i64,
    pub die_size: i64,
    /// `Modifiers`: what the law does to every member.
    pub modifiers: Vec<Modifier>,
}

/// A `VoteParams` row: a member's votes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VoteParams {
    pub base: i64,
    /// Per star in the galaxy.
    pub per_star: i64,
    /// Per system the member holds.
    pub per_system: i64,
    pub per_planet: i64,
    /// Per point of population.
    pub per_pop: i64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SenateRules {
    pub proposals: Vec<ProposalRules>,
    pub laws: Vec<LawRules>,
    /// `Punishment Lottery`: how likely the AI is to pick each punishment.
    pub lottery: [i64; PUNISHMENTS],
    /// `VoteParams` `New Orions`.
    pub new_orions: VoteParams,
    /// `VoteParams` `Everyone Else`.
    pub members: VoteParams,
}

impl SenateRules {
    pub fn proposal(&self, id: &str) -> Option<&ProposalRules> {
        self.proposals.iter().find(|p| p.id == id)
    }
}

fn text(table: &crate::sheet::Table, column: usize, row: usize) -> &str {
    table
        .rows
        .get(row)
        .and_then(|r| r.cells.get(column))
        .map_or("", String::as_str)
}

fn votes(table: &crate::sheet::Table, row: usize) -> VoteParams {
    let n = |c| atoi(text(table, c, row));
    VoteParams {
        base: n(0),
        per_star: n(1),
        per_system: n(2),
        per_planet: n(3),
        per_pop: n(4),
    }
}

/// The file is optional: without it the senate has no proposals or laws.
pub fn load(set: &RuleSet) -> Result<SenateRules> {
    let mut s = SenateRules::default();
    let Some(sheet) = set.sheet(FILE) else {
        return Ok(s);
    };
    if let Some(t) = sheet.table("OrionProposals") {
        s.proposals = (0..t.rows.len())
            .map(|row| ProposalRules {
                id: text(t, 0, row).to_owned(),
                name: t.rows[row].key.clone(),
                title: text(t, 1, row).to_owned(),
                proposal_name: text(t, 2, row).trim().to_owned(),
                closing: text(t, 3, row).trim().to_owned(),
                proposal: text(t, 4, row).trim().to_owned(),
                summary: text(t, 5, row).trim().to_owned(),
                start_sitrep: text(t, 6, row).to_owned(),
                propose: modifiers(text(t, 7, row)),
                second: modifiers(text(t, 8, row)),
                vote_for: modifiers(text(t, 9, row)),
                vote_against: modifiers(text(t, 10, row)),
            })
            .collect();
    }
    if let Some(t) = sheet.table("Orion Senate Laws") {
        s.laws = (0..t.rows.len())
            .map(|row| LawRules {
                id: text(t, 0, row).to_owned(),
                name: t.rows[row].key.clone(),
                title: text(t, 1, row).trim().to_owned(),
                closing: text(t, 2, row).trim().to_owned(),
                proposal: text(t, 3, row).trim().to_owned(),
                summary: text(t, 4, row).trim().to_owned(),
                description: text(t, 5, row).trim().to_owned(),
                start_sitrep: text(t, 6, row).to_owned(),
                duration: atoi(text(t, 8, row)),
                dice: atoi(text(t, 9, row)),
                die_size: atoi(text(t, 10, row)),
                modifiers: modifiers(text(t, 11, row)),
            })
            .collect();
    }
    if let Some(t) = sheet.table("Punishment Lottery") {
        for (row, v) in s.lottery.iter_mut().enumerate() {
            *v = atoi(text(t, 0, row));
        }
    }
    if let Some(t) = sheet.table("VoteParams") {
        s.new_orions = votes(t, 0);
        s.members = votes(t, 1);
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::Spreadsheet;

    #[test]
    fn tables_read_by_position() {
        let text = "TableStart\tOrionProposals\n\
            ColumnHeadingsStart\tID\tTitle\tName\tClosing\tProposal\tSummary\tSitrep\tProposeMods\tSecondMods\tVoteMods\tVoteAgainst\n\
            RowHeadingsStart\n\
            Censure\tOSPXXXXX\tT\tN\tC\tP\tS\tR\t\"DiploPts+=(1:2),CasusBel+=3\"\tDiploPts+=4\tDiploPts+=5\tDiploPts+=-6\n\
            TableEnd\n\
            TableStart\tOrion Senate Laws\n\
            ColumnHeadingsStart\tID\tTitle\tClosing\tProposal\tSummary\tLaw\tStart\tEnd\tDuration\tDice\tSize\tModifiers\n\
            RowHeadingsStart\n\
            Picnic\tSenLaw99\tT\tC\tP\tS\tL\tA\tB\t-1\t2\t6\t\"MineEff += 1, gTaxColl *= 0.5\"\n\
            TableEnd\n\
            TableStart\tPunishment Lottery\n\
            ColumnHeadingsStart\tBalls\n\
            RowHeadingsStart\n\
            A\t1\n\
            B\t0\n\
            C\t2\n\
            TableEnd\n\
            TableStart\tVoteParams\n\
            ColumnHeadingsStart\tBase\tPerStar\tPerSystem\tPerPlanet\tPerPop\n\
            RowHeadingsStart\n\
            New Orions\t9\t8\t7\t6\t5\n\
            Everyone Else\t1\t2\t3\t4\t5\n\
            TableEnd\n";
        let mut set = RuleSet::default();
        set.insert(Spreadsheet::parse_str(FILE, text).unwrap());
        let s = load(&set).unwrap();
        let p = s.proposal("OSPXXXXX").unwrap();
        assert_eq!(p.name, "Censure");
        assert_eq!(p.start_sitrep, "R");
        assert_eq!((&*p.closing, &*p.proposal), ("C", "P"));
        assert_eq!((&*p.proposal_name, &*p.summary), ("N", "S"));
        assert_eq!(p.propose.len(), 2);
        assert_eq!(p.vote_against.len(), 1);
        let law = &s.laws[0];
        assert_eq!((law.duration, law.dice, law.die_size), (-1, 2, 6));
        assert_eq!(law.start_sitrep, "A");
        assert_eq!(
            (&*law.title, &*law.closing, &*law.proposal),
            ("T", "C", "P")
        );
        assert_eq!((&*law.summary, &*law.description), ("S", "L"));
        assert_eq!(law.modifiers.len(), 2);
        assert_eq!(&s.lottery[..4], &[1, 0, 2, 0]);
        assert_eq!(s.new_orions.base, 9);
        assert_eq!(s.members.per_pop, 5);
        assert_eq!(s.members.per_planet, 4);
    }
}
