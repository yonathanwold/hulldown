//! Forms the picture.
//!
//! For every spot on the ground, work out how far each pulse went to get there and back,
//! pick that distance out of its echo, and add them all up. Echoes from something real line up
//! and grow; everything else cancels. That is backprojection.
//!
//! [`exact`] does precisely that, in double precision, and takes forever. [`Former`] gets the
//! same picture thousands of times faster by going from large tiles to small ones:
//!
//! * Within a small tile, neighboring pulses can hardly be told apart, so they can be merged. The
//!   smaller the tile, the more pulses become one.
//! * Distances are hundreds of kilometers but matter to the millimeter, which 32 bits can't hold.
//!   So only the tile's center is worked out in 64 bits, and the rest counts from there.
//! * Merging and reading between samples dim the picture by an amount known in advance (as in a
//!   nonuniform FFT), and it is divided out again at both ends.

mod card;

pub use card::{Card, Load};

use crate::C32;
use crate::echoes::{Band, Echoes, LIGHT, Path};
use crate::fft::Fft;
use crate::geo::{Ground, Vec3, distance, dot, length, sub};
use crate::wide::F4;

/// Tapers the band's edges, so that a bright ship doesn't draw a bright cross over the picture.
pub fn taper(k: usize, samples: usize) -> f64 {
    0.54 - 0.46 * (std::f64::consts::TAU * (k as f64 + 0.5) / samples as f64).cos()
}

/// Meters further there and back than for the middle of the ground.
fn extra(antenna: Vec3, spot: Vec3, middle: Vec3) -> f64 {
    2.0 * (distance(antenna, spot) - distance(antenna, middle))
}

/// The picture straight from the definition, one sum over every sample of every pulse for
/// each spot. The reference that everything faster is measured against.
pub fn exact(echoes: &Echoes, path: &Path, ground: &Ground, spots: &[[f64; 2]]) -> Vec<C32> {
    let Band { first, step, samples } = echoes.band;
    let taper: Vec<f64> = (0..samples).map(|k| taper(k, samples)).collect();
    let sum = |&[east, north]: &[f64; 2]| {
        let spot = ground.at(east, north);
        let (mut re, mut im) = (0.0, 0.0);
        for (i, echo) in echoes.data.chunks_exact(samples).enumerate() {
            let delay = extra(path.places[echoes.start + i], spot, ground.origin) / LIGHT;
            let turn = |turns: f64| ((turns - turns.floor()) * std::f64::consts::TAU).sin_cos();
            let (mut sin, mut cos) = turn(first * delay);
            let (step_sin, step_cos) = turn(step * delay);
            for (v, w) in echo.iter().zip(&taper) {
                let (a, b) = (v.re as f64 * w, v.im as f64 * w);
                re += a * cos - b * sin;
                im += a * sin + b * cos;
                (cos, sin) = (cos * step_cos - sin * step_sin, cos * step_sin + sin * step_cos);
            }
        }
        C32::new(re as f32, im as f32)
    };
    spots.iter().map(sum).collect()
}

/// How much smoothing with [`spline`] dims something that turns `turns` times per step.
fn dimming(turns: f64) -> f64 {
    let x = turns * std::f64::consts::PI;
    if x.abs() < 1e-6 { 1.0 } else { (x.sin() / x).powi(4) }
}

/// How the four nearest steps share what lies `t` of the way between the middle two.
fn spline(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    let (a, d) = ((1.0 - t) * (1.0 - t) * (1.0 - t) / 6.0, t3 / 6.0);
    let b = (4.0 - 6.0 * t2 + 3.0 * t3) / 6.0;
    [a, b, 1.0 - a - b - d, d]
}

/// Pulses turned into distances: how strong the echo is at each meter of path. They count from
/// the center of a tile, which is at the middle bin.
#[derive(Default)]
struct Lines {
    /// Place along the path of the first line, and pulses between lines.
    start: f64,
    apart: f64,
    bins: usize,
    data: Vec<C32>,
    places: Vec<Vec3>,
}

