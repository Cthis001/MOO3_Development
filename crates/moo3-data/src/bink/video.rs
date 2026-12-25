//! The pictures of a Bink movie, revision `i`.
//!
//! A picture is three planes (brightness, then the two colour planes at
//! half size), after an alpha plane when the file has one. A plane is
//! rows of 8 x 8 blocks. What the blocks of a row need is not beside each
//! block but in nine lists, topped up at the start of a row when they
//! have run out: the block kinds, colours, bit patterns, movement and so
//! on. Most lists are packed with one of sixteen fixed prefix codes.

use super::bits::Bits;

type Res<T> = std::result::Result<T, &'static str>;

/// The sixteen prefix codes, lowest bit first (the library's table at
/// file offset `0x39f50`). A code's length is the fewest bits that tell
/// it from the other fifteen.
const CODES: [[u8; 16]; 16] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [0, 1, 3, 5, 7, 9, 11, 13, 15, 19, 21, 23, 25, 27, 29, 31],
    [0, 2, 1, 9, 5, 21, 13, 29, 3, 19, 11, 27, 7, 23, 15, 31],
    [0, 2, 6, 1, 9, 5, 13, 29, 3, 19, 11, 27, 7, 23, 15, 31],
    [0, 4, 2, 6, 1, 9, 5, 13, 3, 19, 11, 27, 7, 23, 15, 31],
    [0, 4, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 23, 15, 31],
    [0, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 27, 7, 23, 15, 31],
    [0, 1, 5, 3, 19, 11, 27, 59, 7, 39, 23, 55, 15, 47, 31, 63],
    [0, 1, 3, 19, 11, 43, 27, 59, 7, 39, 23, 55, 15, 47, 31, 63],
    [0, 1, 5, 13, 3, 19, 11, 27, 7, 39, 23, 55, 15, 47, 31, 63],
    [0, 2, 1, 5, 13, 3, 19, 11, 27, 7, 23, 55, 15, 47, 31, 63],
    [0, 1, 9, 5, 13, 3, 19, 11, 27, 7, 23, 55, 15, 47, 31, 63],
    [0, 2, 1, 3, 19, 11, 27, 59, 7, 39, 23, 55, 15, 47, 31, 63],
    [0, 1, 5, 3, 7, 39, 23, 55, 15, 79, 47, 111, 31, 95, 63, 127],
    [0, 1, 5, 3, 7, 23, 55, 119, 15, 79, 47, 111, 31, 95, 63, 127],
    [0, 2, 1, 5, 3, 7, 39, 23, 55, 15, 47, 111, 31, 95, 63, 127],
];

/// The order a block's frequencies are sent in (`0x3a060`).
const ZIGZAG: [u8; 64] = [
    0, 1, 8, 9, 2, 3, 10, 11, 4, 5, 12, 13, 6, 7, 14, 15, 20, 21, 28, 29, 22, 23, 30, 31, 16, 17,
    24, 25, 32, 33, 40, 41, 34, 35, 42, 43, 48, 49, 56, 57, 50, 51, 58, 59, 18, 19, 26, 27, 36, 37,
    44, 45, 38, 39, 46, 47, 52, 53, 60, 61, 54, 55, 62, 63,
];

