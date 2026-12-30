# Step 1: from hiss to roar

The whole sound is one line:

    white noise -> haystack filter -> level

**1. Noise** (`crates/dsp/src/noise.rs`)
Rocket exhaust is turbulence, which is random. So we start with random numbers,
one per sample, with equal energy at every frequency.

**2. Pitch** (`crates/dsp/src/engine.rs`)
Turbulent eddies about as wide as the nozzle (D) get carried along at the
exhaust speed (V). The loudest frequency is roughly

    f = St * V / D

`St` is the Strouhal number, about 0.02 for large rockets. With V = 2800 m/s
and D = 1 m, f = 56 Hz. Double the nozzle and the roar drops one octave.

**3. Shape** (`crates/dsp/src/filter.rs`)
Real jets have a wide hump of energy around f. With r = frequency / f:

    power = 4r^2 / (1 + r^2)^2

That is 1 at the peak and falls 6 dB per octave on both sides. It is the curve
drawn in the app.

**4. Level** (`crates/dsp/src/engine.rs`)
Sound power follows thrust, and power is pressure squared. So
pressure = sqrt(throttle): a quarter of the throttle gives half the pressure.

## Try this
1. Sweep the nozzle from 0.1 m to 4 m and watch the dot move as the pitch drops.
2. Change `STROUHAL` to 0.2 (small lab jets) and listen: it becomes a hiss.
3. Change `4.0 * r * r` in the formula and run `cargo test`: the test catches it.

## What is simplified for now
- Mono, with no distance, air or echo.
- Every nozzle size plays at the same level; a bigger real engine is louder.
- No crackle, which is the tearing sound of shock waves in a real launch.
