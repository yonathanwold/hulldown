//! Finds ships: spots that are brighter than the water around them by more than chance allows.
//!
//! Radar water is noisy, and how noisy changes from place to place, so there's no brightness that
//! means "ship". Instead the water around each spot is measured, how much it varies gives the
//! brightness that it would reach once in many billion pixels, and only what is brighter counts.

use crate::geo::Ground;
use crate::scene::{Mask, Scene};
use std::ops::Range;

/// Something bright on the water.
#[derive(Clone, Debug, PartialEq)]
pub struct Find {
    /// Meters east and north of the middle.
    pub place: [f64; 2],
    pub length: f64,
    pub width: f64,
    /// Which way it lies in degrees from north, 0 to 180. Bow and stern look the same.
    pub axis: f64,
    /// How much brighter than the water its brightest spot is, in decibels.
    pub contrast: f64,
    /// Square meters that are clearly brighter than the water.
    pub area: f64,
    /// Meters to the nearest land.
    pub shore: f64,
    /// Index of the fixed thing it's a part of.
    pub fixed: Option<usize>,
    /// The part of the picture it's in, in pixels.
    pub x: Range<usize>,
    pub y: Range<usize>,
}

impl Find {
    /// Its corners, in meters east and north.
    pub fn corners(&self) -> [[f64; 2]; 4] {
        let (sin, cos) = self.axis.to_radians().sin_cos();
        let (l, w) = (self.length / 2.0, self.width / 2.0);
        [[l, w], [l, -w], [-l, -w], [-l, w]]
            .map(|[a, b]| [self.place[0] + a * sin + b * cos, self.place[1] + a * cos - b * sin])
    }
}

/// Chance decides how many times brighter: standard deviations of a bell curve for something to
/// count at all, and for the pixels next to it to belong to it.
const SURE: f64 = 6.5;
const LIKELY: f64 = 3.5;
/// Wakes and patches of rough water are a few times brighter than the rest, ships far more.
const BRIGHT: f32 = 10.0;
/// Water closer to land than this many meters isn't searched, because maps are about that good.
const SHORE: f64 = 25.0;
/// Meters of water around a spot that it's compared with.
const AROUND: f64 = 400.0;
/// Gaps up to this many meters are bridged.
const GAP: f64 = 7.0;
/// Fast ships drag bright wakes. What seems longer than this many meters is measured again, from
/// only what's within a quarter of its brightest spot or this many times brighter than the water.
const LONG: f64 = 200.0;
const WAKE: f32 = 16.0;

