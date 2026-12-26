//! The modifier expressions used inside table cells.
//!
//! Many tables describe effects as a comma-separated list of
//! `TAG OP VALUE` items, for example in `racemodifiers.txt`:
//!
//! ```text
//! GndCombt = 3, MeansWar += 3, ReseaEff += 0.5, OSMayILB *=1.15
//! ```
//!
//! Tags are the game's 8-character modifier ids (listed in
//! `Modifiers.txt`). Values are numbers or, in diplomacy tables, a random
//! range written `(low:high)`. Requirements in `TechTables.txt` use the
//! comparison operators (`InfoMisl >= 2`).

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Op {
    /// `=`
    Set,
    /// `+=`
    Add,
    /// `-=`
    Sub,
    /// `*=`
    Mul,
    /// `/=`
    Div,
    /// `<=` (a requirement, not a change)
    AtMost,
    /// `>=` (a requirement, not a change)
    AtLeast,
    /// `!=` (a requirement, not a change)
    NotEqual,
}

impl Op {
    pub fn as_str(self) -> &'static str {
        match self {
            Op::Set => "=",
            Op::Add => "+=",
            Op::Sub => "-=",
            Op::Mul => "*=",
            Op::Div => "/=",
            Op::AtMost => "<=",
            Op::AtLeast => ">=",
            Op::NotEqual => "!=",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    Number(f64),
    /// A range to roll in, inclusive: `(low:high)`.
    Range(f64, f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Modifier {
    pub tag: String,
    pub op: Op,
    pub value: Value,
}

impl fmt::Display for Modifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} ", self.tag, self.op.as_str())?;
        match self.value {
            Value::Number(v) => write!(f, "{v}"),
            Value::Range(a, b) => write!(f, "({a}:{b})"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// The item that failed, e.g. `gTaxColl*.98`.
    pub item: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cannot parse modifier {:?}", self.item)
    }
}

impl std::error::Error for ParseError {}

/// Parse a whole cell. Empty items (doubled or trailing commas) are skipped.
pub fn parse_list(s: &str) -> Result<Vec<Modifier>, ParseError> {
    s.split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(parse_one)
        .collect()
}

/// Parse one `TAG OP VALUE` item.
pub fn parse_one(item: &str) -> Result<Modifier, ParseError> {
    let err = || ParseError {
        item: item.to_owned(),
    };
    let tag_end = item
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .ok_or_else(err)?;
    let tag = &item[..tag_end];
    if tag.is_empty() {
        return Err(err());
    }
    let rest = item[tag_end..].trim_start();
    const OPS: [(&str, Op); 8] = [
        ("+=", Op::Add),
        ("-=", Op::Sub),
        ("*=", Op::Mul),
        ("/=", Op::Div),
        ("<=", Op::AtMost),
        (">=", Op::AtLeast),
        ("!=", Op::NotEqual),
        ("=", Op::Set),
    ];
    let (op, rest) = OPS
        .iter()
        .find_map(|&(text, op)| rest.strip_prefix(text).map(|r| (op, r.trim())))
        .ok_or_else(err)?;

    let value = if let Some(inner) = rest.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
        let (a, b) = inner.split_once(':').ok_or_else(err)?;
        Value::Range(
            crate::sheet::parse_number(a).ok_or_else(err)?,
            crate::sheet::parse_number(b).ok_or_else(err)?,
        )
    } else {
        Value::Number(crate::sheet::parse_number(rest).ok_or_else(err)?)
    };
    Ok(Modifier {
        tag: tag.to_owned(),
        op,
        value,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_operators_and_values() {
        let v =
            parse_list("GndCombt = 3, MeansWar += -2,mPopGrow  *=.9, X>=1, R+=(-15:-1),").unwrap();
        assert_eq!(v.len(), 5);
        assert_eq!(
            v[0],
            Modifier {
                tag: "GndCombt".into(),
                op: Op::Set,
                value: Value::Number(3.0)
            }
        );
        assert_eq!(v[1].op, Op::Add);
        assert_eq!(v[1].value, Value::Number(-2.0));
        assert_eq!(v[2].value, Value::Number(0.9));
        assert_eq!(v[3].op, Op::AtLeast);
        assert_eq!(v[4].value, Value::Range(-15.0, -1.0));
        assert_eq!(v[4].to_string(), "R += (-15:-1)");
    }

    #[test]
    fn rejects_bad_items() {
        for bad in ["gTaxColl*.98", "= 3", "Tag", "Tag = x", "Tag = (1-2)"] {
            assert!(parse_one(bad).is_err(), "{bad}");
        }
    }
}
