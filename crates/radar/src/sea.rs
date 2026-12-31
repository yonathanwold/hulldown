//! How high the sea stands above or below the ellipsoid that satellites measure from.
//!
//! The two differ by up to a hundred meters. A radar image formed at the wrong height puts
//! everything in the wrong place, about as far off as the height is wrong.

use crate::geo::Place;

/// The EGM96 model of the National Geospatial-Intelligence Agency in whole meters, every two
/// degrees, from the north pole down and from Greenwich eastward. In between, it's right to a
/// meter or two.
const LEVEL: &[u8; ROWS * COLUMNS] = include_bytes!("sea.bin");
const ROWS: usize = 91;
const COLUMNS: usize = 180;
const STEP: f64 = 2.0;

/// Meters above the ellipsoid, below zero if the sea is lower.
pub fn level(latitude: f64, longitude: f64) -> f64 {
    let y = ((90.0 - latitude) / STEP).clamp(0.0, (ROWS - 1) as f64);
    let x = longitude.rem_euclid(360.0) / STEP;
    let (row, column) = ((y as usize).min(ROWS - 2), x as usize);
    let (down, right) = (y - row as f64, x - column as f64);
    let at = |r: usize, c: usize| LEVEL[r * COLUMNS + c % COLUMNS] as i8 as f64;
    let along = |r: usize| at(r, column) * (1.0 - right) + at(r, column + 1) * right;
    along(row) * (1.0 - down) + along(row + 1) * down
}

/// The height of the water around a place. Some recordings give heights above the sea and don't
/// say so, so near the coast their own height doesn't count. Lakes higher up keep theirs.
pub fn water(near: Place) -> f64 {
    let sea = level(near.latitude, near.longitude);
    if (near.height - sea).abs() < 60.0 { sea } else { near.height }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stands_where_the_model_has_it() {
        // From the full model, in steps of a quarter degree.
        for (latitude, longitude, height) in
            [(40.7, -74.0, -32.7), (39.25, -76.5, -33.7), (33.75, -118.25, -36.3), (36.0, -5.5, 42.1)]
        {
            assert!((level(latitude, longitude) - height).abs() < 3.0, "{latitude}, {longitude}");
        }
    }

    #[test]
    fn works_at_the_edges_of_the_table() {
        assert!((level(10.0, 359.9) - level(10.0, -0.1)).abs() < 1e-9);
        assert!((level(10.0, 359.999) - level(10.0, 0.0)).abs() < 0.1);
        assert_eq!(level(-90.0, 0.0), level(-90.0, 180.0));
    }

    #[test]
    fn leaves_lakes_in_the_hills_alone() {
        let superior = Place { latitude: 47.5, longitude: -88.0, height: 150.0 };
        assert_eq!(water(superior), 150.0);
        let harbor = Place { latitude: 40.7, longitude: -74.0, height: 2.0 };
        assert!((water(harbor) + 32.7).abs() < 3.0);
    }
}
