//! Plays a timeline: engine, then cinema effects, one stereo frame at a time.
//! Live playback uses this, and a file export can use exactly the same code.

use crate::{Params, Timeline};
use rocket_cinema::Cinema;
use rocket_dsp::{RocketEngine, smooth::Smoothed};

/// Look the curves up every 32 samples (under 1 ms). The engine smooths its
/// controls, so you can't hear the difference and it saves a lot of work.
const STEP: usize = 32;
/// The engine counts as lit above this throttle.
const LIT: f64 = 0.02;

pub struct Player {
    pub timeline: Timeline,
    pub looping: bool,
    engine: RocketEngine,
    cinema: Cinema,
    params: Params,
    /// Fades in and out around play and pause, so they never click.
    fade: Smoothed,
    sample_rate: f64,
    /// Position in samples. Counting whole samples never drifts.
    position: usize,
    playing: bool,
}

impl Player {
    pub fn new(timeline: Timeline, sample_rate: f64) -> Self {
        let params = timeline.params_at(0.0);
        Self {
            engine: RocketEngine::new(sample_rate, &params.engine),
            cinema: Cinema::new(sample_rate),
            params,
            timeline,
            looping: false,
            fade: Smoothed::new(0.0, 0.01, sample_rate),
            sample_rate,
            position: 0,
            playing: false,
        }
    }

    /// Starts from the current position, with no leftovers from before.
    pub fn play(&mut self) {
        self.params = self.timeline.params_at(self.time());
        self.engine.jump_to(&self.params.engine);
        self.cinema.jump_to(&self.params.engine, &self.params.cinema);
        self.playing = true;
    }

    pub fn pause(&mut self) {
        self.playing = false;
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn seek(&mut self, seconds: f64) {
        self.position = (seconds.max(0.0) * self.sample_rate) as usize;
        // Jumping into a burn is not an ignition, so don't trigger the boom.
        self.params = self.timeline.params_at(self.time());
    }

    /// How late the sound comes out, in samples.
    pub fn latency(&self) -> usize {
        self.cinema.latency()
    }

    /// Position in seconds.
    pub fn time(&self) -> f64 {
        self.position as f64 / self.sample_rate
    }

    /// Next [left, right] pair.
    pub fn next_frame(&mut self) -> [f64; 2] {
        if self.playing && self.time() >= self.timeline.duration {
            if self.looping {
                self.seek(0.0);
            } else {
                self.playing = false;
            }
        }
        let fade = self.fade.next_towards(if self.playing { 1.0 } else { 0.0 });
        if !self.playing && fade == 0.0 {
            return [0.0; 2];
        }
        if self.playing {
            if self.position.is_multiple_of(STEP) {
                let before = self.params.engine.throttle;
                self.params = self.timeline.params_at(self.time());
                if before < LIT && self.params.engine.throttle >= LIT {
                    self.cinema.ignite(&self.params.engine, &self.params.cinema);
                }
            }
            self.position += 1;
        }
        let Params { engine, cinema } = &self.params;
        let sample = self.engine.next_sample(engine);
        self.cinema.process(sample, engine, cinema).map(|x| x * fade)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rocket_cinema::CinemaParams;

    const SR: f64 = 48_000.0;

    fn render(player: &mut Player, seconds: f64) -> Vec<f64> {
        (0..(seconds * SR) as usize).map(|_| player.next_frame()[0]).collect()
    }

    fn rms(samples: &[f64], from: f64, to: f64) -> f64 {
        let x = &samples[(from * SR) as usize..(to * SR) as usize];
        (x.iter().map(|x| x * x).sum::<f64>() / x.len() as f64).sqrt()
    }

    fn boom_only() -> Timeline {
        let mut t = Timeline::default();
        t.base.cinema = CinemaParams { boom: 1.0, ..CinemaParams::REAL };
        t
    }

    #[test]
    fn plays_the_timeline_and_stops_at_the_end() {
        let mut player = Player::new(Timeline::default(), SR);
        player.play();
        let out = render(&mut player, 15.0);
        assert!(rms(&out, 0.0, 0.5) < 1e-6, "silent before ignition");
        assert!(rms(&out, 3.0, 8.0) > 0.05, "loud while burning");
        assert!(rms(&out, 13.0, 14.0) < rms(&out, 3.0, 8.0) / 50.0, "rings out");
        assert_eq!(rms(&out, 14.5, 15.0), 0.0, "silent after the end");
        assert!(!player.is_playing());
    }

    #[test]
    fn booms_at_ignition_but_not_when_starting_mid_burn() {
        let mut quiet = boom_only();
        quiet.base.cinema.boom = 0.0;
        let start = |t: Timeline, from: f64| {
            let mut player = Player::new(t, SR);
            player.seek(from);
            player.play();
            rms(&render(&mut player, 1.5), 0.0, 1.5)
        };
        assert!(start(boom_only(), 0.0) > start(quiet.clone(), 0.0) * 1.5);
        // Same engine noise, so without a boom these are identical.
        assert_eq!(start(boom_only(), 4.0), start(quiet, 4.0));
    }

    #[test]
    fn loops_when_asked() {
        let mut player = Player::new(Timeline::default(), SR);
        player.looping = true;
        player.play();
        render(&mut player, 14.5);
        assert!(player.is_playing());
        assert!((player.time() - 0.5).abs() < 0.01);
    }
}
