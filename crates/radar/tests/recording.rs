//! Writes small CPHD files, then reads and packs them the way the app does.

use radar::cphd::{HEAD, Layout, Recording};
use radar::echoes::{Band, Echoes, Path};
use radar::form::Former;
use radar::geo::{Ground, Place};
use radar::pack::Packer;
use radar::scene::{Mask, Scene};
use radar::sim::{Flyby, Point, echoes};

const HARBOR: Place = Place { latitude: 39.22, longitude: -76.52, height: -30.0 };
const PULSES: usize = 700;
const BAND: Band = Band { first: 9.6e9, step: 120e3, samples: 1500 };

/// A recording of a few bright points, as the bytes of a CPHD file.
fn write(ground: &Ground, path: &Path, echoes: &Echoes) -> Vec<u8> {
    let xml = format!(
        "<CPHD><CollectionID><CollectorName>Test 1</CollectorName></CollectionID>\
         <Global><DomainType>FX</DomainType><SGN>-1</SGN><Timeline><CollectionStart>2024-03-28T03:28:57Z</CollectionStart></Timeline></Global>\
         <SceneCoordinates><IARP><LLH><Lat>{}</Lat><Lon>{}</Lon><HAE>{}</HAE></LLH></IARP><ImageGrid><NumSamples>9</NumSamples></ImageGrid></SceneCoordinates>\
         <Data><SignalArrayFormat>CF8</SignalArrayFormat><NumBytesPVP>112</NumBytesPVP>\
         <Channel><NumVectors>{}</NumVectors><NumSamples>{}</NumSamples></Channel></Data>\
         <PVP><TxTime><Offset>0</Offset></TxTime><TxPos><Offset>1</Offset></TxPos><RcvPos><Offset>4</Offset></RcvPos>\
         <SRPPos><Offset>7</Offset></SRPPos><SC0><Offset>10</Offset></SC0><SCSS><Offset>11</Offset></SCSS></PVP></CPHD>",
        HARBOR.latitude, HARBOR.longitude, HARBOR.height, PULSES, BAND.samples
    );
    let (vectors, signal) = (PULSES * 112, PULSES * BAND.samples * 8);
    let head = format!(
        "CPHD/1.0.1\nXML_BLOCK_SIZE := {}\nXML_BLOCK_BYTE_OFFSET := {HEAD}\nPVP_BLOCK_SIZE := {vectors}\nPVP_BLOCK_BYTE_OFFSET := {}\n\
         SIGNAL_BLOCK_SIZE := {signal}\nSIGNAL_BLOCK_BYTE_OFFSET := {}\n\x0c\n",
        xml.len(),
        HEAD + xml.len(),
        HEAD + xml.len() + vectors
    );
    let mut file = head.into_bytes();
    file.resize(HEAD, 0);
    file.extend(xml.as_bytes());
    for i in 0..PULSES {
        let (time, rest) = ([path.times[i]], [BAND.first, BAND.step, 0.0, 0.0]);
        let numbers = [&time[..], &path.places[i], &path.places[i], &ground.origin, &rest];
        numbers.concat().iter().for_each(|v| file.extend(v.to_be_bytes()));
    }
    echoes.data.iter().for_each(|v| [v.re, v.im].iter().for_each(|v| file.extend(v.to_be_bytes())));
    file
}

fn file() -> Vec<u8> {
    let ground = Ground::new(HARBOR, 1024, 1024, 1.0);
    let path =
        Flyby { height: 520e3, away: 600e3, speed: 6850.0, heading: 10.0, pulses: PULSES, apart: 1e-3 }
            .path(&ground);
    let points = [Point::still(210.0, -140.0, 1.0), Point::still(-300.0, 250.0, 3.0)];
    write(&ground, &path, &echoes(&ground, &path, BAND, 0..PULSES, &points))
}

fn read(file: &[u8]) -> Result<(Recording, Vec<u8>), String> {
    let layout = Layout::read(&file[..HEAD.min(file.len())])?;
    let part =
        |r: &std::ops::Range<u64>| file.get(r.start as usize..r.end as usize).ok_or("cut short".to_owned());
    let recording = Recording::read(&String::from_utf8_lossy(part(&layout.xml)?), part(&layout.vectors)?)?;
    Ok((recording, part(&layout.signal)?.to_vec()))
}