pub fn finds(scene: &Scene, brightness: &[f32]) -> Vec<Find> {
    let Ground { columns, rows, spacing, .. } = scene.ground;
    let shore = Shore::new(&scene.water);
    let mut off = vec![0.0f32; columns * rows];
    for (i, off) in off.iter_mut().enumerate() {
        let [e, n] = scene.ground.meters((i % columns) as f64, (i / columns) as f64);
        *off = shore.at(e, n) as f32;
    }

    // Averages a few pixels, because water varies less then and ships are larger than one.
    let blur = ((3.0 / spacing / 2.0).round() as usize).max(1);
    let smooth: Vec<f32> = {
        let sums = Sums::new(columns, rows, |i| [brightness[i] as f64, 1.0]);
        (0..columns * rows).map(|i| sums.around(i, blur)).map(|[s, n]| (s / n) as f32).collect()
    };

    // The water's average and how much it varies, from everything that isn't clearly brighter.
    let wet = |i: usize| off[i] > SHORE as f32;
    let mut sample: Vec<f32> =
        (0..columns * rows).step_by(37).filter(|&i| wet(i)).map(|i| smooth[i]).collect();
    if sample.len() < 100 {
        return Vec::new();
    }
    let half = sample.len() / 2;
    let typical = *sample.select_nth_unstable_by(half, f32::total_cmp).1;
    let water = Sums::new(columns, rows, |i| {
        let v = smooth[i] as f64;
        if wet(i) && smooth[i] < typical * 4.0 { [1.0, v, v * v] } else { [0.0; 3] }
    });
    let reach = (AROUND / spacing / 2.0) as usize;
    let mut level = vec![[f32::MAX; 3]; columns * rows];
    // Water changes slowly, so one answer does for a few pixels.
    const STEP: usize = 8;
    for y in (0..rows).step_by(STEP) {
        for x in (0..columns).step_by(STEP) {
            let middle = (y + STEP / 2).min(rows - 1) * columns + (x + STEP / 2).min(columns - 1);
            let [n, sum, squares] = water.around(middle, reach);
            if n < 400.0 {
                continue;
            }
            let mean = sum / n;
            let looks = (mean * mean / (squares / n - mean * mean).max(mean * mean / 400.0)).max(0.5);
            let levels =
                [mean, brightest(mean, looks, LIKELY), brightest(mean, looks, SURE)].map(|v| v as f32);
            for row in y..(y + STEP).min(rows) {
                level[row * columns + x..row * columns + (x + STEP).min(columns)].fill(levels);
            }
        }
    }

    let grown: Vec<bool> = (0..columns * rows).map(|i| wet(i) && smooth[i] > level[i][1]).collect();
    let gap = ((GAP / spacing / 2.0).round() as usize).max(1);
    let near = Sums::new(columns, rows, |i| [grown[i] as u8 as f64]);
    let joined: Vec<bool> = (0..columns * rows).map(|i| wet(i) && near.around(i, gap)[0] > 0.5).collect();

    let mut pieces = Vec::new();
    for pixels in regions(&joined, columns) {
        let own: Vec<usize> = pixels.into_iter().filter(|&i| grown[i]).collect();
        let sure = own.iter().filter(|&&i| smooth[i] > level[i][2]).count();
        if sure as f64 * spacing * spacing >= 12.0 {
            pieces.push(Piece::new(&scene.ground, own, |i| smooth[i] / level[i][0]));
        }
    }
    join(&mut pieces, &scene.ground);
    glare(&mut pieces, &scene.ground);
    pieces.iter_mut().filter(|p| p.length > LONG).for_each(|p| p.leave_wake(&scene.ground));

    let mut finds: Vec<Find> = pieces
        .into_iter()
        .filter(|p| p.area >= 20.0 && p.length < 450.0 && p.peak > BRIGHT)
        .map(|p| {
            // Something is part of a bridge or pier if most of its bright spots are on it.
            let ground = &scene.ground;
            let on = |f: &crate::scene::Fixed| {
                let some = p.pixels.iter().step_by(p.pixels.len() / 200 + 1);
                let spots = some.map(|&i| ground.meters((i % columns) as f64, (i / columns) as f64));
                let (mut there, mut all) = (0, 0);
                spots.for_each(|s| (there += (f.distance(s) < f.reach) as usize, all += 1).0);
                there as f64 / all as f64
            };
            let shares: Vec<f64> = scene.fixed.iter().map(on).collect();
            let most = (0..shares.len()).max_by(|&a, &b| shares[a].total_cmp(&shares[b]));
            let fixed = most.filter(|&f| shares[f] > 0.55);
            Find {
                place: p.place,
                length: p.length,
                width: p.width,
                axis: p.axis,
                contrast: 10.0 * (p.peak as f64).log10(),
                area: p.area,
                shore: shore.at(p.place[0], p.place[1]),
                fixed,
                x: p.x,
                y: p.y,
            }
        })
        .collect();
    finds.sort_by(|a, b| b.area.total_cmp(&a.area));
    finds
}

/// The brightness that noise averaging `mean` passes about as rarely as a bell curve passes `z`
/// standard deviations. Averaged radar noise follows a gamma distribution with this many looks.
fn brightest(mean: f64, looks: f64, z: f64) -> f64 {
    let v = 1.0 / (9.0 * looks);
    mean * (1.0 - v + z * v.sqrt()).powi(3)
}