/// One size of tile.
#[derive(Clone, Copy, Debug)]
struct Level {
    /// Pixels along a side.
    tile: usize,
    /// How many lines become one.
    merge: usize,
    /// Pulses between lines afterward.
    apart: usize,
    bins: usize,
}

/// Everything worked out in advance for a picture.
pub struct Former<'a> {
    path: &'a Path,
    ground: &'a Ground,
    band: Band,
    levels: Vec<Level>,
    fft: Fft,
    /// Meters of path, there and back, between bins.
    bin: f64,
    /// The taper and the correction for reading between bins.
    weights: Vec<f32>,
}

/// Tile sizes in pixels, each a whole number of times the next.
const TILES: [usize; 3] = [192, 48, 16];
/// Turns between lines, at the corner of a tile, beyond which merging shows.
const LIMIT: f64 = 0.23;

impl<'a> Former<'a> {
    pub fn new(path: &'a Path, ground: &'a Ground, band: Band) -> Self {
        Self::with(path, ground, band, &TILES, LIMIT)
    }

    pub fn with(path: &'a Path, ground: &'a Ground, band: Band, tiles: &[usize], limit: f64) -> Self {
        // Some room between the band and the edge of the transform makes reading between bins easy.
        let size = (band.samples * 8 / 5).next_power_of_two();
        let bin = LIGHT / (size as f64 * band.step);
        // The angle the satellite moves through from pulse to pulse, seen from the ground.
        let last = (path.len() - 1) as f64;
        let turn = |pulse: f64| {
            let d = sub(path.at(pulse), ground.origin);
            crate::geo::scale(d, 1.0 / length(d))
        };
        let step = length(sub(turn(last), turn(0.0))) / last;
        let mut levels: Vec<Level> = Vec::new();
        for (i, &tile) in tiles.iter().enumerate() {
            let corner = tile as f64 * ground.spacing * std::f64::consts::FRAC_1_SQRT_2;
            let turns = 2.0 * corner * step * band.middle() / LIGHT;
            let before = levels.last().map_or(1, |l| l.apart);
            let merge = ((limit / turns / before as f64) as usize).max(1);
            if merge == 1 && i + 1 < tiles.len() {
                // Tiles this large would gain nothing.
                continue;
            }
            // Larger tiles keep a few more bins, because smaller ones read past their own edges.
            let spare = 3 + 3 * (tiles.len() - 1 - i);
            let bins = 2 * ((2.0 * corner / bin).ceil() as usize + spare);
            levels.push(Level { tile, merge, apart: before * merge, bins });
        }
        let middle = band.samples / 2;
        let reads = levels.len() as i32 + 1;
        let weights = (0..band.samples)
            .map(|k| {
                let turns = (k as f64 - middle as f64) / size as f64;
                (taper(k, band.samples) / dimming(turns).powi(reads)) as f32
            })
            .collect();
        Self { path, ground, band, levels, fft: Fft::new(size), bin, weights }
    }

    /// Turns some echoes into a picture of the whole ground, a complex number per pixel. Pictures
    /// from different pulses add up to the picture from all of them.
    pub fn form(&self, echoes: &Echoes) -> Vec<C32> {
        self.patch(echoes, [0, 0], [self.ground.columns, self.ground.rows])
    }

    /// The same, but only the tiles that the pixels between two corners are in. The rest is black.
    pub fn patch(&self, echoes: &Echoes, from: [usize; 2], to: [usize; 2]) -> Vec<C32> {
        let from = from.map(|v| v - v % self.levels[0].tile);
        let mut picture = vec![C32::ZERO; self.ground.columns * self.ground.rows];
        let lines = self.lines(echoes);
        let mut spare: Vec<Lines> = self.levels.iter().map(|_| Lines::default()).collect();
        self.divide(&lines, self.ground.origin, &mut spare, 0, from, to, &mut picture);
        picture
    }

