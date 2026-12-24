//! Bits of a Bink packet, lowest bit of each byte first.

/// Reads past the end give zeros; [`Bits::over`] tells.
pub(super) struct Bits<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Bits<'a> {
    pub fn new(d: &'a [u8]) -> Bits<'a> {
        Bits { d, at: 0 }
    }

    /// The next bits, at least 32 of them, without moving on.
    pub fn peek(&self) -> u32 {
        let byte = self.at / 8;
        let word = match self.d.get(byte..byte + 8) {
            Some(b) => u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
            None => {
                let rest = self.d.get(byte..).unwrap_or(&[]);
                rest.iter()
                    .take(8)
                    .enumerate()
                    .fold(0, |w, (i, &b)| w | u64::from(b) << (8 * i))
            }
        };
        (word >> (self.at % 8)) as u32
    }

    pub fn skip(&mut self, n: u32) {
        self.at += n as usize;
    }

    /// The next `n` bits (under 32) as a number.
    pub fn get(&mut self, n: u32) -> u32 {
        let v = self.peek() & ((1 << n) - 1);
        self.skip(n);
        v
    }

    pub fn bit(&mut self) -> bool {
        self.get(1) != 0
    }

    /// `v`, made negative when the next bit is set.
    pub fn signed(&mut self, v: i32) -> i32 {
        if self.bit() {
            -v
        } else {
            v
        }
    }

    /// Move on to the next whole 32-bit word.
    pub fn align(&mut self) {
        self.at = self.at.next_multiple_of(32);
    }

    /// Whether everything has been read.
    pub fn done(&self) -> bool {
        self.at >= self.d.len() * 8
    }

    /// Whether more was read than there is.
    pub fn over(&self) -> bool {
        self.at > self.d.len() * 8
    }
}
