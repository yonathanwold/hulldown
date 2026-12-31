//! Forms radar pictures from satellite echoes, finds the ships in them, and checks them against
//! the positions ships broadcast. Written from scratch, with no dependencies.

mod complex;
pub mod cphd;
pub mod detect;
pub mod echoes;
pub mod fft;
pub mod form;
pub mod geo;
pub mod half;
pub mod inputs;
pub mod judge;
pub mod motion;
pub mod pack;
pub mod pair;
pub mod practice;
pub mod predict;
pub mod scene;
pub mod sea;
pub mod sim;
pub mod stack;
mod wide;

pub use complex::C32;