    /// Each pulse's echo by distance instead of frequency.
    fn lines(&self, echoes: &Echoes) -> Lines {
        assert_eq!(echoes.band, self.band);
        let (samples, size) = (self.band.samples, self.fft.len());
        let middle = samples / 2;
        let mut data = vec![C32::ZERO; echoes.pulses() * size];
        for (line, echo) in data.chunks_exact_mut(size).zip(echoes.data.chunks_exact(samples)) {
            for (k, (v, w)) in echo.iter().zip(&self.weights).enumerate() {
                // Turning every other one around puts distance zero in the middle.
                let sign = if (k + middle) % 2 == 0 { *w } else { -*w };
                line[(k + size - middle) % size] = v.scale(sign);
            }
            self.fft.inverse(line);
        }
        let places = self.path.places[echoes.start..echoes.start + echoes.pulses()].to_vec();
        Lines { start: echoes.start as f64, apart: 1.0, bins: size, data, places }
    }

    /// Splits a tile into smaller ones until they're small enough to add up pixel by pixel.
    #[allow(clippy::too_many_arguments)]
    fn divide(
        &self,
        lines: &Lines,
        center: Vec3,
        spare: &mut [Lines],
        depth: usize,
        from: [usize; 2],
        to: [usize; 2],
        picture: &mut [C32],
    ) {
        let level = self.levels[depth];
        let (own, rest) = spare.split_first_mut().expect("one for each level");
        let half = (level.tile as f64 - 1.0) / 2.0;
        for top in (from[1]..to[1]).step_by(level.tile) {
            for left in (from[0]..to[0]).step_by(level.tile) {
                let [east, north] = self.ground.meters(left as f64 + half, top as f64 + half);
                let middle = self.ground.at(east, north);
                self.merge(lines, center, middle, level, depth == 0, own);
                let end = [(left + level.tile).min(to[0]), (top + level.tile).min(to[1])];
                if rest.is_empty() {
                    self.add_up(own, middle, [left, top], end, picture);
                } else {
                    self.divide(own, middle, rest, depth + 1, [left, top], end, picture);
                }
            }
        }
    }

    /// Moves lines from one center to another and merges neighbors.
    fn merge(&self, from: &Lines, old: Vec3, new: Vec3, level: Level, wraps: bool, into: &mut Lines) {
        let Level { merge, bins, .. } = level;
        let count = from.places.len();
        // Splines reach two steps either way, so there's one line before the first and two after.
        let lines = (count - 1) / merge + 4;
        into.apart = from.apart * merge as f64;
        into.start = from.start - into.apart;
        into.bins = bins;
        into.places.clear();
        into.places.extend((0..lines).map(|j| self.path.at(into.start + j as f64 * into.apart)));
        into.data.clear();
        into.data.resize(lines * bins, C32::ZERO);

        let shares: Vec<[f32; 4]> = (0..merge).map(|i| spline(i as f32 / merge as f32)).collect();
        let cycles = self.band.middle() / LIGHT;
        let mut moved = vec![C32::ZERO; bins];
        for (i, (line, &antenna)) in from.data.chunks_exact(from.bins).zip(&from.places).enumerate() {
            let shift = extra(antenna, new, old);
            let at = shift / self.bin + (from.bins / 2) as f64;
            let whole = at.floor();
            let turn = C32::turn(cycles * shift);
            let taps = spline((at - whole) as f32).map(|w| turn.scale(w));
            let first = whole as isize - (bins / 2) as isize - 1;
            if first >= 0 && first as usize + bins + 3 <= line.len() {
                read(&line[first as usize..first as usize + bins + 3], taps, &mut moved);
            } else if wraps {
                let size = line.len() as isize;
                let around: Vec<C32> =
                    (0..bins as isize + 3).map(|k| line[(first + k).rem_euclid(size) as usize]).collect();
                read(&around, taps, &mut moved);
            } else {
                unreachable!("a smaller tile reads past the edge of a larger one");
            }
            for (j, &share) in shares[i % merge].iter().enumerate() {
                let start = (i / merge + j) * bins;
                blend(&moved, share, &mut into.data[start..start + bins]);
            }
        }
    }

