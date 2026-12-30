//! Plays a timeline through the sound card.
//!
//! The sound card calls us on its own high-priority thread, and if we are ever
//! late you hear a gap. So that thread must never wait, and never ask Windows
//! for memory. The window sends it commands through a fixed-size queue, and it
//! reports back through plain atomic numbers.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use rocket_dsp::smooth::Smoothed;
use rocket_timeline::{Player, Timeline};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

/// An f32 that two threads can share, stored as its raw bits.
#[derive(Default)]
struct SharedF32(AtomicU32);

impl SharedF32 {
    fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }
    fn set(&self, v: f32) {
        self.0.store(v.to_bits(), Relaxed);
    }
}

/// Window -> audio thread.
enum Command {
    Play,
    Pause,
    Seek(f64),
    Loop(bool),
    SetTimeline(Box<Timeline>),
}

/// How much of the latest sound we keep for the window to look at.
const RECENT: usize = 32_768;

/// Audio thread -> window (except `volume`).
struct Shared {
    /// Listening volume (1 = unchanged).
    volume: SharedF32,
    /// Loudest sample since the window last asked.
    peak: SharedF32,
    /// Playhead in seconds.
    time: SharedF32,
    playing: AtomicBool,
    /// Set when the sound card reports a problem that stops playback.
    failed: AtomicBool,
    /// The latest sound, before the volume. New samples overwrite the oldest.
    recent: Vec<SharedF32>,
    /// How many samples were ever written to `recent`.
    written: AtomicUsize,
}

/// Keep this alive for as long as you want sound; dropping it stops playback.
pub struct AudioOutput {
    shared: Arc<Shared>,
    commands: SyncSender<Command>,
    /// Old timelines come back here, so the audio thread never frees memory.
    returned: Receiver<Box<Timeline>>,
    _stream: cpal::Stream,
    pub sample_rate: u32,
}

impl AudioOutput {
    /// Opens the default output device, paused.
    pub fn start(timeline: Timeline) -> Result<Self, String> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("No sound output device found")?;
        let supported = device.default_output_config().map_err(|e| e.to_string())?;
        let format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let sample_rate = config.sample_rate;

        let shared = Arc::new(Shared {
            volume: SharedF32::default(),
            peak: SharedF32::default(),
            time: SharedF32::default(),
            playing: AtomicBool::new(false),
            failed: AtomicBool::new(false),
            recent: (0..RECENT).map(|_| SharedF32::default()).collect(),
            written: AtomicUsize::new(0),
        });
        let (commands, inbox) = sync_channel(64);
        let (give_back, returned) = sync_channel(64);
        let voice = Voice {
            player: Player::new(timeline, sample_rate as f64),
            volume: Smoothed::new(0.0, 0.05, sample_rate as f64),
            shared: shared.clone(),
            inbox,
            give_back,
        };

        let stream = match format {
            SampleFormat::F32 => open_stream::<f32>(&device, config, voice),
            SampleFormat::I32 => open_stream::<i32>(&device, config, voice),
            SampleFormat::I16 => open_stream::<i16>(&device, config, voice),
            other => return Err(format!("Unsupported sample format: {other}")),
        }
        .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;

