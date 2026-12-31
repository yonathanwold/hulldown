//! Hulldown from a terminal: packs recordings into scenes and forms pictures.

mod image;
mod measure;

use radar::C32;
use radar::cphd::{HEAD, Layout, Recording, Result};
use radar::form::{Former, difference};
use radar::geo::{Ground, Place};
use radar::inputs;
use radar::judge::{Fate, Verdict, judge};
use radar::pack::Packer;
use radar::scene::{Mask, Scene};
use radar::sea;
use radar::stack::{Stack, shrink};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::time::Instant;

const HELP: &str = "\
hulldown pack recording.cphd scene.hull --center LAT,LON --size WIDTHxHEIGHT [options]
    --spacing 1      meters between pixels
    --slices 16      pieces of the pass that are formed on their own
    --finest 0.5     meters of detail to keep toward the satellite
    --bits 8         bits for each number, 3 to 8
    --name TEXT      what to call it
    --source TEXT    whose echoes they are
    --water FILE     where water is, from tools/water.py
    --fixed FILE     piers, bridges and so on, from tools/fixed.py
    --ships FILE     ship broadcasts, from tools/ships.py
hulldown form scene.hull picture.png [--from 0 --to 16]
hulldown find scene.hull
    lists the ships in a scene and the broadcasts that match them
hulldown score scene.hull
    counts how many of the ships on AIS were found, as JSON
hulldown practice scene.hull
    makes up a harbor with ships whose places are known
hulldown measure 100 [results.json]
    makes up that many small harbors and counts how often the finder is right";

/// The finest picture that the program forms, in meters.
const FINEST: f64 = 0.5;

/// Ships faster than this count as under way, in meters a second.
const UNDER_WAY: f64 = 0.5;

fn main() {
    let mut words = std::env::args().skip(1);
    let command = words.next().unwrap_or_default();
    let (mut files, mut options) = (Vec::new(), HashMap::new());
    while let Some(word) = words.next() {
        match word.strip_prefix("--") {
            Some(name) => _ = options.insert(name.to_owned(), words.next().unwrap_or_default()),
            None => files.push(word),
        }
    }
    let result = match (command.as_str(), &files[..]) {
        ("pack", [from, to]) => pack(from, to, &options),
        ("form", [from, to]) => form(from, to, &options),
        ("find", [from]) => find(from),
        ("score", [from]) => score(from),
        ("practice", [to]) => std::fs::write(to, measure::practice()).map_err(problem),
        ("measure", [count]) => measure::measure(count, None),
        ("measure", [count, to]) => measure::measure(count, Some(to)),
        _ => Err(HELP.into()),
    };
    if let Err(problem) = result {
        eprintln!("{problem}");
        std::process::exit(1);
    }
}

type Options = HashMap<String, String>;

fn option<T: std::str::FromStr>(options: &Options, name: &str, otherwise: T) -> Result<T> {
    match options.get(name) {
        Some(text) => text.parse().map_err(|_| format!("--{name} can’t be {text}.")),
        None => Ok(otherwise),
    }
}

fn pair<T: std::str::FromStr>(options: &Options, name: &str, by: char) -> Result<[T; 2]> {
    let read = || {
        let (a, b) = options.get(name)?.split_once(by)?;
        Some([a.trim().parse().ok()?, b.trim().parse().ok()?])
    };
    read().ok_or_else(|| format!("--{name} needs two numbers with {by} between them."))
}

fn problem(error: std::io::Error) -> String {
    error.to_string()
}