    /// Adds up every line at every pixel of the smallest tile.
    fn add_up(&self, lines: &Lines, center: Vec3, from: [usize; 2], to: [usize; 2], picture: &mut [C32]) {
        let Ground { columns, spacing, .. } = *self.ground;
        let tile = self.levels[self.levels.len() - 1].tile;
        let half = (tile as f64 - 1.0) / 2.0;
        let wide = (to[0] - from[0]).next_multiple_of(4);
        let mut sums = vec![[F4::all(0.0); 2]; wide / 4];
        let (per_bin, cycles) = ((1.0 / self.bin) as f32, (self.band.middle() / LIGHT) as f32);
        let zero = F4::all((lines.bins / 2) as f32);
        let spacing32 = spacing as f32;
        let offsets: Vec<F4> = (0..wide / 4)
            .map(|q| F4::new(std::array::from_fn(|i| ((4 * q + i) as f64 - half) as f32 * spacing32)))
            .collect();

        let shapes: Vec<[f32; 5]> = lines.places.iter().map(|&antenna| self.shape(antenna, center)).collect();
        for y in from[1]..to[1] {
            let up = ((half - (y - from[1]) as f64) * spacing) as f32;
            sums.fill([F4::all(0.0); 2]);
            for (line, &[e, n, ee, en, nn]) in lines.data.chunks_exact(lines.bins).zip(&shapes) {
                let (flat, slope, curve) = (F4::all((n + nn * up) * up), F4::all(e + en * up), F4::all(ee));
                for (sum, &x) in sums.iter_mut().zip(&offsets) {
                    let extra = flat + x * (slope + x * curve);
                    let (whole, t) = (extra * F4::all(per_bin) + zero).split();
                    let [re, im] = between(line, whole, t);
                    let turns = extra * F4::all(cycles);
                    let [cos, sin] = turn(turns - turns.round());
                    sum[0] = sum[0] + (re * cos - im * sin);
                    sum[1] = sum[1] + (re * sin + im * cos);
                }
            }
            let bright = self.brighten([from[0], y], to[0] - from[0]);
            let row = &mut picture[y * columns + from[0]..y * columns + to[0]];
            for (i, (v, by)) in row.iter_mut().zip(bright).enumerate() {
                let [re, im] = sums[i / 4].map(|s| s.array()[i % 4]);
                *v = C32::new(re * by, im * by);
            }
        }
    }

    /// The distance there and back to spots near a tile's center, as a slope and a slight curve.
    fn shape(&self, antenna: Vec3, center: Vec3) -> [f32; 5] {
        let d = sub(center, antenna);
        let r = length(d);
        let (e, n) = (dot(d, self.ground.east) / r, dot(d, self.ground.north) / r);
        [2.0 * e, 2.0 * n, (1.0 - e * e) / r, -2.0 * e * n / r, (1.0 - n * n) / r].map(|v| v as f32)
    }

    /// What to multiply some pixels by, to undo the dimming from each round of merging.
    fn brighten(&self, from: [usize; 2], count: usize) -> impl Iterator<Item = f32> + use<> {
        let mut by = vec![1.0f32; count];
        let middle = (self.path.len() - 1) as f64 / 2.0;
        let cycles = self.band.middle() / LIGHT;
        let [east, north] = self.ground.meters(from[0] as f64, from[1] as f64);
        let slope = |at: Vec3| {
            // How the distance changes with one step east and one north.
            let d = sub(self.ground.origin, at);
            let r = length(d);
            [2.0 * dot(d, self.ground.east) / r, 2.0 * dot(d, self.ground.north) / r]
        };
        for level in &self.levels {
            let half = level.apart as f64 / 2.0;
            let (a, b) = (slope(self.path.at(middle - half)), slope(self.path.at(middle + half)));
            let turns = [(b[0] - a[0]) * cycles, (b[1] - a[1]) * cycles];
            let tile = level.tile;
            let side = (tile as f64 - 1.0) / 2.0;
            let row = (from[1] / tile * tile) as f64 + side;
            for (i, by) in by.iter_mut().enumerate() {
                let column = ((from[0] + i) / tile * tile) as f64 + side;
                let [e, n] = self.ground.meters(column, row);
                let off = [east + i as f64 * self.ground.spacing - e, north - n];
                *by /= dimming(off[0] * turns[0] + off[1] * turns[1]) as f32;
            }
        }
        by.into_iter()
    }
}

