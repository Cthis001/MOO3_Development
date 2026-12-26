//! The modifier stack: every economic number is "base, plus the additive
//! modifiers, times the multiplicative ones" (`0x418260`, `0x418440`). See
//! `docs/reverse-engineering/economy-formulas.md`.

use moo3_core::{Fixed, StableHash, StateHasher};
use moo3_data::modifier::{Modifier as DataModifier, Op, Value};

/// An 8-character modifier name, as the original stores it: shorter names
/// are padded with spaces on the left (`" MineCap"`, `"  MaxPop"`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct Tag(pub [u8; 8]);

impl Tag {
    /// The tag for `name`; longer names keep their first 8 characters.
    pub const fn new(name: &str) -> Self {
        let b = name.as_bytes();
        let n = if b.len() < 8 { b.len() } else { 8 };
        let mut out = [b' '; 8];
        let mut i = 0;
        while i < n {
            out[8 - n + i] = b[i];
            i += 1;
        }
        Tag(out)
    }
}

impl std::fmt::Display for Tag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&String::from_utf8_lossy(&self.0))
    }
}

/// How an entry combines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Combine {
    Add,
    Sub,
    Mul,
    Div,
    /// `=`: a level, read by code that asks for it; neither sum uses it.
    Set,
}

impl Combine {
    fn code(self) -> u8 {
        match self {
            Self::Add => b'+',
            Self::Sub => b'-',
            Self::Mul => b'*',
            Self::Div => b'/',
            Self::Set => b'=',
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    pub tag: Tag,
    pub op: Combine,
    pub value: Fixed,
}

impl StableHash for Entry {
    fn stable_hash(&self, h: &mut StateHasher) {
        h.bytes(&self.tag.0);
        h.u8(self.op.code());
        h.value(&self.value);
    }
}

/// A fixed-point value from a number read as a decimal, with the fraction
/// truncated as the original's reader does.
pub(crate) fn fixed_from_f64(v: f64) -> Fixed {
    Fixed::from_raw((v * 65536.0) as i64)
}

impl Entry {
    /// An entry from a parsed table modifier; comparisons (requirements)
    /// and random ranges give `None`.
    pub fn from_data(m: &DataModifier) -> Option<Self> {
        let op = match m.op {
            Op::Set => Combine::Set,
            Op::Add => Combine::Add,
            Op::Sub => Combine::Sub,
            Op::Mul => Combine::Mul,
            Op::Div => Combine::Div,
            Op::AtMost | Op::AtLeast | Op::NotEqual => return None,
        };
        let Value::Number(v) = m.value else {
            return None;
        };
        Some(Self {
            tag: Tag::new(&m.tag),
            op,
            value: fixed_from_f64(v),
        })
    }
}

/// A list of modifier entries from any number of sources.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Modifiers(pub Vec<Entry>);

impl Modifiers {
    pub fn push(&mut self, tag: Tag, op: Combine, value: Fixed) {
        self.0.push(Entry { tag, op, value });
    }

    /// `0x418260`: 0, plus every `+` entry, minus every `-` entry.
    pub fn add(&self, tag: Tag) -> Fixed {
        self.0
            .iter()
            .filter(|e| e.tag == tag)
            .fold(Fixed::ZERO, |a, e| match e.op {
                Combine::Add => a + e.value,
                Combine::Sub => a - e.value,
                _ => a,
            })
    }

    /// `0x4182e0`: what raises the value: every `+` entry above 0, and
    /// every `-` entry below 0 (taken away, so added).
    pub fn raising(&self, tag: Tag) -> Fixed {
        self.0
            .iter()
            .filter(|e| e.tag == tag)
            .fold(Fixed::ZERO, |a, e| match e.op {
                Combine::Add if e.value > Fixed::ZERO => a + e.value,
                Combine::Sub if e.value < Fixed::ZERO => a - e.value,
                _ => a,
            })
    }

    /// `0x418390`: what lowers the value: every `+` entry below 0, and
    /// every `-` entry above 0 (taken away). At most 0.
    pub fn lowering(&self, tag: Tag) -> Fixed {
        self.0
            .iter()
            .filter(|e| e.tag == tag)
            .fold(Fixed::ZERO, |a, e| match e.op {
                Combine::Add if e.value < Fixed::ZERO => a + e.value,
                Combine::Sub if e.value > Fixed::ZERO => a - e.value,
                _ => a,
            })
    }

    /// `0x418440`: 1, times every `*` entry, divided by every `/` entry (a
    /// division by 0 is skipped).
    pub fn mul(&self, tag: Tag) -> Fixed {
        self.0
            .iter()
            .filter(|e| e.tag == tag)
            .fold(Fixed::ONE, |a, e| match e.op {
                Combine::Mul => a * e.value,
                Combine::Div => a.checked_div(e.value).unwrap_or(a),
                _ => a,
            })
    }

    /// The last `=` value for `tag`, if any.
    pub fn level(&self, tag: Tag) -> Option<Fixed> {
        self.0
            .iter()
            .rev()
            .find(|e| e.tag == tag && e.op == Combine::Set)
            .map(|e| e.value)
    }

    /// `(base + add) × mul`, the usual way the original applies a tag.
    pub fn apply(&self, tag: Tag, base: Fixed) -> Fixed {
        (base + self.add(tag)) * self.mul(tag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_pad_on_the_left() {
        assert_eq!(&Tag::new("MineCap").0, b" MineCap");
        assert_eq!(&Tag::new("ReseaEff").0, b"ReseaEff");
        assert_eq!(&Tag::new("Cost").0, b"    Cost");
        assert_eq!(Tag::new("MaxPop").to_string(), "  MaxPop");
    }

    #[test]
    fn sums_and_products() {
        let t = Tag::new("ManufEff");
        let other = Tag::new("ReseaEff");
        let mut m = Modifiers::default();
        m.push(t, Combine::Add, Fixed::from_int(3));
        m.push(t, Combine::Sub, Fixed::ONE);
        m.push(t, Combine::Mul, Fixed::from_int(2));
        m.push(t, Combine::Div, Fixed::from_int(4));
        m.push(t, Combine::Div, Fixed::ZERO);
        m.push(t, Combine::Set, Fixed::from_int(9));
        m.push(other, Combine::Add, Fixed::from_int(100));
        assert_eq!(m.add(t), Fixed::from_int(2));
        assert_eq!(m.mul(t), Fixed::from_ratio(1, 2).unwrap());
        assert_eq!(m.level(t), Some(Fixed::from_int(9)));
        // (10 + 2) × 0.5
        assert_eq!(m.apply(t, Fixed::from_int(10)), Fixed::from_int(6));
        assert_eq!(m.add(Tag::new("Nothing")), Fixed::ZERO);
        assert_eq!(m.mul(Tag::new("Nothing")), Fixed::ONE);
    }

    #[test]
    fn from_table_text() {
        let list =
            moo3_data::modifier::parse_list("ReseaEff += 1.5, MeansWar*=.5, GndCombt = 2").unwrap();
        let e: Vec<_> = list.iter().filter_map(Entry::from_data).collect();
        assert_eq!(e.len(), 3);
        assert_eq!(e[0].value, Fixed::from_ratio(3, 2).unwrap());
        assert_eq!(e[1].op, Combine::Mul);
        assert_eq!(e[2].op, Combine::Set);
    }
}
