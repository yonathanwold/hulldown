//! A small file with everything about one patch of ground: the echoes, where water is, what is
//! fixed in place, and what ships broadcast at the time.
//!
//! The echoes are in blocks. The first is a thin slice from the middle of everything, enough for
//! a rough picture, and the rest go from the middle of the pass outward, so that the picture
//! sharpens as the file comes in.

use crate::C32;
use crate::cphd::Result;
use crate::echoes::{Band, Echoes, Path, sharpness};
use crate::geo::{Ground, Place};
use crate::pack::Packed;
use std::ops::Range;

const MAGIC: &[u8; 8] = b"HULLDOWN";
const VERSION: u32 = 1;
/// The magic, the version and the length of what follows.
pub const START: usize = 16;

/// A grid of yes and no over the ground, such as where water is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mask {
    pub columns: usize,
    pub rows: usize,
    /// Meters between cells. The grid has the same middle as the ground.
    pub spacing: f64,
    pub cells: Vec<bool>,
}

impl Mask {
    pub fn at(&self, east: f64, north: f64) -> bool {
        let x = (east / self.spacing + (self.columns as f64 - 1.0) / 2.0).round();
        let y = ((self.rows as f64 - 1.0) / 2.0 - north / self.spacing).round();
        x >= 0.0
            && y >= 0.0
            && (x as usize) < self.columns
            && (y as usize) < self.rows
            && self.cells[y as usize * self.columns + x as usize]
    }
}

/// Something that is always there and isn't a ship, such as a bridge: a line with some width.
#[derive(Clone, Debug, PartialEq)]
pub struct Fixed {
    pub name: String,
    /// Meters either side of the line.
    pub reach: f64,
    /// Meters east and north.
    pub line: Vec<[f64; 2]>,
}

impl Fixed {
    /// Meters from the line, less than `reach` on the thing itself.
    pub fn distance(&self, [x, y]: [f64; 2]) -> f64 {
        let to = |a: [f64; 2], b: [f64; 2]| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let along = (((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
            (x - a[0] - along * dx).hypot(y - a[1] - along * dy)
        };
        match self.line[..] {
            [] => f64::MAX,
            [only] => to(only, only),
            _ => self.line.windows(2).map(|w| to(w[0], w[1])).fold(f64::MAX, f64::min),
        }
    }
}

/// One broadcast from a ship.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Report {
    /// Seconds since 1970.
    pub time: f64,
    pub latitude: f64,
    pub longitude: f64,
    pub knots: f32,
    /// Degrees from north that it moves and that it points, or not a number if it doesn't say.
    pub course: f32,
    pub heading: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Vessel {
    /// Its radio's number, the MMSI.
    pub id: u32,
    pub name: String,
    /// The type it broadcasts, by number.
    pub kind: u16,
    /// Meters, or 0 if it doesn't say.
    pub length: f32,
    pub width: f32,
    pub reports: Vec<Report>,
}

/// A stretch of pulses and samples, and where they are in the file.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub pulses: Range<usize>,
    pub samples: Range<usize>,
    pub bytes: Range<usize>,
}

#[derive(Clone, Debug)]
pub struct Scene {
    pub name: String,
    /// Where the echoes are from, for the credit line.
    pub source: String,
    /// Seconds since 1970 at the first pulse.
    pub began: f64,
    pub path: Path,
    pub band: Band,
    pub ground: Ground,
    pub bits: u8,
    pub scales: Vec<f32>,
    /// What to multiply a formed slice by, so that empty water averages about one.
    pub gain: f32,
    /// Empty if nobody said where water is.
    pub water: Mask,
    pub fixed: Vec<Fixed>,
    pub vessels: Vec<Vessel>,
    /// A rough look first, and then the slices from the middle outward.
    pub blocks: Vec<Block>,
}

/// The rough look uses one part in this many of the pulses and of the samples.
const ROUGH: usize = 10;

impl Scene {
    /// Cuts the pulses into `count` slices and lines the blocks up. `length` is where the blocks
    /// start, once that is known.
    pub fn arrange(&mut self, count: usize, length: usize) {
        let (pulses, samples) = (self.path.len(), self.band.samples);
        let (p, s) = (pulses / ROUGH, samples / ROUGH);
        let mut parts =
            vec![(pulses / 2 - p / 2..pulses / 2 - p / 2 + p, samples / 2 - s / 2..samples / 2 - s / 2 + s)];
        // The middle of the pass first, and then either side of it in turn.
        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by_key(|&i| (2 * i + 1).abs_diff(count));
        parts.extend(order.iter().map(|&i| (i * pulses / count..(i + 1) * pulses / count, 0..samples)));
        let mut at = length;
        self.blocks = parts
            .into_iter()
            .map(|(pulses, samples)| {
                let size = (pulses.len() * samples.len() * 2 * self.bits as usize).div_ceil(8);
                let block = Block { pulses, samples, bytes: at..at + size };
                at += size;
                block
            })
            .collect();
    }

