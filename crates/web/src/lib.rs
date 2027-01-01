//! Lets the web page form pictures and find ships.
//!
//! Small, irregular things cross over as JSON. Anything there is a lot of crosses as arrays of
//! numbers.

use radar::cphd::{HEAD, Layout, Recording};
use radar::echoes::sharpness;
use radar::form::{Card, Former};
use radar::geo::{Ground, Place};
use radar::half::full;
use radar::judge::{Fate, Judgment, Verdict, judge};
use radar::pack::{Packed, Packer};
use radar::predict::View;
use radar::sea;
use radar::stack::{Stack, shares, shrink};
use serde::Serialize;
use wasm_bindgen::prelude::*;

/// The finest picture that the program forms, in meters.
const FINEST: f64 = 0.5;
/// The rough look has one pixel for this many of the real picture's, each way.
const COARSE: usize = 4;
/// Pixels along a side of the patches that the graphics card is checked on.
const PATCH: usize = 192;

fn problem(text: String) -> JsError {
    JsError::new(&text)
}

fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("plain numbers and text")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Info<'a> {
    name: &'a str,
    source: &'a str,
    /// Seconds since 1970, and how long the pass took.
    began: f64,
    seconds: f64,
    latitude: f64,
    longitude: f64,
    columns: usize,
    rows: usize,
    spacing: f64,
    pulses: usize,
    samples: usize,
    bits: u8,
    /// Where each block of echoes is in the file, and which slice it is. The first is the rough look.
    blocks: Vec<Block>,
    /// Slices that may be added up as waves.
    together: usize,
    /// Meters toward the satellite and along its path, with every pulse at once.
    sharpness: [f64; 2],
    toward: [f64; 2],
    along: [f64; 2],
    elevation: f64,
    distance: f64,
    broadcasts: usize,
    mapped: bool,
}

#[derive(Serialize)]
struct Block {
    from: usize,
    to: usize,
    slice: Option<usize>,
}

/// Bytes at the start of a scene that say how long its description is.
#[wasm_bindgen]
pub fn start() -> usize {
    radar::scene::START
}

/// Bytes of a scene's description, from its first few.
#[wasm_bindgen]
pub fn length(start: &[u8]) -> Result<usize, JsError> {
    radar::scene::Scene::length(start).map_err(problem)
}

#[wasm_bindgen]
pub struct Scene(radar::scene::Scene);

#[wasm_bindgen]
impl Scene {
    #[wasm_bindgen(constructor)]
    pub fn new(description: &[u8]) -> Result<Scene, JsError> {
        console_errors();
        radar::scene::Scene::read(description).map(Self).map_err(problem)
    }

    pub fn info(&self) -> String {
        let s = &self.0;
        let view = View::new(&s.ground, &s.path);
        let last = (s.path.len() - 1) as f64;
        let slices = s.slices();
        let slice = |start: usize| (start * slices).div_ceil(s.path.len());
        json(&Info {
            name: &s.name,
            source: &s.source,
            began: s.began,
            seconds: s.path.time(last) - s.path.times[0],
            latitude: s.ground.center.latitude,
            longitude: s.ground.center.longitude,
            columns: s.ground.columns,
            rows: s.ground.rows,
            spacing: s.ground.spacing,
            pulses: s.path.len(),
            samples: s.band.samples,
            bits: s.bits,
            blocks: (s.blocks.iter().enumerate())
                .map(|(i, b)| Block {
                    from: b.bytes.start,
                    to: b.bytes.end,
                    slice: (i > 0).then(|| slice(b.pulses.start)),
                })
                .collect(),
            together: s.together(FINEST),
            sharpness: sharpness(&s.ground, &s.path, &s.band, 0.0..last),
            toward: view.toward,
            along: view.along,
            elevation: view.elevation,
            distance: view.distance,
            broadcasts: s.vessels.len(),
            mapped: !s.water.cells.is_empty(),
        })
    }

