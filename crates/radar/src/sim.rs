//! Makes echoes from points we place ourselves, so that the right answer is known.

use crate::C32;
use crate::echoes::{Band, Echoes, LIGHT, Path};
use crate::geo::{Ground, Vec3, add, distance, dot, scale};

/// Something that reflects, and how fast it moves.
#[derive(Clone, Copy, Debug)]
pub struct Point {
    /// Meters east, north and up from the middle of the ground at the middle of the pass.
    pub place: [f64; 3],
    /// Meters a second east and north.
    pub motion: [f64; 2],
    pub strength: f32,
    /// Its own phase, in turns.
    pub phase: f64,
}

impl Point {
    pub fn still(east: f64, north: f64, strength: f32) -> Self {
        Self { place: [east, north, 0.0], motion: [0.0; 2], strength, phase: 0.0 }
    }
}

/// A satellite flying straight past, `away` meters to one side and `height` up.
pub struct Flyby {
    pub height: f64,
    pub away: f64,
    pub speed: f64,
    /// Which way it flies, in degrees from north. It looks to its right.
    pub heading: f64,
    pub pulses: usize,
    /// Seconds between pulses.
    pub apart: f64,
}

impl Flyby {
    pub fn path(&self, ground: &Ground) -> Path {
        let (sin, cos) = self.heading.to_radians().sin_cos();
        let mut path = Path::default();
        for i in 0..self.pulses {
            let time = i as f64 * self.apart;
            let along = (i as f64 - (self.pulses - 1) as f64 / 2.0) * self.apart * self.speed;
            let (east, north) = (along * sin - self.away * cos, along * cos + self.away * sin);
            path.places.push(add(ground.at(east, north), scale(ground.up(), self.height)));
            path.times.push(time);
        }
        path
    }
}

/// The echoes of some points in one stretch of pulses.
pub fn echoes(
    ground: &Ground,
    path: &Path,
    band: Band,
    pulses: std::ops::Range<usize>,
    points: &[Point],
) -> Echoes {
    let middle = path.time((path.len() - 1) as f64 / 2.0);
    let mut data = vec![C32::ZERO; pulses.len() * band.samples];
    for (row, pulse) in data.chunks_exact_mut(band.samples).zip(pulses.clone()) {
        let (antenna, time) = (path.places[pulse], path.times[pulse] - middle);
        let home = distance(antenna, ground.origin);
        for point in points {
            let [east, north, up] = point.place;
            let at = ground.at(east + point.motion[0] * time, north + point.motion[1] * time);
            let there: Vec3 = add(at, scale(ground.up(), up));
            let delay = 2.0 * (distance(antenna, there) - home) / LIGHT;
            // Turning a little further for every sample is much faster than a sine each time, and
            // doing eight at once faster still.
            let step = C32::turn(-8.0 * band.step * delay);
            for (block, samples) in row.chunks_mut(1024).enumerate() {
                let phase =
                    |k: usize| point.phase - (band.first + (block * 1024 + k) as f64 * band.step) * delay;
                let first: [C32; 8] = std::array::from_fn(|k| C32::turn(phase(k)).scale(point.strength));
                let (mut re, mut im) = (first.map(|v| v.re), first.map(|v| v.im));
                let (whole, rest) = samples.as_chunks_mut::<8>();
                for eight in whole {
                    for i in 0..8 {
                        eight[i].re += re[i];
                        eight[i].im += im[i];
                    }
                    for i in 0..8 {
                        (re[i], im[i]) =
                            (re[i] * step.re - im[i] * step.im, re[i] * step.im + im[i] * step.re);
                    }
                }
                for (i, sample) in rest.iter_mut().enumerate() {
                    *sample += C32::new(re[i], im[i]);
                }
            }
        }
    }
    Echoes { start: pulses.start, band, data }
}

/// Repeatable random numbers, so that every run makes the same echoes.
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    /// Between 0 and 1.
    pub fn draw(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Spread like a bell curve, one wide on average.
    pub fn normal(&mut self) -> f64 {
        (-2.0 * (1.0 - self.draw()).ln()).sqrt() * (self.draw() * std::f64::consts::TAU).cos()
    }

    /// Adds noise that averages `level` in each of the two parts of every sample.
    pub fn hiss(&mut self, data: &mut [C32], level: f64) {
        for v in data {
            *v += C32::new((self.normal() * level) as f32, (self.normal() * level) as f32);
        }
    }
}

/// How a radar draws a flat patch of `points` is judged by this: the direction toward it.
pub fn toward(ground: &Ground, path: &Path) -> [f64; 2] {
    let place = path.at(path.len() as f64 / 2.0);
    let d = crate::geo::sub(place, ground.origin);
    let (e, n) = (dot(d, ground.east), dot(d, ground.north));
    let size = e.hypot(n);
    [e / size, n / size]
}
