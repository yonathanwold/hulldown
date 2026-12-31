//! Boils a recording of gigabytes down to the few megabytes that one patch of ground needs.
//!
//! An echo holds everything the satellite could see, many kilometers across. Moving the point of
//! zero phase to the middle of the wanted patch puts everything else at high frequencies, along
//! the samples and along the pulses. A low-pass filter both ways then takes it out, and
//! far fewer samples are enough for what is left.

use crate::C32;
use crate::cphd::{Recording, Result};
use crate::echoes::{Band, LIGHT, Path};
use crate::geo::{Ground, Vec3, add, distance, scale};

/// Room between what is kept and what is cut off, as a share of what is kept.
const MARGIN: f64 = 0.1;

/// A low-pass filter that can be read anywhere, not just at whole samples.
struct Filter {
    /// Input samples either side that it reaches.
    reach: f64,
    table: Vec<f32>,
}

const FINE: f64 = 256.0;

impl Filter {
    /// Keeps up to `keep` turns per sample, for an output every `apart` samples.
    fn new(keep: f64, apart: f64) -> Self {
        let stop = 1.0 / apart - keep;
        let (cut, slope) = ((keep + stop) / 2.0, (stop - keep).max(0.02 * keep));
        // Kaiser's recipe for leaving 50 dB less of what should be gone.
        let reach = ((50.0 - 8.0) / (2.285 * std::f64::consts::TAU * slope) / 2.0).max(2.0);
        let table = (0..=(reach * FINE) as usize + 1)
            .map(|i| {
                let x = i as f64 / FINE;
                let wave = if x == 0.0 {
                    1.0
                } else {
                    (std::f64::consts::TAU * cut * x).sin() / (std::f64::consts::TAU * cut * x)
                };
                let inside = (1.0 - (x / reach).powi(2)).max(0.0).sqrt();
                (2.0 * cut * wave * bessel(4.55 * inside) / bessel(4.55)) as f32
            })
            .collect();
        Self { reach, table }
    }

    fn at(&self, x: f64) -> f32 {
        self.table.get((x.abs() * FINE + 0.5) as usize).copied().unwrap_or(0.0)
    }
}

/// The modified Bessel function that shapes Kaiser's window.
fn bessel(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..30 {
        term *= (x / 2.0 / k as f64).powi(2);
        sum += term;
    }
    sum
}

/// One pulse of the smaller recording: a sample's two parts are whole numbers of `scale`.
pub struct Packed {
    pub scale: f32,
    pub values: Vec<[i8; 2]>,
}

pub struct Packer {
    pub recording: Recording,
    ground: Ground,
    pub band: Band,
    pub path: Path,
    /// Pulses of the recording between pulses kept.
    apart: f64,
    across: Filter,
    along: Filter,
    bits: u8,
    /// Kept pulses that are still being added to, and the number of the first.
    open: std::collections::VecDeque<Vec<C32>>,
    first: usize,
    taken: usize,
    raw: Vec<C32>,
    plan: Plan,
}

/// Which samples go into each sample kept, and how much of each. It only depends on where the
/// pulse's band starts, which hardly ever changes.
#[derive(Default)]
struct Plan {
    first: f64,
    step: f64,
    /// Where to start, and the weights from there.
    parts: Vec<(usize, Vec<f32>)>,
}

