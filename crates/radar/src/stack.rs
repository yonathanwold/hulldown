//! The formed slices of a pass, and the pictures that adding them up gives.
//!
//! Slices next to each other can be added as waves, which makes the picture sharper, or as
//! brightness, which makes it smoother. This does the first up to the finest detail allowed and
//! the second beyond that.

use crate::C32;
use crate::half::{full, half};
use std::ops::Range;

/// A pixel of one slice: both parts of a complex number in 16 bits each.
pub type Pixel = [u16; 2];

/// Stores a formed slice small.
pub fn shrink(picture: &[C32], gain: f32) -> Vec<Pixel> {
    picture.iter().map(|v| [half(v.re * gain), half(v.im * gain)]).collect()
}

/// How much of each slice goes into a picture, and which ones are added up as waves together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Share {
    pub slice: usize,
    pub group: usize,
    pub weight: f32,
}

/// Splits some slices into even groups of at most `together`. Within a group the ones at the
/// ends count for less, so that bright ships don't draw streaks along the satellite's path.
pub fn shares(slices: Range<usize>, together: usize) -> Vec<Share> {
    let count = slices.len();
    let groups = count.div_ceil(together.max(1)).max(1);
    let mut all = Vec::with_capacity(count);
    for group in 0..groups {
        let (from, to) = (group * count / groups, (group + 1) * count / groups);
        let n = (to - from) as f32;
        let weight = |i: usize| match to - from {
            1 | 2 => 1.0,
            _ => 0.54 - 0.46 * (std::f32::consts::TAU * (i as f32 + 0.5) / n).cos(),
        };
        let power: f32 = (0..to - from).map(|i| weight(i).powi(2)).sum::<f32>() * groups as f32;
        all.extend((from..to).map(|i| Share {
            slice: slices.start + i,
            group,
            weight: weight(i - from) / power.sqrt(),
        }));
    }
    all
}

/// Every slice of a pass, as they come in.
pub struct Stack {
    pub columns: usize,
    pub rows: usize,
    pub slices: Vec<Vec<Pixel>>,
}

impl Stack {
    pub fn new(columns: usize, rows: usize, count: usize) -> Self {
        Self { columns, rows, slices: vec![Vec::new(); count] }
    }

    pub fn full(&self) -> bool {
        self.slices.iter().all(|s| s.len() == self.columns * self.rows)
    }

    /// Brightness of a part of the picture from some of the slices. Plain noise comes out the
    /// same whatever the slices.
    pub fn brightness(
        &self,
        slices: Range<usize>,
        together: usize,
        x: Range<usize>,
        y: Range<usize>,
    ) -> Vec<f32> {
        let shares = shares(slices, together);
        let mut out = Vec::with_capacity(x.len() * y.len());
        let mut sum = vec![C32::ZERO; x.len()];
        for row in y {
            let start = out.len();
            out.resize(start + x.len(), 0.0f32);
            for group in shares.chunk_by(|a, b| a.group == b.group) {
                sum.fill(C32::ZERO);
                for share in group {
                    let from = row * self.columns;
                    let line = &self.slices[share.slice][from + x.start..from + x.end];
                    for (s, v) in sum.iter_mut().zip(line) {
                        s.re += full(v[0]) * share.weight;
                        s.im += full(v[1]) * share.weight;
                    }
                }
                out[start..].iter_mut().zip(&sum).for_each(|(o, s)| *o += s.power());
            }
        }
        out
    }
}
