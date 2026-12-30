//! All the animated engine settings together.

use crate::curve::{Curve, Key};
use rocket_cinema::CinemaParams;
use rocket_dsp::EngineParams;

/// Everything that shapes the sound at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    pub engine: EngineParams,
    pub cinema: CinemaParams,
}

impl Default for Params {
    fn default() -> Self {
        Self { engine: EngineParams::STARSHIP, cinema: CinemaParams::EPIC }
    }
}

/// Every setting that can have keyframes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Throttle,
    EngineCount,
    NozzleDiameter,
    ExhaustVelocity,
    Rumble,
    Crackle,
    Shocks,
    Distance,
    Sub,
    Weight,
    Quake,
    Thickness,
    Jet,
    Boom,
    Space,
}

impl Setting {
    pub const ENGINE: [Setting; 8] = [
        Setting::Throttle,
        Setting::EngineCount,
        Setting::NozzleDiameter,
        Setting::ExhaustVelocity,
        Setting::Rumble,
        Setting::Crackle,
        Setting::Shocks,
        Setting::Distance,
    ];
    pub const CINEMA: [Setting; 7] = [
        Setting::Sub,
        Setting::Weight,
        Setting::Quake,
        Setting::Thickness,
        Setting::Jet,
        Setting::Boom,
        Setting::Space,
    ];
    pub const COUNT: usize = Self::ENGINE.len() + Self::CINEMA.len();

    pub fn all() -> impl Iterator<Item = Setting> {
        Self::ENGINE.into_iter().chain(Self::CINEMA)
    }

