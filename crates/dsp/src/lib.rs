//! The maths of the rocket sound. No audio device and no GUI in here:
//! just numbers in, samples out.
//!
//! Suggested reading order: `noise` -> `filter` -> `smooth` -> `rumble`
//! -> `crackle` -> `air` -> `engine`.

pub mod air;
pub mod analysis;
pub mod crackle;
pub mod engine;
pub mod filter;
pub mod noise;
pub mod rumble;
pub mod smooth;

pub use engine::{EngineParams, RocketEngine};
