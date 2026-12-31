//! Decides which broadcast belongs to which ship in the picture.
//!
//! For every broadcast, the physics says where that ship should have been drawn. How far a ship in
//! the picture is from there, how long it is, which way it lies and how it slides during the pass
//! each make a match more or less likely. Then all of them are weighed against each other, since
//! a broadcast can only belong to one ship and a ship can only send one.

use crate::detect::Find;
use crate::motion::Motion;
use crate::predict::{View, bearing, drawn, heading, slide};
use crate::scene::{Scene, Vessel};

const KNOT: f64 = 0.514_444;

/// Where a ship was at the time of the pass, worked out from what it broadcast.
#[derive(Clone, Debug, PartialEq)]
pub struct Fix {
    /// Meters east and north, and meters a second.
    pub place: [f64; 2],
    pub motion: [f64; 2],
    /// Which way it points in degrees, if it said so or moves fast enough to tell.
    pub heading: Option<f64>,
    /// Seconds from the pass to the nearest broadcast, before it if negative.
    pub gap: f64,
    /// Meters that the place may be off because of that.
    pub spread: f64,
    /// Where the picture should show it, and how fast it should slide.
    pub drawn: [f64; 2],
    pub slide: [f64; 2],
}

/// Broadcasts further from the pass than this many seconds say nothing about it.
const STALE: f64 = 1800.0;

impl Fix {
    pub fn new(scene: &Scene, vessel: &Vessel) -> Option<Self> {
        let middle = (scene.path.len() - 1) as f64 / 2.0;
        let time = scene.began + scene.path.time(middle) - scene.path.times[0];
        let after = vessel.reports.partition_point(|r| r.time < time);
        let (before, after) = (after.checked_sub(1).map(|i| &vessel.reports[i]), vessel.reports.get(after));
        let near = match (before, after) {
            (Some(a), Some(b)) => {
                if time - a.time <= b.time - time {
                    a
                } else {
                    b
                }
            }
            (a, b) => a.or(b)?,
        };
        let gap = near.time - time;
        if gap.abs() > STALE {
            return None;
        }
        let speed = if near.knots.is_finite() && near.knots < 100.0 { near.knots as f64 * KNOT } else { 0.0 };
        let course = if near.course.is_finite() && near.course < 360.0 { near.course as f64 } else { 0.0 };
        let motion = heading(course).map(|v| v * if speed < 0.25 { 0.0 } else { speed });
        let at = |r: &crate::scene::Report| scene.ground.locate(r.latitude, r.longitude);
        let here = at(near);
        let mut place = [here[0] - motion[0] * gap, here[1] - motion[1] * gap];
        let moving = speed >= 0.25;
        // Ships at anchor swing, and moving ones turn and change speed.
        let mut spread = gap.abs() * if moving { 0.3 + 0.12 * speed } else { 0.02 };
        if let (Some(a), Some(b)) = (before, after)
            && b.time - a.time < 900.0
        {
            // Between two broadcasts, the straight line between them does better than going on
            // from either one.
            let share = (time - a.time) / (b.time - a.time);
            let (from, to) = (at(a), at(b));
            place = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * share);
            spread =
                (b.time - a.time) * share * (1.0 - share) * if moving { 0.4 + 0.1 * speed } else { 0.02 };
        }
        let says = (near.heading.is_finite() && near.heading < 360.0).then_some(near.heading as f64);
        Some(Self {
            place,
            motion,
            heading: says.or((speed > 1.0).then_some(course)),
            gap,
            spread: spread.min(2000.0),
            drawn: drawn(&scene.ground, &scene.path, middle, place, motion),
            slide: slide(&scene.ground, &scene.path, place, motion),
        })
    }

    /// Meters a second.
    pub fn speed(&self) -> f64 {
        bearing(self.motion).0
    }
}

/// Why a match is likely or not. Above one speaks for it, below one against it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clues {
    /// Meters from where it should have been drawn, and how many are normal.
    pub off: f64,
    pub normal: f64,
    pub place: f64,
    pub length: f64,
    pub axis: f64,
    pub motion: f64,
}

