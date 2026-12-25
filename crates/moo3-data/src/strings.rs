//! The original game's display text: the `wStrings.mob` string tables.
//!
//! `GameData/English/wStrings.mob` holds 64 UTF-16 text files, one per screen
//! or subject (`wsTechnology.txt`, `wsHelpText.txt` ...). Four kinds of line
//! carry data:
//!
//! * `\*KEY text` : a string. The key is up to 8 characters (a few are
//!   longer), followed by a space or tab and the text. Following lines that
//!   start with none of the markers below belong to the same string, so
//!   encyclopedia entries span many lines.
//! * `|KEY|"text"` : a one-line string in quotes (a space may sit between
//!   the second `|` and the quote).
//! * `\!NAME` starts a list (the names of an enum, e.g. `GVTYP` is the
//!   government types) and each following `\-text` line is one item.
//! * `\\ comment` lines and blank lines between entries are ignored.
//!
//! Four shipped lines hold a second `\*KEY` (`SPY70`'s holds `SPY71`): it
//! starts its own string there, as the original shows them.
//!
//! Files are UTF-16 little-endian with a byte-order mark, except
//! `wsCredits.txt`, which is big-endian; the mark decides. Text before the
//! first entry is a file header and is ignored. A key that appears twice in
//! one file keeps its first text and is listed in [`StringTable::warnings`]
//! (the shipped files have 24 such repeats).
//!
//! Strings keep the game's own markup (`/p` paragraph breaks, `%count%`
//! style placeholders); turning those into layout is the client's job.

use std::collections::BTreeMap;
use std::io::{Read, Seek};
use std::path::Path;

use crate::error::{DataError, Result};
use crate::mob::MobArchive;
use crate::sheet::Warning;

/// One parsed string file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StringTable {
    /// File name it came from, e.g. `wsTechnology.txt`.
    pub name: String,
    /// Key -> text. A `BTreeMap` so iteration order is fixed.
    pub strings: BTreeMap<String, String>,
    /// List name -> items, in file order.
    pub lists: BTreeMap<String, Vec<String>>,
    /// Oddities that did not stop parsing.
    pub warnings: Vec<Warning>,
}

impl StringTable {
    /// Parse a file's raw bytes (UTF-16 with a byte-order mark).
    pub fn parse(name: &str, bytes: &[u8]) -> Result<Self> {
        let text = decode_utf16(name, bytes)?;
        Ok(Self::parse_str(name, &text))
    }

    /// Parse already-decoded text.
    pub fn parse_str(name: &str, text: &str) -> Self {
        Parser::new(name).run(text)
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.strings.get(key).map(String::as_str)
    }

    pub fn list(&self, name: &str) -> Option<&[String]> {
        self.lists.get(name).map(Vec::as_slice)
    }
}

/// Every string file of a language, keyed by lower-cased file stem.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Strings {
    tables: BTreeMap<String, StringTable>,
    /// Keys in capitals, with the first file that has each and the key as
    /// written there.
    capitals: BTreeMap<String, (String, String)>,
}

impl Strings {
    /// Load every `.txt` file inside a `wStrings.mob` archive.
    pub fn from_archive<R: Read + Seek>(archive: &mut MobArchive<R>) -> Result<Self> {
        let entries: Vec<_> = archive
            .files()
            .filter(|e| e.name.to_ascii_lowercase().ends_with(".txt"))
            .cloned()
            .collect();
        let mut all = Self::default();
        for entry in entries {
            let bytes = archive.read_entry(&entry)?;
            let file_name = entry.name.rsplit(['/', '\\']).next().unwrap_or(&entry.name);
            all.insert(StringTable::parse(file_name, &bytes)?);
        }
        Ok(all)
    }

    /// Open `wStrings.mob` at `path` and load it.
    pub fn from_mob_file(path: impl AsRef<Path>) -> Result<Self> {
        Self::from_archive(&mut MobArchive::open(path)?)
    }

    pub fn insert(&mut self, table: StringTable) {
        let stem = table
            .name
            .rsplit_once('.')
            .map_or(table.name.as_str(), |(s, _)| s)
            .to_ascii_lowercase();
        // A file read again: what it held may be another's now.
        let again = self.tables.insert(stem.clone(), table).is_some();
        if again {
            self.capitals.clear();
        }
        let read = self.tables.iter().filter(|(f, _)| again || **f == stem);
        for (file, table) in read {
            for key in table.strings.keys() {
                let at = self.capitals.entry(key.to_ascii_uppercase());
                let here = || (file.clone(), key.clone());
                at.and_modify(|first| {
                    if *file < first.0 {
                        *first = here();
                    }
                })
                .or_insert_with(here);
            }
        }
    }

