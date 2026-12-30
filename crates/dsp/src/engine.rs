//! The rocket: physical settings in, sound out.
//!
//! ```text
//! noise -> haystack filter (roar) --+
//! deep noise that heaves (rumble) --+--> level --> air --> soft limit --> sample
//! small shock waves (crackle) ------+
//! giant shock waves (shocks) -------+
//! ```

use crate::{
    air::Air,
    crackle::{Crackle, Shocks},
    filter::{HaystackFilter, HighPass, haystack_power_above},
    noise::WhiteNoise,
    rumble::{Rumble, unit_gain},
    smooth::Smoothed,
};

/// Strouhal number: links jet size and speed to pitch. Lab air jets peak near
/// 0.2; large rockets peak far lower, near 0.02.
pub const STROUHAL: f64 = 0.02;

/// Below this we can't hear, and it would only waste loudspeaker power.
const LOWEST_HZ: f64 = 16.0;

/// RMS level of the roar for a full-throttle Starship. This leaves 20 dB of
/// room above the average for the crackle peaks.
pub const ROAR_RMS: f64 = 0.10;
/// Loudness of the other layers at 100%, compared with the roar.
const RUMBLE_MIX: f64 = 1.0;
const CRACKLE_MIX: f64 = 2.4;
const SHOCK_MIX: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineParams {
    /// 0 = off, 1 = full thrust.
    pub throttle: f64,
    /// How many engines burn together. Fractions are fine while animating.
    pub engine_count: f64,
    /// Nozzle exit diameter of one engine in metres.
    pub nozzle_diameter: f64,
    /// Exhaust gas speed in metres per second.
    pub exhaust_velocity: f64,
    /// Amount of deep, heaving bass, 0..1.
    pub rumble: f64,
    /// Amount of small, sharp pops, 0..1.
    pub crackle: f64,
    /// Amount of giant torn waves, 0..1.
    pub shocks: f64,
    /// How far away we listen, in km. More air means less treble.
    pub distance: f64,
}

impl EngineParams {
    /// 33 Raptor engines.
    pub const STARSHIP: Self = Self {
        throttle: 1.0,
        engine_count: 33.0,
        nozzle_diameter: 1.3,
        exhaust_velocity: 3_200.0,
        rumble: 0.6,
        crackle: 0.5,
        shocks: 0.3,
        distance: 0.0,
    };
    /// 9 Merlin engines.
    pub const FALCON_9: Self = Self {
        engine_count: 9.0,
        nozzle_diameter: 0.92,
        exhaust_velocity: 2_770.0,
        ..Self::STARSHIP
    };
    /// 27 Merlin engines, heard from far away. Tuned to a real recording.
    pub const FALCON_HEAVY: Self = Self {
        engine_count: 27.0,
        rumble: 0.2,
        crackle: 0.4,
        shocks: 0.7,
        distance: 3.0,
        ..Self::FALCON_9
    };
    /// One small motor with a 10 inch nozzle.
    pub const SMALL_MOTOR: Self = Self {
        engine_count: 1.0,
        nozzle_diameter: 0.25,
        exhaust_velocity: 2_400.0,
        ..Self::STARSHIP
    };

    /// Engines side by side merge into one big jet. Its width comes from adding
    /// the areas: N·D² = size², so size = D·√N. In metres.
    pub fn jet_size(&self) -> f64 {
        self.nozzle_diameter * self.engine_count.max(0.0).sqrt()
    }

    /// The loudest frequency of the roar in Hz: f = St · V / size.
    /// Bigger jet -> bigger, slower eddies -> deeper sound.
    pub fn peak_frequency(&self) -> f64 {
        STROUHAL * self.exhaust_velocity / self.jet_size()
    }

