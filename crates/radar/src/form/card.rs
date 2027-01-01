//! What a graphics card needs to form a slice.
//!
//! A card adds up numbers far faster than a processor does, but only has 32 bits for each. So
//! everything that takes 64 is worked out here first. What's left are two sums with many parts
//! that don't depend on each other: merging the lines for every tile, and adding them up at every
//! pixel. The shaders for that are in web/src/radar/card.ts.
//!
//! There's only one size of tile here. Several would save sums, but a card has plenty of those.

use super::*;

/// Pixels along a side of a tile. Larger ones make the second sum longer, smaller ones the first.
const TILE: usize = 96;

pub struct Card<'a>(Former<'a>);

/// The part that is different for every slice.
pub struct Load {
    pub pulses: usize,
    /// Lines for each tile after merging.
    pub lines: usize,
    /// Echoes by distance, one pulse after another.
    pub echoes: Vec<C32>,
    /// For every tile and pulse: the first bin to read, how far past it, and by how much to turn.
    pub reads: Vec<[f32; 4]>,
    /// For every tile and line: how distances change across the tile.
    pub shapes: Vec<[f32; 5]>,
}

impl<'a> Card<'a> {
    pub fn new(path: &'a Path, ground: &'a Ground, band: Band) -> Self {
        Self(Former::with(path, ground, band, &[TILE], LIMIT))
    }

    pub fn tile(&self) -> usize {
        TILE
    }

    /// Tiles across and down.
    pub fn tiles(&self) -> [usize; 2] {
        [self.0.ground.columns.div_ceil(TILE), self.0.ground.rows.div_ceil(TILE)]
    }

    /// How many pulses become one line.
    pub fn merge(&self) -> usize {
        self.0.levels[0].merge
    }

    /// Bins of a tile's lines, and of the echoes' own.
    pub fn bins(&self) -> [usize; 2] {
        [self.0.levels[0].bins, self.0.fft.len()]
    }

    /// Bins, and turns, for each meter of path.
    pub fn rates(&self) -> [f32; 2] {
        [(1.0 / self.0.bin) as f32, (self.0.band.middle() / LIGHT) as f32]
    }

    /// What to multiply each pixel of a tile by. It's the same for all tiles.
    pub fn brighten(&self) -> Vec<f32> {
        (0..TILE).flat_map(|y| self.0.brighten([0, y], TILE)).collect()
    }

    pub fn load(&self, echoes: &Echoes) -> Load {
        let former = &self.0;
        let Level { merge, bins, .. } = former.levels[0];
        let half = (TILE as f64 - 1.0) / 2.0;
        let all = former.lines(echoes);
        let count = (all.places.len() - 1) / merge + 4;
        let start = all.start - merge as f64;
        let places: Vec<Vec3> = (0..count).map(|j| former.path.at(start + (j * merge) as f64)).collect();
        let cycles = former.band.middle() / LIGHT;
        let [across, down] = self.tiles();
        let mut reads = Vec::with_capacity(across * down * all.places.len());
        let mut shapes = Vec::with_capacity(across * down * count);
        for tile in 0..across * down {
            let corner = [tile % across * TILE, tile / across * TILE];
            let [east, north] = former.ground.meters(corner[0] as f64 + half, corner[1] as f64 + half);
            let middle = former.ground.at(east, north);
            reads.extend(all.places.iter().map(|&antenna| {
                let shift = extra(antenna, middle, former.ground.origin);
                let at = shift / former.bin + (all.bins / 2) as f64;
                let turn = C32::turn(cycles * shift);
                // Echoes repeat, so reading past either end comes around at the other.
                let first = (at.floor() - (bins / 2) as f64 - 1.0).rem_euclid(all.bins as f64);
                [first as f32, (at - at.floor()) as f32, turn.re, turn.im]
            }));
            shapes.extend(places.iter().map(|&antenna| former.shape(antenna, middle)));
        }
        Load { pulses: all.places.len(), lines: count, echoes: all.data, reads, shapes }
    }
}
