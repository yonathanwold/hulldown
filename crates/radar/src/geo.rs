//! Places on the Earth, and the small flat patch of ground a picture covers.

/// A point or direction in meters, turning with the Earth: x toward 0° N 0° E, z toward the
/// north pole.
pub type Vec3 = [f64; 3];

/// Long radius of the WGS 84 ellipsoid in meters, and how flattened it is.
const RADIUS: f64 = 6_378_137.0;
const FLATTENING: f64 = 1.0 / 298.257_223_563;
const E2: f64 = FLATTENING * (2.0 - FLATTENING);

pub fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale(a: Vec3, by: f64) -> Vec3 {
    [a[0] * by, a[1] * by, a[2] * by]
}

pub fn length(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

pub fn distance(a: Vec3, b: Vec3) -> f64 {
    length(sub(a, b))
}

/// Latitude and longitude in degrees, height in meters above the ellipsoid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub latitude: f64,
    pub longitude: f64,
    pub height: f64,
}

impl Place {
    pub fn to_vec(self) -> Vec3 {
        let (sin, cos) = self.latitude.to_radians().sin_cos();
        let (sin_lon, cos_lon) = self.longitude.to_radians().sin_cos();
        let n = RADIUS / (1.0 - E2 * sin * sin).sqrt();
        [
            (n + self.height) * cos * cos_lon,
            (n + self.height) * cos * sin_lon,
            (n * (1.0 - E2) + self.height) * sin,
        ]
    }

    pub fn from_vec(v: Vec3) -> Self {
        let across = v[0].hypot(v[1]);
        let mut latitude = v[2].atan2(across * (1.0 - E2));
        let mut height = 0.0;
        for _ in 0..6 {
            let sin = latitude.sin();
            let n = RADIUS / (1.0 - E2 * sin * sin).sqrt();
            height = across / latitude.cos() - n;
            latitude = v[2].atan2(across * (1.0 - E2 * n / (n + height)));
        }
        Self { latitude: latitude.to_degrees(), longitude: v[1].atan2(v[0]).to_degrees(), height }
    }
}

/// The flat patch of ground a picture is drawn on. North is up and pixels are square.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    pub center: Place,
    /// The center again, and the directions east and north there.
    pub origin: Vec3,
    pub east: Vec3,
    pub north: Vec3,
    pub columns: usize,
    pub rows: usize,
    /// Meters between pixels.
    pub spacing: f64,
}

impl Ground {
    pub fn new(center: Place, columns: usize, rows: usize, spacing: f64) -> Self {
        let (sin, cos) = center.latitude.to_radians().sin_cos();
        let (sin_lon, cos_lon) = center.longitude.to_radians().sin_cos();
        Self {
            center,
            origin: center.to_vec(),
            east: [-sin_lon, cos_lon, 0.0],
            north: [-sin * cos_lon, -sin * sin_lon, cos],
            columns,
            rows,
            spacing,
        }
    }

    pub fn up(&self) -> Vec3 {
        let (e, n) = (self.east, self.north);
        [e[1] * n[2] - e[2] * n[1], e[2] * n[0] - e[0] * n[2], e[0] * n[1] - e[1] * n[0]]
    }

    /// The point some meters east and north of the center.
    pub fn at(&self, east: f64, north: f64) -> Vec3 {
        add(self.origin, add(scale(self.east, east), scale(self.north, north)))
    }

    /// Meters east and north of the center for a pixel. Whole numbers are pixel centers.
    pub fn meters(&self, x: f64, y: f64) -> [f64; 2] {
        [
            (x - (self.columns - 1) as f64 / 2.0) * self.spacing,
            ((self.rows - 1) as f64 / 2.0 - y) * self.spacing,
        ]
    }

    pub fn pixel(&self, east: f64, north: f64) -> [f64; 2] {
        [
            east / self.spacing + (self.columns - 1) as f64 / 2.0,
            (self.rows - 1) as f64 / 2.0 - north / self.spacing,
        ]
    }

    /// Meters east and north of a latitude and longitude at the ground's own height.
    pub fn locate(&self, latitude: f64, longitude: f64) -> [f64; 2] {
        let d = sub(Place { latitude, longitude, height: self.center.height }.to_vec(), self.origin);
        [dot(d, self.east), dot(d, self.north)]
    }

    pub fn place(&self, east: f64, north: f64) -> Place {
        Place::from_vec(self.at(east, north))
    }

    /// Meters from the center to a corner.
    pub fn reach(&self) -> f64 {
        (self.columns as f64).hypot(self.rows as f64) * self.spacing / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_survive_the_round_trip() {
        for (latitude, longitude, height) in [(39.22, -76.52, -30.0), (-33.9, 151.2, 58.0), (0.0, 0.0, 550e3)]
        {
            let back = Place::from_vec(Place { latitude, longitude, height }.to_vec());
            assert!((back.latitude - latitude).abs() < 1e-9);
            assert!((back.longitude - longitude).abs() < 1e-9);
            assert!((back.height - height).abs() < 1e-4);
        }
    }

    #[test]
    fn pixels_and_meters_agree() {
        let ground = Ground::new(Place { latitude: 39.0, longitude: -76.0, height: 0.0 }, 300, 200, 1.5);
        let [e, n] = ground.meters(17.0, 151.0);
        let [x, y] = ground.pixel(e, n);
        assert!((x - 17.0).abs() < 1e-9 && (y - 151.0).abs() < 1e-9);
        let place = ground.place(e, n);
        let [e2, n2] = ground.locate(place.latitude, place.longitude);
        assert!((e - e2).abs() < 0.01 && (n - n2).abs() < 0.01);
    }
}
