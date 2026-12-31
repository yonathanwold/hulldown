//! A made-up harbor all the way from echoes to verdicts, and scenes that are broken.

use radar::form::Former;
use radar::half::full;
use radar::judge::judge;
use radar::practice::{Setup, Ship, scene};
use radar::scene::Scene;
use radar::sim::Random;
use radar::stack::{Stack, shrink};

fn harbor() -> Vec<u8> {
    let ship = |name: &str, place, length, heading, speed, broadcasts| Ship {
        name: name.into(),
        place,
        length,
        width: length / 6.0,
        heading,
        speed,
        broadcasts,
    };
    let ships = [
        ship("Still", [-120.0, 90.0], 110.0, 20.0, 0.0, true),
        ship("Silent", [110.0, 60.0], 80.0, 110.0, 0.0, false),
        ship("Moving", [40.0, -20.0], 60.0, 200.0, 2.5, true),
    ];
    let setup =
        Setup { size: 256, spacing: 2.0, seconds: 3.0, width: 120e6, slices: 8, bits: 5, strength: 25.0 };
    scene("Harbor", &ships, setup, 3)
}

fn formed(bytes: &[u8]) -> (Scene, Stack) {
    let scene = Scene::read(bytes).unwrap();
    let mut stack = Stack::new(scene.ground.columns, scene.ground.rows, scene.slices());
    let former = Former::new(&scene.path, &scene.ground, scene.band);
    for (i, block) in scene.blocks.iter().enumerate().skip(1) {
        let slice = (block.pulses.start * scene.slices()).div_ceil(scene.path.len());
        stack.slices[slice] =
            shrink(&former.form(&scene.echoes(i, &bytes[block.bytes.clone()]).unwrap()), scene.gain);
    }
    (scene, stack)
}

#[test]
fn every_ship_gets_the_right_verdict() {
    let bytes = harbor();
    let (scene, stack) = formed(&bytes);
    let judgment = judge(&scene, &stack, 0.5);
    let said: Vec<String> = judgment
        .sightings
        .iter()
        .map(|s| format!("{:?} {}", s.verdict, s.matches.first().map_or("", |m| &scene.vessels[m.0].name)))
        .collect();
    assert_eq!(said.len(), 3, "{said:?}");
    let count = |start: &str| said.iter().filter(|s| s.starts_with(start)).count();
    assert_eq!(
        (count("Broadcasting Still"), count("Broadcasting Moving"), count("Silent")),
        (1, 1, 1),
        "{said:?}"
    );
    let moving =
        judgment.sightings.iter().filter(|s| s.motion.is_some_and(|m| m.useful() && m.sure())).count();
    assert_eq!(moving, 1);
}

#[test]
fn damaged_scenes_are_turned_down_and_never_crash() {
    let good = harbor();
    let length = Scene::length(&good).unwrap();
    let mut random = Random::new(11);
    let mut pick = |n: usize| (random.draw() * n as f64) as usize;
    assert!(Scene::read(b"").is_err());
    assert!(Scene::read(&[7; 100]).is_err());
    for round in 0..300 {
        assert!(Scene::read(&good[..pick(length - 1)]).is_err());
        let mut bad = good.clone();
        for _ in 0..1 + pick(6) {
            bad[pick(if round % 2 == 0 { 200 } else { length })] = pick(256) as u8;
        }
        // What still makes sense has to be readable, whatever it shows.
        let Ok(scene) = Scene::read(&bad) else { continue };
        for (i, block) in scene.blocks.iter().enumerate().take(2) {
            let bytes = bad.get(block.bytes.clone()).unwrap_or(&[]);
            _ = scene.echoes(i, bytes);
        }
    }
}

#[test]
fn half_numbers_survive_the_trip() {
    assert_eq!(full(shrink(&[radar::C32::new(0.5, -2.0)], 1.0)[0][1]), -2.0);
}