    /// Slices of the pass, not counting the rough look.
    pub fn slices(&self) -> usize {
        self.blocks.len() - 1
    }

    /// Slices that can be added up into one picture without it getting finer than `finest` meters.
    pub fn together(&self, finest: f64) -> usize {
        let last = (self.path.len() - 1) as f64;
        let [_, whole] = sharpness(&self.ground, &self.path, &self.band, 0.0..last);
        let count = self.slices();
        ((whole * count as f64 / finest) as usize).clamp(1, count)
    }

    pub fn write(&mut self, slices: usize, pulses: &[Packed]) -> Vec<u8> {
        self.scales = pulses.iter().map(|p| p.scale).collect();
        self.arrange(slices, 0);
        let length = START + self.header().len();
        self.arrange(slices, length);
        let mut out = MAGIC.to_vec();
        out.extend(VERSION.to_le_bytes());
        out.extend((length as u32).to_le_bytes());
        out.extend(self.header());
        for block in &self.blocks {
            let mut packer = Bits::default();
            let most = (1i32 << (self.bits - 1)) - 1;
            for pulse in &pulses[block.pulses.clone()] {
                for v in &pulse.values[block.samples.clone()] {
                    packer.put((v[0] as i32 + most) as u32, self.bits, &mut out);
                    packer.put((v[1] as i32 + most) as u32, self.bits, &mut out);
                }
            }
            packer.finish(&mut out);
            debug_assert_eq!(out.len(), block.bytes.end);
        }
        out
    }

    /// Works out the gain from one slice in the middle and puts it into a finished file.
    pub fn level(&mut self, bytes: &mut [u8]) -> Result<()> {
        let block = &self.blocks[1];
        let echoes = self.echoes(1, &bytes[block.bytes.clone()])?;
        let former = crate::form::Former::new(&self.path, &self.ground, self.band);
        let mut power: Vec<f32> = former.form(&echoes).iter().step_by(7).map(|v| v.power()).collect();
        let half = power.len() / 2;
        let typical = *power.select_nth_unstable_by(half, f32::total_cmp).1;
        // Half of plain noise is below ln 2 of its average.
        self.gain = (std::f32::consts::LN_2 / typical.max(f32::MIN_POSITIVE)).sqrt();
        let header = self.header();
        bytes[START..START + header.len()].copy_from_slice(&header);
        Ok(())
    }

    /// Bytes that have to be there before [`Scene::read`] can work, from the first [`START`].
    pub fn length(start: &[u8]) -> Result<usize> {
        if start.len() < START || !start.starts_with(MAGIC) {
            return Err("This isn’t a Hulldown scene.".into());
        }
        let number = |at: usize| u32::from_le_bytes(start[at..at + 4].try_into().expect("four bytes"));
        if number(8) != VERSION {
            return Err("This scene is from another version of Hulldown.".into());
        }
        Ok(number(12) as usize)
    }

    /// Reads everything but the echoes.
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let length = Self::length(bytes)?;
        let mut r = Reader(bytes.get(START..length).ok_or("The scene is cut short.")?);
        let scene = Self::parse(&mut r, length).ok_or("The scene is damaged.")?;
        Ok(scene)
    }