/// The orders a run block's pixels are filled in (`0x3a0a8`).
const FILL_ORDERS: [[u8; 64]; 16] = [
    [
        0, 8, 16, 24, 32, 40, 48, 56, 57, 49, 41, 33, 25, 17, 9, 1, 2, 10, 18, 26, 34, 42, 50, 58,
        59, 51, 43, 35, 27, 19, 11, 3, 4, 12, 20, 28, 36, 44, 52, 60, 61, 53, 45, 37, 29, 21, 13,
        5, 6, 14, 22, 30, 38, 46, 54, 62, 63, 55, 47, 39, 31, 23, 15, 7,
    ],
    [
        59, 58, 57, 56, 48, 49, 50, 51, 43, 42, 41, 40, 32, 33, 34, 35, 27, 26, 25, 24, 16, 17, 18,
        19, 11, 10, 9, 8, 0, 1, 2, 3, 4, 5, 6, 7, 15, 14, 13, 12, 20, 21, 22, 23, 31, 30, 29, 28,
        36, 37, 38, 39, 47, 46, 45, 44, 52, 53, 54, 55, 63, 62, 61, 60,
    ],
    [
        25, 17, 18, 26, 27, 19, 11, 3, 2, 10, 9, 1, 0, 8, 16, 24, 32, 40, 48, 56, 57, 49, 41, 42,
        50, 58, 59, 51, 43, 35, 34, 33, 29, 21, 22, 30, 31, 23, 15, 7, 6, 14, 13, 5, 4, 12, 20, 28,
        36, 44, 52, 60, 61, 53, 45, 46, 54, 62, 63, 55, 47, 39, 38, 37,
    ],
    [
        3, 11, 2, 10, 1, 9, 0, 8, 16, 24, 17, 25, 18, 26, 19, 27, 35, 43, 34, 42, 33, 41, 32, 40,
        48, 56, 49, 57, 50, 58, 51, 59, 60, 52, 61, 53, 62, 54, 63, 55, 47, 39, 46, 38, 45, 37, 44,
        36, 28, 20, 29, 21, 30, 22, 31, 23, 15, 7, 14, 6, 13, 5, 12, 4,
    ],
    [
        24, 25, 16, 17, 8, 9, 0, 1, 2, 3, 10, 11, 18, 19, 26, 27, 28, 29, 20, 21, 12, 13, 4, 5, 6,
        7, 14, 15, 22, 23, 30, 31, 39, 38, 47, 46, 55, 54, 63, 62, 61, 60, 53, 52, 45, 44, 37, 36,
        35, 34, 43, 42, 51, 50, 59, 58, 57, 56, 49, 48, 41, 40, 33, 32,
    ],
    [
        0, 1, 2, 3, 8, 9, 10, 11, 16, 17, 18, 19, 24, 25, 26, 27, 32, 33, 34, 35, 40, 41, 42, 43,
        48, 49, 50, 51, 56, 57, 58, 59, 4, 5, 6, 7, 12, 13, 14, 15, 20, 21, 22, 23, 28, 29, 30, 31,
        36, 37, 38, 39, 44, 45, 46, 47, 52, 53, 54, 55, 60, 61, 62, 63,
    ],
    [
        6, 7, 15, 14, 13, 5, 12, 4, 3, 11, 2, 10, 9, 1, 0, 8, 16, 24, 17, 25, 18, 26, 19, 27, 20,
        28, 21, 29, 22, 30, 23, 31, 39, 47, 38, 46, 37, 45, 36, 44, 35, 43, 34, 42, 33, 41, 32, 40,
        49, 48, 56, 57, 58, 50, 59, 51, 60, 52, 61, 53, 54, 55, 63, 62,
    ],
    [
        0, 1, 2, 3, 4, 5, 6, 7, 15, 14, 13, 12, 11, 10, 9, 8, 16, 17, 18, 19, 20, 21, 22, 23, 31,
        30, 29, 28, 27, 26, 25, 24, 32, 33, 34, 35, 36, 37, 38, 39, 47, 46, 45, 44, 43, 42, 41, 40,
        48, 49, 50, 51, 52, 53, 54, 55, 63, 62, 61, 60, 59, 58, 57, 56,
    ],
    [
        0, 8, 9, 1, 2, 3, 11, 10, 18, 19, 27, 26, 25, 17, 16, 24, 32, 40, 41, 33, 34, 35, 43, 42,
        50, 49, 48, 56, 57, 58, 59, 51, 52, 60, 61, 62, 63, 55, 54, 53, 45, 44, 36, 37, 38, 46, 47,
        39, 31, 23, 22, 30, 29, 28, 20, 21, 13, 12, 4, 5, 6, 14, 15, 7,
    ],
    [
        24, 25, 16, 17, 8, 9, 0, 1, 2, 3, 10, 11, 18, 19, 26, 27, 28, 29, 20, 21, 12, 13, 4, 5, 6,
        7, 14, 15, 22, 23, 30, 31, 38, 39, 46, 47, 54, 55, 62, 63, 60, 61, 52, 53, 44, 45, 36, 37,
        34, 35, 42, 43, 50, 51, 58, 59, 56, 57, 48, 49, 40, 41, 32, 33,
    ],
    [
        0, 8, 1, 9, 2, 10, 3, 11, 19, 27, 18, 26, 17, 25, 16, 24, 32, 40, 33, 41, 34, 42, 35, 43,
        51, 59, 50, 58, 49, 57, 48, 56, 60, 52, 61, 53, 62, 54, 63, 55, 47, 39, 46, 38, 45, 37, 44,
        36, 31, 23, 30, 22, 29, 21, 28, 20, 12, 4, 13, 5, 14, 6, 15, 7,
    ],
    [
        0, 8, 16, 24, 25, 26, 27, 19, 11, 3, 2, 1, 9, 17, 18, 10, 4, 12, 20, 28, 29, 30, 31, 23,
        15, 7, 6, 5, 13, 21, 22, 14, 36, 44, 52, 60, 61, 62, 63, 55, 47, 39, 38, 37, 45, 53, 54,
        46, 32, 40, 48, 56, 57, 58, 59, 51, 43, 35, 34, 33, 41, 49, 50, 42,
    ],
    [
        0, 8, 9, 1, 2, 3, 11, 10, 19, 27, 26, 18, 17, 16, 24, 25, 33, 32, 40, 41, 42, 34, 35, 43,
        51, 59, 58, 50, 49, 57, 56, 48, 52, 60, 61, 53, 54, 62, 63, 55, 47, 39, 38, 46, 45, 44, 36,
        37, 29, 28, 20, 21, 22, 30, 31, 23, 14, 15, 7, 6, 5, 13, 12, 4,
    ],
    [
        24, 16, 8, 0, 1, 2, 3, 11, 19, 27, 26, 25, 17, 10, 9, 18, 28, 20, 12, 4, 5, 6, 7, 15, 23,
        31, 30, 29, 21, 14, 13, 22, 60, 52, 44, 36, 37, 38, 39, 47, 55, 63, 62, 61, 53, 46, 45, 54,
        56, 48, 40, 32, 33, 34, 35, 43, 51, 59, 58, 57, 49, 42, 41, 50,
    ],
    [
        0, 8, 9, 1, 2, 10, 18, 17, 16, 24, 25, 26, 27, 19, 11, 3, 7, 6, 14, 15, 23, 22, 21, 13, 5,
        4, 12, 20, 28, 29, 30, 31, 63, 62, 54, 55, 47, 46, 45, 53, 61, 60, 52, 44, 36, 37, 38, 39,
        56, 48, 49, 57, 58, 50, 42, 41, 40, 32, 33, 34, 35, 43, 51, 59,
    ],
    [
        0, 1, 8, 9, 16, 17, 24, 25, 32, 33, 40, 41, 48, 49, 56, 57, 58, 59, 50, 51, 42, 43, 34, 35,
        26, 27, 18, 19, 10, 11, 2, 3, 4, 5, 12, 13, 20, 21, 28, 29, 36, 37, 44, 45, 52, 53, 60, 61,
        62, 63, 54, 55, 46, 47, 38, 39, 30, 31, 22, 23, 14, 15, 6, 7,
    ],
];

