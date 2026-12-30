//! An in-place FFT with its twiddle factors worked out once.
//!
//! Every pulse goes through one of these, so it takes two doublings at a time (radix 4),
//! which halves the trips through memory.

use crate::C32;

pub struct Fft {
    /// For each stage, the three factors its butterflies need, in the order
    /// they are used.
    stages: Vec<Vec<[C32; 3]>>,
    reversed: Vec<u32>,
}

impl Fft {
    /// Plans a transform of `n` points. `n` must be a power of two.
    pub fn new(n: usize) -> Self {
        assert!(n.is_power_of_two() && n > 1);
        let bits = n.trailing_zeros();
        // An odd number of doublings leaves one to do on its own at the start.
        let mut quarter = 1 << (bits % 2);
        let mut stages = Vec::new();
        while quarter < n {
            let factor = |k: usize| C32::turn(-(k as f64) / (4 * quarter) as f64);
            stages.push((0..quarter).map(|k| [factor(2 * k), factor(k), factor(3 * k)]).collect());
            quarter *= 4;
        }
        Self { stages, reversed: (0..n as u32).map(|i| i.reverse_bits() >> (32 - bits)).collect() }
    }

    pub fn len(&self) -> usize {
        self.reversed.len()
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    pub fn forward(&self, x: &mut [C32]) {
        let n = self.len();
        assert_eq!(x.len(), n);
        for (i, &j) in self.reversed.iter().enumerate() {
            if i < j as usize {
                x.swap(i, j as usize);
            }
        }
        if n.trailing_zeros() % 2 == 1 {
            for pair in x.as_chunks_mut::<2>().0 {
                *pair = [pair[0] + pair[1], pair[0] - pair[1]];
            }
        }
        for factors in &self.stages {
            let quarter = factors.len();
            for block in x.chunks_exact_mut(4 * quarter) {
                let (low, high) = block.split_at_mut(2 * quarter);
                let (a, b) = low.split_at_mut(quarter);
                let (c, d) = high.split_at_mut(quarter);
                for ((((a, b), c), d), w) in a.iter_mut().zip(b).zip(c).zip(d).zip(factors) {
                    let (p, q, r) = (*b * w[0], *c * w[1], *d * w[2]);
                    let (sum, difference) = (*a + p, *a - p);
                    let (outer, inner) = (q + r, q - r);
                    // A quarter turn back.
                    let inner = C32::new(inner.im, -inner.re);
                    (*a, *b, *c, *d) = (sum + outer, difference + inner, sum - outer, difference - inner);
                }
            }
        }
    }

    /// The inverse transform without the usual division by `n`: only the brightness of one
    /// spot against another matters here, never the scale.
    pub fn inverse(&self, x: &mut [C32]) {
        for v in x.iter_mut() {
            *v = v.conj();
        }
        self.forward(x);
        for v in x.iter_mut() {
            *v = v.conj();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pure_tone_lands_in_one_bin() {
        let n = 256;
        let mut x: Vec<C32> = (0..n).map(|i| C32::turn(5.0 * i as f64 / n as f64)).collect();
        Fft::new(n).forward(&mut x);
        for (k, v) in x.iter().enumerate() {
            let expected = if k == 5 { n as f32 } else { 0.0 };
            assert!((v.abs() - expected).abs() < 1e-2, "bin {k} is {}", v.abs());
        }
    }

    #[test]
    fn inverse_undoes_forward() {
        for n in [2, 4, 8, 64, 2048] {
            round_trip(n);
        }
    }

    fn round_trip(n: usize) {
        let x: Vec<C32> = (0..n).map(|i| C32::new((i * 7 % 13) as f32, (i % 5) as f32)).collect();
        let mut y = x.clone();
        let fft = Fft::new(n);
        fft.forward(&mut y);
        fft.inverse(&mut y);
        for (a, b) in x.iter().zip(&y) {
            assert!((a.re - b.re / n as f32).abs() < 1e-3);
            assert!((a.im - b.im / n as f32).abs() < 1e-3);
        }
    }
}
