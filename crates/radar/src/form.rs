//! Forms the picture.
//!
//! For every spot on the ground, work out how far each pulse went to get there and back,
//! pick that distance out of its echo, and add them all up. Echoes from something real line up
//! and grow; everything else cancels. That is backprojection.
//!
//! [`exact`] does precisely that, in double precision, and takes forever.

use crate::C32;
use crate::echoes::{Band, Echoes, LIGHT, Path};
use crate::geo::{Ground, Vec3, distance};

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