/// How coarsely each frequency is kept, in sixteenths, for whole blocks
/// and for changes to the last picture. The library holds these already
/// multiplied out (`0x3a4c0` and `0x3c500`, sixteen steps each).
const INTRA: [u8; 64] = [
    16, 16, 16, 19, 16, 19, 22, 22, 22, 22, 26, 24, 26, 22, 22, 27, 27, 27, 26, 26, 26, 29, 29, 29,
    27, 27, 27, 26, 34, 34, 34, 29, 29, 29, 27, 27, 37, 34, 34, 32, 32, 29, 29, 38, 37, 35, 35, 34,
    35, 40, 40, 40, 38, 38, 48, 48, 46, 46, 58, 56, 56, 69, 69, 83,
];
const INTER: [u8; 64] = [
    16, 17, 17, 18, 18, 18, 19, 19, 19, 19, 20, 20, 20, 20, 20, 21, 21, 21, 21, 21, 21, 22, 22, 22,
    22, 22, 22, 22, 23, 23, 23, 23, 23, 23, 23, 23, 24, 24, 24, 25, 24, 24, 24, 25, 26, 26, 26, 26,
    25, 27, 27, 27, 27, 27, 28, 28, 28, 28, 30, 30, 30, 31, 31, 33,
];

/// The sixteen quality steps, in sixths.
const STEPS: [u16; 16] = [
    6, 8, 10, 12, 16, 21, 24, 30, 36, 48, 72, 102, 132, 168, 204, 264,
];

/// How many times the last block kind repeats, for list values 12 to 15.
const REPEATS: [usize; 4] = [4, 8, 12, 32];

/// Block kinds.
mod kind {
    pub const SKIP: i16 = 0;
    pub const DOUBLED: i16 = 1;
    pub const MOTION: i16 = 2;
    pub const RUN: i16 = 3;
    pub const RESIDUE: i16 = 4;
    pub const INTRA: i16 = 5;
    pub const FILL: i16 = 6;
    pub const INTER: i16 = 7;
    pub const PATTERN: i16 = 8;
    pub const RAW: i16 = 9;
}

/// The nine lists, in file order.
mod list {
    pub const KIND: usize = 0;
    pub const SUB_KIND: usize = 1;
    pub const COLOUR: usize = 2;
    pub const PATTERN: usize = 3;
    pub const X: usize = 4;
    pub const Y: usize = 5;
    pub const INTRA_DC: usize = 6;
    pub const INTER_DC: usize = 7;
    pub const RUN: usize = 8;
}

/// What the lists are packed with, worked out once.
struct Tables {
    /// Symbol and length for the next seven bits, by code.
    codes: [[(u8, u8); 128]; 16],
    intra: [[i32; 64]; 16],
    inter: [[i32; 64]; 16],
}

