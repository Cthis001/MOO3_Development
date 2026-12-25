//! Generic parser for the original game's "spreadsheet" rule files.
//!
//! Each file is Windows-1252 text, one row per line, cells separated by
//! tabs. A file holds any number of tables; anything outside a table is a
//! designer's comment and is ignored:
//!
//! ```text
//! free text comments ...
//! TableStart          <TableName>
//! ColumnHeadingsStart <col 1> <col 2> ...
//! RowHeadingsStart
//! <row key>           <value> <value> ...
//! ...
//! TableEnd
//! ```
//!
//! The first cell of each data row is the row's heading (its key); the
//! remaining cells line up with the column headings. Quirks of the shipped
//! files that this parser accepts, because the original game did:
//!
//! * Blank rows inside a table (used as visual separators) are skipped.
//! * Rows may have more cells than there are columns (trailing notes).
//! * Row keys may repeat within a table and table names may repeat within
//!   a file. Both are kept in order; lookups return the first match and the
//!   repeats are listed in [`Spreadsheet::warnings`].
//! * A stray `TableEnd` outside any table is ignored with a warning.
//!
//! Structural damage (a table that never ends, a table with no headings) is
//! an error.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x6f6180: Finds a table, row, column or cell of a spreadsheet by name.
// - 0x6f61f0: Finds a table, row, column or cell of a spreadsheet by name.
// - 0x6f6270: Finds a table, row, column or cell of a spreadsheet by name.
// - 0x6f62f0: Finds a table, row, column or cell of a spreadsheet by name.
// - 0x6f6350: Finds a table, row, column or cell of a spreadsheet by name.
// - 0x6f6430: Finds a table, row, column or cell of a spreadsheet by name.

use std::fmt;

use crate::error::{DataError, Result};
use crate::modifier::{self, Modifier};
use crate::text::{decode_cp1252, lines};

/// One parsed rule file.
#[derive(Debug, Clone, PartialEq)]
pub struct Spreadsheet {
    /// File name it came from, e.g. `GalaxyConfigurations.txt`.
    pub name: String,
    pub tables: Vec<Table>,
    /// Oddities that did not stop parsing.
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub name: String,
    /// Column headings, not counting the row-heading column.
    pub columns: Vec<String>,
    pub rows: Vec<Row>,
    /// The `RowHeadingsStart` line has text after that word. The original
    /// stops reading at the word (`0x6f5670`), so its data reader
    /// (`0x6f5980`) takes the rest of the line for a first row with empty
    /// cells; `rows` leaves that one out.
    pub text_after_row_headings: bool,
    /// 1-based line number of the `TableStart` line.
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The row heading (first cell), trimmed and unquoted.
    pub key: String,
    /// Remaining cells, trimmed and unquoted. Trailing empty cells are
    /// dropped, so this can be shorter than the column list.
    pub cells: Vec<String>,
    /// 1-based line number in the file.
    pub line: usize,
}

impl Spreadsheet {
    /// Parse raw file bytes (Windows-1252).
    pub fn parse(name: &str, bytes: &[u8]) -> Result<Self> {
        Self::parse_str(name, &decode_cp1252(bytes))
    }

    /// Parse already-decoded text.
    pub fn parse_str(name: &str, text: &str) -> Result<Self> {
        Parser::new(name).run(text)
    }

    /// First table with this name.
    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables.iter().find(|t| t.name == name)
    }

    /// Like [`table`](Self::table) but an error if it is missing.
    pub fn require(&self, name: &str) -> Result<&Table> {
        self.table(name)
            .ok_or_else(|| DataError::rules(&self.name, format!("no table named {name:?}")))
    }

    /// Every table with this name, in file order. A few files repeat a name.
    pub fn tables_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Table> + 'a {
        self.tables.iter().filter(move |t| t.name == name)
    }
}

impl Table {
    /// Index of a column by heading. First match if the heading repeats.
    pub fn column(&self, heading: &str) -> Option<usize> {
        self.columns.iter().position(|c| c == heading)
    }

    /// First row with this key.
    pub fn row(&self, key: &str) -> Option<&Row> {
        self.rows.iter().find(|r| r.key == key)
    }