    /// Forms one block. Gives two 16-bit numbers for each pixel, and for the rough look only one
    /// pixel for every four each way.
    pub fn form(&self, block: usize, bytes: &[u8]) -> Result<Vec<u16>, JsError> {
        let s = &self.0;
        let echoes = s.echoes(block, bytes).map_err(problem)?;
        if block > 0 {
            let picture = Former::new(&s.path, &s.ground, echoes.band).form(&echoes);
            return Ok(shrink(&picture, s.gain).into_flattened());
        }
        let g = &s.ground;
        let ground = Ground::new(g.center, g.columns / COARSE, g.rows / COARSE, g.spacing * COARSE as f64);
        let picture = Former::new(&s.path, &ground, echoes.band).form(&echoes);
        let part = &s.blocks[1];
        let share = (part.pulses.len() * part.samples.len()) as f32 / echoes.data.len() as f32;
        Ok(shrink(&picture, s.gain * share.sqrt()).into_flattened())
    }

    /// What the shaders need to know to form slices of this scene, as JSON.
    pub fn card(&self) -> String {
        let s = &self.0;
        let card = Card::new(&s.path, &s.ground, s.band);
        json(&Plan {
            columns: s.ground.columns,
            rows: s.ground.rows,
            spacing: s.ground.spacing,
            tile: card.tile(),
            tiles: card.tiles(),
            merge: card.merge(),
            bins: card.bins(),
            rates: card.rates(),
            gain: s.gain,
            brighten: card.brighten(),
        })
    }

    /// Everything the graphics card needs for one slice.
    pub fn load(&self, block: usize, bytes: &[u8]) -> Result<Load, JsError> {
        let s = &self.0;
        let echoes = s.echoes(block, bytes).map_err(problem)?;
        Ok(Load(Card::new(&s.path, &s.ground, s.band).load(&echoes)))
    }

    /// How far off a slice from the graphics card is, as a share of its brightness. Looks at two
    /// patches, one in a corner and one in the middle.
    pub fn check(&self, block: usize, bytes: &[u8], pixels: &[u16]) -> Result<f64, JsError> {
        let s = &self.0;
        let echoes = s.echoes(block, bytes).map_err(problem)?;
        let former = Former::new(&s.path, &s.ground, s.band);
        let (columns, rows) = (s.ground.columns, s.ground.rows);
        let (mut off, mut all) = (0.0, 0.0);
        for [left, top] in [[0, 0], [columns / 2, rows / 2]] {
            let to = [(left + PATCH).min(columns), (top + PATCH).min(rows)];
            let truth = former.patch(&echoes, [left, top], to);
            for y in top..to[1] {
                for i in y * columns + left..y * columns + to[0] {
                    let (re, im) = (truth[i].re * s.gain, truth[i].im * s.gain);
                    off += (full(pixels[2 * i]) - re).powi(2) + (full(pixels[2 * i + 1]) - im).powi(2);
                    all += re * re + im * im;
                }
            }
        }
        Ok((off / all) as f64)
    }

    /// The echoes themselves as gray values, one row for each pulse, thinned out to fit.
    pub fn echoes(
        &self,
        block: usize,
        bytes: &[u8],
        columns: usize,
        rows: usize,
    ) -> Result<Vec<u8>, JsError> {
        let echoes = self.0.echoes(block, bytes).map_err(problem)?;
        let (pulses, samples) = (echoes.pulses(), echoes.band.samples);
        let loud = (echoes.data.iter().map(|v| v.power()).sum::<f32>() / echoes.data.len() as f32).sqrt();
        let mut out = Vec::with_capacity(columns * rows);
        for y in 0..rows {
            let row = &echoes.data[y * pulses / rows * samples..];
            out.extend((0..columns).map(|x| (128.0 + 60.0 * row[x * samples / columns].re / loud) as u8));
        }
        Ok(out)
    }

