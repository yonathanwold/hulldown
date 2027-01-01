//! Lets the web page form pictures.
//!
//! Small, irregular things cross over as JSON. Anything there is a lot of crosses as arrays of
//! numbers.

use radar::echoes::sharpness;
use radar::form::Former;
use radar::geo::Ground;
use radar::predict::View;
use radar::stack::{shares, shrink};
use serde::Serialize;
use wasm_bindgen::prelude::*;

/// The finest picture that the program forms, in meters.
const FINEST: f64 = 0.5;
/// The rough look has one pixel for this many of the real picture's, each way.
const COARSE: usize = 4;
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
