//! Where radar draws a ship that moves.
//!
//! A radar only measures how far away something is and how fast that changes. The picture assumes
//! that everything stands still, so a ship that moves is drawn wherever something still would
//! have had the same distance and the same change of distance. That can be hundreds of meters
//! from where it was.

use crate::echoes::Path;
use crate::geo::{Ground, Vec3, dot, length, scale, sub};

/// Distance from the antenna, and how fast it grows.
fn range(at: Vec3, motion: Vec3, antenna: Vec3, flight: Vec3) -> [f64; 2] {
    let d = sub(at, antenna);
    let r = length(d);
    [r, dot(d, sub(motion, flight)) / r]
}

/// Meters east and north where something is drawn, from its real place and motion at a pulse.
pub fn drawn(ground: &Ground, path: &Path, pulse: f64, place: [f64; 2], motion: [f64; 2]) -> [f64; 2] {
    let (antenna, flight) = (path.at(pulse), path.velocity(pulse));
    let moving: Vec3 = std::array::from_fn(|i| ground.east[i] * motion[0] + ground.north[i] * motion[1]);
    let still = [0.0; 3];
    let target = range(ground.at(place[0], place[1]), moving, antenna, flight);
    let mut spot = place;
    for _ in 0..8 {
        let look = |e: f64, n: f64| range(ground.at(e, n), still, antenna, flight);
        let now = look(spot[0], spot[1]);
        let (east, north) = (look(spot[0] + 1.0, spot[1]), look(spot[0], spot[1] + 1.0));
        let [a, b, c, d] = [east[0] - now[0], north[0] - now[0], east[1] - now[1], north[1] - now[1]];
        let off = [target[0] - now[0], target[1] - now[1]];
        let size = a * d - b * c;
        spot[0] += (off[0] * d - off[1] * b) / size;
        spot[1] += (off[1] * a - off[0] * c) / size;
    }
    spot
}

/// Meters a second that the drawing of a ship slides across the picture during the pass.
pub fn slide(ground: &Ground, path: &Path, place: [f64; 2], motion: [f64; 2]) -> [f64; 2] {
    let last = (path.len() - 1) as f64;
    let middle = path.time(last / 2.0);
    let at = |pulse: f64| {
        let t = path.time(pulse) - middle;
        drawn(ground, path, pulse, [place[0] + motion[0] * t, place[1] + motion[1] * t], motion)
    };
    let (a, b) = (last * 0.2, last * 0.8);
    let (first, second, apart) = (at(a), at(b), path.time(b) - path.time(a));
    [(second[0] - first[0]) / apart, (second[1] - first[1]) / apart]
}

/// The satellite as seen from the ground, in directions east and north along the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Toward the satellite.
    pub toward: [f64; 2],
    /// The way it flies.
    pub along: [f64; 2],
    /// Degrees above the horizon.
    pub elevation: f64,
    /// Kilometers away, and meters a second.
    pub distance: f64,
    pub speed: f64,
}

impl View {
    pub fn new(ground: &Ground, path: &Path) -> Self {
        let middle = (path.len() - 1) as f64 / 2.0;
        let d = sub(path.at(middle), ground.origin);
        let away = length(d);
        let flight = path.velocity(middle);
        let flat = |v: Vec3| {
            let (e, n) = (dot(v, ground.east), dot(v, ground.north));
            [e / e.hypot(n), n / e.hypot(n)]
        };
        Self {
            toward: flat(d),
            along: flat(flight),
            elevation: (dot(d, ground.up()) / away).asin().to_degrees(),
            distance: away / 1000.0,
            speed: length(flight),
        }
    }

    /// Meters that the drawing moves for each meter a second that a ship comes closer.
    pub fn throw(&self) -> f64 {
        self.distance * 1000.0 / self.speed
    }
}

/// How high above the water something has to be to be drawn a meter closer to the satellite.
pub fn lean(view: &View) -> f64 {
    1.0 / view.elevation.to_radians().tan()
}

/// Turns a vector into a length and a direction in degrees from north.
pub fn bearing([east, north]: [f64; 2]) -> (f64, f64) {
    (east.hypot(north), east.atan2(north).to_degrees().rem_euclid(360.0))
}

pub fn heading(degrees: f64) -> [f64; 2] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [sin, cos]
}

/// A place in three dimensions moved some meters up, for things that stand tall.
pub fn raised(ground: &Ground, place: [f64; 2], up: f64) -> Vec3 {
    crate::geo::add(ground.at(place[0], place[1]), scale(ground.up(), up))
}
