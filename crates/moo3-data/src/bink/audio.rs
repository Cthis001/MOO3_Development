//! The sound of a Bink movie, in the kind every file of the original
//! uses: blocks of frequencies (a cosine transform), each channel apart,
//! with a sixteenth of each block faded into the next.

use super::bits::Bits;

/// Where the bands of loudness end, in hertz (the critical bands of
/// hearing).
const BANDS: [u32; 25] = [
    100, 200, 300, 400, 510, 630, 770, 920, 1080, 1270, 1480, 1720, 2000, 2320, 2700, 3150, 3700,
    4400, 5300, 6400, 7700, 9500, 12000, 15500, 24500,
];

/// How many eights of values share a width.
const RUNS: [usize; 16] = [2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15, 16, 32, 64];

pub struct Audio {
    channels: usize,
    /// Values in a block, and how many of them fade into the next.
    size: usize,
    fade: usize,
    /// Where each band starts; the last entry is the block's end.
    bands: Vec<usize>,
    /// The end of the last block, by channel.
    tail: Vec<Vec<f32>>,
    /// The transform's factors, halving in length.
    factors: Vec<Vec<f32>>,
}

impl Audio {
    pub fn new(rate: u32, channels: u16) -> Audio {
        let size: usize = match rate {
            0..=22_049 => 512,
            22_050..=44_099 => 1024,
            _ => 2048,
        };
        let half = rate.div_ceil(2).max(1);
        let mut bands = vec![2];
        bands.extend(
            BANDS
                .iter()
                .take_while(|&&b| b < half)
                .map(|&b| (b as usize * size / half as usize) & !1),
        );
        bands.push(size);
        let mut factors = Vec::new();
        let mut len = size;
        while len > 1 {
            let step = std::f64::consts::PI / len as f64;
            factors.push(
                (0..len / 2)
                    .map(|i| (0.5 / ((i as f64 + 0.5) * step).cos()) as f32)
                    .collect(),
            );
            len /= 2;
        }
        Audio {
            channels: usize::from(channels),
            size,
            fade: size / 16,
            bands,
            tail: Vec::new(),
            factors,
        }
    }

    /// Decode one packet onto the end of `out`, channels side by side.
    /// The first four bytes give the size of what comes out.
    pub fn decode(&mut self, packet: &[u8], out: &mut Vec<i16>) {
        let mut b = Bits::new(packet);
        b.skip(32);
        while !b.done() {
            b.skip(2);
            let mut now: Vec<Vec<f32>> = (0..self.channels).map(|_| self.channel(&mut b)).collect();
            if b.over() {
                break;
            }
            let steps = (self.fade * self.channels) as f32;
            for (ch, (now, tail)) in now.iter_mut().zip(&self.tail).enumerate() {
                for (i, (v, was)) in now.iter_mut().zip(tail).enumerate() {
                    let part = (i * self.channels + ch) as f32;
                    *v = (was * (steps - part) + *v * part) / steps;
                }
            }
            let kept = self.size - self.fade;
            for i in 0..kept {
                for ch in &now {
                    out.push((ch[i] * 32768.0).round_ties_even() as i16);
                }
            }
            self.tail = now.into_iter().map(|mut v| v.split_off(kept)).collect();
            b.align();
        }
    }

    /// One channel's block.
    fn channel(&self, b: &mut Bits) -> Vec<f32> {
        let root = 2.0 / ((self.size as f32).sqrt() * 32768.0);
        let mut v = vec![0f32; self.size];
        for v in &mut v[..2] {
            let power = b.get(5) as i32;
            let size = b.get(23) as f32 * 2f32.powi(power - 23) * root;
            *v = if b.bit() { -size } else { size };
        }
        // Each step of loudness is two thirds of a decibel...
        let loud: Vec<f32> = (1..self.bands.len())
            .map(|_| (b.get(8).min(95) as f32 * 0.152_891_65).exp() * root)
            .collect();
        let mut band = 0;
        let mut i = 2;
        while i < self.size {
            let run = if b.bit() { RUNS[b.get(4) as usize] } else { 1 };
            let end = (i + run * 8).min(self.size);
            let width = b.get(4);
            if width > 0 {
                for (at, v) in v.iter_mut().enumerate().take(end).skip(i) {
                    while self.bands[band + 1] <= at {
                        band += 1;
                    }
                    let size = b.get(width);
                    if size != 0 {
                        *v = b.signed(size as i32) as f32 * loud[band];
                    }
                }
            }
            i = end;
        }
        let mut spare = vec![0.0; self.size];
        cosines(&mut v, &mut spare, &self.factors);
        v
    }
}

/// Frequencies to samples, in place: the inverse cosine transform, split
/// in halves (Lee's form).
fn cosines(v: &mut [f32], spare: &mut [f32], factors: &[Vec<f32>]) {
    let Some((mine, rest)) = factors.split_first() else {
        return;
    };
    let half = v.len() / 2;
    {
        let (even, odd) = spare.split_at_mut(half);
        even[0] = v[0];
        odd[0] = v[1];
        for i in 1..half {
            even[i] = v[2 * i];
            odd[i] = v[2 * i - 1] + v[2 * i + 1];
        }
        let (a, b) = v.split_at_mut(half);
        cosines(even, a, rest);
        cosines(odd, b, rest);
    }
    for (i, f) in mine.iter().enumerate() {
        let (x, y) = (spare[i], spare[half + i] * f);
        v[i] = x + y;
        v[2 * half - 1 - i] = x - y;
    }
}