    /// A file by name, with or without `.txt`, ignoring case.
    pub fn table(&self, name: &str) -> Option<&StringTable> {
        let lower = name.to_ascii_lowercase();
        let stem = lower.strip_suffix(".txt").unwrap_or(&lower);
        self.tables.get(stem)
    }

    pub fn tables(&self) -> impl Iterator<Item = &StringTable> {
        self.tables.values()
    }

    pub fn len(&self) -> usize {
        self.tables.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tables.is_empty()
    }

    /// Look a key up in every file, in file-name order. Keys are meant to
    /// be unique across files; the first match wins. Case does not matter,
    /// as in the original (`0x6e8490` puts the key in capitals): the tech
    /// sheet's `TBWrpD03` is `TBWRPD03` in the strings. A key written just
    /// as asked for comes before one that differs in case.
    pub fn get(&self, key: &str) -> Option<&str> {
        let exact = self.tables.values().find_map(|t| t.get(key));
        exact.or_else(|| {
            let (file, key) = self.capitals.get(&key.to_ascii_uppercase())?;
            self.tables.get(file)?.get(key)
        })
    }

    /// A list by name, from any file.
    pub fn list(&self, name: &str) -> Option<&[String]> {
        self.tables.values().find_map(|t| t.list(name))
    }
}

/// Decode UTF-16 text, choosing the byte order from the byte-order mark
/// (little-endian when there is none). Unpaired surrogates are an error.
pub fn decode_utf16(name: &str, bytes: &[u8]) -> Result<String> {
    let (big_endian, body) = match bytes {
        [0xFE, 0xFF, rest @ ..] => (true, rest),
        [0xFF, 0xFE, rest @ ..] => (false, rest),
        _ => (false, bytes),
    };
    if body.len() % 2 != 0 {
        return Err(DataError::Text {
            file: name.to_owned(),
            message: "odd number of bytes for UTF-16 text".into(),
        });
    }
    let units = body.chunks_exact(2).map(|c| {
        let pair = [c[0], c[1]];
        if big_endian {
            u16::from_be_bytes(pair)
        } else {
            u16::from_le_bytes(pair)
        }
    });
    char::decode_utf16(units)
        .collect::<std::result::Result<String, _>>()
        .map_err(|e| DataError::Text {
            file: name.to_owned(),
            message: format!("bad UTF-16: {e}"),
        })
}

/// What the line being read belongs to.
enum Open {
    Nothing,
    /// A `\*` string; text lines are appended to it.
    String {
        key: String,
        line: usize,
    },
    /// A `\!` list; `\-` lines are added to it.
    List(String),
}

struct Parser {
    table: StringTable,
    open: Open,
    /// Lines of the open string, trailing blank lines trimmed when it closes.
    text: Vec<String>,
}

impl Parser {
    fn new(name: &str) -> Self {
        Self {
            table: StringTable {
                name: name.to_owned(),
                ..StringTable::default()
            },
            open: Open::Nothing,
            text: Vec::new(),
        }
    }

    fn warn(&mut self, line: usize, message: String) {
        self.table.warnings.push(Warning { line, message });
    }

    fn run(mut self, text: &str) -> StringTable {
        let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
        for (i, raw) in crate::text::lines(text).enumerate() {
            let line_no = i + 1;
            if let Some(rest) = raw.strip_prefix("\\*") {
                self.close();
                let (key, value) = split_key(rest);
                if key.is_empty() {
                    self.warn(line_no, "string with no key".into());
                    continue;
                }
                self.open = Open::String {
                    key: key.to_owned(),
                    line: line_no,
                };
                self.push_text(line_no, value);
            } else if let Some(rest) = raw.strip_prefix('|') {
                self.close();
                self.quoted(line_no, rest);
            } else if let Some(name) = raw.strip_prefix("\\!").or_else(|| self.bare_list(raw)) {
                if !raw.starts_with('\\') {
                    self.warn(line_no, "list start without the leading `\\`".into());
                }
                self.close();
                let name = name.trim();
                if self.table.lists.contains_key(name) {
                    self.warn(line_no, format!("repeated list {name:?}"));
                }
                self.table.lists.insert(name.to_owned(), Vec::new());
                self.open = Open::List(name.to_owned());
            } else if let Some(item) = raw.strip_prefix("\\-") {
                match &self.open {
                    Open::List(name) => {
                        if let Some(items) = self.table.lists.get_mut(name) {
                            items.push(item.trim_end().to_owned());
                        }
                    }
                    _ => self.warn(line_no, "list item outside a list".into()),
                }
            } else if raw.starts_with("\\\\") {
                // Comment. Comments sit between entries, so one ends a string.
                self.close();
            } else if let Open::String { .. } = self.open {
                self.push_text(line_no, raw);
            }
            // Any other line is header text before the first entry or a
            // blank line inside a list: ignored on purpose.
        }
        self.close();
        self.table
    }

