//! Tells moving ships from still ones by watching them during the pass.
//!
//! A pass takes a few seconds. Cut into short looks, it's a little film in which anything still
//! stays put and a ship under way slides along the satellite's path. All looks are compared with
//! all others at once: for each speed, how well do they line up if the ship slid that fast?

use crate::C32;
use crate::detect::Find;
use crate::echoes::sharpness;
use crate::fft::Fft;
use crate::geo::Ground;
use crate::predict::{View, slide};
use crate::scene::Scene;
use crate::stack::Stack;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// Meters a second that its drawing slides along the satellite's path, and how far off that
    /// may be.
    pub slide: f64,
    pub doubt: f64,
    /// The part of the ship's own motion that this shows, and the direction of that part. Motion
    /// at a right angle to it stays hidden.
    pub speed: f64,
    pub way: [f64; 2],
}

impl Motion {
    pub fn sure(&self) -> bool {
        self.slide.abs() > 3.0 * self.doubt && self.speed.abs() > 0.7
    }

    /// Whether the pass was long enough to tell at all.
    pub fn useful(&self) -> bool {
        self.doubt < 0.8
    }
}

/// Pieces that the pass is cut into.
pub const LOOKS: usize = 8;
/// Meters a second that are tried, and the steps between.
const FASTEST: f64 = 16.0;
const STEP: f64 = 0.05;

/// The slices in each look.
pub fn looks(slices: usize) -> Vec<Range<usize>> {
    let count = slices.min(LOOKS);
    (0..count).map(|k| k * slices / count..(k + 1) * slices / count).collect()
}

/// Square crops around a find, one for each look, and where they start.
pub fn film(stack: &Stack, ground: &Ground, find: &Find, together: usize, size: usize) -> Vec<Vec<f32>> {
    let [x, y] = ground.pixel(find.place[0], find.place[1]);
    let start =
        |at: f64, most: usize| (at - size as f64 / 2.0).round().clamp(0.0, (most - size) as f64) as usize;
    let (x, y) = (start(x, stack.columns), start(y, stack.rows));
    looks(stack.slices.len())
        .into_iter()
        .map(|look| stack.brightness(look, together, x..x + size, y..y + size))
        .collect()
}