    fn header(&self) -> Vec<u8> {
        let mut w = Vec::new();
        text(&mut w, &self.name);
        text(&mut w, &self.source);
        let g = &self.ground;
        for v in [
            self.began,
            g.center.latitude,
            g.center.longitude,
            g.center.height,
            g.spacing,
            self.band.first,
            self.band.step,
        ] {
            w.extend(v.to_le_bytes());
        }
        for v in
            [g.columns, g.rows, self.band.samples, self.path.len(), self.blocks.len(), self.bits as usize]
        {
            w.extend((v as u32).to_le_bytes());
        }
        for (time, place) in self.path.times.iter().zip(&self.path.places) {
            w.extend(time.to_le_bytes());
            place.iter().for_each(|v| w.extend(v.to_le_bytes()));
        }
        w.extend(self.gain.to_le_bytes());
        self.scales.iter().for_each(|v| w.extend(v.to_le_bytes()));
        w.extend((self.water.columns as u32).to_le_bytes());
        w.extend((self.water.rows as u32).to_le_bytes());
        w.extend(self.water.spacing.to_le_bytes());
        for cells in self.water.cells.chunks(8) {
            w.push(cells.iter().enumerate().fold(0, |byte, (i, &c)| byte | (c as u8) << i));
        }
        w.extend((self.fixed.len() as u32).to_le_bytes());
        for fixed in &self.fixed {
            text(&mut w, &fixed.name);
            w.extend(fixed.reach.to_le_bytes());
            w.extend((fixed.line.len() as u32).to_le_bytes());
            fixed.line.iter().flatten().for_each(|v| w.extend(v.to_le_bytes()));
        }
        w.extend((self.vessels.len() as u32).to_le_bytes());
        for v in &self.vessels {
            w.extend(v.id.to_le_bytes());
            text(&mut w, &v.name);
            w.extend((v.kind as u32).to_le_bytes());
            w.extend(v.length.to_le_bytes());
            w.extend(v.width.to_le_bytes());
            w.extend((v.reports.len() as u32).to_le_bytes());
            for r in &v.reports {
                [r.time, r.latitude, r.longitude].iter().for_each(|v| w.extend(v.to_le_bytes()));
                [r.knots, r.course, r.heading].iter().for_each(|v| w.extend(v.to_le_bytes()));
            }
        }
        w
    }

    fn parse(r: &mut Reader, length: usize) -> Option<Self> {
        let (name, source) = (r.text()?, r.text()?);
        let [began, latitude, longitude, height, spacing, first, step] = r.sound()?;
        let [columns, rows, samples, pulses, blocks, bits] = r.sizes()?;
        let fair = (1..=8192).contains(&columns)
            && (1..=8192).contains(&rows)
            && (16..=1 << 16).contains(&samples)
            && (32..=1 << 20).contains(&pulses)
            && (2..=65).contains(&blocks)
            && (3..=8).contains(&bits)
            && (0.01..=100.0).contains(&spacing)
            && (1e8..=1e12).contains(&first)
            && (1.0..=1e9).contains(&step)
            && latitude.abs() <= 90.0
            && longitude.abs() <= 360.0
            && height.abs() < 1e5;
        if !fair {
            return None;
        }
        let ground = Ground::new(Place { latitude, longitude, height }, columns, rows, spacing);
        let mut path = Path::default();
        for _ in 0..pulses {
            let [time, x, y, z] = r.sound()?;
            path.times.push(time);
            path.places.push([x, y, z]);
        }
        let far = path.places.iter().all(|&p| (1e4..1e7).contains(&crate::geo::distance(p, ground.origin)));
        if !far || !path.times.windows(2).all(|w| w[1] > w[0]) {
            return None;
        }
        let gain = r.single()?;
        let scales = (0..pulses).map(|_| r.single()).collect::<Option<Vec<f32>>>()?;
        let [columns, rows] = r.sizes()?;
        let [spacing] = r.sound()?;
        let count = columns.checked_mul(rows).filter(|&n| n <= 1 << 26)?;
        let packed = r.take(count.div_ceil(8))?;
        let cells = (0..count).map(|i| packed[i / 8] >> (i % 8) & 1 == 1).collect();
        let water = Mask { columns, rows, spacing, cells };
        let [count] = r.sizes()?;
        let mut fixed = Vec::new();
        for _ in 0..count {
            let name = r.text()?;
            let [reach] = r.sound()?;
            let [points] = r.sizes()?;
            fixed.push(Fixed { name, reach, line: (0..points).map(|_| r.sound()).collect::<Option<_>>()? });
        }
        let [count] = r.sizes()?;
        let mut vessels = Vec::new();
        for _ in 0..count {
            let [id] = r.sizes()?;
            let name = r.text()?;
            let [kind] = r.sizes()?;
            let (long, width) = (r.single()?, r.single()?);
            let [reports] = r.sizes()?;
            let report = |r: &mut Reader| {
                let [time, latitude, longitude] = r.sound()?;
                let [knots, course, heading] = [r.number()?, r.number()?, r.number()?];
                Some(Report { time, latitude, longitude, knots, course, heading })
            };
            let reports = (0..reports).map(|_| report(r)).collect::<Option<_>>()?;
            vessels.push(Vessel { id: id as u32, name, kind: kind as u16, length: long, width, reports });
        }
        let band = Band { first, step, samples };
        let blocks_empty = Vec::new();
        let mut scene = Self {
            name,
            source,
            began,
            path,
            band,
            ground,
            bits: bits as u8,
            scales,
            gain,
            water,
            fixed,
            vessels,
            blocks: blocks_empty,
        };
        scene.arrange(blocks - 1, length);
        Some(scene)
    }