/// Reads a line shifted by part of a bin: four neighbors go into each new bin.
fn read(line: &[C32], taps: [C32; 4], out: &mut [C32]) {
    let n = out.len();
    let (a, b, c, d) = (&line[..n], &line[1..n + 1], &line[2..n + 2], &line[3..n + 3]);
    for i in 0..n {
        out[i] = a[i] * taps[0] + b[i] * taps[1] + (c[i] * taps[2] + d[i] * taps[3]);
    }
}

fn blend(line: &[C32], share: f32, into: &mut [C32]) {
    for (o, v) in into.iter_mut().zip(line) {
        o.re += v.re * share;
        o.im += v.im * share;
    }
}

/// Reads a line at four places between its bins.
#[inline(always)]
fn between(line: &[C32], whole: [u32; 4], t: F4) -> [F4; 2] {
    let near = |i: usize| -> &[C32; 4] {
        let k = whole[i] as usize - 1;
        line[k..k + 4].try_into().expect("four bins")
    };
    let n = [near(0), near(1), near(2), near(3)];
    let low = F4::transpose(n.map(|n| F4::new([n[0].re, n[0].im, n[1].re, n[1].im])));
    let high = F4::transpose(n.map(|n| F4::new([n[2].re, n[2].im, n[3].re, n[3].im])));
    let (one, sixth) = (F4::all(1.0), F4::all(1.0 / 6.0));
    let s = one - t;
    let a = s * s * s * sixth;
    let d = t * t * t * sixth;
    let b = (F4::all(4.0) + t * t * (F4::all(3.0) * t - F4::all(6.0))) * sixth;
    let c = one - a - b - d;
    [
        low[0] * a + low[2] * b + (high[0] * c + high[2] * d),
        low[1] * a + low[3] * b + (high[1] * c + high[3] * d),
    ]
}

/// Cosine and sine of up to half a turn either way, good to about six digits.
// Fitted to the whole half turn, so the numbers are close to the well-known ones but not the same.
#[allow(clippy::approx_constant, clippy::excessive_precision)]
#[inline(always)]
fn turn(turns: F4) -> [F4; 2] {
    let z = turns * turns;
    let along = |c: [f32; 6]| c[1..].iter().fold(F4::all(c[0]), |v, &c| v * z + F4::all(c));
    let sin = along([-15.094_643, 42.058_693, -76.705_86, 81.605_25, -41.341_702, 6.283_185_3]);
    let cos = along([7.903_536_4, -26.426_257, 60.244_64, -85.456_82, 64.939_39, -19.739_209]);
    [cos * z + F4::all(1.0), sin * turns]
}

/// How far one picture is from another in decibels, once their overall brightness is matched.
pub fn difference(a: &[C32], reference: &[C32]) -> f64 {
    let (mut re, mut im, mut own, mut total) = (0.0, 0.0, 0.0, 0.0);
    for (a, r) in a.iter().zip(reference) {
        let p = a.conj() * *r;
        re += p.re as f64;
        im += p.im as f64;
        own += a.power() as f64;
        total += r.power() as f64;
    }
    10.0 * ((total - (re * re + im * im) / own).max(total * 1e-12) / total).log10()
}