pub fn motion(scene: &Scene, stack: &Stack, find: &Find, together: usize) -> Option<Motion> {
    let ground = &scene.ground;
    let view = View::new(ground, &scene.path);
    let looks = looks(stack.slices.len());
    let long = find.length.max(find.width) / ground.spacing + 60.0 / ground.spacing;
    let size = (long as usize).next_power_of_two().clamp(64, 256);
    if looks.len() < 4 || size > stack.columns.min(stack.rows) {
        return None;
    }
    let count = scene.path.len() as f64 / stack.slices.len() as f64;
    let times: Vec<f64> =
        looks.iter().map(|r| scene.path.time((r.start + r.end) as f64 / 2.0 * count - 0.5)).collect();

    // Each look as waves, with everything but the ship faded out.
    let fft = Fft::new(size);
    let [x, y] = ground.pixel(find.place[0], find.place[1]);
    let corner = |at: f64, most: usize| (at - size as f64 / 2.0).round().clamp(0.0, (most - size) as f64);
    let (left, top) = (corner(x, stack.columns), corner(y, stack.rows));
    let (sin, cos) = find.axis.to_radians().sin_cos();
    let mask: Vec<f32> = (0..size * size)
        .map(|i| {
            let [e, n] = ground.meters(left + (i % size) as f64, top + (i / size) as f64);
            let (e, n) = (e - find.place[0], n - find.place[1]);
            let beyond = |at: f64, half: f64| ((at.abs() - half - 8.0) / 10.0).clamp(0.0, 1.0);
            let off =
                beyond(e * sin + n * cos, find.length / 2.0).max(beyond(e * cos - n * sin, find.width / 2.0));
            (0.5 + 0.5 * (off * std::f64::consts::PI).cos()) as f32
        })
        .collect();
    let waves: Vec<Vec<C32>> = film(stack, ground, find, together, size)
        .into_iter()
        .map(|look| {
            let strength: Vec<f32> = look.iter().map(|v| v.sqrt()).collect();
            // A single glint shouldn't decide everything.
            let mut sorted: Vec<f32> =
                strength.iter().zip(&mask).filter(|(_, m)| **m > 0.5).map(|(v, _)| *v).collect();
            sorted.sort_by(f32::total_cmp);
            let (cap, floor) = (sorted[sorted.len() * 995 / 1000], sorted[sorted.len() / 4]);
            let mut wave: Vec<C32> = strength
                .iter()
                .zip(&mask)
                .map(|(v, m)| C32::new((v.min(cap) - floor).max(0.0) * m, 0.0))
                .collect();
            square(&fft, &mut wave, size, false);
            let power: f32 = wave.iter().map(|v| v.power()).sum::<f32>() / (size * size) as f32;
            wave.iter_mut().for_each(|v| *v = v.scale(1.0 / power.sqrt().max(1e-9)));
            wave
        })
        .collect();

    // How well each two looks agree when one is shifted.
    let mut pairs = Vec::new();
    for a in 0..waves.len() {
        for b in a + 1..waves.len() {
            let mut both: Vec<C32> = waves[a].iter().zip(&waves[b]).map(|(a, b)| a.conj() * *b).collect();
            square(&fft, &mut both, size, true);
            pairs.push((a, b, both.iter().map(|v| v.re).collect::<Vec<f32>>()));
        }
    }
    let way = [view.along[0] / ground.spacing, -view.along[1] / ground.spacing];
    let steps = (FASTEST / STEP) as i32;
    let agree = |(a, b, map): &(usize, usize, Vec<f32>), speed: f64| {
        let shift = speed * (times[*b] - times[*a]);
        if (shift / ground.spacing).abs() > size as f64 / 2.0 - 2.0 {
            return 0.0;
        }
        peek(map, size, shift * way[0], shift * way[1]) as f64 * (times[*b] - times[*a])
    };
    let scores: Vec<Vec<f64>> =
        pairs.iter().map(|p| (-steps..=steps).map(|i| agree(p, i as f64 * STEP)).collect()).collect();
    let best = |without: Option<usize>| {
        let mut sum = vec![0.0; scores[0].len()];
        for ((a, b, _), score) in pairs.iter().zip(&scores) {
            if without != Some(*a) && without != Some(*b) {
                sum.iter_mut().zip(score).for_each(|(s, v)| *s += v);
            }
        }
        let top = (1..sum.len() - 1).max_by(|&i, &j| sum[i].total_cmp(&sum[j])).expect("many speeds");
        let (p, q, r) = (sum[top - 1], sum[top], sum[top + 1]);
        let bend = p - 2.0 * q + r;
        let part = if bend < 0.0 { 0.5 * (p - r) / bend } else { 0.0 };
        (top as f64 + part - steps as f64) * STEP
    };
    let slid = best(None);
    if slid.abs() > FASTEST - 0.5 {
        return None;
    }
    // Leaving out each look in turn shows how much the answer hangs on any one of them.
    let n = waves.len() as f64;
    let without: Vec<f64> = (0..waves.len()).map(|k| best(Some(k))).collect();
    let mean = without.iter().sum::<f64>() / n;
    let spread = ((n - 1.0) / n * without.iter().map(|v| (v - mean).powi(2)).sum::<f64>()).sqrt();
    // Over the whole pass, nothing is known better than about a third of a pixel, or a tenth of the
    // finest detail that a single look can show along the path.
    let last = (scene.path.len() - 1) as f64;
    let finest = sharpness(ground, &scene.path, &scene.band, 0.0..last)[1] * looks.len() as f64;
    let least = 0.1 + 0.1 * finest.max(3.0 * ground.spacing.max(1.0)) / (times[times.len() - 1] - times[0]);

    let part = |motion: [f64; 2]| {
        let v = slide(ground, &scene.path, find.place, motion);
        v[0] * view.along[0] + v[1] * view.along[1]
    };
    let gives = [part([1.0, 0.0]), part([0.0, 1.0])];
    let size = gives[0].hypot(gives[1]);
    Some(Motion {
        slide: slid,
        doubt: spread.max(least),
        speed: slid / size,
        way: [gives[0] / size, gives[1] / size],
    })
}

/// Transforms a square picture, first the rows and then the columns.
fn square(fft: &Fft, data: &mut [C32], size: usize, back: bool) {
    let mut line = vec![C32::ZERO; size];
    let run = |line: &mut [C32]| if back { fft.inverse(line) } else { fft.forward(line) };
    data.chunks_exact_mut(size).for_each(run);
    for x in 0..size {
        for y in 0..size {
            line[y] = data[y * size + x];
        }
        run(&mut line);
        for y in 0..size {
            data[y * size + x] = line[y];
        }
    }
    if back {
        let by = 1.0 / (size * size) as f32;
        data.iter_mut().for_each(|v| *v = v.scale(by));
    }
}

/// Reads a wrapped-around map between its pixels.
fn peek(map: &[f32], size: usize, x: f64, y: f64) -> f32 {
    let (left, top) = (x.floor(), y.floor());
    let (u, v) = ((x - left) as f32, (y - top) as f32);
    let wrap = |i: f64| (i as isize).rem_euclid(size as isize) as usize;
    let at = |dx: f64, dy: f64| map[wrap(top + dy) * size + wrap(left + dx)];
    (at(0.0, 0.0) * (1.0 - u) + at(1.0, 0.0) * u) * (1.0 - v)
        + (at(0.0, 1.0) * (1.0 - u) + at(1.0, 1.0) * u) * v
}