fn pack(from: &str, to: &str, options: &Options) -> Result<()> {
    let began = Instant::now();
    let mut file = File::open(from).map_err(problem)?;
    let mut read = |at: u64, count: usize| -> Result<Vec<u8>> {
        let mut bytes = vec![0; count];
        file.seek(SeekFrom::Start(at)).map_err(problem)?;
        file.read_exact(&mut bytes).map_err(problem)?;
        Ok(bytes)
    };
    let layout = Layout::read(&read(0, HEAD)?)?;
    let part = |r: &std::ops::Range<u64>| (r.start, (r.end - r.start) as usize);
    let (at, size) = part(&layout.xml);
    let xml = String::from_utf8_lossy(&read(at, size)?).into_owned();
    let (at, size) = part(&layout.vectors);
    let recording = Recording::read(&xml, &read(at, size)?)?;
    let [latitude, longitude] = pair(options, "center", ',')?;
    let [columns, rows] = pair(options, "size", 'x')?;
    let center =
        Place { latitude, longitude, height: sea::water(Place { latitude, longitude, ..recording.place }) };
    let ground = Ground::new(center, columns, rows, option(options, "spacing", 1.0)?);
    let bits = option(options, "bits", 8)?;
    let finest = option(options, "finest", FINEST)?.max(FINEST);
    if !(3..=8).contains(&bits) {
        return Err("--bits goes from 3 to 8.".into());
    }
    let mut packer = Packer::new(recording.clone(), ground, bits, finest)?;
    let mut pulses = Vec::new();
    file.seek(SeekFrom::Start(layout.signal.start)).map_err(problem)?;
    let mut reader = std::io::BufReader::with_capacity(1 << 24, file);
    let mut bytes = vec![0; recording.stride()];
    for _ in 0..recording.pulses.len() {
        reader.read_exact(&mut bytes).map_err(problem)?;
        pulses.extend(packer.push(&bytes));
    }
    let text = |name: &str| options.get(name).map(std::fs::read_to_string).transpose().map_err(problem);
    let began_at = recording.began + recording.pulses[0].time;
    let water = text("water")?.map_or(Ok(Mask::default()), |t| inputs::water(&t))?;
    let fixed = text("fixed")?.map_or(Ok(Vec::new()), |t| inputs::fixed(&t, &ground))?;
    let reach = ground.reach() + 1500.0;
    let vessels = text("ships")?.map_or(Ok(Vec::new()), |t| inputs::vessels(&t, &ground, began_at, reach))?;
    let mut scene = Scene {
        name: options.get("name").cloned().unwrap_or_default(),
        source: options.get("source").cloned().unwrap_or_else(|| recording.satellite.clone()),
        began: began_at,
        path: packer.path.clone(),
        band: packer.band,
        ground,
        bits,
        scales: Vec::new(),
        gain: 1.0,
        water,
        fixed,
        vessels,
        blocks: Vec::new(),
    };
    let mut packed = scene.write(option(options, "slices", 16)?, &pulses);
    scene.level(&mut packed)?;
    println!(
        "{} pulses of {} samples became {} of {}: {:.1} MB in {:.0} s",
        recording.pulses.len(),
        recording.samples,
        scene.path.len(),
        scene.band.samples,
        packed.len() as f64 / 1e6,
        began.elapsed().as_secs_f64()
    );
    let last = (scene.path.len() - 1) as f64;
    let [toward, along] = radar::echoes::sharpness(&ground, &scene.path, &scene.band, 0.0..last);
    println!(
        "{toward:.2} m toward the satellite, {along:.2} m along its path if every pulse were used at once"
    );
    println!("up to {} of {} slices together", scene.together(FINEST), scene.slices());
    std::fs::write(to, packed).map_err(problem)
}

/// Forms every slice, on as many processors as there are.
fn slices(scene: &Scene, bytes: &[u8]) -> Result<Vec<Vec<C32>>> {
    let count = scene.slices();
    let next = std::sync::atomic::AtomicUsize::new(1);
    let former = Former::new(&scene.path, &scene.ground, scene.band);
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).min(count);
    let mut done: Vec<(usize, Vec<C32>)> = std::thread::scope(|scope| {
        let work = || -> Result<Vec<(usize, Vec<C32>)>> {
            let mut own = Vec::new();
            loop {
                let block = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(part) = scene.blocks.get(block) else { return Ok(own) };
                let echoes =
                    scene.echoes(block, bytes.get(part.bytes.clone()).ok_or("The scene is cut short.")?)?;
                own.push((part.pulses.start, former.form(&echoes)));
            }
        };
        let threads: Vec<_> = (0..workers).map(|_| scope.spawn(work)).collect();
        threads.into_iter().map(|t| t.join().expect("a worker failed")).collect::<Result<Vec<_>>>()
    })?
    .into_iter()
    .flatten()
    .collect();
    done.sort_by_key(|&(start, _)| start);
    Ok(done.into_iter().map(|(_, picture)| picture).collect())
}

fn stack(scene: &Scene, bytes: &[u8]) -> Result<Stack> {
    let slices = slices(scene, bytes)?.iter().map(|s| shrink(s, scene.gain)).collect();
    Ok(Stack { columns: scene.ground.columns, rows: scene.ground.rows, slices })
}