    /// Cell at (row key, column heading), if both exist and the cell is not
    /// empty.
    pub fn get(&self, key: &str, column: &str) -> Option<Cell<'_>> {
        self.row(key)?.cell(self.column(column)?)
    }

    /// Cell by row and column heading, as an error naming the table if
    /// missing. Used by the typed views.
    pub fn require_cell<'a>(&self, file: &str, row: &'a Row, column: &str) -> Result<Cell<'a>> {
        let i = self.column(column).ok_or_else(|| {
            DataError::rules(file, format!("table {}: no column {column:?}", self.name))
        })?;
        row.cell(i).ok_or_else(|| {
            DataError::rules(
                file,
                format!(
                    "table {}, row {:?} (line {}): column {column:?} is empty",
                    self.name, row.key, row.line
                ),
            )
        })
    }
}

impl Row {
    /// Cell by column index, `None` if missing or empty.
    pub fn cell(&self, column: usize) -> Option<Cell<'_>> {
        self.cells
            .get(column)
            .filter(|s| !s.is_empty())
            .map(|s| Cell(s))
    }

    /// The key parsed as a number. Many tables are keyed by a level or index.
    pub fn key_number(&self) -> Option<f64> {
        parse_number(&self.key)
    }
}

/// A non-empty cell value with typed accessors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell<'a>(pub &'a str);

impl<'a> Cell<'a> {
    pub fn as_str(self) -> &'a str {
        self.0
    }

    pub fn as_f64(self) -> Option<f64> {
        parse_number(self.0)
    }

    /// Integer value. Accepts `3` and `3.0`, rejects `3.5`.
    pub fn as_i64(self) -> Option<i64> {
        let v = parse_number(self.0)?;
        // Exact check keeps this deterministic and lossless.
        (v.fract() == 0.0 && v.abs() < 9.0e15).then_some(v as i64)
    }

    /// Comma-separated list of numbers, e.g. `"150,45,25"`.
    pub fn as_f64_list(self) -> Option<Vec<f64>> {
        self.0.split(',').map(parse_number).collect()
    }

    /// Comma-separated list of integers.
    pub fn as_i64_list(self) -> Option<Vec<i64>> {
        self.0.split(',').map(|s| Cell(s.trim()).as_i64()).collect()
    }

    /// Comma-separated list of words, trimmed, empties dropped.
    pub fn as_words(self) -> Vec<&'a str> {
        self.0
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect()
    }

    /// Modifier expression list, e.g. `"GndCombt = 3, MeansWar += 2"`.
    pub fn as_modifiers(self) -> Result<Vec<Modifier>, modifier::ParseError> {
        modifier::parse_list(self.0)
    }
}

/// Parse a number the way the data writes them. Accepts a leading `+`, and
/// the en dash or minus sign as a minus (one shipped table uses an en dash).
/// Rejects `inf`, `NaN` and anything else that is not plain digits, so a
/// typo in a table cannot sneak a non-finite value into the simulation.
pub fn parse_number(s: &str) -> Option<f64> {
    let s = s.trim();
    let (neg, digits) = match s.chars().next()? {
        '-' | '\u{2013}' | '\u{2212}' => (true, &s[s.chars().next()?.len_utf8()..]),
        '+' => (false, &s[1..]),
        _ => (false, s),
    };
    let ok = !digits.is_empty()
        && digits.bytes().any(|b| b.is_ascii_digit())
        && digits
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-'));
    if !ok {
        return None;
    }
    let v: f64 = digits.parse().ok()?;
    v.is_finite().then_some(if neg { -v } else { v })
}

/// Split a line into cells: tab-separated, each trimmed and unquoted.
fn split_cells(line: &str) -> Vec<String> {
    line.split('\t').map(unquote).collect()
}

/// Strip surrounding double quotes (as written by Excel's text export) and
/// collapse doubled quotes inside.
fn unquote(cell: &str) -> String {
    let t = cell.trim();
    match t.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        Some(inner) => inner.replace("\"\"", "\"").trim().to_owned(),
        None => t.to_owned(),
    }
}

enum State {
    Outside,
    /// Seen `TableStart`, waiting for `ColumnHeadingsStart`.
    WantColumns,
    /// Seen columns, waiting for `RowHeadingsStart`.
    WantRows,
    InRows,
}