/// Sums over any rectangle of a picture in four steps, however large it is.
struct Sums<const N: usize> {
    columns: usize,
    rows: usize,
    data: Vec<[f64; N]>,
}

impl<const N: usize> Sums<N> {
    fn new(columns: usize, rows: usize, value: impl Fn(usize) -> [f64; N]) -> Self {
        let wide = columns + 1;
        let mut data = vec![[0.0; N]; wide * (rows + 1)];
        for y in 0..rows {
            let mut row = [0.0; N];
            for x in 0..columns {
                let v = value(y * columns + x);
                for k in 0..N {
                    row[k] += v[k];
                    data[(y + 1) * wide + x + 1][k] = data[y * wide + x + 1][k] + row[k];
                }
            }
        }
        Self { columns, rows, data }
    }

    /// The sum over a square that reaches `reach` pixels each way.
    fn around(&self, i: usize, reach: usize) -> [f64; N] {
        let (x, y) = (i % self.columns, i / self.columns);
        let (left, right) = (x.saturating_sub(reach), (x + reach + 1).min(self.columns));
        let (top, bottom) = (y.saturating_sub(reach), (y + reach + 1).min(self.rows));
        let at = |x: usize, y: usize| &self.data[y * (self.columns + 1) + x];
        let (a, b, c, d) = (at(left, top), at(right, top), at(left, bottom), at(right, bottom));
        std::array::from_fn(|k| d[k] - b[k] - c[k] + a[k])
    }
}

/// How far each bit of water is from land.
pub struct Shore<'a> {
    mask: &'a Mask,
    off: Vec<f32>,
}

impl<'a> Shore<'a> {
    pub fn new(mask: &'a Mask) -> Self {
        let (w, h) = (mask.columns, mask.rows);
        let far = 1e6f32;
        let mut off: Vec<f32> = mask.cells.iter().map(|&wet| if wet { far } else { 0.0 }).collect();
        // Two sweeps, each passing on distances from the neighbors already seen.
        let (side, corner) = (mask.spacing as f32, mask.spacing as f32 * std::f32::consts::SQRT_2);
        for i in 0..w * h {
            let (x, y) = (i % w, i / w);
            let mut best = off[i];
            if x > 0 {
                best = best.min(off[i - 1] + side);
            }
            if y > 0 {
                best = best.min(off[i - w] + side);
                if x > 0 {
                    best = best.min(off[i - w - 1] + corner);
                }
                if x + 1 < w {
                    best = best.min(off[i - w + 1] + corner);
                }
            }
            off[i] = best;
        }
        for i in (0..w * h).rev() {
            let (x, y) = (i % w, i / w);
            let mut best = off[i];
            if x + 1 < w {
                best = best.min(off[i + 1] + side);
            }
            if y + 1 < h {
                best = best.min(off[i + w] + side);
                if x + 1 < w {
                    best = best.min(off[i + w + 1] + corner);
                }
                if x > 0 {
                    best = best.min(off[i + w - 1] + corner);
                }
            }
            off[i] = best;
        }
        Self { mask, off }
    }

    /// Meters to land, or very far if nobody said where land is.
    pub fn at(&self, east: f64, north: f64) -> f64 {
        let mask = self.mask;
        if mask.cells.is_empty() {
            return 1e6;
        }
        let x = (east / mask.spacing + (mask.columns as f64 - 1.0) / 2.0)
            .round()
            .clamp(0.0, mask.columns as f64 - 1.0);
        let y = ((mask.rows as f64 - 1.0) / 2.0 - north / mask.spacing)
            .round()
            .clamp(0.0, mask.rows as f64 - 1.0);
        self.off[y as usize * mask.columns + x as usize] as f64
    }
}