    /// Add a line to the open string. A `\*KEY` inside the line ends the
    /// string there and starts its own.
    fn push_text(&mut self, line: usize, mut value: &str) {
        while let Some((before, rest)) = value.split_once("\\*") {
            self.text.push(before.trim_end().to_owned());
            self.close();
            let (key, after) = split_key(rest);
            self.open = Open::String {
                key: key.to_owned(),
                line,
            };
            value = after;
        }
        self.text.push(value.to_owned());
    }

    /// `!NAME` with the backslash missing (one shipped file has this typo).
    /// Only taken as a list start between entries, never inside a string.
    fn bare_list<'a>(&self, raw: &'a str) -> Option<&'a str> {
        if matches!(self.open, Open::String { .. }) {
            return None;
        }
        raw.strip_prefix('!')
            .filter(|n| !n.is_empty() && n.trim().chars().all(|c| c.is_ascii_alphanumeric()))
    }

    /// `KEY|"text"` (the leading `|` already removed).
    fn quoted(&mut self, line_no: usize, rest: &str) {
        let Some((key, value)) = rest.split_once('|') else {
            self.warn(line_no, "`|` line without a closing `|`".into());
            return;
        };
        let value = value.trim();
        let value = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .unwrap_or(value);
        self.add(line_no, key.trim().to_owned(), value.to_owned());
    }

    fn close(&mut self) {
        let open = std::mem::replace(&mut self.open, Open::Nothing);
        if let Open::String { key, line } = open {
            // The first line stays as it is: `SPACE`'s text is one space.
            while self.text.len() > 1 && self.text.last().is_some_and(|l| l.trim().is_empty()) {
                self.text.pop();
            }
            let text = std::mem::take(&mut self.text).join("\n");
            self.add(line, key, text);
        }
        self.text.clear();
    }

    fn add(&mut self, line: usize, key: String, text: String) {
        match self.table.strings.entry(key) {
            std::collections::btree_map::Entry::Occupied(e) => {
                let message = format!("repeated key {:?}; first one kept", e.key());
                self.warn(line, message);
            }
            std::collections::btree_map::Entry::Vacant(e) => {
                e.insert(text);
            }
        }
    }
}

