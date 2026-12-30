//! Movie magic on top of the realistic engine. Nothing in here is real physics:
//! it is what sound designers add to make an engine feel huge.
//!
//! ```text
//! engine + boom + bass -> thick --+--> space (reverb) --> limiter --> left, right
//!                          jet ---+
//!
//! bass = sub (pure tone) + weight (octave below the engine) + quake (shaking)
//! ```
//!
//! With every amount at 0, the engine passes through unchanged.

mod boom;
mod jet;
mod limiter;
mod quake;
mod space;
mod sub;
mod thick;
mod weight;

use rocket_dsp::{EngineParams, smooth::Smoothed};

/// How much of each effect, 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CinemaParams {
    /// Deep tone you feel more than hear.
    pub sub: f64,
    /// The roar again, one octave lower.
    pub weight: f64,
    /// Rough shaking, 7 to 11 times a second.
    pub quake: f64,
    /// Warm saturation and parallel compression: dense and strong.
    pub thickness: f64,
    /// Turbine whine and howl that follow the throttle.
    pub jet: f64,
    /// The hit when the engine lights.
    pub boom: f64,
    /// Reverb: the size of the world around it.
    pub space: f64,
}

/// Extra bass gets close to this level, but never over it.
const MOST_BASS: f64 = 0.45;

impl CinemaParams {
    /// Everything off.
    pub const REAL: Self = Self { sub: 0.0, weight: 0.0, quake: 0.0, thickness: 0.0, jet: 0.0, boom: 0.0, space: 0.0 };
    /// Big movie rocket: heavy and dense with a hint of jet.
    pub const EPIC: Self = Self { sub: 0.7, weight: 0.5, quake: 0.4, thickness: 0.7, jet: 0.25, boom: 0.8, space: 0.3 };
    /// As much bass as it can carry: you feel this one more than you hear it.
    pub const EARTHQUAKE: Self =
        Self { sub: 0.9, weight: 1.0, quake: 1.0, thickness: 0.8, jet: 0.0, boom: 1.0, space: 0.2 };
    /// Movie fighter jet or starship: the whine and howl lead.
    pub const FIGHTER: Self = Self { sub: 0.4, weight: 0.3, quake: 0.2, thickness: 0.6, jet: 0.85, boom: 0.4, space: 0.35 };
}

pub struct Cinema {
    sub: sub::Sub,
    weight: weight::Weight,
    quake: quake::Quake,
    boom: boom::Boom,
    thick: thick::Thick,
    jet: jet::Jet,
    space: space::Space,
    limiter: limiter::Limiter,

    throttle: Smoothed,
    bigness: Smoothed,
    sub_amount: Smoothed,
    weight_amount: Smoothed,
    quake_amount: Smoothed,
    thickness: Smoothed,
    jet_amount: Smoothed,
    space_amount: Smoothed,
}

impl Cinema {
    pub fn new(sample_rate: f64) -> Self {
        let smoothed = || Smoothed::new(0.0, 0.02, sample_rate);
        Self {
            sub: sub::Sub::new(sample_rate),
            weight: weight::Weight::new(sample_rate),
            quake: quake::Quake::new(sample_rate),
            boom: boom::Boom::new(sample_rate),
            thick: thick::Thick::new(sample_rate),
            jet: jet::Jet::new(sample_rate),
            space: space::Space::new(sample_rate),
            limiter: limiter::Limiter::new(sample_rate),
            throttle: smoothed(),
            bigness: smoothed(),
            sub_amount: smoothed(),
            weight_amount: smoothed(),
            quake_amount: smoothed(),
            thickness: smoothed(),
            jet_amount: smoothed(),
            space_amount: smoothed(),
        }
    }

    /// How late the sound comes out, in samples.
    pub fn latency(&self) -> usize {
        self.limiter.latency()
    }

    /// Forget old echoes and be ready to start with these settings.
    pub fn jump_to(&mut self, engine: &EngineParams, p: &CinemaParams) {
        self.boom.stop();
        self.space.clear();
        self.limiter.clear();
        self.jet.jump_to(engine.throttle);
        self.throttle.jump_to(engine.throttle);
        self.bigness.jump_to(engine.bigness());
        self.sub_amount.jump_to(p.sub);
        self.weight_amount.jump_to(p.weight);
        self.quake_amount.jump_to(p.quake);
        self.thickness.jump_to(p.thickness);
        self.jet_amount.jump_to(p.jet);
        self.space_amount.jump_to(p.space);
    }

