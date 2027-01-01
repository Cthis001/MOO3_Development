//! What an ambassador says of a message: the words of View Incoming
//! Messages (`MsgTranR`).
//!
//! The original builds them from the `Diplo*` sheets
//! ([`moo3_data::rules::diplo_words`]) with `tDiploMatic`, a sheet-driven
//! statement generator (`0x5cb5e0`, called for each message by
//! `0x43bf00`): a format is picked, each of its words is a string's id or a
//! `%` token, and a token names the table its words are picked from. See
//! "The ambassador's words" in `docs/reverse-engineering/diplomacy.md`.
//!
//! The original rolls C `rand()` when the main screen is built, and keeps
//! the words until the next turn. Here the same dice are seeded from the
//! message itself ([`seed`]), so it reads the same however often it is
//! opened, and neither the game's random stream nor its state is touched.

use moo3_data::rules::diplo_words::DiploWords;
use moo3_data::sheet::Table;
use moo3_data::Strings;
use moo3_sim::diplomacy::Message;

/// `0x5cbbf0`: how a new message is put.
pub(crate) const EMPHASIS: [&str; 7] = [
    "Beg", "Plead", "Reason", "State", "Argue", "Declare", "Demand",
];
/// `0x5cbc30`: how an answer is put.
pub(crate) const REPLY_EMPHASIS: [&str; 7] = [
    "Humble",
    "Appreciative",
    "Polite",
    "Formal",
    "Cool",
    "Cold",
    "Insulting",
];
/// `0x5cbc70`: the answers, by
/// [`status`](moo3_sim::diplomacy::status); the table their words are in.
pub(crate) const REPLIES: [&str; 5] = ["Refusal", "Noanswer", "Stall", "Counter", "Accept"];
/// The kinds' tags (`0x91a064`), as `LeadIns` and `OfferPhrases` have them.
/// Some have no row there.
pub(crate) const TAGS: [&str; 34] = [
    "Embassy",
    "Attaboy",
    "Warning",
    "threat",
    "end tribute to us",
    "DeclareTributeEnd",
    "DeclareSanction",
    "DeclareSanctionIncrease",
    "DeclareEmbargo",
    "DeclareTradeEnd",
    "DeclareTreatyEnd",
    "EndEmbargo",
    "EaseEmbargo",
    "EndSanctions",
    "DeclareWar",
    "tribute",
    "OfferCeaseFire",
    "ProposeArmistice",
    "ProposePeace",
    "OfferConditionalSurrender",
    "OfferUnconditionalSurrender",
    "Nonaggression",
    "DefensiveAlliance",
    "FullAlliance",
    "DemandWar",
    "TradeEconomic",
    "TradeEconomic",
    "TradeIntelligence",
    "TradeOpenBorder",
    "TradeResearch",
    "TradeResearch",
    "Give",
    "Demand",
    "Get",
];
/// The row of `Excuse selection` every ambassador reads: ambassadors are
/// plain leaders (`tLeaderFB`), whose nature is always 0 (`0x68f590`,
/// `0x5cba70`).
const NATURE: &str = "Garden Variety";
/// Formats within formats, at most: the original has no limit, and its
/// sheets nest two deep.
const DEPTH: usize = 6;

/// C `rand()` (`0x7bc1f0`), the original's dice for texts.
#[derive(Debug, Clone)]
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Self {
        Dice(seed)
    }

    fn roll(&mut self) -> usize {
        self.0 = self.0.wrapping_mul(0x41c6_4e6d).wrapping_add(0x3039);
        ((self.0 >> 16) & 0x7fff) as usize
    }

    /// A roll of 0 to `n - 1`, 0 for no `n`.
    pub fn below(&mut self, n: usize) -> usize {
        self.roll() % n.max(1)
    }
}