/// Split `KEY text` at the first space or tab.
fn split_key(rest: &str) -> (&str, &str) {
    match rest.find([' ', '\t']) {
        Some(i) => (&rest[..i], &rest[i + 1..]),
        None => (rest.trim_end(), ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16le(s: &str) -> Vec<u8> {
        let mut v = vec![0xFF, 0xFE];
        v.extend(s.encode_utf16().flat_map(u16::to_le_bytes));
        v
    }

    const SAMPLE: &str = "\u{FEFF}Header line, ignored\r\n\
\\\\ a comment\r\n\
\\*CMNDONE DONE\r\n\
\\*CMNTAB\tTabbed text\r\n\
\\*LONG First line. /p/p\r\n\
\r\n\
\u{20}\u{20}Base Cost is 110 AUs\r\n\
\r\n\
\\*CMNDONE second copy\r\n\
\\*EMPTY\r\n\
\\!GVTYP\r\n\
\\-Unique\r\n\
\\-Despotism\r\n\
\r\n\
|E3SELECT|\"SELECT\"\r\n\
|SSECHEAD| \"STATE SECURITY\"\r\n\
\\-stray\r\n\
!FLUJB\r\n\
\\-Mining\r\n";

    #[test]
    fn parses_every_line_kind() {
        let t = StringTable::parse("ws.txt", &utf16le(SAMPLE)).unwrap();
        assert_eq!(t.get("CMNDONE"), Some("DONE"));
        assert_eq!(t.get("CMNTAB"), Some("Tabbed text"));
        assert_eq!(
            t.get("LONG"),
            Some("First line. /p/p\n\n  Base Cost is 110 AUs")
        );
        assert_eq!(t.get("EMPTY"), Some(""));
        assert_eq!(
            t.list("GVTYP"),
            Some(&["Unique".to_owned(), "Despotism".to_owned()][..])
        );
        assert_eq!(t.get("E3SELECT"), Some("SELECT"));
        assert_eq!(t.get("SSECHEAD"), Some("STATE SECURITY"));
        assert_eq!(t.list("FLUJB"), Some(&["Mining".to_owned()][..]));
        // Repeated key keeps the first; the stray list item and the list
        // start without a backslash are reported.
        assert_eq!(t.warnings.len(), 3, "{:?}", t.warnings);
        assert_eq!(t.warnings[0].line, 9);
    }

    #[test]
    fn byte_order_mark_picks_endianness() {
        let mut be = vec![0xFE, 0xFF];
        be.extend("\\*K v".encode_utf16().flat_map(u16::to_be_bytes));
        assert_eq!(
            StringTable::parse("c.txt", &be).unwrap().get("K"),
            Some("v")
        );
        let le: Vec<u8> = "\\*K v".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(
            StringTable::parse("n.txt", &le).unwrap().get("K"),
            Some("v")
        );
    }

    #[test]
    fn a_key_inside_a_line_starts_its_own_string() {
        let t = StringTable::parse_str("ws.txt", "\\*AAA one. \\*BBB two\nmore \\*DDD y\n\\*CCC x");
        assert_eq!(t.get("AAA"), Some("one."));
        assert_eq!(t.get("BBB"), Some("two\nmore"));
        assert_eq!(t.get("DDD"), Some("y"));
        assert_eq!(t.get("CCC"), Some("x"));
    }

    #[test]
    fn a_key_is_found_whatever_its_case() {
        // The tech sheet's `TBWrpD03` is `TBWRPD03` in `wsTechnology.txt`;
        // the original's lookup (`0x6e8490`) ignores case.
        let mut all = Strings::default();
        all.insert(StringTable::parse_str(
            "wsB.txt",
            "\\*TBWRPD03 drives\n\\*Both B",
        ));
        all.insert(StringTable::parse_str(
            "wsA.txt",
            "\\*BOTH A\n\\*TBArmr01 armour",
        ));
        assert_eq!(all.get("TBWrpD03"), Some("drives"));
        assert_eq!(all.get("tbarmr01"), Some("armour"));
        // A key written just so comes first, then the first file's.
        assert_eq!(all.get("Both"), Some("B"));
        assert_eq!(all.get("BOTH"), Some("A"));
        assert_eq!(all.get("both"), Some("A"));
        // A file read again replaces what it held.
        all.insert(StringTable::parse_str("wsB.txt", "\\*Both B"));
        assert_eq!(all.get("TBWrpD03"), None);
        assert_eq!(all.get("none"), None);
    }

    #[test]
    fn keeps_a_text_that_is_only_a_space() {
        let t = StringTable::parse_str("wsX.txt", "\\*SPACE  \n\n\\*NONE\n\n\\*AAA one\n \n");
        assert_eq!(t.get("SPACE"), Some(" "));
        assert_eq!(t.get("NONE"), Some(""));
        assert_eq!(t.get("AAA"), Some("one"));
    }

    #[test]
    fn rejects_broken_utf16() {
        assert!(decode_utf16("x", &[0xFF, 0xFE, 0x41]).is_err());
        // Lone high surrogate.
        assert!(decode_utf16("x", &[0xFF, 0xFE, 0x00, 0xD8]).is_err());
    }

    #[test]
    fn strings_look_up_across_files() {
        let mut s = Strings::default();
        s.insert(StringTable::parse_str(
            "wsA.txt",
            "\\*AAA one\n\\!LST\n\\-x",
        ));
        s.insert(StringTable::parse_str("wsB.txt", "\\*BBB two"));
        assert_eq!(s.len(), 2);
        assert_eq!(s.get("BBB"), Some("two"));
        assert_eq!(s.list("LST").map(<[String]>::len), Some(1));
        assert!(s.table("WSA.TXT").is_some());
        assert!(s.get("nope").is_none());
    }
}
