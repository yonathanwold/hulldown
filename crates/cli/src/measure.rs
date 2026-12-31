//! Counts how often the finder is right, on harbors where the right answer is known.

use radar::cphd::Result;
use radar::form::Former;
use radar::judge::{Verdict, judge};
use radar::practice::{Setup, Ship, fleet, scene};
use radar::predict::{View, drawn, slide};
use radar::scene::Scene;
use radar::sim::Random;
use radar::stack::{Stack, shrink};
use std::fmt::Write;

/// The harbor that comes with the app.
pub fn practice() -> Vec<u8> {
    let ship = |name: &str, place, length, width, heading, speed, broadcasts| Ship {
        name: name.into(),
        place,
        length,
        width,
        heading,
        speed,
        broadcasts,
    };
    let ships = [
        ship("Practice Anchor", [-420.0, 380.0], 190.0, 31.0, 20.0, 0.0, true),
        ship("Practice Bulk", [260.0, 470.0], 225.0, 32.0, 14.0, 0.0, true),
        ship("Silent", [560.0, 40.0], 140.0, 22.0, 25.0, 0.0, false),
        ship("Practice Coaster", [-60.0, 40.0], 88.0, 13.0, 235.0, 5.2, true),
        ship("Silent", [180.0, -330.0], 62.0, 11.0, 300.0, 4.1, false),
        ship("Practice Tug", [-480.0, -160.0], 32.0, 10.0, 80.0, 3.4, true),
        ship("Silent", [-250.0, -520.0], 35.0, 9.0, 150.0, 0.0, false),
        ship("Practice Tanker", [430.0, -520.0], 170.0, 27.0, 350.0, 0.0, true),
    ];
    let setup =
        Setup { size: 1024, spacing: 1.5, seconds: 4.0, width: 200e6, slices: 16, bits: 4, strength: 30.0 };
    scene("Practice harbor", &ships, setup, 7)
}

#[derive(Default)]
struct Tally {
    ships: usize,
    found: usize,
    /// By length: under 30, 30 to 100, and over 100 meters.
    by_length: [[usize; 2]; 3],
    /// By how bright the harbor's ships are, from the faintest third to the brightest.
    by_strength: [[usize; 2]; 3],
    false_finds: usize,
    area: f64,
    /// Ships found that broadcast, and what was said of them.
    talking: [usize; 3],
    wrong_name: usize,
    /// The same for silent ones.
    silent: [usize; 3],
    /// Ships found that got the right answer: their own name, or no broadcast if they send none.
    right: usize,
    /// The same if each ship simply gets the nearest broadcast within some distance.
    nearest: [usize; NEAR.len()],
    /// Of the ships that broadcast and are under way: how many were found, how many of those got
    /// the right answer, and how many got it by the simple way.
    under_way: usize,
    right_under_way: usize,
    nearest_under_way: [usize; NEAR.len()],
    /// The likeliest broadcast of each ship by its chance: how many, the sum of the chances, and how many were right.
    chances: [(usize, f64, usize); 3],
    /// Moving ships whose motion could show, how many were called moving, and the same for still ones.
    moving: [usize; 2],
    still: [usize; 2],
    speed_errors: Vec<f64>,
    length_errors: Vec<f64>,
}

/// Distances in meters to try for the simple way of matching, which gets to keep the best one.
const NEAR: [f64; 8] = [25.0, 50.0, 75.0, 100.0, 150.0, 200.0, 300.0, 500.0];

