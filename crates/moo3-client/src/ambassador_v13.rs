//! What an ambassador says in a game of version 1.3 (plan row 10.19).
//!
//! The same sheets and the same dice as the original's generator
//! ([`crate::ambassador`]), with its faults mended (`original-bugs.md`, 103,
//! 115 to 117 and 177): every kind of message has a request of its own, the
//! rows for a people or a ruler are used, the pieces join without gaps or
//! stray marks, and a message names what it carries. Words the sheets lack or
//! have wrong are in `ambassador_words.txt`. A game of the original version
//! never comes here.
//!
//! What is said depends on the message and the game's state alone, so both
//! players of a network game read the same.

use std::sync::OnceLock;

use moo3_core::EmpireId;
use moo3_data::rules::diplo_words::DiploWords;
use moo3_data::sheet::Table;
use moo3_data::Strings;
use moo3_sim::diplomacy::{self as d, status, Message};
use moo3_sim::modifiers::Tag;

use crate::ambassador::{self as original, cell, column, row_named, string, Dice, People};

/// Our words, by id: several lines of one id are a choice.
const OWN: &str = include_str!("ambassador_words.txt");
/// The rows of `Excuse selection`, by a ruler's nature (`PersNature`).
const NATURES: [&str; 8] = [
    "Garden Variety",
    "Pacifistic",
    "Honorable",
    "Cagey",
    "Pragmatic",
    "Territorial",
    "Erratic",
    "Ruthless",
];
/// The sheets' codes for a leader that are a ruler's priority
/// (`PersPriority`). What the higher ones mean is not certain.
const PRIORITIES: std::ops::RangeInclusive<u8> = 1..=6;

fn own_lines() -> &'static [(&'static str, &'static str)] {
    static LINES: OnceLock<Vec<(&str, &str)>> = OnceLock::new();
    LINES.get_or_init(|| {
        OWN.lines()
            .filter(|l| !l.starts_with(['#', '@']))
            .filter_map(|l| l.split_once('|'))
            .collect()
    })
}

fn own(id: &str) -> impl Iterator<Item = &'static str> + '_ {
    let lines = own_lines().iter();
    lines
        .filter(move |(i, _)| *i == id)
        .map(|(_, words)| *words)
}

/// What a message carries, in words: nothing where it carries nothing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Terms {
    /// What the sender gives, what it asks for, and what a counter-offer to
    /// it asks besides.
    pub given: Vec<String>,
    pub asked: Vec<String>,
    pub counter: Vec<String>,
    /// Cycles of enforced peace a peace offer brings.
    pub turns: Option<i64>,
    /// AU of tribute a cycle.
    pub tribute: Option<i64>,
    /// The empire an ally is asked to fight.
    pub enemy: Option<String>,
}

impl Terms {
    /// The terms of `m` but for its goods, which need their names.
    pub fn of(m: &Message, enemy: Option<String>) -> Terms {
        let peace = m.mods.get(2).filter(|_| d::is_peace(m.kind));
        let peace = peace.and_then(|l| l.iter().find(|r| r.tag == Tag::new("EnfPeace")));
        Terms {
            turns: peace.map(|r| r.value.trunc()).filter(|&t| t > 1),
            tribute: Some(m.tribute).filter(|&t| t > 0 && m.kind == d::PAY_TRIBUTE),
            enemy,
            ..Terms::default()
        }
    }
}

/// A list as it is said: "one, two and three".
fn listed(items: &[String]) -> Option<String> {
    let (last, rest) = items.split_last()?;
    Some(match rest {
        [] => last.clone(),
        _ => format!("{} and {last}", rest.join(", ")),
    })
}

/// Goods as the speaker names them: `side` is "ours" for what the speaker's
/// empire gives, "yours" for the other's; `what` the goods' id.
pub fn goods(side: &str, what: &str, name: &str, enemy: Option<&str>, tribute: i64) -> String {
    let fill = |line: &str| {
        let line = line.replace("%name%", name);
        let line = line.replace("%enemy%", enemy.unwrap_or(""));
        line.replace("%tribute%", &tribute.to_string())
    };
    let line = own(&format!("{side}.{what}")).find(|l| tribute > 0 || !l.contains("%tribute%"));
    let line = line.or_else(|| own(&format!("{side}.other")).next());
    line.map(fill).unwrap_or_default()
}

/// The ruler who sent the ambassador.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sender<'a> {
    /// Their species (string list `SPECS`).
    pub species: &'a str,
    /// Their ruler's rows of `PersNature` and `PersPriority`.
    pub nature: u8,
    pub priority: u8,
}

/// The heading over the kinds of message or the answers: the string holds
/// both wordings, "[ answering / offering ] the rest" (bug 103).
pub fn heading(text: &str, answering: bool) -> Option<String> {
    let (before, rest) = text.split_once('[')?;
    let (both, after) = rest.split_once(']')?;
    let (answer, offer) = both.split_once('/')?;
    let one = if answering { answer } else { offer };
    Some(format!("{before}{}{after}", one.trim()).trim().to_owned())
}

/// A format's words with the joins mended that leave a mark too many or too
/// few (bug 117).
fn mend(format: &str) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for token in format.split_whitespace() {
        let token = match (out.last().copied(), token) {
            // "says the ambassador, pondering" and "the ambassador ponders".
            (Some("COMSP"), "%ACT") if out.iter().rev().nth(2) == Some(&"SAYS3") => "%GER",
            (Some("COMSP"), "%ACT") => {
                out.pop();
                out.push("SPACE");
                token
            }
            // `OPQUOT` is a stop and a quote: no space before it.
            (Some("SPACE"), "OPQUOT") => {
                out.pop();
                token
            }
            // `WE1` begins with the stop that only a reason lacks.
            (Some("OPQUOT" | "CLQUOT" | "%LED" | "%GRT"), "WE1") => "WE",
            // A request or an answer with nothing after it lacks its stop.
            (Some("%ITM" | "%REP"), "CLQUOT") => "CLQUOT2",
            _ => token,
        };
        out.push(token);
    }
    out
}

