//! Leader names (`tAINameGenImp`, `0x63c5f0`), learned from
//! `wsLeaderNames.txt` in `MiscText.mob`.
//!
//! The loader (`0x63dae0`) reads the lists and, for every suffix in
//! `SUFFIXES` (`00` Humans, `01` Evon ... `96`), learns from the names in
//! `FSTNAMnn` and `LSTNAMnn` (`0x63f300`, `0x63f720`): how often each
//! length, first letter and letter pair occurs, and for each length the
//! apostrophe, hyphen and vowel counts and where apostrophes and hyphens
//! sit. A new name (`0x63e700`) is drawn letter by letter from those counts
//! and kept only if it passes the checks (`0x63fd30`). Every pick is a
//! weighted draw of 1 to the total over the entries in key order.
//!
//! Exceptions, by key: `30` and `31` (Meklar, Cynoid) get a first name from
//! a fixed pattern (`0x63fc40`) and no last name; `90` to `96` have fixed
//! names; the Psilons' last name (`02`) is picked whole from `LSTNAM02`,
//! never the last entry (the original rolls 0 to count - 1, excluded).
//!
//! The original loops until a name passes; the port gives up after
//! [`MAX_TRIES`] tries and keeps the last one, so it can never hang.

// Original functions this module covers (checked for plan section 8, see
// docs/parity/function-verdicts.tsv):
// - 0x63d050: Switch case inside the leader name generator (letter pair counts); classifier misfiled
//   it under tColonyRequest.
// - 0x63d31f: Name generator case (letter pair counts).
// - 0x63d474: Name generator case.
// - 0x63d56f: Name generator case.
// - 0x63d6c4: Name generator case.
// - 0x63d7bf: Name generator case: weighted draw of the next letter.
// - 0x63da3a: Name generator case.
// - 0x63e82a: Name generator case.
// - 0x63e94f: Name generator case: weighted pick, -999 for none.
// - 0x63cfca: Name generator case (letter pair counts).

use std::collections::BTreeMap;

use moo3_core::{GameRng, StableHash, StateHasher};
use moo3_data::strings::StringTable;

/// Tries before a name is kept even though it failed the checks.
pub const MAX_TRIES: usize = 10_000;

/// What a "no next letter" pick returns (`0x63e900`).
const NONE: i64 = -999;

/// A leader's names (`0x6908f0` fills the leader's `+0x14` first name,
/// `+0x2c` last name, `+0x44` nickname and `+0x5c` title).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LeaderName {
    pub first: String,
    pub last: String,
    pub nickname: String,
    pub title: String,
}

impl LeaderName {
    /// First and last name as shown: the Psilons' last names keep the
    /// list's spaces, so the parts are trimmed and joined by one space.
    pub fn full(&self) -> String {
        [self.first.trim(), self.last.trim()]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" ")
    }
}

impl StableHash for LeaderName {
    fn stable_hash(&self, h: &mut StateHasher) {
        for s in [&self.first, &self.last, &self.nickname, &self.title] {
            h.str(s);
        }
    }
}

/// What one list (one key, first or last names) taught.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Learned {
    /// Length -> count, a byte that wraps (`0x6400c0`).
    lengths: BTreeMap<u8, u8>,
    /// First letter -> count (`0x640340`).
    firsts: BTreeMap<u16, u16>,
    /// Letter -> next letter -> count (`0x640470`).
    pairs: BTreeMap<u16, BTreeMap<u16, u16>>,
    /// Length -> apostrophe count of each name of that length that has any.
    apostrophes: BTreeMap<u8, Vec<u8>>,
    /// Length -> where those apostrophes sit.
    apostrophe_at: BTreeMap<u8, Vec<u8>>,
    hyphens: BTreeMap<u8, Vec<u8>>,
    hyphen_at: BTreeMap<u8, Vec<u8>>,
    /// Length -> vowel count of each name of that length that has any.
    vowels: BTreeMap<u8, Vec<u8>>,
}

