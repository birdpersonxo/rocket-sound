//! Keyframes: how the engine settings change over time.
//!
//! Suggested reading order: `curve` (one animated value) -> `timeline` (all of
//! them together) -> `player` (timeline + engine + cinema = sound).
//! `project` saves and opens it all as a file.

pub mod curve;
pub mod player;
pub mod project;
pub mod timeline;

pub use curve::{Curve, Key};
pub use player::Player;
pub use timeline::{Params, Setting, Timeline};
