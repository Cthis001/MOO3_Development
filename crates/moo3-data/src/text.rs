//! Text decoding for the original data files.
//!
//! The rule tables were written on Windows in 2002 and are Windows-1252, not
//! UTF-8: they contain curly apostrophes (0x92), ellipses (0x85) and in one
//! place an en dash (0x96) used as a minus sign.

/// Unicode code points for bytes 0x80..=0x9F in Windows-1252. The five
/// bytes the code page leaves undefined map to the C1 control of the same
/// value, as WHATWG's decoder does.
const CP1252_HIGH: [char; 32] = [
    '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}',
    '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
];

/// Decode Windows-1252 bytes. Never fails: every byte maps to a character.
pub fn decode_cp1252(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| match b {
            0x80..=0x9F => CP1252_HIGH[usize::from(b - 0x80)],
            _ => char::from(b),
        })
        .collect()
}

/// Split text into lines, accepting CRLF, LF or a lone CR as the line end.
/// The shipped files mostly use CRLF but not all of them.
pub fn lines(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = Some(text);
    std::iter::from_fn(move || {
        let s = rest?;
        match s.find(['\r', '\n']) {
            Some(i) => {
                let skip = if s[i..].starts_with("\r\n") { 2 } else { 1 };
                rest = Some(&s[i + skip..]);
                Some(&s[..i])
            }
            None => {
                rest = None;
                (!s.is_empty()).then_some(s)
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_windows_1252_specials() {
        assert_eq!(decode_cp1252(b"it\x92s\x85"), "it\u{2019}s\u{2026}");
        assert_eq!(decode_cp1252(b"\x962"), "\u{2013}2");
        assert_eq!(decode_cp1252(b"caf\xe9"), "caf\u{e9}");
    }

    #[test]
    fn splits_any_line_ending() {
        let v: Vec<_> = lines("a\r\nb\nc\rd").collect();
        assert_eq!(v, ["a", "b", "c", "d"]);
        let v: Vec<_> = lines("a\r\n\r\nb\r\n").collect();
        assert_eq!(v, ["a", "", "b"]);
        assert_eq!(lines("").count(), 0);
    }
}
