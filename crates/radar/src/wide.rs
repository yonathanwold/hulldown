//! Four numbers at a time. In a browser these are the processor's vector instructions;
//! elsewhere the compiler finds them by itself.

use std::ops::{Add, Mul, Sub};

#[cfg(target_arch = "wasm32")]
mod inner {
    use std::arch::wasm32::*;

    #[derive(Clone, Copy)]
    pub struct F4(v128);

    impl F4 {
        #[inline(always)]
        pub fn new(v: [f32; 4]) -> Self {
            Self(f32x4(v[0], v[1], v[2], v[3]))
        }
        #[inline(always)]
        pub fn all(v: f32) -> Self {
            Self(f32x4_splat(v))
        }
        #[inline(always)]
        pub fn array(self) -> [f32; 4] {
            [
                f32x4_extract_lane::<0>(self.0),
                f32x4_extract_lane::<1>(self.0),
                f32x4_extract_lane::<2>(self.0),
                f32x4_extract_lane::<3>(self.0),
            ]
        }
        #[inline(always)]
        pub fn round(self) -> Self {
            Self(f32x4_nearest(self.0))
        }
        /// The whole part, for numbers that aren't negative, and the rest.
        #[inline(always)]
        pub fn split(self) -> ([u32; 4], Self) {
            let whole = u32x4_trunc_sat_f32x4(self.0);
            let lanes = [
                u32x4_extract_lane::<0>(whole),
                u32x4_extract_lane::<1>(whole),
                u32x4_extract_lane::<2>(whole),
                u32x4_extract_lane::<3>(whole),
            ];
            (lanes, Self(f32x4_sub(self.0, f32x4_convert_u32x4(whole))))
        }
        #[inline(always)]
        pub fn add(self, o: Self) -> Self {
            Self(f32x4_add(self.0, o.0))
        }
        #[inline(always)]
        pub fn sub(self, o: Self) -> Self {
            Self(f32x4_sub(self.0, o.0))
        }
        #[inline(always)]
        pub fn mul(self, o: Self) -> Self {
            Self(f32x4_mul(self.0, o.0))
        }
        /// Turns rows into columns.
        #[inline(always)]
        pub fn transpose([a, b, c, d]: [Self; 4]) -> [Self; 4] {
            let (ab, cd) = (i32x4_shuffle::<0, 4, 1, 5>(a.0, b.0), i32x4_shuffle::<0, 4, 1, 5>(c.0, d.0));
            let (ef, gh) = (i32x4_shuffle::<2, 6, 3, 7>(a.0, b.0), i32x4_shuffle::<2, 6, 3, 7>(c.0, d.0));
            [
                Self(i64x2_shuffle::<0, 2>(ab, cd)),
                Self(i64x2_shuffle::<1, 3>(ab, cd)),
                Self(i64x2_shuffle::<0, 2>(ef, gh)),
                Self(i64x2_shuffle::<1, 3>(ef, gh)),
            ]
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod inner {
    #[derive(Clone, Copy)]
    pub struct F4([f32; 4]);

    impl F4 {
        #[inline(always)]
        pub fn new(v: [f32; 4]) -> Self {
            Self(v)
        }
        #[inline(always)]
        pub fn all(v: f32) -> Self {
            Self([v; 4])
        }
        #[inline(always)]
        pub fn array(self) -> [f32; 4] {
            self.0
        }
        #[inline(always)]
        pub fn round(self) -> Self {
            // Adding this pushes everything after the point out of the number.
            const PUSH: f32 = 12_582_912.0;
            Self(self.0.map(|v| (v + PUSH) - PUSH))
        }
        /// The whole part, for numbers that aren't negative, and the rest.
        #[inline(always)]
        pub fn split(self) -> ([u32; 4], Self) {
            let whole = self.0.map(|v| v as i32);
            (whole.map(|v| v as u32), self.sub(Self(whole.map(|v| v as f32))))
        }
        #[inline(always)]
        pub fn add(self, o: Self) -> Self {
            Self(std::array::from_fn(|i| self.0[i] + o.0[i]))
        }
        #[inline(always)]
        pub fn sub(self, o: Self) -> Self {
            Self(std::array::from_fn(|i| self.0[i] - o.0[i]))
        }
        #[inline(always)]
        pub fn mul(self, o: Self) -> Self {
            Self(std::array::from_fn(|i| self.0[i] * o.0[i]))
        }
        /// Turns rows into columns.
        #[inline(always)]
        pub fn transpose(rows: [Self; 4]) -> [Self; 4] {
            std::array::from_fn(|i| Self(std::array::from_fn(|j| rows[j].0[i])))
        }
    }
}

pub use inner::F4;

impl Add for F4 {
    type Output = Self;
    #[inline(always)]
    fn add(self, o: Self) -> Self {
        F4::add(self, o)
    }
}

impl Sub for F4 {
    type Output = Self;
    #[inline(always)]
    fn sub(self, o: Self) -> Self {
        F4::sub(self, o)
    }
}

impl Mul for F4 {
    type Output = Self;
    #[inline(always)]
    fn mul(self, o: Self) -> Self {
        F4::mul(self, o)
    }
}