impl Tables {
    fn new() -> Tables {
        let mut codes = [[(0, 0); 128]; 16];
        for (table, code) in codes.iter_mut().zip(&CODES) {
            for (symbol, &c) in code.iter().enumerate() {
                let clash = |len: u32| {
                    let mask = (1u8 << len) - 1;
                    c > mask || code.iter().filter(|&&o| o & mask == c).count() > 1
                };
                let len = (1..7).find(|&l| !clash(l)).unwrap_or(7);
                for at in (usize::from(c)..128).step_by(1 << len) {
                    table[at] = (symbol as u8, len as u8);
                }
            }
        }
        // The fast transform below leaves out these factors; they are
        // folded into the weights.
        let scale = |i: usize| match i {
            0 => 1.0,
            _ => (i as f64 * std::f64::consts::PI / 16.0).cos() * std::f64::consts::SQRT_2,
        };
        let weights = |base: &[u8; 64]| {
            std::array::from_fn(|step| {
                std::array::from_fn(|i| {
                    let w = f64::from(base[i]) * f64::from(STEPS[step]) / 96.0;
                    // The library's own table went through single precision.
                    let w = (w * scale(i / 8) * scale(i % 8)) as f32;
                    (f64::from(w) * 65536.0).round() as i32
                })
            })
        };
        Tables {
            codes,
            intra: weights(&INTRA),
            inter: weights(&INTER),
        }
    }
}

/// One of the prefix codes, with the order of its symbols.
#[derive(Clone, Copy, Default)]
struct Tree {
    code: usize,
    symbols: [u8; 16],
}

impl Tree {
    fn read(b: &mut Bits) -> Tree {
        let code = b.get(4) as usize;
        let mut symbols: [u8; 16] = std::array::from_fn(|i| i as u8);
        if code == 0 {
            return Tree { code, symbols };
        }
        if b.bit() {
            // The commonest symbols by name, then the rest in order.
            let named = b.get(3) as usize + 1;
            let mut seen = [false; 16];
            for s in &mut symbols[..named] {
                *s = b.get(4) as u8;
                seen[usize::from(*s)] = true;
            }
            let rest = (0..16u8).filter(|&s| !seen[usize::from(s)]);
            for (to, s) in symbols[named..].iter_mut().zip(rest) {
                *to = s;
            }
        } else {
            // A merge sort's choices, from pairs up.
            for pass in 0..=b.get(2) {
                let half = 1usize << pass;
                let from = symbols;
                for start in (0..16).step_by(half * 2) {
                    let (mut l, mut r) = (start, start + half);
                    for to in &mut symbols[start..start + half * 2] {
                        let right = if l == start + half {
                            true
                        } else if r == start + half * 2 {
                            false
                        } else {
                            b.bit()
                        };
                        let side = if right { &mut r } else { &mut l };
                        *to = from[*side];
                        *side += 1;
                    }
                }
            }
        }
        Tree { code, symbols }
    }

    #[inline]
    fn next(&self, b: &mut Bits, t: &Tables) -> u8 {
        let (symbol, len) = t.codes[self.code][(b.peek() & 127) as usize];
        b.skip(u32::from(len));
        self.symbols[usize::from(symbol)]
    }
}

#[derive(Default)]
struct List {
    /// How many bits its count takes.
    count_bits: u32,
    tree: Tree,
    values: Vec<i16>,
    taken: usize,
    /// No more will come for this plane.
    ended: bool,
}

impl List {
    /// How many values come now: none while some are left.
    fn count(&mut self, b: &mut Bits) -> usize {
        if self.ended || self.taken < self.values.len() {
            return 0;
        }
        self.values.clear();
        self.taken = 0;
        let n = b.get(self.count_bits) as usize;
        self.ended = n == 0;
        n
    }
}

struct Lists {
    lists: [List; 9],
    /// The codes of a colour's high half, by the last high half.
    high: [Tree; 16],
    last_high: usize,
}

impl Lists {
    fn new() -> Lists {
        Lists {
            lists: Default::default(),
            high: [Tree::default(); 16],
            last_high: 0,
        }
    }

    /// Start a plane `width` pixels and `across` blocks wide.
    fn start(&mut self, b: &mut Bits, width: usize, across: usize) {
        let bits = |n: usize| (n + 511).ilog2() + 1;
        let blocks = width.max(8).div_ceil(8);
        for (i, l) in self.lists.iter_mut().enumerate() {
            l.count_bits = match i {
                list::SUB_KIND => bits(blocks / 2),
                list::COLOUR => bits(across * 64),
                list::PATTERN => bits(across * 8),
                list::RUN => bits(across * 48),
                _ => bits(blocks),
            };
            l.values.clear();
            l.taken = 0;
            l.ended = false;
            if i == list::COLOUR {
                for t in &mut self.high {
                    *t = Tree::read(b);
                }
                self.last_high = 0;
            }
            if i != list::INTRA_DC && i != list::INTER_DC {
                l.tree = Tree::read(b);
            }
        }
    }

