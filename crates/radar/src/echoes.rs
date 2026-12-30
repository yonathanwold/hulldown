//! What the satellite recorded: where it was at each pulse, and what came back.

use crate::C32;
use crate::geo::{Ground, Vec3, add, distance, scale, sub};

pub const LIGHT: f64 = 299_792_458.0;

/// Where the antenna was at each pulse, halfway between sending and hearing it.
#[derive(Clone, Debug, Default)]
pub struct Path {
    /// Seconds since the recording began.
    pub times: Vec<f64>,
    pub places: Vec<Vec3>,
}

impl Path {
    pub fn len(&self) -> usize {
        self.places.len()
    }

    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    /// The place at a pulse that need not be a whole number, or even in the recording: the
    /// curve through the three nearest pulses goes on a little past either end.
    pub fn at(&self, pulse: f64) -> Vec3 {
        let (i, [a, b, c]) = weights(pulse, self.len());
        add(scale(self.places[i - 1], a), add(scale(self.places[i], b), scale(self.places[i + 1], c)))
    }

    pub fn time(&self, pulse: f64) -> f64 {
        let (i, [a, b, c]) = weights(pulse, self.len());
        self.times[i - 1] * a + self.times[i] * b + self.times[i + 1] * c
    }

    /// Meters a second.
    pub fn velocity(&self, pulse: f64) -> Vec3 {
        let reach = (self.len() as f64 / 20.0).max(1.0);
        let apart = self.time(pulse + reach) - self.time(pulse - reach);
        scale(sub(self.at(pulse + reach), self.at(pulse - reach)), 1.0 / apart)
    }
}

fn weights(pulse: f64, count: usize) -> (usize, [f64; 3]) {
    let i = (pulse.round().max(1.0) as usize).min(count - 2);
    let x = pulse - i as f64;
    (i, [x * (x - 1.0) / 2.0, 1.0 - x * x, x * (x + 1.0) / 2.0])
}

/// The frequencies in each echo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    /// Hertz of the first sample, and between samples.
    pub first: f64,
    pub step: f64,
    pub samples: usize,
}

impl Band {
    pub fn middle(&self) -> f64 {
        self.first + (self.samples / 2) as f64 * self.step
    }

    pub fn width(&self) -> f64 {
        self.step * self.samples as f64
    }

    /// Meters of path, there and back, after which an echo repeats itself.
    pub fn repeats(&self) -> f64 {
        LIGHT / self.step
    }
}

/// Some pulses in a row. An echo from the middle of the ground has a phase of zero in every
/// sample, which is what "compensated" means in compensated phase history.
#[derive(Clone, Debug)]
pub struct Echoes {
    /// The first pulse, counted along the path.
    pub start: usize,
    pub band: Band,
    /// One pulse after another.
    pub data: Vec<C32>,
}

impl Echoes {
    pub fn pulses(&self) -> usize {
        self.data.len() / self.band.samples
    }
}

/// How sharp a picture is in meters: toward the satellite along the ground, and along its path.
pub fn sharpness(ground: &Ground, path: &Path, band: &Band, pulses: std::ops::Range<f64>) -> [f64; 2] {
    let toward = |pulse: f64| {
        let d = sub(path.at(pulse), ground.origin);
        scale(d, 1.0 / crate::geo::length(d))
    };
    let middle = toward((pulses.start + pulses.end) / 2.0);
    let flat = 1.0 - crate::geo::dot(middle, ground.up()).powi(2);
    let turn = distance(toward(pulses.start), toward(pulses.end));
    [LIGHT / (2.0 * band.width()) / flat.sqrt(), LIGHT / band.middle() / (2.0 * turn)]
}
