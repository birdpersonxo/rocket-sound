# Step 2: rumble, crackle, engine count and the timeline

    roar + rumble + crackle -> level -> soft limit

**1. Many engines act as one big jet** (`crates/dsp/src/engine.rs`)
Add up the nozzle areas and you get the width of the merged jet:

    size = D * sqrt(N)          f = 0.02 * V / size

Starship: 1.3 m * sqrt(33) = 7.5 m, so f = 9 Hz. That is below hearing. What you
hear is the long slope above it, falling about 3 dB per octave. A small motor
peaks near 190 Hz instead, so it has far less deep bass.

**2. Rumble** (`crates/dsp/src/rumble.rs`)
Deep noise around 38 Hz. A second noise, about 2 Hz, pushes its loudness up and
down, so it rolls instead of humming.

**3. Crackle** (`crates/dsp/src/crackle.rs`)
Each shock wave is a sudden jump that falls away: (1 - t/T) * e^(-t/T).
That is exactly what the haystack filter gives when you kick it once. So hiss is
a random number on every sample, and crackle is a rare kick through the same
filter. The kicks always go up, and that lopsided wave is what we hear as crackle.

**4. Keyframes** (`crates/timeline/src/curve.rs`)
Between two keys is a cubic Bezier. The round handles are its middle two points.
The formula gives time and value from a hidden number u, so to find the value at
a certain time we search for the right u by halving.

## Compared with real recordings
`cargo run -p rocket_dsp --example measure` prints our numbers next to numbers
measured from three YouTube videos:

- Starship far away (IFT-2): youtube.com/watch?v=hIpc_YN7YQM, 40-56 s
- Starship closer (IFT-1): youtube.com/watch?v=NJ9VMOmRcGA, 48-56 s
- Small motor, 10 inch nozzle: youtube.com/watch?v=Udi1HrQkMDA, 6-18 s

YouTube audio is compressed, and we don't know the microphones or the editing,
so treat these as a guide, not as exact science.

## Not true to life on purpose
- A real small motor is about 30 dB quieter than Starship. Ours is about half
  that difference in dB, so you can still work with it.
- The engine itself is mono (step 3 adds stereo), with no distance, air or echo.