    /// Top up what has run out, before a row of blocks.
    fn row(&mut self, b: &mut Bits, t: &Tables) -> Res<()> {
        self.kinds(b, t, list::KIND)?;
        self.kinds(b, t, list::SUB_KIND)?;
        self.colours(b, t);
        let l = &mut self.lists[list::PATTERN];
        for _ in 0..l.count(b) {
            let low = l.tree.next(b, t);
            let high = l.tree.next(b, t);
            l.values.push(i16::from(low | high << 4));
        }
        self.small(b, t, list::X, true);
        self.small(b, t, list::Y, true);
        self.dcs(b, list::INTRA_DC, false);
        self.dcs(b, list::INTER_DC, true);
        self.small(b, t, list::RUN, false);
        if b.over() {
            return Err("a picture ends early");
        }
        Ok(())
    }

    fn kinds(&mut self, b: &mut Bits, t: &Tables, which: usize) -> Res<()> {
        let l = &mut self.lists[which];
        let n = l.count(b);
        if n == 0 {
            return Ok(());
        }
        if b.bit() {
            l.values.resize(n, b.get(4) as i16);
            return Ok(());
        }
        let mut last = 0;
        while l.values.len() < n {
            let v = l.tree.next(b, t);
            if v < 12 {
                last = i16::from(v);
                l.values.push(last);
            } else {
                let to = l.values.len() + REPEATS[usize::from(v) - 12];
                if to > n {
                    return Err("too many block kinds");
                }
                l.values.resize(to, last);
            }
        }
        Ok(())
    }

    fn colours(&mut self, b: &mut Bits, t: &Tables) {
        let l = &mut self.lists[list::COLOUR];
        let n = l.count(b);
        if n == 0 {
            return;
        }
        let same = b.bit();
        for _ in 0..if same { 1 } else { n } {
            self.last_high = usize::from(self.high[self.last_high].next(b, t));
            let low = l.tree.next(b, t);
            l.values.push((self.last_high << 4) as i16 | i16::from(low));
        }
        l.values.resize(n, l.values[0]);
    }

    /// Movements and run lengths: 0 to 15, with a sign for movements.
    fn small(&mut self, b: &mut Bits, t: &Tables, which: usize, signed: bool) {
        let l = &mut self.lists[which];
        let n = l.count(b);
        if n == 0 {
            return;
        }
        let same = b.bit();
        for _ in 0..if same { 1 } else { n } {
            let mut v = match same {
                true => b.get(4) as i32,
                false => i32::from(l.tree.next(b, t)),
            };
            if signed && v != 0 {
                v = b.signed(v);
            }
            l.values.push(v as i16);
        }
        l.values.resize(n, l.values[0]);
    }

    /// Block averages: the first whole, then the steps between them,
    /// eight at a time.
    fn dcs(&mut self, b: &mut Bits, which: usize, signed: bool) {
        let l = &mut self.lists[which];
        let n = l.count(b);
        if n == 0 {
            return;
        }
        let mut v = b.get(if signed { 10 } else { 11 }) as i32;
        if signed && v != 0 {
            v = b.signed(v);
        }
        l.values.push(v as i16);
        while l.values.len() < n {
            let size = b.get(4);
            for _ in 0..(n - l.values.len()).min(8) {
                let step = b.get(size) as i32;
                if step != 0 {
                    v += b.signed(step);
                }
                l.values.push(v as i16);
            }
        }
    }

    #[inline]
    fn take(&mut self, which: usize) -> Res<i16> {
        let l = &mut self.lists[which];
        let v = l.values.get(l.taken).ok_or("a list of a picture ran out")?;
        l.taken += 1;
        Ok(*v)
    }
}

/// The frequencies still to be looked at, one bit of size at a time:
/// groups of twenty split into fours, then into single ones.
struct Groups {
    at: [(u8, u8); 192],
    start: usize,
    end: usize,
}

/// What a group is.
mod group {
    /// Four frequencies, with sixteen more behind them.
    pub const TWENTY: u8 = 0;
    /// Those sixteen.
    pub const REST: u8 = 1;
    pub const FOUR: u8 = 2;
    pub const ONE: u8 = 3;
}

impl Groups {
    fn new(first: &[(u8, u8)]) -> Groups {
        let mut at = [(0, 0); 192];
        at[64..64 + first.len()].copy_from_slice(first);
        Groups {
            at,
            start: 64,
            end: 64 + first.len(),
        }
    }