struct Parser {
    file: String,
    tables: Vec<Table>,
    warnings: Vec<Warning>,
}

impl Parser {
    fn new(file: &str) -> Self {
        Self {
            file: file.to_owned(),
            tables: Vec::new(),
            warnings: Vec::new(),
        }
    }

    fn error(&self, line: usize, message: impl Into<String>) -> DataError {
        DataError::Sheet {
            file: self.file.clone(),
            line,
            message: message.into(),
        }
    }

    fn warn(&mut self, line: usize, message: String) {
        self.warnings.push(Warning { line, message });
    }

    fn run(mut self, text: &str) -> Result<Spreadsheet> {
        let mut state = State::Outside;
        let mut current: Option<Table> = None;

        for (i, raw) in lines(text).enumerate() {
            let line_no = i + 1;
            let cells = split_cells(raw);
            let head = cells.first().map(String::as_str).unwrap_or("");
            let blank = cells.iter().all(String::is_empty);

            match state {
                State::Outside => match head {
                    "TableStart" => {
                        // Usually the next cell, but some files leave an
                        // empty cell first (`TableStart\t\tMiscParams`).
                        let name = cells[1..]
                            .iter()
                            .find(|c| !c.is_empty())
                            .cloned()
                            .unwrap_or_default();
                        current = Some(Table {
                            name,
                            columns: Vec::new(),
                            rows: Vec::new(),
                            text_after_row_headings: false,
                            line: line_no,
                        });
                        state = State::WantColumns;
                    }
                    "TableEnd" => self.warn(line_no, "TableEnd outside any table".into()),
                    _ => {} // comment
                },
                State::WantColumns | State::WantRows if blank => {}
                State::WantColumns => {
                    if head != "ColumnHeadingsStart" {
                        return Err(self.error(line_no, "expected ColumnHeadingsStart"));
                    }
                    let mut columns: Vec<String> = cells[1..].to_vec();
                    while columns.last().is_some_and(String::is_empty) {
                        columns.pop();
                    }
                    if let Some(t) = current.as_mut() {
                        t.columns = columns;
                    }
                    state = State::WantRows;
                }
                State::WantRows => {
                    if head != "RowHeadingsStart" {
                        return Err(self.error(line_no, "expected RowHeadingsStart"));
                    }
                    if let Some(t) = current.as_mut() {
                        t.text_after_row_headings = cells[1..].iter().any(|c| !c.is_empty());
                    }
                    state = State::InRows;
                }
                State::InRows => match head {
                    "TableEnd" => {
                        if let Some(t) = current.take() {
                            self.finish(t);
                        }
                        state = State::Outside;
                    }
                    "TableStart" | "ColumnHeadingsStart" | "RowHeadingsStart" => {
                        let name = current.as_ref().map(|t| t.name.clone()).unwrap_or_default();
                        return Err(self.error(
                            line_no,
                            format!("{head} inside table {name:?} (missing TableEnd?)"),
                        ));
                    }
                    _ if blank => {}
                    _ => {
                        let mut cells = cells;
                        while cells.len() > 1 && cells.last().is_some_and(String::is_empty) {
                            cells.pop();
                        }
                        let key = cells.remove(0);
                        if let Some(t) = current.as_mut() {
                            t.rows.push(Row {
                                key,
                                cells,
                                line: line_no,
                            });
                        }
                    }
                },
            }
        }

        if let Some(t) = current {
            return Err(self.error(t.line, format!("table {:?} has no TableEnd", t.name)));
        }
        Ok(Spreadsheet {
            name: self.file,
            tables: self.tables,
            warnings: self.warnings,
        })
    }