/// A filled line and how many of the message's terms it names.
type Line = (String, usize);

struct Speech<'a, 'd> {
    words: &'a DiploWords,
    strings: &'a Strings,
    people: People<'a>,
    sender: Sender<'a>,
    terms: &'a Terms,
    kind: u8,
    /// `Proposal`, `Declaration` or `Reply`.
    class: &'static str,
    emphasis: &'static str,
    answer: &'static str,
    status: u8,
    /// "gift", "demand" or "counter" (our counter-offer to them), whose
    /// answers have words of their own.
    own: Option<&'static str>,
    /// How it is put: "warm", "plain" or "cold".
    warmth: &'static str,
    dice: &'d mut Dice,
}

/// The words for `m`, read by `me`; `None` when the sheets have none.
#[allow(clippy::too_many_arguments)]
pub fn speak(
    words: &DiploWords,
    strings: &Strings,
    people: People,
    sender: Sender,
    terms: &Terms,
    m: &Message,
    me: EmpireId,
    dice: &mut Dice,
) -> Option<String> {
    let reply = original::is_reply(m, me);
    let named = |list: &[&'static str], i: u8| list.get(usize::from(i)).copied();
    let put = if reply { m.reply_emphasis } else { m.emphasis };
    let mut speech = Speech {
        words,
        strings,
        people,
        sender,
        terms,
        kind: m.kind,
        class: match m.kind {
            _ if reply => "Reply",
            _ if d::is_pronouncement(m.kind) => "Declaration",
            _ => "Proposal",
        },
        emphasis: if reply {
            named(&original::REPLY_EMPHASIS, put)?
        } else {
            named(&original::EMPHASIS, put)?
        },
        answer: if reply {
            named(&original::REPLIES, m.status)?
        } else {
            ""
        },
        status: m.status,
        own: match m.kind {
            // They offered, we made a counter-offer, and this answers it.
            _ if reply && m.from != me => Some("counter"),
            d::GIFT => Some("gift"),
            d::DEMAND if reply => Some("demand"),
            _ => None,
        },
        warmth: match put {
            0..=2 => "warm",
            3 => "plain",
            _ => "cold",
        },
        dice,
    };
    speech.say()
}

impl<'a> Speech<'a, '_> {
    fn say(&mut self) -> Option<String> {
        let format = self.format()?;
        let mut out = String::new();
        for token in mend(format) {
            let mut piece = self.piece(token, out.is_empty())?;
            // A lead-in need not name again whom the greeting has named.
            if token == "%LED" && out.contains(self.people.me) {
                piece = piece.replace(&format!(", {}.", self.people.me), ".");
            }
            // '... of this galaxy," says the ambassador': a comma, unless
            // the quote ends in a mark of its own.
            let joined = out.clone() + &piece;
            out = match joined.rsplit_once("\" says ") {
                Some((quote, "")) => {
                    let quote = quote.strip_suffix('.').unwrap_or(quote);
                    let comma = if quote.ends_with(['!', '?', ',']) {
                        ""
                    } else {
                        ","
                    };
                    format!("{quote}{comma}\" says ")
                }
                _ => joined,
            };
        }
        let out = out.trim();
        (!out.is_empty()).then(|| out.to_owned())
    }

    /// A format the listener's species may be spoken to with.
    fn format(&mut self) -> Option<&'a str> {
        let t = self.words.table(&format!("{} Formats", self.class))?;
        let (species, format) = (column(t, self.people.species)?, column(t, "Format")?);
        let fit = |&r: &usize| matches!(cell(t, r, species), None | Some("1"));
        let all: Vec<&str> = (0..t.rows.len())
            .filter(fit)
            .filter_map(|r| cell(t, r, format))
            .collect();
        let at = self.dice.below(all.len());
        all.get(at).copied()
    }

    /// One word of a format, with the spaces its sort of piece has (the
    /// sheets' own "Construction of Format elements"). `None` when words that
    /// the sentence cannot do without are missing.
    fn piece(&mut self, token: &str, first: bool) -> Option<String> {
        let lines = match token {
            "%AMB" => {
                let id = if first { "AMBSADRU" } else { "AMBSADRL" };
                let text = string(self.strings, id)?;
                return Some(text.replace("%race%", self.people.them));
            }
            "%ACT" => self.put("Action"),
            "%ADV" => self.put("Adverb"),
            "%GER" => self.put("Gerund"),
            "%GRT" => self.put(if self.class == "Reply" {
                "Greeting"
            } else {
                "Greet"
            }),
            "%STY" => self.put("Style"),
            "%STY2" => self.put("DecStyle"),
            "%FOL" => self.put("Follow"),
            "%LED" => self.phrase("lead", "LeadIns"),
            "%ITM" => self.phrase("ask", "OfferPhrases"),
            "%REP" => self.reply(),
            "%RSN" => self.reason(),
            _ if token.starts_with('%') => Vec::new(),
            _ => return Some(string(self.strings, token).unwrap_or(token).to_owned()),
        };
        let words = self.choose(lines);
        match token {
            "%GRT" | "%LED" => Some(words.map_or(String::new(), |w| w + " ")),
            "%FOL" => Some(words.unwrap_or_else(|| ".".into())),
            "%ITM" | "%REP" => words.map(|w| format!(" {w}")),
            _ => words,
        }
    }

    /// One of the lines that name the most of what the message carries.
    fn choose(&mut self, mut lines: Vec<Line>) -> Option<String> {
        let most = lines.iter().map(|l| l.1).max()?;
        lines.retain(|l| l.1 == most);
        let at = self.dice.below(lines.len());
        Some(lines.swap_remove(at).0)
    }

    /// A line with its `%word%`s put in; `None` if it has one that the
    /// message has nothing for.
    fn fill(&self, line: &str) -> Option<Line> {
        let (mut out, mut named, mut rest) = (String::new(), 0, line.trim());
        while let Some((before, after)) = rest.split_once('%') {
            let (word, after) = after.split_once('%')?;
            out.push_str(before);
            let t = self.terms;
            let term = match word {
                "race" => None,
                "name" if self.people.ruler.trim().is_empty() => None,
                "name" => Some(self.people.ruler.trim().to_owned()),
                "ldr" => Some(self.people.title.trim().to_owned()).filter(|t| !t.is_empty()),
                "given" => listed(&t.given),
                "asked" => listed(&t.asked),
                "for1" => listed(&t.counter).or_else(|| {
                    let asks = self.status == status::COUNTER;
                    own("counter.none")
                        .next()
                        .filter(|_| asks)
                        .map(str::to_owned)
                }),
                "turns" => t.turns.map(|n| n.to_string()),
                "tribute" => t.tribute.map(|n| n.to_string()),
                "enemy" => t.enemy.clone(),
                _ => return None,
            };
            match (word, term) {
                ("race" | "name", None) => out.push_str(self.people.me),
                (_, Some(term)) => {
                    named += usize::from(!matches!(word, "name" | "ldr"));
                    out.push_str(&term);
                }
                _ => return None,
            }
            rest = after;
        }
        out.push_str(rest);
        Some((out, named)).filter(|l| !l.0.is_empty())
    }

    fn own(&self, id: &str) -> Vec<Line> {
        own(id).filter_map(|l| self.fill(l)).collect()
    }

    /// The words of a string, ours if we have replaced it.
    fn told(&self, id: &str) -> Option<Line> {
        let ours = own(id).next();
        self.fill(ours.or_else(|| string(self.strings, id))?)
    }

    /// Words by how the message is put. Rows for a people or a ruler count
    /// beside those for all, when they fit who speaks and who listens; those
    /// for a religion never, as no empire has one.
    fn put(&self, name: &str) -> Vec<Line> {
        let reply = self.class == "Reply";
        let ours = match (self.own, name) {
            (Some(own), "Style") if reply => Some(format!("{own}.style.{}", self.warmth)),
            (Some(own), "Follow") if reply => Some(format!("{own}.end.{}", self.warmth)),
            (Some(own), "Follow") => Some(format!("{own}.follow.{}", self.warmth)),
            _ => None,
        };
        let lines = ours.map(|id| self.own(&id)).unwrap_or_default();
        if !lines.is_empty() {
            return lines;
        }
        let class = if reply { "Reply" } else { "Proposal" };
        self.rows(&format!("{class}{name}{}", self.emphasis))
    }

    fn rows(&self, table: &str) -> Vec<Line> {
        let Some(t) = self.words.table(table) else {
            return Vec::new();
        };
        let Some(tag) = column(t, "TextTag") else {
            return Vec::new();
        };
        let code = |species: &str| {
            let t = self.words.table("Species Values")?;
            cell(t, 0, column(t, species)?)
        };
        let (speaker, listener) = (code(self.sender.species), code(self.people.species));
        let priority = Some(self.sender.priority).filter(|p| PRIORITIES.contains(p));
        let priority = priority.map(|p| p.to_string());
        let wanted = [speaker, listener, priority.as_deref(), None];
        let fits = |r: usize| {
            let asks = |c: usize| match cell(t, r, c) {
                Some("0") => true,
                Some(code) => wanted[c] == Some(code),
                None => false,
            };
            (0..4).all(asks)
        };
        (0..t.rows.len())
            .filter(|&r| fits(r))
            .filter_map(|r| self.told(cell(t, r, tag)?))
            .collect()
    }

    /// The words of the message's own kind: ours, or any choice of its row.
    fn phrase(&self, ours: &str, table: &str) -> Vec<Line> {
        let lines = self.own(&format!("{ours}.{}", self.kind));
        if !lines.is_empty() {
            return lines;
        }
        self.sheet_phrase(table).unwrap_or_default()
    }

    fn sheet_phrase(&self, table: &str) -> Option<Vec<Line>> {
        let t = self.words.table(table)?;
        let tag = original::TAGS.get(usize::from(self.kind))?;
        let tags = column(t, "Tag")?;
        let r = (0..t.rows.len()).find(|&r| cell(t, r, tags) == Some(tag))?;
        let choices = ["Choice1", "Choice2", "Choice3", "Choice4"];
        let choices = choices.iter().filter_map(|c| cell(t, r, column(t, c)?));
        Some(choices.filter_map(|id| self.told(id)).collect())
    }

    fn reply(&self) -> Vec<Line> {
        // A gift that is bargained over and refused does not come either.
        let gift = (self.own == Some("counter") && self.kind == d::GIFT).then_some("counter.gift");
        for own in [gift, self.own].into_iter().flatten() {
            let lines = self.own(&format!("{own}.{}.{}", self.status, self.warmth));
            if !lines.is_empty() {
                return lines;
            }
        }
        self.rows(&format!("Reply{}{}", self.answer, self.emphasis))
    }

    /// Why a pronouncement is made: our reasons for a friendly one; else an
    /// excuse of a sort weighted by the ruler's nature.
    fn reason(&mut self) -> Vec<Line> {
        let ours = self.own(&format!("why.{}", self.kind));
        if !ours.is_empty() {
            return ours;
        }
        self.excuses().unwrap_or_default()
    }

    fn excuses(&mut self) -> Option<Vec<Line>> {
        let t = self.words.table("Excuse selection")?;
        let nature = NATURES.get(usize::from(self.sender.nature));
        let r = row_named(t, nature.unwrap_or(&NATURES[0]))?;
        let weight = |c| cell(t, r, c).and_then(|v| v.parse::<usize>().ok());
        let weights: Vec<usize> = (0..t.columns.len())
            .map(|c| weight(c).unwrap_or(0))
            .collect();
        let mut roll = self.dice.below(weights.iter().sum());
        let sort = weights.iter().position(|&w| {
            let hit = roll < w;
            roll = roll.saturating_sub(w);
            hit
        })?;
        let what = match self.kind {
            d::ATTABOY => "Attaboy",
            d::WARNING | d::THREAT => "Threat",
            d::DECLARE_WAR => "Dow",
            _ => "Bigstick",
        };
        let list = self
            .words
            .table(&format!("{}{what}", t.columns.get(sort)?))?;
        Some(excuse_rows(list).filter_map(|id| self.told(id)).collect())
    }
}