    /// Go through the groups once. `found` is given each frequency that
    /// starts at this size, and says whether to go on.
    fn pass(&mut self, b: &mut Bits, mut found: impl FnMut(&mut Bits, u8) -> bool) -> Res<bool> {
        let mut i = self.start;
        while i < self.end {
            let (first, what) = self.at[i];
            if (first, what) == (0, 0) || !b.bit() {
                i += 1;
                continue;
            }
            match what {
                group::TWENTY | group::FOUR => {
                    if what == group::TWENTY {
                        self.at[i] = (first + 4, group::REST);
                    } else {
                        self.at[i] = (0, 0);
                        i += 1;
                    }
                    for one in first..first + 4 {
                        if b.bit() {
                            self.start = self.start.checked_sub(1).ok_or("a bad block")?;
                            self.at[self.start] = (one, group::ONE);
                        } else if !found(b, one) {
                            return Ok(false);
                        }
                    }
                }
                group::REST => {
                    self.at[i] = (first, group::FOUR);
                    for more in [first + 4, first + 8, first + 12] {
                        *self.at.get_mut(self.end).ok_or("a bad block")? = (more, group::FOUR);
                        self.end += 1;
                    }
                }
                _ => {
                    self.at[i] = (0, 0);
                    i += 1;
                    if !found(b, first) {
                        return Ok(false);
                    }
                }
            }
        }
        Ok(true)
    }
}

/// A block's frequencies, weighted, from its average `dc`.
fn frequencies(b: &mut Bits, dc: i16, weights: &[[i32; 64]; 16]) -> Res<[i32; 64]> {
    use group::{ONE, TWENTY};
    let mut block = [0i32; 64];
    let mut groups = Groups::new(&[
        (4, TWENTY),
        (24, TWENTY),
        (44, TWENTY),
        (1, ONE),
        (2, ONE),
        (3, ONE),
    ]);
    for size in (0..b.get(4)).rev() {
        groups.pass(b, |b, i| {
            let v = (1 << size | b.get(size)) as i32;
            block[usize::from(ZIGZAG[usize::from(i) & 63])] = b.signed(v);
            true
        })?;
    }
    let weights = &weights[b.get(4) as usize];
    block[0] = i32::from(dc);
    for (v, w) in block.iter_mut().zip(weights) {
        *v = v.wrapping_mul(*w) >> 11;
    }
    Ok(block)
}

/// A block of plain differences, at most `most` bits' worth.
fn differences(b: &mut Bits, most: u32) -> Res<[i32; 64]> {
    use group::{FOUR, TWENTY};
    let mut block = [0i32; 64];
    let mut left = most;
    let mut set = [0u8; 64];
    let mut count = 0;
    let mut groups = Groups::new(&[(4, TWENTY), (24, TWENTY), (44, TWENTY), (0, FOUR)]);
    for size in (0..=b.get(3)).rev() {
        let mask = 1i32 << size;
        for &p in &set[..count] {
            if b.bit() {
                let v = &mut block[usize::from(p)];
                *v += if *v < 0 { -mask } else { mask };
                if left == 0 {
                    return Ok(block);
                }
                left -= 1;
            }
        }
        let more = groups.pass(b, |b, i| {
            let p = ZIGZAG[usize::from(i) & 63];
            if count < 64 {
                set[count] = p;
                count += 1;
            }
            block[usize::from(p)] = b.signed(mask);
            if left == 0 {
                return false;
            }
            left -= 1;
            true
        })?;
        if !more {
            break;
        }
    }
    Ok(block)
}

/// Eight frequencies to eight pixels, in the fast form of Arai, Agui and
/// Nakajima.
#[inline]
fn transform(s: [i32; 8]) -> [i32; 8] {
    let mul = |a: i32, b: i32| a.wrapping_mul(b) >> 11;
    let (sum04, dif04) = (s[0] + s[4], s[0] - s[4]);
    let sum26 = s[2] + s[6];
    let dif26 = mul(2896, s[2] - s[6]) - sum26;
    let even = [sum04 + sum26, dif04 + dif26, dif04 - dif26, sum04 - sum26];
    let (sum53, dif53) = (s[5] + s[3], s[5] - s[3]);
    let (sum17, dif17) = (s[1] + s[7], s[1] - s[7]);
    let o0 = sum53 + sum17;
    let turn = mul(3784, dif53 + dif17);
    let o1 = mul(-5352, dif53) - o0 + turn;
    let o2 = mul(2896, sum17 - sum53) - o1;
    let o3 = mul(2217, dif17) + o2 - turn;
    [
        even[0] + o0,
        even[1] + o1,
        even[2] + o2,
        even[3] - o3,
        even[3] + o3,
        even[2] - o2,
        even[1] - o1,
        even[0] - o0,
    ]
}

/// A block's frequencies to its pixels: down the columns, then along the
/// rows.
fn pixels(mut f: [i32; 64]) -> [i32; 64] {
    for x in 0..8 {
        let column = transform(std::array::from_fn(|y| f[y * 8 + x]));
        for (y, v) in column.into_iter().enumerate() {
            f[y * 8 + x] = v;
        }
    }
    for row in f.chunks_exact_mut(8) {
        let out = transform(std::array::from_fn(|x| row[x]));
        for (to, v) in row.iter_mut().zip(out) {
            *to = (v + 127) >> 8;
        }
    }
    f
}