pub fn measure(count: &str, to: Option<&String>) -> Result<()> {
    let count: u64 = count.parse().map_err(|_| "Say how many harbors to make up, such as 100.")?;
    let mut t = Tally::default();
    for seed in 1..=count {
        one(seed, &mut t);
    }
    let median = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(0.0)
    };
    let mut out = String::new();
    let mut line = |name: &str, value: String| _ = writeln!(out, "  \"{name}\": {value},");
    line("harbors", count.to_string());
    line("ships", t.ships.to_string());
    line("found", t.found.to_string());
    for (name, [all, found]) in ["under30", "from30to100", "over100"].iter().zip(t.by_length) {
        line(name, format!("[{found}, {all}]"));
    }
    for (name, [all, found]) in ["faint", "medium", "bright"].iter().zip(t.by_strength) {
        line(name, format!("[{found}, {all}]"));
    }
    line("falseFinds", t.false_finds.to_string());
    line("squareKilometers", format!("{:.0}", t.area));
    line("broadcasting", format!("{:?}", t.talking));
    line("wrongName", t.wrong_name.to_string());
    line("silent", format!("{:?}", t.silent));
    line("right", format!("[{}, {}]", t.right, t.found));
    let best = (0..NEAR.len()).max_by_key(|&i| t.nearest[i]).unwrap_or(0);
    line("nearest", format!("[{}, {}]", t.nearest[best], t.found));
    line("rightUnderWay", format!("[{}, {}]", t.right_under_way, t.under_way));
    line("nearestUnderWay", format!("[{}, {}]", t.nearest_under_way[best], t.under_way));
    line("nearestWithin", format!("{:.0}", NEAR[best]));
    for (name, (count, sum, right)) in ["sure", "likely", "unsure"].iter().zip(t.chances) {
        line(name, format!("[{right}, {count}, {:.3}]", sum / count.max(1) as f64));
    }
    line("moving", format!("[{}, {}]", t.moving[1], t.moving[0]));
    line("still", format!("[{}, {}]", t.still[1], t.still[0]));
    line("speedError", format!("{:.2}", median(&mut t.speed_errors)));
    line("lengthError", format!("{:.1}", median(&mut t.length_errors)));
    let text = format!("{{\n{}\n}}\n", out.trim_end().trim_end_matches(','));
    print!("{text}");
    to.map_or(Ok(()), |to| std::fs::write(to, text).map_err(|e| e.to_string()))
}