fn excuse_rows(t: &Table) -> impl Iterator<Item = &str> {
    (0..t.rows.len()).filter_map(|r| cell(t, r, 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ambassador::{seed, tests::sheet};
    use moo3_core::Fixed;
    use moo3_data::modifier::Op;
    use moo3_data::rules::{diplo_words, RuleSet};
    use moo3_data::strings::StringTable;
    use moo3_sim::diplomacy::Rolled;

    const ME: EmpireId = EmpireId(1);
    const THEM: EmpireId = EmpireId(2);
    /// Blobs are spoken to; who speaks is a Cube.
    const SPECIES: [&str; 3] = ["Blob", "Cube", "Cone"];

    /// What reads badly in a speech, whoever wrote it.
    fn faults(said: &str) -> Vec<&'static str> {
        let mut out = Vec::new();
        let c: Vec<char> = said.chars().collect();
        let stop = |c: char| matches!(c, '.' | '!' | '?' | ',' | ':' | ';');
        let end = |c: char| matches!(c, '.' | '!' | '?');
        if said.trim().is_empty() {
            return vec!["no words"];
        }
        let mut fault = |bad: bool, what| {
            if bad {
                out.push(what);
            }
        };
        fault(said.contains('%'), "a word left open");
        fault(said.contains("  "), "two spaces");
        fault(said != said.trim(), "a space at the end");
        fault(said.matches('"').count() % 2 == 1, "a quote left open");
        fault(
            !end(c[c.len() - 1])
                && !said.ends_with(".\"")
                && !said.ends_with("!\"")
                && !said.ends_with("?\""),
            "no last stop",
        );
        let plain = said.replace("...", "\u{2026}");
        let c: Vec<char> = plain.chars().collect();
        for w in c.windows(2) {
            fault(w[0] == ' ' && stop(w[1]), "a space before a stop");
            fault(stop(w[0]) && stop(w[1]), "two stops");
        }
        for w in c.windows(3) {
            fault(
                w[0] == ':' && w[1] == ' ' && stop(w[2]),
                "a colon and a stop",
            );
            fault(stop(w[0]) && w[1] == '"' && stop(w[2]), "two stops");
        }
        // A sentence starts the speech, a quote, and after a stop.
        let (mut starts, mut inside, mut shut) = (true, false, false);
        for (i, &x) in c.iter().enumerate() {
            if x == '"' {
                // A quote that opens starts a sentence; one that shuts goes
                // on: '!" says the ambassador'.
                inside = !inside;
                starts = inside;
                shut = !inside && c[i - 1] == '.';
                fault(!inside && !stop(c[i - 1]), "no stop in a quote");
                continue;
            }
            // "Our answer is 'Yes!', and we ..." goes on.
            if x == '\'' && i > 0 && end(c[i - 1]) {
                starts = false;
            }
            if x.is_alphanumeric() {
                fault((starts || shut) && x.is_lowercase(), "a small letter first");
                (starts, shut) = (false, false);
            } else if end(x) {
                starts = true;
            }
        }
        out
    }

    #[test]
    fn faults_are_found() {
        for (said, want) in [
            ("The envoy, hums . \". We wish", "a space before a stop"),
            ("We want peace on these terms: .", "a colon and a stop"),
            ("It is time. . We go.", "a space before a stop"),
            ("\"We go\"", "no last stop"),
            ("\"we go.\"", "a small letter first"),
            ("We go. then we stop.", "a small letter first"),
            ("We go.. Then.", "two stops"),
            ("Our humble  plea.", "two spaces"),
            ("\"We go.", "a quote left open"),
            ("\"We go.\" says the envoy.", "a small letter first"),
            ("\"We go\" says the envoy.", "no stop in a quote"),
        ] {
            assert!(faults(said).contains(&want), "{said}: {:?}", faults(said));
        }
        for said in [
            "\"We go!\" says the envoy, humming.",
            "The envoy, humming, says, \"Something...say, a planet.\"",
            "\"Our answer is 'Yes!', and we go.\"",
            "\"Why? We can,\" says the envoy. \"We go.\"",
            "The envoy *chtrrs* softly. \"We go.\"",
        ] {
            assert_eq!(faults(said), Vec::<&str>::new(), "{said}");
        }
    }

    /// Made-up sheets, laid out as the original's.
    fn fixture(format: &str) -> (DiploWords, Strings) {
        let mut set = RuleSet::default();
        let formats = ["Blob|Cube|Cone|Format", &format!("1|1|1|1|{format}")];
        let values = ["Blob|Cube|Cone", "Value|1|2|3"];
        let natures = [
            "SimpleExcuse|CausalExcuse",
            "Garden Variety|1|0",
            "Honorable|0|1",
        ];
        sheet(
            &mut set,
            "Diplo.txt",
            &[
                ("Proposal Formats", &formats),
                ("Declaration Formats", &formats),
                ("Reply Formats", &formats),
                ("Species Values", &values),
                ("Excuse selection", &natures),
                ("SimpleExcuseDow", &["One", "1|WHIM"]),
                ("CausalExcuseDow", &["One", "1|CAUSE"]),
                ("SimpleExcuseThreat", &["One", "1|LOOK"]),
                ("SimpleExcuseBigstick", &["One", "1|STICK"]),
            ],
        );
        let head = "Speaking|Target|Leader|Religion|TextTag";
        sheet(
            &mut set,
            "DiploPEmphasisLists.txt",
            &[
                ("ProposalActionState", &[head, "1|0|0|0|0|HUMS"]),
                ("ProposalGerundState", &[head, "1|0|0|0|0|HUMMING"]),
                ("ProposalStyleState", &[head, "1|0|0|0|0|PLEASE"]),
                ("ProposalDecStyleState", &[head, "1|0|0|0|0|NOW"]),
                ("ProposalFollowState", &[head, "1|0|0|0|0|AGREE"]),
                (
                    "ProposalGreetState",
                    &[
                        head,
                        "1|0|0|0|0|ALL",
                        "2|2|0|0|0|CUBES",
                        "3|3|0|0|0|CONES",
                        "4|2|1|0|0|CUBETOBLOB",
                        "5|0|0|5|0|PROFIT",
                        "6|0|0|13|0|PARANOID",
                        "7|0|0|0|1|PRIESTS",
                    ],
                ),
                ("ReplyGreetingFormal", &[head, "1|0|0|0|0|AGAIN"]),
                ("ReplyAcceptFormal", &[head, "1|0|0|0|0|YES"]),
                ("ReplyCounterFormal", &[head, "1|0|0|0|0|MORE"]),
                ("ReplyStyleFormal", &[head, "1|0|0|0|0|HEARD"]),
            ],
        );
        sheet(
            &mut set,
            "DiploOffers.txt",
            &[
                (
                    "OfferPhrases",
                    &[
                        "Tag|Choice1|Choice2|Choice3|Choice4",
                        "1|FullAlliance|ALLYA|ALLYB|ALLYC|ALLYD",
                        "2|DeclareWar|WAR",
                    ],
                ),
                (
                    "LeadIns",
                    &["Tag|Choice1|Choice2", "1|FullAlliance|LEADA|LEADB"],
                ),
            ],
        );
        let mut strings = Strings::default();
        strings.insert(StringTable::parse_str(
            "wsX.txt",
            "\\*AMBSADRU The %race% envoy\n\\*AMBSADRL the %race% envoy\n\\*COMSP , \n\\*SPACE  \n\
             \\*OPQUOT . \"\n\\*CLQUOT \"\n\\*CLQUOT2 .\"\n\\*WE We \n\\*WE1 . We \n\\*WE2 . \"We \n\
             \\*SAYS3 ,\" says \n\\*SAYS says \n\\*HUMS hums\n\\*HUMMING humming\n\\*PLEASE ask you to\n\\*NOW now\n\
             \\*AGREE . Do you agree?\n\\*ALL Hail, %name%!\n\\*CUBES From a cube.\n\\*CONES From a cone.\n\
             \\*CUBETOBLOB Cube to blob.\n\\*PROFIT It pays. \n\\*PARANOID Spare us.\n\\*PRIESTS Our %relig% call.\n\
             \\*AGAIN You again.\n\\*YES  and we accept \n\\*MORE  but we need %for1%\n\\*HEARD heard you,\n\
             \\*ALLYA  ally one\n\\*ALLYB  ally two\n\\*ALLYC  ally %value% three\n\\*ALLYD ally four\n\
             \\*WAR  make war on you\n\\*LEADA Lead one. \n\\*LEADB Lead two.\n\
             \\*WHIM A whim\n\\*CAUSE A cause\n\\*LOOK Look out\n\\*STICK A stick\n",
        ));
        (diplo_words::load(&set), strings)
    }

    fn people(species: &str) -> People<'_> {
        People {
            them: "Zorg",
            me: "Terra",
            ruler: "Ada",
            title: "Queen",
            species,
        }
    }

    /// Everything `m` can be put as, sorted.
    fn all(format: &str, sender: Sender, terms: &Terms, m: &Message) -> Vec<String> {
        let (words, strings) = fixture(format);
        let said = (0..300).map(|n| {
            let mut dice = Dice::new(seed(3, n, m));
            speak(
                &words,
                &strings,
                people("Blob"),
                sender,
                terms,
                m,
                ME,
                &mut dice,
            )
            .unwrap()
        });
        said.collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    fn new(kind: u8) -> Message {
        Message::new(kind, THEM, ME, 3, false)
    }

    fn cube() -> Sender<'static> {
        Sender {
            species: SPECIES[1],
            ..Sender::default()
        }
    }

    #[test]
    fn the_heading_says_what_the_list_is_for() {
        let both = "[ RESPOND WITH / OFFER ] THE FOLLOWING: ";
        let one = |a| heading(both, a).unwrap();
        assert_eq!(one(true), "RESPOND WITH THE FOLLOWING:");
        assert_eq!(one(false), "OFFER THE FOLLOWING:");
        assert_eq!(heading("ANSWERS:", true), None);
    }

    /// Bug 117: the joins of the original's first eight formats, and those
    /// of a reason's two halves.
    #[test]
    fn joins_leave_no_stray_marks() {
        let none = Terms::default();
        for (format, want) in [
            (
                "%AMB COMSP %ACT SPACE OPQUOT %LED WE1 %STY %ITM %FOL CLQUOT",
                "The Zorg envoy hums. \"Lead one. We ask you to ally one. Do you agree?\"",
            ),
            (
                "%AMB COMSP %ACT OPQUOT WE1 %STY %ITM CLQUOT",
                "The Zorg envoy hums. \"We ask you to ally one.\"",
            ),
            (
                "%AMB COMSP %ACT WE2 %STY %ITM CLQUOT2",
                "The Zorg envoy hums. \"We ask you to ally one.\"",
            ),
        ] {
            let said = all(format, cube(), &none, &new(d::FULL_ALLIANCE));
            assert!(said.contains(&want.to_owned()), "{said:?}");
            for s in said {
                assert_eq!(faults(&s), Vec::<&str>::new(), "{s}");
            }
        }
        // A quote that ends in a stop of its own, before "says".
        let format = "OPQUOT %GRT CLQUOT SPACE SAYS %AMB COMSP %ACT";
        for said in all(format, cube(), &none, &new(d::FULL_ALLIANCE)) {
            assert!(!said.contains(".\" says"), "{said}");
        }
        let war = "CLQUOT %RSN SAYS3 %AMB COMSP %ACT WE2 %STY2 %ITM CLQUOT2";
        assert_eq!(
            all(war, cube(), &none, &new(d::DECLARE_WAR)),
            ["\"A whim,\" says the Zorg envoy, humming. \"We now make war on you.\""]
        );
        let war = "CLQUOT %RSN WE1 %STY2 %ITM CLQUOT2";
        assert_eq!(
            all(war, cube(), &none, &new(d::DECLARE_WAR)),
            ["\"A whim. We now make war on you.\""]
        );
    }

    /// The listener is named in the greeting or in the lead-in, not in both.
    #[test]
    fn a_lead_in_names_nobody_twice() {
        let (words, _) = fixture("%GRT %LED");
        let mut strings = Strings::default();
        strings.insert(StringTable::parse_str(
            "wsX.txt",
            "\\*ALL Hail, %race%!\n\\*CUBES Hail, cubes!\n\\*CUBETOBLOB Hail, blobs!\n\
             \\*LEADA Lead, %race%.\n\\*LEADB Lead, %race%.\n",
        ));
        let m = new(d::FULL_ALLIANCE);
        for n in 0..50 {
            let mut dice = Dice::new(n);
            let (p, t) = (people("Blob"), Terms::default());
            let said = speak(&words, &strings, p, cube(), &t, &m, ME, &mut dice).unwrap();
            assert_eq!(said.matches("Terra").count(), 1, "{said}");
        }
    }

    /// Bug 116: all four choices, but for one with a word nothing fills.
    #[test]
    fn every_choice_is_drawn() {
        let said = all("%ITM", cube(), &Terms::default(), &new(d::FULL_ALLIANCE));
        assert_eq!(said, ["ally four", "ally one", "ally two"]);
    }

    /// Bug 116: rows for who speaks, who listens and what the ruler is
    /// after; none for a code without a meaning, nor for a religion.
    #[test]
    fn rows_that_fit_are_drawn() {
        let hail = |sender| all("%GRT", sender, &Terms::default(), &new(d::FULL_ALLIANCE));
        assert_eq!(
            hail(cube()),
            ["Cube to blob.", "From a cube.", "Hail, Ada!"]
        );
        let cone = Sender {
            species: SPECIES[2],
            nature: 0,
            priority: 5,
        };
        assert_eq!(hail(cone), ["From a cone.", "Hail, Ada!", "It pays."]);
        let odd = Sender {
            species: "Unheard",
            nature: 0,
            priority: 13,
        };
        assert_eq!(hail(odd), ["Hail, Ada!"]);
    }

    /// Bug 116: the greetings of an answer, and a ruler's nature.
    #[test]
    fn answers_greet_and_rulers_have_a_nature() {
        let mut m = Message::new(d::FULL_ALLIANCE, ME, THEM, 3, false);
        (m.status, m.reply_emphasis) = (status::ACCEPTED, 3);
        let none = Terms::default();
        assert_eq!(
            all("%GRT WE %STY %REP CLQUOT", cube(), &none, &m),
            ["You again. We heard you, and we accept.\""]
        );
        let honorable = Sender {
            nature: 2,
            ..cube()
        };
        let war = new(d::DECLARE_WAR);
        assert_eq!(all("%RSN", cube(), &none, &war), ["A whim"]);
        assert_eq!(all("%RSN", honorable, &none, &war), ["A cause"]);
    }

    /// Bug 115: no kind borrows a row, and a friendly one no threat.
    #[test]
    fn reasons_fit_the_kind() {
        let none = Terms::default();
        let why = |kind| all("%RSN", cube(), &none, &new(kind));
        assert_eq!(why(d::WARNING), ["Look out"]);
        assert_eq!(why(d::IMPOSE_EMBARGO), ["A stick"]);
        for kind in [
            d::END_THEIR_TRIBUTE,
            d::END_EMBARGO,
            d::EASE_EMBARGO,
            d::END_SANCTIONS,
            d::PAY_TRIBUTE,
        ] {
            let said = why(kind);
            assert_eq!(said.len(), 3, "{said:?}");
            let sheet = ["Look out".to_owned(), "A stick".to_owned()];
            assert!(!said.iter().any(|s| sheet.contains(s)), "{said:?}");
        }
    }

    /// Bug 117: a peace offer names the cycles of peace it carries, or no
    /// terms at all.
    #[test]
    fn terms_are_named_or_left_out() {
        for kind in d::CEASE_FIRE..=d::CONDITIONAL_SURRENDER {
            let mut m = new(kind);
            let said = all("%ITM", cube(), &Terms::of(&m, None), &m);
            assert!(said.iter().all(|s| !s.contains("cycles")), "{said:?}");
            let peace = Rolled {
                tag: Tag::new("EnfPeace"),
                op: Op::Set,
                value: Fixed::from_int(7),
            };
            m.mods = vec![vec![], vec![], vec![peace], vec![]];
            let said = all("%ITM", cube(), &Terms::of(&m, None), &m);
            assert!(said.iter().all(|s| s.contains("7 cycles")), "{said:?}");
        }
        let mut m = new(d::PAY_TRIBUTE);
        m.tribute = 40;
        let said = all("%ITM", cube(), &Terms::of(&m, None), &m);
        assert!(said.iter().all(|s| s.contains("40 AU")), "{said:?}");
    }

    /// Bug 177: a gift is a gift, and says what it is.
    #[test]
    fn a_gift_a_demand_and_an_exchange_have_their_own_words() {
        let terms = Terms {
            given: vec!["A".into(), "B".into(), "C".into()],
            asked: vec!["D".into()],
            ..Terms::default()
        };
        let ask = |kind, t: &Terms| all("%ITM %FOL", cube(), t, &new(kind));
        for s in ask(d::GIFT, &terms) {
            assert!(s.contains("A, B and C"), "{s}");
            assert!(s.contains("gift") || s.contains("token"), "{s}");
            assert!(!s.contains("Do you agree?"), "{s}");
        }
        for s in ask(d::DEMAND, &terms) {
            assert!(s.contains(" D") && !s.contains("gift"), "{s}");
        }
        for s in ask(d::EXCHANGE, &terms) {
            assert!(s.contains("A, B and C") && s.contains('D'), "{s}");
        }
        for kind in [d::GIFT, d::DEMAND, d::EXCHANGE] {
            for s in ask(kind, &Terms::default()) {
                assert!(!s.contains('%') && !s.contains("  "), "{s}");
            }
        }
        // An answer to a gift, whatever it is.
        let mut m = Message::new(d::GIFT, ME, THEM, 3, false);
        for answer in 0..5 {
            for put in 0..7 {
                (m.status, m.reply_emphasis) = (answer, put);
                for s in all("%STY %REP %FOL", cube(), &Terms::default(), &m) {
                    assert!(s.contains("gift"), "{s}");
                    assert!(!s.contains("your offer") && !s.contains('%'), "{s}");
                }
            }
        }
    }

    /// Who gave, demanded or proposed, and is answered with a counter-offer,
    /// answers that, not a gift or a demand of its own.
    #[test]
    fn an_answer_is_to_what_the_other_sent() {
        let terms = Terms {
            counter: vec!["a planet".into()],
            ..Terms::default()
        };
        let goods = moo3_sim::exchange::Item {
            goods: moo3_sim::exchange::Goods::Tech(0),
            worth: [1, 1],
        };
        for answer in 0..5 {
            for put in 0..7 {
                for (kind, word) in [(d::GIFT, "gift"), (d::DEMAND, "demand"), (d::EXCHANGE, "")] {
                    let mut m = new(kind);
                    (m.status, m.reply_emphasis) = (answer, put);
                    m.counter = vec![goods];
                    for s in all("%STY %REP", cube(), &terms, &m) {
                        // A refusal takes the gift back, and says so.
                        let back = kind == d::GIFT && answer == status::REFUSED;
                        assert_eq!(s.contains("our gift"), back, "{s}");
                        assert!(!s.contains("demand"), "{s}");
                        let ours = ["counter-offer", "terms", "besides"];
                        assert!(ours.iter().any(|w| s.contains(w)), "{s}");
                        let settled = matches!(answer, status::REFUSED | status::ACCEPTED);
                        assert_eq!(s.contains("a planet"), settled, "{s}");
                    }
                    // The made-up sheets have no general answers.
                    let settled = matches!(answer, status::REFUSED | status::ACCEPTED);
                    if kind == d::EXCHANGE || kind == d::DEMAND && !settled {
                        continue;
                    }
                    (m.from, m.to) = (ME, THEM);
                    let said = all("%STY %REP", cube(), &terms, &m);
                    assert!(
                        said.iter().all(|s| !s.contains("counter-offer")),
                        "{said:?}"
                    );
                    if matches!(answer, status::REFUSED | status::ACCEPTED) {
                        assert!(said.iter().any(|s| s.contains(word)), "{said:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_counter_offer_says_what_it_asks() {
        let mut m = Message::new(d::FULL_ALLIANCE, ME, THEM, 3, false);
        (m.status, m.reply_emphasis) = (status::COUNTER, 3);
        let terms = Terms {
            counter: vec!["a planet".into()],
            ..Terms::default()
        };
        let said = all("%STY %REP", cube(), &terms, &m);
        assert_eq!(said, ["heard you, but we need a planet"]);
        let said = all("%STY %REP", cube(), &Terms::default(), &m);
        assert_eq!(said, ["heard you, but we need something more"]);
    }

    #[test]
    fn without_sheets_there_are_no_words() {
        let (_, strings) = fixture("%ITM");
        let (none, terms, m) = (DiploWords::default(), Terms::default(), new(23));
        let mut dice = Dice::new(1);
        let said = speak(
            &none,
            &strings,
            people("Blob"),
            cube(),
            &terms,
            &m,
            ME,
            &mut dice,
        );
        assert_eq!(said, None);
    }

    /// The playable species, as `SPECS` and the formats name them.
    fn real() -> Option<(DiploWords, Strings, Vec<String>)> {
        let Some(dir) = std::env::var_os("MOO3_INSTALL_DIR") else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return None;
        };
        let install = moo3_data::install::Install::open(dir).unwrap();
        let words = diplo_words::load(&install.rules().unwrap());
        let strings = install.strings("English").unwrap();
        let species = words.table("Species Values").unwrap().columns.clone();
        Some((words, strings, species))
    }

    /// A message of `kind` with what such a message carries, and its terms.
    fn carrying(kind: u8, n: u32) -> (Message, Terms) {
        let mut m = new(kind);
        let bare = n.is_multiple_of(3);
        let mut t = Terms::default();
        if bare {
            return (m, t);
        }
        let promise =
            |side, what: &str| goods(side, what, "", Some("Meklar"), i64::from(n % 2) * 9);
        let of = |side, n| match n % 5 {
            0 => goods(side, "tech", "Fusion Beam", None, 0),
            1 => goods(side, "planet", "Tegmine III", None, 0),
            2 => promise(side, ["4", "11", "12", "13", "15"][n as usize / 5 % 5]),
            _ => promise(
                side,
                [
                    "against.6",
                    "against.7",
                    "against.8",
                    "against.9",
                    "against.11",
                    "against.14",
                ][n as usize / 5 % 6],
            ),
        };
        if kind >= d::GIFT {
            let some = |side, from: u32| (0..=n % 3).map(|i| of(side, from + i)).collect();
            (t.given, t.asked) = (some("ours", n), some("yours", n / 7));
        }
        t.counter = vec![of("yours", n / 3)];
        m.tribute = 12;
        t.tribute = (kind == d::PAY_TRIBUTE).then_some(12);
        t.turns = d::is_peace(kind).then_some(8);
        t.enemy = (kind == d::FULFILL_OBLIGATION).then_some("Meklar".to_owned());
        (m, t)
    }

    /// Every kind, manner, answer and people over the original's own
    /// sheets: nothing reads badly. The original's words do, so the same
    /// search finds its faults.
    #[test]
    fn real_sheets_read_well() {
        let Some((words, strings, species)) = real() else {
            return;
        };
        let sweep = |s: usize| {
            let speaker = &species[s];
            let mut bad = Vec::new();
            let mut look = |said: Option<String>, what: String| {
                let said = said.unwrap_or_default();
                bad.extend(
                    faults(&said)
                        .into_iter()
                        .map(|f| (f, format!("{what}: {said}"))),
                );
            };
            for kind in 0..original::TAGS.len() as u8 {
                for n in (0..30u32).skip(s % 2).step_by(2) {
                    let (mut m, terms) = carrying(kind, n);
                    let sender = Sender {
                        species: speaker,
                        nature: (n % 8) as u8,
                        priority: ((n + u32::from(kind)) % 11) as u8,
                    };
                    let listener = &species[(s + n as usize) % species.len()];
                    for put in 0..7 {
                        m.emphasis = put;
                        let mut dice = Dice::new(seed(n * 31 + s as u32, n, &m));
                        let p = people(listener);
                        let said = speak(&words, &strings, p, sender, &terms, &m, ME, &mut dice);
                        look(said, format!("{kind} put {put} by {speaker}"));
                    }
                    if d::is_pronouncement(kind) {
                        continue;
                    }
                    // Theirs to ours, and every third time theirs to our
                    // counter-offer.
                    let mut terms = terms;
                    if n % 3 == 0 || kind >= d::GIFT && n % 3 == 1 {
                        terms.counter = carrying(d::GIFT, n + 1).1.given;
                        m.counter = vec![moo3_sim::exchange::Item {
                            goods: moo3_sim::exchange::Goods::Tech(0),
                            worth: [1, 1],
                        }];
                    } else {
                        (m.from, m.to) = (ME, THEM);
                    }
                    for k in 0..7 {
                        (m.status, m.reply_emphasis) = (((n + k) % 5) as u8, k as u8);
                        let mut dice = Dice::new(seed(n * 31 + s as u32, n, &m));
                        let p = people(listener);
                        let said = speak(&words, &strings, p, sender, &terms, &m, ME, &mut dice);
                        look(said, format!("{kind} answered {} put {k}", m.status));
                    }
                }
            }
            bad
        };
        // Four at a time, as there are about 80,000 of them.
        let mut bad = std::collections::BTreeMap::<_, Vec<String>>::new();
        for four in (0..species.len()).collect::<Vec<_>>().chunks(4) {
            let found: Vec<_> = std::thread::scope(|t| {
                let all: Vec<_> = four
                    .iter()
                    .map(|&s| {
                        t.spawn({
                            let sweep = &sweep;
                            move || sweep(s)
                        })
                    })
                    .collect();
                all.into_iter().flat_map(|t| t.join().unwrap()).collect()
            });
            for (what, said) in found {
                bad.entry(what).or_default().push(said);
            }
        }
        for (what, all) in &bad {
            println!("{what}: {} times", all.len());
            all.iter().take(8).for_each(|s| println!("    {s}"));
        }
        assert!(bad.is_empty());
        // The same search over the original's own way.
        let old = (0..200).filter(|&n| {
            let m = new(d::GIFT);
            let (mut dice, mut row) = (Dice::new(seed(1, n, &m)), 0);
            let p = people(&species[0]);
            let said = original::speak(&words, &strings, p, &m, ME, &mut dice, &mut row);
            !faults(&said.unwrap()).is_empty()
        });
        assert!(old.count() > 20);
    }

    /// Bug 115: no two kinds make the same request, in any of their words.
    #[test]
    fn real_kinds_share_no_request() {
        let Some((words, strings, species)) = real() else {
            return;
        };
        let mut owner = std::collections::BTreeMap::new();
        for kind in 0..original::TAGS.len() as u8 {
            for carries in [0, 1] {
                let (m, terms) = carrying(kind, carries);
                for n in 0..60 {
                    let mut speech = Speech {
                        words: &words,
                        strings: &strings,
                        people: people(&species[0]),
                        sender: Sender::default(),
                        terms: &terms,
                        kind,
                        class: "Proposal",
                        emphasis: "State",
                        answer: "",
                        status: m.status,
                        own: None,
                        warmth: "plain",
                        dice: &mut Dice::new(seed(7, n, &m)),
                    };
                    let asked = speech.piece("%ITM", false).expect("a request");
                    let first = *owner.entry(asked.clone()).or_insert(kind);
                    assert_eq!(first, kind, "{asked}");
                }
            }
        }
    }

    /// Writes sample speeches to the file `MOO3_SAMPLES` names.
    #[test]
    #[ignore = "writes a file to read through"]
    fn write_samples() {
        let (Some((words, strings, species)), Some(to)) =
            (real(), std::env::var_os("MOO3_SAMPLES"))
        else {
            return;
        };
        let mut out = String::new();
        for n in 0..240u32 {
            let kind = (n % 34) as u8;
            let (mut m, mut terms) = carrying(kind, n + n / 34);
            let answered = n % 4 == 3 && !d::is_pronouncement(kind);
            let put = (n * 5 + n / 34) % 7;
            m.emphasis = put as u8;
            let countered = answered && n % 8 == 7;
            if countered {
                terms.counter = vec![goods("ours", "planet", "Tegmine III", None, 0)];
                m.counter = vec![moo3_sim::exchange::Item {
                    goods: moo3_sim::exchange::Goods::Tech(0),
                    worth: [1, 1],
                }];
            } else if answered {
                (m.from, m.to) = (ME, THEM);
            }
            if answered {
                (m.status, m.reply_emphasis) = ((n / 4 % 5) as u8, put as u8);
            }
            let speaker = &species[n as usize * 7 % species.len()];
            let sender = Sender {
                species: speaker,
                nature: (n % 8) as u8,
                priority: (n % 7) as u8,
            };
            let listener = &species[n as usize % species.len()];
            let mut dice = Dice::new(seed(n, n, &m));
            let p = people(listener);
            let said = speak(&words, &strings, p, sender, &terms, &m, ME, &mut dice);
            let how = if countered {
                format!("answer {} to our counter-offer", m.status)
            } else if answered {
                format!(
                    "answer {} ({})",
                    m.status,
                    original::REPLY_EMPHASIS[put as usize]
                )
            } else {
                original::EMPHASIS[put as usize].to_owned()
            };
            let said = said.unwrap();
            out += &format!("{}. kind {kind}, {how}, {speaker}: {said}\n", n + 1);
        }
        std::fs::write(to, out).unwrap();
    }
}