        Ok(Self { shared, commands, returned, _stream: stream, sample_rate })
    }

    pub fn play_from(&self, seconds: f64) {
        self.seek(seconds);
        if self.send(Command::Play) {
            self.shared.playing.store(true, Relaxed);
        }
    }

    pub fn pause(&self) {
        if self.send(Command::Pause) {
            self.shared.playing.store(false, Relaxed);
        }
    }

    pub fn seek(&self, seconds: f64) {
        self.shared.time.set(seconds as f32);
        self.send(Command::Seek(seconds));
    }

    pub fn set_looping(&self, looping: bool) {
        self.send(Command::Loop(looping));
    }

    /// Returns false if the queue is full; try again on the next frame.
    pub fn set_timeline(&self, timeline: &Timeline) -> bool {
        while self.returned.try_recv().is_ok() {} // free the old ones here
        self.send(Command::SetTimeline(Box::new(timeline.clone())))
    }

    pub fn set_volume(&self, volume: f32) {
        self.shared.volume.set(volume);
    }

    pub fn is_playing(&self) -> bool {
        self.shared.playing.load(Relaxed)
    }

    pub fn time(&self) -> f64 {
        self.shared.time.get() as f64
    }

    /// Loudest sample since the last call. Resets to 0. Above 1 is clipping.
    pub fn take_peak(&self) -> f32 {
        f32::from_bits(self.shared.peak.0.swap(0, Relaxed))
    }

    /// The last `count` samples, oldest first, left and right mixed. A few may
    /// be a moment newer than the rest, which is fine for drawing.
    pub fn recent(&self, count: usize) -> Vec<f64> {
        let end = self.shared.written.load(Relaxed) + RECENT;
        (end - count.min(RECENT)..end).map(|i| self.shared.recent[i % RECENT].get() as f64).collect()
    }

    pub fn has_failed(&self) -> bool {
        self.shared.failed.load(Relaxed)
    }

    fn send(&self, command: Command) -> bool {
        self.commands.try_send(command).is_ok()
    }
}

/// Everything that lives on the audio thread.
struct Voice {
    player: Player,
    volume: Smoothed,
    shared: Arc<Shared>,
    inbox: Receiver<Command>,
    give_back: SyncSender<Box<Timeline>>,
}

impl Voice {
    fn read_commands(&mut self) {
        while let Ok(command) = self.inbox.try_recv() {
            match command {
                Command::Play => self.player.play(),
                Command::Pause => self.player.pause(),
                Command::Seek(seconds) => self.player.seek(seconds),
                Command::Loop(looping) => self.player.looping = looping,
                Command::SetTimeline(mut timeline) => {
                    std::mem::swap(&mut self.player.timeline, &mut *timeline);
                    let _ = self.give_back.try_send(timeline);
                }
            }
        }
    }

    fn fill<T: SizedSample + FromSample<f32>>(&mut self, buffer: &mut [T], channels: usize) {
        self.read_commands();
        let target_volume = self.shared.volume.get() as f64;
        let mut peak = 0.0f32;
        let mut written = self.shared.written.load(Relaxed);

        // One frame = one sample for every speaker.
        for frame in buffer.chunks_mut(channels) {
            let volume = self.volume.next_towards(target_volume);
            let sound = self.player.next_frame();
            self.shared.recent[written % RECENT].set(((sound[0] + sound[1]) / 2.0) as f32);
            written += 1;
            let [left, right] = sound.map(|x| (x * volume) as f32);
            peak = peak.max(left.abs()).max(right.abs());
            let speaker = |x: f32| T::from_sample(x.clamp(-1.0, 1.0));
            match frame {
                [only] => *only = speaker((left + right) / 2.0),
                [l, r, others @ ..] => {
                    (*l, *r) = (speaker(left), speaker(right));
                    others.fill(speaker(0.0)); // surround speakers stay quiet
                }
                [] => {}
            }
        }

        self.shared.written.store(written, Relaxed);
        // For positive floats, bigger number = bigger bits, so this is a max.
        self.shared.peak.0.fetch_max(peak.to_bits(), Relaxed);
        self.shared.time.set(self.player.time() as f32);
        self.shared.playing.store(self.player.is_playing(), Relaxed);
    }
}

fn open_stream<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut voice: Voice,
) -> Result<cpal::Stream, cpal::Error> {
    let channels = config.channels as usize;
    let on_error = voice.shared.clone();
    device.build_output_stream(
        config,
        move |buffer: &mut [T], _| voice.fill(buffer, channels),
        move |error| {
            use cpal::ErrorKind::{DeviceChanged, RealtimeDenied, Xrun};
            eprintln!("Audio: {error}");
            // These are hiccups; playback carries on after them.
            if !matches!(error.kind(), DeviceChanged | RealtimeDenied | Xrun) {
                on_error.failed.store(true, Relaxed);
            }
        },
        None,
    )
}
