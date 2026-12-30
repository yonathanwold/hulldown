//! Checks the fast way of forming a picture against the exact one, on echoes from known points.

use radar::echoes::{Band, Path, sharpness};
use radar::form::{Former, difference, exact};
use radar::geo::{Ground, Place};
use radar::sim::{Flyby, Point, Random, echoes};

const HARBOR: Place = Place { latitude: 39.22, longitude: -76.52, height: -30.0 };

fn pass(ground: &Ground, pulses: usize) -> Path {
    // As far apart as the Key Bridge recording's pulses after packing.
    Flyby { height: 520e3, away: 600e3, speed: 6850.0, heading: 10.0, pulses, apart: 1e-3 }.path(ground)
}

#[test]
fn the_fast_picture_matches_the_exact_one() {
    let ground = Ground::new(HARBOR, 768, 768, 1.0);
    let path = pass(&ground, 900);
    let band = Band { first: 9.5e9, step: 158e3, samples: 1200 };
    let mut random = Random::new(3);
    let points: Vec<Point> = (0..160)
        .map(|_| Point {
            place: [(random.draw() - 0.5) * 760.0, (random.draw() - 0.5) * 760.0, 0.0],
            motion: [0.0; 2],
            strength: random.draw() as f32,
            phase: random.draw(),
        })
        .collect();
    let all = echoes(&ground, &path, band, 0..900, &points);
    let picture = Former::new(&path, &ground, band).form(&all);
    let mut spots = Vec::new();
    let mut fast = Vec::new();
    for i in 0..300 {
        // Half of them on the points themselves, where the picture is bright.
        let [x, y] = if i % 2 == 0 {
            ground.pixel(points[i / 2].place[0], points[i / 2].place[1])
        } else {
            [random.draw() * 767.0, random.draw() * 767.0]
        };
        let (x, y) = (x.round().clamp(0.0, 767.0) as usize, y.round().clamp(0.0, 767.0) as usize);
        spots.push(ground.meters(x as f64, y as f64));
        fast.push(picture[y * 768 + x]);
    }
    let error = difference(&fast, &exact(&all, &path, &ground, &spots));
    println!("{error:.1} dB");
    assert!(error < -38.0, "{error:.1} dB");
}

#[test]
fn slices_add_up_to_the_whole() {
    let ground = Ground::new(HARBOR, 192, 192, 1.0);
    let path = pass(&ground, 600);
    let band = Band { first: 9.5e9, step: 600e3, samples: 320 };
    let points = [Point::still(20.0, -33.0, 1.0), Point::still(-71.0, 60.0, 0.5)];
    let former = Former::new(&path, &ground, band);
    let whole = former.form(&echoes(&ground, &path, band, 0..600, &points));
    let mut sum = vec![radar::C32::ZERO; whole.len()];
    for part in [0..150, 150..311, 311..600] {
        for (s, v) in sum.iter_mut().zip(former.form(&echoes(&ground, &path, band, part, &points))) {
            *s += v;
        }
    }
    let error = difference(&sum, &whole);
    println!("{error:.1} dB");
    assert!(error < -45.0, "{error:.1} dB");
}

#[test]
fn a_point_is_where_it_was_put_and_as_sharp_as_theory_says() {
    // Fine pixels, to see the shape of a single point.
    let ground = Ground::new(HARBOR, 192, 192, 0.1);
    let path = pass(&ground, 2000);
    let band = Band { first: 9.5e9, step: 2e6, samples: 100 };
    let [east, north] = [2.3, -1.7];
    let all = echoes(&ground, &path, band, 0..2000, &[Point::still(east, north, 1.0)]);
    let picture = Former::new(&path, &ground, band).form(&all);
    let (at, peak) =
        picture.iter().map(|v| v.power()).enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    let [e, n] = ground.meters((at % 192) as f64, (at / 192) as f64);
    assert!((e - east).hypot(n - north) < 0.11, "found at {e:.2}, {n:.2}");

    // The area above half the peak, against an ellipse of the widths theory gives. A taper
    // widens one of them, by 1.30 / 0.886.
    let area = picture.iter().filter(|v| v.power() > peak / 2.0).count() as f64 * 0.01;
    let [toward, along] = sharpness(&ground, &path, &band, 0.0..1999.0);
    let expected = std::f64::consts::PI / 4.0 * (toward * 1.30) * (along * 0.886);
    assert!((area / expected - 1.0).abs() < 0.12, "{area:.3} against {expected:.3}");
}
