//! Makes up harbors with ships whose places and speeds are known, to practice on and to measure
//! how often the finder is right.

use crate::echoes::{Band, Path};
use crate::geo::{Ground, Place};
use crate::pack::{Packed, squeeze};
use crate::scene::{Mask, Report, Scene, Vessel};
use crate::sim::{Flyby, Point, Random, echoes};

/// A made-up ship at the middle of the pass.
#[derive(Clone, Debug)]
pub struct Ship {
    pub name: String,
    pub place: [f64; 2],
    pub length: f64,
    pub width: f64,
    /// Degrees from north, and meters a second that way.
    pub heading: f64,
    pub speed: f64,
    pub broadcasts: bool,
}

impl Ship {
    pub fn motion(&self) -> [f64; 2] {
        crate::predict::heading(self.heading).map(|v| v * self.speed)
    }

    /// What reflects: the side of the hull, a bright block near the stern, and odds and ends
    /// on deck.
    fn points(&self, random: &mut Random, strength: f32) -> Vec<Point> {
        let (l, w) = (self.length, self.width);
        let (sin, cos) = self.heading.to_radians().sin_cos();
        let mut points = Vec::new();
        let mut add = |along: f64, across: f64, up: f64, share: f64, random: &mut Random| {
            // Glints differ a lot in strength, like they do on real ships.
            let glint = (-(1.0 - random.draw()).ln()).sqrt() * share;
            points.push(Point {
                place: [
                    self.place[0] + along * sin + across * cos,
                    self.place[1] + along * cos - across * sin,
                    up,
                ],
                motion: self.motion(),
                strength: strength * glint as f32,
                phase: random.draw(),
            });
        };
        let count = (l * 0.8) as usize + 8;
        for i in 0..count {
            let t = (i as f64 + random.draw()) / count as f64 - 0.5;
            let narrow = if t > 0.38 { (0.5 - t) / 0.12 } else { 1.0 };
            let side = if i % 2 == 0 { 0.5 } else { -0.5 };
            add(t * l, side * w * narrow, 0.0, 0.8, random);
            add(t * l, (random.draw() - 0.5) * w * narrow, w * 0.1, 0.5, random);
        }
        for _ in 0..count / 3 {
            add((-0.42 + 0.1 * random.draw()) * l, (random.draw() - 0.5) * w * 0.8, w * 0.3, 1.6, random);
        }
        points
    }
}

/// How a made-up pass goes.
#[derive(Clone, Copy, Debug)]
pub struct Setup {
    pub size: usize,
    pub spacing: f64,
    pub seconds: f64,
    /// Hertz.
    pub width: f64,
    pub slices: usize,
    pub bits: u8,
    /// How much stronger a ship's glints are than the noise in one pixel, about.
    pub strength: f32,
}