#[test]
fn a_patch_of_a_recording_shows_what_is_there_and_nothing_else() {
    let (recording, signal) = read(&file()).unwrap();
    assert_eq!((recording.pulses.len(), recording.samples, recording.began), (PULSES, 1500, 1_711_596_537.0));
    // Around the first point, off to the side of where the recording is centered.
    let whole = Ground::new(HARBOR, 1024, 1024, 1.0);
    let ground = Ground::new(Place { height: HARBOR.height, ..whole.place(200.0, -150.0) }, 192, 192, 1.0);
    let mut packer = Packer::new(recording.clone(), ground, 8, 0.5).unwrap();
    let pulses: Vec<_> = signal.chunks_exact(recording.stride()).flat_map(|p| packer.push(p)).collect();
    assert_eq!(pulses.len(), packer.path.len());
    assert!(pulses.len() * packer.band.samples < PULSES * 1500 / 8, "hardly smaller");

    let mut scene = Scene {
        name: "Test".into(),
        source: recording.satellite.clone(),
        began: recording.began,
        path: packer.path.clone(),
        band: packer.band,
        ground,
        bits: 8,
        scales: Vec::new(),
        gain: 1.0,
        water: Mask::default(),
        fixed: Vec::new(),
        vessels: Vec::new(),
        blocks: Vec::new(),
    };
    let bytes = scene.write(4, &pulses);
    let scene = Scene::read(&bytes).unwrap();
    assert_eq!(scene.source, "Test 1");
    let former = Former::new(&scene.path, &scene.ground, scene.band);
    let mut picture = vec![radar::C32::ZERO; 192 * 192];
    for block in &scene.blocks[1..] {
        let index = scene.blocks.iter().position(|b| b == block).unwrap();
        for (sum, v) in
            picture.iter_mut().zip(former.form(&scene.echoes(index, &bytes[block.bytes.clone()]).unwrap()))
        {
            *sum += v;
        }
    }
    let (at, peak) =
        picture.iter().map(|v| v.power()).enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    let [e, n] = scene.ground.meters((at % 192) as f64, (at / 192) as f64);
    assert!((e - 10.0).hypot(n - 10.0) < 1.5, "found at {e:.1}, {n:.1}");
    // The second point is three times as strong and outside: it must not leak in.
    let elsewhere =
        (0..192 * 192).filter(|i| ((i % 192) as f64 - 96.0 - e).hypot(96.0 - (i / 192) as f64 - n) > 40.0);
    let loudest = elsewhere.map(|i| picture[i].power()).fold(0.0, f32::max);
    assert!(loudest < peak * 1e-3, "{:.1} dB", 10.0 * (loudest / peak).log10());
}

#[test]
fn pulses_without_a_description_are_put_in_line_and_count_for_nothing() {
    let whole = file();
    let layout = Layout::read(&whole[..HEAD]).unwrap();
    let mut damaged = whole.clone();
    for pulse in [0, 1, 2, 300] {
        let at = layout.vectors.start as usize + pulse * 112;
        damaged[at..at + 112].copy_from_slice(&f64::NAN.to_be_bytes().repeat(14));
    }
    let (before, signal) = read(&whole).unwrap();
    let (after, _) = read(&damaged).unwrap();
    for pulse in [0, 1, 2, 300] {
        let (a, b) = (before.pulses[pulse], after.pulses[pulse]);
        assert!((a.time - b.time).abs() < 1e-9 && radar::geo::distance(a.from, b.from) < 0.01);
        let mut echo = Vec::new();
        after.echo(pulse, &signal[..after.stride()], &mut echo);
        assert!(echo.iter().all(|v| v.power() == 0.0));
    }
    // Too many of them, and there is nothing to go by.
    let vectors = layout.vectors.start as usize..layout.vectors.end as usize;
    damaged[vectors.clone()].copy_from_slice(&f64::NAN.to_be_bytes().repeat(vectors.len() / 8));
    assert!(read(&damaged).is_err());
}

#[test]
fn a_spot_the_satellite_never_saw_is_turned_down() {
    let (recording, _) = read(&file()).unwrap();
    let far = Ground::new(Place { latitude: 39.5, ..HARBOR }, 256, 256, 1.0);
    assert!(Packer::new(recording, far, 6, 0.5).is_err());
}

#[test]
fn damaged_recordings_are_turned_down_and_never_crash() {
    let good = file();
    let size = HEAD + 1600 + PULSES * 112;
    let mut random = radar::sim::Random::new(5);
    let mut pick = |n: usize| (random.draw() * n as f64) as usize;
    assert!(read(b"").is_err());
    assert!(read(b"not a recording at all").is_err());
    for _ in 0..60 {
        _ = read(&good[..pick(size)]);
        let mut bad = good[..size].to_vec();
        for _ in 0..1 + pick(12) {
            // Mostly in the text, where it does the most harm.
            let at = if pick(3) > 0 { pick(HEAD + 1600) } else { pick(size) };
            bad[at] = pick(256) as u8;
        }
        bad.extend(vec![0; 4096]);
        _ = read(&bad);
    }
}