/// Everything the generator learned, ready to draw names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NameRules {
    vowels: Vec<u16>,
    consonants: Vec<u16>,
    digits: Vec<u16>,
    hyphen: u16,
    apostrophe: u16,
    /// Keys whose names must have a vowel in the first two letters,
    /// hyphens, apostrophes: `[first, last]`.
    force_vowel: [Vec<String>; 2],
    force_hyphen: [Vec<String>; 2],
    force_apostrophe: [Vec<String>; 2],
    titles: Vec<String>,
    nicknames: Vec<String>,
    /// `LSTNAM02`, kept whole.
    psilon_last: Vec<String>,
    /// The longest an entourage leader's name may be (`MAXCHARS`, 20; the
    /// generator's `+0x38`, -1 for no limit).
    max_chars: Option<usize>,
    /// Key -> `[first, last]`.
    learned: BTreeMap<String, [Learned; 2]>,
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// The first UTF-16 unit of each item (`0x6e9240`).
fn letters(items: &[String]) -> Vec<u16> {
    items
        .iter()
        .filter_map(|s| units(s).first().copied())
        .collect()
}

/// Split a value on commas (`0x6e9990`), dropping the spaces around each
/// item when `trim` (`0x6e95f0`).
fn split(value: &str, trim: bool) -> Vec<String> {
    value
        .split(',')
        .map(|s| if trim { s.trim_matches(' ') } else { s })
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

fn count(name: &[u16], c: u16) -> u8 {
    name.iter().filter(|&&u| u == c).count() as u8
}

/// Lower-case ASCII only (`0x6e9930`).
fn lower(u: u16) -> u16 {
    if (0x41..0x5b).contains(&u) {
        u + 0x20
    } else {
        u
    }
}

/// Every place of `c` in `name`, as `0x6e96f0` finds them one after another.
fn places(name: &[u16], c: u16) -> Vec<u8> {
    name.iter()
        .enumerate()
        .filter(|(_, &u)| u == c)
        .map(|(i, _)| i as u8)
        .collect()
}

impl NameRules {
    /// Learn from `wsLeaderNames.txt` (`0x63dae0`). With no file, no names.
    pub fn learn(table: &StringTable) -> Self {
        let get = |k: &str| table.get(k).map(str::trim_end).unwrap_or("");
        let list = |k: &str| split(get(k), true);
        let mut r = Self {
            vowels: letters(&list("VOWELS")),
            consonants: letters(&list("CONSONTS")),
            digits: letters(&list("DIGITS")),
            hyphen: letters(&list("HYPHEN")).last().copied().unwrap_or(0),
            apostrophe: letters(&list("APSTRPHE")).last().copied().unwrap_or(0),
            force_vowel: [list("FRCEVOW1"), list("FRCEVOW2")],
            force_hyphen: [list("FRCEHYP1"), list("FRCEHYP2")],
            force_apostrophe: [list("FRCEAPO1"), list("FRCEAPO2")],
            titles: split(get("TITLENAM"), false),
            nicknames: split(get("NICKNAME"), false),
            psilon_last: Vec::new(),
            max_chars: get("MAXCHARS").trim().parse().ok(),
            learned: BTreeMap::new(),
        };
        let prefixes = list("PREFIXES");
        let (Some(first), Some(last)) = (prefixes.first(), prefixes.get(1)) else {
            return r;
        };
        for key in list("SUFFIXES") {
            let mut tables: [Learned; 2] = Default::default();
            for name in list(&format!("{first}{key}")) {
                r.study(&mut tables[0], &units(&name));
            }
            if key == "02" {
                // `0x63f720` keeps the Psilons' last names whole, untrimmed.
                r.psilon_last = split(get(&format!("{last}{key}")), false);
            } else {
                for name in list(&format!("{last}{key}")) {
                    r.study(&mut tables[1], &units(&name));
                }
            }
            r.learned.insert(key, tables);
        }
        r
    }

    pub fn is_empty(&self) -> bool {
        self.learned.is_empty()
    }

    fn vowel_count(&self, name: &[u16]) -> u8 {
        name.iter()
            .map(|&u| self.vowels.iter().filter(|&&v| v == lower(u)).count())
            .sum::<usize>() as u8
    }

    /// One name of a list (`0x63cf70` and the rest of `0x63f300`).
    fn study(&self, t: &mut Learned, name: &[u16]) {
        let (Some(&head), Some(_)) = (name.first(), name.last()) else {
            return;
        };
        let len = name.len() as u8;
        let c = t.firsts.entry(head).or_insert(0);
        *c = c.wrapping_add(1);
        for w in name.windows(2) {
            let c = t.pairs.entry(w[0]).or_default().entry(w[1]).or_insert(0);
            *c = c.wrapping_add(1);
        }
        let c = t.lengths.entry(len).or_insert(0);
        *c = c.wrapping_add(1);
        for (mark, counts, at) in [
            (self.apostrophe, &mut t.apostrophes, &mut t.apostrophe_at),
            (self.hyphen, &mut t.hyphens, &mut t.hyphen_at),
        ] {
            let n = count(name, mark);
            if n != 0 {
                counts.entry(len).or_default().push(n);
                at.entry(len).or_default().extend(places(name, mark));
            }
        }
        let v = self.vowel_count(name);
        if v != 0 {
            t.vowels.entry(len).or_default().push(v);
        }
    }

    /// The name of an empire a planet founds (`0x63f020`): one grown from
    /// the race's last names (`0x63e700` with list 1), from the first
    /// names for the Psilons (`02`), the pattern for the Meklar and the
    /// Cynoids (`30`, `31`), and none for the races with fixed names (`90`
    /// to `96`).
    pub fn empire(&self, species: i64, race: i64, rng: &mut GameRng) -> String {
        if self.is_empty() {
            return String::new();
        }
        let key = key(species, race);
        match key.as_str() {
            "02" => self.grow(&key, 0, rng),
            "30" | "31" => self.pattern(0, rng),
            k if k.starts_with('9') => String::new(),
            _ => self.grow(&key, 1, rng),
        }
    }

    /// A ruler's names (`0x6908f0`): first, last, nickname, title.
    /// `species` and `race` are the race's family and number in it.
    pub fn leader(&self, species: i64, race: i64, rng: &mut GameRng) -> LeaderName {
        if self.is_empty() {
            return LeaderName::default();
        }
        let key = key(species, race);
        LeaderName {
            first: self.name(&key, 0, rng),
            last: self.name(&key, 1, rng),
            nickname: pick(&self.nicknames, rng)
                .map(|n| format!("\"{n}\""))
                .unwrap_or_else(|| "\"\"".to_owned()),
            title: pick(&self.titles, rng).unwrap_or_default(),
        }
    }

    /// An entourage leader's name (`0x63ef70`): a first and a last name with
    /// a space between, drawn again until it is no longer than `MAXCHARS`.
    /// Empty with no name lists. A race with no last names ends in the
    /// space, as the original's does.
    pub fn entourage(&self, species: i64, race: i64, rng: &mut GameRng) -> String {
        if self.is_empty() {
            return String::new();
        }
        let key = key(species, race);
        let mut name = String::new();
        for _ in 0..MAX_TRIES {
            name = format!("{} {}", self.name(&key, 0, rng), self.name(&key, 1, rng));
            if self.max_chars.map_or(true, |m| units(&name).len() <= m) {
                break;
            }
        }
        name
    }

    /// `0x63eb00` (first, `which` 0) and `0x63ed20` (last, 1).
    fn name(&self, key: &str, which: usize, rng: &mut GameRng) -> String {
        const FIRST: [(&str, &str); 7] = [
            ("90", "Minax"),
            ("91", "Loknar"),
            ("92", "Karae"),
            ("93", "Ree'hal"),
            ("94", "Maeghan"),
            ("95", "Arrlaan"),
            ("96", "Cha"),
        ];
        const LAST: [(&str, &str); 7] = [
            ("90", "Ch'Therion"),
            ("91", ""),
            ("92", "Othohr"),
            ("93", "Syn"),
            ("94", "Terron"),
            ("95", ""),
            ("96", "Hode'"),
        ];
        if which == 1 && key == "02" {
            let n = self.psilon_last.len() as i64;
            let i = rng.range_i64(0, n - 1);
            return usize::try_from(i)
                .ok()
                .and_then(|i| self.psilon_last.get(i))
                .cloned()
                .unwrap_or_default();
        }
        if key == "30" || key == "31" {
            return self.pattern(which, rng);
        }
        let fixed = if which == 0 { &FIRST } else { &LAST };
        if let Some((_, n)) = fixed.iter().find(|(k, _)| *k == key) {
            return (*n).to_owned();
        }
        self.grow(key, which, rng)
    }

    /// `0x63fc40`: two consonants, a hyphen, three digits, a hyphen, a
    /// consonant, two vowels and a consonant, in capitals; no last name.
    fn pattern(&self, which: usize, rng: &mut GameRng) -> String {
        if which != 0 {
            return String::new();
        }
        let mut s = Vec::new();
        for i in 0..11 {
            let from = match i {
                2 | 6 => {
                    s.push(self.hyphen);
                    continue;
                }
                3..=5 => &self.digits,
                8 | 9 => &self.vowels,
                _ => &self.consonants,
            };
            let at = rng.range_i64(0, from.len() as i64);
            s.push(
                usize::try_from(at)
                    .ok()
                    .and_then(|i| from.get(i))
                    .copied()
                    .unwrap_or(0),
            );
        }
        let s: Vec<u16> = s
            .into_iter()
            .map(|u| {
                if (0x61..0x7b).contains(&u) {
                    u - 0x20
                } else {
                    u
                }
            })
            .collect();
        String::from_utf16_lossy(&s)
    }

    /// `0x63e700`: draw letters until a name passes the checks.
    fn grow(&self, key: &str, which: usize, rng: &mut GameRng) -> String {
        let Some(t) = self.learned.get(key).map(|l| &l[which]) else {
            return String::new();
        };
        if t.firsts.is_empty() {
            return String::new();
        }
        let force_vowel = self.force_vowel[which].iter().any(|k| k == key);
        let force_hyphen = self.force_hyphen[which].iter().any(|k| k == key);
        let force_apostrophe = self.force_apostrophe[which].iter().any(|k| k == key);
        let mut name = Vec::new();
        for _ in 0..MAX_TRIES {
            name.clear();
            let length = usize::from(weighted(&t.lengths, rng).unwrap_or(0));
            let mut c = i64::from(weighted(&t.firsts, rng).unwrap_or(0));
            name.push(c as u16);
            while name.len() < length {
                c = next(t, c as u16, rng);
                if force_vowel && name.len() == 2 && self.vowel_count(&name) == 0 {
                    break;
                }
                if c == NONE {
                    break;
                }
                name.push(c as u16);
            }
            if c != NONE && self.passes(t, &name, force_hyphen, force_apostrophe, rng) {
                break;
            }
        }
        String::from_utf16_lossy(&name)
    }

    /// `0x63fd30`.
    fn passes(
        &self,
        t: &Learned,
        name: &[u16],
        force_hyphen: bool,
        force_apostrophe: bool,
        rng: &mut GameRng,
    ) -> bool {
        if tripled(name) {
            return false;
        }
        let len = name.len() as u8;
        let n = count(name, self.apostrophe);
        if (force_apostrophe || n != 0)
            && (!count_fits(&t.apostrophes, len, n, Total::Sum, rng)
                || !places_fit(&t.apostrophe_at, len, name, self.apostrophe, n))
        {
            return false;
        }
        let n = count(name, self.hyphen);
        if (force_hyphen || n != 0)
            && (!count_fits(&t.hyphens, len, n, Total::Last, rng)
                || !places_fit(&t.hyphen_at, len, name, self.hyphen, n))
        {
            return false;
        }
        count_fits(&t.vowels, len, self.vowel_count(name), Total::Last, rng)
    }
}

/// The name key (`0x63d240` folds unknown species and races to `00`).
fn key(species: i64, race: i64) -> String {
    let (s, r) = match (species, race) {
        (0, 0..=2) | (1 | 3 | 4 | 6, 0..=1) | (2 | 5, 0) | (7, 0..=2) | (9, 0..=6) => {
            (species, race)
        }
        (0..=7, _) => (species, 0),
        _ => (0, 0),
    };
    format!("{s}{r}")
}

/// A list item at a roll of 0 to the count, excluded.
fn pick(list: &[String], rng: &mut GameRng) -> Option<String> {
    let i = rng.range_i64(0, list.len() as i64);
    usize::try_from(i).ok().and_then(|i| list.get(i)).cloned()
}

/// A weighted pick over a map in key order: a roll of 1 to the total, and
/// the first key whose running total reaches it (`0x63da00`, `0x63e7f0`).
fn weighted<K: Copy, C: Copy + Into<u32>>(m: &BTreeMap<K, C>, rng: &mut GameRng) -> Option<K> {
    let total: u32 = m.values().map(|&c| c.into()).sum();
    let roll = rng.range_i64(1, i64::from(total) + 1);
    let mut run = 0i64;
    for (&k, &c) in m {
        run += i64::from(c.into());
        if roll <= run {
            return Some(k);
        }
    }
    None
}

/// The next letter after `c` (`0x63e900`): the total is a 16-bit sum that
/// wraps; with none, [`NONE`].
fn next(t: &Learned, c: u16, rng: &mut GameRng) -> i64 {
    let Some(m) = t.pairs.get(&c) else {
        return NONE;
    };
    let total = m.values().fold(0u16, |a, &n| a.wrapping_add(n));
    if total == 0 {
        return NONE;
    }
    let roll = rng.range_i64(1, i64::from(total) + 1);
    let mut run = 0i64;
    for (&k, &n) in m {
        run += i64::from(n);
        if roll <= run {
            return i64::from(k);
        }
    }
    0
}

/// `0x63d1a0`: the same letter three times running (twice at the start),
/// ignoring case.
fn tripled(name: &[u16]) -> bool {
    let Some(&head) = name.first() else {
        return false;
    };
    let mut run = 1u8;
    let mut last = lower(head);
    for &u in &name[1..] {
        if run < 2 {
            if lower(u) == last {
                run += 1;
            } else {
                run = 0;
                last = lower(u);
            }
        }
    }
    run >= 2
}

/// How a count check totals its list: apostrophes sum it (`0x63d2d0`);
/// hyphens (`0x63d520`) and vowels (`0x63d770`) take only its last entry.
#[derive(Clone, Copy)]
enum Total {
    Sum,
    Last,
}

/// A count check: pick one learned count for this length, weighted by the
/// counts themselves, and the name's count must equal it.
fn count_fits(m: &BTreeMap<u8, Vec<u8>>, len: u8, n: u8, how: Total, rng: &mut GameRng) -> bool {
    let list = m.get(&len).map(Vec::as_slice).unwrap_or(&[]);
    let total: i64 = match how {
        Total::Sum => list.iter().map(|&v| i64::from(v)).sum(),
        Total::Last => list.last().map_or(0, |&v| i64::from(v)),
    };
    if total == 0 {
        return false;
    }
    let roll = rng.range_i64(1, total + 1);
    let mut run = 0i64;
    let mut at = list.len();
    for (i, &v) in list.iter().enumerate() {
        run += i64::from(v);
        if run >= roll {
            at = i;
            break;
        }
    }
    list.get(at) == Some(&n)
}

/// A place check (`0x63d430`, `0x63d680`): the last of the name's `n`
/// marks must sit where a learned one did; no list for the length fails.
fn places_fit(m: &BTreeMap<u8, Vec<u8>>, len: u8, name: &[u16], mark: u16, n: u8) -> bool {
    let Some(list) = m.get(&len) else {
        return false;
    };
    let mut fits = true;
    let mut from = 0usize;
    for _ in 0..n {
        let at = name[from.min(name.len())..]
            .iter()
            .position(|&u| u == mark)
            .map_or(name.len(), |p| p + from);
        fits = list.iter().any(|&p| usize::from(p) == at);
        from = at + 1;
    }
    fits
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\\*PREFIXES FSTNAM, LSTNAM\n\
        \\*SUFFIXES 00, 30, 60, 90\n\
        \\*VOWELS a, e, i ,o, u, y\n\
        \\*CONSONTS b, k, r, z\n\
        \\*DIGITS 1, 2\n\
        \\*HYPHEN -\n\
        \\*APSTRPHE '\n\
        \\*FRCEVOW1 00\n\
        \\*FRCEAPO1 60\n\
        \\*TITLENAM Spy,Ship Captain\n\
        \\*NICKNAME nickName\n\
        \\*FSTNAM00 Anna, Abel, Bela, Bert\n\
        \\*LSTNAM00 Kodar, Moran, Lorin\n\
        \\*FSTNAM60 Boaa', Trii'\n\
        \\*LSTNAM60 Vexil\n";

    fn rules() -> NameRules {
        NameRules::learn(&StringTable::parse_str("ws.txt", SAMPLE))
    }

    #[test]
    fn an_empire_is_named_by_its_race() {
        let r = rules();
        let mut rng = GameRng::new(5);
        // Humans (00) grow one from their last names.
        let n = r.empire(0, 0, &mut rng);
        assert!(
            !n.is_empty() && n.chars().all(|c| c.is_ascii_alphabetic()),
            "{n}"
        );
        // Meklar (30): the pattern.
        let m = r.empire(3, 0, &mut rng);
        assert_eq!(m.len(), 11, "{m}");
        assert_eq!(&m[2..3], "-");
        // A race with fixed names gets none.
        assert_eq!(r.empire(9, 0, &mut rng), "");
        assert_eq!(NameRules::default().empire(0, 0, &mut rng), "");
    }

    #[test]
    fn learns_counts_in_key_order() {
        let r = rules();
        let t = &r.learned["00"][0];
        assert_eq!(t.lengths.get(&4), Some(&4));
        assert_eq!(t.firsts.get(&u16::from(b'A')), Some(&2));
        assert_eq!(t.pairs[&u16::from(b'e')].get(&u16::from(b'l')), Some(&2));
        assert_eq!(t.vowels.get(&4), Some(&vec![2, 2, 2, 1]));
        let k = &r.learned["60"][0];
        assert_eq!(k.apostrophes.get(&5), Some(&vec![1, 1]));
        assert_eq!(k.apostrophe_at.get(&5), Some(&vec![4, 4]));
    }

    /// An entourage leader has a first and a last name, within the lists'
    /// limit, and a Meklar's ends in the space before the last it lacks.
    #[test]
    fn entourage_leaders_have_first_and_last_names() {
        let sample = format!("{SAMPLE}\\*MAXCHARS 20\n");
        let r = NameRules::learn(&StringTable::parse_str("ws.txt", &sample));
        assert_eq!(r.max_chars, Some(20));
        for seed in 0..20 {
            let n = r.entourage(0, 0, &mut GameRng::new(seed));
            assert!(units(&n).len() <= 20 && n.trim().contains(' '), "{n}");
        }
        let m = r.entourage(3, 0, &mut GameRng::new(1));
        assert!(m.ends_with(' ') && m.trim().len() == 11, "{m:?}");
        let mut none = r.clone();
        none.learned.clear();
        assert_eq!(none.entourage(0, 0, &mut GameRng::new(1)), "");
    }

    #[test]
    fn names_come_from_their_lists() {
        let r = rules();
        let mut rng = GameRng::new(7);
        for _ in 0..20 {
            let n = r.leader(0, 0, &mut rng);
            assert!(!n.first.is_empty() && !n.last.is_empty());
            assert!(n.first.len() <= 4, "{n:?}");
            assert!(["Spy", "Ship Captain"].contains(&n.title.as_str()));
            assert_eq!(n.nickname, "\"nickName\"");
            let k = r.leader(6, 0, &mut rng);
            assert!(k.first.ends_with('\''), "{k:?}");
        }
        assert_eq!(r.leader(9, 0, &mut rng).first, "Minax");
        let m = r.leader(3, 1, &mut rng);
        assert_eq!(m.first.len(), 11);
        assert_eq!(&m.first[2..3], "-");
        assert!(m.last.is_empty());
    }

    #[test]
    fn same_stream_same_name() {
        let r = rules();
        let a = r.leader(0, 0, &mut GameRng::new(3));
        assert_eq!(a, r.leader(0, 0, &mut GameRng::new(3)));
    }

    #[test]
    fn checks_follow_the_original() {
        let u = |s: &str| units(s);
        assert!(tripled(&u("Aab")));
        assert!(tripled(&u("Abbbc")));
        assert!(!tripled(&u("Abbc")));
        assert_eq!(key(19, 0), "00");
        assert_eq!(key(0, 5), "00");
        assert_eq!(key(7, 2), "72");
        let mut m = BTreeMap::new();
        m.insert(5u8, vec![4u8]);
        assert!(places_fit(&m, 5, &u("Boaa'"), u16::from(b'\''), 1));
        assert!(!places_fit(&m, 5, &u("Bo'aa"), u16::from(b'\''), 1));
    }

    #[test]
    fn no_file_no_names_no_draws() {
        let mut rng = GameRng::new(1);
        let before = rng.clone();
        assert_eq!(
            NameRules::default().leader(0, 0, &mut rng),
            LeaderName::default()
        );
        assert_eq!(rng, before);
    }
}