    pub fn name(self) -> &'static str {
        match self {
            Setting::Throttle => "Throttle",
            Setting::EngineCount => "Engine count",
            Setting::NozzleDiameter => "Engine size",
            Setting::ExhaustVelocity => "Exhaust speed",
            Setting::Rumble => "Rumble",
            Setting::Crackle => "Crackle",
            Setting::Shocks => "Shocks",
            Setting::Distance => "Distance",
            Setting::Sub => "Sub bass",
            Setting::Weight => "Weight",
            Setting::Quake => "Vibration",
            Setting::Thickness => "Thickness",
            Setting::Jet => "Jet",
            Setting::Boom => "Ignition boom",
            Setting::Space => "Space",
        }
    }

    /// Name in project files. Never change these, or old projects won't open.
    pub fn id(self) -> &'static str {
        match self {
            Setting::Throttle => "throttle",
            Setting::EngineCount => "engine_count",
            Setting::NozzleDiameter => "engine_size",
            Setting::ExhaustVelocity => "exhaust_speed",
            Setting::Rumble => "rumble",
            Setting::Crackle => "crackle",
            Setting::Shocks => "shocks",
            Setting::Distance => "distance",
            Setting::Sub => "sub",
            Setting::Weight => "weight",
            Setting::Quake => "vibration",
            Setting::Thickness => "thickness",
            Setting::Jet => "jet",
            Setting::Boom => "boom",
            Setting::Space => "space",
        }
    }

    /// Lowest and highest allowed value.
    pub fn range(self) -> (f64, f64) {
        match self {
            Setting::EngineCount => (1.0, 40.0),
            Setting::NozzleDiameter => (0.05, 4.0),
            Setting::ExhaustVelocity => (1_500.0, 4_500.0),
            Setting::Distance => (0.0, 20.0),
            _ => (0.0, 1.0),
        }
    }

    /// Is it an amount from 0% to 100%?
    pub fn is_percent(self) -> bool {
        self.range() == (0.0, 1.0)
    }

    pub fn get(self, p: &Params) -> f64 {
        *self.slot(&mut p.clone())
    }

    pub fn set(self, p: &mut Params, value: f64) {
        let (min, max) = self.range();
        *self.slot(p) = value.clamp(min, max);
    }

    /// Where this setting is stored.
    fn slot(self, p: &mut Params) -> &mut f64 {
        match self {
            Setting::Throttle => &mut p.engine.throttle,
            Setting::EngineCount => &mut p.engine.engine_count,
            Setting::NozzleDiameter => &mut p.engine.nozzle_diameter,
            Setting::ExhaustVelocity => &mut p.engine.exhaust_velocity,
            Setting::Rumble => &mut p.engine.rumble,
            Setting::Crackle => &mut p.engine.crackle,
            Setting::Shocks => &mut p.engine.shocks,
            Setting::Distance => &mut p.engine.distance,
            Setting::Sub => &mut p.cinema.sub,
            Setting::Weight => &mut p.cinema.weight,
            Setting::Quake => &mut p.cinema.quake,
            Setting::Thickness => &mut p.cinema.thickness,
            Setting::Jet => &mut p.cinema.jet,
            Setting::Boom => &mut p.cinema.boom,
            Setting::Space => &mut p.cinema.space,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    /// Length in seconds.
    pub duration: f64,
    /// Used for every setting that has no keyframes.
    pub base: Params,
    curves: [Curve; Setting::COUNT],
}

impl Default for Timeline {
    /// A short demo: ignite, hold, shut down, and time to ring out.
    fn default() -> Self {
        let mut timeline = Self {
            duration: 14.0,
            base: Params::default(),
            curves: Default::default(),
        };
        timeline.ignite(0.5, 1.0);
        timeline.shut_down(8.5);
        timeline
    }
}

impl Timeline {
    /// A clean start: engine off, no keyframes, no effects.
    pub fn empty() -> Self {
        Self {
            duration: 10.0,
            base: Params {
                engine: EngineParams { throttle: 0.0, ..EngineParams::STARSHIP },
                cinema: CinemaParams::REAL,
            },
            curves: Default::default(),
        }
    }

    /// Recreates a Falcon Heavy flying away, as heard from kilometres off.
    /// Levels and distances follow a real recording: it swells for 20 seconds,
    /// then climbs away and loses its treble.
    pub fn falcon_heavy_flight() -> Self {
        let mut t = Self {
            duration: 52.0,
            base: Params {
                engine: EngineParams::FALCON_HEAVY,
                cinema: CinemaParams { thickness: 0.6, ..CinemaParams::REAL },
            },
            curves: Default::default(),
        };
        for (setting, keys) in [
            (Setting::Throttle, &[(0.5, 0.0), (2.5, 0.4), (20.0, 1.0), (44.0, 0.6), (50.0, 0.0)][..]),
            // The tearing gets clearer as it climbs, even while it gets duller.
            (Setting::Shocks, &[(4.0, 0.4), (14.0, 0.8), (30.0, 0.8), (36.0, 1.0)][..]),
            (Setting::Distance, &[(0.0, 2.5), (26.0, 3.0), (36.0, 7.0), (48.0, 10.0)][..]),
        ] {
            for &(time, value) in keys {
                t.curve_mut(setting).insert(Key::smooth(time, value, 1.0));
            }
        }
        t
    }

    pub const IGNITION_SECONDS: f64 = 1.2;
    pub const SHUTDOWN_SECONDS: f64 = 2.0;

    pub fn curve(&self, setting: Setting) -> &Curve {
        &self.curves[setting as usize]
    }

    pub fn curve_mut(&mut self, setting: Setting) -> &mut Curve {
        &mut self.curves[setting as usize]
    }

    /// All settings at a moment in time.
    pub fn params_at(&self, time: f64) -> Params {
        let mut params = self.base;
        for setting in Setting::all() {
            if let Some(value) = self.curve(setting).value_at(time) {
                setting.set(&mut params, value); // also keeps it in range
            }
        }
        params
    }

    /// Start the engine: throttle climbs from 0 to `level`.
    pub fn ignite(&mut self, time: f64, level: f64) {
        self.ramp_throttle(time, 0.0, level, Self::IGNITION_SECONDS);
    }

    /// Stop the engine: throttle falls to 0 from wherever it is.
    pub fn shut_down(&mut self, time: f64) {
        let now = self.params_at(time).engine.throttle;
        self.ramp_throttle(time, now, 0.0, Self::SHUTDOWN_SECONDS);
    }

    fn ramp_throttle(&mut self, time: f64, from: f64, to: f64, seconds: f64) {
        let curve = self.curve_mut(Setting::Throttle);
        curve.remove_between(time, time + seconds);
        curve.insert(Key::smooth(time, from, seconds * 0.3));
        curve.insert(Key::smooth(time + seconds, to, seconds * 0.6));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignite_and_shut_down() {
        let t = Timeline::default();
        assert_eq!(t.params_at(0.0).engine.throttle, 0.0);
        assert!((t.params_at(5.0).engine.throttle - 1.0).abs() < 1e-6);
        assert!(t.params_at(11.0).engine.throttle < 1e-6);
    }

    #[test]
    fn every_setting_has_its_own_curve_and_value() {
        for (i, setting) in Setting::all().enumerate() {
            assert_eq!(setting as usize, i);
            let mut p = Params::default();
            let (min, max) = setting.range();
            let middle = (min + max) / 2.0;
            setting.set(&mut p, middle);
            assert_eq!(setting.get(&p), middle);
        }
    }

    #[test]
    fn settings_without_keys_use_the_base_value() {
        let mut t = Timeline::default();
        t.base.engine.engine_count = 9.0;
        assert_eq!(t.params_at(3.0).engine.engine_count, 9.0);
    }

    #[test]
    fn falcon_heavy_starts_and_ends_silent() {
        let t = Timeline::falcon_heavy_flight();
        assert_eq!(t.params_at(0.0).engine.throttle, 0.0);
        assert!(t.params_at(20.0).engine.throttle > 0.99);
        assert_eq!(t.params_at(t.duration).engine.throttle, 0.0);
    }

    #[test]
    fn overshooting_curves_stay_in_range() {
        let mut t = Timeline::default();
        let c = t.curve_mut(Setting::Throttle);
        c.clear();
        for (time, slope) in [(0.0, 5.0), (2.0, 0.0)] {
            c.insert(Key { handle_out: (1.0, slope), ..Key::smooth(time, 0.9, 1.0) });
        }
        assert!((0..200).all(|i| (0.0..=1.0).contains(&t.params_at(i as f64 / 100.0).engine.throttle)));
    }
}