/// Splits what is marked into patches that touch.
fn regions(marked: &[bool], columns: usize) -> Vec<Vec<usize>> {
    let mut seen = vec![false; marked.len()];
    let mut all = Vec::new();
    for start in 0..marked.len() {
        if !marked[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        let mut patch = vec![start];
        let mut next = 0;
        while let Some(&i) = patch.get(next) {
            next += 1;
            let x = i % columns;
            let mut visit = |there: bool, j: usize| {
                if there && marked[j] && !seen[j] {
                    seen[j] = true;
                    patch.push(j);
                }
            };
            visit(x > 0, i.wrapping_sub(1));
            visit(x + 1 < columns, i + 1);
            visit(i >= columns, i.wrapping_sub(columns));
            visit(i + columns < marked.len(), i + columns);
        }
        all.push(patch);
    }
    all
}

/// A patch of bright pixels and the box that fits it.
struct Piece {
    pixels: Vec<usize>,
    /// How many times brighter than water each one is.
    values: Vec<f32>,
    place: [f64; 2],
    length: f64,
    width: f64,
    axis: f64,
    area: f64,
    peak: f32,
    x: Range<usize>,
    y: Range<usize>,
}

impl Piece {
    fn new(ground: &Ground, pixels: Vec<usize>, value: impl Fn(usize) -> f32) -> Self {
        let values = pixels.iter().map(|&i| value(i)).collect();
        Self::fit(ground, pixels, values)
    }

    fn leave_wake(&mut self, ground: &Ground) {
        let least = WAKE.min(self.peak / 4.0);
        let bright = self.pixels.iter().zip(&self.values).filter(|(_, v)| **v > least);
        let (pixels, values) = bright.map(|(&i, &v)| (i, v)).unzip();
        *self = Self::fit(ground, pixels, values);
    }

    fn fit(ground: &Ground, pixels: Vec<usize>, values: Vec<f32>) -> Self {
        let columns = ground.columns;
        let peak = values.iter().copied().fold(0.0f32, f32::max);
        // Ghosts of a very bright spot are faint next to it, so they don't count toward the size.
        let floor = (peak * 1e-3).max(1.0);
        let spots: Vec<([f64; 2], f64)> = pixels
            .iter()
            .zip(&values)
            .filter(|(_, v)| **v > floor)
            .map(|(&i, &v)| {
                (ground.meters((i % columns) as f64, (i / columns) as f64), (v as f64).ln().max(0.05))
            })
            .collect();
        let total: f64 = spots.iter().map(|s| s.1).sum();
        let mean = |k: usize| spots.iter().map(|s| s.0[k] * s.1).sum::<f64>() / total;
        let middle = [mean(0), mean(1)];
        let [mut ee, mut en, mut nn] = [0.0; 3];
        for ([e, n], w) in &spots {
            let (e, n) = (e - middle[0], n - middle[1]);
            ee += w * e * e;
            en += w * e * n;
            nn += w * n * n;
        }
        // The direction in which it's longest.
        let axis = (0.5 * (2.0 * en).atan2(nn - ee)).to_degrees().rem_euclid(180.0);
        let (sin, cos) = axis.to_radians().sin_cos();
        let extent = |along: [f64; 2]| {
            let mut at: Vec<(f64, f64)> = spots
                .iter()
                .map(|([e, n], w)| ((e - middle[0]) * along[0] + (n - middle[1]) * along[1], *w))
                .collect();
            at.sort_by(|a, b| a.0.total_cmp(&b.0));
            // Leave out the last hundredth at both ends, which is mostly glare.
            let reach = |share: f64| {
                let mut sum = 0.0;
                at.iter().find(|(_, w)| (sum += w, sum).1 >= share * total).map_or(0.0, |v| v.0)
            };
            (reach(0.01), reach(0.99))
        };
        let (long, wide) = (extent([sin, cos]), extent([cos, -sin]));
        let (a, b) = ((long.0 + long.1) / 2.0, (wide.0 + wide.1) / 2.0);
        let of = |f: fn(usize, usize) -> usize| {
            let range = |v: &mut dyn Iterator<Item = usize>| {
                v.fold((usize::MAX, 0), |(a, b), v| (a.min(v), b.max(v + 1)))
            };
            let (a, b) = range(&mut pixels.iter().map(|&i| f(i, columns)));
            a..b
        };
        Self {
            place: [middle[0] + a * sin + b * cos, middle[1] + a * cos - b * sin],
            length: long.1 - long.0 + ground.spacing,
            width: wide.1 - wide.0 + ground.spacing,
            axis,
            area: spots.len() as f64 * ground.spacing * ground.spacing,
            peak,
            x: of(|i, w| i % w),
            y: of(|i, w| i / w),
            pixels,
            values,
        }
    }
}

/// Long ships often show up as a bright bridge and a few hatches with nothing between. Joins
/// pieces that lie in line and close by, as long as the whole isn't wider than a ship would be.
fn join(pieces: &mut Vec<Piece>, ground: &Ground) {
    const CLOSE: f64 = 45.0;
    pieces.sort_by(|a, b| b.area.total_cmp(&a.area));
    let mut i = 0;
    while i < pieces.len() {
        let mut j = i + 1;
        let mut grew = false;
        while j < pieces.len() {
            let reach = CLOSE / ground.spacing;
            let apart = |a: &Range<usize>, b: &Range<usize>| {
                (a.start as f64 - b.end as f64).max(b.start as f64 - a.end as f64).max(0.0)
            };
            let (a, b) = (&pieces[i], &pieces[j]);
            if apart(&a.x, &b.x).hypot(apart(&a.y, &b.y)) < reach && a.length > 30.0 {
                let pixels = [&a.pixels[..], &b.pixels[..]].concat();
                let values = [&a.values[..], &b.values[..]].concat();
                let both = Piece::fit(ground, pixels, values);
                let slim = both.width < a.width.max(b.width) * 1.15 + 3.0 && both.width < both.length / 3.0;
                let full = a.length + b.length > both.length * 0.6;
                if slim && full && both.length < 420.0 {
                    pieces[i] = both;
                    pieces.remove(j);
                    grew = true;
                    continue;
                }
            }
            j += 1;
        }
        if !grew {
            i += 1;
        }
    }
}

/// Drops faint patches right next to something hundreds of times brighter. They're usually its
/// glare, or echoes that bounced twice, and can't be told from a ship.
fn glare(pieces: &mut Vec<Piece>, ground: &Ground) {
    const NEAR: f64 = 50.0;
    let boxes: Vec<_> = pieces.iter().map(|p| (p.x.clone(), p.y.clone(), p.peak)).collect();
    let apart = |a: &Range<usize>, b: &Range<usize>| {
        (a.start as f64 - b.end as f64).max(b.start as f64 - a.end as f64).max(0.0) * ground.spacing
    };
    pieces.retain(|p| {
        !boxes
            .iter()
            .any(|(x, y, peak)| *peak > p.peak * 100.0 && apart(x, &p.x).hypot(apart(y, &p.y)) < NEAR)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::Place;

    #[test]
    fn a_wake_does_not_count_toward_a_ships_length() {
        let ground = Ground::new(Place { latitude: 40.0, longitude: -74.0, height: 0.0 }, 400, 60, 1.0);
        // A ship of 40 by 12 m, 300 times brighter than the water, and 260 m of wake behind it.
        let bright = |i: usize| match (i % 400, i / 400) {
            (50..90, 24..36) => 300.0,
            (90..350, 20..40) => 6.0,
            _ => 1.0,
        };
        let pixels = (0..400 * 60).filter(|&i| bright(i) > 2.0).collect();
        let mut piece = Piece::new(&ground, pixels, bright);
        assert!(piece.length > 250.0);
        piece.leave_wake(&ground);
        assert!((piece.length - 40.0).abs() < 3.0 && (piece.width - 12.0).abs() < 2.0);
        assert!((piece.place[0] - (69.5 - 199.5)).abs() < 1.0, "{:?}", piece.place);
    }
}
