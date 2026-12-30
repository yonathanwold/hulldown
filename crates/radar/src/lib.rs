//! Forms radar pictures from satellite echoes, finds the ships in them, and checks them against
//! the positions ships broadcast. Written from scratch, with no dependencies.

mod complex;
pub mod fft;

pub use complex::C32;