impl Packer {
    /// `finest` is the sharpest that the picture may be toward the satellite, in meters along the
    /// ground: a wider band than that is cut down.
    pub fn new(recording: Recording, ground: Ground, bits: u8, finest: f64) -> Result<Self> {
        let pulses = &recording.pulses;
        let middle = pulses[pulses.len() / 2];
        let antenna = |i: usize| scale(add(pulses[i].from, pulses[i].to), 0.5);
        let beside = |spot: Vec3, at: Vec3| 2.0 * (distance(at, spot) - distance(at, ground.origin));

        // How far the corners are in path, and how fast that changes from pulse to pulse.
        let last = pulses.len() - 1;
        let (mut far, mut fast) = (0.0f64, 0.0f64);
        for [x, y] in [[0, 0], [ground.columns, 0], [0, ground.rows], [ground.columns, ground.rows]] {
            let [e, n] = ground.meters(x as f64, y as f64);
            let spot = ground.at(e, n);
            for i in [0, last / 2, last] {
                far = far.max(beside(spot, antenna(i)).abs());
                let (a, b) = (i.saturating_sub(50), (i + 50).min(last));
                fast = fast.max((beside(spot, antenna(b)) - beside(spot, antenna(a))).abs() / (b - a) as f64);
            }
        }
        let highest = middle.first + recording.samples as f64 * middle.step;
        let keep = (far * middle.step / LIGHT, fast * highest / LIGHT);
        // Echoes from too far beside the recording's own middle come around again and land in the
        // wrong place.
        let off =
            |i: usize| 2.0 * (distance(antenna(i), ground.origin) - distance(antenna(i), pulses[i].middle));
        let turns = (
            off(last / 2).abs() * middle.step / LIGHT,
            (off(last) - off(0)).abs() / last as f64 * highest / LIGHT,
        );
        if keep.0 + turns.0 > 0.5 || keep.1 + turns.1 > 0.5 {
            return Err("That spot is outside of what the satellite recorded.".into());
        }
        let thin = |keep: f64| (1.0 / (keep * (2.0 + 2.0 * MARGIN))).max(1.0);
        let (wide, apart) = (thin(keep.0), thin(keep.1));

        // The widest band allowed, around the middle of what every pulse has.
        let low = pulses.iter().map(|p| p.first).fold(0.0, f64::max);
        let high =
            pulses.iter().map(|p| p.first + (recording.samples - 1) as f64 * p.step).fold(f64::MAX, f64::min);
        let down = crate::geo::dot(
            scale(
                crate::geo::sub(antenna(last / 2), ground.origin),
                1.0 / distance(antenna(last / 2), ground.origin),
            ),
            ground.up(),
        );
        let allowed = LIGHT / (2.0 * finest * (1.0 - down * down).sqrt());
        let width = (high - low).min(allowed);
        let step = middle.step * wide;
        let samples = (width / step).max(0.0) as usize;
        if samples < 16 {
            return Err("The recording’s pulses have too little in common to form a picture.".into());
        }
        let band = Band { first: (low + high) / 2.0 - (samples as f64 - 1.0) / 2.0 * step, step, samples };

        let whole = Path {
            times: pulses.iter().map(|p| p.time).collect(),
            places: (0..=last).map(antenna).collect(),
        };
        let count = ((last as f64 / apart) as usize + 1).max(3);
        let path = Path {
            times: (0..count).map(|j| whole.time(j as f64 * apart) - pulses[0].time).collect(),
            places: (0..count).map(|j| whole.at(j as f64 * apart)).collect(),
        };
        Ok(Self {
            recording,
            ground,
            band,
            path,
            apart,
            across: Filter::new(keep.0, wide),
            along: Filter::new(keep.1, apart),
            bits,
            open: Default::default(),
            first: 0,
            taken: 0,
            raw: Vec::new(),
            plan: Plan::default(),
        })
    }

    pub fn ground(&self) -> Ground {
        self.ground
    }

    fn plan(&mut self, first: f64, step: f64, samples: usize) {
        // A thousandth of a sample makes no difference.
        let moved = (self.plan.first - first).abs() + (self.plan.step - step).abs() * samples as f64;
        if moved < 1e-3 * step {
            return;
        }
        let part = |j: usize| {
            let at = (self.band.first + j as f64 * self.band.step - first) / step;
            let from = (at - self.across.reach).ceil().max(0.0) as usize;
            let to = ((at + self.across.reach).floor() as usize + 1).min(samples);
            (from, (from..to).map(|k| self.across.at(k as f64 - at)).collect())
        };
        self.plan = Plan { first, step, parts: (0..self.band.samples).map(part).collect() };
    }

    /// Takes the next pulse of the recording and returns whichever kept pulses that completes.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Packed> {
        let i = self.taken;
        self.taken += 1;
        let pulse = self.recording.pulses[i];
        let mut raw = std::mem::take(&mut self.raw);
        self.recording.echo(i, bytes, &mut raw);