/// One plane of a picture, whole blocks in size.
#[derive(Clone)]
struct Plane {
    /// Blocks across and down.
    across: usize,
    down: usize,
    stride: usize,
    data: Vec<u8>,
}

impl Plane {
    fn new(width: usize, height: usize) -> Plane {
        let (across, down) = (width.div_ceil(8), height.div_ceil(8));
        Plane {
            across,
            down,
            stride: across * 8,
            data: vec![0; across * down * 64],
        }
    }

    fn put(&mut self, at: usize, block: &[u8; 64]) {
        for (y, row) in block.chunks_exact(8).enumerate() {
            let at = at + y * self.stride;
            self.data[at..at + 8].copy_from_slice(row);
        }
    }

    /// Each pixel as four, over four blocks.
    fn put_doubled(&mut self, at: usize, block: &[u8; 64]) {
        for (y, row) in block.chunks_exact(8).enumerate() {
            let at = at + 2 * y * self.stride;
            for (x, &v) in row.iter().enumerate() {
                for at in [at + 2 * x, at + 2 * x + self.stride] {
                    self.data[at..at + 2].fill(v);
                }
            }
        }
    }

    fn add(&mut self, at: usize, change: &[i32; 64]) {
        for (y, row) in change.chunks_exact(8).enumerate() {
            let at = at + y * self.stride;
            for (to, c) in self.data[at..at + 8].iter_mut().zip(row) {
                // The original does not hold the sum to 0 to 255.
                *to = (i32::from(*to) + c) as u8;
            }
        }
    }
}

/// A decoder, holding the last picture: most pictures only change it.
pub struct Video {
    width: usize,
    height: usize,
    tables: Box<Tables>,
    lists: Lists,
    /// Brightness, blue, red, and alpha when there is one.
    planes: Vec<Plane>,
    last: Vec<Plane>,
}

impl Video {
    pub fn new(width: u32, height: u32, alpha: bool) -> Video {
        let (width, height) = (width as usize, height as usize);
        let half = Plane::new(width.div_ceil(2), height.div_ceil(2));
        let mut planes = vec![Plane::new(width, height), half.clone(), half];
        if alpha {
            planes.push(Plane::new(width, height));
        }
        Video {
            width,
            height,
            tables: Box::new(Tables::new()),
            lists: Lists::new(),
            last: planes.clone(),
            planes,
        }
    }

    /// Decode the next picture. After an error the picture is what could
    /// be read of it, over the last one.
    pub fn decode(&mut self, packet: &[u8]) -> Res<()> {
        std::mem::swap(&mut self.planes, &mut self.last);
        for (p, last) in self.planes.iter_mut().zip(&self.last) {
            p.data.copy_from_slice(&last.data);
        }
        let mut b = Bits::new(packet);
        if self.planes.len() > 3 {
            b.skip(32);
            self.plane(&mut b, 3)?;
        }
        b.skip(32);
        for plane in [0, 2, 1] {
            if b.done() {
                break;
            }
            self.plane(&mut b, plane)?;
        }
        Ok(())
    }

    fn plane(&mut self, b: &mut Bits, which: usize) -> Res<()> {
        let t = &*self.tables;
        let lists = &mut self.lists;
        let (p, last) = (&mut self.planes[which], &self.last[which]);
        let width = match which {
            1 | 2 => self.width / 2,
            _ => self.width,
        };
        lists.start(b, width, p.across);
        for y in 0..p.down {
            lists.row(b, t)?;
            let mut x = 0;
            while x < p.across {
                let at = (y * p.stride + x) * 8;
                let mut what = lists.take(list::KIND)?;
                let doubled = what == kind::DOUBLED;
                if doubled {
                    // The lower half of a doubled block was drawn with
                    // its upper half.
                    if y % 2 == 1 {
                        x += 2;
                        continue;
                    }
                    if x + 2 > p.across || y + 2 > p.down {
                        return Err("a doubled block over the edge");
                    }
                    what = lists.take(list::SUB_KIND)?;
                }
                match what {
                    kind::SKIP if !doubled => {}
                    kind::MOTION | kind::RESIDUE | kind::INTER if !doubled => {
                        moved(lists, p, last, x, y)?;
                        if what == kind::RESIDUE {
                            let most = b.get(7);
                            p.add(at, &differences(b, most)?);
                        } else if what == kind::INTER {
                            let dc = lists.take(list::INTER_DC)?;
                            p.add(at, &pixels(frequencies(b, dc, &t.inter)?));
                        }
                    }
                    _ => {
                        let block = whole(b, t, lists, what)?;
                        if doubled {
                            p.put_doubled(at, &block);
                        } else {
                            p.put(at, &block);
                        }
                    }
                }
                x += if doubled { 2 } else { 1 };
            }
        }
        b.align();
        if b.over() {
            return Err("a picture ends early");
        }
        Ok(())
    }

