//! Saves the timeline as a WAV file, in the best quality that is useful:
//! 96,000 samples a second, 32-bit float, stereo, no compression.
//!
//! * 96 kHz leaves room to pitch or slow the sound down in the edit.
//! * 32-bit float has no rounding noise you could ever hear.
//!
//! It runs on its own thread, faster than real time, so the window stays
//! responsive. It uses the same `Player` as live playback, so the file sounds
//! like what you heard. The listening volume is not included.

use rocket_timeline::{Player, Timeline};
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::thread::JoinHandle;

pub const SAMPLE_RATE: u32 = 96_000;

/// An export that is running in the background.
pub struct Export {
    /// 0..1000
    progress: Arc<AtomicU32>,
    cancelled: Arc<AtomicBool>,
    thread: Option<JoinHandle<io::Result<()>>>,
    path: PathBuf,
}

impl Export {
    pub fn start(timeline: Timeline, path: PathBuf) -> Self {
        let progress = Arc::new(AtomicU32::new(0));
        let cancelled = Arc::new(AtomicBool::new(false));
        let thread = {
            let (progress, cancelled, path) = (progress.clone(), cancelled.clone(), path.clone());
            std::thread::spawn(move || save(timeline, &path, &progress, &cancelled))
        };
        Self { progress, cancelled, thread: Some(thread), path }
    }

    /// From 0 to 1.
    pub fn progress(&self) -> f32 {
        self.progress.load(Relaxed) as f32 / 1000.0
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Relaxed);
    }

    /// None while it is still running. Then, once: the finished file, or what
    /// went wrong.
    pub fn result(&mut self) -> Option<Result<PathBuf, String>> {
        if !self.thread.as_ref()?.is_finished() {
            return None;
        }
        Some(match self.thread.take()?.join() {
            Ok(Ok(())) => Ok(self.path.clone()),
            Ok(Err(error)) => Err(error.to_string()),
            Err(_) => Err("The export stopped unexpectedly".into()),
        })
    }
}

/// Writes to a temporary file first, so a cancelled or failed export never
/// leaves half a file behind or damages an older one.
fn save(timeline: Timeline, path: &Path, progress: &AtomicU32, cancelled: &AtomicBool) -> io::Result<()> {
    let mut partial = path.as_os_str().to_owned();
    partial.push(".partial");
    let partial = PathBuf::from(partial);

    let written = write_wav(timeline, &partial, progress, cancelled);
    let result = written.and_then(|()| std::fs::rename(&partial, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    result
}

fn write_wav(timeline: Timeline, path: &Path, progress: &AtomicU32, cancelled: &AtomicBool) -> io::Result<()> {
    let frames = (timeline.duration * SAMPLE_RATE as f64).round() as u32;
    let mut out = BufWriter::new(File::create(path)?);
    out.write_all(&header(frames))?;

    let mut player = Player::new(timeline, SAMPLE_RATE as f64);
    player.play();
    // The limiter makes everything a few milliseconds late. Skip that much, so
    // the file lines up with the picture.
    for _ in 0..player.latency() {
        player.next_frame();
    }
    for i in 0..frames {
        for sample in player.next_frame() {
            out.write_all(&(sample as f32).to_le_bytes())?;
        }
        if i % 4_096 == 0 {
            if cancelled.load(Relaxed) {
                return Err(io::Error::other("Export cancelled"));
            }
            progress.store((i as u64 * 1000 / frames as u64) as u32, Relaxed);
        }
    }
    out.flush()
}

/// The 58 bytes at the start of a WAV file that say what is in it.
fn header(frames: u32) -> Vec<u8> {
    const CHANNELS: u16 = 2;
    const BYTES_PER_SAMPLE: u16 = 4;
    const FLOAT: u16 = 3;
    let frame_bytes = CHANNELS * BYTES_PER_SAMPLE;
    let data_bytes = frames * frame_bytes as u32;

    let mut h = Vec::new();
    h.extend(b"RIFF");
    h.extend((50 + data_bytes).to_le_bytes()); // bytes after this point
    h.extend(b"WAVE");
    h.extend(b"fmt ");
    h.extend(18u32.to_le_bytes());
    h.extend(FLOAT.to_le_bytes());
    h.extend(CHANNELS.to_le_bytes());
    h.extend(SAMPLE_RATE.to_le_bytes());
    h.extend((SAMPLE_RATE * frame_bytes as u32).to_le_bytes()); // bytes per second
    h.extend(frame_bytes.to_le_bytes());
    h.extend((BYTES_PER_SAMPLE * 8).to_le_bytes());
    h.extend(0u16.to_le_bytes()); // no extra format details
    h.extend(b"fact");
    h.extend(4u32.to_le_bytes());
    h.extend(frames.to_le_bytes());
    h.extend(b"data");
    h.extend(data_bytes.to_le_bytes());
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(mut export: Export) -> Result<PathBuf, String> {
        loop {
            if let Some(result) = export.result() {
                return result;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn writes_a_complete_file_with_sound_in_it() {
        let path = std::env::temp_dir().join("rocket_export_test.wav");
        let mut timeline = Timeline::default();
        timeline.duration = 4.0;
        wait(Export::start(timeline, path.clone())).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();

        assert_eq!(bytes.len(), 58 + 4 * 96_000 * 8);
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize, bytes.len() - 8);
        let samples: Vec<f32> =
            bytes[58..].as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
        assert!(samples.iter().all(|x| x.abs() <= 1.0));
        assert!(samples.iter().any(|x| x.abs() > 0.1));
    }

    #[test]
    fn cancelling_leaves_nothing_behind() {
        let path = std::env::temp_dir().join("rocket_export_cancel_test.wav");
        let mut timeline = Timeline::default();
        timeline.duration = 600.0;
        let export = Export::start(timeline, path.clone());
        export.cancel();
        assert!(wait(export).is_err());
        assert!(!path.exists() && !path.with_extension("wav.partial").exists());
    }
}