        // Move the point of zero phase to the middle of the ground.
        let there = |spot: Vec3| distance(pulse.from, spot) + distance(pulse.to, spot);
        let delay = (there(self.ground.origin) - there(pulse.middle)) / LIGHT;
        let step = C32::turn(pulse.step * delay);
        for (block, chunk) in raw.chunks_mut(64).enumerate() {
            let mut turn = C32::turn((pulse.first + (block * 64) as f64 * pulse.step) * delay);
            for v in chunk {
                *v = *v * turn;
                turn = turn * step;
            }
        }

        // Thin the samples out.
        self.plan(pulse.first, pulse.step, raw.len());
        let row: Vec<C32> =
            self.plan.parts.iter().map(|(from, weights)| gather(&raw[*from..], weights)).collect();
        self.raw = raw;

        // And the pulses.
        let at = i as f64;
        let last = (((at + self.along.reach) / self.apart) as usize).min(self.path.len() - 1);
        while self.first + self.open.len() <= last {
            self.open.push_back(vec![C32::ZERO; self.band.samples]);
        }
        for (j, open) in self.open.iter_mut().enumerate() {
            let weight = self.along.at((self.first + j) as f64 * self.apart - at);
            if weight != 0.0 {
                for (o, v) in open.iter_mut().zip(&row) {
                    *o += v.scale(weight);
                }
            }
        }
        let ended = self.taken == self.recording.pulses.len();
        let mut done = Vec::new();
        while !self.open.is_empty() && (ended || self.first as f64 * self.apart + self.along.reach < at) {
            let pulse = self.open.pop_front().expect("not empty");
            done.push(squeeze(&pulse, self.bits));
            self.first += 1;
        }
        done
    }
}

/// Adds up some samples with a weight each, several at a time.
fn gather(samples: &[C32], weights: &[f32]) -> C32 {
    let samples = &samples[..weights.len()];
    let mut sums = [[0.0f32; 8]; 2];
    let (whole, rest) = samples.as_chunks::<8>();
    let (by, rest_by) = weights.as_chunks::<8>();
    for (v, w) in whole.iter().zip(by) {
        let [a, b, c, d, e, f, g, h] = *v;
        let [i, j, k, l, m, n, o, p] = *w;
        let low = [a.re, a.im, b.re, b.im, c.re, c.im, d.re, d.im];
        let high = [e.re, e.im, f.re, f.im, g.re, g.im, h.re, h.im];
        blend(&mut sums[0], low, [i, i, j, j, k, k, l, l]);
        blend(&mut sums[1], high, [m, m, n, n, o, o, p, p]);
    }
    let sum = sums.as_flattened().as_chunks::<2>().0.iter().map(|&[re, im]| C32::new(re, im));
    let tail = rest.iter().zip(rest_by).map(|(v, &w)| v.scale(w));
    sum.chain(tail).fold(C32::ZERO, |a, b| a + b)
}

#[inline(always)]
fn blend(sums: &mut [f32; 8], values: [f32; 8], weights: [f32; 8]) {
    for i in 0..8 {
        sums[i] += values[i] * weights[i];
    }
}

/// Rounds a pulse to a few bits, scaled by its own loudness: satellites do the same to get their
/// echoes down to Earth.
pub fn squeeze(echo: &[C32], bits: u8) -> Packed {
    let most = ((1 << (bits - 1)) - 1) as f32;
    let loudness = (echo.iter().map(|v| v.power()).sum::<f32>() / (2 * echo.len()) as f32).sqrt();
    // How many times the usual loudness still fits. Fewer bits are better spent on the middle.
    let room = [2.2, 3.0, 3.5, 4.0, 4.5, 5.0][(bits - 3) as usize];
    let scale = (loudness * room / most).max(f32::MIN_POSITIVE);
    let part = |v: f32| (v / scale).round().clamp(-most, most) as i8;
    Packed { scale, values: echo.iter().map(|v| [part(v.re), part(v.im)]).collect() }
}
