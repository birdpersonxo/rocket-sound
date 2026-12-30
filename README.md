# Rocket Sound

A rocket engine sound simulator, written in Rust. It makes every sound from
scratch with math: no samples, no recordings. Built for film sound, and for
learning how the math works.

![The app: sliders on the left, the live spectrum in the middle, keyframes below and the rocket on the right](docs/images/app.png)

## What it does

- **Realistic engine.** Set the number of engines, their size and the exhaust
  speed. Pitch, bass and loudness follow from physics: 33 big engines sound like
  Starship, one small motor sounds small.
- **Rumble, crackle and shocks.** Heaving bass, sharp pops, and the deep tearing
  of a big launch, tuned against real launch videos.
- **Movie layer.** Sub bass, an octave-down "Weight", chest-shaking "Vibration",
  parallel compression, jet whine, ignition boom and reverb. Presets: Epic,
  Earthquake and Fighter jet.
- **Keyframes for everything.** All 15 settings can be animated with curves you
  drag.
- **High quality export.** Stereo WAV, 96 kHz, 32-bit float.
- **Live spectrum**, next to the formula it should follow.
- **A vector picture** that moves with the data. It is a separate module, and you
  can build without it.

## Run it

You need [Rust](https://rustup.rs) 1.95 or newer.

```sh
cargo run --release -p rocket_app
```

Without the picture:

```sh
cargo run --release -p rocket_app --no-default-features
```

So far it has only been tested on Windows 11.

> **Listen on a subwoofer or good headphones.** Much of the sound is below 60 Hz,
> which laptop speakers hardly play. Start with the volume low.

## Quick start

1. Click **Earthquake** under *Cinematic* and press **Space**.
2. Drag **Engine count** down to 1 and hear the rocket shrink.
3. Click **New** for an empty scene. Move the playhead, then click **Ignite here**
   and later **Shut down here**.
4. Pick a setting below the Play button and double-click the graph to add
   keyframes. Drag the round handles to bend the curve.
5. Click **Export WAV...**

| Key | Action |
|---|---|
| Space | Play or pause |
| Ctrl+Z | Undo |
| Ctrl+S / Ctrl+O | Save / open a project |

Projects are plain text files, so they work well with git.

![The Falcon Heavy scene, with a keyframed distance](docs/images/falcon-heavy.png)

*The Falcon Heavy scene: as the distance grows, the treble disappears.*

## The math in one minute

**Pitch.** A jet sheds eddies about as wide as itself, so bigger jets sound deeper.
Many engines merge into one wide jet:

```math
f_{peak} = 0.02\,\frac{V}{D\sqrt{N}}
```

**Shape.** White noise goes through a filter that gives it the "haystack" spectrum
of a real jet, with $r = f/f_{peak}$:

```math
P(r) = \frac{4r^2}{(1+r^2)^2}
```

**Crackle.** Hit that same filter with one rare kick, and out comes a shock wave:

```math
p(t) = \left(1-\frac{t}{T}\right)e^{-t/T}
```

So one small filter makes both the roar and the crackle.

**[Read the full math guide](docs/math.md)**: it explains every formula in the
project, from the first random number to the last limiter, with graphs.

## How the code is organised

```text
 dsp ------> cinema ------> timeline ------> audio  (live playback) --+
 engine      movie          keyframes  \---> export (WAV file) -------+--> app
 physics     effects        and player                                |
                                             visual (picture) --------+
```

| Crate | What is in it | Start reading at |
|---|---|---|
| [`dsp`](crates/dsp/src) | The engine: numbers in, samples out | `noise.rs`, `filter.rs`, `engine.rs` |
| [`cinema`](crates/cinema/src) | Effects that make it feel huge | `lib.rs` |
| [`timeline`](crates/timeline/src) | Curves, scenes, project files | `curve.rs` |
| [`audio`](crates/audio/src) | Talks to the sound card, without ever waiting | `lib.rs` |
| [`export`](crates/export/src) | Writes the WAV file | `lib.rs` |
| [`visual`](crates/visual/src) | The picture. Knows nothing about the other crates | `lib.rs` |
| [`app`](crates/app/src) | The window, made with [egui](https://github.com/emilk/egui) and wgpu | `main.rs` |

The project was built in steps, and each has short notes:
[1. the roar](docs/step-1.md),
[2. rumble, crackle and keyframes](docs/step-2.md),
[3. movie effects](docs/step-3.md),
[4. the Falcon Heavy sound](docs/step-4.md),
[5. export and picture](docs/step-5.md),
[6. heavier bass](docs/step-6.md).

## Experiment

```sh
cargo test --workspace                                             # do the formulas hold?
cargo run -p rocket_dsp --example measure                          # our sound next to real recordings
cargo run -p rocket_cinema --release --example measure_cinema      # what each effect does, in dB
cargo run -p rocket_timeline --example compare_falcon_heavy        # the Falcon Heavy scene next to the real one
cargo run -p rocket_timeline --example plots -- docs/images        # redraw the graphs in the math guide
```

Something to try: change `STROUHAL` in `crates/dsp/src/engine.rs` from 0.02 to 0.2,
the value for small lab jets, and hear the rocket turn into a hiss.

## Limits

- It is a tool for film sound, not a scientific simulation. The math guide says
  [what is real and what is not](docs/math.md#what-is-real-and-what-is-not).
- As the Falcon Heavy scene flies away, its crackle is weaker than in the real
  recording.
- Starship and Falcon are products of SpaceX. This project has no connection with
  SpaceX.