    /// 1 for Starship, falling towards 0 for smaller rockets.
    ///
    /// Real pressure falls in step with size, which would make a small motor
    /// 30 dB quieter: too quiet to work with next to a big one. The square root
    /// halves that difference in dB but keeps the order right.
    pub fn bigness(&self) -> f64 {
        (self.jet_size() / Self::STARSHIP.jet_size()).sqrt().min(1.0)
    }
}

impl Default for EngineParams {
    fn default() -> Self {
        Self::STARSHIP
    }
}

pub struct RocketEngine {
    sample_rate: f64,
    noise: WhiteNoise,
    roar: HaystackFilter,
    rumble: Rumble,
    crackle: Crackle,
    shocks: Shocks,
    air: Air,
    high_pass: HighPass,

    f_peak: Smoothed,
    bigness: Smoothed,
    throttle: Smoothed,
    rumble_amount: Smoothed,
    crackle_amount: Smoothed,
    shock_amount: Smoothed,
    distance: Smoothed,
}

impl RocketEngine {
    pub fn new(sample_rate: f64, p: &EngineParams) -> Self {
        let smoothed = |start| Smoothed::new(start, 0.02, sample_rate);
        Self {
            sample_rate,
            // Different seeds, so the layers are independent of each other.
            noise: WhiteNoise::new(0x5EED_0001),
            rumble: Rumble::new(0x5EED_0002),
            crackle: Crackle::new(0x5EED_0003),
            shocks: Shocks::new(0x5EED_0004),
            air: Air::default(),
            roar: HaystackFilter::default(),
            high_pass: HighPass::default(),
            f_peak: smoothed(p.peak_frequency()),
            bigness: smoothed(p.bigness()),
            throttle: smoothed(p.throttle),
            rumble_amount: smoothed(p.rumble),
            crackle_amount: smoothed(p.crackle),
            shock_amount: smoothed(p.shocks),
            distance: smoothed(p.distance),
        }
    }

    /// Use these settings right away, without gliding there.
    pub fn jump_to(&mut self, p: &EngineParams) {
        self.f_peak.jump_to(p.peak_frequency());
        self.bigness.jump_to(p.bigness());
        self.throttle.jump_to(p.throttle);
        self.rumble_amount.jump_to(p.rumble);
        self.crackle_amount.jump_to(p.crackle);
        self.shock_amount.jump_to(p.shocks);
        self.distance.jump_to(p.distance);
    }

    pub fn next_sample(&mut self, p: &EngineParams) -> f64 {
        let sr = self.sample_rate;
        let f_peak = self.f_peak.next_towards(p.peak_frequency());
        let bigness = self.bigness.next_towards(p.bigness());
        let throttle = self.throttle.next_towards(p.throttle.clamp(0.0, 1.0));
        let rumble_amount = self.rumble_amount.next_towards(p.rumble);
        let crackle_amount = self.crackle_amount.next_towards(p.crackle);
        let shock_amount = self.shock_amount.next_towards(p.shocks);
        let distance = self.distance.next_towards(p.distance);

        // Bring the part of the roar we can hear to an RMS level of 1.
        let audible = haystack_power_above(LOWEST_HZ, f_peak);
        let roar = self.roar.process(self.noise.next_sample(), f_peak, sr)
            * unit_gain(f_peak, sr)
            / audible.sqrt();

        // Smaller rockets have less rumble, and fewer strong shocks. Shocks
        // also need full-speed exhaust, so they fade first when throttling down.
        let rumble = self.rumble.next_sample(sr) * RUMBLE_MIX * rumble_amount * bigness;
        let crackle = self.crackle.next_sample(1.0 / bigness.max(0.05), sr)
            * CRACKLE_MIX
            * crackle_amount
            * bigness
            * throttle;
        let shocks = self.shocks.next_sample(f_peak, sr) * SHOCK_MIX * shock_amount * bigness * throttle;

        // Sound power follows thrust, and power is pressure squared, so
        // pressure follows the square root of the throttle.
        let mix = (roar + rumble + crackle + shocks) * ROAR_RMS * bigness * throttle.sqrt();
        let far = self.air.process(mix, distance, sr);
        soft_limit(self.high_pass.process(far, LOWEST_HZ, sr))
    }
}