    fn finish(&mut self, table: Table) {
        for (i, row) in table.rows.iter().enumerate() {
            if !row.key.is_empty() && table.rows[..i].iter().any(|r| r.key == row.key) {
                self.warn(
                    row.line,
                    format!("table {:?}: repeated row key {:?}", table.name, row.key),
                );
            }
        }
        if self.tables.iter().any(|t| t.name == table.name) {
            self.warn(table.line, format!("repeated table name {:?}", table.name));
        }
        self.tables.push(table);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "A note about the table\r\n\
TableStart\tFruit\t\t\r\n\
ColumnHeadingsStart\tCost\tSizes\tNote\t\r\n\
RowHeadingsStart\t\t\t\r\n\
Apple \t5\t\"1,2,3\"\t\"crisp, red\"\r\n\
\t\t\t\r\n\
Pear\t-2.5\t\t\tan extra trailing cell\r\n\
Apple\t9\r\n\
TableEnd\t\t\t\r\n\
TableEnd\r\n";

    #[test]
    fn parses_tables_rows_and_cells() {
        let s = Spreadsheet::parse_str("Fruit.txt", SAMPLE).unwrap();
        assert_eq!(s.tables.len(), 1);
        let t = s.table("Fruit").unwrap();
        assert_eq!(t.columns, ["Cost", "Sizes", "Note"]);
        assert_eq!(t.rows.len(), 3, "blank row skipped");
        assert_eq!(t.get("Apple", "Cost").unwrap().as_i64(), Some(5));
        assert_eq!(
            t.get("Apple", "Sizes").unwrap().as_i64_list(),
            Some(vec![1, 2, 3])
        );
        assert_eq!(t.get("Apple", "Note").unwrap().as_str(), "crisp, red");
        assert_eq!(t.get("Pear", "Cost").unwrap().as_f64(), Some(-2.5));
        assert_eq!(t.get("Pear", "Sizes"), None, "empty cell");
        assert_eq!(t.row("Pear").unwrap().cells[3], "an extra trailing cell");
        // Repeated key: first wins, warning recorded. Stray TableEnd warned.
        assert_eq!(s.warnings.len(), 2, "{:?}", s.warnings);
    }

    #[test]
    fn rejects_unterminated_table() {
        let e = Spreadsheet::parse_str(
            "x.txt",
            "TableStart\tA\nColumnHeadingsStart\tB\nRowHeadingsStart\nr\t1\n",
        )
        .unwrap_err();
        assert!(e.to_string().contains("no TableEnd"), "{e}");
        let e = Spreadsheet::parse_str(
            "x.txt",
            "TableStart\tA\nColumnHeadingsStart\tB\nRowHeadingsStart\nTableStart\tC\n",
        )
        .unwrap_err();
        assert!(e.to_string().contains("line 4"), "{e}");
    }

    #[test]
    fn rejects_missing_headings() {
        let e = Spreadsheet::parse_str("x.txt", "TableStart\tA\nrow\t1\nTableEnd\n").unwrap_err();
        assert!(e.to_string().contains("ColumnHeadingsStart"), "{e}");
    }

    #[test]
    fn table_name_may_follow_an_empty_cell() {
        // As in the shipped bonustables.txt and unrest.txt.
        let text = "TableStart\t\tMiscParams\t\t\n\
ColumnHeadingsStart\tUnicode\tAMB\n\
RowHeadingsStart\t\t\n\
A_MF\tGCMNA_MF\t0\n\
TableEnd\t\t\n\
TableStart\t\tOther\t\n\
ColumnHeadingsStart\tX\n\
RowHeadingsStart\n\
r\t1\n\
TableEnd\n";
        let s = Spreadsheet::parse_str("bonustables.txt", text).unwrap();
        assert!(s.warnings.is_empty(), "{:?}", s.warnings);
        assert_eq!(
            s.table("MiscParams").unwrap().get("A_MF", "AMB"),
            Some(Cell("0"))
        );
        assert!(s.table("Other").is_some());
    }

    #[test]
    fn numbers() {
        assert_eq!(parse_number("+0"), Some(0.0));
        assert_eq!(parse_number("\u{2013}2"), Some(-2.0));
        assert_eq!(parse_number(" 1.318 "), Some(1.318));
        assert_eq!(parse_number(".5"), Some(0.5));
        assert_eq!(parse_number("1e3"), Some(1000.0));
        for bad in ["", "-", "inf", "NaN", "-inf", "1,2", "abc", "0x10", "."] {
            assert_eq!(parse_number(bad), None, "{bad:?}");
        }
        assert_eq!(Cell("3.0").as_i64(), Some(3));
        assert_eq!(Cell("3.5").as_i64(), None);
    }
}