    /// Call once at the moment the engine lights.
    pub fn ignite(&mut self, engine: &EngineParams, p: &CinemaParams) {
        self.boom.start(p.boom * engine.bigness());
    }

    /// One engine sample in, one [left, right] pair out.
    pub fn process(&mut self, input: f64, engine: &EngineParams, p: &CinemaParams) -> [f64; 2] {
        let throttle = self.throttle.next_towards(engine.throttle);
        let bigness = self.bigness.next_towards(engine.bigness());
        let sub = self.sub_amount.next_towards(p.sub);
        let weight = self.weight_amount.next_towards(p.weight);
        let quake = self.quake_amount.next_towards(p.quake);
        let thickness = self.thickness.next_towards(p.thickness);
        let jet = self.jet_amount.next_towards(p.jet);
        let space = self.space_amount.next_towards(p.space);

        // The weight sits in the middle, where cinemas put bass too.
        let mut body = input + self.boom.next_sample();
        let bass = self.sub.next_sample(throttle) * sub * bigness
            + self.quake.next_sample(throttle) * quake * bigness
            + self.weight.process(input) * weight;
        // Round off the tallest bass waves, like a speaker at its limit. If
        // they reached the limiter, it would duck the crackle on every wave.
        body += (bass / MOST_BASS).tanh() * MOST_BASS;
        body = self.thick.process(body, thickness);

        // The jet and the reverb are different left and right: that is the width.
        let [jet_l, jet_r] = self.jet.next_frame(throttle, bigness);
        let dry = [body + jet_l * jet * bigness, body + jet_r * jet * bigness];
        let [wet_l, wet_r] = self.space.process((dry[0] + dry[1]) / 2.0);

        self.limiter.process([dry[0] + wet_l * space, dry[1] + wet_r * space])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rocket_dsp::RocketEngine;

    const SR: f64 = 48_000.0;

    fn render(engine: EngineParams, cinema: CinemaParams, seconds: f64) -> Vec<[f64; 2]> {
        let mut source = RocketEngine::new(SR, &engine);
        let mut fx = Cinema::new(SR);
        fx.jump_to(&engine, &cinema);
        fx.ignite(&engine, &cinema);
        (0..(seconds * SR) as usize)
            .map(|_| fx.process(source.next_sample(&engine), &engine, &cinema))
            .collect()
    }

    fn rms(x: &[[f64; 2]]) -> f64 {
        (x.iter().map(|f| f[0] * f[0]).sum::<f64>() / x.len() as f64).sqrt()
    }

    #[test]
    fn everything_off_leaves_the_engine_unchanged() {
        // No crackle, so no peak reaches the limiter.
        let p = EngineParams { crackle: 0.0, ..EngineParams::STARSHIP };
        let mut source = RocketEngine::new(SR, &p);
        let real: Vec<f64> = (0..SR as usize).map(|_| source.next_sample(&p)).collect();
        let out = render(p, CinemaParams::REAL, 1.0);
        // The limiter looks 5 ms ahead, so everything arrives 5 ms late.
        for (a, b) in real.iter().zip(&out[240..]) {
            assert!((a - b[0]).abs() < 1e-9 && b[0] == b[1]);
        }
    }

    #[test]
    fn never_clips_even_with_everything_at_full() {
        let engine = EngineParams { rumble: 1.0, crackle: 1.0, ..EngineParams::STARSHIP };
        let all = CinemaParams {
            sub: 1.0,
            weight: 1.0,
            quake: 1.0,
            thickness: 1.0,
            jet: 1.0,
            boom: 1.0,
            space: 1.0,
        };
        let out = render(engine, all, 10.0);
        assert!(out.iter().flatten().all(|x| x.is_finite() && x.abs() <= 1.0));
    }

    #[test]
    fn rings_out_and_then_goes_fully_silent() {
        let off = EngineParams { throttle: 0.0, ..EngineParams::STARSHIP };
        let out = render(off, CinemaParams::EPIC, 30.0); // just the boom
        let second = |s: usize| rms(&out[s * 48_000..(s + 1) * 48_000]);
        assert!(second(0) > 0.05, "boom {}", second(0));
        assert!(second(2) < second(0) && second(6) < 0.001);
        assert_eq!(second(29), 0.0);
    }

    #[test]
    fn epic_is_louder_and_wide() {
        let real = render(EngineParams::STARSHIP, CinemaParams::REAL, 5.0);
        let epic = render(EngineParams::STARSHIP, CinemaParams::EPIC, 5.0);
        assert!(rms(&epic) > rms(&real) * 1.2);
        assert!(epic.iter().any(|f| (f[0] - f[1]).abs() > 0.01));
    }
}