/// The dice's seed for a message: its turn, its place among those `from`
/// one empire, and what it says (FNV-1a over them).
pub fn seed(turn: u32, place: u32, m: &Message) -> u32 {
    let small = [
        m.kind,
        m.emphasis,
        m.status,
        m.reply_emphasis,
        u8::from(m.counter.is_empty()),
    ];
    [turn, place, m.from.0, m.to.0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .chain(small)
        .fold(0x811c_9dc5, |h, b| {
            (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
        })
}

/// Who speaks to whom.
#[derive(Debug, Clone, Copy, Default)]
pub struct People<'a> {
    /// The other empire's name.
    pub them: &'a str,
    /// The player's empire, ruler and ruler's title.
    pub me: &'a str,
    pub ruler: &'a str,
    pub title: &'a str,
    /// The player's species (string list `SPECS`), a column of the formats.
    pub species: &'a str,
}

/// Whether a message shows as an answer (`0x43bf00`): one's own come back,
/// or one with a counter-offer.
pub(crate) fn is_reply(m: &Message, me: moo3_core::EmpireId) -> bool {
    m.from == me || !m.counter.is_empty()
}

/// The words for `m`, read by `me`; `None` when the sheets have none.
/// `row` is the generator's last row in `LeadIns` and `OfferPhrases`: a
/// kind without a row of its own repeats it, as in the original.
pub fn speak(
    words: &DiploWords,
    strings: &Strings,
    people: People,
    m: &Message,
    me: moo3_core::EmpireId,
    dice: &mut Dice,
    row: &mut usize,
) -> Option<String> {
    let kind = usize::from(m.kind);
    let named = |list: &[&'static str], i: u8| list.get(usize::from(i)).copied().unwrap_or("");
    // `0x5cbcb0`.
    let class = match kind {
        1..=15 => "Declaration",
        31..=33 => "Exchange",
        _ => "Proposal",
    };
    let reply = is_reply(m, me);
    let (class, emphasis, answer) = if reply {
        (
            "Reply",
            named(&REPLY_EMPHASIS, m.reply_emphasis),
            named(&REPLIES, m.status),
        )
    } else {
        (class, named(&EMPHASIS, m.emphasis), "")
    };
    let mut speech = Speech {
        words,
        strings,
        people,
        class,
        emphasis,
        answer,
        reason: match kind {
            1 => "Attaboy",
            14 => "Dow",
            2..=15 => "Bigstick",
            _ => "Threat",
        },
        tag: TAGS.get(kind).copied().unwrap_or(""),
        dice,
        row,
        out: String::new(),
    };
    let format = speech.format()?;
    speech.expand(format, 0);
    let out = speech.out;
    (!out.trim().is_empty()).then_some(out)
}

/// A string by its id, in any case.
pub(crate) fn string<'a>(strings: &'a Strings, tag: &str) -> Option<&'a str> {
    strings
        .get(tag)
        .or_else(|| strings.get(&tag.to_ascii_uppercase()))
}

pub(crate) fn cell(t: &Table, row: usize, column: usize) -> Option<&str> {
    let c = t.rows.get(row)?.cells.get(column)?;
    (!c.is_empty()).then_some(c)
}

pub(crate) fn column(t: &Table, name: &str) -> Option<usize> {
    t.columns.iter().position(|c| c.eq_ignore_ascii_case(name))
}

pub(crate) fn row_named(t: &Table, name: &str) -> Option<usize> {
    t.rows.iter().position(|r| r.key.eq_ignore_ascii_case(name))
}

/// The rows from `first` on, then from the top, each once.
fn around(t: &Table, first: usize) -> impl Iterator<Item = usize> {
    let n = t.rows.len();
    (0..n).map(move |i| (first + i) % n)
}

/// The first cell of a column that is filled, from `first` on (`0x5ccc90`).
fn filled(t: &Table, first: usize, column: usize) -> Option<&str> {
    around(t, first).find_map(|r| cell(t, r, column))
}

/// One message being put into words.
struct Speech<'a, 'd> {
    words: &'a DiploWords,
    strings: &'a Strings,
    people: People<'a>,
    /// `Proposal`, `Declaration`, `Exchange` or `Reply`.
    class: &'static str,
    emphasis: &'static str,
    answer: &'static str,
    reason: &'static str,
    tag: &'static str,
    dice: &'d mut Dice,
    row: &'d mut usize,
    out: String,
}