fn form(from: &str, to: &str, options: &Options) -> Result<()> {
    let bytes = std::fs::read(from).map_err(problem)?;
    let scene = Scene::read(&bytes)?;
    if let Some(other) = options.get("against") {
        let bytes_too = std::fs::read(other).map_err(problem)?;
        let reference = slices(&Scene::read(&bytes_too)?, &bytes_too)?;
        for (i, (a, b)) in slices(&scene, &bytes)?.iter().zip(&reference).enumerate() {
            println!("slice {i}: {:.1} dB", difference(a, b));
        }
    }
    let began = Instant::now();
    let stack = stack(&scene, &bytes)?;
    println!("{:.2} s", began.elapsed().as_secs_f64());
    let range = option(options, "from", 0)?..option(options, "to", scene.slices())?;
    let brightness = stack.brightness(range, scene.together(FINEST), 0..stack.columns, 0..stack.rows);
    image::save(to, &brightness, scene.ground.columns).map_err(problem)
}

fn find(from: &str) -> Result<()> {
    let bytes = std::fs::read(from).map_err(problem)?;
    let scene = Scene::read(&bytes)?;
    let stack = stack(&scene, &bytes)?;
    let began = Instant::now();
    let judgment = judge(&scene, &stack, FINEST);
    println!("{:.2} s", began.elapsed().as_secs_f64());
    for (i, s) in judgment.sightings.iter().enumerate() {
        let f = &s.find;
        print!(
            "{i:3} {:?} at {:.0},{:.0} m  {:.0} x {:.0} m toward {:.0}°  {:.0} dB  {:.0} m²",
            s.verdict, f.place[0], f.place[1], f.length, f.width, f.axis, f.contrast, f.area
        );
        if let Some(m) = s.motion {
            print!("  slides {:.1} ± {:.1} m/s", m.slide, m.doubt);
        }
        if let Some(fixed) = f.fixed {
            print!("  {}", scene.fixed[fixed].name);
        }
        for (v, chance, c) in s.matches.iter().filter(|m| m.1 > 0.01 || m.2.off < 300.0) {
            print!(
                "\n        {:.2} {} ({} m) off {:.0} m of {:.0}",
                chance, scene.vessels[*v].name, scene.vessels[*v].length, c.off, c.normal
            );
            print!(" place {:.2e} length {:.2} axis {:.2} motion {:.2}", c.place, c.length, c.axis, c.motion);
        }
        println!();
    }
    for k in &judgment.known {
        let (v, f) = (&scene.vessels[k.vessel], &k.fix);
        if k.fate != Fate::Outside {
            println!(
                "{:?} {} {} m kind {} at {:.0},{:.0} drawn {:.0},{:.0} speed {:.1} gap {:.0} s ± {:.0} m",
                k.fate,
                v.name,
                v.length,
                v.kind,
                f.place[0],
                f.place[1],
                f.drawn[0],
                f.drawn[1],
                f.speed(),
                f.gap,
                f.spread
            );
        }
    }
    Ok(())
}

/// Takes AIS as the answer key: a ship that was broadcasting should be matched to its broadcast.
fn score(from: &str) -> Result<()> {
    let bytes = std::fs::read(from).map_err(problem)?;
    let scene = Scene::read(&bytes)?;
    let judgment = judge(&scene, &stack(&scene, &bytes)?, FINEST);

    let names = ["all", "over100", "from30to100", "under30", "underWay"];
    let mut counts = [[0; 2]; 5];
    let mut alongside = 0;
    for k in &judgment.known {
        if matches!(k.fate, Fate::Outside | Fate::Ashore) {
            continue;
        }
        let matched = usize::from(matches!(k.fate, Fate::Seen(_)));
        alongside += usize::from(matches!(k.fate, Fate::Beside(_)));
        let length = scene.vessels[k.vessel].length;
        let size = if length >= 100.0 {
            1
        } else if length >= 30.0 {
            2
        } else {
            3
        };
        for (i, [right, all]) in counts.iter_mut().enumerate() {
            if i == 0 || i == size || i == 4 && k.fix.speed() > UNDER_WAY {
                *right += matched;
                *all += 1;
            }
        }
    }
    let count = |verdict| judgment.sightings.iter().filter(|s| s.verdict == verdict).count();
    let silent = count(Verdict::Silent);
    let detections = silent + count(Verdict::Broadcasting) + count(Verdict::Unclear);
    let counts = names.iter().zip(counts).map(|(name, [right, all])| format!("\"{name}\": [{right}, {all}]"));
    println!(
        "{{{}, \"alongside\": {alongside}, \"detections\": {detections}, \"withoutAis\": {silent}}}",
        counts.collect::<Vec<_>>().join(", ")
    );
    Ok(())
}
