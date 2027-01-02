//! How close the fast picture of a block of a scene is to the exact one, and how much faster:
//! check scene.hull block
use radar::form::{Former, exact};
use radar::scene::Scene;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bytes = std::fs::read(&args[1]).unwrap();
    let scene = Scene::read(&bytes).unwrap();
    let block: usize = args[2].parse().unwrap();
    let echoes = scene.echoes(block, &bytes[scene.blocks[block].bytes.clone()]).unwrap();
    let former = Former::new(&scene.path, &scene.ground, echoes.band);
    println!("{} pulses of {} samples", echoes.pulses(), echoes.band.samples);
    // Once to warm up, and then on a single core, like the exact sum below.
    former.form(&echoes);
    let began = Instant::now();
    let picture = former.form(&echoes);
    let fast = began.elapsed().as_secs_f64();
    // Pixels all over, half of them bright.
    let mut picked: Vec<usize> = (0..200).map(|i| (i * 7_919_333) % picture.len()).collect();
    let mut bright: Vec<usize> = (0..picture.len()).step_by(37).collect();
    bright.sort_by(|a, b| picture[*b].power().total_cmp(&picture[*a].power()));
    picked.extend(bright.iter().take(200));
    let columns = scene.ground.columns;
    let spots: Vec<[f64; 2]> =
        picked.iter().map(|i| scene.ground.meters((i % columns) as f64, (i / columns) as f64)).collect();
    let truth = std::thread::scope(|scope| {
        let parts: Vec<_> = spots
            .chunks(100)
            .map(|s| scope.spawn(|| exact(&echoes, &scene.path, &scene.ground, s)))
            .collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect::<Vec<_>>()
    });
    let began = Instant::now();
    exact(&echoes, &scene.path, &scene.ground, &spots[..20]);
    let slow = began.elapsed().as_secs_f64() / 20.0 * picture.len() as f64;
    println!("{fast:.2} s, {:.0} times faster than the exact sum at {:.1} hours", slow / fast, slow / 3600.0);
    for (name, range) in [("anywhere", 0..200), ("bright", 200..400)] {
        let (mut off, mut all) = (0.0, 0.0);
        for i in range {
            let (a, b) = (picture[picked[i]], truth[i]);
            off += ((a.re - b.re).powi(2) + (a.im - b.im).powi(2)) as f64;
            all += b.power() as f64;
        }
        println!("{name}: {:.1} dB", 10.0 * (off / all).log10());
    }
}