/// Leaves everything up to 0.7 untouched and bends taller peaks so they
/// approach 1 but never reach it.
fn soft_limit(x: f64) -> f64 {
    let knee = 0.7;
    let over = x.abs() - knee;
    if over <= 0.0 {
        return x;
    }
    let room = 1.0 - knee;
    (knee + room * (over / room).tanh()).copysign(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(p: EngineParams, sample_rate: f64) -> Vec<f64> {
        let mut engine = RocketEngine::new(sample_rate, &p);
        (0..(20.0 * sample_rate) as usize).map(|_| engine.next_sample(&p)).collect()
    }

    fn rms(x: &[f64]) -> f64 {
        (x.iter().map(|x| x * x).sum::<f64>() / x.len() as f64).sqrt()
    }

    const PLAIN: EngineParams = EngineParams { rumble: 0.0, crackle: 0.0, shocks: 0.0, ..EngineParams::STARSHIP };

    #[test]
    fn engines_combine_into_one_big_jet() {
        let one = EngineParams { engine_count: 1.0, ..PLAIN };
        let four = EngineParams { engine_count: 4.0, ..PLAIN };
        let wide = EngineParams { nozzle_diameter: 2.6, ..one };
        // Four engines act like one with twice the width: an octave deeper.
        assert!((four.jet_size() - wide.jet_size()).abs() < 1e-9);
        assert!((one.peak_frequency() / four.peak_frequency() - 2.0).abs() < 1e-9);
    }

    #[test]
    fn roar_level_is_the_same_at_every_sample_rate() {
        for sample_rate in [44_100.0, 48_000.0, 96_000.0] {
            let level = rms(&render(PLAIN, sample_rate)) / ROAR_RMS;
            assert!((level - 1.0).abs() < 0.12, "{sample_rate} Hz: {level}");
        }
    }

    #[test]
    fn smaller_rockets_are_quieter() {
        let level = |p| rms(&render(p, 48_000.0));
        let (big, mid, small) = (
            level(EngineParams::STARSHIP),
            level(EngineParams::FALCON_9),
            level(EngineParams::SMALL_MOTOR),
        );
        assert!(big > mid && mid > small && small > 0.0, "{big} {mid} {small}");
    }

    #[test]
    fn crackle_makes_the_wave_lopsided() {
        let skew = |p| {
            let x = render(p, 48_000.0);
            x.iter().map(|x| x * x * x).sum::<f64>() / x.len() as f64 / rms(&x).powi(3)
        };
        assert!(skew(PLAIN).abs() < 0.1);
        assert!(skew(EngineParams { crackle: 1.0, ..PLAIN }) > 0.2);
        assert!(skew(EngineParams { shocks: 1.0, ..PLAIN }) > 0.2);
    }

    #[test]
    fn distance_takes_away_treble_but_not_bass() {
        let near = crate::analysis::octaves(&render(PLAIN, 48_000.0), 48_000.0);
        let far = EngineParams { distance: 5.0, ..PLAIN };
        let far = crate::analysis::octaves(&render(far, 48_000.0), 48_000.0);
        assert!((near[0] - far[0]).abs() < 0.5, "31 Hz stays");
        assert!(near[7] - far[7] > 15.0, "4 kHz goes");
    }

    #[test]
    fn stays_below_full_scale_and_off_is_silent() {
        let loudest = EngineParams { rumble: 1.0, crackle: 1.0, shocks: 1.0, ..EngineParams::STARSHIP };
        assert!(render(loudest, 48_000.0).iter().all(|x| x.abs() < 1.0));
        let off = EngineParams { throttle: 0.0, ..loudest };
        assert!(render(off, 48_000.0).iter().all(|x| *x == 0.0));
    }
}
