use std::ops::{Add, AddAssign, Mul, Sub};

/// A complex number, the form every echo arrives in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct C32 {
    pub re: f32,
    pub im: f32,
}

impl C32 {
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };

    pub const fn new(re: f32, im: f32) -> Self {
        Self { re, im }
    }

    /// The unit vector at `turns` of a full circle.
    pub fn turn(turns: f64) -> Self {
        let (sin, cos) = ((turns - turns.floor()) * std::f64::consts::TAU).sin_cos();
        Self::new(cos as f32, sin as f32)
    }

    pub fn conj(self) -> Self {
        Self::new(self.re, -self.im)
    }

    pub fn scale(self, by: f32) -> Self {
        Self::new(self.re * by, self.im * by)
    }

    /// Squared magnitude.
    pub fn power(self) -> f32 {
        self.re * self.re + self.im * self.im
    }

    pub fn abs(self) -> f32 {
        self.power().sqrt()
    }
}

impl Add for C32 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.re + o.re, self.im + o.im)
    }
}

impl AddAssign for C32 {
    fn add_assign(&mut self, o: Self) {
        *self = *self + o;
    }
}

impl Sub for C32 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.re - o.re, self.im - o.im)
    }
}

impl Mul for C32 {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
}