impl<'a> Speech<'a, '_> {
    /// `0x5cd100`: from a rolled row on, the first format the player's
    /// species may be spoken to with (a blank cell or 1).
    fn format(&mut self) -> Option<&'a str> {
        let name = match self.class {
            "Exchange" => "Proposal",
            c => c,
        };
        let t = self.words.table(&format!("{name} Formats"))?;
        let (species, format) = (column(t, self.people.species)?, column(t, "Format")?);
        let first = self.dice.below(t.rows.len());
        around(t, first)
            .filter(|&r| matches!(cell(t, r, species), None | Some("1")))
            .find_map(|r| cell(t, r, format))
    }

    /// `0x5ccda0` for each word of a format.
    fn expand(&mut self, format: &str, depth: usize) {
        if depth > DEPTH {
            return;
        }
        for token in format.split_whitespace() {
            if token.starts_with('%') {
                self.token(token, depth);
            } else {
                let text = string(self.strings, token).unwrap_or(token);
                self.append(text, depth);
            }
        }
    }

    /// The table and type `Definitions` gives a token: under its own name,
    /// or numbered (`%offer1` is `%offerX`); the answer's own words have no
    /// row (`0x5cb620`).
    fn definition(&self, token: &str) -> Option<(&'a str, &'a str)> {
        let t = self.words.table("Definitions")?;
        let bare = token.trim_end_matches(|c: char| c.is_ascii_digit());
        // `%LDR` and `%ldr%` differ by more than case; exact names first.
        let at = t
            .rows
            .iter()
            .position(|r| r.key == token)
            .or_else(|| row_named(t, token))
            .or_else(|| {
                (bare != token)
                    .then(|| row_named(t, &format!("{bare}X")))
                    .flatten()
            });
        match at {
            Some(r) => Some((
                cell(t, r, column(t, "Tablename")?)?,
                cell(t, r, column(t, "TableType")?)?,
            )),
            None => (token == "%REP").then_some((self.answer, "1")),
        }
    }

    fn token(&mut self, token: &str, depth: usize) {
        let Some((name, kind)) = self.definition(token) else {
            return;
        };
        let picked = match kind {
            "0" => return self.person(token),
            "1" => self.emphatic(name),
            "2" => self.phrase(name),
            // The row the message's class names.
            "3" => self.words.table(name).and_then(|t| {
                let r = row_named(t, self.class)?;
                filled(t, r, column(t, "Format")?)
            }),
            "7" => self.excuse(name),
            // 4, 5 and 6 are lists of goods, which no message reaches: the
            // original never names their row.
            _ => None,
        };
        // `0x5cc940`: a string's id, or a format of its own.
        if let Some(cell) = picked {
            match string(self.strings, cell) {
                Some(text) => self.append(text, depth),
                None => self.expand(cell, depth + 1),
            }
        }
    }

    /// `0x5caf90`.
    fn person(&mut self, token: &str) {
        if token.eq_ignore_ascii_case("%AMB") {
            let id = if self.out.is_empty() {
                "AMBSADRU"
            } else {
                "AMBSADRL"
            };
            if let Some(text) = string(self.strings, id) {
                self.out.push_str(&text.replace("%race%", self.people.them));
            }
        } else {
            self.out
                .push_str(self.named(token.trim_matches('%')).unwrap_or(""));
        }
    }

    fn named(&self, word: &str) -> Option<&'a str> {
        match word {
            "name" => Some(self.people.ruler),
            "race" => Some(self.people.me),
            "ldr" => Some(self.people.title),
            _ => None,
        }
    }

    /// Words by emphasis (`ProposalActionBeg`): from a rolled row on, the
    /// first for any speaker (`0x5caa30`). The rows for one race or
    /// religion are never picked, as in the original.
    fn emphatic(&mut self, name: &str) -> Option<&'a str> {
        let class = if self.class == "Reply" {
            "Reply"
        } else {
            "Proposal"
        };
        let t = self
            .words
            .table(&format!("{class}{name}{}", self.emphasis))?;
        let tag = column(t, "TextTag")?;
        let first = self.dice.below(t.rows.len());
        let r = around(t, first)
            .find(|&r| (0..4).all(|c| cell(t, r, c) == Some("0")) && cell(t, r, tag).is_some())?;
        cell(t, r, tag)
    }

    /// `0x5cb680`: the row of the message's kind, or the last one used; an
    /// exchange rolls among the fifteen things given or asked.
    fn phrase(&mut self, name: &str) -> Option<&'a str> {
        let t = self.words.table(name)?;
        if self.class == "Exchange" {
            *self.row = self.dice.below(15) + 0x20;
        } else if self.class != "Reply" {
            let tag = column(t, "Tag")?;
            let own = (0..t.rows.len()).find(|&r| cell(t, r, tag) == Some(self.tag));
            *self.row = own.unwrap_or(*self.row);
        }
        filled(t, *self.row, column(t, "Choice1")?)
    }

    /// `0x5caeb0`: a kind of excuse by the ambassador's nature, weighted,
    /// then any of that kind's for this sort of message.
    fn excuse(&mut self, name: &str) -> Option<&'a str> {
        let t = self.words.table(name)?;
        let r = row_named(t, NATURE)?;
        let weights: Vec<usize> = (0..t.columns.len())
            .map(|c| cell(t, r, c).and_then(|v| v.parse().ok()).unwrap_or(0))
            .collect();
        // `0x5cd390`: at most, not under, so the first has one roll more.
        let roll = self.dice.below(weights.iter().sum());
        let mut sum = 0;
        let kind = weights.iter().position(|w| {
            sum += w;
            roll <= sum
        })?;
        let list = format!("{}{}", t.columns.get(kind)?, self.reason);
        let t = self.words.table(&list)?;
        let first = self.dice.below(t.rows.len());
        filled(t, first, 0)
    }

    /// A string's text, with the `%word%`s in it put in: those the
    /// original knows (`0x5cb450`), and nothing for the others.
    fn append(&mut self, text: &str, depth: usize) {
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('%') {
            let Some((word, after)) = after.split_once('%') else {
                break;
            };
            self.out.push_str(before);
            if word == "mode" {
                if depth < DEPTH {
                    self.token("%mode%", depth + 1);
                }
            } else if let Some(with) = self.named(word) {
                self.out.push_str(with);
            }
            rest = after;
        }
        self.out.push_str(rest);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use moo3_core::EmpireId;
    use moo3_data::rules::{diplo_words, RuleSet};
    use moo3_data::sheet::Spreadsheet;
    use moo3_data::strings::StringTable;

    const ME: EmpireId = EmpireId(1);
    const THEM: EmpireId = EmpireId(2);

    pub(crate) fn sheet(set: &mut RuleSet, file: &str, tables: &[(&str, &[&str])]) {
        let mut text = String::new();
        for (name, rows) in tables {
            text += &format!("TableStart\t{name}\n");
            text += &format!("ColumnHeadingsStart\t{}\n", rows[0].replace('|', "\t"));
            text += "RowHeadingsStart\n";
            for r in &rows[1..] {
                text += &format!("{}\n", r.replace('|', "\t"));
            }
            text += "TableEnd\n";
        }
        set.insert(Spreadsheet::parse_str(file, &text).unwrap());
    }

    /// Made-up sheets, laid out as the original's.
    fn fixture() -> (DiploWords, Strings) {
        let mut set = RuleSet::default();
        let definitions: &[&str] = &[
            "Tablename|TableType",
            "%AMB|n/a|0",
            "%STY|Style|1",
            "%ITM|Deals|2",
            "%offerX|Things|2",
            "%BODY|Bodies|3",
            "%RSN|Excuse selection|7",
        ];
        sheet(
            &mut set,
            "Diplo.txt",
            &[
                ("Definitions", definitions),
                (
                    "Bodies",
                    &["Format", "Proposal|%ITM STOP", "Declaration|%ITM"],
                ),
            ],
        );
        sheet(
            &mut set,
            "DiploFormatLists.txt",
            &[
                (
                    "Proposal Formats",
                    &[
                        "Blob|Cube|Seam|Format",
                        "1|1|0|0|%AMB SAYS %STY %BODY",
                        "2|0|1|0|%AMB CUBE",
                        "3|0|0|1|%AMB HUMS GAP OPENS WISH",
                    ],
                ),
                ("Declaration Formats", &["Blob|Format", "1||%RSN by %AMB"]),
                ("Reply Formats", &["Blob|Format", "1|1|%REP to_you %NONE"]),
            ],
        );
        let head = "Speaking|Target|Leader|Religion|TextTag";
        sheet(
            &mut set,
            "DiploPEmphasisLists.txt",
            &[
                (
                    "ProposalStyleBeg",
                    &[head, "1|3|0|0|0|WRONG", "2|0|0|0|0|PLEASE"],
                ),
                ("ProposalStyleDemand", &[head, "1|0|0|0|0|NOW"]),
                ("ReplyRefusalCool", &[head, "1|0|0|0|0|NOTHANKS"]),
            ],
        );
        sheet(
            &mut set,
            "DiploOffers.txt",
            &[(
                "Deals",
                &[
                    "Tag|Choice1",
                    "1|First|FIRST",
                    "2|TradeEconomic|",
                    "3|FullAlliance|ALLY",
                ],
            )],
        );
        sheet(
            &mut set,
            "DiploExcuses.txt",
            &[
                (
                    "Excuse selection",
                    &["Bold|Shy", "Other|0|9", "Garden Variety|5|0"],
                ),
                ("BoldDow", &["One", "1|SORRY"]),
                ("BoldBigstick", &["One", "1|STICK"]),
            ],
        );
        let mut strings = Strings::default();
        strings.insert(StringTable::parse_str(
            "wsX.txt",
            "\\*AMBSADRU The %race% envoy\n\\*AMBSADRL the %race% envoy\n\\*SAYS  says\n\\*CUBE  hums\n\
             \\*PLEASE , please, %name%:\n\\*NOW  at once:\n\\*ALLY  join %race%\n\\*FIRST  first\n\
             \\*HUMS , hums\n\\*GAP  \n\\*OPENS : \"\n\\*WISH : I wish\n\
             \\*STOP .\n\\*NOTHANKS No, %ldr%%what%. \n\\*SORRY Sorry, says \n\\*STICK Watch out, says \n",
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

    fn say(m: &Message, species: &str, row: &mut usize) -> Option<String> {
        let (words, strings) = fixture();
        // Whatever the dice, the fixture leaves one choice.
        let mut all = (0..50).map(|n| {
            let mut r = *row;
            let mut dice = Dice::new(seed(3, n, m));
            let said = speak(&words, &strings, people(species), m, ME, &mut dice, &mut r);
            (said, r)
        });
        let first = all.next().unwrap();
        assert!(all.all(|x| x == first));
        *row = first.1;
        first.0
    }

    #[test]
    fn a_proposal_is_put_together_from_the_sheets() {
        let mut row = 0;
        let ally = Message::new(23, THEM, ME, 0, false);
        assert_eq!(
            say(&ally, "Blob", &mut row).unwrap(),
            "The Zorg envoy says, please, Ada: join Terra."
        );
        assert_eq!(row, 2);
        // Demanded, not begged.
        let ally = Message::new(23, THEM, ME, 6, false);
        let said = say(&ally, "Blob", &mut row).unwrap();
        assert_eq!(said, "The Zorg envoy says at once: join Terra.");
        // The format is the listener's species'.
        assert_eq!(say(&ally, "Cube", &mut row).unwrap(), "The Zorg envoy hums");
        assert_eq!(say(&ally, "Unheard", &mut row), None);
    }

    /// `0x6ea220` adds a string to the words as it stands: a space before a
    /// stop and two stops that meet stay, as in the original (bug 117).
    #[test]
    fn pieces_are_joined_as_they_are_written() {
        let ally = Message::new(23, THEM, ME, 0, false);
        assert_eq!(
            say(&ally, "Seam", &mut 0).unwrap(),
            "The Zorg envoy, hums : \": I wish"
        );
    }

    /// QA's gift: "ambassador, ponders . ". We desire". The original's own
    /// sheets and strings, joined as its program joins them, read so.
    #[test]
    fn a_real_gift_keeps_the_originals_stray_marks() {
        let Some(dir) = std::env::var_os("MOO3_INSTALL_DIR") else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let install = moo3_data::install::Install::open(dir).unwrap();
        let words = diplo_words::load(&install.rules().unwrap());
        let strings = install.strings("English").unwrap();
        let people = people("Humanoid");
        let say = |kind: u8, n: u32| {
            let m = Message::new(kind, THEM, ME, 3, false);
            let mut dice = Dice::new(seed(109, n, &m));
            speak(&words, &strings, people, &m, ME, &mut dice, &mut 0).unwrap()
        };
        assert!((0..500).any(|n| say(31, n).contains(" . \". We ")));
    }

    /// QA's Peace Accord: "on these terms: ." with nothing after it. The
    /// sheet's `%value%` is read from a field of the message (`0x5cd230`)
    /// that nothing in the original ever fills.
    #[test]
    fn a_real_peace_accord_names_no_terms() {
        let Some(dir) = std::env::var_os("MOO3_INSTALL_DIR") else {
            eprintln!("skipped: set MOO3_INSTALL_DIR to a Master of Orion 3 install to run");
            return;
        };
        let install = moo3_data::install::Install::open(dir).unwrap();
        let words = diplo_words::load(&install.rules().unwrap());
        let strings = install.strings("English").unwrap();
        for n in 0..200 {
            let m = Message::new(18, THEM, ME, 3, false);
            let mut dice = Dice::new(seed(109, n, &m));
            let people = people("Humanoid");
            let said = speak(&words, &strings, people, &m, ME, &mut dice, &mut 0).unwrap();
            let (_, after) = said.split_once("on these terms: ").expect(&said);
            assert!(!after.starts_with(char::is_alphanumeric), "{said}");
            assert!(!said.contains('%'), "{said}");
        }
    }

    #[test]
    fn a_kind_without_a_row_repeats_the_last_one() {
        let mut row = 0;
        let pact = Message::new(21, THEM, ME, 0, false);
        assert!(say(&pact, "Blob", &mut row).unwrap().ends_with(" first."));
        // A row with no words goes down to one that has some.
        let trade = Message::new(25, THEM, ME, 0, false);
        assert!(say(&trade, "Blob", &mut row)
            .unwrap()
            .ends_with(" join Terra."));
        assert_eq!(row, 1);
        assert!(say(&pact, "Blob", &mut row)
            .unwrap()
            .ends_with(" join Terra."));
    }

    #[test]
    fn declarations_have_excuses_and_answers_their_own_words() {
        let mut row = 0;
        // A word that is no string's id stands for itself.
        let war = Message::new(14, THEM, ME, 3, false);
        let said = say(&war, "Blob", &mut row).unwrap();
        assert_eq!(said, "Sorry, says bythe Zorg envoy");
        let sanctions = Message::new(6, THEM, ME, 3, false);
        assert!(say(&sanctions, "Blob", &mut row)
            .unwrap()
            .starts_with("Watch out"));
        let mut own = Message::new(21, ME, THEM, 0, false);
        (own.status, own.reply_emphasis) = (0, 4);
        // `%ldr%` is the title; a word the original does not know is left out.
        assert_eq!(say(&own, "Blob", &mut row).unwrap(), "No, Queen. to_you");
    }

    #[test]
    fn without_sheets_there_are_no_words() {
        let m = Message::new(23, THEM, ME, 0, false);
        let (_, strings) = fixture();
        let mut dice = Dice::new(1);
        let none = DiploWords::default();
        let said = speak(&none, &strings, people("Blob"), &m, ME, &mut dice, &mut 0);
        assert_eq!(said, None);
    }

    #[test]
    fn the_dice_are_the_c_librarys() {
        // `rand()` from seed 1, as the C standard's own example.
        let mut d = Dice::new(1);
        assert_eq!([d.roll(), d.roll(), d.roll()], [16838, 5758, 10113]);
    }
}