fn one(seed: u64, t: &mut Tally) {
    let mut random = Random::new(seed * 7919);
    let ships = fleet(&mut random, 7, 512.0);
    // Ships in the real scenes are 20 to 40 dB brighter than the water. Here some are fainter.
    let strength = 3.0 * 15.0f64.powf(random.draw());
    let setup = Setup {
        size: 512,
        spacing: 2.0,
        seconds: 3.0,
        width: 150e6,
        slices: 16,
        bits: 4,
        strength: strength as f32,
    };
    let bytes = scene("", &ships, setup, seed);
    let scene = Scene::read(&bytes).expect("a scene just made");
    let former = Former::new(&scene.path, &scene.ground, scene.band);
    let mut stack = Stack::new(scene.ground.columns, scene.ground.rows, scene.slices());
    let formed: Vec<_> = std::thread::scope(|scope| {
        let form = |block: usize| {
            let (scene, bytes, former) = (&scene, &bytes, &former);
            scope.spawn(move || {
                let part = &scene.blocks[block];
                let echoes = scene.echoes(block, &bytes[part.bytes.clone()]).expect("whole");
                (part.pulses.start, shrink(&former.form(&echoes), scene.gain))
            })
        };
        let threads: Vec<_> = (1..scene.blocks.len()).map(form).collect();
        threads.into_iter().map(|t| t.join().expect("a worker failed")).collect()
    });
    for (start, slice) in formed {
        stack.slices[(start * scene.slices()).div_ceil(scene.path.len())] = slice;
    }
    let judgment = judge(&scene, &stack, 0.5);
    let view = View::new(&scene.ground, &scene.path);
    let middle = (scene.path.len() - 1) as f64 / 2.0;
    let found: Vec<[f64; 2]> = judgment.sightings.iter().map(|s| s.find.place).collect();
    let places: Vec<[f64; 2]> = ships
        .iter()
        .map(|ship| drawn(&scene.ground, &scene.path, middle, ship.place, ship.motion()))
        .collect();
    // One find for each ship at most, and one ship for each find. A second find on the same ship is a false one.
    let own = one_to_one(&places, &found, |i| ships[i].length / 3.0 + 20.0);
    let inside = |at: [f64; 2]| at[0].abs() <= 480.0 && at[1].abs() <= 480.0;
    t.area += 1.024 * 1.024;
    t.false_finds += (0..found.len())
        .filter(|i| !own.contains(&Some(*i)))
        // What a ship drawn across the edge of the picture leaves inside counts neither way.
        .filter(|i| !ships.iter().zip(&places).any(|(s, &at)| !inside(at) && far(found[*i], at) < s.length))
        .count();

    let fixes: Vec<[f64; 2]> = judgment.known.iter().map(|k| k.fix.place).collect();
    let nearest = NEAR.map(|within| one_to_one(&found, &fixes, |_| within));
    let name = |known: usize| scene.vessels[judgment.known[known].vessel].name.as_str();

    for ((ship, &at), own) in ships.iter().zip(&places).zip(own) {
        if !inside(at) {
            continue;
        }
        let long = (ship.length >= 30.0) as usize + (ship.length >= 100.0) as usize;
        let bright = ((strength / 3.0).ln() / 15.0f64.ln() * 3.0).min(2.0) as usize;
        t.ships += 1;
        t.by_length[long][0] += 1;
        t.by_strength[bright][0] += 1;
        let Some(i) = own else { continue };
        let s = &judgment.sightings[i];
        t.found += 1;
        t.by_length[long][1] += 1;
        t.by_strength[bright][1] += 1;
        let said = match s.verdict {
            Verdict::Broadcasting => 0,
            Verdict::Unclear => 1,
            _ => 2,
        };
        let truth = ship.broadcasts.then_some(ship.name.as_str());
        let named = s.matches.first().map(|m| scene.vessels[m.0].name.as_str());
        if ship.broadcasts {
            t.talking[said] += 1;
            t.wrong_name += (said == 0 && named != truth) as usize;
        } else {
            t.silent[said] += 1;
        }
        let right = if ship.broadcasts { said == 0 && named == truth } else { said == 2 };
        let under_way = ship.broadcasts && ship.speed > 0.0;
        t.right += right as usize;
        t.under_way += under_way as usize;
        t.right_under_way += (under_way && right) as usize;
        for (k, picks) in nearest.iter().enumerate() {
            let right = picks[i].map(name) == truth;
            t.nearest[k] += right as usize;
            t.nearest_under_way[k] += (under_way && right) as usize;
        }
        if let Some(&(_, chance, _)) = s.matches.first().filter(|m| m.1 > 0.01) {
            let bin = &mut t.chances[if chance > 0.99 {
                0
            } else if chance > 0.8 {
                1
            } else {
                2
            }];
            *bin = (bin.0 + 1, bin.1 + chance, bin.2 + (named == truth) as usize);
        }
        if ship.speed == 0.0 {
            t.length_errors.push((s.find.length / ship.length - 1.0).abs() * 100.0);
        }
        let expected = slide(&scene.ground, &scene.path, ship.place, ship.motion());
        let expected = expected[0] * view.along[0] + expected[1] * view.along[1];
        if let Some(m) = s.motion.filter(|m| m.useful()) {
            if ship.speed == 0.0 {
                t.still[0] += 1;
                t.still[1] += !m.sure() as usize;
            } else if expected.abs() > 2.0 {
                t.moving[0] += 1;
                t.moving[1] += m.sure() as usize;
                t.speed_errors.push((m.slide - expected).abs());
            }
        }
    }
}

fn far(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Pairs things up, closest first, so that nothing is used twice. `within` says how far each may reach.
fn one_to_one(from: &[[f64; 2]], to: &[[f64; 2]], within: impl Fn(usize) -> f64) -> Vec<Option<usize>> {
    let mut pairs: Vec<(f64, usize, usize)> = (0..from.len())
        .flat_map(|i| (0..to.len()).map(move |j| (i, j)))
        .map(|(i, j)| (far(from[i], to[j]), i, j))
        .filter(|&(off, i, _)| off < within(i))
        .collect();
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut own = vec![None; from.len()];
    let mut taken = vec![false; to.len()];
    for (_, i, j) in pairs {
        if own[i].is_none() && !taken[j] {
            own[i] = Some(j);
            taken[j] = true;
        }
    }
    own
}