/// Things on the water that send nothing, for each square kilometer, as a starting guess.
const SILENT: f64 = 1.0;

/// Meters a second that a small boat's speed changes during a pass, because of waves.
const ROCKING: f64 = 0.4;

fn bell(z: f64) -> f64 {
    (-z * z / 2.0).exp()
}

/// Compares one ship in the picture with one broadcast.
pub fn clues(
    view: &View,
    seconds: f64,
    find: &Find,
    motion: Option<&Motion>,
    vessel: &Vessel,
    fix: &Fix,
) -> Clues {
    let long = vessel.length as f64;
    let speed = fix.speed();
    // Errors that go every way, along the ship, and along the satellite's path. The receiver can
    // be anywhere on the ship, and a small error in speed moves the drawing a long way.
    let every = 12.0f64.powi(2) + fix.spread.powi(2) + (vessel.width as f64 / 2.0).powi(2);
    let ship = if long > 0.0 { 0.3 * long } else { 15.0 };
    let doubt = if speed > 0.25 { 0.2 + 0.08 * speed } else { 0.05 };
    let throw = view.throw() * doubt * view.elevation.to_radians().cos();
    let mut s = [every, 0.0, every];
    let mut stretch = |way: [f64; 2], by: f64| {
        s[0] += (way[0] * by).powi(2);
        s[1] += way[0] * way[1] * by * by;
        s[2] += (way[1] * by).powi(2);
    };
    match fix.heading {
        Some(degrees) => stretch(heading(degrees), ship),
        None => {
            stretch([1.0, 0.0], ship);
            stretch([0.0, 1.0], ship);
        }
    }
    stretch(view.along, throw);
    let size = s[0] * s[2] - s[1] * s[1];
    let d = [find.place[0] - fix.drawn[0], find.place[1] - fix.drawn[1]];
    let far = (d[0] * d[0] * s[2] - 2.0 * d[0] * d[1] * s[1] + d[1] * d[1] * s[0]) / size;
    let off = d[0].hypot(d[1]);
    // A little is kept for surprises, such as a ship that turned or a wrong clock.
    let density = (0.99 * bell(far.sqrt()) + 0.01 * bell(far.sqrt() / 3.0) / 9.0)
        / (std::f64::consts::TAU * size.sqrt());

    // The other clues are held against how common such ships are among those that send nothing.
    let slid = bearing(fix.slide).0 * seconds;
    let length = if long > 4.0 {
        let wide = if long < 30.0 { 0.55 } else { 0.32 };
        // Small boats rock in the waves, which smears them into streaks along the satellite's path.
        let [e, n] = heading(find.axis);
        let streak = (e * view.along[0] + n * view.along[1]).abs().powi(8);
        let rock = if long < 30.0 { ROCKING * view.throw() * seconds.min(1.0) * streak } else { 0.0 };
        let (least, most) = (long + 0.8 * slid, long + 0.8 * slid + rock);
        let z = (find.length / find.length.clamp(least, most)).ln() / wide;
        let wide = wide + (most / least).ln() / 2.5;
        // Tugs are often tied to a barge that is much longer and sends nothing itself.
        let tows = matches!(vessel.kind, 31 | 32 | 52) && z > 0.0;
        (1.8 * bell(z) * 0.32 / wide).max(if tows { 0.4 } else { 0.01 })
    } else {
        1.0
    };
    let axis = match fix.heading {
        Some(degrees) if find.length > 30.0 && find.length > 2.0 * find.width && slid < find.length / 2.0 => {
            let off = (find.axis - degrees + 90.0).rem_euclid(180.0) - 90.0;
            (3.0 * bell(off / 12.0)).max(0.05)
        }
        _ => 1.0,
    };
    let motion = match motion {
        Some(m) if m.useful() => {
            let expected = fix.slide[0] * view.along[0] + fix.slide[1] * view.along[1];
            let wide = (m.doubt.powi(2) + 0.35f64.powi(2) + (0.25 * speed).powi(2)).sqrt();
            let fits = |at: f64, wide: f64| bell((m.slide - at) / wide) / wide;
            // Six in ten things on the water lie still, and the others move at any speed.
            (0.01 + fits(expected, wide)) / (0.01 + 0.6 * fits(0.0, wide.min(0.5)) + 0.4 * fits(0.0, 5.0))
        }
        _ => 1.0,
    };
    Clues { off, normal: size.sqrt().sqrt(), place: density * 1e6 / SILENT, length, axis, motion }
}