    /// The picture as red, green, blue and alpha bytes.
    pub fn rgba(&self) -> Vec<u8> {
        let mut out = vec![255; self.width * self.height * 4];
        let [luma, blue, red, ..] = &self.planes[..] else {
            return out;
        };
        let clamp = |v: i32| (v >> 16).clamp(0, 255) as u8;
        for (y, row) in out.chunks_exact_mut(self.width.max(1) * 4).enumerate() {
            let l = &luma.data[y * luma.stride..][..self.width];
            let u = &blue.data[y / 2 * blue.stride..];
            let v = &red.data[y / 2 * red.stride..];
            for (x, px) in row.chunks_exact_mut(4).enumerate() {
                // Television levels: 16 is black, 235 white.
                let l = (i32::from(l[x]) - 16) * 76309 + 0x8000;
                let u = i32::from(u[x / 2]) - 128;
                let v = i32::from(v[x / 2]) - 128;
                px[0] = clamp(l + 104_597 * v);
                px[1] = clamp(l - 25675 * u - 53279 * v);
                px[2] = clamp(l + 132_201 * u);
            }
            if let Some(a) = self.planes.get(3) {
                let a = &a.data[y * a.stride..];
                for (px, a) in row.chunks_exact_mut(4).zip(a) {
                    px[3] = *a;
                }
            }
        }
        out
    }

    /// The planes' pixels inside the picture, one after another.
    #[cfg(test)]
    pub(super) fn shown(&self) -> impl Iterator<Item = u8> + '_ {
        self.planes.iter().enumerate().flat_map(|(i, p)| {
            let half = i == 1 || i == 2;
            let (w, h) = match half {
                true => (self.width.div_ceil(2), self.height.div_ceil(2)),
                false => (self.width, self.height),
            };
            (0..h).flat_map(move |y| p.data[y * p.stride..][..w].iter().copied())
        })
    }
}

/// Copy a block from where it was in the last picture.
fn moved(lists: &mut Lists, p: &mut Plane, last: &Plane, x: usize, y: usize) -> Res<()> {
    let from_x = (x * 8) as i32 + i32::from(lists.take(list::X)?);
    let from_y = (y * 8) as i32 + i32::from(lists.take(list::Y)?);
    let inside = |v: i32, blocks: usize| (0..=(blocks * 8) as i32 - 8).contains(&v);
    if !inside(from_x, p.across) || !inside(from_y, p.down) {
        return Err("a block moved from outside the picture");
    }
    let from = from_y as usize * p.stride + from_x as usize;
    let to = (y * p.stride + x) * 8;
    for row in (0..8).map(|r| r * p.stride) {
        p.data[to + row..to + row + 8].copy_from_slice(&last.data[from + row..from + row + 8]);
    }
    Ok(())
}

/// A block that does not need the last picture.
fn whole(b: &mut Bits, t: &Tables, lists: &mut Lists, what: i16) -> Res<[u8; 64]> {
    let mut block = [0u8; 64];
    match what {
        kind::RUN => {
            let order = &FILL_ORDERS[b.get(4) as usize];
            let mut at = 0;
            while at < 63 {
                let run = lists.take(list::RUN)? as usize + 1;
                let places = order.get(at..at + run).ok_or("a run over the block")?;
                at += run;
                if b.bit() {
                    let v = lists.take(list::COLOUR)? as u8;
                    for &p in places {
                        block[usize::from(p)] = v;
                    }
                } else {
                    for &p in places {
                        block[usize::from(p)] = lists.take(list::COLOUR)? as u8;
                    }
                }
            }
            if at == 63 {
                block[usize::from(order[63])] = lists.take(list::COLOUR)? as u8;
            }
        }
        kind::INTRA => {
            let dc = lists.take(list::INTRA_DC)?;
            let px = pixels(frequencies(b, dc, &t.intra)?);
            for (to, v) in block.iter_mut().zip(px) {
                *to = v as u8;
            }
        }
        kind::FILL => block = [lists.take(list::COLOUR)? as u8; 64],
        kind::PATTERN => {
            let two = [
                lists.take(list::COLOUR)? as u8,
                lists.take(list::COLOUR)? as u8,
            ];
            for row in block.chunks_exact_mut(8) {
                let bits = lists.take(list::PATTERN)?;
                for (x, to) in row.iter_mut().enumerate() {
                    *to = two[(bits >> x & 1) as usize];
                }
            }
        }
        kind::RAW => {
            for to in &mut block {
                *to = lists.take(list::COLOUR)? as u8;
            }
        }
        _ => return Err("an unknown block kind"),
    }
    Ok(block)
}