/// Puts ships into a scene as if a satellite had recorded them, and gives the finished file.
pub fn scene(name: &str, ships: &[Ship], setup: Setup, seed: u64) -> Vec<u8> {
    let mut random = Random::new(seed);
    let center = Place { latitude: 36.0, longitude: -74.0, height: -38.0 };
    let ground = Ground::new(center, setup.size, setup.size, setup.spacing);
    let flyby = Flyby { height: 520e3, away: 600e3, speed: 7000.0, heading: 192.0, pulses: 0, apart: 0.0 };
    // Enough pulses and samples that nothing in the picture is drawn twice.
    let across = 2.2 * ground.reach();
    let middle = 9.8e9;
    let turn = flyby.speed * setup.seconds / flyby.height.hypot(flyby.away);
    let sharp = crate::echoes::LIGHT / middle / 2.0 / turn;
    let pulses = (across / sharp) as usize;
    let samples = (2.0 * across * setup.width / crate::echoes::LIGHT) as usize;
    let step = setup.width / samples as f64;
    let band = Band { first: middle - (samples / 2) as f64 * step, step, samples };
    let path: Path = Flyby { pulses, apart: setup.seconds / pulses as f64, ..flyby }.path(&ground);

    let looks = ((pulses * samples) as f32).sqrt();
    let points: Vec<Point> =
        ships.iter().flat_map(|s| s.points(&mut random, setup.strength / looks)).collect();
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get());
    let part = pulses.div_ceil(workers);
    let mut data: Vec<_> = std::thread::scope(|scope| {
        let (ground, path, points) = (&ground, &path, &points);
        let run = |k: usize| {
            scope.spawn(move || {
                echoes(ground, path, band, k * part..((k + 1) * part).min(pulses), points).data
            })
        };
        let threads: Vec<_> = (0..workers).map(run).collect();
        threads.into_iter().flat_map(|t| t.join().expect("a worker failed")).collect()
    });
    random.hiss(&mut data, std::f64::consts::FRAC_1_SQRT_2);
    let packed: Vec<Packed> = data.chunks_exact(samples).map(|pulse| squeeze(pulse, setup.bits)).collect();

    let began = 1_772_000_000.0;
    let half = path.time((pulses - 1) as f64 / 2.0);
    let vessels = ships
        .iter()
        .enumerate()
        .filter(|(_, s)| s.broadcasts)
        .map(|(i, s)| {
            // The receiver is somewhere toward the stern, and the reports come every minute or so.
            let along = -(0.1 + 0.25 * random.draw()) * s.length;
            let sent = random.draw() * 60.0;
            let (sin, cos) = s.heading.to_radians().sin_cos();
            let reports = (-8..8)
                .map(|k| {
                    let time = sent + 70.0 * k as f64 + random.draw() * 10.0;
                    let away = |k: usize, way: f64| s.place[k] + along * way + s.motion()[k] * time;
                    let place = ground
                        .place(away(0, sin) + 3.0 * random.normal(), away(1, cos) + 3.0 * random.normal());
                    Report {
                        time: began + half + time,
                        latitude: place.latitude,
                        longitude: place.longitude,
                        knots: ((s.speed / 0.514_444 + 0.1 * random.normal()).max(0.0) * 10.0).round() as f32
                            / 10.0,
                        course: if s.speed > 0.2 {
                            (s.heading + 2.0 * random.normal()).rem_euclid(360.0) as f32
                        } else {
                            f32::NAN
                        },
                        heading: s.heading.round() as f32 % 360.0,
                    }
                })
                .collect();
            Vessel {
                id: 999_000_001 + i as u32,
                name: s.name.clone(),
                kind: 70,
                length: s.length as f32,
                width: s.width as f32,
                reports,
            }
        })
        .collect();
    let mut scene = Scene {
        name: name.into(),
        source: "Simulated".into(),
        began,
        path,
        band,
        ground,
        bits: setup.bits,
        scales: Vec::new(),
        gain: 1.0,
        water: Mask::default(),
        fixed: Vec::new(),
        vessels,
        blocks: Vec::new(),
    };
    let mut bytes = scene.write(setup.slices, &packed);
    scene.level(&mut bytes).expect("the scene was just made");
    bytes
}

/// Ships at random that don't touch, some moving and some silent.
pub fn fleet(random: &mut Random, count: usize, reach: f64) -> Vec<Ship> {
    let mut ships: Vec<Ship> = Vec::new();
    let mut tries = 0;
    while ships.len() < count && tries < 1000 {
        tries += 1;
        let length = 15.0 * (20.0f64).powf(random.draw());
        let inside = reach - length / 2.0 - 60.0;
        let place = [0, 1].map(|_| (2.0 * random.draw() - 1.0) * inside);
        let speed = if random.draw() < 0.5 { 0.0 } else { 1.0 + 7.0 * random.draw() };
        let ship = Ship {
            name: format!("Ship {}", ships.len() + 1),
            place,
            length,
            width: length / (4.5 + 2.0 * random.draw()),
            heading: 360.0 * random.draw(),
            speed,
            broadcasts: random.draw() < 0.6,
        };
        let far = |s: &Ship| {
            (s.place[0] - place[0]).hypot(s.place[1] - place[1]) > (s.length + length) / 2.0 + 80.0
        };
        if ships.iter().all(far) {
            ships.push(ship);
        }
    }
    ships
}