impl Clues {
    pub fn total(&self) -> f64 {
        self.place * self.length * self.axis * self.motion
    }
}

/// How likely each match is, given that all of them have to fit together.
#[derive(Clone, Debug, Default)]
pub struct Odds {
    /// For each find, the chance that it's each of the vessels.
    pub matches: Vec<Vec<f64>>,
    /// For each find, the chance that none of them is it.
    pub silent: Vec<f64>,
}

/// Weighs all matches against each other by passing messages between finds and vessels until
/// they settle, the method of Williams and Lau (2014). `clues[f][v]` compares find f and vessel
/// v, and `seen[v]` is the chance that the picture shows that vessel at all.
pub fn weigh(clues: &[Vec<f64>], seen: &[f64]) -> Odds {
    let (finds, vessels) = (clues.len(), seen.len());
    let ratio = |f: usize, v: usize| (clues[f][v] * seen[v] / (1.0 - seen[v])).min(1e12);
    let mut to_vessel = vec![vec![1.0f64; vessels]; finds];
    let mut to_find = vec![vec![0.0f64; vessels]; finds];
    for _ in 0..200 {
        let mut change = 0.0f64;
        for v in 0..vessels {
            let sum: f64 = (0..finds).map(|f| ratio(f, v) * to_vessel[f][v]).sum();
            for f in 0..finds {
                to_find[f][v] = ratio(f, v) / (1.0 + (sum - ratio(f, v) * to_vessel[f][v]).max(0.0));
            }
        }
        for f in 0..finds {
            let sum: f64 = to_find[f].iter().sum();
            for v in 0..vessels {
                let new = 1.0 / (1.0 + (sum - to_find[f][v]).max(0.0));
                change = change.max((new - to_vessel[f][v]).abs());
                to_vessel[f][v] = new;
            }
        }
        if change < 1e-9 {
            break;
        }
    }
    let matches: Vec<Vec<f64>> = to_find
        .iter()
        .map(|row| {
            let sum: f64 = 1.0 + row.iter().sum::<f64>();
            row.iter().map(|m| m / sum).collect()
        })
        .collect();
    let silent = matches.iter().map(|row| 1.0 - row.iter().sum::<f64>()).collect();
    Odds { matches, silent }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broadcast_belongs_to_one_ship_only() {
        // Both finds fit the first vessel, but only the second find fits the other one.
        let odds = weigh(&[vec![50.0, 0.0], vec![60.0, 400.0]], &[0.9, 0.9]);
        assert!(odds.matches[0][0] > 0.95);
        assert!(odds.matches[1][1] > 0.95);
    }

    #[test]
    fn nothing_nearby_means_silent() {
        let odds = weigh(&[vec![1e-6]], &[0.9]);
        assert!(odds.silent[0] > 0.99);
        assert_eq!(weigh(&[vec![]], &[]).silent, [1.0]);
    }

    #[test]
    fn matches_a_count_of_every_combination() {
        // Two finds and two vessels: seven ways to pair them up, few enough to add up by hand.
        let c = [[3.0, 1.0], [0.5, 2.0]];
        let seen = [0.5, 0.5];
        let ways = [1.0, c[0][0], c[0][1], c[1][0], c[1][1], c[0][0] * c[1][1], c[0][1] * c[1][0]];
        let total: f64 = ways.iter().sum();
        let right = (c[0][0] + c[0][0] * c[1][1]) / total;
        let odds = weigh(&[c[0].to_vec(), c[1].to_vec()], &seen);
        assert!((odds.matches[0][0] - right).abs() < 0.05, "{} instead of {right}", odds.matches[0][0]);
    }
}