    /// How much of each slice from `from` up to `to` goes into a picture, and which group of
    /// waves it belongs to: two numbers for each.
    pub fn shares(&self, from: usize, to: usize) -> Vec<f32> {
        shares(from..to, self.0.together(FINEST)).iter().flat_map(|s| [s.weight, s.group as f32]).collect()
    }
}

#[derive(Serialize)]
struct Plan {
    columns: usize,
    rows: usize,
    spacing: f64,
    tile: usize,
    tiles: [usize; 2],
    merge: usize,
    bins: [usize; 2],
    rates: [f32; 2],
    gain: f32,
    brighten: Vec<f32>,
}

#[wasm_bindgen]
pub struct Load(radar::form::Load);

#[wasm_bindgen]
impl Load {
    pub fn pulses(&self) -> usize {
        self.0.pulses
    }

    pub fn lines(&self) -> usize {
        self.0.lines
    }

    pub fn echoes(&self) -> Vec<f32> {
        self.0.echoes.iter().flat_map(|v| [v.re, v.im]).collect()
    }

    pub fn reads(&self) -> Vec<f32> {
        self.0.reads.as_flattened().to_vec()
    }

    /// Eight numbers each, because the card likes them in groups of four.
    pub fn shapes(&self) -> Vec<f32> {
        self.0.shapes.iter().flat_map(|&[e, n, ee, en, nn]| [e, n, ee, en, nn, 0.0, 0.0, 0.0]).collect()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Sighting {
    place: [f64; 2],
    latitude: f64,
    longitude: f64,
    length: f64,
    width: f64,
    axis: f64,
    contrast: f64,
    shore: Option<f64>,
    corners: [[f64; 2]; 4],
    fixed: Option<String>,
    motion: Option<Motion>,
    verdict: &'static str,
    silent: f64,
    matches: Vec<Match>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Motion {
    slide: f64,
    doubt: f64,
    speed: f64,
    way: [f64; 2],
    sure: bool,
    useful: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Match {
    /// Index into the vessels.
    vessel: usize,
    chance: f64,
    off: f64,
    normal: f64,
    length: f64,
    axis: f64,
    motion: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Vessel {
    id: u32,
    name: String,
    kind: u16,
    length: f32,
    width: f32,
    place: [f64; 2],
    drawn: [f64; 2],
    speed: f64,
    heading: Option<f64>,
    slide: [f64; 2],
    gap: f64,
    spread: f64,
    fate: &'static str,
    /// The sighting it goes with.
    sighting: Option<usize>,
    /// Where it was when it broadcast: seconds from the pass, and meters east and north.
    trail: Vec<[f64; 3]>,
}

#[derive(Serialize)]
struct Answer {
    sightings: Vec<Sighting>,
    vessels: Vec<Vessel>,
    /// Fixed things on the map: a name and a line.
    fixed: Vec<(String, Vec<[f64; 2]>)>,
}

/// Collects the slices of a scene and finds the ships in them.
#[wasm_bindgen]
pub struct Finder {
    scene: radar::scene::Scene,
    stack: Stack,
    judgment: Judgment,
}

#[wasm_bindgen]
impl Finder {
    #[wasm_bindgen(constructor)]
    pub fn new(description: &[u8]) -> Result<Finder, JsError> {
        console_errors();
        let scene = radar::scene::Scene::read(description).map_err(problem)?;
        let stack = Stack::new(scene.ground.columns, scene.ground.rows, scene.slices());
        Ok(Self { scene, stack, judgment: Judgment::default() })
    }

    pub fn add(&mut self, slice: usize, pixels: &[u16]) {
        self.stack.slices[slice] = pixels.as_chunks::<2>().0.to_vec();
    }

    /// Finds the ships once every slice is there.
    pub fn judge(&mut self) -> Result<String, JsError> {
        if !self.stack.full() {
            return Err(problem("Some slices are missing.".into()));
        }
        self.judgment = judge(&self.scene, &self.stack, FINEST);
        Ok(json(&answer(&self.scene, &self.judgment)))
    }

    /// The pass as a film around a place: gray values for eight looks, one after another.
    pub fn film(&self, east: f64, north: f64, size: usize) -> Vec<u8> {
        let size = size.min(self.stack.columns).min(self.stack.rows);
        let find = radar::detect::Find {
            place: [east, north],
            length: 0.0,
            width: 0.0,
            axis: 0.0,
            contrast: 0.0,
            area: 0.0,
            shore: 0.0,
            fixed: None,
            x: 0..0,
            y: 0..0,
        };
        let film =
            radar::motion::film(&self.stack, &self.scene.ground, &find, self.scene.together(FINEST), size);
        film.into_iter().flat_map(|look| look.into_iter().map(tone)).collect()
    }
}

/// Brightness as a gray value. The page's shader does the same.
fn tone(v: f32) -> u8 {
    let decibels = 10.0 * v.max(1e-6).log10();
    ((decibels + 6.0) / 34.0 * 255.0).clamp(0.0, 255.0) as u8
}

fn answer(scene: &radar::scene::Scene, judgment: &Judgment) -> Answer {
    // Vessels are listed by their place among those known, not among all in the file.
    let index =
        |vessel: usize| judgment.known.iter().position(|k| k.vessel == vessel).expect("a known vessel");
    let middle = scene.path.time((scene.path.len() - 1) as f64 / 2.0) - scene.path.times[0];
    let sightings = judgment
        .sightings
        .iter()
        .map(|s| {
            let f = &s.find;
            let place = scene.ground.place(f.place[0], f.place[1]);
            Sighting {
                place: f.place,
                latitude: place.latitude,
                longitude: place.longitude,
                length: f.length,
                width: f.width,
                axis: f.axis,
                contrast: f.contrast,
                shore: (f.shore < 1e5).then_some(f.shore),
                corners: f.corners(),
                fixed: f.fixed.map(|i| scene.fixed[i].name.clone()),
                motion: s.motion.map(|m| Motion {
                    slide: m.slide,
                    doubt: m.doubt.min(1e3),
                    speed: m.speed,
                    way: m.way,
                    sure: m.sure(),
                    useful: m.useful(),
                }),
                verdict: match s.verdict {
                    Verdict::Broadcasting => "broadcasting",
                    Verdict::Unclear => "unclear",
                    Verdict::Silent => "silent",
                    Verdict::Fixed => "fixed",
                },
                silent: s.silent,
                matches: (s.matches.iter())
                    .map(|&(vessel, chance, c)| Match {
                        vessel: index(vessel),
                        chance,
                        off: c.off,
                        normal: c.normal,
                        length: c.length,
                        axis: c.axis,
                        motion: c.motion,
                    })
                    .collect(),
            }
        })
        .collect();
    let vessels = judgment
        .known
        .iter()
        .map(|k| {
            let v = &scene.vessels[k.vessel];
            let (fate, sighting) = match k.fate {
                Fate::Seen(i) => ("seen", Some(i)),
                Fate::Beside(i) => ("beside", Some(i)),
                Fate::Outside => ("outside", None),
                Fate::Ashore => ("ashore", None),
                Fate::Small => ("small", None),
                Fate::Missed => ("missed", None),
            };
            Vessel {
                id: v.id,
                name: v.name.clone(),
                kind: v.kind,
                length: v.length,
                width: v.width,
                place: k.fix.place,
                drawn: k.fix.drawn,
                speed: k.fix.speed(),
                heading: k.fix.heading,
                slide: k.fix.slide,
                gap: k.fix.gap,
                spread: k.fix.spread,
                fate,
                sighting,
                trail: (v.reports.iter())
                    .map(|r| {
                        let [e, n] = scene.ground.locate(r.latitude, r.longitude);
                        [r.time - scene.began - middle, e, n]
                    })
                    .collect(),
            }
        })
        .collect();
    let fixed = scene.fixed.iter().map(|f| (f.name.clone(), f.line.clone())).collect();
    Answer { sightings, vessels, fixed }
}

/// Bytes at the start of a recording that say where everything else is.
#[wasm_bindgen]
pub fn head() -> usize {
    HEAD
}

/// Where a recording's description, pulses and echoes are: a start and an end for each.
#[wasm_bindgen]
pub fn layout(head: &[u8]) -> Result<Vec<f64>, JsError> {
    let l = Layout::read(head).map_err(problem)?;
    Ok([l.xml, l.vectors, l.signal].iter().flat_map(|r| [r.start as f64, r.end as f64]).collect())
}

/// Turns a recording from a satellite into a scene, a few pulses at a time.
#[wasm_bindgen]
pub struct Importer {
    recording: Recording,
    packer: Option<Packer>,
    pulses: Vec<Packed>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Recorded<'a> {
    satellite: &'a str,
    began: f64,
    seconds: f64,
    latitude: f64,
    longitude: f64,
    pulses: usize,
    /// Bytes that each pulse takes up.
    stride: usize,
}

#[wasm_bindgen]
impl Importer {
    #[wasm_bindgen(constructor)]
    pub fn new(description: &str, vectors: &[u8]) -> Result<Importer, JsError> {
        console_errors();
        let recording = Recording::read(description, vectors).map_err(problem)?;
        Ok(Self { recording, packer: None, pulses: Vec::new() })
    }

    pub fn info(&self) -> String {
        let r = &self.recording;
        json(&Recorded {
            satellite: &r.satellite,
            began: r.began,
            seconds: r.pulses[r.pulses.len() - 1].time - r.pulses[0].time,
            latitude: r.place.latitude,
            longitude: r.place.longitude,
            pulses: r.pulses.len(),
            stride: r.stride(),
        })
    }

    /// Chooses the patch of ground to keep.
    pub fn aim(&mut self, latitude: f64, longitude: f64, size: usize, spacing: f64) -> Result<(), JsError> {
        let center = Place {
            latitude,
            longitude,
            height: sea::water(Place { latitude, longitude, ..self.recording.place }),
        };
        let ground = Ground::new(center, size, size, spacing);
        self.packer = Some(Packer::new(self.recording.clone(), ground, 6, FINEST).map_err(problem)?);
        self.pulses.clear();
        Ok(())
    }

    /// Takes in some whole pulses.
    pub fn push(&mut self, bytes: &[u8]) {
        let packer = self.packer.as_mut().expect("aim comes first");
        for pulse in bytes.chunks_exact(self.recording.stride()) {
            self.pulses.extend(packer.push(pulse));
        }
    }

    /// The finished scene. `ships` is a table of broadcasts, or empty.
    pub fn finish(&mut self, name: &str, ships: &str) -> Result<Vec<u8>, JsError> {
        let packer = self.packer.take().ok_or_else(|| problem("There’s no recording.".into()))?;
        let began = self.recording.began + self.recording.pulses[0].time;
        let ground = packer.ground();
        let vessels = match ships {
            "" => Vec::new(),
            text => radar::inputs::vessels(text, &ground, began, ground.reach() + 1500.0).map_err(problem)?,
        };
        let mut scene = radar::scene::Scene {
            name: name.into(),
            source: self.recording.satellite.clone(),
            began,
            path: packer.path.clone(),
            band: packer.band,
            ground,
            bits: 6,
            scales: Vec::new(),
            gain: 1.0,
            water: Default::default(),
            fixed: Vec::new(),
            vessels,
            blocks: Vec::new(),
        };
        let mut bytes = scene.write(16, &std::mem::take(&mut self.pulses));
        scene.level(&mut bytes).map_err(problem)?;
        Ok(bytes)
    }
}

/// Shows what went wrong in the browser's console if the program ever stops.
fn console_errors() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| std::panic::set_hook(Box::new(|info| error(&info.to_string()))));
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console)]
    fn error(text: &str);
}