    /// Decodes one block of echoes from its own bytes.
    pub fn echoes(&self, block: usize, bytes: &[u8]) -> Result<Echoes> {
        let Block { pulses, samples, bytes: range } = &self.blocks[block];
        if bytes.len() != range.len() {
            return Err("The scene is cut short.".into());
        }
        let most = (1i32 << (self.bits - 1)) - 1;
        let mut data = Vec::with_capacity(pulses.len() * samples.len());
        let mut bits = Unbits { bytes, held: 0, count: 0 };
        for pulse in pulses.clone() {
            let scale = self.scales[pulse];
            for _ in samples.clone() {
                let mut part = || (bits.take(self.bits) as i32 - most) as f32 * scale;
                data.push(C32::new(part(), part()));
            }
        }
        let first = self.band.first + samples.start as f64 * self.band.step;
        Ok(Echoes {
            start: pulses.start,
            band: Band { first, step: self.band.step, samples: samples.len() },
            data,
        })
    }
}

fn text(w: &mut Vec<u8>, text: &str) {
    w.extend((text.len() as u32).to_le_bytes());
    w.extend(text.as_bytes());
}

/// Reads numbers off the front of some bytes, or nothing if there aren't enough.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn text(&mut self) -> Option<String> {
        let [length] = self.sizes()?;
        String::from_utf8(self.take(length)?.to_vec()).ok()
    }

    fn sizes<const N: usize>(&mut self) -> Option<[usize; N]> {
        let bytes = self.take(4 * N)?;
        Some(std::array::from_fn(|i| {
            u32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().expect("four")) as usize
        }))
    }

    /// Numbers that have to be real ones.
    fn sound<const N: usize>(&mut self) -> Option<[f64; N]> {
        let bytes = self.take(8 * N)?;
        let v: [f64; N] =
            std::array::from_fn(|i| f64::from_le_bytes(bytes[8 * i..8 * i + 8].try_into().expect("eight")));
        v.iter().all(|v| v.is_finite()).then_some(v)
    }

    fn number(&mut self) -> Option<f32> {
        Some(f32::from_le_bytes(self.take(4)?.try_into().expect("four")))
    }

    fn single(&mut self) -> Option<f32> {
        self.number().filter(|v| v.is_finite())
    }
}

/// Packs small numbers one after another, lowest bits first.
#[derive(Default)]
struct Bits {
    held: u32,
    count: u8,
}

impl Bits {
    fn put(&mut self, value: u32, bits: u8, out: &mut Vec<u8>) {
        self.held |= value << self.count;
        self.count += bits;
        while self.count >= 8 {
            out.push(self.held as u8);
            self.held >>= 8;
            self.count -= 8;
        }
    }

    fn finish(self, out: &mut Vec<u8>) {
        if self.count > 0 {
            out.push(self.held as u8);
        }
    }
}

struct Unbits<'a> {
    bytes: &'a [u8],
    held: u32,
    count: u8,
}

impl Unbits<'_> {
    #[inline]
    fn take(&mut self, bits: u8) -> u32 {
        while self.count < bits {
            let (&byte, rest) = self.bytes.split_first().unwrap_or((&0, &[]));
            self.bytes = rest;
            self.held |= (byte as u32) << self.count;
            self.count += 8;
        }
        let value = self.held & ((1 << bits) - 1);
        self.held >>= bits;
        self.count -= bits;
        value
    }
}
